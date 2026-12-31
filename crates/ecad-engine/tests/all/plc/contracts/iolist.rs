//! The I/O list as `iolist`, the generated page and the
//! release CSV; the update map of its rows.

use ecad_model::{DeviceId, PageId};
use serde_json::{Value, json};

use crate::common::{H, id};
use crate::plc::contracts::by_tag;
use crate::plc::contracts::{placed, prop};
use crate::plc::visuals::{sheets_of, texts};

/// A CPU, a DI slot wired to eight lamps through a fence, an AI slot and a DQ slot.
struct F {
    h: H,
    di: DeviceId,
    lamps: Vec<DeviceId>,
}

fn fixture(seed: u64) -> F {
    let mut h = H::numbered(seed);
    placed(&mut h, "plccpu", 50.0, 400.0);
    let di = placed(&mut h, "plcdi", 100.0, 400.0);
    placed(&mut h, "plcai", 140.0, 400.0);
    placed(&mut h, "plcdq", 180.0, 400.0);
    let mut lamps = Vec::new();
    for i in 0..8 {
        let x = 100.0 + 20.0 * f64::from(i);
        lamps.push(placed(&mut h, "lamp", x, 260.0));
        h.wire_pp(&[(x, 255.0), (x, 150.0)]).unwrap();
    }
    h.run("plcchannels", json!({"slot": di.hex(), "from": [95.0, 200.0], "to": [255.0, 200.0]})).unwrap();
    F { h, di, lamps }
}

fn rows(h: &mut H, params: Value) -> Vec<Value> {
    h.run("iolist", params).unwrap()["rows"].as_array().cloned().unwrap_or_default()
}

#[test]
fn one_row_per_channel_of_every_slot_with_states_targets_and_wires() {
    let F { mut h, di, .. } = fixture(4541);
    h.run("plcchannel", json!({"slot": di.hex(), "channel": 9, "text": "Spare sensor"})).unwrap();
    let head = h.head();
    let v = h.run("iolist", json!({"limit": 2000})).unwrap();
    assert_eq!(h.head(), head, "a read records nothing");
    let all = v["rows"].as_array().unwrap();
    assert_eq!(all.len(), 16 + 4 + 16, "DI 16, AI 4, DQ 16");
    assert_eq!(v["slots"].as_array().unwrap().len(), 3);
    assert_eq!(v["slots"][0]["used"], 8);
    assert_eq!(v["slots"][0]["reserved"], 1);
    assert_eq!(v["slots"][0]["spare"], 7);
    let r0 = &all[0];
    assert_eq!(
        (r0["node"].clone(), r0["slot_number"].clone(), r0["tag"].clone(), r0["channel"].clone()),
        (json!("-N01"), json!(1), json!("-N01S01"), json!(0))
    );
    assert_eq!(r0["address"], "I0.0");
    assert_eq!(r0["state"], "used");
    assert_eq!(r0["pins"], json!([{"role": "in", "pin": "1"}]));
    assert_eq!(r0["drawn"], true);
    assert!(r0["place"].is_string(), "{r0}");
    let t = r0["targets"].as_array().unwrap();
    assert!(t.iter().any(|x| x["point"] == "X2"), "wired to its lamp: {r0}");
    assert!(r0["wire"].is_string(), "the wire number: {r0}");
    assert_eq!(all[9]["state"], "reserved");
    assert_eq!(all[9]["text"], "Spare sensor");
    assert_eq!(all[10]["state"], "spare");
    assert_eq!(all[10]["drawn"], false);
    // What a person sets on a channel is edited here.
    let edited: Vec<&str> = r0["editable"].as_array().unwrap().iter().filter_map(|e| e["field"].as_str()).collect();
    for field in ["text", "plc_variable", "safe", "signal", "not_used"] {
        assert!(edited.contains(&field), "{field}: {edited:?}");
    }
    // Filters.
    assert_eq!(rows(&mut h, json!({"state": "spare", "limit": 2000})).len(), 7 + 4 + 16);
    assert_eq!(rows(&mut h, json!({"slot": "-N01S01", "limit": 2000})).len(), 16);
    let e = h.run("iolist", json!({"state": "broken"})).unwrap_err();
    assert!(e.contains("one of \"used\", \"reserved\", \"spare\""), "{e}");
}

#[test]
fn the_generated_page_heads_each_slot_and_marks_typed_addresses() {
    let F { mut h, di, .. } = fixture(4542);
    h.run("plcchannel", json!({"slot": di.hex(), "channel": 3, "address": "I9.9"})).unwrap();
    let dq = by_tag(&h.doc(), "-N01S03");
    h.run("setprop", json!({"device": dq.hex(), "key": "plc.channels", "value": "8"})).unwrap();
    let page: PageId = id(&h.run("newpage", json!({"report": "I/O list"})).unwrap(), "page");
    // Slots are packed on sheets; these 37 lines fit one.
    assert_eq!(sheets_of(&mut h, page), 1, "slots packed on one sheet");
    let t = texts(&mut h, page);
    let heads: Vec<&String> = t.iter().filter(|x| x.contains(" used, ")).collect();
    assert_eq!(heads.len(), 3, "{heads:?}");
    assert!(heads[0].contains("-N01S01") && heads[0].contains("DI 16") && heads[0].contains("8 used, 0 reserved, 8 spare"), "{heads:?}");
    assert!(heads.iter().all(|x| x.starts_with("-N01 \u{b7} ")), "each with its node: {heads:?}");
    assert!(t.iter().any(|x| x == "I9.9*"), "typed address marked: {t:?}");
    assert_eq!(t.iter().filter(|x| *x == "Spare").count(), 8 + 4 + 8, "each channel with nothing on it says so");
}

#[test]
fn the_release_csv_and_its_missing_reason() {
    let F { mut h, .. } = fixture(4543);
    let slot_number = ecad_electrical::releases::release::LISTS.iter().find(|s| s.id == "io-list").expect("an io-list slot");
    assert_eq!(slot_number.suffix, " IO list.csv");
    let d = h.doc();
    let t = h.cfg(|p| slot_number.table(&d, p.reports())).expect("a table");
    assert_eq!(t.rows.len(), 36);
    let csv = ecad_electrical::reports::csv(&t, true);
    assert!(csv.contains("-N01S01"));
    let mut empty = H::new(4544);
    let d = empty.doc();
    assert!(empty.cfg(|p| slot_number.table(&d, p.reports())).is_none());
    assert_eq!(slot_number.missing_why, "No PLC slots with channels.");
}

#[test]
fn renaming_a_target_shows_on_its_slots_rows() {
    let F { mut h, di, lamps } = fixture(4545);
    h.run("setprop", json!({"device": lamps[0].hex(), "key": "tag", "value": "-P99"})).unwrap();
    let r = rows(&mut h, json!({"slot": "-N01S01"}));
    assert!(r[0]["targets"].as_array().unwrap().iter().any(|t| t["device"] == "-P99"), "{}", r[0]);
    assert!(prop(&mut h, di, "plc.node").is_some());
}

/// What an edit of each cell of a row writes: one `plcchannel` line for that channel, or none where nothing changes or the
/// cell does not take it.
#[test]
fn an_edit_of_a_cell_writes_the_line_of_its_channel() {
    use ecad_electrical::plc::iolist::{self, FREE, Field, Row};
    let F { mut h, .. } = fixture(4546);
    let doc = h.doc();
    let rows: Vec<Row> = h.p(|p| {
        let plc = &p.reports().plc;
        iolist::slots_in_order(plc).into_iter().flat_map(|s| iolist::rows_of(&doc, plc, s)).collect()
    });
    let of = |tag: &str| rows.iter().find(|r| r.slot_tag.ends_with(tag)).cloned().unwrap_or_else(|| panic!("{tag}"));
    let (di, ai, dq) = (of("S01"), of("S02"), of("S03"));
    let wrote = |r: &Row, field: Field, value: &str| -> Option<Value> {
        let line = r.edit_line(field, value)?;
        let mut given: Value = serde_json::from_str(line.strip_prefix("plcchannel ").unwrap_or_else(|| panic!("{line}"))).unwrap();
        let given = given.as_object_mut().unwrap();
        assert_eq!((given.remove("slot"), given.remove("channel")), (Some(json!(r.slot.hex())), Some(json!(r.channel))), "{line}");
        Some(Value::Object(given.clone()))
    };
    for (row, field, value, written) in [
        (&di, Field::Text, " Pump runs ", Some(json!({"text": "Pump runs"}))),
        (&di, Field::Text, "", Some(json!({"text": null}))),
        (&di, Field::Variable, "xPump", Some(json!({"plc_variable": "xPump"}))),
        (&di, Field::Variable, FREE, None),
        (&di, Field::Variable, "", None),
        (&di, Field::Safe, "on", None),
        (&dq, Field::Safe, "on", Some(json!({"safe": "on"}))),
        (&di, Field::Address, "I4.0*", Some(json!({"address": "I4.0"}))),
        (&di, Field::Kind, "AI", Some(json!({"kind": "AI"}))),
        (&ai, Field::Signal, "pt100", Some(json!({"signal": "pt100"}))),
        (&ai, Field::Min, "0", Some(json!({"min": "0"}))),
        (&ai, Field::Max, "10", Some(json!({"max": "10"}))),
        (&ai, Field::Max, "0..10 bar", Some(json!({"range": "0..10 bar"}))),
        (&ai, Field::Unit, "bar", Some(json!({"unit": "bar"}))),
        (&ai, Field::Unit, "", None),
        (&di, Field::Safety, "safety", Some(json!({"safety": "safety"}))),
        (&di, Field::NotUsed, "yes", Some(json!({"not_used": true}))),
        (&di, Field::NotUsed, "perhaps", None),
        (&di, Field::Pins, "7", Some(json!({"pins": {"in": "7"}}))),
        (&ai, Field::Pins, "no pairs", None),
    ] {
        assert_eq!(wrote(row, field, value), written, "{field:?} {value:?}");
    }
    let own = Row { safe: Some("on".into()), ..dq.clone() };
    assert_eq!(wrote(&own, Field::Safe, &ecad_electrical::plc::signals::safe_words("on")), None, "its own typed again");
}
