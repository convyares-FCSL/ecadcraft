//! A terminal strip's typed data (its rail in order: an end stop, a marked block with a level's own label, a fuse with its
//! rating, a partition, a part of one's own; a jumper bar with its own part, an accessory part, a terminal type's offer) is shown in the
//! Readable view of the transaction that creates it, and the Raw view is the stored bytes. Every number is made up.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::connectivity::jumper_bars::{BarEnd, JumperBar};
use ecad_model::objects::devices::{
    BlockFunction, Fuse, GapItem, LevelLabel, PositionLabel, StripItem, StripPart, TerminalBlock, TerminalStrip, TerminalTypeRef, TypeCount,
};
use ecad_model::objects::parts::{PartLine, PartRef};
use ecad_model::{Author, Device, DeviceId, DeviceType, IdAllocator, Op, StripItemId};

use crate::common::*;

#[test]
fn a_strips_typed_data_is_shown_raw_and_readable() {
    let dir = TempDir::new("terminal-strip-typed");
    let mut l = history();
    let mut ids = IdAllocator::seeded(0x0c7);
    let x: DeviceId = ids.fresh();
    let part = |n: &str| PartLine::one(PartRef { company: None, part_number: Some(n.parse().unwrap()) });
    let feedthrough = TerminalTypeRef(ecad_model::naming::prefix::SymbolId {
        library: ecad_model::naming::id::LibraryId(0x11),
        definition: ecad_model::naming::id::DefinitionId(0x22),
    });
    let block = |l: &str| TerminalBlock::new(PositionLabel::new(l).unwrap(), feedthrough);
    let marked = TerminalBlock { marker: true, levels: [(1, LevelLabel::new("2L").unwrap())].into(), ..block("2") };
    let rating = Fuse { rated_current: Some(ecad_model::geometry::units::Amps(4.0)), ..Fuse::default() };
    let fuse = TerminalBlock { function: BlockFunction::Fuse(rating), new_sheet: true, part: Some(Box::new(part("FT-5"))), ..block("3") };
    let items = vec![
        StripItem::accessory(StripItemId(0xa1), GapItem::EndStop, false),
        StripItem::block(StripItemId(0xb2), marked),
        StripItem::block(StripItemId(0xb3), fuse),
        StripItem::accessory(StripItemId(0xa4), GapItem::Partition, false),
        StripItem::accessory(StripItemId(0xa5), GapItem::parse("custom:Cable foot").unwrap(), false),
    ];
    let mut s = TerminalStrip { items, ..TerminalStrip::default() };
    let ends = [0xb2, 0xb3].map(|n| BarEnd { item: StripItemId(n), level: 1, clamp: 1 }).to_vec();
    s.jumper_bars.insert(1, JumperBar { part: Some(part("JB-7")), ..JumperBar::of(ends) });
    s.parts.insert(StripPart::EndStop, part("ES-3"));
    s.offer = vec![TypeCount { terminal_type: feedthrough, count: 12 }];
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
        "\"accessory\":{\"item\":\"end_stop\"}",
        "\"accessory\":{\"item\":\"partition\"}",
        "\"accessory\":{\"item\":\"custom:Cable foot\"}",
        "\"label\":\"2\"",
        "\"marker\":true",
        "\"new_sheet\":true",
        "\"FT-5\"",
        "\"fuse\":{\"rated_current\":4}",
        "\"ends\":[{\"item\":\"000000000000000000000000000000b2\"},{\"item\":\"000000000000000000000000000000b3\"}]",
        "\"end_stop\":{",
        "\"count\":12",
        "\"levels\":{\"1\":\"2L\"}",
    ] {
        assert!(text.contains(want), "{want} in the readable record: {text}");
    }
    let at = |want: &str| text.find(want);
    assert!(
        at("end_stop") < at("\"label\":\"2\"") && at("\"label\":\"2\"") < at("\"label\":\"3\"") && at("\"label\":\"3\"") < at("partition"),
        "in rail order"
    );
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");
    assert_eq!(raw["ok"]["truncated"], false);
}
