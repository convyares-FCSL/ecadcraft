//! A connection point marked not used (`pointnotused`): off the Checks list, a cross on the page, by click too.

use crate::common::{H, place};
use ecad_electrical::checks::Kind;
use ecad_electrical::devices::commands::point_not_used::crosses_on_page;
use ecad_model::ConnectionPointId;
use serde_json::json;

/// The points listed as open: a note, or the warning of a coil whose other side is wired.
fn open_points(h: &mut H) -> usize {
    ecad_engine::checks::all(&h.doc(), 1e-6).iter().filter(|c| matches!(c.kind, Kind::Unconnected | Kind::CoilOpen)).count()
}

/// The crosses on the page, each of its lines drawn.
fn crosses(h: &mut H) -> usize {
    let page = h.first_page();
    let parts = crosses_on_page(&h.doc(), page);
    let drawn = h.p(|p| parts.iter().filter_map(|x| p.pages[&page].map.reference(x.rep, x.index)).collect::<Vec<_>>());
    let shown = drawn.iter().filter(|x| h.s.doc().unwrap().entity(**x).is_some()).count();
    assert_eq!(shown, parts.len(), "each line of a cross is on the page");
    parts.len() / 2
}

fn point(h: &mut H, tag: &str, label: &str) -> ConnectionPointId {
    let doc = h.doc();
    let c = doc.components_tagged(tag)[0];
    doc.connection_points_of(c).find(|(_, t)| t.label.as_deref() == Some(label)).unwrap().0
}

#[test]
fn a_point_marked_not_used_is_not_listed_and_has_a_cross_while_nothing_is_on_it() {
    let mut h = H::new(0x0002_1103);
    place(&mut h, "coil", (100.0, 200.0));
    place(&mut h, "coil", (150.0, 200.0));
    let open = open_points(&mut h);
    assert!(open >= 4);
    let v = h.run("pointnotused", json!({"device": "-K01", "point": "A2"})).unwrap();
    // The cross is on the point where the symbol stands on the page.
    let (page, a2) = (h.first_page(), point(&mut h, "-K01", "A2"));
    let at = ecad_model::connectivity::derive::connection_point_position(&h.doc(), page, a2).unwrap();
    for part in crosses_on_page(&h.doc(), page) {
        let ecad_electrical::references::devices::table::Shape::Line(a, b) = part.shape else { panic!("a line") };
        assert!(at.dist(ecad_model::Pt::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)) < 1e-9, "{a:?} {b:?} about {at:?}");
    }
    assert_eq!((&v["point"], &v["not_used"]), (&json!("-K01:A2"), &json!(true)));
    assert_eq!((open_points(&mut h), crosses(&mut h)), (open - 1, 1));
    // A wire there is a wire as any other, and the mark is back when it goes.
    let (a, b) = (point(&mut h, "-K01", "A2"), point(&mut h, "-K02", "A2"));
    let w = h.run("connectpoints", json!({"from": a.hex(), "to": b.hex()})).unwrap();
    assert_eq!((open_points(&mut h), crosses(&mut h)), (open - 2, 0), "{w}");
    let e = h.run("pointnotused", json!({"device": "-K02", "point": "A2"})).unwrap_err();
    assert!(e.contains("-K02:A2"), "{e}");
    h.cmdline("u");
    assert_eq!(crosses(&mut h), 1);
    h.run("pointnotused", json!({"device": "-K01", "point": "A2", "not_used": false})).unwrap();
    assert_eq!((open_points(&mut h), crosses(&mut h)), (open, 0));
}

#[test]
fn a_terminals_point_has_one_cross_and_no_row() {
    let mut h = H::new(0x0002_1104);
    place(&mut h, "terminal_block", (100.0, 200.0));
    let open = open_points(&mut h);
    assert_eq!(open, 1);
    h.run("pointnotused", json!({"device": "-X01", "point": "1"})).unwrap();
    assert_eq!((open_points(&mut h), crosses(&mut h)), (0, 1));
}

#[test]
fn a_click_marks_a_point_and_a_second_click_clears_it() {
    let mut h = H::new(0x0002_1105);
    h.s.viewport_px = (1280.0, 800.0);
    place(&mut h, "coil", (100.0, 200.0));
    let at = ecad_model::connectivity::derive::connection_point_positions(&h.doc(), h.first_page());
    let t = point(&mut h, "-K01", "A1");
    let at = at.into_iter().find(|(x, _, _)| *x == t).unwrap().2;
    let marked = |h: &mut H| h.doc().connection_points()[&t].not_used;
    h.cmdline(&format!("pointnotused {},{}", at.x, at.y));
    assert!(marked(&mut h));
    h.cmdline(&format!("{},{}", at.x, at.y));
    assert!(!marked(&mut h));
}
