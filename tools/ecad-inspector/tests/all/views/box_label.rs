//! A location box's label place (its side or corner, its turn and that it is outside the box) shows in the Readable view of the
//! transaction that makes the box, and the Raw view's stored bytes decode to the same.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::{Aid, AidId, Author, BoxLabel, Compass8, IdAllocator, LocationBox, Op, TextTurn};

use crate::common::*;

#[test]
fn a_location_box_label_place_is_shown_raw_and_readable() {
    let dir = TempDir::new("box-label");
    let mut l = history();
    let mut ids = IdAllocator::seeded(0x7e9);
    let a: AidId = ids.fresh();
    let values = LocationBox { label: Some(BoxLabel { anchor: Compass8::E, rotation: TextTurn::Quarter, outside: true }), ..LocationBox::default() };
    l.commit(Author::User, "box", vec![Op::CreateAid { id: a, aid: Aid::Box(values) }]).unwrap();
    let path = written(&dir, &l);

    let src = FileSource::from_path(&path);
    assert!(matches!(src.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&src as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let key = rows["ok"]["rows"].as_array().and_then(|r| r.last()).and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last transaction");
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    let want = r#""label":{"anchor":"e","outside":true,"rotation":90}"#;
    assert!(text.contains(want), "the label place in the readable record: {text}");
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert_eq!(raw["ok"]["truncated"], false);
    let hex = raw["ok"]["hex"].as_str().expect("the raw row");
    let bytes: Vec<u8> = (0..hex.len() / 2).filter_map(|i| u8::from_str_radix(hex.get(2 * i..2 * i + 2)?, 16).ok()).collect();
    let decoded = unpack_step(&path, &unhex(&key), &bytes).expect("the raw row decodes");
    assert!(decoded.to_string().contains(want), "the label place in the raw row: {decoded}");
}
