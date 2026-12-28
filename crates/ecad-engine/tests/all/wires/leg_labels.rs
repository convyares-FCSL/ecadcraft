//! A text cable on a wire with several long legs prints its text on each of them; a wire with no long leg prints it once, on
//! its longest. `textplace` places or resets each by its leg.

use ecad_electrical::wires::labels::Which;
use ecad_model::{PageId, Pt, RouteId};
use serde_json::json;

use crate::common::{H, id};

/// A wire between two device points drawn along `via`, made a text cable's only core.
fn text_cable(h: &mut H, via: &[(f64, f64)]) -> (PageId, RouteId) {
    let (a, b) = (via[0], via[via.len() - 1]);
    h.points_at(&[a, b]);
    let pts: Vec<_> = via.iter().map(|p| json!([p.0, p.1])).collect();
    let v = h.run("wire", json!({"points": pts})).unwrap();
    let route = id(&v, "route");
    h.run("setdefault", json!({"key": "wiring.cable_form", "value": "text"})).unwrap();
    h.run("cableslash", json!({"from": [via[0].0 - 3.0, via[0].1 + 10.0], "to": [via[0].0 + 3.0, via[0].1 + 10.0]})).unwrap();
    (h.first_page(), route)
}

fn texts_of(h: &mut H, page: PageId) -> Vec<ecad_electrical::wires::labels::WireLabel> {
    let d = h.doc();
    ecad_engine::wires::draw::labels_on_page(&d, page)
        .into_iter()
        .filter(|l| l.text.contains(" / ") || l.text.starts_with('W') || l.text.starts_with('-'))
        .collect()
}

#[test]
fn a_text_cable_prints_on_each_long_leg_and_once_when_none_is_long() {
    // Two legs of 100 mm and a short one between: two texts, one on each long leg.
    let mut h = H::new(0x1e_90);
    let (page, _) = text_cable(&mut h, &[(0.0, 0.0), (0.0, 100.0), (30.0, 100.0), (30.0, 0.0)]);
    let on_long = texts_of(&mut h, page);
    assert_eq!(on_long.len(), 2, "{on_long:?}");
    assert!(on_long.iter().any(|l| l.at.x < 10.0) && on_long.iter().any(|l| l.at.x > 20.0), "one on each long leg");
    // Every leg under the threshold: one text.
    let mut h = H::new(0x1e_91);
    let (page, _) = text_cable(&mut h, &[(0.0, 0.0), (0.0, 40.0), (50.0, 40.0), (50.0, 0.0)]);
    let once = texts_of(&mut h, page);
    assert_eq!(once.len(), 1, "{once:?}");
    assert!(once[0].which == Which::Only);
}

#[test]
fn textplace_moves_and_resets_each_leg_by_its_number() {
    let mut h = H::new(0x1e_92);
    let (page, route) = text_cable(&mut h, &[(0.0, 0.0), (0.0, 100.0), (30.0, 100.0), (30.0, 0.0)]);
    let rep = {
        let d = h.doc();
        d.representations_on(page).find(|(_, r)| r.subject == ecad_model::Subject::Route(route)).map(|(k, _)| k).unwrap()
    };
    let before = texts_of(&mut h, page);
    let leg0 = before.iter().find(|l| l.which == Which::Leg(0)).unwrap().at;
    let leg2 = before.iter().find(|l| l.which == Which::Leg(2)).unwrap().at;
    // Move leg 2's text 30 mm down its leg; leg 0's stays.
    h.run("textplace", json!({"representation": rep.hex(), "kind": "wire_label", "leg": 2, "at": [30.0, 30.0]})).unwrap();
    let after = texts_of(&mut h, page);
    let (n0, n2) = (after.iter().find(|l| l.which == Which::Leg(0)).unwrap().at, after.iter().find(|l| l.which == Which::Leg(2)).unwrap().at);
    assert!(n0.dist(leg0) < 1e-6, "the other leg's text stays");
    assert!(n2.dist(leg2) > 5.0 && (n2.y - 30.0).abs() < 10.0, "leg 2's text moved to where it was asked: {leg2:?} -> {n2:?}");
    // Reset that leg: back to the automatic place; a leg with no such number is refused.
    h.run("textplace", json!({"representation": rep.hex(), "kind": "wire_label", "leg": 2, "reset": true})).unwrap();
    let back = texts_of(&mut h, page);
    assert!(back.iter().find(|l| l.which == Which::Leg(2)).unwrap().at.dist(leg2) < 1e-6);
    let said = h.run("textplace", json!({"representation": rep.hex(), "kind": "wire_label", "leg": 9, "at": [0.0, 0.0]})).unwrap_err();
    assert!(said.contains("no such leg"), "{said}");
    let _ = Pt::new(0.0, 0.0);
}
