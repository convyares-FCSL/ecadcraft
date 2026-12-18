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
    let range = |from: &str, to: &str| serde_json::json!([{"range": {"from": {"position": from}, "to": {"position": to}}}]);
    let hostile = [
        // A backwards range, a range of one end, levels that differ across positions.
        mutate(&|s| s["jumper_bars"]["1"]["positions"] = range("4", "1")),
        mutate(&|s| s["jumper_bars"]["1"]["positions"] = range("4", "4")),
        mutate(&|s| {
            s["jumper_bars"]["1"]["positions"] =
                serde_json::json!([{"range": {"from": {"position": "1", "level": 1}, "to": {"position": "4", "level": 2}}}])
        }),
        mutate(&|s| s["jumper_bars"]["1"]["positions"] = serde_json::json!([])),
        // Bar number 0, and one past the most.
        mutate(&|s| s["jumper_bars"] = serde_json::json!({"0": {"positions": range("1", "4")}})),
        mutate(&|s| s["jumper_bars"] = serde_json::json!({"1000": {"positions": range("1", "4")}})),
        // An unknown accessory, an empty place, an unknown part.
        mutate(&|s| s["accessories"]["start"] = serde_json::json!(["rail"])),
        mutate(&|s| s["accessories"]["after"]["4"] = serde_json::json!([])),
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
        // A level label on level 0, an empty label, a free-text key.
        mutate(&|s| s["level_labels"]["2"] = serde_json::json!({"0": "2L"})),
        mutate(&|s| s["level_labels"]["2"] = serde_json::json!({"1": ""})),
        mutate(&|s| s["jumper_bar"] = serde_json::json!("1-4")),
    ];
    assert!(reads(&v), "the record itself reads: {v}");
    for h in hostile {
        assert!(!reads(&h), "must not read: {h}");
    }
}
