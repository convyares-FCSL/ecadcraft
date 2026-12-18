//! A terminal strip's typed data (a jumper bar with its own part, accessories at the start and after a position, a
//! marker, an accessory part, a terminal type's offer and a level's own label) is shown in the Readable view of the
//! transaction that creates it, and the Raw view is the stored bytes. Every number is made up.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::connectivity::jumper_bars::{self, JumperBar};
use ecad_model::objects::devices::{GapItem, LevelLabel, PositionLabel, StripPart, TerminalStrip, TerminalTypeRef, TypeCount};
use ecad_model::objects::parts::{PartLine, PartRef};
use ecad_model::{Author, Device, DeviceId, DeviceType, IdAllocator, Op};

use crate::common::*;

#[test]
fn a_strips_typed_data_is_shown_raw_and_readable() {
    let dir = TempDir::new("terminal-strip-typed");
    let mut l = history();
    let mut ids = IdAllocator::seeded(0x0c7);
    let x: DeviceId = ids.fresh();
    let label = |t: &str| PositionLabel::new(t).unwrap();
    let part = |n: &str| PartLine::one(PartRef { company: None, part_number: Some(n.parse().unwrap()) });
    let mut s = TerminalStrip::default();
    let mut bar = JumperBar::of(jumper_bars::parse("1-4").unwrap());
    bar.part = Some(part("JB-7"));
    s.jumper_bars.insert(1, bar);
    s.accessories.start = vec![GapItem::EndStop];
    s.accessories.after.insert(label("4"), vec![GapItem::Partition]);
    s.accessories.markers.insert(label("2"));
    s.parts.insert(StripPart::EndStop, part("ES-3"));
    let feedthrough = TerminalTypeRef(ecad_model::naming::prefix::SymbolId {
        library: ecad_model::naming::id::LibraryId(0x11),
        definition: ecad_model::naming::id::DefinitionId(0x22),
    });
    s.offer = vec![TypeCount { terminal_type: feedthrough, count: 12 }];
    s.level_labels.insert(label("2"), [(1, LevelLabel::new("2L").unwrap())].into());
    let device = Device { device_type: DeviceType::TerminalStrip(s), ..Device::default() };
    l.commit(Author::User, "strip", vec![Op::CreateDevice { id: x, device }]).unwrap();
    let path = written(&dir, &l);

    let src = FileSource::from_path(&path);
    assert!(matches!(src.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&src as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let key = rows["ok"]["rows"].as_array().and_then(|r| r.last()).and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last transaction");
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    for want in [
        "\"jumper_bars\":{\"1\":",
        "\"JB-7\"",
        "\"start\":[\"end_stop\"]",
        "\"after\":{\"4\":[\"partition\"]}",
        "\"markers\":[\"2\"]",
        "\"end_stop\":{",
        "\"count\":12",
        "\"level_labels\":{\"2\":{\"1\":\"2L\"}}",
    ] {
        assert!(text.contains(want), "{want} in the readable record: {text}");
    }
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");
    assert_eq!(raw["ok"]["truncated"], false);
}
