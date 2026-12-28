//! On the demo project, what feeds a slot: its node's backplane is no second supply beside the one it is wired to, and
//! two supplies wired to one slot still are.

use crate::checks::miswired::Drawn;
use crate::pages::project_panel::doc;
use ecad_electrical::checks::Kind;
use ecad_model::DeviceId;
use serde_json::json;

/// Where point `label` of device `c` is drawn, on any page.
fn at(d: &mut Drawn, c: DeviceId, label: &str) -> [f64; 2] {
    let doc = doc(&mut d.h);
    let id = doc.connection_points_of(c).find(|(_, p)| p.label.as_ref().is_some_and(|l| l.as_str() == label)).unwrap().0;
    let page = *doc.page_order().last().unwrap();
    let p = ecad_model::connectivity::derive::connection_point_positions(&doc, page).into_iter().find(|(t, _, _)| *t == id).unwrap().2;
    [p.x, p.y]
}

#[test]
fn a_slot_on_its_own_supply_and_its_nodes_backplane_has_one_supply() {
    let mut d = Drawn::new("slot-supply");
    let id = |v: serde_json::Value| DeviceId::parse(v["device"].as_str().unwrap()).unwrap();
    let cpu = d.place("plccpu", "N90", [40.0, 120.0]);
    let node = DeviceId::parse(cpu["node"].as_str().unwrap()).unwrap();
    let slot = id(d.place("plcdq", "A91", [140.0, 120.0]));
    d.run("plcslot", json!({"slot": slot.hex(), "node": node.hex(), "slot_number": 3}));
    for (k, v) in [("rating.backplane_current_drawn", "120 mA"), ("current_drawn", "2 A")] {
        d.run("setprop", json!({"device": slot.hex(), "key": k, "value": v}));
    }
    let fed = at(&mut d, slot, "L+");
    d.place("psu", "G90", [fed[0], 260.0]);
    d.live(&[[fed[0], 255.0], fed], "24V");
    let before = d.rows(Kind::PowerTwoSources);
    assert!(before.iter().all(|r| !r.contains("-N90S03")), "one supply and a backplane: {before:?}");

    // A second supply wired to the same slot is said, by the two supplies' names alone.
    d.place("psu", "G91", [fed[0] + 40.0, 260.0]);
    d.live(&[[fed[0] + 40.0, 255.0], [fed[0] + 40.0, 240.0], [fed[0], 240.0]], "24V");
    let rows = d.rows(Kind::PowerTwoSources);
    let row = rows.iter().find(|r| r.contains("-N90S03")).unwrap_or_else(|| panic!("{rows:?}"));
    assert!(row.contains("-G90") && row.contains("-G91") && !row.replace("-N90S03", "").contains("-N90"), "{row}");
}
