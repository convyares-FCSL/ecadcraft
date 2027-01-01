//! A symbol of a library placed in a project: the project has a copy of its own, and knows where it came from.

use ecad_electrical::symbols::project::{PROJECT_SYMBOLS, project_by_key, project_symbols};
use ecad_electrical::symbols::taken;
use ecad_engine::dev::test_library::MadeUp;
use ecad_engine::libraries::used;
use ecad_model::LibraryId;
use serde_json::{Value, json};

use super::shelf::{Computer, look, open};
use crate::common::{H, close_all, reopen};
use crate::history::branches_and_versions::{TempDir, saved};

const LIBRARY: LibraryId = LibraryId(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa);

/// A project on a computer with the library `made_up`.
fn project(seed: u64, c: &Computer, made_up: &MadeUp) -> H {
    let shelf = c.started();
    open(&shelf, &c.file("example.ecadlib", made_up));
    let mut h = H::new(seed);
    h.project.configure(&mut h.s, |p| p.display.libraries = shelf).unwrap();
    h
}

fn place(h: &mut H, symbol: &str, x: f64) -> Result<Value, String> {
    h.run("place", json!({"symbol": symbol, "at": [x, 150]}))
}

#[test]
fn a_placed_symbol_is_the_projects_own_copy_with_its_origin() {
    let c = Computer::new();
    let mut h = project(0x51_01, &c, &MadeUp::default());
    let head = h.p(|p| p.ledger.head());
    place(&mut h, "example:part_1", 100.0).unwrap();
    assert_eq!(h.p(|p| p.ledger.head()), head + 1, "one step");
    place(&mut h, "example:part_1", 140.0).unwrap();
    let doc = h.doc();
    let own = project_symbols(&doc);
    assert_eq!(own.len(), 1, "one copy, placed twice");
    let origin = own[0].def.origin.as_ref().unwrap();
    assert_eq!((origin.library, origin.definition, origin.library_seq), (LIBRARY, taken::identity(LIBRARY, 1), 1));
    let took = used(&doc, LIBRARY);
    assert_eq!((took.len(), took[0].name.as_str(), took[0].placed, took[0].edited), (1, "Example part 1", 2, false));
    h.run("undo", json!({})).unwrap();
    h.run("undo", json!({})).unwrap();
    assert!(project_symbols(&h.doc()).is_empty());
}

/// It needs no library from then on: the file opens, and the symbol is placed again by its key.
#[test]
fn the_copy_goes_with_the_project_file() {
    let (c, t) = (Computer::new(), TempDir::new("taken"));
    let shelf = c.started();
    open(&shelf, &c.file("example.ecadlib", &MadeUp::default()));
    let (mut h, _) = saved(&t, 0x51_02);
    h.project.configure(&mut h.s, |p| p.display.libraries = shelf).unwrap();
    place(&mut h, "example:part_2", 100.0).unwrap();
    h.run("saveas", json!({"path": t.path("copy.ecadproj")})).unwrap();
    let before = h.doc();
    close_all(&mut h.s);
    let mut h = reopen(&t.path("copy.ecadproj"), 0x51_02);
    assert_eq!(h.doc(), before);
    place(&mut h, "part_2", 140.0).unwrap();
    assert_eq!(used(&h.doc(), LIBRARY)[0].placed, 2);
}

/// The project's copy counts, so that one drawing never shows a symbol in two ways.
#[test]
fn a_newer_library_does_not_change_what_the_project_has() {
    let c = Computer::new();
    let mut h = project(0x51_03, &c, &MadeUp::default());
    place(&mut h, "example:part_1", 100.0).unwrap();
    let shelf = h.p(|p| p.display.libraries.clone());
    c.file("example.ecadlib", &MadeUp { version: "2.0", symbols: 5, ..MadeUp::default() });
    look(&shelf);
    place(&mut h, "example:part_1", 140.0).unwrap();
    assert_eq!(project_symbols(&h.doc()).len(), 1);
}

#[test]
fn an_edited_copy_is_the_projects_and_still_says_where_it_came_from() {
    let c = Computer::new();
    let mut h = project(0x51_04, &c, &MadeUp::default());
    place(&mut h, "example:part_1", 100.0).unwrap();
    let doc = h.doc();
    let v = project_by_key(&doc, "part_1").unwrap();
    let params = json!({
        "definition": v.id.hex(), "name": "Wide part", "key": "part_1",
        "graphics": [{"kind": "line", "a": [-5, 0], "b": [5, 0]}],
        "points": [{"key": "L", "at": [0, 5]}, {"key": "N", "at": [0, -5]}],
        "slots": [{"text": "tag", "at": [0, 8]}], "defaults": {"prefix": "M", "family": "actuators"},
    });
    h.run("symboledit", params).unwrap();
    let doc = h.doc();
    let now = project_by_key(&doc, "part_1").unwrap();
    assert_eq!((now.lineage, now.def.origin.as_ref().unwrap().library), (v.lineage, PROJECT_SYMBOLS));
    assert_eq!(taken::library_of(now.def), Some(LIBRARY));
    assert!(used(&doc, LIBRARY)[0].edited);
}

/// A key that the project or ISO has already gets a number.
#[test]
fn a_key_that_is_taken_gets_a_number() {
    let c = Computer::new();
    let mut h = project(0x51_05, &c, &MadeUp::default());
    let other = c.file("other.ecadlib", &MadeUp { id: 'b', short: "other", name: "Other Works", ..MadeUp::default() });
    let shelf = h.p(|p| p.display.libraries.clone());
    open(&shelf, &other);
    place(&mut h, "example:part_1", 100.0).unwrap();
    place(&mut h, "other:part_1", 140.0).unwrap();
    let doc = h.doc();
    let mut keys: Vec<&str> = project_symbols(&doc).iter().filter_map(|v| v.key()).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["part_1", "part_1_2"]);
}

#[test]
fn a_library_or_a_symbol_that_is_not_there_is_refused_in_words() {
    let c = Computer::new();
    let mut h = project(0x51_06, &c, &MadeUp::default());
    assert!(place(&mut h, "example:nothing", 100.0).unwrap_err().contains("has no symbol \"nothing\""));
    assert!(place(&mut h, "nobody:part_1", 100.0).unwrap_err().contains("No library \"nobody\""));
}

/// What the screen does, by command.
#[test]
fn the_commands_list_open_offer_and_remove() {
    let c = Computer::new();
    let file = c.file("example.ecadlib", &MadeUp::default());
    let mut h = H::new(0x51_07);
    let shelf = c.started();
    h.project.configure(&mut h.s, |p| p.display.libraries = shelf).unwrap();
    let head = h.p(|p| p.ledger.head());
    let opened = h.run("libraryopen", json!({"file": file, "wait": 60})).unwrap();
    assert_eq!((&opened["reading"], &opened["libraries"][1]["short"]), (&json!(false), &json!("example")));
    place(&mut h, "example:part_3", 100.0).unwrap();
    let off = h.run("libraryoffer", json!({"library": "example", "group": "symbols", "on": false})).unwrap();
    assert_eq!(off["libraries"][1]["groups"][0], json!({"group": "symbols", "holds": {"symbols": 3}, "offered": false}));
    assert!(h.run("libraryoffer", json!({"library": "example", "group": "gadgets", "on": false})).unwrap_err().contains("one of symbols"));
    let listed = h.run("libraryfiles", json!({"wait": 60})).unwrap();
    assert_eq!(listed["libraries"][1]["used"], json!(["Example part 3"]));
    assert!(h.run("libraryremove", json!({"library": "ISO"})).unwrap_err().contains("can't be removed"));
    let left = h.run("libraryremove", json!({"library": "Example Works"})).unwrap();
    assert_eq!(left["libraries"].as_array().unwrap().len(), 1);
    assert_eq!(h.p(|p| p.ledger.head()), head + 1, "only the symbol is a change of the project");
}
