//! What an accessory is (docs/reference/fields.md, "Part type"): a built-in kind or a name of one's own, set and read
//! through `partline`, kept for the next one by `customtype`'s **Save as type**, and a column of the BOM.

use crate::common::{H, id};
use serde_json::{Value, json};

/// Contactors -K01 and -K02, each with an accessory AB-1 (`-K01`'s line 1 takes two), and -K01's main part.
fn two_contactors(seed: u64) -> H {
    let mut h = H::new(seed);
    for (i, tag) in ["K01", "K02"].into_iter().enumerate() {
        let c = h.run("place", json!({"symbol": "coil", "at": [40 + 40 * i, 150], "tag": tag})).unwrap();
        let _: ecad_model::DeviceId = id(&c, "device");
        h.run("partset", json!({"device": tag, "manufacturer": "Generic", "manufacturer_part_no": "CT-9A"})).unwrap();
        h.run("partline", json!({"device": tag, "add": {"manufacturer": "Generic", "manufacturer_part_no": "AB-1", "qty": 2 - i}})).unwrap();
    }
    h
}

fn set(h: &mut H, tag: &str, value: Value) -> Result<Value, String> {
    h.run("partline", json!({"device": tag, "line": 1, "set": {"type": value}})).map_err(|e| e.to_string())
}

/// The type `partline` reads on line 1 of `tag`.
fn read(h: &mut H, tag: &str) -> Value {
    h.run("partline", json!({"device": tag})).unwrap()["devices"][0]["types"]["1"].clone()
}

fn bought(h: &mut H, more: Value) -> Vec<Value> {
    let mut p = json!({"group": "part", "limit": 100});
    p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    h.run("bom", p).unwrap()["rows"].as_array().unwrap().clone()
}

/// The checks as a person reads them.
fn checks(h: &mut H) -> String {
    h.run("checks", json!({"limit": 2000})).unwrap()["checks"].to_string()
}

#[test]
fn partline_sets_reads_and_clears_a_type_and_nothing_else_changes() {
    let mut h = two_contactors(9201);
    let (rows, asked) = (bought(&mut h, json!({})), checks(&mut h));
    assert_eq!(read(&mut h, "K01"), Value::Null);
    let said = set(&mut h, "K01", json!("contact_block")).unwrap();
    assert_eq!((&said["changed"], &said["types"]["1"]), (&json!(true), &json!("contact_block")), "{said}");
    set(&mut h, "K02", json!("custom:Brake")).unwrap();
    assert_eq!((read(&mut h, "K01"), read(&mut h, "K02")), (json!("contact_block"), json!("custom:Brake")));
    // A built-in's name is that built-in, however it is written.
    set(&mut h, "K02", json!("custom:Memory card")).unwrap();
    assert_eq!(read(&mut h, "K02"), "memory_card");
    assert_eq!(bought(&mut h, json!({})), rows, "a type changes no quantity and no row");
    assert_eq!(checks(&mut h), asked, "and no check asks for one");
    set(&mut h, "K01", Value::Null).unwrap();
    assert_eq!(read(&mut h, "K01"), Value::Null);
}

#[test]
fn an_unknown_type_is_refused_naming_the_types_there_are() {
    let mut h = two_contactors(9202);
    h.run("customtype", json!({"device": "K01", "line": 1, "save_as": "Brake"})).unwrap();
    let why = set(&mut h, "K02", json!("gizmo")).unwrap_err();
    for word in ["gizmo", "contact_block", "spare", "Brake", "custom:<name>"] {
        assert!(why.contains(word), "{word} in {why}");
    }
    assert_eq!(read(&mut h, "K02"), Value::Null, "nothing written");
}

#[test]
fn save_as_type_keeps_the_name_for_the_next_accessory() {
    let mut h = two_contactors(9203);
    let made = h.run("customtype", json!({"device": "K01", "line": 1, "save_as": "Brake"})).unwrap();
    assert_eq!(made["type"]["name"], "Brake", "{made}");
    assert_eq!(read(&mut h, "K01"), "custom:Brake");
    // The next one takes it by its name alone, in any case.
    set(&mut h, "K02", json!("brake")).unwrap();
    assert_eq!(read(&mut h, "K02"), "custom:Brake");
    let list = h.run("styles", json!({"catalogue": "parttype"})).unwrap();
    assert!(list.to_string().contains("\"Brake\""), "{list}");
    // One name, one type: neither a second Brake nor a second Fuse.
    for name in ["Brake", "Fuse", "Custom"] {
        assert!(h.run("customtype", json!({"device": "K02", "line": 1, "save_as": name})).is_err(), "{name}");
    }
    // The main part's type is no choice: it has no such line.
    assert!(h.run("customtype", json!({"device": "K02", "line": 0, "save_as": "Coil"})).is_err());
    // One step back takes the name off the list; the accessory it was saved from had none before it.
    h.run("undo", json!({})).unwrap();
    h.run("undo", json!({})).unwrap();
    assert_eq!(read(&mut h, "K01"), Value::Null);
    assert!(set(&mut h, "K02", json!("brake")).is_err());
}

#[test]
fn one_part_of_two_types_is_one_row_that_lists_both() {
    let mut h = two_contactors(9204);
    set(&mut h, "K01", json!("spare")).unwrap();
    set(&mut h, "K02", json!("custom:Brake")).unwrap();
    // CT-9A is -K01's and -K02's main part, and a spare of -K02's.
    h.run("partline", json!({"device": "K02", "add": {"manufacturer": "Generic", "manufacturer_part_no": "CT-9A", "type": "spare"}})).unwrap();
    assert!(bought(&mut h, json!({})).iter().all(|r| r.get("part_type").is_none()), "a column that is asked for");
    let types = |h: &mut H| -> Vec<(String, String, Value)> {
        let rows = bought(h, json!({"columns": ["part_type"]}));
        let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
        rows.iter().map(|r| (text(&r["manufacturer_part_no"]), text(&r["part_type"]), r["qty"].clone())).collect()
    };
    let rows = types(&mut h);
    assert!(rows.contains(&("AB-1".into(), "Spare, Brake".into(), json!(3))), "{rows:?}");
    assert!(rows.contains(&("CT-9A".into(), "Main part, Spare".into(), json!(3))), "{rows:?}");
    // Blank reads as Accessory, and the row follows the edit.
    set(&mut h, "K01", Value::Null).unwrap();
    assert!(types(&mut h).contains(&("AB-1".into(), "Accessory, Brake".into(), json!(3))));
}

/// The BOM's Part type cell of AB-1.
fn cell(h: &mut H) -> String {
    let rows = bought(h, json!({"columns": ["part_type"]}));
    rows.iter().find(|r| r["manufacturer_part_no"] == "AB-1").unwrap()["part_type"].as_str().unwrap().to_string()
}

#[test]
fn a_saved_type_renamed_or_deleted_is_followed_by_its_accessories_in_one_step() {
    let mut h = two_contactors(9205);
    // Typed on -K02 before it is saved from -K01: one name is one type.
    set(&mut h, "K02", json!("custom:brake")).unwrap();
    h.run("customtype", json!({"device": "K01", "line": 1, "save_as": "Brake"})).unwrap();
    assert_eq!(cell(&mut h), "Brake");
    let list = h.run("styles", json!({"catalogue": "parttype", "users": true})).unwrap();
    assert_eq!(list["styles"][0]["users"]["explicit"], 2, "{list}");

    h.run("setstyle", json!({"catalogue": "parttype", "name": "Brake", "rename": "Holding brake"})).unwrap();
    let both = |h: &mut H| (read(h, "K01"), read(h, "K02"));
    let named = |n: &str| (json!(format!("custom:{n}")), json!(format!("custom:{n}")));
    assert_eq!(both(&mut h), named("Holding brake"));
    assert_eq!(cell(&mut h), "Holding brake", "the kept BOM follows");
    h.run("undo", json!({})).unwrap();
    assert_eq!((both(&mut h), cell(&mut h)), (named("Brake"), "Brake".to_string()));
    h.run("redo", json!({})).unwrap();

    // Another edit of the line leaves the link.
    h.run("partline", json!({"device": "K01", "line": 1, "set": {"qty": 3}})).unwrap();
    h.run("setstyle", json!({"catalogue": "parttype", "name": "Holding brake", "rename": "Brake"})).unwrap();
    assert_eq!(both(&mut h), named("Brake"));

    // Deleted, they keep the name as their own, and nothing is missing.
    let asked = checks(&mut h);
    h.run("deletestyle", json!({"catalogue": "parttype", "name": "Brake"})).unwrap();
    assert_eq!((both(&mut h), cell(&mut h)), (named("Brake"), "Brake".to_string()));
    assert_eq!(checks(&mut h), asked);
    h.run("setstyle", json!({"catalogue": "parttype", "new": true, "name": "Clutch"})).unwrap();
    assert_eq!(both(&mut h), named("Brake"), "another type is not theirs");
    h.run("undo", json!({})).unwrap();
    h.run("undo", json!({})).unwrap();
    h.run("setstyle", json!({"catalogue": "parttype", "name": "Brake", "rename": "Stop"})).unwrap();
    assert_eq!(both(&mut h), named("Stop"), "undo gives the link back");
}

#[test]
fn a_deleted_type_can_give_its_accessories_another() {
    let mut h = two_contactors(9206);
    h.run("customtype", json!({"device": "K01", "line": 1, "save_as": "Brake"})).unwrap();
    h.run("setstyle", json!({"catalogue": "parttype", "new": true, "name": "Clutch"})).unwrap();
    h.run("deletestyle", json!({"catalogue": "parttype", "name": "Brake", "replace_with": "Clutch"})).unwrap();
    assert_eq!(read(&mut h, "K01"), "custom:Clutch");
}
