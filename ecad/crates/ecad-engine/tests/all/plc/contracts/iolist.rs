//! The I/O list as `iolist`, the generated page and the
//! release CSV; the update map of its rows.

use ecad_model::{DeviceId, PageId};
use serde_json::{Value, json};

use crate::common::{H, id};
use crate::plc::contracts::{placed, prop};
use crate::plc::visuals::{sheets_of, texts};

/// A CPU, a DI card wired to eight lamps through a fence, an AI card and a DQ card.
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
    h.run("plcchannels", json!({"card": di.hex(), "from": [95.0, 200.0], "to": [255.0, 200.0]})).unwrap();
    F { h, di, lamps }
}

fn rows(h: &mut H, params: Value) -> Vec<Value> {
    h.run("iolist", params).unwrap()["rows"].as_array().cloned().unwrap_or_default()
}

#[test]
fn one_row_per_channel_of_every_card_with_states_targets_and_wires() {
    let F { mut h, di, .. } = fixture(4541);
    h.run("plcchannel", json!({"card": di.hex(), "channel": 9, "text": "Spare sensor"})).unwrap();
    let head = h.head();
    let v = h.run("iolist", json!({"limit": 2000})).unwrap();
    assert_eq!(h.head(), head, "a read records nothing");
    let all = v["rows"].as_array().unwrap();
    assert_eq!(all.len(), 16 + 4 + 16, "DI 16, AI 4, DQ 16");
    assert_eq!(v["cards"].as_array().unwrap().len(), 3);
    assert_eq!(v["cards"][0]["used"], 8);
    assert_eq!(v["cards"][0]["reserved"], 1);
    assert_eq!(v["cards"][0]["spare"], 7);
    let r0 = &all[0];
    assert_eq!(
        (r0["rack"].clone(), r0["slot"].clone(), r0["tag"].clone(), r0["channel"].clone()),
        (json!("-A01"), json!(1), json!("-A02"), json!(0))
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
    for field in ["text", "tag", "safe", "signal", "not_used"] {
        assert!(edited.contains(&field), "{field}: {edited:?}");
    }
    // Filters.
    assert_eq!(rows(&mut h, json!({"state": "spare", "limit": 2000})).len(), 7 + 4 + 16);
    assert_eq!(rows(&mut h, json!({"card": "-A02", "limit": 2000})).len(), 16);
    let e = h.run("iolist", json!({"state": "broken"})).unwrap_err();
    assert!(e.contains("one of \"used\", \"reserved\", \"spare\""), "{e}");
}

#[test]
fn the_generated_page_heads_each_slot_and_marks_typed_addresses() {
    let F { mut h, di, .. } = fixture(4542);
    h.run("plcchannel", json!({"card": di.hex(), "channel": 3, "address": "I9.9"})).unwrap();
    let dq = h.doc().devices().iter().find(|(_, c)| c.tag() == Some("-A04")).map(|(c, _)| *c).unwrap();
    h.run("setprop", json!({"device": dq.hex(), "key": "plc.channels", "value": "8"})).unwrap();
    let page: PageId = id(&h.run("newpage", json!({"generated": "iolist"})).unwrap(), "page");
    // Slots are packed on sheets; these 37 lines fit one.
    assert_eq!(sheets_of(&mut h, page), 1, "slots packed on one sheet");
    let t = texts(&mut h, page);
    let heads: Vec<&String> = t.iter().filter(|x| x.contains(" used, ")).collect();
    assert_eq!(heads.len(), 3, "{heads:?}");
    assert!(heads[0].contains("-A02") && heads[0].contains("DI 16") && heads[0].contains("8 used, 0 reserved, 8 spare"), "{heads:?}");
    assert_eq!(t.iter().filter(|x| x.starts_with("Node -A01")).count(), 1, "one node, headed once: {t:?}");
    assert!(t.iter().any(|x| x == "I9.9*"), "typed address marked: {t:?}");
    assert_eq!(t.iter().filter(|x| *x == "Spare").count(), 8 + 4 + 8, "each channel with nothing on it says so");
}

#[test]
fn the_release_csv_and_its_missing_reason() {
    let F { mut h, .. } = fixture(4543);
    let slot = ecad_electrical::releases::release::LISTS.iter().find(|s| s.id == "io-list").expect("an io-list slot");
    assert_eq!(slot.suffix, " IO list.csv");
    let d = h.doc();
    let t = h.cfg(|p| (slot.build)(&d, p.reports())).expect("a table");
    assert_eq!(t.rows.len(), 36);
    let csv = ecad_electrical::reports::csv(&t, true);
    assert!(csv.contains("-A02"));
    let mut empty = H::new(4544);
    let d = empty.doc();
    assert!(empty.cfg(|p| (slot.build)(&d, p.reports())).is_none());
    assert_eq!(slot.missing_why, "No PLC slots with channels.");
}

#[test]
fn renaming_a_target_patches_only_its_cards_rows() {
    let F { mut h, di, lamps } = fixture(4545);
    h.cfg(|p| {
        p.reports();
    });
    h.run("setprop", json!({"device": lamps[0].hex(), "key": "tag", "value": "-P99"})).unwrap();
    let changed = h.cfg(|p| p.reports().plc.rows_changed.clone());
    assert_eq!(changed.into_iter().collect::<Vec<_>>(), [di], "only the DI card's rows");
    let r = rows(&mut h, json!({"card": "-A02"}));
    assert!(r[0]["targets"].as_array().unwrap().iter().any(|t| t["device"] == "-P99"), "{}", r[0]);
    // A commit touching no PLC data leaves the list alone.
    placed(&mut h, "coil", 400.0, 100.0);
    assert!(h.cfg(|p| p.reports().plc.rows_changed.is_empty()));
    assert!(prop(&mut h, di, "plc.rack").is_some());
}
