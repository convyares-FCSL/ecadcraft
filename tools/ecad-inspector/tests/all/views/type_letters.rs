//! What a type letter stands for shows in the Readable view of the transaction that types it, and the Raw view's stored bytes
//! decode to the same.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::naming::prefix::TagPrefix;
use ecad_model::{Author, Op};

use crate::common::*;

#[test]
fn what_a_type_letter_stands_for_is_shown_raw_and_readable() {
    let dir = TempDir::new("type-letters");
    let mut l = history();
    let before = l.document().settings().clone();
    let mut after = before.clone();
    after.letter_words.insert(TagPrefix::stored("K").unwrap(), "Contactors and relays".parse().unwrap());
    l.commit(Author::User, "letters", vec![Op::SetProjectSettings { before, after }]).unwrap();
    let path = written(&dir, &l);

    let src = FileSource::from_path(&path);
    assert!(matches!(src.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&src as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let key = rows["ok"]["rows"].as_array().and_then(|r| r.last()).and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last transaction");
    let want = r#"{"field":["letter_words"],"to":{"K":"Contactors and relays"}}"#;
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    assert!(readable["ok"]["decoded"].to_string().contains(want), "{readable}");
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    let hex = raw["ok"]["hex"].as_str().expect("the raw row");
    let decoded = unpack_step(&path, &unhex(&key), &unhex(hex)).expect("the raw row decodes").to_string();
    assert!(decoded.contains(want), "{decoded}");
}
