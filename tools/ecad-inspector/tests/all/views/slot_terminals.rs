//! A PLC part's terminals are shown in the inspector's Readable view; the Raw view is the stored bytes.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::objects::slot_terminals::{PlcPart, SlotTerminals};
use ecad_model::objects::styles::StyleBody;
use ecad_model::{Author, Op, StyleCatalogue, StyleLayer, StyleRecord, StyleRef};

use crate::common::*;

#[test]
fn a_plc_parts_terminals_are_shown_raw_and_readable() {
    let dir = TempDir::new("slot-terminals");
    let mut l = history();
    let terminals: SlotTerminals = serde_json::from_value(serde_json::json!({
        "terminals": [
            {"name": "X1.3", "role": "signal", "channels": [0]},
            {"name": "X1.9", "role": "common", "channels": [0]},
            {"name": "X2.1", "role": "supply_in"},
        ],
        "supply_groups": [{"name": "Group A", "terminals": ["X2.1"], "channels": [0]}],
    }))
    .unwrap();
    let part = PlcPart { manufacturer: Some("Example Works".parse().unwrap()), terminals: Some(terminals) };
    let after = Some(StyleRecord::new("EX-SDI4", StyleBody::PlcPart(part)));
    let op = Op::SetStyle { layer: StyleLayer::Project, catalogue: StyleCatalogue::PlcPart, id: StyleRef::Own(0x93), before: None, after };
    l.commit(Author::User, "terminals", vec![op]).unwrap();
    let path = written(&dir, &l);

    let src = FileSource::from_path(&path);
    assert!(matches!(src.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&src as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let key = rows["ok"]["rows"].as_array().and_then(|r| r.last()).and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last transaction");
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    for want in ["EX-SDI4", "Example Works", "\"X1.3\"", "\"role\":\"common\"", "\"role\":\"supply_in\"", "Group A"] {
        assert!(text.contains(want), "{want} in the readable record: {text}");
    }
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");
}
