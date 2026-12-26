//! An underlay is shown in the Readable view of its transaction, the Raw
//! view is the stored bytes, and its kept DXF is an `assets` row whose Readable form gives its media type, size and
//! the start of its text.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::objects::underlay::{Asset, AssetHash, DXF_MEDIA};
use ecad_model::{Author, IdAllocator, Op, Pt, Underlay, UnderlayId};
use serde_json::json;

use crate::common::*;

/// Long enough, and alike enough, to be stored packed.
const DXF: &[u8] =
    b"0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nVISIBLE\n0\nLINE\n8\nVISIBLE\n0\nLINE\n8\nVISIBLE\n0\nLINE\n8\nVISIBLE\n0\nENDSEC\n0\nEOF\n";

#[test]
fn an_underlay_and_its_dxf_are_shown_raw_and_readable() {
    let dir = TempDir::new("underlay-records");
    let mut l = history();
    let mut ids = IdAllocator::seeded(0x0a1a);
    let id: UnderlayId = ids.fresh();
    let page = l.document().page_order()[0];
    let hash = AssetHash(ecad_file::schema::asset_hash(DXF));
    l.keep_asset(hash, Asset { media: DXF_MEDIA.into(), bytes: DXF.into() });
    let u = Underlay { page, source: Some("C:/Plans/room.dxf".parse().unwrap()), dxf: hash, at: Pt::new(10.0, 10.0), scale: 0.5 };
    l.commit(Author::User, "underlay", vec![Op::CreateUnderlay { id, underlay: Box::new(u) }]).unwrap();
    let path = written(&dir, &l);

    let f = FileSource::from_path(&path);
    assert!(matches!(f.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&f as &dyn Source);
    let rows = ask(s, json!({"op": "rows", "table": "transactions", "count": 1000}));
    let key = rows["ok"]["rows"].as_array().and_then(|r| r.last()).and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last transaction");
    let readable = ask(s, json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    for want in ["CreateUnderlay", "C:/Plans/room.dxf", &hash.hex(), "\"scale\":0.5"] {
        assert!(text.contains(want), "{want} in the readable record: {text}");
    }
    let raw = ask(s, json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    // Raw is the stored row as written (compressed); its fields are read in the Readable view above.
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");

    let assets = ask(s, json!({"op": "rows", "table": "assets", "count": 10}));
    let rows = assets["ok"]["rows"].as_array().expect("the assets rows").clone();
    assert_eq!(rows.len(), 1, "{assets:#}");
    let key = rows[0]["key"].as_str().expect("its key").to_string();
    let readable = ask(s, json!({"op": "row", "table": "assets", "key": key, "form": "readable"}));
    let d = &readable["ok"]["decoded"];
    assert_eq!(d["media_type"], DXF_MEDIA, "{readable:#}");
    assert_eq!(d["bytes"], DXF.len(), "{readable:#}");
    assert!(d["text"].as_str().is_some_and(|t| t.contains("ENTITIES")), "{readable:#}");
    // It is stored packed: the list and both forms say so, and Raw is the row as it stands in the file.
    let raw = ask(s, json!({"op": "row", "table": "assets", "key": key, "form": "raw"}));
    for row in [&rows[0], &readable["ok"], &raw["ok"]] {
        assert_eq!(row["compression"], "zstd", "{row:#}");
        assert!(row["size"].as_u64().is_some_and(|n| n < DXF.len() as u64), "{row:#}");
    }
    let head = [&[1, DXF_MEDIA.len() as u8], DXF_MEDIA.as_bytes()].concat();
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| h.starts_with(&ecad_inspector::text::hex(&head))), "{raw:#}");

    let summary = ask(s, json!({"op": "summary"}));
    assert!(summary.get("ok").is_some(), "{summary}");
}
