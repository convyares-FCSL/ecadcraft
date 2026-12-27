//! A PNG or JPEG as a logo: the project's, on the cover and in every title block with an empty logo box, and one that a
//! title block names; each fitted in its box, and in the PDF once however many pages show it.

use ecad_canvas::doc::{EntityKind, Picture};
use ecad_engine::pages::preview::preview_drawing;
use ecad_model::objects::title_block::BlockItem;
use ecad_model::{ImageId, PageId};
use serde_json::{Value, json};

use super::commands::{add, close};
use super::pictures::*;
use crate::common::{H, id, reopen};
use crate::history::branches_and_versions::{TempDir, saved};

/// The pictures drawn on `page`.
fn pictures(h: &mut H, page: PageId) -> Vec<Picture> {
    let d = h.p(|p| preview_drawing(p, page).unwrap());
    d.model.iter().filter_map(|e| if let EntityKind::Picture(p) = &e.kind { Some(p.clone()) } else { None }).collect()
}

/// The one picture on `page`, read and with its shape kept.
fn logo_on(h: &mut H, page: PageId) -> Picture {
    let [p] = &pictures(h, page)[..] else { panic!("one picture") };
    assert!(p.source.bytes.is_some(), "with its bytes");
    let [w, k] = p.source.px.map(f64::from);
    assert!((p.size.x / p.size.y - w / k).abs() < 1e-6, "its proportions: {:?} of {:?}", p.size, p.source.px);
    p.clone()
}

/// How many pictures `pdf` holds.
fn images_in(pdf: &[u8]) -> usize {
    [&b"/Subtype/Image"[..], b"/Subtype /Image"].iter().map(|w| pdf.windows(w.len()).filter(|x| x == w).count()).sum()
}

#[test]
fn the_projects_logo_is_on_every_page_and_the_cover_and_in_the_pdf_once() {
    let d = TempDir::new("logo-project");
    let (mut h, path) = saved(&d, 5201);
    add(&mut h, &d, "Works.jpg", &photo_jpeg(800, 200));
    let first = h.first_page();
    let cover: PageId = id(&h.run("newpage", json!({"generated": "cover"})).unwrap(), "page");
    assert_eq!(pictures(&mut h, first), []);

    let head = h.head();
    h.run("projectlogo", json!({"image": "Works"})).unwrap();
    assert_eq!(h.head(), head + 1, "one step");
    let at = logo_on(&mut h, first);
    h.check();
    // On the cover the title block has it too, and the larger one is above the blocks.
    let on_cover = pictures(&mut h, cover);
    let [a, b] = &on_cover[..] else { panic!("{on_cover:?}") };
    let big = if a.size.x > b.size.x { a } else { b };
    assert!(big.size.x > 1.5 * at.size.x && big.center.y > 200.0, "{big:?}");

    // Its width there is the project's.
    let width = big.size.x;
    h.run("setdefault", json!({"key": "front.cover.logo_width", "value": width * 0.8})).unwrap();
    let largest = pictures(&mut h, cover).iter().map(|p| p.size.x).fold(0.0, f64::max);
    assert!((largest - width * 0.8).abs() < 1e-6, "{largest}");
    h.run("setdefault", json!({"key": "front.cover.logo_width", "reset": true})).unwrap();

    for n in 0..5 {
        h.run("newpage", json!({"title": format!("P{n}")})).unwrap();
    }
    let print = |h: &mut H| {
        let file = d.path("book.pdf");
        h.run("printbook", json!({"path": file})).unwrap();
        std::fs::read(file).unwrap()
    };
    assert_eq!(images_in(&print(&mut h)), 1, "on seven pages, eight times");
    // From the file alone.
    close(h);
    let mut h = reopen(&path, 14);
    logo_on(&mut h, first);
    assert_eq!(images_in(&print(&mut h)), 1);

    // The page follows another picture, and the image's removal takes the logo with it, in one step.
    let file = d.path("new.png");
    std::fs::write(&file, logo(300, 300)).unwrap();
    h.run("replaceimage", json!({"image": "Works", "path": file})).unwrap();
    assert_eq!(logo_on(&mut h, first).source.px, [300, 300]);
    h.check();
    let used = h.run("removeimage", json!({"image": "Works"})).unwrap()["used"].clone();
    assert_eq!(used, json!(["the project's logo"]));
    assert_eq!((pictures(&mut h, first), h.doc().settings().logo), (vec![], None));
    h.run("u", Value::Null).unwrap();
    logo_on(&mut h, first);
    close(h);
}

#[test]
fn a_title_blocks_own_logo_stands_before_the_projects() {
    let d = TempDir::new("logo-own");
    let (mut h, _) = saved(&d, 5202);
    add(&mut h, &d, "Works.jpg", &photo_jpeg(800, 200));
    let customer: ImageId = id(&add(&mut h, &d, "Customer.png", &logo(200, 300)), "image");
    let page = h.first_page();
    h.run("projectlogo", json!({"image": "Works"})).unwrap();
    let frame = h.run("titleblock", json!({"new": {"from": "sheet", "sheet": "A3"}})).unwrap()["id"].clone();
    h.run("setdefault", json!({"key": "print.frame.style", "level": "project", "value": frame})).unwrap();
    assert_eq!(logo_on(&mut h, page).source.px, [800, 200], "an empty logo box shows the project's");

    let mut body = h.run("titleblock", json!({"id": frame})).unwrap()["body"].clone();
    let item = body["items"].as_array_mut().unwrap().iter_mut().find(|i| i["kind"] == "logo").unwrap();
    item["image"] = json!(customer.hex());
    h.run("titleblock", json!({"id": frame, "body": body})).unwrap();
    let shown = logo_on(&mut h, page);
    assert_eq!(shown.source.px, [200, 300]);
    h.check();

    let removed = h.run("removeimage", json!({"image": "Customer"})).unwrap();
    assert!(removed["used"][0].as_str().unwrap().starts_with("title block "), "{removed}");
    assert_eq!(logo_on(&mut h, page).source.px, [800, 200], "the box is empty again");
    let kept = h.doc();
    let blocks = kept.styles().values().flat_map(|c| c.values()).filter_map(|r| r.title_block());
    assert!(blocks.flat_map(|b| &b.items).all(|i| !matches!(i, BlockItem::Logo { image: Some(_), .. })));
    close(h);
}
