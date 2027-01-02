//! A library of a project shows in the Readable view of the step that changes it and of its own piece of a snapshot, and the Raw view's
//! stored bytes decode to the same. So does where the copy of a terminal type and of a report came from. The Project view lists the libraries.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::objects::library::fixture;
use ecad_model::{Author, DefinitionId, LibraryGroup, LibraryId, Op, StandIn};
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
    let coil = StandIn { key: "house_coil".parse().unwrap(), symbol: DefinitionId(0x77) };
    after.copy.as_mut().unwrap().replaces.insert("coil".parse().unwrap(), coil);
    l.commit(Author::User, "library", vec![Op::SetLibrary { id: house, before: Some(before.into()), after: Some(after.into()) }]).unwrap();
    let path = written(&dir, &l);

    let src = FileSource::from_path(&path);
    assert!(matches!(src.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&src as &dyn Source);
    let rows = |table: &str| ask(s, json!({"op": "rows", "table": table, "count": 1000}))["ok"]["rows"].as_array().cloned().unwrap_or_default();
    let last = rows("transactions").last().and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last step");
    for shown in both(s, &path, "transactions", &last) {
        assert!(shown.contains(r#"{"field":["off"],"to":["panel"]}"#) && shown.contains("symbol.coil.prefix"), "{shown}");
        assert!(shown.contains("replaces") && shown.contains("house_coil"), "{shown}");
    }
    let of_a_library = |k: &str| {
        both(s, &path, "chunks", k)
            .iter()
            .all(|t| t.contains(r#""name":"House""#) && t.contains(r#""symbol.coil.prefix":"KA""#) && t.contains("house_coil"))
    };
    let pieces: Vec<String> = rows("chunks").iter().filter_map(|r| r["key"].as_str().map(str::to_string)).collect();
    assert_eq!(pieces.iter().filter(|k| of_a_library(k)).count(), 1, "one piece has the library, and no other says it again");

    let project = ask(s, json!({"op": "project"}));
    let shown = project["ok"]["libraries"].as_array().unwrap().iter().find(|l| l["standard"] == json!(true)).unwrap();
    assert_eq!(
        (&shown["name"], &shown["stands_on"], &shown["off"], &shown["values"]),
        (&json!("House"), &json!("ISO"), &json!(["panel"]), &json!(1))
    );
}

#[test]
fn where_a_copy_came_from_is_shown_raw_and_readable() {
    use ecad_model::objects::devices::TerminalTypeRef;
    use ecad_model::objects::library::LibraryOrigin;
    use ecad_model::objects::report::{Report, WIRE_LIST, ready_made};
    use ecad_model::objects::styles::{StyleBody, TerminalType};
    use ecad_model::{ContentHash, StyleCatalogue, StyleLayer, StyleRecord};

    let dir = TempDir::new("origins");
    let mut l = history();
    let origin = |key: &str, hash: u8| Some(LibraryOrigin { library: LibraryId(0x11), key: key.parse().unwrap(), hash: ContentHash([hash; 32]) });
    let body = TerminalType { levels: vec!["1".parse().unwrap(), "2".parse().unwrap()], breaks: true, ..TerminalType::default() };
    let body = TerminalType {
        rated_current: Some(ecad_model::geometry::units::Amps(6.3)),
        rated_voltage: Some(ecad_model::geometry::units::Volts(800.0)),
        wire_sizes: ecad_model::objects::wire_range::WireRange::parse("0.14-4"),
        ..body
    };
    let record = StyleRecord { origin: origin("fuse_terminal", 0xab), ..StyleRecord::new("Fuse terminal", StyleBody::TerminalType(body)) };
    let id = TerminalTypeRef::of(LibraryId(0x11), "fuse_terminal").style();
    let report = Report { name: "Our wires".parse().unwrap(), origin: origin("wire_list", 0xcd), ..ready_made(WIRE_LIST).unwrap() };
    let ops = vec![
        Op::SetStyle { layer: StyleLayer::Project, catalogue: StyleCatalogue::TerminalType, id: id.clone(), before: None, after: Some(record) },
        Op::CreateReport { id: WIRE_LIST, report },
    ];
    l.commit(Author::User, "origins", ops).unwrap();
    let path = written(&dir, &l);

    let src = FileSource::from_path(&path);
    assert!(matches!(src.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&src as &dyn Source);
    let rows = |table: &str| ask(s, json!({"op": "rows", "table": table, "count": 1000}))["ok"]["rows"].as_array().cloned().unwrap_or_default();
    let last = rows("transactions").last().and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last step");
    let says = |t: &str| {
        let hashes = [[0xab_u8; 32], [0xcd; 32]].map(|h| ContentHash(h).hex());
        [
            "terminal_type",
            "Fuse terminal",
            "fuse_terminal",
            "wire_list",
            "Our wires",
            "rated_current",
            "6.3",
            "rated_voltage",
            "800",
            "wire_sizes",
            "0.14-4",
        ]
        .iter()
        .all(|w| t.contains(w))
            && t.contains(&id.text())
            && hashes.iter().all(|h| t.contains(h.as_str()))
    };
    for shown in both(s, &path, "transactions", &last) {
        assert!(says(&shown), "{shown}");
    }
    // The snapshot has the two in one piece or in two.
    let pieces: Vec<String> = rows("chunks").iter().filter_map(|r| r["key"].as_str().map(str::to_string)).collect();
    let shown: Vec<[String; 2]> = pieces.iter().map(|k| both(s, &path, "chunks", k)).collect();
    for form in [0, 1] {
        assert!(says(&shown.iter().map(|p| p[form].as_str()).collect::<String>()), "form {form}");
    }
}
