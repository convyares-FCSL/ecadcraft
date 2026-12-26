//! A wire between two enclosures that is in no cable, on the demo: the row comes and goes with the locations, the
//! enclosures and the cable, and the demo itself has none.

use serde_json::json;

use crate::canvas::mouse::Deltas;
use crate::pages::project_panel::doc;
use crate::wires::rating::H;
use crate::wires::volt_drop::{demo, device, rows, run, wire};

const KIND: &str = "wire-between-enclosures";

/// The page point of the only connection point `label` of device `tag`.
fn point(h: &mut H, tag: &str, label: &str) -> ecad_model::Pt {
    let c = device(h, tag);
    let d = doc(h);
    let (rep, r) = d.representations_of(ecad_model::Subject::Device(c)).next().unwrap();
    let at = ecad_model::connectivity::derive::connection_point_positions(&d, r.page);
    let on = |t: &ecad_model::ConnectionPointId| d.connection_points()[t].label.as_deref() == Some(label);
    at.iter().find(|(t, r, _)| *r == rep && on(t)).map(|(_, _, at)| *at).unwrap()
}

#[test]
fn the_row_comes_and_goes_with_locations_enclosures_and_the_cable() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    assert!(rows(h, KIND).is_empty(), "the demo's wires stay in their enclosures: {:?}", rows(h, KIND));

    let page = run(h, "newpage", json!({"title": "Two enclosures"}))["page"].clone();
    run(h, "openpage", json!({"page": page}));
    for (tag, x) in [("H95", 100.0), ("H96", 200.0)] {
        run(h, "place", json!({"symbol": "lamp", "at": [x, 100.0], "tag": tag}));
    }
    let (a, b) = (point(h, "H95", "X1"), point(h, "H96", "X1"));
    run(h, "wire", json!({"points": [[a.x, a.y], [a.x, 175.0], [b.x, 175.0], [b.x, b.y]]}));
    let (one, two) = (device(h, "H95").hex(), device(h, "H96").hex());
    let at = |h: &mut H, device: &str, l: &str| run(h, "setlocation", json!({"device": device, "value": l}));
    at(h, &one, "+CP1");
    at(h, &two, "+CP2");
    assert!(rows(h, KIND).is_empty(), "+CP2 has no enclosure");

    run(h, "enclosure", json!({"location": "+CP2", "size": "600x800x250"}));
    let row = rows(h, KIND);
    assert!(
        matches!(row.as_slice(), [r] if r.contains("-H95:X1 in +CP1") && r.contains("-H96:X1 in +CP2")
            && r.ends_with("is in no cable: put it in a cable, or correct a location")),
        "{row:?}"
    );

    // A name in the row that changes.
    run(h, "designationedit", json!({"aspect": "location", "code": "+CP2", "to": "+CP7"}));
    assert!(matches!(rows(h, KIND).as_slice(), [r] if r.contains("-H96:X1 in +CP7")), "{:?}", rows(h, KIND));
    run(h, "setprop", json!({"device": two, "key": "tag", "value": "H97"}));
    assert!(matches!(rows(h, KIND).as_slice(), [r] if r.contains("-H97:X1 in +CP7")), "{:?}", rows(h, KIND));

    // The door of the first, then back, then in a cable, then not.
    at(h, &two, "+CP1+DOOR");
    assert!(rows(h, KIND).is_empty(), "{:?}", rows(h, KIND));
    at(h, &two, "+CP7");
    assert_eq!(rows(h, KIND).len(), 1);
    run(h, "cableslash", json!({"from": [a.x - 1.0, 170.0], "to": [a.x + 1.0, 170.0]}));
    let w = wire(h, "H95:X1", "H97:X1");
    assert!(!doc(h).cables_of(w).is_empty(), "the slash puts it in a cable");
    assert!(rows(h, KIND).is_empty(), "{:?}", rows(h, KIND));
    run(h, "undo", json!({}));
    assert_eq!(rows(h, KIND).len(), 1);

    // The tree of locations: under the first, with its own enclosure still another.
    run(h, "designationmove", json!({"aspect": "location", "from": "+CP7", "parent": "+CP1"}));
    assert!(matches!(rows(h, KIND).as_slice(), [r] if r.contains("in +CP1+CP7")), "{:?}", rows(h, KIND));
}
