//! docs/user/cables.md, "Cores of more than one size": the size of a core is the one read wherever a core's size is read.

use ecad_model::{CableId, Document, WireId};
use serde_json::{Value, json};

use crate::common::{H, id};

/// A motor cable of six cores of 2.5, two of them on wires between the strips `-X01` and `-X02`: the cable and those wires.
fn motor(seed: u64) -> (H, CableId, [WireId; 2]) {
    let mut h = H::new(seed);
    for (y, x1, x2) in [(0.0, "-X01", "-X02"), (20.0, "-X03", "-X04")] {
        h.run("place", json!({"symbol": "terminal_block", "at": [0, y], "tag": x1})).unwrap();
        h.run("place", json!({"symbol": "terminal_block", "at": [120, y], "tag": x2})).unwrap();
    }
    let mut wire = |y: i32| -> WireId { id(&h.run("wire", json!({"points": [[0, y], [120, y]]})).unwrap(), "wire") };
    let wires = [wire(0), wire(20)];
    let k: CableId = id(&h.run("cablenew", json!({"tag": "-W01", "cores": "6G2.5"})).unwrap(), "cable");
    h.run("cableadd", json!({"cable": k.hex(), "wires": wires.map(|w| w.hex()), "cores": ["1", "4"]})).unwrap();
    (h, k, wires)
}

fn size(h: &mut H, cores: Value, size: Value) -> Value {
    h.run("coreedit", json!({"cable": "-W01", "cores": cores, "size": size})).unwrap()
}

/// Each core and its size, as `cablecores` says them.
fn sizes(h: &mut H, k: CableId) -> Vec<String> {
    let v = h.run("cablecores", json!({"cable": k.hex()})).unwrap();
    let one = |c: &Value| format!("{} {}", c["label"].as_str().unwrap_or("-"), c["size"].as_str().unwrap_or("-"));
    v["cores"].as_array().unwrap().iter().map(one).collect()
}

/// The cable's row, its cores in the schedule's file and its wires in the wire list, kept and built afresh alike.
fn lists(h: &mut H, k: CableId) -> (Option<String>, String, Vec<Option<String>>) {
    h.cfg(|p| {
        let doc: Document = p.ledger.document().clone();
        let built = ecad_electrical::reports::kept::ReportModels::build_with(&doc, &ecad_engine::styles::draw::LOOK);
        let kept = p.reports();
        let csv = format!("{:?}", kept.cable_schedule_csv());
        assert_eq!(csv, format!("{:?}", built.cable_schedule_csv()));
        assert_eq!(format!("{:?}", kept.cable_row(k)), format!("{:?}", built.cable_row(k)));
        let of_wires = |m: &ecad_electrical::reports::kept::ReportModels| m.wires().iter().map(|w| w.as_core.size.clone()).collect::<Vec<_>>();
        assert_eq!(of_wires(kept), of_wires(&built));
        (kept.cable_row(k).and_then(|r| r.kind.clone()), csv, of_wires(kept))
    })
}

#[test]
fn two_cores_of_a_motor_cable_are_thinner_wherever_a_size_is_read() {
    let (mut h, k, [_, second]) = motor(0x33_0104);
    assert_eq!(lists(&mut h, k).0.as_deref(), Some("6G2.5"));
    let head = h.head();
    size(&mut h, json!(["4", "5"]), json!("1.5"));
    assert_eq!(h.head(), head + 1, "one step for both");
    assert_eq!(sizes(&mut h, k), ["1 2.5", "2 2.5", "3 2.5", "4 1.5", "5 1.5", "GNYE 2.5"]);
    let (kind, _, mut wires) = lists(&mut h, k);
    wires.sort();
    assert_eq!(kind.as_deref(), Some("4G2.5+2x1.5"));
    assert_eq!(wires, [Some("1.5".to_string()), Some("2.5".to_string())]);
    assert_eq!(ecad_electrical::cables::kind_words(&h.doc(), k).as_deref(), Some("4G2.5+2x1.5"), "beside its slash");

    // A size on the core's wire gives way to the one typed for the core.
    h.run("setprop", json!({"wire": second.hex(), "key": "size", "value": "1"})).unwrap();
    assert_eq!(sizes(&mut h, k)[3], "4 1");
    lists(&mut h, k);
    size(&mut h, json!(["4"]), json!(0.75));
    assert_eq!(sizes(&mut h, k)[3], "4 0.75");
    assert_eq!(h.doc().wires()[&second].size, None);
    assert_eq!(lists(&mut h, k).0.as_deref(), Some("4G2.5+1x0.75+1x1.5"));

    // One size typed for the cable is every core's; a core given one after that has its own until it is as the cable again.
    h.run("cableedit", json!({"cable": "-W01", "set": {"cores": "6G4"}})).unwrap();
    assert_eq!(sizes(&mut h, k), ["1 4", "2 4", "3 4", "4 4", "5 4", "GNYE 4"]);
    size(&mut h, json!(["4", "5"]), json!("1.5"));
    assert_eq!(sizes(&mut h, k), ["1 4", "2 4", "3 4", "4 1.5", "5 1.5", "GNYE 4"]);
    size(&mut h, json!(["4", "5"]), Value::Null);
    assert_eq!(sizes(&mut h, k), ["1 4", "2 4", "3 4", "4 4", "5 4", "GNYE 4"]);
    assert_eq!(lists(&mut h, k).0.as_deref(), Some("6G4"));
    assert_eq!(size(&mut h, json!(["4"]), Value::Null)["changed"], json!(false));
    h.run("coreedit", json!({"cable": "-W01", "cores": ["1"], "size": "thick"})).unwrap_err();
    h.run("coreedit", json!({"cable": "-W01", "cores": ["1"]})).unwrap_err();
    h.check();
}

/// The name of a cable type stays, with the cores by size after it; a type of two sizes says them once.
#[test]
fn a_cable_type_with_cores_of_two_sizes_keeps_its_name() {
    let (mut h, k, _) = motor(0x33_0105);
    let ty = h.run("setstyle", json!({"catalogue": "cable", "new": true, "name": "Motor cable", "fields": {"cores": "6G2.5"}})).unwrap();
    h.run("setprop", json!({"cable": k.hex(), "key": "cable_type", "value": ty["id"]})).unwrap();
    assert_eq!(lists(&mut h, k).0.as_deref(), Some("Motor cable"));
    size(&mut h, json!(["4", "5"]), json!("1.5"));
    assert_eq!(lists(&mut h, k).0.as_deref(), Some("Motor cable (4G2.5+2x1.5)"));
    h.run("setstyle", json!({"catalogue": "cable", "id": ty["id"], "rename": "Motor 4G2.5+2x1.5"})).unwrap();
    assert_eq!(lists(&mut h, k).0.as_deref(), Some("Motor 4G2.5+2x1.5"));
}

/// docs/user/checks/nets.md, "Wire of a size its terminal or ferrule does not take".
#[test]
fn a_terminal_that_does_not_take_a_core_is_a_row() {
    let (mut h, k, _) = motor(0x33_0106);
    let rows = |h: &mut H, what: &str| -> usize {
        h.checks_as_built(what);
        h.run("checks", json!({"kinds": ["wire-size-not-taken"]})).unwrap()["checks"].as_array().unwrap().len()
    };
    assert_eq!(rows(&mut h, "no part says what it takes"), 0);
    h.run("strippart", json!({"project": true, "item": "terminal_block", "wire_sizes": "0.14-1.5"})).unwrap();
    assert_eq!(rows(&mut h, "both cores of 2.5 at both ends"), 4);
    size(&mut h, json!(["4"]), json!("1.5"));
    assert_eq!(rows(&mut h, "one core is thin enough"), 2);
    size(&mut h, json!(["4"]), Value::Null);
    assert_eq!(rows(&mut h, "as the cable again"), 4);
    let ty = h.run("setstyle", json!({"catalogue": "cable", "new": true, "name": "Thin", "fields": {"size": "1.5"}})).unwrap();
    h.run("cableedit", json!({"cable": "-W01", "set": {"cores": "6"}})).unwrap();
    h.run("setprop", json!({"cable": k.hex(), "key": "cable_type", "value": ty["id"]})).unwrap();
    assert_eq!(rows(&mut h, "the cable type's size"), 0);
    h.run("setstyle", json!({"catalogue": "cable", "id": ty["id"], "fields": {"size": "4"}})).unwrap();
    assert_eq!(rows(&mut h, "the cable type's size changed"), 4);
}
