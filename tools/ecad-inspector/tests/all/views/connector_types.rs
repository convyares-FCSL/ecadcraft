//! A saved connector type is shown in the inspector's Readable view, every field of it; the Raw view is the stored bytes.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::objects::devices::Connector;
use ecad_model::objects::parts::{Accessory, Half, PartLine};
use ecad_model::objects::styles::{ConnectorLayout, SavedConnector, StyleBody};
use ecad_model::{Author, Op, StyleCatalogue, StyleLayer, StyleRecord, StyleRef};

use crate::common::*;

#[test]
fn a_saved_connector_type_is_shown_raw_and_readable() {
    let dir = TempDir::new("connector-types");
    let mut l = history();
    let named = |text: &str| PartLine { description: Some(text.parse().unwrap()), ..PartLine::default() };
    let saved = SavedConnector {
        connector: Connector {
            pin_names: ["1", "H"].into_iter().map(|n| n.parse().unwrap()).collect(),
            pin_descriptions: [("H".parse().unwrap(), "CAN H".parse().unwrap())].into_iter().collect(),
            mating: true,
            ..Connector::default()
        },
        part: named("Bus connector"),
        accessories: vec![Accessory { half: Some(Half::Plug), ..Accessory::of(named("Hood")) }],
        layout: Some(ConnectorLayout::Pins),
    };
    let style = Op::SetStyle {
        layer: StyleLayer::Project,
        catalogue: StyleCatalogue::Connector,
        id: StyleRef::Own(0x93),
        before: None,
        after: Some(StyleRecord::new("CAN bus", StyleBody::Connector(Box::new(saved)))),
    };
    l.commit(Author::User, "connector type", vec![style]).unwrap();
    let path = written(&dir, &l);

    let src = FileSource::from_path(&path);
    assert!(matches!(src.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&src as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let key = rows["ok"]["rows"].as_array().and_then(|r| r.last()).and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last transaction");
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    for want in ["CAN bus", "\"pin_names\":[\"1\",\"H\"]", "\"H\":\"CAN H\"", "Bus connector", "Hood", "\"half\":\"p\"", "\"layout\":\"pins\""] {
        assert!(text.contains(want), "{want} in the readable record: {text}");
    }
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");
}
