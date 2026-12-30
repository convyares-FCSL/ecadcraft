//! A terminal's connection point on one side of its circle shows its key (`.edge.n`) in the Readable view of the
//! transaction that adds it, and the Raw view is the stored bytes.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::{Author, Compass, ConnectionPoint, ConnectionPointId, Device, DeviceId, IdAllocator, Op, PointKey};

use crate::common::*;

#[test]
fn a_terminal_side_point_is_shown_raw_and_readable() {
    let dir = TempDir::new("terminal-sides");
    let mut l = history();
    let mut ids = IdAllocator::seeded(0x5e1);
    let (x, t): (DeviceId, ConnectionPointId) = (ids.fresh(), ids.fresh());
    let point = |side: Compass| ConnectionPoint {
        owner: x.into(),
        label: Some("1".parse().unwrap()),
        key: Some(PointKey::Edge(side)),
        accepts: Default::default(),
        polarity: None,
        protective_earth: false,
        not_used: false,
        heading: None,
        seat: None,
        test_pulse: None,
        role: None,
    };
    l.commit(
        Author::User,
        "terminal",
        vec![Op::CreateDevice { id: x, device: Device::default() }, Op::AddConnectionPoint { id: t, connection_point: point(Compass::S) }],
    )
    .unwrap();
    let path = written(&dir, &l);

    let src = FileSource::from_path(&path);
    assert!(matches!(src.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&src as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let key = rows["ok"]["rows"].as_array().and_then(|r| r.last()).and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last transaction");
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    assert!(text.contains("\"key\":\".edge.s\""), "the side key in the readable record: {text}");
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");
    assert_eq!(raw["ok"]["truncated"], false);
}

/// A terminal level's clamp (`.1.2`: level 1, clamp 2) marked not used shows its key and the mark in the Readable view of the transaction that adds
/// it, and the Raw view is the stored bytes.
#[test]
fn a_clamp_point_is_shown_raw_and_readable() {
    let dir = TempDir::new("terminal-clamps");
    let mut l = history();
    let mut ids = IdAllocator::seeded(0xc1a);
    let (x, t): (DeviceId, ConnectionPointId) = (ids.fresh(), ids.fresh());
    let point = ConnectionPoint {
        owner: x.into(),
        label: Some("1".parse().unwrap()),
        key: Some(PointKey::parse(".1.2").unwrap()),
        accepts: Default::default(),
        polarity: None,
        protective_earth: false,
        not_used: true,
        heading: None,
        seat: None,
        test_pulse: None,
        role: None,
    };
    l.commit(
        Author::User,
        "clamp",
        vec![Op::CreateDevice { id: x, device: Device::default() }, Op::AddConnectionPoint { id: t, connection_point: point }],
    )
    .unwrap();
    let path = written(&dir, &l);

    let src = FileSource::from_path(&path);
    assert!(matches!(src.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&src as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let key = rows["ok"]["rows"].as_array().and_then(|r| r.last()).and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last transaction");
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    assert!(text.contains("\"key\":\".1.2\""), "the clamp key in the readable record: {text}");
    assert!(text.contains("\"not_used\":true"), "the mark in the readable record: {text}");
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");
    assert_eq!(raw["ok"]["truncated"], false);
}
