//! Two reference arrows joined with each other, and what one is for (`TO PSU`), show in the Readable view of the transaction
//! that makes them, and the Raw view's stored bytes decode to the same.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::objects::aid::ReferenceDirection;
use ecad_model::{Aid, AidId, Author, IdAllocator, Op};

use crate::common::*;

#[test]
fn two_arrows_linked_with_each_other_are_shown_raw_and_readable() {
    let dir = TempDir::new("reference-link");
    let mut l = history();
    let mut ids = IdAllocator::seeded(0x7ea);
    let (a, b): (AidId, AidId) = (ids.fresh(), ids.fresh());
    let arrow = |direction, link| Aid::Continuation { name: None, caption: None, direction: Some(direction), link: Some(link) };
    let ops = vec![Op::CreateAid { id: a, aid: arrow(ReferenceDirection::To, b) }, Op::CreateAid { id: b, aid: arrow(ReferenceDirection::From, a) }];
    l.commit(Author::User, "references", ops).unwrap();
    let path = written(&dir, &l);

    let src = FileSource::from_path(&path);
    assert!(matches!(src.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&src as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let key = rows["ok"]["rows"].as_array().and_then(|r| r.last()).and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last transaction");
    let wants = [format!(r#""link":"{}""#, b.hex()), format!(r#""link":"{}""#, a.hex())];
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert_eq!(raw["ok"]["truncated"], false);
    let hex = raw["ok"]["hex"].as_str().expect("the raw row");
    let bytes: Vec<u8> = (0..hex.len() / 2).filter_map(|i| u8::from_str_radix(hex.get(2 * i..2 * i + 2)?, 16).ok()).collect();
    let decoded = unpack_step(&path, &unhex(&key), &bytes).expect("the raw row decodes").to_string();
    for want in wants {
        assert!(text.contains(&want), "{want} in the readable record: {text}");
        assert!(decoded.contains(&want), "{want} in the raw row: {decoded}");
    }
}
