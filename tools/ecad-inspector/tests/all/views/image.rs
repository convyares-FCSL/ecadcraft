//! An image is shown in the Readable view of its transaction, the Raw view is the stored bytes, and its picture is an
//! `assets` row whose Readable form gives its media type and size.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::objects::image::{AssetHash, Before, ImageMedia};
use ecad_model::objects::underlay::Asset;
use ecad_model::{Author, IdAllocator, Image, ImageId, Op};
use serde_json::json;

use crate::common::*;

const PICTURE: &[u8] = b"\x89PNG\r\n\x1a\n and the rest of a picture";

#[test]
fn an_image_and_its_picture_are_shown_raw_and_readable() {
    let dir = TempDir::new("image-records");
    let mut l = history();
    let id: ImageId = IdAllocator::seeded(0x0a1b).fresh();
    let hash = AssetHash(ecad_file::schema::asset_hash(PICTURE));
    l.keep_asset(hash, Asset { media: "image/png".into(), bytes: PICTURE.into() });
    let image = Image {
        name: "Works logo".parse().unwrap(),
        hash,
        media: ImageMedia::Png,
        px: [2000, 700],
        bytes: PICTURE.len() as u64,
        before: Some(Before { media: ImageMedia::Png, px: [4000, 1400], bytes: 7_654_321 }),
    };
    l.commit(Author::User, "image", vec![Op::CreateImage { id, image: Box::new(image) }]).unwrap();
    let path = written(&dir, &l);

    let f = FileSource::from_path(&path);
    assert!(matches!(f.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&f as &dyn Source);
    let rows = ask(s, json!({"op": "rows", "table": "transactions", "count": 1000}));
    let key = rows["ok"]["rows"].as_array().and_then(|r| r.last()).and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last transaction");
    let readable = ask(s, json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    for want in ["CreateImage", "Works logo", &hash.hex(), "image/png", "[2000,700]", "7654321"] {
        assert!(text.contains(want), "{want} in the readable record: {text}");
    }
    let raw = ask(s, json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");

    let key = hash.hex();
    let readable = ask(s, json!({"op": "row", "table": "assets", "key": key, "form": "readable"}));
    let d = &readable["ok"]["decoded"];
    assert_eq!((d["media_type"].as_str(), d["bytes"].as_u64()), (Some("image/png"), Some(PICTURE.len() as u64)), "{readable:#}");
    let raw = ask(s, json!({"op": "row", "table": "assets", "key": key, "form": "raw"}));
    // Stored as it is: Raw is the flag, the media type and the picture itself.
    assert_eq!((&readable["ok"]["compression"], &raw["ok"]["compression"]), (&json!("raw"), &json!("raw")));
    let row = [&b"\x00\x09image/png"[..], PICTURE].concat();
    assert_eq!(raw["ok"]["hex"], ecad_inspector::text::hex(&row), "{raw:#}");
}
