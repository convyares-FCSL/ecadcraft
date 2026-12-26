//! A shape's fill and its place from back to front are shown in the Readable view of the transaction that draws it, and the
//! Raw view is the stored bytes. Every number is made up.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::{Author, Color, FillPattern, IdAllocator, Item, ItemId, ItemKind, Op, Primitive, Pt, ShapeFill, Style};

use crate::common::*;

#[test]
fn a_shapes_fill_and_order_are_shown_raw_and_readable() {
    let dir = TempDir::new("shape-fill");
    let mut l = history();
    let mut ids = IdAllocator::seeded(0x0c11);
    let i: ItemId = ids.fresh();
    let page = *l.document().page_order().first().unwrap();
    let layer = *l.document().layers().keys().next().unwrap();
    let style = Style { layer, color: Color::ByLayer, linetype: "ByLayer".parse().unwrap(), lineweight: -1 };
    let circle = ItemKind::Primitive(Primitive::Circle { center: Pt::new(20.0, 20.0), radius: 8.0 });
    let fill = Some(ShapeFill { pattern: FillPattern::Lines { spacing: 2.5 }, color: Color::Index(7) });
    let item = Item { fill, order: 3, ..Item::new(page, style, circle) };
    l.commit(Author::User, "filled", vec![Op::AddItem { id: i, item }]).unwrap();
    let path = written(&dir, &l);

    let src = FileSource::from_path(&path);
    assert!(matches!(src.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&src as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let key = rows["ok"]["rows"].as_array().and_then(|r| r.last()).and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last transaction");
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    for part in ["\"fill\":{", "\"lines\":{\"spacing\":2.5}", "\"order\":3"] {
        assert!(text.contains(part), "{part} in the readable record: {text}");
    }
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");
    assert_eq!(raw["ok"]["truncated"], false);
}
