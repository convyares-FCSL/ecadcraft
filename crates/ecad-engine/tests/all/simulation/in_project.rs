//! Tests kept in a project on disk: each version of the project has the test it had, a clean-up takes only what nothing names, and a file
//! that is lost is said.

use serde_json::{Value, json};

use crate::common::{H, reopen};
use crate::history::branches_and_versions::{TempDir, raw, saved, verify};
use crate::images::commands::{assets, break_asset, close};

fn test(name: &str, ms: u32) -> Value {
    json!({"format": "ecad-test/1", "test": name, "steps": [{"wait_ms": ms}]})
}

fn waits(h: &mut H, name: &str) -> Value {
    h.run("tests", json!({"read": name})).unwrap()["content"]["tests"][0]["steps"][0]["wait_ms"].clone()
}

#[test]
fn undo_and_an_issued_revision_have_the_test_they_had_and_a_clean_up_leaves_it() {
    let d = TempDir::new("kept-tests");
    let (mut h, path) = saved(&d, 5201);
    let head = h.head();
    h.run("addtest", json!({"test": test("Pump", 100)})).unwrap();
    assert_eq!(h.head(), head + 1, "one step");
    h.run("projectprops", json!({"title": "Pump", "rev_scheme": {"stages": [{"kind": "letters"}]}})).unwrap();
    h.run("revision", json!({"description": "First issue", "drawn": "CVA"})).unwrap();
    raw(&mut h, "issuerevision", json!({"date": "2026-11-01"})).unwrap();
    h.run("addtest", json!({"test": test("Pump", 200)})).unwrap();
    assert_eq!(waits(&mut h, "pump"), json!(200));
    h.run("u", Value::Null).unwrap();
    assert_eq!(waits(&mut h, "Pump"), json!(100));
    h.run("redo", Value::Null).unwrap();
    h.run("removetest", json!({"test": "Pump"})).unwrap();
    assert!(h.doc().attachments().is_empty());
    h.write().unwrap();
    close(h);
    let count = assets(&path).len();

    let mut h = reopen(&path, 9);
    let v = raw(&mut h, "cleanupimages", json!({})).unwrap();
    assert_eq!((v["removed"].clone(), assets(&path).len()), (json!(0), count), "both files are named by a step");
    h.run("u", Value::Null).unwrap();
    assert_eq!(waits(&mut h, "Pump"), json!(200), "read from the file");
    close(h);
    verify(&path);
}

#[test]
fn a_test_whose_file_is_lost_or_damaged_is_said_and_adding_it_again_mends_it() {
    for (seed, damaged) in [(5202, false), (5203, true)] {
        let d = TempDir::new(if damaged { "kept-damaged" } else { "kept-lost" });
        let (mut h, path) = saved(&d, seed);
        h.run("addtest", json!({"test": test("Pump", 100)})).unwrap();
        h.write().unwrap();
        let hash = h.doc().attachments().values().next().unwrap().hash;
        close(h);
        break_asset(&path, &hash, damaged);
        let mut h = reopen(&path, 10);
        let why = h.run("tests", json!({"read": "Pump"})).unwrap_err().to_string();
        assert!(why.contains("missing from the project, or damaged"), "{why}");
        assert_eq!(h.run("tests", json!({})).unwrap()["tests"][0]["name"], json!("Pump"), "the rest works");
        h.run("addtest", json!({"test": test("Pump", 100)})).unwrap();
        h.write().unwrap();
        close(h);
        let mut h = reopen(&path, 11);
        assert_eq!(waits(&mut h, "Pump"), json!(100));
        close(h);
        verify(&path);
    }
}
