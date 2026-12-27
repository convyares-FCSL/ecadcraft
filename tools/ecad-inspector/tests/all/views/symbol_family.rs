//! A symbol's family and whether it has a polarity show in the Readable view of the transaction that embeds the
//! symbol, and the Raw view's stored bytes decode to the same.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::{Author, Definition, DefinitionId, IdAllocator, Op, SymbolDefaults, SymbolFamily};

use crate::common::*;

#[test]
fn a_symbols_family_and_polarity_are_shown_raw_and_readable() {
    let dir = TempDir::new("symbol-family");
    let mut l = history();
    let mut ids = IdAllocator::seeded(0x7e8);
    let d: DefinitionId = ids.fresh();
    let definition = Definition {
        name: "my contact".parse().unwrap(),
        defaults: SymbolDefaults { family: Some(SymbolFamily::Contacts), has_polarity: true, ..SymbolDefaults::default() },
        ..Definition::new("d".parse().unwrap())
    };
    l.commit(Author::User, "symbol", vec![Op::EmbedDefinition { id: d, definition }]).unwrap();
    let path = written(&dir, &l);

    let src = FileSource::from_path(&path);
    assert!(matches!(src.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&src as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let key = rows["ok"]["rows"].as_array().and_then(|r| r.last()).and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last transaction");
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    for want in [r#""family":"contacts""#, r#""has_polarity":true"#] {
        assert!(text.contains(want), "{want} in the readable record: {text}");
    }
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert_eq!(raw["ok"]["truncated"], false);
    let hex = raw["ok"]["hex"].as_str().expect("the raw row");
    let bytes: Vec<u8> = (0..hex.len() / 2).filter_map(|i| u8::from_str_radix(hex.get(2 * i..2 * i + 2)?, 16).ok()).collect();
    // The stored bytes are packed: they decode, as the file reads them, to the same family.
    let (_, decoded) = ecad_inspector::text::decode_raw("transactions", &unhex(&key), &bytes).expect("the raw row decodes");
    for want in [r#""family":"contacts""#, r#""has_polarity":true"#] {
        assert!(decoded.to_string().contains(want), "{want} in the raw row: {decoded}");
    }
}
