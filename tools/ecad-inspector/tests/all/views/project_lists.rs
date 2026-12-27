//! The inspector shows the project's locations and functions with their full designations, a page's location, and a
//! location moved under another in its Readable and Raw views.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::{Author, DesignationEntry, IdAllocator, Language, ListDescription, ListTag, Location, LocationId, Op, Page, PageId};

use crate::common::*;

#[test]
fn the_project_s_trees_and_a_moved_location_are_shown_raw_and_readable() {
    let dir = TempDir::new("072e-project");
    let mut l = history();
    let mut ids = IdAllocator::seeded(72);
    let loc: LocationId = ids.fresh();
    let mut entry = Location::new(loc, ListTag::new("+CP1").unwrap());
    entry.descriptions.insert(Language::German, ListDescription::new("Hauptschrank").unwrap());
    let room: LocationId = ids.fresh();
    let add = |e: &Location| Op::AddDesignation(DesignationEntry::Location(e.clone()));
    l.commit(Author::User, "list", vec![add(&entry), add(&Location::new(room, ListTag::new("+ROOM").unwrap()))]).unwrap();
    let moved = Location { parent: Some(room), ..entry.clone() };
    let op = Op::ModifyDesignation { before: DesignationEntry::Location(entry), after: DesignationEntry::Location(moved) };
    l.commit(Author::User, "move", vec![op]).unwrap();
    let page: PageId = ids.fresh();
    let mut p = Page::titled("Supply").unwrap();
    p.location = Some(loc);
    let index = l.document().page_order().len();
    l.commit(Author::User, "page", vec![Op::AddPage { id: page, page: p, index }]).unwrap();
    let path = written(&dir, &l);

    // Readable: the CLI log names the op and the entry.
    let log = run(&[path.to_str().unwrap(), "log", "main", "--last", "3"]).unwrap();
    for want in ["AddDesignation", "+CP1", "german", "Hauptschrank", "ModifyDesignation", "parent"] {
        assert!(log.contains(want), "{want} in the readable log: {log}");
    }
    let f = FileSource::from_path(&path);
    assert!(matches!(f.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&f as &dyn Source);

    // The model views: the trees and the page's location by its full designation.
    let pr = ask(s, serde_json::json!({"op": "project"}));
    let locations = pr["ok"]["locations"].to_string();
    assert!(locations.contains("+ROOM+CP1") && locations.contains(r#"{"german":"Hauptschrank"}"#), "{pr}");
    let pages = ask(s, serde_json::json!({"op": "pages"}));
    assert!(pages["ok"].to_string().contains("\"location\":\"+ROOM+CP1\""), "{pages}");

    // Readable and Raw rows of the move's transaction.
    let all = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let rows = all["ok"]["rows"].as_array().cloned().unwrap_or_default();
    let mut found = None;
    for r in &rows {
        let key = r["key"].as_str().unwrap().to_string();
        let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
        let decoded = readable["ok"]["decoded"].to_string();
        if decoded.contains("ModifyDesignation") {
            assert!(decoded.contains(&format!(r#""of":{{"location":"{}"}}"#, loc.hex())), "the entry it moves: {decoded}");
            let change = format!(r#"{{"field":["location","parent"],"to":"{}"}}"#, room.hex());
            assert!(decoded.contains(&change), "the new parent, and nothing that stayed: {decoded}");
            found = Some(key);
        }
    }
    let key = found.expect("a transaction with ModifyDesignation");
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    let r = f.store().unwrap().reader().unwrap();
    let mut bytes = None;
    r.raw_rows(|t, k, v| {
        if t == "transactions" && ecad_inspector::text::hex(k) == key {
            bytes = Some(v.to_vec());
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(raw["ok"]["hex"], ecad_inspector::text::hex(&bytes.unwrap()));
}
