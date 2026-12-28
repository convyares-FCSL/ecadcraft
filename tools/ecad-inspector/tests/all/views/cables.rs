//! A `ModifyCable` (the cable before and after, its shield, core offer, cores with their size and group, rating
//! inputs and design current) is shown in the Readable view of its transaction, the Raw view is the stored bytes,
//! and the cables table shows the shield.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::objects::styles::cable::{CoreOffer, Shield};
use ecad_model::objects::wire::WireSize;
use ecad_model::{Author, Cable, CableId, Core, CoreLabel, IdAllocator, Op, Purpose};

use crate::common::*;

#[test]
fn a_modify_cable_is_shown_raw_and_readable_and_the_shield_on_the_cable_row() {
    let dir = TempDir::new("072d-modify-cable");
    let mut l = history();
    let mut ids = IdAllocator::seeded(76);
    let k: CableId = ids.fresh();
    let made = Cable { cores: vec![Core::unplaced(CoreLabel::new("1").ok())], ..Cable::default() };
    l.commit(Author::User, "new", vec![Op::CreateCable { id: k, cable: made.clone() }]).unwrap();
    let mut after = made.clone();
    after.shield = Some(Shield::OverallAndPairs);
    after.rating.basis = Some(ecad_model::objects::wire::Basis::Manual);
    after.current_drawn = Some(ecad_model::geometry::units::Amps(4.0));
    after.cores.push(Core { purpose: Purpose::Spare, ..Core::unplaced(CoreLabel::new("GNYE").ok()) });
    after.offer = Some(CoreOffer::Grouped { groups: 2, per_group: 2, size: WireSize::parse("0.25") });
    after.cores.push(Core { size: WireSize::parse("0.5"), group: Some(2), ..Core::unplaced(CoreLabel::new("2a").ok()) });
    l.commit(Author::User, "edit", Op::modify_cable(k, &made, after).into_iter().collect()).unwrap();
    let path = written(&dir, &l);
    let f = FileSource::from_path(&path);
    assert!(matches!(f.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&f as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let rows = rows["ok"]["rows"].as_array().cloned().unwrap_or_default();
    let key = rows.last().and_then(|r| r["key"].as_str().map(str::to_string)).unwrap();
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    for want in [
        "ModifyCable",
        r#"{"field":["shield"],"to":"overall+pairs"}"#,
        "shield",
        "overall+pairs",
        "GNYE",
        "spare",
        "unplaced",
        "rating",
        "manual",
        "current_drawn",
        "offer",
        "grouped",
        "per_group",
        "0.25",
        "size",
        "0.5",
        "group",
    ] {
        assert!(text.contains(want), "{want} in the readable records: {text}");
    }
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");
    let cables = ask(s, serde_json::json!({"op": "cables"}));
    assert_eq!(cables["ok"]["rows"][0]["shield"], "overall+pairs", "{cables}");
}

/// A cable's `protected_by` (a device and its fuse) is in the Readable view
/// of the `ModifyCable` that sets it, and on the cable row; one naming no device says so.
#[test]
fn a_protected_by_is_shown_readable_and_on_the_cable_row() {
    let dir = TempDir::new("072d-protected-by");
    let mut l = history();
    let mut ids = IdAllocator::seeded(77);
    let (k, gone): (CableId, ecad_model::DeviceId) = (ids.fresh(), ids.fresh());
    let made = Cable::default();
    l.commit(Author::User, "new", vec![Op::CreateCable { id: k, cable: made.clone() }]).unwrap();
    let after = Cable {
        protected_by: Some(ecad_model::objects::wire::ProtectedBy {
            device: gone,
            fuse: Some(ecad_model::objects::wire::FuseOf::Output(3.try_into().unwrap())),
        }),
        ..made.clone()
    };
    l.commit(Author::User, "protect", Op::modify_cable(k, &made, after).into_iter().collect()).unwrap();
    let path = written(&dir, &l);
    let f = FileSource::from_path(&path);
    assert!(matches!(f.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&f as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let rows = rows["ok"]["rows"].as_array().cloned().unwrap_or_default();
    let key = rows.last().and_then(|r| r["key"].as_str().map(str::to_string)).unwrap();
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    for want in ["ModifyCable", "protected_by", "output", gone.hex().as_str()] {
        assert!(text.contains(want), "{want} in the readable records: {text}");
    }
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");
    let cables = ask(s, serde_json::json!({"op": "cables"}));
    let shown = cables["ok"]["rows"][0]["protected_by"].as_str().unwrap_or_default().to_string();
    assert!(shown.contains("not in the project") && shown.ends_with(":3"), "{cables}");
}

/// A cable's `cable_type` (a style reference) is in the Readable view of the
/// `ModifyCable` that sets it, the Raw view is the stored bytes, and the cable row shows it (a
/// wire's `wire_type`: `views::wires`' ModifyWire test).
#[test]
fn a_cable_type_is_shown_raw_and_readable_and_on_the_cable_row() {
    let dir = TempDir::new("072d-types");
    let mut l = history();
    let mut ids = IdAllocator::seeded(78);
    let k: CableId = ids.fresh();
    let ty = "#0123456789abcdef0123456789abcdef";
    let made = Cable::default();
    l.commit(Author::User, "new", vec![Op::CreateCable { id: k, cable: made.clone() }]).unwrap();
    let after = Cable { cable_type: ecad_model::StyleRef::parse(ty), ..made.clone() };
    l.commit(Author::User, "type", Op::modify_cable(k, &made, after).into_iter().collect()).unwrap();
    let path = written(&dir, &l);
    let f = FileSource::from_path(&path);
    assert!(matches!(f.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&f as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let rows = rows["ok"]["rows"].as_array().cloned().unwrap_or_default();
    let key = rows.last().and_then(|r| r["key"].as_str().map(str::to_string)).unwrap();
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    for want in ["ModifyCable", "cable_type", &ty[1..]] {
        assert!(text.contains(want), "{want} in the readable records: {text}");
    }
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");
    let cables = ask(s, serde_json::json!({"op": "cables"}));
    assert!(cables["ok"]["rows"][0]["cable_type"].as_str().is_some_and(|t| t.contains(&ty[1..])), "{cables}");
}

/// A cable's swapped ends (`from_end`) are in the Readable view of the `ModifyCable` that swaps them, the
/// Raw view is the stored bytes, and the cable row says which end is the From end.
#[test]
fn a_from_end_is_shown_raw_and_readable_and_on_the_cable_row() {
    let dir = TempDir::new("cabinet-end");
    let mut l = history();
    let mut ids = IdAllocator::seeded(78);
    let k: CableId = ids.fresh();
    let made = Cable::default();
    l.commit(Author::User, "new", vec![Op::CreateCable { id: k, cable: made.clone() }]).unwrap();
    let end: ecad_model::DeviceId = ids.fresh();
    let after = Cable { from_end: Some(end), ..made.clone() };
    l.commit(Author::User, "swap", Op::modify_cable(k, &made, after).into_iter().collect()).unwrap();
    let path = written(&dir, &l);
    let f = FileSource::from_path(&path);
    assert!(matches!(f.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&f as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let rows = rows["ok"]["rows"].as_array().cloned().unwrap_or_default();
    let key = rows.last().and_then(|r| r["key"].as_str().map(str::to_string)).unwrap();
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    for want in ["ModifyCable", "from_end"] {
        assert!(text.contains(want), "{want} in the readable records: {text}");
    }
    let unquoted = text.replace('\\', "");
    let change = format!(r#"{{"field":["from_end"],"to":"{}"}}"#, end.hex());
    assert!(unquoted.contains(&change), "the new From end: {text}");
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");
    let cables = ask(s, serde_json::json!({"op": "cables"}));
    assert_eq!(cables["ok"]["rows"][0]["from_end"], end.hex(), "{cables}");
}

/// A fuse bank output's own designation (`marks`) is in the Readable view and in the stored bytes.
#[test]
fn a_fuse_banks_output_designation_is_shown_raw_and_readable() {
    use ecad_model::objects::devices::{DeviceType, Protection, protection::FuseBank};
    let dir = TempDir::new("fuse-marks");
    let mut l = history();
    let mut ids = IdAllocator::seeded(79);
    let d: ecad_model::DeviceId = ids.fresh();
    let mut bank = FuseBank { ways: 2, ..FuseBank::default() };
    bank.marks.insert(1, "F01".parse().unwrap());
    let device = ecad_model::Device { device_type: DeviceType::Protection(Protection::FuseBank(bank)), ..Default::default() };
    l.commit(Author::User, "bank", vec![Op::CreateDevice { id: d, device }]).unwrap();
    let path = written(&dir, &l);
    let f = FileSource::from_path(&path);
    assert!(matches!(f.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&f as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let rows = rows["ok"]["rows"].as_array().cloned().unwrap_or_default();
    let key = rows.last().and_then(|r| r["key"].as_str().map(str::to_string)).unwrap();
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string().replace('\\', "");
    assert!(text.contains("marks") && text.contains("F01"), "the designation in the readable records: {text}");
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");
}
