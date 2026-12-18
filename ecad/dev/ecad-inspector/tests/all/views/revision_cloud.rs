//! A revision cloud (a closed polyline whose segments bulge) is shown with its bulges in the Readable view of the
//! transaction that draws it, and the Raw view is the stored bytes. Every number is made up.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::{Author, Bulges, IdAllocator, Item, ItemId, ItemKind, Op, Primitive, Pt, Style};

use crate::common::*;

#[test]
fn a_revision_clouds_bulges_are_shown_raw_and_readable() {
    let dir = TempDir::new("revision-cloud");
    let mut l = history();
    let mut ids = IdAllocator::seeded(0x0c10);
    let i: ItemId = ids.fresh();
    let page = *l.document().page_order().first().unwrap();
    let layer = *l.document().layers().keys().next().unwrap();
    let style = Style { layer, color: ecad_model::Color::ByLayer, linetype: "ByLayer".parse().unwrap(), lineweight: -1 };
    let outline = vec![Pt::new(0.0, 0.0), Pt::new(30.0, 0.0), Pt::new(30.0, 20.0), Pt::new(0.0, 20.0)];
    let cloud = Primitive::Polyline { vertices: outline, closed: true, bulges: Bulges::from_values([0.5, 0.5, 0.5, -0.25]) };
    l.commit(Author::User, "cloud", vec![Op::AddItem { id: i, item: Item { page, style, kind: ItemKind::Primitive(cloud) } }]).unwrap();
    let path = written(&dir, &l);

    let src = FileSource::from_path(&path);
    assert!(matches!(src.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&src as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let key = rows["ok"]["rows"].as_array().and_then(|r| r.last()).and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last transaction");
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    assert!(text.contains("\"bulges\":{\"0\":0.5,\"1\":0.5,\"2\":0.5,\"3\":-0.25}"), "the bulges in the readable record: {text}");
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");
    assert_eq!(raw["ok"]["truncated"], false);
}
