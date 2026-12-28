//! An image on its page: seen in a page's picture, in the PDF and as a frame when it is lost; moved, sized by its
//! corners, turned, copied and deleted as anything drawn is, each one undo step; and placed by a click.

use ecad_canvas::Input;
use ecad_canvas::doc::{EntityKind, Handle};
use ecad_canvas::geom::Vec2;
use ecad_engine::pages::preview::{PreviewView, preview_drawing, rasterise};
use ecad_model::objects::panel::QuarterTurn;
use ecad_model::{PageId, PlacedImage, PlacedImageId, Pt};
use serde_json::{Value, json};

use super::commands::{add, break_asset, close};
use super::pictures::*;
use crate::common::{H, id, reopen};
use crate::history::branches_and_versions::{TempDir, saved};

fn placed(h: &mut H, id: PlacedImageId) -> PlacedImage {
    h.doc().placed_images()[&id].clone()
}

/// The handle of the one image drawn on the page shown.
fn handle(h: &mut H) -> Handle {
    let d = h.s.doc().unwrap();
    let mut pictures = d.model.iter().filter(|e| matches!(e.kind, EntityKind::Picture(_)));
    let found = pictures.next().unwrap().handle;
    assert!(pictures.next().is_none());
    found
}

/// The colour of `page` at `at` as its picture shows it, on white.
fn colour(h: &mut H, page: PageId, at: (f64, f64)) -> [u8; 3] {
    h.p(|p| {
        let d = preview_drawing(p, page).unwrap();
        let view = PreviewView { center: Pt::new(at.0, at.1), height: 20.0 };
        let shown = rasterise(&d, view, 101, 101, [255; 3], 0.0).unwrap();
        let i = (50 * 101 + 50) * 4;
        [shown.rgba[i], shown.rgba[i + 1], shown.rgba[i + 2]]
    })
}

/// A photo 80 mm wide whose left half is red, its middle at (150, 150), on the first page.
fn with_photo(tag: &str, seed: u64) -> (TempDir, H, String, PageId, PlacedImageId) {
    let d = TempDir::new(tag);
    let (mut h, path) = saved(&d, seed);
    add(&mut h, &d, "Photo.jpg", &photo_jpeg(400, 200));
    let page = h.first_page();
    let v = h.run("placeimage", json!({"image": "Photo", "at": [150, 150], "width": 80})).unwrap();
    (d, h, path, page, id(&v, "placed"))
}

#[test]
fn a_placed_photo_is_in_the_pages_picture_under_the_wire() {
    let (_d, mut h, _, page, _) = with_photo("image-seen", 5101);
    let [r, g, b] = colour(&mut h, page, (130.0, 160.0));
    assert!(r > 150 && g < 110 && b < 110, "its red half: {r} {g} {b}");
    let [r, _, b] = colour(&mut h, page, (170.0, 160.0));
    assert!(b > 150 && r < 110, "its blue half: {r} {b}");
    let bare = colour(&mut h, page, (130.0, 150.0));
    h.run("wire", json!({"points": [[90, 150], [210, 150]]})).unwrap();
    let wire = colour(&mut h, page, (130.0, 150.0));
    assert!(i32::from(bare[0]) - i32::from(wire[0]) > 40, "the wire lies over it: {bare:?} {wire:?}");
    let (id, before) = (handle(&mut h), h.s.doc().unwrap().model.iter().next().unwrap().handle);
    assert_eq!(id, before, "it is drawn, and so picked, last of all");
}

#[test]
fn it_is_moved_sized_turned_and_deleted_each_in_one_undo_step() {
    let (_d, mut h, _, _, p) = with_photo("image-edit", 5102);
    let start = placed(&mut h, p);
    let hd = handle(&mut h);
    let step = |h: &mut H, cmd: &str, params: Value| {
        let head = h.head();
        h.run(cmd, params).unwrap();
        assert_eq!(h.head(), head + 1, "{cmd} is one step");
        let after = h.doc().placed_images().get(&p).cloned();
        h.run("u", Value::Null).unwrap();
        assert_eq!(placed(h, p), start, "undo takes {cmd} back");
        after
    };
    let moved = step(&mut h, "move", json!({"handles": [hd.hex()], "delta": [20, -10]})).unwrap();
    assert_eq!((moved.at, moved.size), (Pt::new(170.0, 140.0), start.size));

    // The lower right corner pulled out to twice the width: the upper left one stays, and so does the shape.
    let grip = json!({"handle": hd.hex(), "index": 3, "to": [270, 90]});
    let sized = step(&mut h, "grip.stretch", grip.clone()).unwrap();
    assert!((sized.size[0] - 160.0).abs() < 1e-6 && (sized.size[1] - 80.0).abs() < 1e-6, "{:?}", sized.size);
    assert!(sized.at.dist(Pt::new(190.0, 130.0)) < 1e-6, "{:?}", sized.at);
    let mut free = grip;
    free["to"] = json!([270, 120]);
    free["free"] = json!(true);
    let stretched = step(&mut h, "grip.stretch", free).unwrap();
    assert!((stretched.size[0] - 160.0).abs() < 1e-6 && (stretched.size[1] - 50.0).abs() < 1e-6, "{:?}", stretched.size);

    let turned = step(&mut h, "rotate", json!({"handles": [hd.hex()], "base": [150, 150], "angle": 90})).unwrap();
    assert_eq!((turned.turn, turned.size), (QuarterTurn::R90, start.size));
    let e = h.run("rotate", json!({"handles": [hd.hex()], "base": [150, 150], "angle": 30})).unwrap_err();
    assert!(e.contains("quarter turns"), "{e}");
    assert_eq!(placed(&mut h, p), start);

    assert_eq!(step(&mut h, "erase", json!({"handles": [hd.hex()]})), None);
    assert_eq!(h.doc().images().len(), 1, "the image stays in the project");
}

#[test]
fn a_copied_and_a_pasted_picture_is_the_same_image_placed_again() {
    let (_d, mut h, _, _, p) = with_photo("image-copy", 5103);
    let hd = handle(&mut h);
    h.run("copyclip", json!({"handles": [hd.hex()]})).unwrap();
    for (cmd, params) in [("copy", json!({"handles": [hd.hex()], "delta": [0, 80]})), ("pasteclip", json!({"at": [200, 200]}))] {
        h.run(cmd, params).unwrap();
        let doc = h.doc();
        assert_eq!((doc.images().len(), doc.placed_images().len()), (1, 2), "{cmd}");
        let (start, copy) = (&doc.placed_images()[&p], doc.placed_images().iter().find(|(id, _)| **id != p).unwrap().1);
        assert_eq!((copy.image, copy.size), (start.image, start.size));
        assert_ne!(copy.at, start.at);
        h.run("u", Value::Null).unwrap();
        assert_eq!(h.doc().placed_images().len(), 1, "{cmd} is one undo step");
    }
}

#[test]
fn a_picture_copied_on_one_page_pastes_onto_another() {
    let (_d, mut h, _, first, p) = with_photo("image-other-page", 5106);
    let start = placed(&mut h, p);
    let hd = handle(&mut h);
    h.run("copyclip", json!({"handles": [hd.hex()]})).unwrap();
    let second: PageId = id(&h.run("newpage", Value::Null).unwrap(), "page");
    h.activate(second);
    h.run("pasteclip", json!({"at": [100, 100]})).unwrap();
    let doc = h.doc();
    assert_eq!(doc.images().len(), 1, "the same image, not a second copy of it");
    let on = |page: PageId| doc.placed_images().values().filter(|x| x.page == page).cloned().collect::<Vec<_>>();
    assert_eq!(on(first), std::slice::from_ref(&start), "the page copied from keeps its own");
    let [copy] = &on(second)[..] else { panic!("one picture on the page pasted onto") };
    assert_eq!((copy.image, copy.size, copy.turn), (start.image, start.size, start.turn));
}

#[test]
fn a_lost_picture_is_a_frame_with_its_name() {
    for (seed, damaged) in [(5104, false), (5105, true)] {
        let (_d, mut h, path, page, p) = with_photo("image-frame", seed);
        let hash = h.doc().images().values().next().unwrap().hash;
        close(h);
        break_asset(&path, &hash, damaged);
        let mut h = reopen(&path, 12);
        assert_eq!(colour(&mut h, page, (130.0, 160.0)), [255; 3], "nothing of the picture");
        assert_ne!(colour(&mut h, page, (110.0, 160.0)), [255; 3], "its frame");
        // It is still an image like any other.
        let hd = handle(&mut h);
        h.run("move", json!({"handles": [hd.hex()], "delta": [10, 0]})).unwrap();
        assert_eq!(placed(&mut h, p).at, Pt::new(160.0, 150.0));
        close(h);
    }
}

#[test]
fn a_click_places_the_picture_that_follows_the_cursor() {
    let d = TempDir::new("image-place");
    let (mut h, _) = saved(&d, 5106);
    let e = h.s.start("placeimage").unwrap_err().to_string();
    assert!(e.contains("no images yet"), "{e}");
    add(&mut h, &d, "Logo.png", &logo(300, 120));
    add(&mut h, &d, "Photo.jpg", &photo_jpeg(400, 200));
    let head = h.head();
    h.s.start("placeimage").unwrap();
    let shown = |h: &H| {
        let mut v = h.s.preview(Vec2::new(120.0, 80.0));
        let Some(EntityKind::Picture(p)) = v.pop().map(|e| e.kind) else { panic!("a picture") };
        assert!(p.source.bytes.is_some(), "with its bytes");
        p
    };
    assert_eq!((shown(&h).name.as_str(), shown(&h).center), ("Logo", Vec2::new(120.0, 80.0)));
    h.s.input(Input::Keyword("Next".into())).unwrap();
    h.s.input(Input::Keyword("Rotate".into())).unwrap();
    assert_eq!(shown(&h).name, "Photo");
    h.s.input(Input::Cancel).unwrap();
    assert!(h.s.running.is_none() && h.head() == head, "Esc places nothing");

    h.s.start("placeimage").unwrap();
    h.s.input(Input::Text("photo".into())).unwrap();
    let size = shown(&h).size;
    h.s.input(Input::Point(Vec2::new(120.0, 80.0))).unwrap();
    assert!(h.s.running.is_none(), "one click puts it down");
    assert_eq!(h.head(), head + 1);
    let doc = h.doc();
    let p = doc.placed_images().values().next().unwrap();
    assert_eq!((p.at, p.size), (Pt::new(120.0, 80.0), [size.x, size.y]), "where and as large as it was shown");
}

fn count(bytes: &[u8], what: &[u8]) -> usize {
    bytes.windows(what.len()).filter(|w| *w == what).count()
}

fn printed(h: &mut H, d: &TempDir) -> Vec<u8> {
    let path = d.path("book.pdf");
    h.run("printbook", json!({"path": path})).unwrap();
    std::fs::read(path).unwrap()
}

#[test]
fn the_pdf_holds_an_image_once_however_often_it_is_placed() {
    const IMAGE: &[u8] = b"/Subtype/Image";
    let (d, mut h, path, first, _) = with_photo("image-pdf", 5107);
    let images = |pdf: &[u8]| count(pdf, IMAGE) + count(pdf, b"/Subtype /Image");
    let one = printed(&mut h, &d);
    assert_eq!(images(&one), 1);
    for title in ["Two", "Three"] {
        let page = h.run("newpage", json!({"title": title})).unwrap()["page"].clone();
        h.run("placeimage", json!({"image": "Photo", "page": page})).unwrap();
    }
    h.run("placeimage", json!({"image": "Photo", "at": [60, 60], "width": 20, "turn": "90"})).unwrap();
    let hash = h.doc().images().values().next().unwrap().hash;
    let jpeg = h.project.picture(&mut h.s, &hash).unwrap().unwrap();
    let three = printed(&mut h, &d);
    assert_eq!(images(&three), 1, "on three pages, four times");
    assert_eq!(count(&three, &jpeg), 1, "as the JPEG it is");
    assert!(three.len() < one.len() + jpeg.len(), "{} {}", one.len(), three.len());

    // A see-through picture has its colours and what shows through, once each.
    add(&mut h, &d, "Logo.png", &logo(300, 120));
    h.run("placeimage", json!({"image": "Logo", "page": first.hex()})).unwrap();
    let pdf = printed(&mut h, &d);
    assert_eq!((images(&pdf), count(&pdf, b"/SMask")), (3, 1));
    // Printed again after opening, from the file alone.
    close(h);
    let mut h = reopen(&path, 13);
    assert_eq!(images(&printed(&mut h, &d)), 3);
    close(h);
}

#[test]
fn a_dxf_says_which_pages_images_it_leaves_out() {
    let (_d, mut h, ..) = with_photo("image-dxf", 5108);
    h.run("newpage", json!({"title": "Bare"})).unwrap();
    let v = h.run("exportdxf", json!({})).unwrap();
    let notes = v["notes"].as_array().unwrap();
    assert!(notes.iter().any(|n| n.as_str().unwrap().ends_with("those on page 1 are left out.")), "{notes:?}");
    assert_eq!(v["files"].as_array().unwrap().len(), 2);
}

/// What an agent may ask of a page that shows an image: the drawing agrees with the project.
#[test]
fn the_page_equals_a_fresh_one_after_its_image_is_replaced() {
    let (d, mut h, _, page, _) = with_photo("image-fresh", 5109);
    let file = d.path("new.png");
    std::fs::write(&file, logo(400, 200)).unwrap();
    h.run("replaceimage", json!({"image": "Photo", "path": file})).unwrap();
    let [r, g, b] = colour(&mut h, page, (131.0, 161.0));
    assert!(r == g && g == b, "the red photo has gone: {r} {g} {b}");
    h.check();
}
