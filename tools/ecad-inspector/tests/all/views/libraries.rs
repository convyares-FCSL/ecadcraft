//! A library of a project shows in the Readable view of the step that changes it and of its own piece of a snapshot, and the Raw view's
//! stored bytes decode to the same. The Project view lists the libraries.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::objects::library::fixture;
use ecad_model::{Author, LibraryGroup, LibraryId, Op};
use serde_json::json;

use crate::common::*;

/// The Readable view of row `key` of `table`, and what the bytes of the Raw view decode to.
fn both(s: Option<&dyn Source>, path: &std::path::Path, table: &str, key: &str) -> [String; 2] {
    let readable = ask(s, json!({"op": "row", "table": table, "key": key, "form": "readable"}));
    let raw = ask(s, json!({"op": "row", "table": table, "key": key, "form": "raw"}));
    let bytes = unhex(raw["ok"]["hex"].as_str().expect("the raw row"));
    let decoded = match table {
        "transactions" => unpack_step(path, &unhex(key), &bytes).expect("the raw row decodes").to_string(),
        _ => ecad_inspector::text::decode_raw(table, &unhex(key), &bytes, &Default::default()).expect("the raw row decodes").1.to_string(),
    };
    [readable["ok"]["decoded"].to_string(), decoded]
}

#[test]
fn a_library_and_its_copy_are_shown_raw_and_readable() {
    let dir = TempDir::new("libraries");
    let mut l = history();
    let house = LibraryId(0x50);
    l.commit(Author::User, "standard", fixture(house, "House".parse().unwrap())).unwrap();
    let before = l.document().libraries()[&house].clone();
    let mut after = before.clone();
    after.off.insert(LibraryGroup::Panel);
    after.copy.as_mut().unwrap().values.insert("symbol.coil.prefix".into(), "KA".into());
    l.commit(Author::User, "library", vec![Op::SetLibrary { id: house, before: Some(before.into()), after: Some(after.into()) }]).unwrap();
    let path = written(&dir, &l);

    let src = FileSource::from_path(&path);
    assert!(matches!(src.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&src as &dyn Source);
    let rows = |table: &str| ask(s, json!({"op": "rows", "table": table, "count": 1000}))["ok"]["rows"].as_array().cloned().unwrap_or_default();
    let last = rows("transactions").last().and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last step");
    for shown in both(s, &path, "transactions", &last) {
        assert!(shown.contains(r#"{"field":["off"],"to":["panel"]}"#) && shown.contains("symbol.coil.prefix"), "{shown}");
    }
    let of_a_library =
        |k: &str| both(s, &path, "chunks", k).iter().all(|t| t.contains(r#""name":"House""#) && t.contains(r#""symbol.coil.prefix":"KA""#));
    let pieces: Vec<String> = rows("chunks").iter().filter_map(|r| r["key"].as_str().map(str::to_string)).collect();
    assert_eq!(pieces.iter().filter(|k| of_a_library(k)).count(), 1, "one piece has the library, and no other says it again");

    let project = ask(s, json!({"op": "project"}));
    let shown = project["ok"]["libraries"].as_array().unwrap().iter().find(|l| l["standard"] == json!(true)).unwrap();
    assert_eq!(
        (&shown["name"], &shown["stands_on"], &shown["off"], &shown["values"]),
        (&json!("House"), &json!("ISO"), &json!(["panel"]), &json!(1))
    );
}
