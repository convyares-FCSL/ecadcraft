//! docs/user/library.md, "Standard" and "In this project": a standard out of a file is picked, and a page, a symbol, a wire and a print have
//! its values. Undo brings ISO back, and the project needs no file afterwards. The standard, its values and the company's library on it are
//! made up.

use std::collections::BTreeSet;

use ecad_canvas::doc::EntityKind;
use ecad_electrical::pages::laid_out::ReportPages;
use ecad_electrical::symbols::project::project_symbols;
use ecad_electrical::symbols::taken;
use ecad_engine::dev::test_library::{MadeUp, ON_ISO, ON_SECOND};
use ecad_engine::export::printbook;
use ecad_engine::libraries::{State, used};
use ecad_model::{LibraryGroup, LibraryId};
use serde_json::{Value, json};

use super::shelf::{Computer, look, open};
use crate::common::{H, close_all, reopen};
use crate::history::branches_and_versions::{TempDir, saved};

const NORTH: LibraryId = LibraryId(0xdddd_dddd_dddd_dddd_dddd_dddd_dddd_dddd);
const HOUSE: LibraryId = LibraryId(0xeeee_eeee_eeee_eeee_eeee_eeee_eeee_eeee);

/// A computer with the second standard and the company's library on it, both open.
fn both() -> Computer {
    let c = Computer::new();
    let shelf = c.started();
    open(&shelf, &c.file("north.ecadlib", &MadeUp::second_standard()));
    open(&shelf, &c.file("house.ecadlib", &MadeUp::house(ON_SECOND)));
    c
}

/// A project on that computer.
fn on(c: &Computer, h: &mut H) {
    let shelf = c.started();
    h.project.configure(&mut h.s, |p| p.display.libraries = shelf).unwrap();
}

fn pick(h: &mut H, library: &str) -> Value {
    h.run("librarystandard", json!({"library": library})).unwrap()
}

/// The project's layers, the nearest first.
fn layers(h: &mut H) -> Vec<LibraryId> {
    h.doc().standard_layers().map(|(id, _)| id).collect()
}

/// What the project goes by of `key`, and the layer that says it.
fn counts(h: &mut H, group: &str, key: &str) -> (String, Option<String>) {
    let v = h.run("libraries", json!({"group": group})).unwrap();
    let row = v["values"].as_array().unwrap().iter().find(|r| r["key"] == key).unwrap_or_else(|| panic!("{key}")).clone();
    (row["value"].as_str().unwrap().to_string(), row["from"].as_str().map(String::from))
}

#[test]
fn a_standard_from_a_file_comes_with_what_it_stands_on_and_one_undo_brings_iso_back() {
    let c = both();
    let mut h = H::new(0x71_01);
    on(&c, &mut h);
    let before = h.doc();
    let preview = h.run("librarystandard", json!({"library": "house", "preview": true})).unwrap();
    assert_eq!((preview["changed"].as_bool(), h.doc() == before), (Some(false), true));
    let changes = preview["changes"].as_array().unwrap();
    let sheet = changes.iter().find(|c| c["key"] == "page.sheet").unwrap();
    assert_eq!((&sheet["now"], &sheet["after"], &sheet["from"]), (&json!("A3"), &json!("A2"), &json!("Example House Style")));
    let head = h.p(|p| p.ledger.head());
    let done = pick(&mut h, "house");
    assert_eq!((done["change_count"].clone(), h.p(|p| p.ledger.head())), (preview["change_count"].clone(), head + 1), "one step");
    assert_eq!(layers(&mut h), [HOUSE, NORTH, ecad_library::BASE], "ISO is not below it");
    assert!(!h.doc().libraries().contains_key(&ecad_library::ISO));
    assert_eq!(counts(&mut h, "pages", "page.sheet"), ("A2".into(), Some(HOUSE.hex())));
    assert_eq!(counts(&mut h, "tags", "print.reference_style"), ("page-column".into(), Some(NORTH.hex())));
    h.run("undo", json!({})).unwrap();
    assert_eq!(h.doc(), before);
}

/// The texts of every page as printed, each with its height.
fn printed(h: &mut H) -> Vec<(String, f64)> {
    let (doc, tol) = (h.doc(), h.p(|p| p.tolerance));
    let (d, _) = printbook::build_in(&doc, doc.page_order(), &BTreeSet::new(), tol, Some(&ReportPages::build(&doc)), false, true).unwrap();
    let text = |k: &EntityKind| if let EntityKind::Text(t) = k { Some((t.value.to_string(), t.height)) } else { None };
    d.model.iter().filter_map(|e| text(&e.kind)).collect()
}

/// The values of a picked standard are what is drawn with: a page, a symbol, a wire and what is printed.
#[test]
fn a_page_a_symbol_a_wire_and_a_print_have_its_values() {
    let c = both();
    let mut h = H::new(0x71_02);
    on(&c, &mut h);
    pick(&mut h, "north");
    h.run("newpage", json!({})).unwrap();
    let doc = h.doc();
    let sheet = ecad_model::document::sheet::sheet_of(&doc, *doc.page_order().last().unwrap());
    assert_eq!(sheet.as_preset().map(|p| p.name.as_str()), Some("A4"));
    h.run("place", json!({"symbol": "coil", "at": [60, 60]})).unwrap();
    let doc = h.doc();
    let own = project_symbols(&doc);
    assert_eq!((own.len(), own[0].lineage), (1, taken::identity(NORTH, 101)), "its own coil");
    let of = *doc.devices().keys().last().unwrap();
    let tag = ecad_electrical::devices::tags::tag_of(&doc, of).unwrap().to_string();
    assert!(tag.starts_with("CR"), "its letter, and no dash: {tag}");
    h.points_at(&[(100.0, 100.0), (150.0, 100.0)]);
    h.run("wire", json!({"points": [[100, 100], [150, 100]]})).unwrap();
    h.run("renumber", json!({"kind": "wires", "scope": "all"})).unwrap();
    let texts = printed(&mut h);
    assert!(texts.contains(&(tag.clone(), 3.0)), "{tag} in {texts:?}");
    assert!(texts.iter().any(|(t, _)| t == "0001"), "four digits: {texts:?}");
    while layers(&mut h).contains(&NORTH) {
        h.run("undo", json!({})).unwrap();
    }
    assert_eq!(layers(&mut h), [ecad_library::ISO, ecad_library::BASE]);
    h.run("place", json!({"symbol": "coil", "at": [60, 60]})).unwrap();
    assert!(project_symbols(&h.doc()).is_empty() && printed(&mut h).contains(&("-K01".into(), 2.5)));
}

/// Its file is gone: the project opens, is drawn and is printed as before.
#[test]
fn the_project_needs_no_file_of_it() {
    let (c, t) = (both(), TempDir::new("standard"));
    let (mut h, _) = saved(&t, 0x71_03);
    on(&c, &mut h);
    pick(&mut h, "house");
    h.run("place", json!({"symbol": "coil", "at": [100, 150]})).unwrap();
    let at = t.path("kept.ecadproj");
    h.run("saveas", json!({"path": at})).unwrap();
    let before = h.doc();
    close_all(&mut h.s);
    // A computer that never had the files.
    let mut h = reopen(&at, 0x71_03);
    on(&Computer::new(), &mut h);
    assert_eq!(h.doc(), before);
    h.run("place", json!({"symbol": "coil", "at": [140, 150]})).unwrap();
    assert_eq!((used(&h.doc(), HOUSE)[0].placed, project_symbols(&h.doc()).len()), (2, 1));
    // One that was never placed here is nowhere to be had, and ISO's is not drawn in its place.
    let off = h.run("librarygroup", json!({"library": "house", "group": "symbols", "on": false})).unwrap();
    assert_eq!(off["changed"], true);
    let before = h.doc();
    let e = h.run("place", json!({"symbol": "coil", "at": [180, 150]})).unwrap_err();
    assert!(e.contains("Northern Standard draws `coil`") && e.contains("Open it first"), "{e}");
    assert_eq!(h.doc(), before);
}

/// Turning a group off lets the layer below answer, and takes nothing that is drawn away.
#[test]
fn a_group_that_is_off_lets_the_one_below_answer_and_changes_no_symbol() {
    let c = both();
    let mut h = H::new(0x71_04);
    on(&c, &mut h);
    pick(&mut h, "house");
    h.run("place", json!({"symbol": "coil", "at": [100, 150]})).unwrap();
    let (devices, drawn) = (h.doc().devices().clone(), h.doc().representations().clone());
    let off = |h: &mut H, group: &str| h.run("librarygroup", json!({"library": "house", "group": group, "on": false})).unwrap();
    off(&mut h, "pages");
    assert_eq!(counts(&mut h, "pages", "page.sheet"), ("A4".into(), Some(NORTH.hex())));
    off(&mut h, "symbols");
    assert_eq!((h.doc().devices(), h.doc().representations()), (&devices, &drawn));
    let doc = h.doc();
    assert_eq!(doc.stand_in("coil").map(|(l, _)| l.name.as_str()), Some("Northern Standard"));
    let again = off(&mut h, "symbols");
    assert_eq!(again["changed"], false);
    for (library, why) in [("Base", "last answer"), ("ISO", "No layer")] {
        let e = h.run("librarygroup", json!({"library": library, "group": "pages", "on": false})).unwrap_err();
        assert!(e.contains(why), "{e}");
    }
    assert!(h.doc().libraries()[&HOUSE].off.contains(&LibraryGroup::Pages));
}

/// What the project sets itself stays, and is counted as such.
#[test]
fn the_projects_own_layer_stays_on_top_of_the_picked_standard() {
    let c = both();
    let mut h = H::new(0x71_05);
    on(&c, &mut h);
    h.run("standard", json!({"new": "Our own"})).unwrap();
    pick(&mut h, "north");
    let doc = h.doc();
    let names: Vec<&str> = doc.standard_layers().map(|(_, l)| l.name.as_str()).collect();
    assert_eq!(names, ["Our own", "Northern Standard", "Base"]);
    assert_eq!(doc.picked_standard().map(|(id, _)| id), Some(NORTH));
    pick(&mut h, "iso");
    assert_eq!(h.doc().standard_layers().count(), 3);
}

#[test]
fn a_standard_that_lacks_what_it_stands_on_is_refused_in_words() {
    let c = Computer::new();
    let shelf = c.started();
    open(&shelf, &c.file("house.ecadlib", &MadeUp::house(ON_SECOND)));
    open(&shelf, &c.file("example.ecadlib", &MadeUp::default()));
    let mut h = H::new(0x71_06);
    on(&c, &mut h);
    let refused = |h: &mut H, name: &str| h.run("librarystandard", json!({"library": name})).unwrap_err();
    assert!(refused(&mut h, "house").contains("Open it first"));
    assert!(refused(&mut h, "example").contains("only picked from"));
    let choices = shelf.standards();
    assert_eq!(choices.iter().map(|c| (c.name.as_str(), c.why_not.is_none())).collect::<Vec<_>>(), [("ISO", true), ("Example House Style", false)]);
    open(&shelf, &c.file("north.ecadlib", &MadeUp::second_standard()));
    assert!(shelf.standards().iter().all(|c| c.why_not.is_none()));
}

/// A library is checked with the opened one that it stands on: a key that is there already is a mistake, unless it replaces that.
#[test]
fn a_clash_with_the_opened_library_below_is_named() {
    let c = Computer::new();
    let shelf = c.started();
    let clash = MadeUp { files: Vec::new(), symbols: 2, ..MadeUp::house(ON_SECOND) };
    open(&shelf, &c.file("house.ecadlib", &clash));
    assert_eq!(shelf.listed()[1].left_out().len(), 0);
    open(&shelf, &c.file("north.ecadlib", &MadeUp::second_standard()));
    let house = &shelf.listed()[1];
    assert_eq!(house.state, State::UpToDate);
    assert!(house.left_out().iter().any(|f| f.to_string().contains("part_1")), "{:?}", house.left_out());
    let work = shelf.work();
    look(&shelf);
    assert_eq!(shelf.work(), work, "nothing is taken apart again");
}

/// On ISO the company's library replaces only what it says.
#[test]
fn a_company_library_on_iso_keeps_the_rest_of_iso() {
    let c = Computer::new();
    let shelf = c.started();
    open(&shelf, &c.file("house.ecadlib", &MadeUp::house(ON_ISO)));
    let mut h = H::new(0x71_07);
    on(&c, &mut h);
    pick(&mut h, "house");
    assert_eq!(layers(&mut h), [HOUSE, ecad_library::ISO, ecad_library::BASE]);
    h.run("place", json!({"symbol": "lamp", "at": [100, 150]})).unwrap();
    assert!(project_symbols(&h.doc()).is_empty(), "ISO's own lamp");
    h.run("place", json!({"symbol": "coil", "at": [140, 150]})).unwrap();
    assert_eq!(project_symbols(&h.doc()).len(), 1);
}

/// The keys of the default values that ISO alone says.
fn of_iso() -> Vec<String> {
    let [iso, base] = ecad_iso::libraries().unwrap() else { panic!("there are two libraries") };
    let [iso, base] = [iso, base].map(|l| l.read().contents.defaults);
    let values = iso.iter().map(|d| &d.is).filter(|d| !d.key.starts_with("styles.") && !d.key.starts_with("fields."));
    let values: Vec<_> = values.map(|d| d.key.clone()).collect();
    assert!(!values.is_empty() && values.iter().all(|k| base.iter().all(|d| d.is.key != *k)), "the base gives none of them");
    values
}

/// What `doc` goes by of the default value `key`.
fn goes_by(doc: &ecad_model::Document, key: &str) -> String {
    use ecad_model::registry::{Resolved, Source, default_of};
    let entry = ecad_drawing_style::REGISTRY.known(key).unwrap_or_else(|| panic!("{key}"));
    Resolved { value: default_of(doc, entry), from: Source::Builtin }.text()
}

/// A standard that stands on the base owes ISO nothing: no value, no potential, no supply and no tag letter of it is read.
#[test]
fn nothing_of_iso_is_read_with_a_standard_that_stands_on_the_base() {
    let c = both();
    let mut h = H::new(0x71_08);
    on(&c, &mut h);
    assert!(h.doc().stands_on_iso() && h.doc().known_potentials().iter().any(|p| p.name.as_ref().is_some_and(|n| n.as_str() == "L1")));
    let supplies = |h: &mut H| h.run("wiresettings", json!({})).unwrap()["incoming"]["usual"].as_array().unwrap().len();
    assert!(supplies(&mut h) > 0);
    let iso: Vec<_> = of_iso().into_iter().map(|key| (goes_by(&h.doc(), &key), key)).collect();
    for standard in ["north", "house"] {
        pick(&mut h, standard);
        let doc = h.doc();
        assert!(!doc.stands_on_iso());
        for (iso, key) in &iso {
            assert_ne!(goes_by(&doc, key), *iso, "{key}");
        }
        assert!(doc.known_potentials().is_empty());
        assert_eq!(supplies(&mut h), 0);
        assert_eq!(goes_by(&doc, "symbol.coil.prefix"), "CR");
    }
    // With a group off that only the standard says, the standard still answers: nothing is below it, and ISO is not asked.
    for library in ["house", "north"] {
        h.run("librarygroup", json!({"library": library, "group": "pages", "on": false})).unwrap();
    }
    assert_eq!(goes_by(&h.doc(), "page.sheet"), "A2");
    let sheet = ecad_model::document::sheet::sheet_of(&h.doc(), h.doc().page_order()[0]);
    assert_eq!(sheet.as_preset().map(|p| p.name.as_str()), Some("A2"));
}

/// One that lacks values is opened and picked from. It can't be a standard, nor can one that stands on it, and each missing value is named.
#[test]
fn a_standard_that_lacks_three_values_names_them_and_is_not_picked() {
    const LACKS: [&str; 3] = ["cable.prefix", "page.sheet", "rating.method"];
    let c = Computer::new();
    let shelf = c.started();
    open(&shelf, &c.file("north.ecadlib", &MadeUp::second_standard().without(&LACKS)));
    open(&shelf, &c.file("house.ecadlib", &MadeUp::house(ON_SECOND)));
    let north = shelf.listed()[1].clone();
    assert_eq!(north.state, State::UpToDate);
    let mut said: Vec<String> = north.left_out().iter().map(ToString::to_string).collect();
    said.sort();
    let want = LACKS.map(|k| format!("defaults.toml: `{k}` has no value in this library or in the one it stands on. Give one."));
    assert_eq!(said, want);
    assert!(!shelf.find("gadget").is_empty(), "its symbols are offered");
    let mut h = H::new(0x71_09);
    on(&c, &mut h);
    let before = h.doc();
    for name in ["north", "house"] {
        let e = h.run("librarystandard", json!({"library": name})).unwrap_err();
        assert!(e.contains("Northern Standard can't be a standard") && LACKS.iter().all(|k| e.contains(k)), "{e}");
    }
    assert_eq!(h.doc(), before);
    assert!(shelf.standards().iter().all(|c| c.why_not.is_none() == (c.name == "ISO")));
}

/// ISO's symbols are a library beside such a standard: offered once a person turned them on, and never drawn unasked.
#[test]
fn the_symbols_of_iso_are_offered_beside_another_standard_only_when_turned_on() {
    let c = both();
    let mut h = H::new(0x71_0a);
    on(&c, &mut h);
    let listed = |h: &mut H| h.run("symbols", json!({"query": "lamp"})).unwrap()["symbols"].as_array().unwrap().len();
    let offered = |h: &mut H| h.run("libraryfiles", json!({})).unwrap()["libraries"][0]["groups"][0]["offered"].clone();
    assert!(listed(&mut h) > 0 && offered(&mut h) == true);
    pick(&mut h, "north");
    assert!(listed(&mut h) == 0 && offered(&mut h) == false);
    let e = h.run("place", json!({"symbol": "lamp", "at": [60, 60]})).unwrap_err();
    assert!(e.contains("Northern Standard has no symbol `lamp`"), "{e}");
    h.run("place", json!({"symbol": "coil", "at": [60, 60]})).unwrap();
    h.run("libraryoffer", json!({"library": "iso", "group": "symbols", "on": true})).unwrap();
    assert!(listed(&mut h) > 0 && offered(&mut h) == true);
    h.run("place", json!({"symbol": "lamp", "at": [100, 60]})).unwrap();
    h.run("libraryoffer", json!({"library": "iso", "group": "symbols", "on": false})).unwrap();
    pick(&mut h, "iso");
    assert!(listed(&mut h) > 0 && offered(&mut h) == true, "a project on ISO has its own switch");
}
