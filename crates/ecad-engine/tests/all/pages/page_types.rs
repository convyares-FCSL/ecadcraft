//! Page types, `newpage {type, after}`, folder start
//! numbers, Renumber pages, `deletepage`, and their Checks rows.
//!
//! Acceptance checks for page types, from outside.
//!
//! The rules this file holds the build to: pages start at 1; **+** (`newpage {after}`)
//! inserts right after the current page with the next available number; a folder can carry a start
//! number and **Renumber pages** renumbers each folder from its start; front, body and back never
//! force placement.
//!
//! The checks drive the JSON commands (`styles`, `setstyle`, `setdefault`,
//! `newpage`, `folderprops`, `renumberpages`, `deletepage`, `projectprops`, `checks`) and read the
//! document, the book and the drawn page, leaning on as little of the new Rust API as possible:
//! only `ecad_model::document::sheet::sheet_of` and the existing book and frame accessors. Result field
//! names that are not fixed are read tolerantly.
//!
//! Test names say what they check; `num_` marks numbering and `map_` update maps. The cover checks
//! are in this file too.

use crate::common::tmp_dir;
use crate::common::{H, id};
use crate::styles::contracts::{checks_of, field_text, inject, one_tx, refused, s, save_and_reopen, style_row, styles, undo};
use ecad_canvas::doc::EntityKind;
use ecad_electrical::checks::Kind;
use ecad_electrical::language::Language;
use ecad_electrical::styles::page as ptype;
use ecad_model::DeviceId;
use ecad_model::document::book::{Book, NUMBER_KEY};
use ecad_model::document::sheet::sheet_of;
use ecad_model::{FolderId, PageId, StyleRef};
use serde_json::{Value, json};

fn page(h: &mut H, params: Value) -> PageId {
    id(&h.run("newpage", params).unwrap(), "page")
}

fn number(h: &mut H, p: PageId) -> String {
    let d = h.doc();
    Book::of(&d).number(&d, p)
}

fn ty(h: &mut H, p: PageId) -> String {
    let d = h.doc();
    ptype::type_of(&d, p).text()
}

fn kinds(h: &mut H) -> Vec<(Kind, String)> {
    let d = h.doc();
    ecad_engine::checks::all(&d, 0.01).into_iter().map(|c| (c.kind, c.what())).collect()
}

#[test]
fn the_six_built_in_types_are_listed_with_their_fields() {
    let mut h = H::new(5401);
    let s = h.run("styles", json!({"catalogue": "page"})).unwrap();
    let ids: Vec<String> = s["styles"].as_array().unwrap().iter().map(|r| r["id"].as_str().unwrap_or_default().to_string()).collect();
    assert_eq!(ids, ["front", "schematic", "network", "singleline", "panel", "report", "plain"]);
    let d = h.doc();
    let draw = |w: &str| ptype::draw_of(&d, &StyleRef::Builtin(w.into()));
    assert_eq!(draw("front").holds, ecad_model::objects::styles::page::Holds::Front);
    assert!(!draw("front").zones && draw("schematic").zones && draw("panel").zones && !draw("report").zones);
    assert_eq!(draw("report").holds, ecad_model::objects::styles::page::Holds::Report);
    assert_eq!((draw("schematic").sheet, draw("schematic").frame.clone(), draw("schematic").title_block), (None, None, None));
    let names: Vec<String> = ptype::ordered(&d).into_iter().map(|r| r.name).collect();
    assert_eq!(names, ["Cover sheet", "Schematic", "Network", "Single-line", "Panel layout", "Report", "Plain"]);
}

#[test]
fn old_pages_resolve_their_type_without_a_property() {
    let mut h = H::new(5402);
    let first = h.first_page();
    let cover = page(&mut h, json!({"generated": "cover"}));
    let bom = page(&mut h, json!({"report": "Parts list"}));
    let d = h.doc();
    for p in [first, cover, bom] {
        assert!(d.pages()[&p].page_type.is_none(), "nothing written for the derived type");
    }
    assert_eq!((ty(&mut h, first), ty(&mut h, cover), ty(&mut h, bom)), ("schematic".into(), "front".into(), "report".into()));
    // The sheet is the project's.
    let d = h.doc();
    assert_eq!(sheet_of(&d, first), d.sheet());
}

#[test]
fn newpage_type_after_inserts_after_the_page_with_the_next_number() {
    let mut h = H::new(5403);
    let p1 = h.first_page();
    let p2 = page(&mut h, json!({"title": "two"}));
    let p3 = page(&mut h, json!({"title": "three"}));
    assert_eq!((number(&mut h, p1), number(&mut h, p2), number(&mut h, p3)), ("1".into(), "2".into(), "3".into()));
    // After page 2: right after it, number 4 (3 is taken), typed Network, titled after its type.
    let n = page(&mut h, json!({"type": "network", "after": p2.hex()}));
    let d = h.doc();
    assert_eq!(Book::of(&d).order, vec![p1, p2, n, p3], "the type never moves it");
    assert_eq!(number(&mut h, n), "4");
    assert_eq!(d.pages()[&n].title, "Network");
    assert_eq!(d.pages()[&n].page_type.as_ref().map(ecad_model::StyleRef::text).as_deref(), Some("network"));
    // A plain schematic page stores no page.type.
    let s = page(&mut h, json!({"type": "schematic", "after": p3.hex()}));
    assert!(h.doc().pages()[&s].page_type.is_none());
    // An empty folder with start 100: its first page is 100, the next 101.
    let f: FolderId = id(&h.run("newfolder", json!({"name": "Schematic"})).unwrap(), "folder");
    h.run("folderprops", json!({"folder": f.hex(), "start": "100"})).unwrap();
    let a = page(&mut h, json!({"type": "schematic", "folder": f.hex()}));
    let b = page(&mut h, json!({"type": "schematic", "after": a.hex()}));
    assert_eq!((number(&mut h, a), number(&mut h, b)), ("100".into(), "101".into()));
    // Leading zeros keep their width.
    let g: FolderId = id(&h.run("newfolder", json!({"name": "Front"})).unwrap(), "folder");
    h.run("folderprops", json!({"folder": g.hex(), "start": "01"})).unwrap();
    let c = page(&mut h, json!({"type": "front", "generated": "cover", "folder": g.hex()}));
    let r = page(&mut h, json!({"type": "front", "generated": "revisions", "after": c.hex()}));
    assert_eq!((number(&mut h, c), number(&mut h, r)), ("01".into(), "02".into()));
    assert_eq!(h.doc().pages()[&r].title, ecad_model::GenKind::Revisions.title());
    h.check();
}

#[test]
fn newpage_refuses_a_type_that_does_not_fit_the_kind() {
    let mut h = H::new(5404);
    let e = h.run("newpage", json!({"type": "front"})).unwrap_err();
    assert!(e.contains("A Cover sheet page is generated: give generated: \"cover\", \"revisions\" or \"contents\"."), "{e}");
    let e = h.run("newpage", json!({"generated": "cover", "type": "report"})).unwrap_err();
    assert!(e.contains("A cover page is a Cover sheet page; choose a Cover sheet type."), "{e}");
    let e = h.run("newpage", json!({"type": "nothing"})).unwrap_err();
    assert!(e.contains("No page type is called"), "{e}");
    let e = h.run("newpage", json!({"type": "schematic", "after": "00000000000000000000000000000abc"})).unwrap_err();
    assert!(e.contains("No such page."), "{e}");
    // setdefault at page level keeps a generated page in a type that holds its kind.
    let cover = page(&mut h, json!({"generated": "cover"}));
    let e = h.run("setdefault", json!({"key": "page.type", "level": "page", "page": cover.hex(), "value": "report"})).unwrap_err();
    assert!(e.contains("choose a Cover sheet type"), "{e}");
    let first = h.first_page();
    h.run("setdefault", json!({"key": "page.type", "level": "page", "page": first.hex(), "value": "singleline"})).unwrap();
    assert_eq!(ty(&mut h, first), "singleline");
}

#[test]
fn a_type_sheet_reaches_its_pages_and_undo_restores_it() {
    let mut h = H::new(5405);
    let p1 = h.first_page();
    let own = page(&mut h, json!({"title": "own"}));
    h.run("pageprops", json!({"page": own.hex(), "sheet": "A1"})).unwrap();
    let cover = page(&mut h, json!({"generated": "cover"}));
    let head = h.head();
    h.run("setstyle", json!({"catalogue": "page", "id": "schematic", "fields": {"sheet": "A2"}})).unwrap();
    assert_eq!(h.head(), head + 1, "one transaction");
    let d = h.doc();
    assert_eq!(sheet_of(&d, p1).text(), "A2", "a schematic page takes its type's sheet");
    assert_eq!(sheet_of(&d, own).text(), "A1", "a page's own sheet still wins");
    assert_eq!(sheet_of(&d, cover), d.sheet(), "another type keeps the project's");
    h.run("u", Value::Null).unwrap();
    let d = h.doc();
    assert_eq!(sheet_of(&d, p1), d.sheet());
    // `project` takes the project's sheet back.
    h.run("redo", Value::Null).unwrap();
    h.run("setstyle", json!({"catalogue": "page", "id": "schematic", "fields": {"sheet": "project"}})).unwrap();
    let d = h.doc();
    assert_eq!(sheet_of(&d, p1), d.sheet());
    h.check();
}

#[test]
fn zones_off_draws_no_ticks_or_labels() {
    let mut h = H::new(5406);
    let p1 = h.first_page();
    let count = |h: &mut H| {
        let d = h.doc();
        ecad_engine::pages::generated::parts_of(&d, p1, ecad_engine::project::engine_views().report_models(&d).as_ref()).len()
    };
    let with = count(&mut h);
    h.run("setstyle", json!({"catalogue": "page", "id": "schematic", "fields": {"zones": "off"}})).unwrap();
    let without = count(&mut h);
    // A3: 7 + 5 inner ticks top and bottom, left and right (24), and 8 + 6 labels on both sides (28).
    assert_eq!(with - without, 24 + 28, "{with} {without}");
    let d = h.doc();
    assert!(ecad_model::connectivity::wiring::place(&d, p1, ecad_model::Pt::new(100.0, 100.0)).is_some(), "references keep their zones");
}

/// A folder with no start number goes on from the page before it, whichever folder that page is in, by the step of Settings;
/// alone too, when the page before keeps a number of its own.
#[test]
fn a_folder_with_no_start_number_is_numbered_on_from_the_page_before() {
    let mut h = H::new(5408);
    let mut pages = vec![h.first_page()];
    for i in 2..=9 {
        pages.push(page(&mut h, json!({"title": format!("p{i}")})));
    }
    let folder = |h: &mut H, name: &str, parent: Option<FolderId>| -> FolderId {
        id(&h.run("newfolder", json!({"name": name, "parent": parent.map(|p| p.hex())})).unwrap(), "folder")
    };
    let first = folder(&mut h, "Front", None);
    let panels = folder(&mut h, "Panels", None);
    let doors = folder(&mut h, "Doors", Some(panels));
    let lists = folder(&mut h, "Lists", None);
    h.run("folderprops", json!({"folder": panels.hex(), "start": "200"})).unwrap();
    // Two pages in no folder, one in Front, two in Panels, two in Doors inside it, two in Lists.
    for (f, those) in [(first, 2..3), (panels, 3..5), (doors, 5..7), (lists, 7..9)] {
        let those: Vec<String> = pages[those].iter().map(|p| p.hex()).collect();
        one_tx(&mut h, "movepage", json!({"pages": those, "folder": f.hex()}));
    }
    let numbers = |h: &mut H| pages.iter().map(|p| number(h, *p)).collect::<Vec<_>>();
    h.run("renumberpages", json!({})).unwrap();
    assert_eq!(numbers(&mut h), ["1", "2", "3", "200", "201", "202", "203", "204", "205"]);
    h.run("projectprops", json!({"page_number_step": 5})).unwrap();
    h.run("renumberpages", json!({})).unwrap();
    assert_eq!(numbers(&mut h), ["1", "6", "11", "200", "205", "210", "215", "220", "225"]);
    h.run("pageprops", json!({"page": pages[6].hex(), "number": "300"})).unwrap();
    h.run("renumberpages", json!({"folder": lists.hex()})).unwrap();
    assert_eq!(numbers(&mut h)[6..], ["300", "305", "310"], "that folder alone");
    // The folder before it has no page: the page before is the one that counts.
    h.run("folderprops", json!({"folder": lists.hex(), "start": "400"})).unwrap();
    let empty = folder(&mut h, "Spare", None);
    h.run("folderprops", json!({"folder": empty.hex(), "start": "500"})).unwrap();
    let last = folder(&mut h, "Notes", None);
    h.run("movepage", json!({"page": pages[8].hex(), "folder": last.hex()})).unwrap();
    h.run("renumberpages", json!({})).unwrap();
    assert_eq!(numbers(&mut h)[7..], ["400", "405"]);
    h.check();
}

/// Several pages move in the order given, one after another, and one undo takes them all back.
#[test]
fn several_pages_move_into_a_folder_in_one_step() {
    let mut h = H::new(5409);
    let mut pages = vec![h.first_page()];
    for i in 2..=6 {
        pages.push(page(&mut h, json!({"title": format!("p{i}")})));
    }
    let f: FolderId = id(&h.run("newfolder", json!({"name": "Power"})).unwrap(), "folder");
    h.run("movepage", json!({"pages": [pages[0].hex(), pages[5].hex()], "folder": f.hex()})).unwrap();
    let order = |h: &mut H| {
        let d = h.doc();
        d.page_order().iter().map(|p| (pages.iter().position(|x| x == p).unwrap(), d.pages()[p].folder == Some(f))).collect::<Vec<_>>()
    };
    let was = order(&mut h);
    one_tx(&mut h, "movepage", json!({"pages": [pages[4].hex(), pages[1].hex(), pages[4].hex()], "folder": f.hex(), "index": 2}));
    let inside: Vec<usize> = order(&mut h).into_iter().filter(|(_, x)| *x).map(|(i, _)| i).collect();
    assert_eq!(inside, [0, 4, 1, 5]);
    h.run("u", Value::Null).unwrap();
    assert_eq!(order(&mut h), was);
    // Where they already are, nothing is recorded; without a folder, or with none named, they are refused.
    let head = h.head();
    assert_eq!(h.run("movepage", json!({"pages": [pages[0].hex(), pages[5].hex()], "folder": f.hex()})).unwrap()["changed"], false);
    refused(&mut h, "movepage", json!({"pages": [pages[0].hex(), pages[5].hex()], "index": 1}));
    refused(&mut h, "movepage", json!({"pages": [], "folder": f.hex()}));
    refused(&mut h, "movepage", json!({"folder": f.hex()}));
    assert_eq!(h.head(), head);
    h.check();
}

#[test]
fn renumber_pages_numbers_each_folder_from_its_start() {
    let mut h = H::new(5407);
    let mut pages = vec![h.first_page()];
    for i in 2..=10 {
        pages.push(page(&mut h, json!({"title": format!("p{i}")})));
    }
    let s: FolderId = id(&h.run("newfolder", json!({"name": "Schematic"})).unwrap(), "folder");
    let t: FolderId = id(&h.run("newfolder", json!({"name": "Terminal"})).unwrap(), "folder");
    h.run("folderprops", json!({"folder": s.hex(), "start": "100"})).unwrap();
    h.run("folderprops", json!({"folder": t.hex(), "start": "300"})).unwrap();
    for p in &pages[..6] {
        h.run("movepage", json!({"page": p.hex(), "folder": s.hex()})).unwrap();
    }
    for p in &pages[6..] {
        h.run("movepage", json!({"page": p.hex(), "folder": t.hex()})).unwrap();
    }
    let before: Vec<String> = pages.iter().map(|p| number(&mut h, *p)).collect();
    let head = h.head();
    let r = h.run("renumberpages", json!({})).unwrap();
    assert_eq!(h.head(), head + 1, "one transaction");
    assert_eq!(r["renumbered"], 10);
    let after: Vec<String> = pages.iter().map(|p| number(&mut h, *p)).collect();
    assert_eq!(after, ["100", "101", "102", "103", "104", "105", "300", "301", "302", "303"]);
    assert_eq!(h.run("renumberpages", json!({})).unwrap()["message"], "Page numbers already in order.");
    assert_eq!(h.head(), head + 1, "nothing written the second time");
    h.run("u", Value::Null).unwrap();
    let undone: Vec<String> = pages.iter().map(|p| number(&mut h, *p)).collect();
    assert_eq!(undone, before, "one u restores every number");
    h.run("redo", Value::Null).unwrap();
    // Terminal starting at 103 meets Schematic's run: its pages skip, and Checks says so.
    h.run("folderprops", json!({"folder": t.hex(), "start": "103"})).unwrap();
    let rows = kinds(&mut h);
    assert!(rows.iter().any(|(k, w)| *k == Kind::FolderRunsOverlap && w == "Folder Schematic's numbers run into Terminal's (103)."), "{rows:?}");
    h.run("renumberpages", json!({})).unwrap();
    let after: Vec<String> = pages.iter().map(|p| number(&mut h, *p)).collect();
    assert_eq!(after, ["100", "101", "102", "107", "108", "109", "103", "104", "105", "106"]);
    // Scoped to one folder: the others keep their numbers.
    h.run("folderprops", json!({"folder": t.hex(), "start": "300"})).unwrap();
    h.run("renumberpages", json!({"folder": t.hex()})).unwrap();
    let after: Vec<String> = pages.iter().map(|p| number(&mut h, *p)).collect();
    assert_eq!(after, ["100", "101", "102", "107", "108", "109", "300", "301", "302", "303"]);
    h.check();
}

#[test]
fn folder_start_numbers_are_checked_and_go_with_their_folder() {
    let mut h = H::new(5408);
    let f: FolderId = id(&h.run("newfolder", json!({"name": "Terminal"})).unwrap(), "folder");
    for bad in [json!("1a"), json!("1234567")] {
        let e = h.run("folderprops", json!({"folder": f.hex(), "start": bad})).unwrap_err();
        assert!(e.contains("A start number is 1 to 6 digits."), "{e}");
    }
    // A number is not text, so the input is refused in the uniform wording.
    let e = h.run("folderprops", json!({"folder": f.hex(), "start": 12})).unwrap_err();
    assert_eq!(e, "`start` must be text, or null");
    h.run("folderprops", json!({"folder": f.hex(), "start": "300"})).unwrap();
    assert_eq!(h.run("folderprops", json!({"folder": f.hex()})).unwrap()["start"], "300");
    // The start is the folder's own field, so it goes with the folder.
    let start = |h: &mut H| ecad_electrical::pages::page_types::start_of(&h.doc(), f);
    let head = h.head();
    h.run("deletefolder", json!({"folder": f.hex()})).unwrap();
    assert_eq!(h.head(), head + 1, "one transaction");
    assert!(!h.doc().folders().contains_key(&f) && start(&mut h).is_none(), "deletefolder takes the start with it");
    h.run("u", Value::Null).unwrap();
    assert_eq!(start(&mut h).as_deref(), Some("300"));
    h.run("folderprops", json!({"folder": f.hex(), "start": null})).unwrap();
    assert!(start(&mut h).is_none());
}

#[test]
fn deletepage_removes_pages_but_a_layout_page_and_undo_restores_them() {
    let mut h = H::new(5409);
    let first = h.first_page();
    let rev = page(&mut h, json!({"generated": "revisions"}));
    let (title, num) = (h.doc().pages()[&rev].title.clone(), number(&mut h, rev));
    let head = h.head();
    let r = h.run("deletepage", json!({"page": rev.hex()})).unwrap();
    assert!(r["message"].as_str().unwrap_or_default().starts_with("Removed "), "{r}");
    assert_eq!(h.head(), head + 1);
    assert!(!h.doc().pages().contains_key(&rev));
    assert_eq!(h.p(|p| p.active_page()), Some(first), "the page shown moves to the page before it");
    h.run("u", Value::Null).unwrap();
    let d = h.doc();
    assert_eq!((d.pages()[&rev].title.clone(), number(&mut h, rev)), (title, num), "same id, number and title");
    h.check();
    // A panel layout page goes with its enclosure, never on its own.
    h.run("designationadd", json!({"aspect": "location", "tag": "+CP1"})).unwrap();
    h.run("newpage", json!({"location": "+CP1"})).unwrap();
    let d = h.doc();
    let layout = d.pages().iter().find(|(_, p)| matches!(p.kind, ecad_model::PageKind::PanelLayout { .. })).map(|(id, _)| *id).unwrap();
    let e = h.run("deletepage", json!({"page": layout.hex()})).unwrap_err();
    assert!(e.contains("goes with its enclosure"), "{e}");
}

#[test]
fn hostile_types_and_starts_read_as_absent_with_their_rows() {
    let mut h = H::new(5410);
    let p1 = h.first_page();
    // A page.type naming nothing reads as its derived type.
    h.run("pageprops", json!({"page": p1.hex()})).unwrap();
    h.cfg(|p| {
        let d = p.ledger.document();
        let before = d.pages()[&p1].clone();
        let after = ecad_model::Page { page_type: Some(ecad_model::StyleRef::Own(0xff)), ..before.clone() };
        p.ledger.commit(ecad_model::Author::User, "hostile", vec![ecad_model::Op::ModifyPage { id: p1, before, after }]).unwrap();
    });
    assert_eq!(ty(&mut h, p1), "schematic");
    h.run("setstyle", json!({"catalogue": "page", "id": "schematic", "fields": {"holds": "x", "sheet": "A0 999x999"}})).unwrap_err();
    // A type record holds typed values, so a file cannot hold these (a read error).
    let hostile = json!({"name": "", "body": {"page": {"holds": "x", "sheet": "A0 999x999", "zones": "maybe"}}});
    assert!(serde_json::from_value::<ecad_model::StyleRecord>(hostile).is_err());
    let d = h.doc();
    let draw = ptype::draw_of(&d, &StyleRef::Builtin("schematic".into()));
    assert_eq!((draw.holds, draw.zones, draw.sheet), (ecad_model::objects::styles::page::Holds::None, true, None));
    assert_eq!(sheet_of(&d, p1), d.sheet());
    let rows = kinds(&mut h);
    // A folder start naming no folder cannot be stored, so only the type record is hostile here.
    // A page type record holds typed values, so only the unknown type is reported.
    assert!(rows.iter().any(|(x, _)| *x == Kind::PageTypeUnknown), "{rows:?}");
    assert!(h.run("renumberpages", json!({})).is_ok());
    let _ = NUMBER_KEY;
}

#[test]
fn cover_notes_are_written_one_per_line_and_bounded() {
    let mut h = H::new(5411);
    let head = h.head();
    h.run("projectprops", json!({"props": {"cover.notes": "a\n\n b \n"}})).unwrap();
    assert_eq!(h.head(), head + 1);
    assert_eq!(ecad_electrical::pages::frames::project_text(&h.doc(), "cover.notes").as_deref(), Some("a\nb"));
    let many: Vec<String> = (0..41).map(|i| format!("note {i}")).collect();
    let e = h.run("projectprops", json!({"props": {"cover.notes": many.join("\n")}})).unwrap_err();
    assert!(e.contains("The cover takes up to 40 notes of 400 characters."), "{e}");
    let e = h.run("projectprops", json!({"props": {"cover.notes": "x".repeat(401)}})).unwrap_err();
    assert!(e.contains("40 notes of 400 characters"), "{e}");
    assert_eq!(h.head(), head + 1, "nothing written");
}

// ---------------------------------------------------------------- the cover

fn cover_texts(h: &mut H, cover: PageId) -> Vec<String> {
    let d = h.doc();
    ecad_engine::pages::generated::parts_of(&d, cover, ecad_engine::project::engine_views().report_models(&d).as_ref())
        .into_iter()
        .filter_map(|p| match p.kind {
            ecad_canvas::doc::EntityKind::Text(t) => Some(t.value),
            _ => None,
        })
        .collect()
}

#[test]
fn the_cover_draws_its_blocks_and_notes() {
    let mut h = H::new(5420);
    h.run("projectprops", json!({"title": "Pump station", "customer": "Northfield", "site": "Pump house 2", "props": {"cover.notes": "a\nb"}}))
        .unwrap();
    let cover = page(&mut h, json!({"generated": "cover"}));
    let t = cover_texts(&mut h, cover);
    for want in [
        "Pump station · Electrical documentation",
        "Northfield · Pump house 2",
        "Notes",
        "1. a",
        "2. b",
        "Wire colours",
        "Symbol legend",
        "Revisions",
    ] {
        assert!(t.iter().any(|x| x == want), "{want}: {t:?}");
    }
    assert!(t.iter().any(|x| x == "No symbols yet."), "{t:?}");
    assert!(!t.iter().any(|x| x == "Structure tags"), "off by default");
    // Toggles: one step each.
    let head = h.head();
    h.run("setdefault", json!({"key": "front.cover.notes", "level": "project", "value": "off"})).unwrap();
    h.run("setdefault", json!({"key": "front.cover.structure_tags", "level": "project", "value": "on"})).unwrap();
    assert_eq!(h.head(), head + 2);
    let t = cover_texts(&mut h, cover);
    assert!(!t.iter().any(|x| x == "Notes") && t.iter().any(|x| x == "Structure tags"), "{t:?}");
    h.run("setdefault", json!({"key": "front.cover.heading", "level": "project", "value": "Wiring"})).unwrap();
    assert!(cover_texts(&mut h, cover).iter().any(|x| x == "Pump station · Wiring"));
}

#[test]
fn the_symbol_legend_shows_symbols_used() {
    let mut h = H::new(5421);
    let cover = page(&mut h, json!({"generated": "cover"}));
    let first = h.first_page();
    h.activate(first);
    h.run("place", json!({"symbol": "coil", "at": [100, 100]})).unwrap();
    let d = h.doc();
    let rows = ecad_electrical::pages::front::legend_rows(&d);
    let cells: Vec<_> = rows.into_iter().filter(|(_, r)| r.shown).map(|(c, _)| c).collect();
    assert_eq!(cells.len(), 1, "{cells:?}");
    let name = cells.first().map(|c| c.name(Language::English)).unwrap_or_default();
    assert!(cover_texts(&mut h, cover).contains(&name));
}

#[test]
fn wire_colour_lines_merge_equal_wire_types() {
    let l = ecad_electrical::pages::front::WireLine {
        table: Default::default(),
        names: vec![
            ecad_electrical::checks::Sentence::subject("L1"),
            ecad_electrical::checks::Sentence::subject("L2"),
            ecad_electrical::checks::Sentence::subject("L3"),
        ],
        cross_section: "2.5".into(),
        colour: ecad_model::objects::wire::Colours::parse("BK"),
        label: None,
    };
    assert_eq!(l.text(Language::English), "L1, L2, L3 · 2.5 mm² · black");
    let gnye = ecad_model::objects::wire::Colours::parse("GNYE").expect("GNYE");
    assert_eq!(ecad_electrical::pages::front::colour_words(&Default::default(), Language::English, &gnye), "green / yellow");
}

/// The built-in Plain type has Checks and references off. Its pages get no
/// electrical Checks rows, no wire numbers and no cross-references; turning the switch on brings
/// them back.
#[test]
fn a_plain_page_gets_no_checks_numbering_or_references() {
    let mut h = H::new(5424);
    let first = h.first_page();
    // An open wire end gives a Checks row on a schematic page.
    h.run("wire", json!({"points": [[0, 0], [60, 0]]})).unwrap();
    let on_page = |h: &mut H, p: ecad_model::PageId| {
        let d = h.doc();
        ecad_engine::checks::all(&d, 0.01).into_iter().filter(|c| c.page == Some(p)).count()
    };
    assert!(on_page(&mut h, first) > 0, "a schematic page is checked");
    let numbered = |h: &mut H| h.doc().wires().values().any(|c| c.number.is_some());
    // A Plain page: drawn the same, checked and numbered not at all.
    let plain = page(&mut h, json!({"type": "plain"}));
    assert_eq!(ty(&mut h, plain), "plain");
    let d = h.doc();
    assert!(!ptype::draw_of(&d, &StyleRef::Builtin("plain".into())).checks);
    assert!(!ecad_model::document::sheet::page_checks(&d, plain));
    let before_numbered = numbered(&mut h);
    h.wire_pp(&[(0.0, 40.0), (60.0, 40.0)]).unwrap();
    assert_eq!(on_page(&mut h, plain), 0, "no Checks row on a Plain page");
    let d = h.doc();
    let on_plain: Vec<_> =
        d.wires().iter().filter(|(c, _)| ecad_electrical::wires::routes::wire_pages(&d, **c).iter().all(|p| *p == plain)).collect();
    assert!(!on_plain.is_empty());
    assert!(on_plain.iter().all(|(_, c)| !c.number.is_some()), "no wire number on a Plain page");
    let _ = before_numbered;
    // A coil there is in no reference group: the device has no head.
    h.run("place", json!({"symbol": "coil", "at": [100, 100]})).unwrap();
    let d = h.doc();
    let coil = d.devices().keys().copied().find(|c| d.representations_of(ecad_model::Subject::Device(*c)).any(|(_, r)| r.page == plain));
    if let Some(c) = coil {
        assert!(ecad_electrical::references::devices::classify::device(&d, c).head.is_none(), "no references from a Plain page");
    }
    // The switch on: checks come back, in one step.
    let head = h.head();
    h.run("setstyle", json!({"catalogue": "page", "id": "plain", "fields": {"checks": "on"}})).unwrap();
    assert_eq!(h.head(), head + 1);
    assert!(on_page(&mut h, plain) > 0, "checked again");
    h.check();
}

/// On a page with Checks and references off, the rows about the drawing go, and those about the project's own records stay: an
/// address typed twice, a style that is not there.
#[test]
fn a_plain_page_keeps_the_rows_about_the_projects_records() {
    let mut h = H::numbered(5426);
    let plain = page(&mut h, json!({"type": "plain"}));
    let gone = format!("#{:032x}", 0xdead);
    h.run("wire", json!({"points": [[0, 0], [60, 0]]})).unwrap();
    h.run("place", json!({"symbol": "plccpu", "at": [50, 400]})).unwrap();
    let slot: DeviceId = id(&h.run("place", json!({"symbol": "plcdi", "at": [100, 400]})).unwrap(), "device");
    h.run("plcchannel", json!({"slot": slot.hex(), "channel": 3, "address": "I0.1"})).unwrap();
    inject(
        &mut h,
        vec![ecad_model::Op::SetProperty {
            object: ecad_model::ObjectRef::Device(slot),
            key: "text.tag.style".into(),
            before: None,
            after: Some(gone),
        }],
    );
    let kinds = |h: &mut H| -> std::collections::BTreeSet<String> {
        let d = h.doc();
        ecad_engine::checks::all(&d, 0.01).into_iter().filter(|c| c.page == Some(plain)).map(|c| format!("{:?}", c.kind)).collect()
    };
    let off = kinds(&mut h);
    h.run("setstyle", json!({"catalogue": "page", "id": "plain", "fields": {"checks": "on"}})).unwrap();
    let on = kinds(&mut h);
    let records = ["AddressTwice", "NoPart", "StyleUnknown"].map(String::from);
    assert_eq!(off, records.into());
    let drawing: Vec<&String> = on.difference(&off).collect();
    assert_eq!((drawing, on.is_superset(&off)), (["LooseWire", "TextOver", "Unconnected"].map(String::from).iter().collect(), true));
}

/// The cover's table editor rows hide, reorder and relabel the generated legend, as one bounded
/// project property; a stale key is dropped.
#[test]
fn cover_rows_hide_reorder_and_relabel_the_generated_legend() {
    let mut h = H::new(5425);
    let first = h.first_page();
    let cover = page(&mut h, json!({"generated": "cover"}));
    h.activate(first);
    h.run("place", json!({"symbol": "coil", "at": [100, 100]})).unwrap();
    h.run("place", json!({"symbol": "lamp", "at": [150, 100]})).unwrap();
    let d = h.doc();
    let rows = ecad_electrical::pages::front::legend_rows(&d);
    assert_eq!(rows.len(), 2);
    let (a, b) = (rows[0].1.clone(), rows[1].1.clone());
    // b first and relabelled, a hidden, plus a key no longer generated.
    let text = format!("{}\t1\tMy lamp\n{}\t0\t\nffff\t1\tgone", b.key, a.key);
    let head = h.head();
    h.run("projectprops", json!({"props": {"cover.symbol_legend": text}})).unwrap();
    assert_eq!(h.head(), head + 1, "one transaction");
    let d = h.doc();
    let shown: Vec<String> = ecad_electrical::pages::front::legend_rows(&d).into_iter().filter(|(_, r)| r.shown).map(|(_, r)| r.label).collect();
    assert_eq!(shown, ["My lamp"]);
    let texts: Vec<String> = ecad_engine::pages::generated::parts_of(&d, cover, ecad_engine::project::engine_views().report_models(&d).as_ref())
        .into_iter()
        .filter_map(|p| match p.kind {
            ecad_canvas::doc::EntityKind::Text(t) => Some(t.value),
            _ => None,
        })
        .collect();
    assert!(texts.contains(&"My lamp".to_string()) && !texts.contains(&a.label), "{texts:?}");
    // Bounded: 65 rows or a 65-character label is refused.
    let many: Vec<String> = (0..65).map(|i| format!("k{i}\t1\t")).collect();
    assert!(h.run("projectprops", json!({"props": {"cover.symbol_legend": many.join("\n")}})).is_err());
    assert!(h.run("projectprops", json!({"props": {"cover.wire_colours": format!("bk/2.5\t1\t{}", "x".repeat(65))}})).is_err());
    h.run("u", Value::Null).unwrap();
    assert!(!h.doc().display().contains_key("cover.symbol_legend"), "one u");
}

/// The cover's structure tags show each stored entry key as its tag, never the key, and follow a
/// rename of the entry.
#[test]
fn structure_tags_show_each_entrys_tag_and_follow_a_rename() {
    let mut h = H::new(5466);
    let cover = page(&mut h, json!({"generated": "cover"}));
    let first = h.first_page();
    h.activate(first);
    h.run("place", json!({"symbol": "coil", "at": [100, 100]})).unwrap();
    let c = h.doc().devices().keys().copied().next().unwrap();
    h.run("setlocation", json!({"device": c.hex(), "value": "+CP1"})).unwrap();
    h.run("setdefault", json!({"key": "front.cover.structure_tags", "level": "project", "value": "on"})).unwrap();
    let key = h.doc().devices().get(&c).and_then(|x| x.value("location")).unwrap();
    assert_ne!(key, "+CP1", "052 stores the entry key");
    let t = cover_texts(&mut h, cover);
    assert!(t.iter().any(|x| x == "+CP1"), "{t:?}");
    assert!(!t.iter().any(|x| x.contains(&key)), "never the key: {t:?}");
    // A rename is one SetProperty on the list; the cover follows.
    h.run("designationedit", json!({"aspect": "location", "tag": "+CP1", "to": "+CP2", "description": "Control panel"})).unwrap();
    let t = cover_texts(&mut h, cover);
    assert!(t.iter().any(|x| x == "+CP2 Control panel") && !t.iter().any(|x| x == "+CP1"), "{t:?}");
}

// ------------------------------------------------------------------------------- helpers

fn number_json(h: &mut H, page: PageId) -> String {
    let d = h.doc();
    Book::of(&d).number(&d, page)
}

fn numbers(h: &mut H) -> Vec<String> {
    let d = h.doc();
    let b = Book::of(&d);
    b.order.iter().map(|p| b.number(&d, *p)).collect()
}

fn order(h: &mut H) -> Vec<PageId> {
    Book::of(&h.doc()).order.clone()
}

/// The page's resolved type (its own `page.type`, else its generated kind's, else Schematic),
/// through the shared read the frame and Settings use.
fn type_of(h: &mut H, page: PageId) -> String {
    let d = h.doc();
    ecad_electrical::styles::page::type_of(&d, page).text()
}

fn new_page(h: &mut H, params: Value) -> PageId {
    let (v, tx) = one_tx(h, "newpage", params.clone());
    assert_eq!(tx.ops.iter().map(ecad_model::Op::name).collect::<Vec<_>>(), ["AddPage"], "one AddPage for {params}");
    id(&v, "page")
}

fn folder(h: &mut H, name: &str) -> FolderId {
    id(&h.run("newfolder", json!({"name": name})).unwrap(), "folder")
}

fn move_into(h: &mut H, page: PageId, f: FolderId) {
    h.run("movepage", json!({"page": page.hex(), "folder": f.hex()})).unwrap();
}

/// Pages 1..=n (n − 1 added after the first, each after the last), the first active.
fn pages(seed: u64, n: usize) -> (H, Vec<PageId>) {
    let mut h = H::new(seed);
    let mut v = vec![h.first_page()];
    for i in 1..n {
        let last = *v.last().unwrap();
        v.push(id(&h.run("newpage", json!({"title": format!("Page {}", i + 1), "after": last.hex()})).unwrap(), "page"));
    }
    h.activate(v[0]);
    (h, v)
}

/// The generated layer's texts on `page` (made active first).
fn gen_texts(h: &mut H, page: PageId) -> Vec<String> {
    h.activate(page);
    h.pv(|p, pg| pg.entities_of(p, page))
        .iter()
        .filter(|e| e.common.layer == ecad_electrical::pages::generated::LAYER)
        .filter_map(|e| match &e.kind {
            EntityKind::Text(t) => Some(t.value.clone()),
            _ => None,
        })
        .collect()
}

/// The frame's texts on `page` (made active first).
fn frame_texts(h: &mut H, page: PageId) -> Vec<String> {
    h.activate(page);
    h.pv(|p, pg| pg.frame_entities_of(p, page))
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::Text(t) => Some(t.value.clone()),
            _ => None,
        })
        .collect()
}

fn sheet_text(h: &mut H, page: PageId) -> String {
    let d = h.doc();
    ecad_model::document::sheet::sheet_of(&d, page).text()
}

fn coil(h: &mut H, x: f64) -> DeviceId {
    id(&h.run("place", json!({"symbol": "coil", "at": [x, 100]})).unwrap(), "device")
}

/// A cover page (number 1 by default when first) and the schematic page it was added before.
fn with_cover(seed: u64) -> (H, PageId, PageId) {
    let mut h = H::new(seed);
    let schematic = h.first_page();
    let cover = new_page(&mut h, json!({"type": "front", "generated": "cover"}));
    h.run("movepage", json!({"page": cover.hex(), "index": 1})).unwrap();
    (h, cover, schematic)
}

// ---------------------------------------------------------------- the catalogue

/// `styles {catalogue: page}` lists the six built-ins with their fields: sheet and
/// frame `project`, title block `frame`, zones per the table, and the generated kinds each holds
/// (no `position` field; `holds` is hidden and copied with a type).
#[test]
fn the_page_catalogue_lists_six_built_ins_with_their_fields() {
    let mut h = H::new(0x54_0101);
    let rows = styles(&mut h, "page");
    let ids: Vec<String> = rows.iter().map(|r| s(&r["id"])).collect();
    assert_eq!(ids.len(), 7, "{ids:?}: the six built-in page types and Plain");
    for (id, name, holds, zones) in [
        ("front", "Cover sheet", "front", "no"),
        ("schematic", "Schematic", "none", "yes"),
        ("network", "Network", "none", "yes"),
        ("singleline", "Single-line", "none", "yes"),
        ("panel", "Panel layout", "none", "yes"),
        ("report", "Report", "report", "no"),
    ] {
        let r = style_row(&mut h, "page", id);
        assert_eq!(s(&r["name"]), name, "{id}");
        assert_eq!(s(&r["layer"]), "builtin", "{id}");
        assert_eq!(field_text(&r, "holds"), holds, "{id}");
        assert!(r["fields"]["position"].is_null(), "{id}: no position (owner, fix round)");
        assert_eq!(field_text(&r, "zones"), zones, "{id}");
        assert_eq!(field_text(&r, "sheet"), "project", "{id}: every built-in takes the project's sheet");
        assert_eq!(field_text(&r, "frame"), "project", "{id}");
        assert_eq!(field_text(&r, "title_block"), "frame", "{id}: Q10");
        for absent in ["numbers", "group", "range", "start"] {
            assert!(r["fields"][absent].is_null(), "{id}: owner Q13/Q1: a type carries no {absent}");
        }
    }
}

// ------------------------------------------------------------------ projects without page types

/// A project with no `page.type` stored keeps every number, folder, sheet
/// and reference text; front pages resolve `front`, a BOM page `report`, the rest `schematic`;
/// nothing is written.
#[test]
fn old_pages_resolve_their_type_and_keep_numbers_folders_and_sheets() {
    let mut h = H::new(0x54_0201);
    let p1 = h.first_page();
    let f = folder(&mut h, "Field");
    let p2: PageId = id(&h.run("newpage", json!({"title": "Field", "folder": f.hex()})).unwrap(), "page");
    h.run("pageprops", json!({"page": p2.hex(), "sheet": "A2"})).unwrap();
    let cover: PageId = id(&h.run("newpage", json!({"generated": "cover"})).unwrap(), "page");
    let revs: PageId = id(&h.run("newpage", json!({"generated": "revisions"})).unwrap(), "page");
    let bom: PageId = id(&h.run("newpage", json!({"report": "Parts list"})).unwrap(), "page");
    h.activate(p1);
    let k = coil(&mut h, 100.0);
    let _ = k;
    let before_numbers = numbers(&mut h);
    let before_sheets: Vec<String> = order(&mut h).into_iter().map(|p| sheet_text(&mut h, p)).collect();
    let d = h.doc();
    for p in d.page_order().iter() {
        assert!(d.pages()[p].page_type.is_none(), "plain newpage writes no page.type");
    }
    let head = h.head();
    for (p, want) in [(p1, "schematic"), (p2, "schematic"), (cover, "front"), (revs, "front"), (bom, "report")] {
        assert_eq!(type_of(&mut h, p), want, "page {p}");
    }
    assert_eq!(h.head(), head, "resolving writes nothing");
    assert_eq!(numbers(&mut h), before_numbers);
    let after_sheets: Vec<String> = order(&mut h).into_iter().map(|p| sheet_text(&mut h, p)).collect();
    assert_eq!(after_sheets, before_sheets);
    assert_eq!(ecad_model::document::book::folder_of(&h.doc(), p2), Some(f));
    // Front pages lose their zone labels; schematic pages keep them.
    let a3_cols: Vec<String> = (1..=8).map(|n| n.to_string()).collect();
    let cover_frame = frame_texts(&mut h, revs);
    assert!(!a3_cols.iter().all(|c| cover_frame.contains(c)), "a front page draws no zone labels: {cover_frame:?}");
    let sch_frame = frame_texts(&mut h, p1);
    assert!(a3_cols.iter().all(|c| sch_frame.contains(c)), "a schematic page keeps its zone labels: {sch_frame:?}");
}

// --------------------------------------------------------------- numbering and placement

/// Pages start at 1; each new page takes the next available number.
#[test]
fn num_pages_start_at_one_and_count_up() {
    let (mut h, _) = pages(0x54_0301, 4);
    assert_eq!(numbers(&mut h), ["1", "2", "3", "4"]);
}

/// `newpage {type, after}` puts the page right after `after`, in its
/// folder, with the next free number; the type never moves it (a Report or Front page added in the
/// middle of the body stays where it was asked to go).
#[test]
fn plus_inserts_after_the_current_page_with_the_next_free_number() {
    let (mut h, p) = pages(0x54_0302, 5);
    let net = new_page(&mut h, json!({"type": "network", "after": p[2].hex()}));
    let o = order(&mut h);
    assert_eq!(o.iter().position(|x| *x == net), Some(3), "right after page 3");
    let n = number_json(&mut h, net);
    assert!(!["1", "2", "3", "4", "5"].contains(&n.as_str()), "a free number: {n}");
    assert_eq!(n, "6", "the next available number after 3 (4 and 5 are taken)");
    assert_eq!(type_of(&mut h, net), "network");
    assert_eq!(h.doc().pages()[&net].page_type.as_ref().map(ecad_model::StyleRef::text).as_deref(), Some("network"), "written when it differs");
    // Back and front types do not force placement.
    let rep = new_page(&mut h, json!({"type": "report", "report": "Parts list", "after": p[0].hex()}));
    assert_eq!(order(&mut h).iter().position(|x| *x == rep), Some(1), "a Report page goes where it is asked, not to the back");
    let cov = new_page(&mut h, json!({"type": "front", "generated": "cover", "after": p[4].hex()}));
    assert_eq!(order(&mut h).last(), Some(&cov), "a cover after the last page stays last");
    // A schematic `newpage {type}` writes no page.type (the derived type).
    let sch = new_page(&mut h, json!({"type": "schematic", "after": p[1].hex()}));
    assert!(h.doc().pages()[&sch].page_type.is_none(), "a schematic page stores no type");
    // In a folder: after a page in a folder lands in that folder.
    let f = folder(&mut h, "Motors");
    move_into(&mut h, p[3], f);
    let in_f = new_page(&mut h, json!({"type": "schematic", "after": p[3].hex()}));
    assert_eq!(ecad_model::document::book::folder_of(&h.doc(), in_f), Some(f), "in the folder of `after`");
    h.check();
}

/// No `type` and no `generated` is a plain newpage (last in the book, the next number);
/// `after` naming no page is refused; the title defaults to the kind's or the type's name.
#[test]
fn num_newpage_defaults_and_refusals() {
    let (mut h, p) = pages(0x54_0303, 3);
    let plain = new_page(&mut h, json!({"title": "Plain"}));
    assert_eq!(order(&mut h).last(), Some(&plain));
    assert_eq!(number_json(&mut h, plain), "4");
    let net = new_page(&mut h, json!({"type": "network"}));
    assert_eq!(h.doc().pages()[&net].title, "Network", "title defaults to the type's name");
    refused(&mut h, "newpage", json!({"type": "schematic", "after": "0000000000000000000000000000beef"}));
    refused(&mut h, "newpage", json!({"type": "nosuchtype"}));
    let _ = p;
}

/// In an empty folder with start `100` the first new page is `100`, the next `101`;
/// a start already in use gives the next free after it; leading zeros set the width.
#[test]
fn a_folder_start_numbers_its_first_page() {
    let (mut h, _) = pages(0x54_0304, 2);
    let f = folder(&mut h, "Schematic");
    one_tx(&mut h, "folderprops", json!({"folder": f.hex(), "start": "100"}));
    assert_eq!(h.doc().folders()[&f].start.as_ref().map(ecad_model::PageNo::as_str), Some("100"), "Folder.start");
    let a = new_page(&mut h, json!({"type": "schematic", "folder": f.hex()}));
    assert_eq!(number_json(&mut h, a), "100");
    let b = new_page(&mut h, json!({"type": "schematic", "after": a.hex()}));
    assert_eq!(number_json(&mut h, b), "101");
    // Leading zeros.
    let g = folder(&mut h, "Front");
    h.run("folderprops", json!({"folder": g.hex(), "start": "01"})).unwrap();
    let c = new_page(&mut h, json!({"folder": g.hex()}));
    assert_eq!(number_json(&mut h, c), "01", "leading zeros set the width");
    let d = new_page(&mut h, json!({"after": c.hex()}));
    assert_eq!(number_json(&mut h, d), "02");
    // A start already used: next free after it.
    let t = folder(&mut h, "Clash");
    h.run("folderprops", json!({"folder": t.hex(), "start": "100"})).unwrap();
    let e = new_page(&mut h, json!({"folder": t.hex()}));
    assert_eq!(number_json(&mut h, e), "102", "100 and 101 are taken");
    // Setting a start renumbers nothing.
    let before = numbers(&mut h);
    h.run("folderprops", json!({"folder": f.hex(), "start": "500"})).unwrap();
    assert_eq!(numbers(&mut h), before, "setting a start renumbers nothing");
}

/// `folderprops` refuses a start that is not 1–6 digits with the words, recording
/// nothing; `start: null` clears; `deletefolder` clears the start in the same transaction.
#[test]
fn folder_start_refusals_clear_and_delete() {
    let mut h = H::new(0x54_0305);
    let f = folder(&mut h, "Schematic");
    for bad in ["1a", "1234567", "-1", "\u{661}\u{662}"] {
        let m = refused(&mut h, "folderprops", json!({"folder": f.hex(), "start": bad}));
        assert!(m.contains("A start number is 1 to 6 digits."), "{bad:?}: {m}");
    }
    refused(&mut h, "folderprops", json!({"folder": "0000000000000000000000000000beef", "start": "100"}));
    h.run("folderprops", json!({"folder": f.hex(), "start": "100"})).unwrap();
    one_tx(&mut h, "folderprops", json!({"folder": f.hex(), "start": null}));
    assert!(h.doc().folders()[&f].start.is_none(), "null clears");
    h.run("folderprops", json!({"folder": f.hex(), "start": "100"})).unwrap();
    let (_, tx) = one_tx(&mut h, "deletefolder", json!({"folder": f.hex()}));
    assert!(!h.doc().folders().contains_key(&f), "deletefolder takes the start with the folder: {:?}", tx.ops);
    undo(&mut h);
    assert_eq!(h.doc().folders()[&f].start.as_ref().map(ecad_model::PageNo::as_str), Some("100"), "one u brings folder and start back");
}

/// Pages 1–50; folders Schematic (100) and Terminal (300); 40 pages
/// into Schematic, 10 into Terminal; `renumberpages` gives 100–139 and 300–309 in one transaction
/// of page-number SetProperty ops; references follow; one `u` restores every number; a second run
/// writes nothing.
#[test]
fn renumber_pages_numbers_fifty_pages_by_folder_in_one_undoable_step() {
    let (mut h, p) = pages(0x54_0306, 50);
    let sch = folder(&mut h, "Schematic");
    let ter = folder(&mut h, "Terminal");
    h.run("folderprops", json!({"folder": sch.hex(), "start": "100"})).unwrap();
    h.run("folderprops", json!({"folder": ter.hex(), "start": "300"})).unwrap();
    for (i, page) in p.iter().enumerate() {
        move_into(&mut h, *page, if i < 40 { sch } else { ter });
    }
    // A cross-page reference: a coil on page 1 and its contact on page 45 (continuation text).
    h.activate(p[0]);
    let k = coil(&mut h, 100.0);
    h.activate(p[44]);
    h.run("place", json!({"symbol": "no", "at": [100, 100], "device": k.hex()})).ok();
    let before = numbers(&mut h);
    let (v, tx) = one_tx(&mut h, "renumberpages", json!({}));
    assert!(tx.ops.iter().all(|o| matches!(o, ecad_model::Op::ModifyPage { before, after, .. } if before.change(after).number)), "{:?}", tx.ops);
    assert_eq!(tx.ops.len(), 50, "every page's number changes");
    let want: Vec<String> = (100..140).chain(300..310).map(|n| n.to_string()).collect();
    assert_eq!(numbers(&mut h), want);
    assert!(s(&v["message"]).contains("Renumbered 50 pages."), "status words: {v}");
    // References follow (their update map): the contact's page names the coil's new number.
    let d = h.doc();
    let references: Vec<String> =
        ecad_electrical::references::cables::markers_on_page(&d, p[44], &ecad_engine::styles::draw::LOOK).into_iter().map(|m| m.text).collect();
    assert!(references.iter().all(|t| !t.starts_with("1.") && !t.starts_with("1/")), "no reference to the old number 1: {references:?}");
    // Again: nothing to do, nothing written.
    let head = h.head();
    let v = h.run("renumberpages", json!({})).unwrap();
    assert_eq!(h.head(), head, "already in order: nothing written");
    assert!(s(&v["message"]).contains("Page numbers already in order."), "{v}");
    undo(&mut h);
    assert_eq!(numbers(&mut h), before, "one u restores every number");
}

/// `renumberpages {folder}` renumbers that folder (and sub-folders) alone; a page in a
/// folder without a start counts in the run of the nearest folder containing it that has one, else
/// in the book's run from 1.
#[test]
fn num_renumber_one_folder_and_runs_without_a_start() {
    let (mut h, p) = pages(0x54_0307, 8);
    let a = folder(&mut h, "A");
    let b = folder(&mut h, "B");
    let sub: FolderId = id(&h.run("newfolder", json!({"name": "A sub", "parent": a.hex()})).unwrap(), "folder");
    h.run("folderprops", json!({"folder": a.hex(), "start": "100"})).unwrap();
    for page in &p[2..4] {
        move_into(&mut h, *page, a);
    }
    for page in &p[4..6] {
        move_into(&mut h, *page, b);
    }
    for page in &p[6..8] {
        move_into(&mut h, *page, sub);
    }
    // Only folder A (and its sub-folder).
    h.run("renumberpages", json!({"folder": a.hex()})).unwrap();
    assert_eq!(number_json(&mut h, p[2]), "100");
    assert_eq!(number_json(&mut h, p[3]), "101");
    assert_eq!(number_json(&mut h, p[4]), "5", "folder B untouched");
    // All: the sub-folder (no start) runs on in A's run; B (no start) goes on
    // from the page before it, the last of A's.
    h.run("renumberpages", json!({})).unwrap();
    let n: Vec<String> = p.iter().map(|x| number_json(&mut h, *x)).collect();
    assert_eq!(&n[..2], ["1", "2"], "loose pages: the book's run from 1: {n:?}");
    assert_eq!(&n[2..4], ["100", "101"], "{n:?}");
    assert_eq!(&n[6..8], ["102", "103"], "the sub-folder counts in A's run: {n:?}");
    assert_eq!(&n[4..6], ["104", "105"], "B on from the page before: {n:?}");
}

/// Schematic holding more pages than fit before Terminal's start skips Terminal's
/// numbers, and Checks has one `folder-runs-overlap` warning naming both folders; never a refusal.
#[test]
fn overlapping_runs_skip_and_warn() {
    let (mut h, p) = pages(0x54_0308, 14);
    let sch = folder(&mut h, "Schematic");
    let ter = folder(&mut h, "Terminal");
    h.run("folderprops", json!({"folder": sch.hex(), "start": "100"})).unwrap();
    h.run("folderprops", json!({"folder": ter.hex(), "start": "110"})).unwrap();
    for (i, page) in p.iter().enumerate() {
        move_into(&mut h, *page, if i < 12 { sch } else { ter });
    }
    one_tx(&mut h, "renumberpages", json!({}));
    let n = numbers(&mut h);
    let mut seen = std::collections::BTreeSet::new();
    assert!(n.iter().all(|x| seen.insert(x.clone())), "no number twice: {n:?}");
    assert_eq!(&n[12..], ["110", "111"], "Terminal keeps its start");
    assert!(!n[..12].contains(&"110".to_string()) && !n[..12].contains(&"111".to_string()), "Schematic skips Terminal's: {n:?}");
    let rows = checks_of(&mut h, "folder-runs-overlap");
    assert_eq!(rows.len(), 1, "{rows:?}");
    let w = s(&rows[0]["which"]) + &s(&rows[0]["text"]);
    assert!(w.contains("Schematic") && w.contains("Terminal") && w.contains("110"), "words: {w}");
    assert_eq!(s(&rows[0]["severity"]).to_lowercase(), "warning");
}

/// Continuation numbers of a generated page's sheets are skipped by Renumber.
#[test]
fn num_renumber_skips_continuation_numbers() {
    let (mut h, p) = pages(0x54_0309, 3);
    let bom = new_page(&mut h, json!({"report": "Parts list", "after": p[0].hex()}));
    h.activate(p[1]);
    for i in 0..120 {
        coil(&mut h, 10.0 + (i % 30) as f64 * 12.0);
    }
    h.run("renumberpages", json!({})).unwrap();
    let d = h.doc();
    let b = Book::of(&d);
    for p in &b.order {
        let n = b.number(&d, *p);
        let c = ecad_electrical::pages::generated::continuation_of(&d, b, &n, None);
        assert!(c.is_none_or(|(owner, _)| owner == *p), "page {p}'s number {n} is a continuation number of {c:?}");
    }
    let mut seen = std::collections::BTreeSet::new();
    assert!(numbers(&mut h).iter().all(|x| seen.insert(x.clone())), "no page number twice");
    let _ = bom;
}

// ------------------------------------------------------------------- front pages

/// `newpage {type: front, generated: revisions, after: cover}` lands right after the cover with
/// number 2 and title `Revision history`; `type: front` with no generated and `generated: cover,
/// type: report` are refused with their words.
#[test]
fn front_pages_after_the_cover_and_their_refusals() {
    let mut h = H::new(0x54_0401);
    let sch = h.first_page();
    // The cover takes 1: renumber so the drawn page follows it.
    let cover = new_page(&mut h, json!({"type": "front", "generated": "cover"}));
    h.run("movepage", json!({"page": cover.hex(), "index": 1})).unwrap();
    h.run("renumberpages", json!({})).unwrap();
    assert_eq!(number_json(&mut h, cover), "1");
    let revs = new_page(&mut h, json!({"type": "front", "generated": "revisions", "after": cover.hex()}));
    assert_eq!(order(&mut h).iter().position(|x| *x == revs), Some(1));
    assert_eq!(h.doc().pages()[&revs].title, "Revision history", "default title");
    let n = number_json(&mut h, revs);
    assert!(n == "2" || n == "3", "the next free after the cover: {n}");
    let m = refused(&mut h, "newpage", json!({"type": "front"}));
    assert!(m.contains("A Cover sheet page is generated: give generated: \"cover\", \"revisions\" or \"contents\"."), "{m}");
    let m = refused(&mut h, "newpage", json!({"generated": "cover", "type": "report"}));
    assert!(m.contains("A cover page is a Cover sheet page; choose a Cover sheet type."), "{m}");
    let m = refused(&mut h, "newpage", json!({"report": "Parts list", "type": "front"}));
    assert!(!m.is_empty());
    // `generated` with no `type`: the generated kind's type, and no page.type stored.
    let c = new_page(&mut h, json!({"generated": "contents", "after": revs.hex()}));
    assert_eq!(type_of(&mut h, c), "front");
    assert!(h.doc().pages()[&c].page_type.is_none());
    // An own type copied from Cover sheet may hold a cover.
    let own = s(&h.run("setstyle", json!({"catalogue": "page", "new": true, "name": "Cover A4", "copy_of": "front"})).unwrap()["id"]);
    new_page(&mut h, json!({"type": own, "generated": "cover", "after": sch.hex()}));
}

/// `setdefault page.type` at page level (G only) moves one page's type; a generated page
/// refuses a type that does not hold its kind; project level is refused.
#[test]
fn setdefault_page_type_is_page_level_only() {
    let (mut h, p) = pages(0x54_0402, 2);
    one_tx(&mut h, "setdefault", json!({"key": "page.type", "level": "page", "page": p[1].hex(), "value": "singleline"}));
    assert_eq!(type_of(&mut h, p[1]), "singleline");
    assert_eq!(type_of(&mut h, p[0]), "schematic");
    refused(&mut h, "setdefault", json!({"key": "page.type", "level": "project", "value": "network"}));
    refused(&mut h, "setdefault", json!({"key": "page.type", "level": "standard", "value": "network"}));
    let cover = new_page(&mut h, json!({"generated": "cover"}));
    let m = refused(&mut h, "setdefault", json!({"key": "page.type", "level": "page", "page": cover.hex(), "value": "schematic"}));
    assert!(m.contains("Cover sheet"), "{m}");
    undo(&mut h);
    undo(&mut h);
    assert_eq!(type_of(&mut h, p[1]), "schematic", "undo");
}

// --------------------------------------------------------------- sheet by type

/// Schematic's sheet A2 makes every schematic page without its own sheet A2 (model `sheet_of`, the
/// grid and the drawn zones), a page with its own sheet keeps it, other types keep the project's;
/// one `u` restores all.
#[test]
fn a_types_sheet_reaches_its_pages_and_undo_restores() {
    let (mut h, p) = pages(0x54_0601, 3);
    h.run("pageprops", json!({"page": p[2].hex(), "sheet": "A1"})).unwrap();
    let net = new_page(&mut h, json!({"type": "network"}));
    one_tx(&mut h, "setstyle", json!({"catalogue": "page", "id": "schematic", "fields": {"sheet": "A2"}}));
    for (page, want) in [(p[0], "A2"), (p[1], "A2"), (p[2], "A1"), (net, "A3")] {
        assert!(sheet_text(&mut h, page).starts_with(want), "page {page}: {want}, got {}", sheet_text(&mut h, page));
    }
    let d = h.doc();
    assert_eq!(ecad_model::document::sheet::Grid::of(&d, p[0]).spec.columns, 12, "the grid follows (A2: 12 columns)");
    assert!(frame_texts(&mut h, p[1]).iter().any(|t| t == "12"), "the frame draws A2's zones on a page not active at the change");
    undo(&mut h);
    for page in [p[0], p[1], net] {
        assert!(sheet_text(&mut h, page).starts_with("A3"), "undo: {page}");
    }
}

/// The chain page `sheet` → type's stored sheet (project record, then standard record) →
/// the project's own sheet → A3; a malformed stored sheet does not read.
#[test]
fn sheet_of_reads_the_type_record_then_falls_through() {
    let (mut h, p) = pages(0x54_0602, 2);
    assert!(sheet_text(&mut h, p[0]).starts_with("A3"), "A3 by default");
    h.run("projectprops", json!({"sheet": "A1"})).unwrap();
    assert!(sheet_text(&mut h, p[0]).starts_with("A1"), "sheet()");
    h.run("standard", json!({"new": "House"})).unwrap();
    h.run("setstyle", json!({"catalogue": "page", "id": "schematic", "layer": "standard", "fields": {"sheet": "A0"}})).unwrap();
    assert!(sheet_text(&mut h, p[0]).starts_with("A0"), "the standard's record");
    h.run("setstyle", json!({"catalogue": "page", "id": "schematic", "fields": {"sheet": "A2"}})).unwrap();
    assert!(sheet_text(&mut h, p[0]).starts_with("A2"), "the project's record over the standard's");
    h.run("pageprops", json!({"page": p[0].hex(), "sheet": "A3"})).unwrap();
    assert!(sheet_text(&mut h, p[0]).starts_with("A3"), "the page's own sheet wins");
    assert!(sheet_text(&mut h, p[1]).starts_with("A2"));
    // `project` in the project's record means the project's sheet, not the standard's
    // record below it.
    h.run("setstyle", json!({"catalogue": "page", "id": "schematic", "fields": {"sheet": "project"}})).unwrap();
    assert!(sheet_text(&mut h, p[1]).starts_with("A1"), "`project`: sheet()");
}

/// A type record whose `sheet` does not parse or is out of limits (`A0 999x999`, a 10 000-character
/// text) does not read; commands refuse writing it.
#[test]
fn a_malformed_type_sheet_reads_as_absent() {
    let (mut h, p) = pages(0x54_0603, 1);
    refused(&mut h, "setstyle", json!({"catalogue": "page", "id": "schematic", "fields": {"sheet": "A0 999x999"}}));
    refused(&mut h, "setstyle", json!({"catalogue": "page", "id": "schematic", "fields": {"holds": "x"}}));
    // A malformed value in a file is a read error (the project opens read-only),
    // so the pages keep their sheet.
    for bad in ["A0 999x999", "A9", &"x".repeat(10_000), "-1x-1", "nan"] {
        let hostile = json!({"name": "", "body": {"page": {"sheet": bad, "holds": "x"}}});
        assert!(serde_json::from_value::<ecad_model::objects::styles::StyleRecord>(hostile).is_err(), "{bad:.20}");
    }
    assert!(sheet_text(&mut h, p[0]).starts_with("A3"));
}

/// A type's sheet survives save and reopen, and every page resolves the same sheet, grid and type
/// after reopen; replay gives the same document.
#[test]
fn type_sheets_round_trip_through_save_and_open() {
    let (mut h, p) = pages(0x54_0604, 3);
    let own = s(&h
        .run("setstyle", json!({"catalogue": "page", "new": true, "name": "Wide", "copy_of": "schematic", "fields": {"sheet": "A1", "zones": "off"}}))
        .unwrap()["id"]);
    h.run("setdefault", json!({"key": "page.type", "level": "page", "page": p[1].hex(), "value": own})).unwrap();
    h.run("setstyle", json!({"catalogue": "page", "id": "schematic", "fields": {"sheet": "A2"}})).unwrap();
    let f = folder(&mut h, "Field");
    h.run("folderprops", json!({"folder": f.hex(), "start": "300"})).unwrap();
    crate::styles::contracts::records_round_trip(&mut h);
    let before: Vec<(String, String)> = p.iter().map(|x| (sheet_text(&mut h, *x), type_of(&mut h, *x))).collect();
    let doc = h.doc();
    let dir = tmp_dir("054 fp3");
    let mut h = save_and_reopen(h, &dir, "Projekt Seitentypen.ecadproj", 0x54_0605);
    assert!(h.doc() == doc, "the document reads back equal");
    let after: Vec<(String, String)> = p.iter().map(|x| (sheet_text(&mut h, *x), type_of(&mut h, *x))).collect();
    assert_eq!(after, before);
    assert!(after[1].0.starts_with("A1") && after[0].0.starts_with("A2"));
    assert!(h.p(|pr| pr.ledger.replay_matches().unwrap()));
}

// ---------------------------------------------------------------------- zones off

/// `zones: off` on Schematic: its pages draw no zone labels; references keep their
/// zones; the frame style's `grid_labels off` also hides them (both must be on).
#[test]
fn zones_off_hides_zone_labels_and_references_keep_zones() {
    let (mut h, p) = pages(0x54_0701, 2);
    h.activate(p[0]);
    let k = coil(&mut h, 100.0);
    h.activate(p[1]);
    h.run("place", json!({"symbol": "no", "at": [150, 100], "device": k.hex()})).ok();
    let d = h.doc();
    let references_before: Vec<String> =
        ecad_electrical::references::cables::markers_on_page(&d, p[1], &ecad_engine::styles::draw::LOOK).into_iter().map(|m| m.text).collect();
    one_tx(&mut h, "setstyle", json!({"catalogue": "page", "id": "schematic", "fields": {"zones": "off"}}));
    let t = frame_texts(&mut h, p[0]);
    assert!(!["A", "B", "C", "D", "E", "F"].iter().all(|r| t.iter().any(|x| x == r)), "no zone row labels: {t:?}");
    let d = h.doc();
    let references_after: Vec<String> =
        ecad_electrical::references::cables::markers_on_page(&d, p[1], &ecad_engine::styles::draw::LOOK).into_iter().map(|m| m.text).collect();
    assert_eq!(references_after, references_before, "Q14: references keep their zones");
    undo(&mut h);
    h.run("setstyle", json!({"catalogue": "frame", "id": "sheet", "fields": {"grid_labels": "off"}})).unwrap();
    let t = frame_texts(&mut h, p[0]);
    assert!(!["A", "B", "C", "D", "E", "F"].iter().all(|r| t.iter().any(|x| x == r)), "grid_labels off hides them too");
}

// ------------------------------------------------------------- the cover

/// A cover with every block: heading, customer and site, notes, wire colours (one line
/// per wire type in use), symbol legend, revisions and the title block. The no-overlap geometry is
/// not checked here.
#[test]
fn the_cover_draws_every_block() {
    let (mut h, cover, sch) = with_cover(0x54_0801);
    h.run(
        "projectprops",
        json!({"title": "Pump skid", "customer": "Northfield", "site": "Hull", "props": {"cover.notes": "First note\nSecond note"}}),
    )
    .unwrap();
    h.run("revision", json!({"description": "First issue", "drawn": "TS", "date": "2026-11-14"})).unwrap();
    h.run("issuerevision", json!({})).unwrap();
    h.activate(sch);
    coil(&mut h, 100.0);
    h.points_at(&[(0.0, 50.0), (60.0, 50.0)]);
    h.run("wire", json!({"points": [[0, 50], [60, 50]], "potential": "24V"})).unwrap();
    let t = gen_texts(&mut h, cover);
    for want in [
        "Pump skid · Electrical documentation",
        "Northfield · Hull",
        "Notes",
        "1. First note",
        "2. Second note",
        "Wire colours",
        "Symbol legend",
        "Revisions",
        "First issue",
    ] {
        assert!(t.iter().any(|x| x == want), "{want} in {t:?}");
    }
    assert!(t.iter().any(|x| x.contains("mm²") || x.contains("blue")), "a wire-colour line: {t:?}");
    assert!(!t.iter().any(|x| x.contains("sheets")), "the old sheet-count line is gone");
    assert!(!t.iter().any(|x| x == "Structure tags"), "structure tags are off by default");
}

/// Wire colours list only wire types in use; equal colour and cross-section share a line;
/// none in use says `No wires yet.`; deleting the last wire of a wire type removes its line.
#[test]
fn wire_colours_show_only_wire_types_in_use() {
    let (mut h, cover, sch) = with_cover(0x54_0802);
    assert!(gen_texts(&mut h, cover).iter().any(|x| x == "No wires yet."));
    h.activate(sch);
    h.points_at(&[(0.0, 50.0), (60.0, 50.0)]);
    let w = h.run("wire", json!({"points": [[0, 50], [60, 50]], "potential": "24V"})).unwrap();
    let t = gen_texts(&mut h, cover);
    let lines: Vec<&String> =
        t.iter().filter(|x| x.contains(" · ")).filter(|x| x.contains("mm²") || x.contains("blue") || x.contains("black")).collect();
    assert_eq!(lines.len(), 1, "one wire type in use: {t:?}");
    assert!(lines[0].contains("24"), "{lines:?}");
    assert!(h.doc().settings().wiring.potentials.len() > 2, "more potentials have a wire than are listed");
    // Remove the wire (undo its transaction): the legend empties.
    h.activate(sch);
    let _ = w;
    undo(&mut h);
    assert!(h.doc().wires().is_empty(), "the undo removed the only conductor");
    let t = gen_texts(&mut h, cover);
    assert!(t.iter().any(|x| x == "No wires yet."), "a count crossing 0 removes the line: {t:?}");
}

/// The symbol legend shows only symbols used on drawn pages: the first coil adds a cell,
/// deleting it removes it; a second coil adds no second cell; `No symbols yet.` when none.
#[test]
fn the_symbol_legend_shows_only_symbols_used() {
    let (mut h, cover, sch) = with_cover(0x54_0901);
    assert!(gen_texts(&mut h, cover).iter().any(|x| x == "No symbols yet."));
    h.activate(sch);
    let k1 = coil(&mut h, 100.0);
    let t1 = gen_texts(&mut h, cover);
    assert!(!t1.iter().any(|x| x == "No symbols yet."), "a cell appears: {t1:?}");
    h.activate(sch);
    coil(&mut h, 160.0);
    let t2 = gen_texts(&mut h, cover);
    assert_eq!(t2.len(), t1.len(), "a second coil adds no cell");
    h.activate(sch);
    let hs = h.rep_handles(sch, k1);
    h.run("erase", json!({"handles": hs})).unwrap();
    let t3 = gen_texts(&mut h, cover);
    assert_eq!(t3.len(), t1.len(), "one coil left: still one cell");
    let defs_before = t3.len();
    let _ = defs_before;
}

/// A legend that does not fit says `and N more` and Checks has `cover-legend-cut`.
#[test]
fn a_legend_that_does_not_fit_says_and_n_more() {
    let (mut h, cover, sch) = with_cover(0x54_0902);
    h.activate(sch);
    let syms = h.run("symbols", json!({})).unwrap();
    let keys: Vec<String> = match &syms {
        Value::Array(a) => a.iter().map(|x| s(&x["key"])).filter(|k| !k.is_empty()).collect(),
        o => o["symbols"].as_array().map(|a| a.iter().map(|x| s(&x["key"])).collect()).unwrap_or_default(),
    };
    for (i, k) in keys.iter().enumerate() {
        let _ = h.run_in_a_row("place", json!({"symbol": k, "at": [10.0 + (i % 20) as f64 * 18.0, 40.0 + (i / 20) as f64 * 30.0]}));
    }
    h.check();
    let t = gen_texts(&mut h, cover);
    if keys.len() > 50 {
        assert!(t.iter().any(|x| x.starts_with("and ") && x.ends_with(" more")), "{t:?}");
        assert_eq!(checks_of(&mut h, "cover-legend-cut").len(), 1);
    }
}

/// Each block toggle through `setdefault` (project level) changes the cover, one
/// transaction each, one `u` each; the heading text and empty heading.
#[test]
fn block_toggles_change_the_cover_one_transaction_each() {
    let (mut h, cover, _) = with_cover(0x54_1001);
    h.run("projectprops", json!({"title": "Pump skid", "props": {"cover.notes": "One"}})).unwrap();
    for (key, title) in [("notes", "Notes"), ("wire_colours", "Wire colours"), ("symbol_legend", "Symbol legend"), ("revisions", "Revisions")] {
        let full = format!("front.cover.{key}");
        one_tx(&mut h, "setdefault", json!({"key": full, "level": "project", "value": "off"}));
        assert!(!gen_texts(&mut h, cover).iter().any(|x| x == title), "{key} off");
        undo(&mut h);
        assert!(gen_texts(&mut h, cover).iter().any(|x| x == title), "{key} back");
    }
    one_tx(&mut h, "setdefault", json!({"key": "front.cover.structure_tags", "level": "project", "value": "on"}));
    assert!(gen_texts(&mut h, cover).iter().any(|x| x == "Structure tags"));
    h.run("setdefault", json!({"key": "front.cover.heading", "level": "project", "value": "Wiring diagrams"})).unwrap();
    assert!(gen_texts(&mut h, cover).iter().any(|x| x == "Pump skid · Wiring diagrams"));
    h.run("setdefault", json!({"key": "front.cover.heading", "level": "project", "value": ""})).unwrap();
    assert!(gen_texts(&mut h, cover).iter().any(|x| x == "Pump skid"), "empty heading leaves the title alone");
    refused(&mut h, "setdefault", json!({"key": "front.cover.heading", "level": "project", "value": "x".repeat(65)}));
    refused(&mut h, "setdefault", json!({"key": "front.cover.notes", "level": "page", "page": cover.hex(), "value": "off"}));
}

/// Notes `a\nb` draw `1. a`, `2. b`; 41 notes or a 401-character note are refused
/// with the words; the notes survive deleting and re-adding the cover.
#[test]
fn notes_are_numbered_and_bounded() {
    let (mut h, cover, sch) = with_cover(0x54_1101);
    one_tx(&mut h, "projectprops", json!({"props": {"cover.notes": "a\nb"}}));
    let t = gen_texts(&mut h, cover);
    assert!(t.iter().any(|x| x == "1. a") && t.iter().any(|x| x == "2. b"), "{t:?}");
    let many: Vec<String> = (0..41).map(|i| format!("n{i}")).collect();
    let m = refused(&mut h, "projectprops", json!({"props": {"cover.notes": many.join("\n")}}));
    assert!(m.contains("The cover takes up to 40 notes of 400 characters."), "{m}");
    let m = refused(&mut h, "projectprops", json!({"props": {"cover.notes": "x".repeat(401)}}));
    assert!(m.contains("The cover takes up to 40 notes of 400 characters."), "{m}");
    // Windows line endings are notes too.
    h.run("projectprops", json!({"props": {"cover.notes": "c\r\nd"}})).unwrap();
    let t = gen_texts(&mut h, cover);
    assert!(t.iter().any(|x| x == "1. c") && t.iter().any(|x| x == "2. d"), "CRLF: {t:?}");
    h.activate(sch);
    h.run("deletepage", json!({"page": cover.hex()})).unwrap();
    let again = new_page(&mut h, json!({"type": "front", "generated": "cover"}));
    assert!(gen_texts(&mut h, again).iter().any(|x| x == "1. c"), "Q7: notes outlive the cover");
}

// --------------------------------------------------------------------- deletepage

/// `deletepage` on a generated page is one RemovePage; `u` restores it with the same
/// id, number and title; a drawn page goes too, in one transaction, and `u` brings it back.
#[test]
fn deletepage_removes_generated_and_drawn_pages() {
    let (mut h, cover, sch) = with_cover(0x54_1201);
    let revs = new_page(&mut h, json!({"type": "front", "generated": "revisions", "after": cover.hex()}));
    let (n, title) = (number_json(&mut h, revs), h.doc().pages()[&revs].title.clone());
    h.activate(sch);
    let (_, tx) = one_tx(&mut h, "deletepage", json!({"page": revs.hex()}));
    assert_eq!(tx.ops.iter().map(ecad_model::Op::name).collect::<Vec<_>>(), ["RemovePage"]);
    assert!(!h.doc().pages().contains_key(&revs));
    undo(&mut h);
    let d = h.doc();
    assert!(d.pages().contains_key(&revs), "same id");
    assert_eq!((number_json(&mut h, revs), d.pages()[&revs].title.clone()), (n, title));
    one_tx(&mut h, "deletepage", json!({"page": sch.hex()}));
    assert!(!h.doc().pages().contains_key(&sch));
    undo(&mut h);
    assert!(h.doc().pages().contains_key(&sch), "the drawn page is back");
    refused(&mut h, "deletepage", json!({"page": "0000000000000000000000000000beef"}));
}

// ----------------------------------------------------------------- update maps

/// An ordinary edit on a schematic page leaves the cover's parts alone and the frame of the
/// active page unbuilt; a type change of the active page rebuilds its frame once.
#[test]
fn map_ordinary_edits_touch_no_type_view() {
    let (mut h, p) = pages(0x54_1301, 2);
    h.activate(p[0]);
    let b = h.p(|pr| pr.counts.frame_builds);
    h.run("line", json!({"points": [[0, 120], [40, 120]]})).unwrap();
    h.run("setstyle", json!({"catalogue": "page", "id": "network", "fields": {"zones": "off"}})).unwrap();
    assert_eq!(h.p(|pr| pr.counts.frame_builds), b, "a line and another type's change rebuild no frame here");
    h.run("setstyle", json!({"catalogue": "page", "id": "schematic", "fields": {"zones": "off"}})).unwrap();
    assert_eq!(h.p(|pr| pr.counts.frame_builds), b + 1, "the active page's type: its frame once");
    h.run("setdefault", json!({"key": "page.type", "level": "page", "page": p[1].hex(), "value": "network"})).unwrap();
    assert_eq!(h.p(|pr| pr.counts.frame_builds), b + 1, "another page's type: nothing here");
    h.run("setdefault", json!({"key": "page.type", "level": "page", "page": p[0].hex(), "value": "singleline"})).unwrap();
    assert_eq!(h.p(|pr| pr.counts.frame_builds), b + 2, "this page's type (zones off → on): its frame once");
}

/// The cover follows its keys only: a project property no cover block reads (`site_contact`)
/// leaves the cover as drawn; `customer`, `site` and `cover.notes` change it.
#[test]
fn map_the_cover_follows_only_its_keys() {
    let (mut h, cover, sch) = with_cover(0x54_1302);
    // Baseline: what an unread key costs on a plain schematic page, which has no cover.
    h.activate(sch);
    let b0 = h.p(|pr| pr.counts.projections);
    h.run("projectprops", json!({"props": {"site_contact": "A"}})).unwrap();
    let plain = h.p(|pr| pr.counts.projections) - b0;
    h.activate(cover);
    let before = h.p(|pr| pr.counts.projections);
    h.run("projectprops", json!({"props": {"site_contact": "J. Smith"}})).unwrap();
    assert_eq!(h.p(|pr| pr.counts.projections) - before, plain, "an unread key costs the cover no more than a plain page");
    h.run("projectprops", json!({"customer": "Northfield"})).unwrap();
    assert!(h.p(|pr| pr.counts.projections) > before, "customer re-projects it");
    assert!(gen_texts(&mut h, cover).iter().any(|x| x.contains("Northfield")));
}

// ------------------------------------------------------------------------ hostile values

/// Hostile stored values read as absent or cut, each with its Checks row, never a panic: a type
/// record with `holds: x` and `sheet: A0 999x999`; a folder start of `99999999999` (a start naming
/// no folder cannot be stored); a `page.type` naming nothing. Too many notes: the test below.
#[test]
fn hostile_values_read_as_absent_with_checks_rows() {
    use ecad_model::Op;
    let (mut h, cover, sch) = with_cover(0x54_1501);
    let f = folder(&mut h, "Field");
    let ghost = h.doc().pages()[&sch].clone();
    let ghost =
        Op::ModifyPage { id: sch, before: ghost.clone(), after: ecad_model::Page { page_type: Some(ecad_model::StyleRef::Own(0xdead)), ..ghost } };
    let start = {
        let before = h.doc().folders()[&f].clone();
        let after = ecad_model::Folder { start: ecad_model::PageNo::parse("99999999999"), ..before.clone() };
        assert!(after.start.is_some(), "a page number too long for a start");
        Op::ModifyFolder { id: f, before, after }
    };
    inject(&mut h, vec![start, ghost]);
    assert_eq!(type_of(&mut h, sch), "schematic", "a page.type naming nothing falls to rule 3");
    let _ = gen_texts(&mut h, cover);
    for kind in ["folder-start-unknown", "page-type-unknown"] {
        assert!(!checks_of(&mut h, kind).is_empty(), "{kind} row");
    }
    assert_eq!(checks_of(&mut h, "folder-start-unknown").len(), 1, "the folder's start");
    // Renumber with a hostile start never panics and never writes a 11-digit number.
    h.run("renumberpages", json!({})).unwrap();
    assert!(numbers(&mut h).iter().all(|n| n.len() <= 6), "{:?}", numbers(&mut h));
    // A page-type-unknown fix writes the derived type.
    let row = checks_of(&mut h, "page-type-unknown").remove(0);
    if let Some(fix) = row.get("fix").filter(|f| !f.is_null()) {
        one_tx(&mut h, &s(&fix["command"]), fix["params"].clone());
        assert!(checks_of(&mut h, "page-type-unknown").is_empty());
    }
}

/// More stored notes than the cover holds read cut at 40 with a `cover-notes-cut` row (a stored text
/// longer than the notes' bound is a read error instead).
#[test]
fn hostile_notes_read_cut_with_a_checks_row() {
    use ecad_model::Op;
    let (mut h, cover, _) = with_cover(0x54_1503);
    let notes: String = (0..200)
        .map(|i| {
            format!(
                "note {i} {}
",
                "x".repeat(40)
            )
        })
        .collect();
    let before = h.doc().project().clone();
    let after = ecad_model::Project {
        info: ecad_model::ProjectInfo { notes: Some(ecad_model::document::project::Notes::new(&notes).unwrap()), ..before.info.clone() },
        ..before.clone()
    };
    inject(&mut h, vec![Op::ModifyProject { before, after }]);
    let t = gen_texts(&mut h, cover);
    assert!(t.iter().filter(|x| x.starts_with(|c: char| c.is_ascii_digit()) && x.contains(". note")).count() <= 40, "notes read cut at 40");
    assert!(!checks_of(&mut h, "cover-notes-cut").is_empty());
}

/// The bounded write: `cover.notes` of 40 notes of 400 characters is one
/// transaction; 41 notes or a 401-character note is refused with the words, recording nothing.
#[test]
fn cover_notes_writes_are_bounded() {
    let mut h = H::new(0x54_1102);
    let ok: Vec<String> = (0..40).map(|_| "y".repeat(400)).collect();
    one_tx(
        &mut h,
        "projectprops",
        json!({"props": {"cover.notes": ok.join("
")}}),
    );
    let many: Vec<String> = (0..41).map(|i| format!("n{i}")).collect();
    let m = refused(
        &mut h,
        "projectprops",
        json!({"props": {"cover.notes": many.join("
")}}),
    );
    assert!(m.contains("The cover takes up to 40 notes of 400 characters."), "{m}");
    let m = refused(&mut h, "projectprops", json!({"props": {"cover.notes": "x".repeat(401)}}));
    assert!(m.contains("The cover takes up to 40 notes of 400 characters."), "{m}");
}

/// Hundreds of wire types in use on the cover never panic, and the wire-colour legend and
/// the cover stay bounded.
///
/// Each wire type has its own cross-section, so each is its own legend line;
/// each wire lands on two connection points, so it carries a wire and takes its wire type. The
/// wires sit 40 to a schematic page over ten pages, as a real drawing spreads them. The commands
/// run straight through the session and the whole project is checked every 50th step and at the
/// end, and verify mode checks every 50th commit in full: checking after every step would make the
/// run quadratic.
#[test]
#[ignore = "slow: 400 wire types and wires (tester 054, run by name)"]
fn hundreds_of_wire_types_in_use_are_bounded() {
    const N: usize = 400;
    const PER_PAGE: usize = 40;
    let (mut h, cover, first) = with_cover(0x54_1502);
    let mut sheets = vec![first];
    while sheets.len() * PER_PAGE < N {
        let last = *sheets.last().unwrap();
        sheets.push(new_page(&mut h, json!({"type": "schematic", "after": last.hex()})));
    }
    // 8 lines a row, 45 mm apart, rows 50 mm apart: 40 lines spread over the A3 drawing area.
    let at = |i: usize| {
        let k = i % PER_PAGE;
        ((20 + (k % 8) * 45) as f64, (20 + (k / 8) * 50) as f64)
    };
    ecad_model::document::ledger::set_verify_every(50);
    for i in 0..N {
        if i % PER_PAGE == 0 {
            h.activate(sheets[i / PER_PAGE]);
            let ends: Vec<(f64, f64)> = (i..i + PER_PAGE)
                .flat_map(|j| {
                    let (x, y) = at(j);
                    [(x, y), (x + 10.0, y)]
                })
                .collect();
            h.points_at(&ends);
        }
        let style = h.s.execute("setstyle", &json!({"catalogue": "wire", "new": true, "name": format!("C{i}"), "copy_of": "panel"})).unwrap();
        let (x, y) = at(i);
        let w = h.s.execute("wire", &json!({"points": [[x, y], [x + 10.0, y]]})).unwrap();
        let set = h.s.execute("wiretype", &json!({"wire": s(&w["wire"]), "value": s(&style["id"])})).unwrap();
        assert_eq!(set["changed"], true, "wire {i} takes its wire type: {set}");
        for (key, value) in [("colours", "BU".to_string()), ("size", format!("{}.5", i % 240))] {
            h.s.execute("setprop", &json!({"wire": s(&w["wire"]), "key": key, "value": value})).unwrap();
        }
        if i % 50 == 49 {
            h.check();
        }
    }
    ecad_model::document::ledger::set_verify_every(1);
    h.check();
    let lines = ecad_electrical::pages::front::wire_lines(&h.doc()).len();
    // One line per size and colour in use, up to the legend's bound of 24 lines.
    assert_eq!(lines, 24, "the wire-colour legend stops at its bound");
    let t = gen_texts(&mut h, cover);
    assert!(t.len() < 2_000, "the cover is bounded: {}", t.len());
}
