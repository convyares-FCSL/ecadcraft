//! A terminal strip's typed data comes back the same from a record, and a hostile one is a read error.

use crate::common::typed_strip;
use ecad_model::*;

fn record() -> (Op, serde_json::Value) {
    use ecad_file::records::Op as Rec;
    let op = Op::CreateDevice { id: DeviceId(0x7a1), device: Device { device_type: DeviceType::TerminalStrip(typed_strip()), ..Device::default() } };
    let v = serde_json::to_value(Rec::from(&op)).unwrap();
    (op, v)
}

/// Whether the record reads: it decodes, and the project it makes keeps the document's rules (a project that
/// breaks them is a read error when the file opens).
fn reads(v: &serde_json::Value) -> bool {
    use ecad_file::records::Op as Rec;
    let Some(op) = serde_json::from_value::<Rec>(v.clone()).ok().and_then(|r| Op::try_from(r).ok()) else { return false };
    let mut doc = Document::default();
    op.apply(&mut doc).is_ok() && doc.check().is_ok()
}

#[test]
fn a_strips_typed_data_comes_back_from_its_record() {
    use ecad_file::records::Op as Rec;
    let (op, v) = record();
    let back: Op = Rec::try_into(serde_json::from_value::<Rec>(v.clone()).unwrap()).unwrap();
    assert_eq!(back, op);
}

#[test]
fn a_hostile_strip_record_is_a_read_error() {
    let (_, v) = record();
    let strip = |x: &mut serde_json::Value| -> serde_json::Value { x["CreateDevice"]["device"]["device_type"]["terminal_strip"].take() };
    let mutate = |f: &dyn Fn(&mut serde_json::Value)| {
        let mut x = v.clone();
        let mut s = strip(&mut x);
        assert!(s.is_object(), "the strip in the record: {v}");
        f(&mut s);
        x["CreateDevice"]["device"]["device_type"]["terminal_strip"] = s;
        x
    };
    let end = |item: &str| serde_json::json!({"item": item});
    let (one, two) = ("00000000000000000000000000000001", "00000000000000000000000000000002");
    let hostile = [
        // A jumper bar that joins nothing, an item the strip does not have, an accessory, one end twice, level 0.
        mutate(&|s| s["jumper_bars"]["1"]["ends"] = serde_json::json!([])),
        mutate(&|s| s["jumper_bars"]["1"]["ends"] = serde_json::json!([end(one), end("000000000000000000000000000000ff")])),
        mutate(&|s| s["jumper_bars"]["1"]["ends"] = serde_json::json!([end(one), end("00000000000000000000000000000101")])),
        mutate(&|s| s["jumper_bars"]["1"]["ends"] = serde_json::json!([end(one), end(one)])),
        mutate(&|s| s["jumper_bars"]["1"]["ends"][0]["level"] = serde_json::json!(0)),
        // Bar number 0, and one past the most.
        mutate(&|s| s["jumper_bars"] = serde_json::json!({"0": {"ends": [end(one), end(two)]}})),
        mutate(&|s| s["jumper_bars"] = serde_json::json!({"1000": {"ends": [end(one), end(two)]}})),
        // An unknown accessory, one id twice, one label twice, a block after what closes the strip, an unknown part.
        mutate(&|s| s["items"][0]["kind"] = serde_json::json!({"accessory": {"item": "rail"}})),
        mutate(&|s| s["items"][0]["id"] = s["items"][1]["id"].clone()),
        mutate(&|s| s["items"][2]["kind"]["terminal_block"]["label"] = serde_json::json!("1")),
        mutate(&|s| s["items"].as_array_mut().unwrap().rotate_right(1)),
        mutate(&|s| s["parts"]["rail"] = s["parts"]["end_stop"].clone()),
        // A type offered twice, or none of it; sizes out of range.
        mutate(&|s| {
            let e = s["offer"][0].clone();
            s["offer"] = serde_json::json!([e, e]);
        }),
        mutate(&|s| s["offer"][0]["count"] = serde_json::json!(0)),
        mutate(&|s| s["offer"][0]["count"] = serde_json::json!(100_000)),
        mutate(&|s| s["bar_length"] = serde_json::json!(0)),
        mutate(&|s| s["marker_card"] = serde_json::json!(101)),
        // A new sheet that is neither yes nor no.
        mutate(&|s| s["items"][3]["kind"]["terminal_block"]["new_sheet"] = serde_json::json!("here")),
        // A terminal's own part that is no part line, and one of no pieces.
        mutate(&|s| s["items"][4]["kind"]["terminal_block"]["part"] = serde_json::json!("WDU-4")),
        mutate(&|s| s["items"][4]["kind"]["terminal_block"]["part"]["quantity"] = serde_json::json!(0)),
        // A level label on level 0, an empty label, a free-text key.
        mutate(&|s| s["items"][2]["kind"]["terminal_block"]["levels"] = serde_json::json!({"0": "2L"})),
        mutate(&|s| s["items"][2]["kind"]["terminal_block"]["levels"] = serde_json::json!({"1": ""})),
        mutate(&|s| s["jumper_bar"] = serde_json::json!("1-4")),
    ];
    assert!(reads(&v), "the record itself reads: {v}");
    for h in hostile {
        assert!(!reads(&h), "must not read: {h}");
    }
}
