//! A device drawn with more than one main symbol (docs/user/devices.md, "Additional main symbols"): a
//! heater with its sensor drawn apart, an earth bar drawn at several points. The extra drawing is stored
//! as an additional main symbol; the device stays one device with one BOM line, its contacts hang under
//! its main symbol, and a label it already has is the same point.

use crate::common::{H, id};
use ecad_electrical::symbols::reps;
use ecad_model::{DeviceId, PartRole, RepresentationId};
use serde_json::{Value, json};

fn place(h: &mut H, params: Value) -> Value {
    h.run("place", params).unwrap()
}

fn role(h: &mut H, r: RepresentationId) -> Option<PartRole> {
    h.doc().representations().get(&r).and_then(|x| x.role.part())
}

#[test]
fn a_heater_drawn_with_its_sensor_apart_is_one_device_with_one_bom_line() {
    let mut h = H::new(7201);
    let e = place(&mut h, json!({"symbol": "heater", "at": [100, 200]}));
    let c: DeviceId = id(&e, "device");
    let main: RepresentationId = id(&e, "representation");
    h.run("partset", json!({"device": c.hex(), "made_by": {"part_number": "HT-1"}})).unwrap();
    let s = place(&mut h, json!({"symbol": "tc", "at": [300, 200], "device": c.hex()}));
    assert_eq!((s["additional"].as_bool(), s["joined"].as_bool()), (Some(true), Some(true)));
    let extra: RepresentationId = id(&s, "representation");
    assert_eq!((role(&mut h, main), role(&mut h, extra)), (Some(PartRole::Head), Some(PartRole::Additional)));
    assert_eq!(reps::main_symbol(&h.doc(), c), Some(main), "the first drawing stays the main one");
    let bom = h.run("bom", json!({})).unwrap();
    let tag = s["tag"].as_str().unwrap().to_string();
    let lines = bom["rows"].as_array().unwrap().iter().filter(|r| r["tags"].as_str().is_some_and(|t| t.split([',', ' ']).any(|x| x == tag))).count();
    assert_eq!(lines, 1, "one BOM line for {tag}: {bom}");
}

#[test]
fn a_contact_hangs_under_the_main_symbol_not_an_additional_one() {
    let mut h = H::new(7202);
    let k = place(&mut h, json!({"symbol": "coil", "at": [100, 200]}));
    let c: DeviceId = id(&k, "device");
    let main: RepresentationId = id(&k, "representation");
    // The coil drawn again before it on the page: still not the main one.
    place(&mut h, json!({"symbol": "coil", "at": [20, 260], "device": c.hex()}));
    let no: RepresentationId = id(&place(&mut h, json!({"symbol": "no", "at": [200, 200], "device": c.hex()})), "representation");
    assert_eq!(reps::parent(&h.doc(), no), Some(main));
    assert_eq!(reps::heads(&h.doc(), c), [main], "an additional main symbol is no second head");
}

#[test]
fn an_earth_bar_drawn_at_two_points_is_the_same_point() {
    let mut h = H::new(7203);
    h.run(
        "symbolnew",
        json!({
            "name": "Earth bar", "key": "pebar",
            "graphics": [{"kind": "line", "a": [-5, 0], "b": [5, 0]}],
            "points": [{"key": "PE", "label": "PE", "at": [0, 0]}],
            "slots": [{"text": "tag", "at": [0, 4]}],
            "defaults": {"prefix": "PE"},
        }),
    )
    .unwrap();
    let a = place(&mut h, json!({"symbol": "pebar", "at": [100, 100], "tag": "PE1"}));
    let c: DeviceId = id(&a, "device");
    let b = place(&mut h, json!({"symbol": "pebar", "at": [100, 300], "tag": "PE1"}));
    assert_eq!((id::<DeviceId>(&b, "device"), b["additional"].as_bool()), (c, Some(true)));
    let extra: RepresentationId = id(&b, "representation");
    let doc = h.doc();
    let points: Vec<_> = doc.connection_points_of(c).map(|(t, _)| t).collect();
    assert_eq!(points.len(), 1, "one point, shown twice");
    assert_eq!(doc.representations()[&extra].connection_points.keys().copied().collect::<Vec<_>>(), points);
}

#[test]
fn mainsymbol_swaps_the_main_drawing_and_checks_offer_it_when_the_main_one_is_gone() {
    let mut h = H::new(7204);
    let k = place(&mut h, json!({"symbol": "coil", "at": [100, 200]}));
    let c: DeviceId = id(&k, "device");
    let first: RepresentationId = id(&k, "representation");
    let second: RepresentationId = id(&place(&mut h, json!({"symbol": "coil", "at": [300, 200], "device": c.hex()})), "representation");
    // Only an additional main symbol can be made the main one.
    assert!(h.run("mainsymbol", json!({"representation": first.hex()})).is_err());
    h.run("mainsymbol", json!({"representation": second.hex()})).unwrap();
    assert_eq!((role(&mut h, first), role(&mut h, second)), (Some(PartRole::Additional), Some(PartRole::Head)));
    assert_eq!(reps::main_symbol(&h.doc(), c), Some(second));
    // The main one deleted: a Checks row offers the additional one.
    let (page, item) = {
        let d = h.doc();
        (d.representations()[&second].page, d.representations()[&second].items[0])
    };
    let handle = h.handle_of(page, item);
    h.run("erase", json!({"handles": [handle.hex()]})).unwrap();
    let rows = h.run("checks", json!({"kinds": ["additional-alone"], "limit": 10})).unwrap();
    assert_eq!(rows["checks"].as_array().map(Vec::len), Some(1), "{rows}");
    h.run("mainsymbol", json!({"representation": first.hex()})).unwrap();
    assert_eq!(role(&mut h, first), Some(PartRole::Head));
}
