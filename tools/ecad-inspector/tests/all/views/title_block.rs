//! A title block with columns, rows, text styles and an arrangement for narrow sheets is shown in the inspector's Readable view in the words
//! of the file; the Raw view is the stored bytes.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::objects::shipped_title_block;
use ecad_model::objects::styles::{FrameStyle, StyleBody};
use ecad_model::objects::title_block::Narrow;
use ecad_model::{Author, Op, StyleCatalogue, StyleLayer, StyleRecord, StyleRef};

use crate::common::*;

#[test]
fn a_title_block_is_shown_raw_and_readable() {
    let dir = TempDir::new("title-block");
    let mut l = history();
    let house = shipped_title_block::house();
    let mut block = house.clone();
    block.narrow = Some(Narrow { below: 250.0, block: Box::new(house.clone()) });
    let style = Op::SetStyle {
        layer: StyleLayer::Project,
        catalogue: StyleCatalogue::Frame,
        id: StyleRef::Own(0x95),
        before: None,
        after: Some(StyleRecord::new("Works frame", StyleBody::Frame(FrameStyle { title_block: Some(block), ..FrameStyle::default() }))),
    };
    l.commit(Author::User, "title block", vec![style]).unwrap();
    let path = written(&dir, &l);

    let src = FileSource::from_path(&path);
    assert!(matches!(src.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&src as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let key = rows["ok"]["rows"].as_array().and_then(|r| r.last()).and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last transaction");
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    for want in [
        "Works frame",
        "\"size\":\"rest\"",
        "\"least\":55",
        "\"size\":\"project_column\"",
        "\"size\":\"top_row\"",
        "\"below\":250",
        "\"style\":\"drawing_number\"",
        "\"own_caption\":true",
        "\"rows\":\"settings\"",
        "project:title",
    ] {
        assert!(text.contains(want), "{want} in the readable record: {text}");
    }
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");
    assert_eq!(raw["ok"]["truncated"], false);
}
