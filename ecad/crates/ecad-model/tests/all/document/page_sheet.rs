//! A page's sheet reads its page type's stored sheet, between
//! its own sheet and the project's; old files with no type record resolve exactly as before.
//!
//! The sheet of a page in the model: `ecad_model::document::sheet::sheet_of` reads the
//! page type's stored `sheet`: the page's own `sheet` → the type's project record → the type's
//! standard record (each only when it parses and is within limits) → `settings.sheet()` → A3. The
//! type is the page's `page.type`, else derived from `generated` by the fixed six-word table
//! (`cover`, `revisions`, `contents` → `front`; every other kind → `report`), else `schematic`.
//! Old documents (no record) resolve exactly as before. Replay and the inverse of every op give the
//! same sheets.

use ecad_model::document::sheet::{SheetSpec, derived_page_type, page_type_of, sheet_of};
use ecad_model::objects::styles::StandardHeader;
use ecad_model::{Author, IdAllocator, Ledger, Op, Page, PageId, StandardId, StyleLayer, StyleRecord, StyleRef, Word};

fn record(sheet: &str) -> StyleRecord {
    let body: ecad_model::objects::styles::PageType = serde_json::from_value(serde_json::json!({ "sheet": sheet })).unwrap();
    StyleRecord::new("", ecad_model::objects::styles::StyleBody::Page(body))
}

fn set_style(id: &str, after: Option<StyleRecord>, before: Option<StyleRecord>) -> Op {
    Op::SetStyle { layer: StyleLayer::Project, catalogue: ecad_model::StyleCatalogue::Page, id: StyleRef::Builtin(id.into()), before, after }
}

#[test]
fn a_page_takes_its_types_sheet_between_its_own_and_the_projects() {
    let mut ids = IdAllocator::seeded(54);
    let mut ledger = Ledger::new(54);
    let pages: Vec<PageId> = (0..4).map(|_| ids.fresh()).collect();
    let mut made: Vec<Page> = (0..4).map(|i| Page::titled(format!("{i}")).unwrap()).collect();
    made[1].sheet = SheetSpec::parse("A1").ok();
    made[2].kind = ecad_model::PageKind::Generated(ecad_model::GenKind::Cover);
    made[3].page_type = StyleRef::builtin("network");
    let ops: Vec<Op> = pages.iter().zip(made).enumerate().map(|(i, (p, page))| Op::AddPage { id: *p, page, index: i }).collect();
    ledger.commit(Author::User, "pages", ops).unwrap();
    let a3 = SheetSpec::default();
    let before: Vec<SheetSpec> = pages.iter().map(|p| sheet_of(ledger.document(), *p)).collect();
    assert_eq!(before, [a3, SheetSpec::preset("A1").unwrap(), a3, a3], "no record: as before types");
    ledger.commit(Author::User, "schematic A2", vec![set_style("schematic", Some(record("A2")), None)]).unwrap();
    let doc = ledger.document();
    let a2 = SheetSpec::preset("A2").unwrap();
    assert_eq!(sheet_of(doc, pages[0]), a2, "a schematic page takes its type's sheet");
    assert_eq!(sheet_of(doc, pages[1]).text(), "A1", "its own sheet wins");
    assert_eq!(sheet_of(doc, pages[2]), a3, "a cover is a Cover sheet page");
    assert_eq!(sheet_of(doc, pages[3]), a3, "a network page is not a schematic one");
    // `project` falls through; anything unreadable does not read (design 072 §8).
    for bad in ["A0 999x999", "x"] {
        assert!(serde_json::from_value::<ecad_model::objects::styles::PageType>(serde_json::json!({ "sheet": bad })).is_err(), "{bad}");
    }
    let before =
        ledger.document().styles().get(&ecad_model::StyleCatalogue::Page).and_then(|c| c.get(&StyleRef::Builtin("schematic".into()))).cloned();
    ledger.commit(Author::User, "project", vec![set_style("schematic", Some(record("project")), before)]).unwrap();
    assert_eq!(sheet_of(ledger.document(), pages[0]), a3, "project");
    ledger.undo(Author::User).unwrap();
    assert_eq!(sheet_of(ledger.document(), pages[0]), a2);
    assert!(ledger.replay_matches().unwrap());
}

#[test]
fn a_pages_type_comes_from_its_property_its_kind_or_schematic() {
    use ecad_model::{GenKind, PageKind, Word};
    assert_eq!(derived_page_type(PageKind::Schematic), "schematic");
    for k in ["cover", "revisions", "contents"] {
        assert_eq!(derived_page_type(PageKind::generated(GenKind::parse(k).unwrap())), "front", "{k}");
    }
    for k in ["bom-location", "terminal_blocks", "cables", "plcrack", "iolist"] {
        assert_eq!(derived_page_type(PageKind::generated(GenKind::parse(k).unwrap())), "report", "{k}");
    }
    let ledger = Ledger::new(1);
    let doc = ledger.document();
    let mut page = ecad_model::Page::titled("p").unwrap();
    page.kind = PageKind::generated(GenKind::IoList);
    page.page_type = Some(StyleRef::Own(0xff));
    assert_eq!(page_type_of(doc, &page), StyleRef::Builtin("report".into()), "a type that does not exist reads as absent");
    page.page_type = StyleRef::builtin("panel");
    assert_eq!(page_type_of(doc, &page), StyleRef::Builtin("panel".into()));
    page.page_type = None;
    assert_eq!(page_type_of(doc, &page), StyleRef::Builtin("report".into()));
}

fn rec(fields: &[(&str, &str)]) -> StyleRecord {
    // A page type's fields, as a file holds them.
    let body: serde_json::Map<String, serde_json::Value> = fields.iter().map(|(k, v)| (k.to_string(), serde_json::json!(v))).collect();
    StyleRecord::new("", ecad_model::objects::styles::StyleBody::Page(serde_json::from_value(serde_json::Value::Object(body)).unwrap()))
}

fn set_type(layer: StyleLayer, id: StyleRef, before: Option<StyleRecord>, after: Option<StyleRecord>) -> Op {
    Op::SetStyle { layer, catalogue: ecad_model::StyleCatalogue::Page, id, before, after }
}

fn b(w: &str) -> StyleRef {
    StyleRef::Builtin(w.into())
}

/// `page` with the field the old page key `key` named set to `value` (design 072 §5.1).
fn with(mut page: Page, key: &str, value: &str) -> Page {
    match key {
        "sheet" => page.sheet = SheetSpec::parse(value).ok(),
        "page.type" => page.page_type = StyleRef::parse(value),
        "generated" => page.kind = ecad_model::PageKind::Generated(ecad_model::GenKind::parse(value).unwrap()),
        other => panic!("not a page field: {other}"),
    }
    page
}

/// A `ModifyPage` of `page` (as `l` holds it) setting `key`'s field to `after`.
fn set_page(l: &Ledger, page: PageId, key: &str, after: &str) -> Op {
    let before = l.document().pages()[&page].clone();
    Op::ModifyPage { id: page, before: before.clone(), after: with(before, key, after) }
}

/// Pages: plain, cover, revisions, contents, BOM, terminals, and one with its own A1 sheet.
fn fixture() -> (Ledger, Vec<PageId>) {
    let mut ids = IdAllocator::seeded(54);
    let mut l = Ledger::new(54);
    let pages: Vec<PageId> = (0..7).map(|_| ids.fresh()).collect();
    let mut made: Vec<Page> = (0..7).map(|i| Page::titled(format!("{i}")).unwrap()).collect();
    for (i, g) in [(1, "cover"), (2, "revisions"), (3, "contents"), (4, "bom-location"), (5, "terminal_blocks")] {
        made[i] = with(made[i].clone(), "generated", g);
    }
    made[6] = with(made[6].clone(), "sheet", "A1");
    let ops: Vec<Op> = pages.iter().zip(made).enumerate().map(|(i, (p, page))| Op::AddPage { id: *p, page, index: i }).collect();
    l.commit(Author::User, "pages", ops).unwrap();
    (l, pages)
}

fn sheets(l: &Ledger, pages: &[PageId]) -> Vec<String> {
    pages.iter().map(|p| sheet_of(l.document(), *p).text()).collect()
}

/// FP3: with no record, every page resolves as before (own sheet, else settings, else A3).
#[test]
fn a_page_with_no_type_record_takes_its_own_sheet_else_a3() {
    let (l, p) = fixture();
    let s = sheets(&l, &p);
    assert!(s[..6].iter().all(|x| x.starts_with("A3")), "{s:?}");
    assert!(s[6].starts_with("A1"));
}

/// FP3: the derived type table: a Front record's sheet reaches cover, revisions and contents; a
/// Report record's reaches BOM and terminals; a Schematic record's reaches the plain page; the
/// page's own sheet wins over all.
#[test]
fn a_type_record_reaches_its_derived_types_and_the_own_sheet_wins() {
    let (mut l, p) = fixture();
    l.commit(
        Author::User,
        "types",
        vec![
            set_type(StyleLayer::Project, b("front"), None, Some(rec(&[("sheet", "A2")]))),
            set_type(StyleLayer::Project, b("report"), None, Some(rec(&[("sheet", "A1")]))),
            set_type(StyleLayer::Project, b("schematic"), None, Some(rec(&[("sheet", "A0")]))),
        ],
    )
    .unwrap();
    let s = sheets(&l, &p);
    let want = ["A0", "A2", "A2", "A2", "A1", "A1", "A1"];
    for (i, w) in want.iter().enumerate() {
        assert!(s[i].starts_with(w), "page {i}: {w}, got {}", s[i]);
    }
    // The page's own sheet wins: page 6 is a schematic page with its own A1 (not A0).
    l.commit(Author::User, "own", vec![set_page(&l, p[0], "sheet", "A3")]).unwrap();
    assert!(sheet_of(l.document(), p[0]).text().starts_with("A3"));
}

/// FP3: `page.type` on the page wins over the derived type; an own type's record is read; a
/// `page.type` naming no type falls back to the derived type.
#[test]
fn a_pages_type_property_names_an_own_or_built_in_type() {
    let (mut l, p) = fixture();
    let own = StyleRef::Own(0x54);
    l.commit(
        Author::User,
        "own",
        vec![
            set_type(
                StyleLayer::Project,
                own.clone(),
                None,
                Some(StyleRecord { name: ecad_model::objects::styles::StyleName::new("Wide").ok(), ..rec(&[("sheet", "A0"), ("holds", "none")]) }),
            ),
            set_type(StyleLayer::Project, b("network"), None, Some(rec(&[("sheet", "A2")]))),
            set_page(&l, p[0], "page.type", &own.text()),
            set_page(&l, p[4], "page.type", "#0000000000000000000000000000dead"),
        ],
    )
    .unwrap();
    assert!(sheet_of(l.document(), p[0]).text().starts_with("A0"), "the own type's sheet");
    assert!(sheet_of(l.document(), p[4]).text().starts_with("A3"), "a page.type naming nothing: derived (report, no record)");
    l.commit(Author::User, "net", vec![set_page(&l, p[0], "page.type", "network")]).unwrap();
    assert!(sheet_of(l.document(), p[0]).text().starts_with("A2"), "a built-in named by page.type");
}

/// FP3: the project record over the standard record; a malformed or out-of-limits stored sheet
/// (`A0 999x999`, `A9`, 10 000 characters, `project`) is skipped as if absent; then settings.sheet().
#[test]
fn the_project_record_wins_over_the_standard_and_a_malformed_sheet_falls_through() {
    let (mut l, p) = fixture();
    let header = StandardHeader {
        id: StandardId(0x54),
        name: ecad_model::objects::styles::StyleName::new("House").unwrap(),
        based_on: ecad_model::objects::styles::BasedOn::Iec,
        origin: None,
    };
    l.commit(
        Author::User,
        "std",
        vec![
            Op::SetStandard { before: None, after: Some(header) },
            set_type(StyleLayer::Standard, b("schematic"), None, Some(rec(&[("sheet", "A1")]))),
        ],
    )
    .unwrap();
    assert!(sheet_of(l.document(), p[0]).text().starts_with("A1"), "the standard's record");
    l.commit(Author::User, "proj", vec![set_type(StyleLayer::Project, b("schematic"), None, Some(rec(&[("sheet", "A2")])))]).unwrap();
    assert!(sheet_of(l.document(), p[0]).text().starts_with("A2"), "the project's record over the standard's");
    // Design 072 §8: a sheet past the limits, or not a sheet, does not read (the file opens
    // read-only), so it can never reach a page.
    let long = "x".repeat(10_000);
    for bad in ["A0 999x999", "A9", long.as_str(), "", "1e308x1e308"] {
        let v = serde_json::json!({ "sheet": bad });
        assert!(serde_json::from_value::<ecad_model::objects::styles::PageType>(v).is_err(), "{bad:.20}");
    }
    // A valid sheet in the record, never above the limits of 019.
    let s = sheet_of(l.document(), p[0]);
    assert!(s.check().is_ok() && SheetSpec::parse(&s.text()).is_ok());
}

/// FP3: undo, redo and replay give the same sheets; a record's inverse restores the old sheet.
#[test]
fn undo_redo_and_replay_give_the_same_sheets() {
    let (mut l, p) = fixture();
    let before = sheets(&l, &p);
    l.commit(Author::User, "front", vec![set_type(StyleLayer::Project, b("front"), None, Some(rec(&[("sheet", "A2")])))]).unwrap();
    let after = sheets(&l, &p);
    assert_ne!(after, before);
    l.undo(Author::User).unwrap();
    assert_eq!(sheets(&l, &p), before);
    l.redo(Author::User).unwrap();
    assert_eq!(sheets(&l, &p), after);
    let replayed = Ledger::replay(l.full_log().unwrap(), 54).unwrap();
    assert_eq!(sheets(&replayed, &p), after);
    assert!(replayed.document().check().is_ok());
}
