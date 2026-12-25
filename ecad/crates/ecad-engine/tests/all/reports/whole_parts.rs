//! One part with all its fields wherever a part is held (docs/user/reports.md, "Part lines" and "Items"): a device's main
//! part and accessories, a connector's halves, a loose item, a strip's parts.

use crate::common::H;
use serde_json::{Value, json};

/// The BOM's rows that buy `pn`.
fn rows(h: &mut H, pn: &str) -> Vec<Value> {
    let all = h.run("bom", json!({"group": "part", "limit": 500})).unwrap()["rows"].as_array().unwrap().clone();
    all.into_iter().filter(|r| r["part_number"] == pn).collect()
}

/// The one row that buys `pn`.
fn row(h: &mut H, pn: &str) -> Value {
    let mut found = rows(h, pn);
    assert_eq!(found.len(), 1, "{pn}: {found:?}");
    found.remove(0)
}

/// -K01, bought as CT-9A and described on the device alone, with accessories.
fn contactor(seed: u64, accessories: Value) -> H {
    let mut h = H::new(seed);
    h.run("place", json!({"symbol": "coil", "at": [40, 150], "tag": "K01"})).unwrap();
    h.run("setprop", json!({"device": "-K01", "key": "description", "value": "Pump contactor"})).unwrap();
    h.run("partset", json!({"device": "-K01", "made_by": {"company": "Generic", "part_number": "CT-9A"}, "bought_from": {"company": "Shop"}}))
        .unwrap();
    h.run("partline", json!({"device": "-K01", "add": accessories})).unwrap();
    h
}

#[test]
fn an_accessory_and_the_main_part_change_places_and_the_bom_buys_the_same() {
    let mut h = contactor(6201, json!([{"part_number": "AB-1", "description": "Aux block", "qty": 2, "pack": "5"}, {"part_number": "AB-2"}]));
    let buys = |h: &mut H| {
        ["CT-9A", "AB-1", "AB-2"].map(|pn| {
            let r = row(h, pn);
            [&r["qty"], &r["description"], &r["supplier"], &r["pack"]].map(ToString::to_string)
        })
    };
    let before = buys(&mut h);
    let said = h.run("partline", json!({"device": "-K01", "line": 1, "main": true})).unwrap();
    assert_eq!(said["lines"], json!([0, 1]), "{said}");
    let doc = h.cfg(|p| p.ledger.document().clone());
    let d = doc.devices().values().next().unwrap();
    assert_eq!(d.part_number(), Some("AB-1"));
    assert_eq!(d.accessories.iter().map(|a| a.line.part_number().unwrap()).collect::<Vec<_>>(), ["CT-9A", "AB-2"], "in its place");
    assert_eq!(buys(&mut h), before);
    // The same call puts them back.
    h.run("partline", json!({"device": "-K01", "line": 1, "main": true})).unwrap();
    assert_eq!(h.cfg(|p| p.ledger.document().devices().values().next().unwrap().part_number().map(str::to_string)).as_deref(), Some("CT-9A"));
    // With no main part, the line only moves up.
    h.run("partset", json!({"device": "-K01", "remove": true})).unwrap();
    h.run("partline", json!({"device": "-K01", "line": 1, "main": true})).unwrap();
    assert_eq!(h.cfg(|p| p.ledger.document().devices().values().next().unwrap().accessories.len()), 1);
    assert!(h.run("partline", json!({"device": "-K01", "line": 7, "main": true})).is_err());
}
