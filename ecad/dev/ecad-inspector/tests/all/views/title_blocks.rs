//! A title block whose field shows `print:generated` (when a report page's rows last changed) is shown in the
//! Readable view of the transaction that stores it, and the Raw view is the stored bytes.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::objects::styles::frame::FrameStyle;
use ecad_model::objects::styles::{StyleBody, StyleRecord};
use ecad_model::objects::title_block::{Align, Binding, BlockItem, IfEmpty, Ink, PrintField, Rect, TextDraw, TitleBlockLayout};
use ecad_model::{Author, Op, StyleCatalogue, StyleLayer, StyleRef};

use crate::common::*;

#[test]
fn a_generated_field_is_shown_raw_and_readable() {
    let dir = TempDir::new("title-block-generated");
    let mut l = history();
    let mut block = TitleBlockLayout::blank(180.0, 40.0);
    block.items.push(BlockItem::Field {
        at: Rect::new(10.0, 0.0, 25.0, 12.5),
        bind: Binding::Print(PrintField::Generated),
        label: Some("Generated".into()),
        draw: TextDraw { size: 2.5, bold: false, align: Align::Left, colour: Ink::Ink },
        if_empty: IfEmpty::Blank,
    });
    let style = FrameStyle { title_block: Some(block), ..FrameStyle::default() };
    let record = StyleRecord::new("Reports", StyleBody::Frame(style));
    let op = Op::SetStyle { layer: StyleLayer::Project, catalogue: StyleCatalogue::Frame, id: StyleRef::Own(1), before: None, after: Some(record) };
    l.commit(Author::User, "frame", vec![op]).unwrap();
    let path = written(&dir, &l);
    let f = FileSource::from_path(&path);
    assert!(matches!(f.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&f as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let rows = rows["ok"]["rows"].as_array().cloned().unwrap_or_default();
    let key = rows.last().and_then(|r| r["key"].as_str().map(str::to_string)).unwrap();
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    for want in ["SetStyle", "frame", "print:generated", "Generated"] {
        assert!(text.contains(want), "{want} in the readable records: {text}");
    }
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");
}
