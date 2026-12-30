//! A test kept in the project is shown in the Readable view of its transaction and, whole, in that of its `assets` row; the Raw views are the
//! stored bytes.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::objects::attachment::{AssetHash, AttachmentKind, MEDIA};
use ecad_model::objects::underlay::Asset;
use ecad_model::{Attachment, AttachmentId, Author, IdAllocator, Op};
use serde_json::json;

use crate::common::*;

const TEST: &str = r#"{"format":"ecad-tests/1","tests":[{"test":"","steps":[{"wait_ms":100,"note":"the coil pulls in"}]}]}"#;

#[test]
fn a_test_and_its_file_are_shown_raw_and_readable() {
    let dir = TempDir::new("kept-tests");
    let mut l = history();
    let id: AttachmentId = IdAllocator::seeded(0x0a1c).fresh();
    let hash = AssetHash(ecad_file::schema::asset_hash(TEST.as_bytes()));
    l.keep_asset(hash, Asset { media: MEDIA.into(), bytes: TEST.as_bytes().into() });
    let attachment = Attachment { name: "Pump starts".parse().unwrap(), kind: AttachmentKind::Test, hash, bytes: TEST.len() as u64 };
    l.commit(Author::User, "test", vec![Op::CreateAttachment { id, attachment: Box::new(attachment) }]).unwrap();
    let path = written(&dir, &l);

    let f = FileSource::from_path(&path);
    assert!(matches!(f.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&f as &dyn Source);
    let rows = ask(s, json!({"op": "rows", "table": "transactions", "count": 1000}));
    let key = rows["ok"]["rows"].as_array().and_then(|r| r.last()).and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last transaction");
    let readable = ask(s, json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    for want in ["CreateAttachment", "Pump starts", &hash.hex(), "test"] {
        assert!(text.contains(want), "{want} in the readable record: {text}");
    }
    let raw = ask(s, json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");

    let key = hash.hex();
    let readable = ask(s, json!({"op": "row", "table": "assets", "key": key, "form": "readable"}));
    let d = &readable["ok"]["decoded"];
    assert_eq!((d["media_type"].as_str(), d["bytes"].as_u64()), (Some(MEDIA), Some(TEST.len() as u64)), "{readable:#}");
    assert!(d.to_string().contains("the coil pulls in"), "its text can be read: {readable:#}");
    let raw = ask(s, json!({"op": "row", "table": "assets", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "{raw:#}");
}
