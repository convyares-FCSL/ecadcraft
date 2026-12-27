//! The drilling drawing of a fitted plate by itself: its own holes from its own corner, at true size, on a page that opens again,
//! that its side's drawing names, and that goes with the plate.

use ecad_engine::panel::draw::{PanelPart, parts_on_page};
use ecad_engine::panel::views::Views;
use ecad_engine::styles::draw::DrawStyles;
use ecad_model::objects::panel::{Drilled, Face, FaceCorner, Scale};
use ecad_model::{Document, PageId, PageKind, PanelItemId};
use serde_json::{Value, json};

use super::drilling::{boxes, figures, page_printed};
use super::forms::{Panel, panel};
use crate::common::id;

/// A gland plate 200 x 100 with its middle at (250, 100) of the bottom, two holes in it and one beside it.
fn plate() -> (Panel, PanelItemId) {
    let mut t = panel();
    t.h.run("enclosure", json!({"location": "+CP1", "size": "600x800x250"})).unwrap();
    let mut make = |cmd: &str, mut p: Value| {
        p["location"] = json!("+CP1");
        p["face"] = json!("bottom-outside");
        id(&t.h.run(cmd, p).unwrap(), "item")
    };
    let plate: PanelItemId = make("fittedplate", json!({"at": [250, 100], "size": "200x100"}));
    make("cutout", json!({"at": [180, 80], "size": "20.5", "plate": plate.hex()}));
    make("cutout", json!({"at": [300.5, 80], "size": "30x40", "note": "Plug", "plate": plate.hex()}));
    make("cutout", json!({"at": [500, 100], "size": "12"}));
    t.h.check();
    (t, plate)
}

fn open(t: &mut Panel, plate: PanelItemId) -> (PageId, String) {
    let v = t.h.run("newpage", json!({"location": "+CP1", "plate": plate.hex()})).unwrap();
    t.h.check();
    (id(&v, "page"), v["number"].as_str().unwrap().to_string())
}

fn parts(doc: &Document, page: PageId) -> Vec<PanelPart> {
    parts_on_page(doc, page, &DrawStyles::new(doc, &ecad_model::palette::sheet::PAPER), &Views::default(), None)
}

fn values(parts: &[PanelPart], upright: bool) -> Vec<f64> {
    figures(parts, upright).iter().map(|f| f.0).collect()
}

fn texts(doc: &Document, page: PageId) -> Vec<String> {
    boxes(doc, &parts(doc, page)).into_iter().map(|b| b.0).collect()
}

fn view(doc: &Document, page: PageId) -> (Scale, Option<(Drilled, FaceCorner)>) {
    match doc.pages()[&page].kind {
        PageKind::PanelLayout { scale, view, .. } => (scale, view.drilling()),
        _ => panic!("a panel layout page"),
    }
}

#[test]
fn a_plate_is_drilled_from_its_own_corner_on_a_page_of_its_own() {
    let (mut t, plate) = plate();
    let (page, _) = open(&mut t, plate);
    let doc = t.h.doc();
    assert_eq!(view(&doc, page), (Scale::S1, Some((Drilled::Plate(plate), FaceCorner::BottomLeft))), "it fits an A3 sheet at 1:1");
    assert_eq!(doc.pages()[&page].title.as_str(), "Panel layout +CP1 Gland plate 1");
    let drawn = parts(&doc, page);
    assert_eq!((values(&drawn, true), values(&drawn, false)), (vec![0.0, 30.0, 150.5, 200.0], vec![0.0, 30.0, 100.0]));
    let words = texts(&doc, page);
    for want in ["\u{d8}20.5", "Plug", "30 \u{d7} 40", "Gland plate 1 200 \u{d7} 100 \u{b7} Bottom (outside)"] {
        assert!(words.iter().any(|w| w == want), "{want}: {words:?}");
    }
    assert!(!words.iter().any(|w| w == "\u{d8}12"), "the hole beside it is drilled in the wall: {words:?}");
    // At 1:1 its outline is as long on the paper as the plate is.
    let (lines, _) = page_printed(&mut t, page);
    let long = |mm: f64| lines.iter().any(|(a, b)| ((b.0 - a.0).hypot(b.1 - a.1) - mm).abs() < 0.05);
    assert!(long(200.0) && long(100.0), "its edges are 200 and 100 mm on the paper");

    // Another corner, and no corner is refused: the page is nothing but the drilling drawing.
    t.h.run("pageprops", json!({"page": page.hex(), "holes_from": "top-right"})).unwrap();
    let drawn = parts(&t.h.doc(), page);
    assert_eq!((values(&drawn, true), values(&drawn, false)), (vec![0.0, 49.5, 170.0, 200.0], vec![0.0, 70.0, 100.0]));
    let refused = t.h.run("pageprops", json!({"page": page.hex(), "holes_from": null})).unwrap_err().to_string();
    assert!(refused.contains("give the corner"), "{refused}");
    // The plate moved on its side changes nothing on its own drawing; a hole moved in it does.
    t.h.run("panelmove", json!({"item": plate.hex(), "by": [40, 5]})).unwrap();
    assert_eq!(values(&parts(&t.h.doc(), page), true), [0.0, 49.5, 170.0, 200.0]);
    t.h.check();
}

#[test]
fn the_page_opens_again_and_the_sides_drawing_names_it() {
    let (mut t, plate) = plate();
    let drilling = json!({"page": t.page.hex(), "views": ["bottom-outside"], "holes_from": "bottom-left"});
    t.h.run("pageprops", drilling).unwrap();
    let says = |t: &mut Panel, want: &str| {
        let words = texts(&t.h.doc(), t.page);
        assert!(words.iter().any(|w| w == want), "{want}: {words:?}");
    };
    says(&mut t, "The holes in gland plate 1 are not on this drawing");
    let (page, number) = open(&mut t, plate);
    says(&mut t, &format!("The holes in gland plate 1 (page {number}) are not on this drawing"));
    let steps = t.log_len();
    assert_eq!(open(&mut t, plate).0, page, "the page it has opens");
    assert_eq!(t.log_len(), steps, "and nothing is recorded");
    t.h.run("pageprops", json!({"page": page.hex(), "number": "77"})).unwrap();
    says(&mut t, "The holes in gland plate 1 (page 77) are not on this drawing");
}

/// Deleting the plate while its page is shown deletes the page with it, shows the overview and says so; one undo brings both back.
#[test]
fn the_page_goes_with_its_plate() {
    let (mut t, plate) = plate();
    let (page, number) = open(&mut t, plate);
    t.h.run("text", json!({"at": [50, 50], "text": "Deburr both sides"})).unwrap();
    let before = t.h.doc();
    let v = t.h.run("deletepanelitem", json!({"item": plate.hex()})).unwrap();
    let said = v["message"].as_str().unwrap();
    assert!(said.ends_with(&format!("Its drilling drawing, page {number}, is deleted with it.")), "{said}");
    t.h.check();
    assert!(!t.h.doc().pages().contains_key(&page));
    let overview = t.page;
    assert_eq!(t.h.p(|p| p.active_page()), Some(overview));
    t.h.run("undo", json!({})).unwrap();
    assert_eq!(t.h.doc(), before);
    // The page alone can go; the plate stays.
    t.h.run("deletepage", json!({"page": page.hex()})).unwrap();
    assert!(t.h.doc().panel_items().contains_key(&plate));
    t.h.check();
}

/// A device on a gland plate with no hole is named; one on a side mounting plate is screwed on and is not.
#[test]
fn a_device_on_the_plate_with_no_hole_is_named() {
    let (mut t, plate) = plate();
    let k = t.k[0];
    for (key, value) in [("mounting", "door"), ("size", "30x30x50")] {
        t.h.run("setprop", json!({"device": k.hex(), "key": key, "value": value})).unwrap();
    }
    t.h.run("placefootprint", json!({"device": k.hex(), "page": t.page.hex(), "face": "bottom-outside", "at": [250, 120], "plate": plate.hex()}))
        .unwrap();
    let (page, _) = open(&mut t, plate);
    let missing = |t: &mut Panel| texts(&t.h.doc(), page).iter().any(|w| w.starts_with("No hole given for"));
    assert!(missing(&mut t));
    t.h.run("fittedplate", json!({"item": plate.hex(), "use": "mounting"})).unwrap();
    assert!(!missing(&mut t));
}

/// Only a fitted plate of that enclosure has such a page.
#[test]
fn a_page_is_refused_for_what_is_no_fitted_plate() {
    let (mut t, plate) = plate();
    let doc = t.h.doc();
    let hole = *doc.panel_items().iter().find(|(_, it)| it.face == Face::BottomOutside && it.plate.is_none() && !it.is_fitted_plate()).unwrap().0;
    let no = |t: &mut Panel, p: Value| t.h.run("newpage", p).unwrap_err().to_string();
    assert!(no(&mut t, json!({"location": "+CP1", "plate": hole.hex()})).contains("not a fitted plate"));
    assert!(no(&mut t, json!({"plate": plate.hex()})).contains("give its `location`"));
}
