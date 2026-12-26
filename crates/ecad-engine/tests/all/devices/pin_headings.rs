//! A heading over a group of a device's connection points (`pointheading`): drawn on every symbol that shows them, on the
//! page and in the PDF and the DXF, and gone with them.

use crate::common::{H, place};
use ecad_electrical::devices::commands::point_heading::headings_on_page;
use ecad_electrical::references::devices::table::Shape;
use ecad_engine::styles::draw::LOOK;
use ecad_model::{DeviceId, PageId, Pt};
use serde_json::json;

/// The headings on `page`: each one's words, its line and where the words stand, each part of it drawn there.
fn headings(h: &mut H, page: PageId) -> Vec<(String, (Pt, Pt), Pt)> {
    let doc = h.doc();
    let texts = ecad_engine::devices::draw::all_texts_on_page(&doc, page);
    let parts = headings_on_page(&doc, page, &texts, &LOOK);
    for x in &parts {
        let drawn = h.p(|p| p.pages[&page].map.reference(x.rep, x.index)).expect("drawn");
        assert!(h.s.doc().unwrap().entity(drawn).is_some());
    }
    let pair = |x: &[ecad_electrical::references::devices::table::Part]| match (&x[0].shape, &x[1].shape) {
        (Shape::Line(a, b), Shape::Text { value, at, .. }) => (value.clone(), (*a, *b), *at),
        other => panic!("{other:?}"),
    };
    parts.chunks(2).map(pair).collect()
}

/// A box of 60 × 30 mm with seven points on its lower edge, 1 to 7, and one on its left, 8.
fn black_box(h: &mut H) -> DeviceId {
    let page = h.first_page();
    h.run("line", json!({"points": [[50, 100], [110, 100], [110, 130], [50, 130]], "closed": true})).unwrap();
    let edges: Vec<String> = h.lines_on(page).into_iter().map(|x| x.hex()).collect();
    h.run("convertcomponent", json!({"handles": edges})).unwrap();
    let c = *h.doc().devices().keys().next().unwrap();
    for (n, (x, y)) in (1..).zip((0..7).map(|i| (55 + 5 * i, 100)).chain([(50, 115)])) {
        // The lower edge, then the left one.
        let lines = h.lines_on(page);
        let edge = if y == 100 { lines[0] } else { lines[3] }.hex();
        h.run("addconnectionpoint", json!({"handle": edge, "at": [x, y], "label": n.to_string()})).unwrap();
    }
    c
}

#[test]
fn a_heading_spans_its_points_and_moves_with_them() {
    let mut h = H::new(0x2201);
    let page = h.first_page();
    let c = black_box(&mut h);
    assert!(headings(&mut h, page).is_empty());
    let before = h.head();
    let done = h.run("pointheading", json!({"device": c.hex(), "points": ["1", "2", "3", "4", "5"], "heading": " Encoder "})).unwrap();
    assert_eq!((done["changed"].clone(), done["heading"].clone(), h.head()), (json!(5), json!("Encoder"), before + 1));
    let at = headings(&mut h, page);
    let [(words, (a, b), text)] = &at[..] else { panic!("{at:?}") };
    assert_eq!(words, "Encoder");
    assert!(a.x < 55.0 && b.x > 75.0 && b.x < 80.0, "it spans points 1 to 5 and not 6: {a:?} {b:?}");
    assert!(a.y > 100.0 && a.y == b.y && text.y > a.y && text.y < 130.0, "inside the box, the words over the line");
    assert!((text.x - 65.0).abs() < 1e-9, "in the middle of its group");

    // A point between with no heading, or another, makes two groups; one on another side is its own.
    h.run("pointheading", json!({"device": c.hex(), "points": ["3"]})).unwrap();
    assert_eq!(headings(&mut h, page).len(), 2);
    h.run("pointheading", json!({"device": c.hex(), "points": ["3", "8"], "heading": "Encoder"})).unwrap();
    let at = headings(&mut h, page);
    assert_eq!(at.len(), 2);
    assert!(at.iter().any(|(_, (a, b), text)| a.x == b.x && a.x > 50.0 && text.x > a.x), "upright on the left side: {at:?}");

    // It moves with the box, and undo takes it back.
    h.cmdline("move all  0,0 20,10");
    h.check();
    let moved = headings(&mut h, page);
    let by = |p: Pt| Pt::new(p.x + 20.0, p.y + 10.0);
    for ((w, (a, b), t), (v, (c, d), u)) in at.iter().zip(&moved) {
        assert!(w == v && by(*a).near(*c, 1e-6) && by(*b).near(*d, 1e-6) && by(*t).near(*u, 1e-6));
    }
    h.cmdline("u");
    assert_eq!(headings(&mut h, page), at);

    // The same again records nothing; a heading of two lines is refused.
    let before = h.head();
    h.run("pointheading", json!({"device": c.hex(), "points": ["1"], "heading": "Encoder"})).unwrap();
    assert!(h.run("pointheading", json!({"device": c.hex(), "points": ["1"], "heading": "a\nb"})).is_err());
    assert!(h.run("pointheading", json!({"device": c.hex(), "points": ["99"], "heading": "a"})).is_err());
    assert_eq!(h.head(), before);
}

/// On a placed symbol the line stands inside its body, past its leads, and in the exports.
#[test]
fn a_placed_symbols_heading_stands_in_its_body_and_is_printed() {
    let mut h = H::new(0x2202);
    let page = h.first_page();
    place(&mut h, "coil", (100.0, 200.0));
    h.run("pointheading", json!({"device": "-K01", "points": ["A1"], "heading": "Supply"})).unwrap();
    let at = headings(&mut h, page);
    let doc = h.doc();
    let points = ecad_model::connectivity::derive::connection_point_positions(&doc, page);
    let named = |l: &str| points.iter().find(|(t, _, _)| doc.connection_points()[t].label.as_deref() == Some(l)).unwrap().2;
    let (a1, a2) = (named("A1"), named("A2"));
    let line = at[0].1.0.y;
    assert!((line - a1.y).abs() > 2.0 && (line - a1.y).signum() == (a2.y - a1.y).signum(), "past its lead: {at:?}");
    // What the PDF is made from.
    let (printed, _) = ecad_engine::export::printbook::build(&doc, &[page], &Default::default(), 1e-6, None).unwrap();
    let words = |e: &ecad_canvas::doc::Entity| matches!(&e.kind, ecad_canvas::doc::EntityKind::Text(t) if t.value == "Supply");
    assert_eq!(printed.model.iter().filter(|e| words(e)).count(), 1);
    let tmp = tempfile::tempdir().unwrap();
    let dxf = tmp.path().join("dxf");
    h.run("exportdxf", json!({"folder": dxf})).unwrap();
    let file = std::fs::read_dir(&dxf).unwrap().map(|x| x.unwrap().path()).find(|x| x.extension().is_some_and(|e| e == "dxf")).unwrap();
    assert!(String::from_utf8_lossy(&std::fs::read(file).unwrap()).contains("Supply"));
}
