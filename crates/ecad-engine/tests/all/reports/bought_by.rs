//! How a part is bought, said on its rows of the BOM: each, by the metre, or by the pack (docs/user/reports.md, "Each, by the
//! metre or by the pack").

use super::consumables::bom;
use crate::common::H;

use ecad_electrical::reports::{BomRow, Group};
use serde_json::{Value, json};

/// The rows of the parts `numbers`, as a command names them.
fn rows(h: &mut H, numbers: &[&str]) -> Value {
    let named = |r: &BomRow| numbers.contains(&r.manufacturer_part_no.as_deref().unwrap_or(r.description.as_deref().unwrap_or_default()));
    let ids = bom(h, Group::Part).into_iter().filter(named).map(|r| r.id.unwrap()).collect::<Vec<_>>();
    assert_eq!(ids.len(), numbers.len());
    serde_json::to_value(ids).unwrap()
}

/// The Qty, the Order qty and the pack sizes of `number`'s row.
fn said(h: &mut H, number: &str) -> [String; 3] {
    let named = |r: &BomRow| r.manufacturer_part_no.as_deref().or(r.description.as_deref()) == Some(number);
    let r = bom(h, Group::Part).into_iter().find(named).unwrap();
    [r.qty_text(), r.order_text(), r.pack_size.to_string()]
}

/// A device with a main part and an accessory, a second device with the accessory's part as its own, and two items, one with
/// no part number.
fn project(serial: u64) -> H {
    let mut h = H::new(serial);
    let mut device = |tag: &str, pn: &str, at: u32| {
        h.run("place", json!({"symbol": "coil", "at": [at, 150], "tag": tag})).unwrap();
        h.run("partset", json!({"device": tag, "manufacturer": "Generic", "manufacturer_part_no": pn})).unwrap();
    };
    device("K1", "CT-9", 40);
    device("K2", "AB-1", 80);
    h.run("partline", json!({"device": "K1", "add": {"manufacturer": "Generic", "manufacturer_part_no": "AB-1", "qty": 2}})).unwrap();
    h.run("bomitem", json!({"description": "Sleeve", "manufacturer": "Generic", "manufacturer_part_no": "SL-3", "qty": 7})).unwrap();
    h.run("bomitem", json!({"description": "Runtime licence", "qty": 12})).unwrap();
    h
}

#[test]
fn a_part_is_bought_each_by_the_metre_or_by_the_pack_on_one_row_or_several() {
    let mut h = project(0x92_01);
    let all = rows(&mut h, &["CT-9", "AB-1", "SL-3", "Runtime licence"]);
    let head = h.head();
    h.run("bought", json!({"row": all, "by": "pack", "pack_size": 5})).unwrap();
    assert_eq!(h.head(), head + 1, "one step for all of them");
    assert_eq!(said(&mut h, "CT-9"), ["1", "1 pack of 5", "5"], "its Qty is what the design needs");
    assert_eq!(said(&mut h, "AB-1"), ["3", "1 pack of 5", "5"], "wherever the part is used");
    assert_eq!(said(&mut h, "SL-3"), ["7", "2 packs of 5", "5"]);
    assert_eq!(said(&mut h, "Runtime licence"), ["12", "3 packs of 5", "5"], "an item with no part number too");

    // By the metre there is no pack size.
    let one = rows(&mut h, &["AB-1"]);
    h.run("bought", json!({"row": one, "by": "m"})).unwrap();
    assert_eq!(said(&mut h, "AB-1"), ["3 m", "3 m", ""]);
    let one = rows(&mut h, &["AB-1"]);
    h.run("bought", json!({"row": one, "by": "pack", "pack_size": "100"})).unwrap();
    assert_eq!(said(&mut h, "AB-1"), ["3 m", "1 \u{d7} 100 m", "100"], "a reel: its Qty is still a length");
    let one = rows(&mut h, &["AB-1"]);
    h.run("bought", json!({"row": one, "by": "each"})).unwrap();
    assert_eq!(said(&mut h, "AB-1"), ["3", "3", ""]);
    let head = h.head();
    let one = rows(&mut h, &["AB-1"]);
    h.run("bought", json!({"row": one, "by": "each"})).unwrap();
    assert_eq!(h.head(), head, "it is bought so already");
}

#[test]
fn a_pack_size_is_for_the_pack_alone_and_an_order_is_for_several_rows() {
    let mut h = project(0x92_02);
    let one = rows(&mut h, &["SL-3"]);
    let why = |h: &mut H, p: Value| h.run("bought", p).unwrap_err().to_string();
    assert!(why(&mut h, json!({"row": one, "by": "pack"})).contains("how many are in a pack"));
    assert!(why(&mut h, json!({"row": one, "by": "m", "pack_size": 5})).contains("bought by the pack"));
    // Half a metre is no whole piece.
    h.run("bought", json!({"row": one, "by": "m"})).unwrap();
    let item = h.doc().loose_parts().iter().find(|(_, p)| p.part.manufacturer_part_no() == Some("SL-3")).map(|(id, _)| id.hex()).unwrap();
    h.run("bomitem", json!({"item": item, "set": {"qty": "2.5"}})).unwrap();
    let one = rows(&mut h, &["SL-3"]);
    assert!(why(&mut h, json!({"row": one, "by": "each"})).contains("whole"));

    let two = rows(&mut h, &["CT-9", "AB-1"]);
    let head = h.head();
    h.run("bomorder", json!({"row": two, "order": "10"})).unwrap();
    assert_eq!(h.head(), head + 1);
    assert_eq!((&said(&mut h, "CT-9")[1], &said(&mut h, "AB-1")[1]), (&"10".to_string(), &"10".to_string()));
    h.run("bomorder", json!({"row": two, "order": null})).unwrap();
    assert_eq!(said(&mut h, "AB-1")[1], "3");
}
