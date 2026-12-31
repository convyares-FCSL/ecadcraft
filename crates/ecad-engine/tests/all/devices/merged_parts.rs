//! What a merge does with the parts of the device merged away (docs/user/devices.md, "When two devices become one").

use ecad_model::DeviceId;
use serde_json::{Value, json};

use crate::common::{H, id};

/// A symbol `starter` at `x` as `tag`.
fn placed(h: &mut H, starter: &str, tag: &str, x: f64) -> DeviceId {
    let c: DeviceId = id(&h.run("place", json!({"symbol": starter, "at": [x, 100.0]})).unwrap(), "device");
    h.run("setprop", json!({"device": c.hex(), "key": "tag", "value": tag})).unwrap();
    c
}

fn part(h: &mut H, c: DeviceId, number: &str, qty: u32) {
    h.run("partset", json!({"device": c.hex(), "manufacturer": "Generic", "manufacturer_part_no": number, "qty": qty.to_string()})).unwrap();
}

fn accessory(h: &mut H, c: DeviceId, number: &str, qty: u32) {
    h.run("partline", json!({"device": c.hex(), "add": {"manufacturer": "Generic", "manufacturer_part_no": number, "qty": qty.to_string()}}))
        .unwrap();
}

/// Merges `from` into the device tagged `into`; what the answer says.
fn merge(h: &mut H, from: DeviceId, into: &str) -> String {
    let v: Value = h.run("setprop", json!({"device": from.hex(), "key": "tag", "value": into, "conflict": "merge"})).unwrap();
    v["message"].as_str().unwrap().to_string()
}

/// Each part number the BOM buys and how many.
fn bought(h: &mut H) -> Vec<(String, String)> {
    let b = h.run("bom", json!({})).unwrap();
    let text = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_string);
    let mut v: Vec<(String, String)> = b["rows"].as_array().unwrap().iter().map(|r| (text(&r["manufacturer_part_no"]), text(&r["qty"]))).collect();
    v.sort();
    v
}

fn of(rows: &[(&str, &str)]) -> Vec<(String, String)> {
    rows.iter().map(|(p, q)| ((*p).to_string(), (*q).to_string())).collect()
}

#[test]
fn a_device_with_no_part_takes_the_part_of_the_one_merged_into_it() {
    let mut h = H::new(6501);
    placed(&mut h, "coil", "-K01", 50.0);
    let k2 = placed(&mut h, "no", "-K02", 100.0);
    part(&mut h, k2, "CT-9A", 1);
    accessory(&mut h, k2, "AUX-11", 2);
    let said = merge(&mut h, k2, "-K01");
    assert_eq!(bought(&mut h), of(&[("AUX-11", "2"), ("CT-9A", "1")]));
    assert!(said.contains("CT-9A"), "{said}");
}

#[test]
fn a_part_both_devices_have_is_bought_once() {
    let mut h = H::new(6502);
    let k1 = placed(&mut h, "coil", "-K01", 50.0);
    let k2 = placed(&mut h, "no", "-K02", 100.0);
    for (k, n) in [(k1, 1), (k2, 2)] {
        part(&mut h, k, "CT-9A", 1);
        accessory(&mut h, k, "AUX-11", n);
    }
    accessory(&mut h, k2, "SUP-24", 1);
    let said = merge(&mut h, k2, "-K01");
    assert_eq!(bought(&mut h), of(&[("AUX-11", "2"), ("CT-9A", "1"), ("SUP-24", "1")]), "the same line once, with the larger count");
    assert!(said.contains("CT-9A") && said.contains("AUX-11"), "what is bought once is named: {said}");
}

#[test]
fn two_different_parts_are_both_bought_and_the_answer_says_so() {
    let mut h = H::new(6503);
    let k1 = placed(&mut h, "coil", "-K01", 50.0);
    let k2 = placed(&mut h, "no", "-K02", 100.0);
    part(&mut h, k1, "CT-9A", 1);
    part(&mut h, k2, "AUX-22", 3);
    let said = merge(&mut h, k2, "-K01");
    assert_eq!(bought(&mut h), of(&[("AUX-22", "3"), ("CT-9A", "1")]));
    let d = h.doc();
    assert_eq!(d.devices()[&k1].manufacturer_part_no(), Some("CT-9A"), "the device that stays keeps its main part");
    assert_eq!(d.devices()[&k1].accessories.len(), 1);
    assert!(said.contains("AUX-22") && said.contains("accessory"), "{said}");
    h.cmdline("u");
    assert_eq!(h.doc().devices()[&k2].manufacturer_part_no(), Some("AUX-22"), "one undo");
}

/// Two connectors that each draw a half: a part typed on the whole of the one merged away is that half's.
#[test]
fn the_part_of_a_connector_merged_away_is_kept_for_the_half_it_drew() {
    let mut h = H::new(6504);
    let mut half = |halves: &str, tag: &str, x: f64| {
        let v = h.run("connector", json!({"halves": halves, "pins": 4, "layout": "row", "at": [x, 50]})).unwrap();
        let c: DeviceId = id(&v, "device");
        h.run("setprop", json!({"device": c.hex(), "key": "tag", "value": tag})).unwrap();
        c
    };
    let socket = half("socket", "-X10", 50.0);
    let plug = half("plug", "-X11", 150.0);
    part(&mut h, socket, "SOCKET-4", 1);
    part(&mut h, plug, "PLUG-4", 1);
    h.run("setprop", json!({"device": socket.hex(), "key": "half.p.manufacturer_part_no", "value": "HOOD-1"})).unwrap();
    h.run("setprop", json!({"device": plug.hex(), "key": "half.p.manufacturer_part_no", "value": "HOOD-2"})).unwrap();
    let said = merge(&mut h, plug, "-X10");
    assert_eq!(bought(&mut h), of(&[("HOOD-1", "1"), ("HOOD-2", "1"), ("PLUG-4", "1"), ("SOCKET-4", "1")]));
    let d = h.doc();
    assert!(d.devices()[&socket].accessories.iter().all(|a| a.half == Some(ecad_model::objects::parts::Half::Plug)));
    assert!(said.contains("PLUG-4") && said.contains("HOOD-2"), "{said}");
}
