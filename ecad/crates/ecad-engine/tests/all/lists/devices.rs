//! A device list as devices: new, changed, the same and not read; one step to undo.

use ecad_model::{Device, DeviceType, Document};
use serde_json::{Value, json};

use crate::common::H;

/// Import `text` with `more` parameters.
pub(crate) fn import(h: &mut H, text: &str, more: Value) -> Result<Value, String> {
    let mut p = json!({"text": text});
    p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    h.run("importlist", p)
}

pub(crate) fn device<'a>(doc: &'a Document, tag: &str) -> &'a Device {
    doc.devices().values().find(|d| d.tag() == Some(tag)).unwrap_or_else(|| panic!("no {tag}"))
}

fn made_by(d: &Device) -> (Option<String>, Option<String>) {
    let r = d.main.as_deref().and_then(|m| m.made_by.clone());
    (r.as_ref().and_then(|r| r.company.as_ref().map(ToString::to_string)), r.and_then(|r| r.part_number.map(|n| n.to_string())))
}

pub(crate) fn state(r: &Value, row: u64) -> &str {
    let rows = r["rows"].as_array().unwrap();
    rows.iter().find(|x| x["row"] == row).and_then(|x| x["state"].as_str()).unwrap_or("none")
}

pub(crate) fn problem(r: &Value, row: u64) -> (String, String) {
    let rows = r["rows"].as_array().unwrap();
    let p = &rows.iter().find(|x| x["row"] == row).unwrap()["problems"][0];
    (p["column"].as_str().unwrap_or("").into(), p["words"].as_str().unwrap_or("").into())
}

#[test]
fn a_list_makes_undrawn_devices_in_one_step_and_undo_takes_them_all() {
    let mut h = H::new(1);
    let before = h.doc();
    let list = "Tag,Description,Location,Manufacturer,Manufacturer Part No,Type,Weight\n\
                M1,Feed pump,+PUMPS,Acme,AP-7,Motor3,12\n\
                =F1+CP1-B2,Level,,,,,\n";
    let seen = import(&mut h, list, json!({"dry_run": true})).unwrap();
    assert_eq!(h.doc(), before, "a preview writes nothing");
    assert_eq!((state(&seen, 2), state(&seen, 3)), ("new", "new"));
    assert!(seen["message"].as_str().unwrap().contains("G (Weight)"), "the column with no field is named: {}", seen["message"]);

    let head = h.head();
    let done = import(&mut h, list, json!({"based_on": seen["based_on"]})).unwrap();
    assert_eq!(done["rows"], seen["rows"], "what was previewed is what was written");
    assert_eq!(h.head(), head + 1);
    let doc = h.doc();
    let m = device(&doc, "-M01");
    assert_eq!(m.description.as_ref().unwrap().to_string(), "Feed pump");
    assert_eq!(made_by(m), (Some("Acme".into()), Some("AP-7".into())));
    assert!(matches!(m.device_type, DeviceType::Motor(_)) && m.definition.is_some(), "its symbol is set");
    assert!(m.location != Default::default());
    let b = device(&doc, "-B02");
    assert!(b.location != Default::default() && b.function != Default::default(), "a full designation says both");
    assert!(b.definition.is_none(), "no symbol was named: it is chosen when it is placed");
    assert_eq!(doc.representations().len(), before.representations().len(), "nothing is drawn");

    h.run("undo", json!({})).unwrap();
    assert_eq!(h.doc(), before);
}

#[test]
fn an_undrawn_device_from_a_list_is_placed_like_any_other() {
    let mut h = H::new(2);
    import(&mut h, "Tag,Type\nM1,Motor3\nX9,\n", json!({})).unwrap();
    h.run("place", json!({"device": "-M01", "at": [40, 40]})).unwrap();
    h.run("place", json!({"device": "-X09", "symbol": "lamp", "at": [80, 40]})).unwrap();
    let doc = h.doc();
    assert_eq!(doc.devices().len(), 2);
    let lamp = device(&doc, "-X09");
    assert!(lamp.definition.is_some() && lamp.device_type != DeviceType::General, "its first symbol says what it is");
    h.check();
}

#[test]
fn german_headings_semicolons_and_decimal_commas_are_read() {
    let mut h = H::new(3);
    let list = "\u{feff}Motorenliste Halle 2;;;;;\n\nBMK;Benennung;Schaltzeichen;Nennleistung (kW);Nennspannung;Nennstrom\n\
                M1;Rührwerk;motor3;0,75;400;1,9\nM2;Pumpe;motor3;7,5;400;15,2\n";
    let r = import(&mut h, list, json!({})).unwrap();
    assert_eq!(r["heading_row"], 3);
    assert_eq!(r["counts"]["new"], 2, "{r}");
    assert_eq!(r["counts"]["cells"], 0, "{r}");
    let doc = h.doc();
    let DeviceType::Motor(m) = &device(&doc, "-M01").device_type else { panic!("not a motor") };
    assert_eq!((m.rated_power.unwrap().0, m.rated_voltage.unwrap().0, m.rated_current.unwrap().0), (750.0, 400.0, 1.9));
    assert_eq!(device(&doc, "-M01").description.as_ref().unwrap().to_string(), "Rührwerk");
}

#[test]
fn an_existing_device_changes_only_where_the_row_has_a_value() {
    let mut h = H::new(4);
    import(&mut h, "Tag,Description,Manufacturer,Type\nK1,Pump contactor,Acme,coil\nK2,Fan contactor,Acme,coil\n", json!({})).unwrap();
    let r = import(&mut h, "Tag,Description,Manufacturer\n-K01,,Other\nK2,Fan contactor,\n", json!({})).unwrap();
    assert_eq!((state(&r, 2), state(&r, 3)), ("changed", "same"));
    assert_eq!(r["rows"][0]["changes"], json!([{"field": "manufacturer", "from": "Acme", "to": "Other"}]));
    let doc = h.doc();
    let k = device(&doc, "-K01");
    assert_eq!(k.description.as_ref().unwrap().to_string(), "Pump contactor");
    assert_eq!(made_by(k).0.as_deref(), Some("Other"));
    // The same list again has nothing to write.
    let head = h.head();
    let again = import(&mut h, "Tag,Manufacturer\nK1,Other\n", json!({})).unwrap();
    assert_eq!((again["written"].as_bool(), h.head()), (Some(false), head));
}

#[test]
fn a_row_that_cannot_be_read_says_why_and_the_rest_goes_in() {
    let mut h = H::new(5);
    let list = "Tag,Description,Type,Rated power\nM1,Pump,Motor3,7.5\nM01,Pump again,,\n,No tag,,\nP1,Meter,Flux gate,\nM2,Fan,Motor3,4 kW\n";
    let r = import(&mut h, list, json!({})).unwrap();
    let (column, words) = problem(&r, 2);
    assert!(column == "D" && words.contains("kW"), "a power with no unit is not guessed: {words}");
    assert_eq!((state(&r, 3), state(&r, 4), state(&r, 5), state(&r, 6)), ("unread", "unread", "new", "new"));
    assert!(problem(&r, 3).1.contains("row 2"), "a tag twice names its first row");
    assert_eq!(problem(&r, 5).0, "C");
    let doc = h.doc();
    assert_eq!(doc.devices().len(), 3);
    assert_eq!(device(&doc, "-M01").description.as_ref().unwrap().to_string(), "Pump");
}

#[test]
fn a_person_sets_a_column_and_leaves_rows_out() {
    let mut h = H::new(6);
    let list = "Item,Text,Remarks\nK1,Pump,North\nK2,Fan,South\n";
    let seen = import(&mut h, list, json!({"dry_run": true})).unwrap();
    assert!(seen["needs"].as_str().unwrap().contains("Tag"), "{seen}");
    assert!(import(&mut h, list, json!({})).unwrap_err().contains("Tag"));
    let set = json!({"columns": {"A": "tag", "Text": null, "C": "description"}, "leave_out": [3]});
    let r = import(&mut h, list, set).unwrap();
    assert_eq!(state(&r, 3), "left_out");
    let doc = h.doc();
    assert_eq!(doc.devices().len(), 1);
    assert_eq!(device(&doc, "-K01").description.as_ref().unwrap().to_string(), "North");
    let twice = import(&mut h, list, json!({"columns": {"A": "tag", "B": "tag"}})).unwrap_err();
    assert!(twice.contains('A') && twice.contains('B'), "{twice}");
}

#[test]
fn an_import_of_an_older_preview_is_refused() {
    let mut h = H::new(7);
    let seen = import(&mut h, "Tag\nK1\n", json!({"dry_run": true})).unwrap();
    let based_on = json!({"based_on": seen["based_on"]});
    assert!(import(&mut h, "Tag\nK2\n", based_on.clone()).unwrap_err().contains("changed"));
    h.run("place", json!({"symbol": "lamp", "at": [40, 40]})).unwrap();
    assert!(import(&mut h, "Tag\nK1\n", based_on).unwrap_err().contains("changed"));
}
