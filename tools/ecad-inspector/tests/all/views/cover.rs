//! The order of the cover's blocks and the side of its logo are shown in the inspector's Readable view in the words of the file; the Raw view
//! is the stored bytes.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::{Author, ObjectRef, Op};

use crate::common::*;

#[test]
fn the_order_of_the_cover_is_shown_raw_and_readable() {
    let dir = TempDir::new("cover");
    let mut l = history();
    let set = |key: &str, to: &str| Op::SetProperty { object: ObjectRef::Project, key: key.into(), before: None, after: Some(to.into()) };
    let order = "revisions 2, structure_tags 1; symbol_legend; notes 1, wire_colours 1";
    l.commit(Author::User, "cover", vec![set("front.cover.blocks", order), set("front.cover.logo_side", "right")]).unwrap();
    let path = written(&dir, &l);

    let src = FileSource::from_path(&path);
    assert!(matches!(src.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&src as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let key = rows["ok"]["rows"].as_array().and_then(|r| r.last()).and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last transaction");
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    for want in ["front.cover.blocks", order, "front.cover.logo_side", "right"] {
        assert!(text.contains(want), "{want} in the readable record: {text}");
    }
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");
    assert_eq!(raw["ok"]["truncated"], false);
}
