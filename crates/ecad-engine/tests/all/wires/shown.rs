//! `showonpage`: a potential, the open ends or a device's symbols picked out over the pages.

use crate::common::{H, place};
use ecad_engine::pointer::shown::{OnPage, on_page};
use serde_json::json;

fn shown(h: &mut H) -> OnPage {
    let page = h.first_page();
    h.p(|p| on_page(p, page))
}

#[test]
fn a_potential_the_open_ends_and_a_devices_symbols_are_picked_out_and_follow_an_edit() {
    let mut h = H::new(0x0002_1112);
    place(&mut h, "coil", (100.0, 200.0));
    place(&mut h, "coil", (150.0, 200.0));
    let head = h.head();
    // Open ends: what Checks lists, one ring each, and one fewer once a point is marked not used.
    let v = h.run("showonpage", json!({"what": "open_ends"})).unwrap();
    assert_eq!(v["pages"][0]["count"], 4, "{v}");
    assert_eq!((shown(&mut h).ends.len(), h.head()), (4, head), "nothing is recorded");
    h.run("pointnotused", json!({"device": "-K01", "point": "A2"})).unwrap();
    assert_eq!(shown(&mut h).ends.len(), 3);
    // A line on a coil's point: open where the line ends, no longer at the point.
    h.run("wire", json!({"points": [[100, 205], [100, 230]], "potential": "24V"})).unwrap();
    assert_eq!(shown(&mut h).ends.len(), 3);
    // A potential, by name and from the selected line; another potential's lines are left alone.
    h.run("wire", json!({"points": [[150, 205], [150, 230]], "potential": "0V"})).unwrap();
    h.run("wire", json!({"points": [[200, 200], [200, 230]], "potential": "24V"})).unwrap();
    let v = h.run("showonpage", json!({"what": "potential", "potential": "24v"})).unwrap();
    assert_eq!((v["pages"][0]["count"].clone(), shown(&mut h).lines.len()), (json!(2), 2), "{v}");
    let line = h.doc().routes().iter().find(|(_, r)| r.points[0].x == 150.0).map(|(r, _)| *r).unwrap();
    let page = h.first_page();
    let handles = h.p(|p| ecad_engine::checks::handles_of(p, page, ecad_electrical::checks::Object::Route(line)));
    h.s.set_selection(handles);
    let v = h.run("showonpage", json!({"what": "potential"})).unwrap();
    assert!(v["message"].as_str().unwrap().starts_with("0V: 1 line on page"), "{v}");
    // A device's symbols, and off again.
    h.s.set_selection(Vec::new());
    assert_eq!(h.run("showonpage", json!({"what": "symbols"})).unwrap_err(), "Select a symbol of the device first.");
    h.run("showonpage", json!({"what": "symbols", "device": "-K02"})).unwrap();
    let now = shown(&mut h);
    assert_eq!((now.symbols.len(), now.lines.len(), now.ends.len()), (1, 0, 0));
    h.run("showonpage", json!({"what": "nothing"})).unwrap();
    assert_eq!(shown(&mut h), OnPage::default());
}
