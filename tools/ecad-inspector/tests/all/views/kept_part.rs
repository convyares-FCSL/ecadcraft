//! What a project keeps of a part from a library is shown in the inspector's Readable view; the Raw view is the stored bytes.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::objects::kept_part::{KeptPart, part_ref};
use ecad_model::objects::styles::StyleBody;
use ecad_model::{Author, Op, StyleCatalogue, StyleLayer, StyleRecord};

use crate::common::*;

#[test]
fn a_part_from_a_library_is_shown_raw_and_readable() {
    let dir = TempDir::new("kept-part");
    let mut l = history();
    let part: KeptPart = serde_json::from_value(serde_json::json!({
        "line": {"manufacturer": "Example Works", "description": "Contactor, 9 A"},
        "comes_with": ["EX-S2"],
        "points": [{"label": "A1", "point": "A1"}, {"label": "13"}],
    }))
    .unwrap();
    let after = Some(StyleRecord::new("EX-09", StyleBody::Part(Box::new(part))));
    let id = part_ref(Some("Example Works"), "EX-09");
    let op = Op::SetStyle { layer: StyleLayer::Project, catalogue: StyleCatalogue::Part, id, before: None, after };
    l.commit(Author::User, "part", vec![op]).unwrap();
    let path = written(&dir, &l);

    let src = FileSource::from_path(&path);
    assert!(matches!(src.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&src as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let key = rows["ok"]["rows"].as_array().and_then(|r| r.last()).and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last transaction");
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    for want in ["EX-09", "Example Works", "Contactor, 9 A", "EX-S2", "\"label\":\"A1\""] {
        assert!(text.contains(want), "{want} in the readable record: {text}");
    }
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");
}
