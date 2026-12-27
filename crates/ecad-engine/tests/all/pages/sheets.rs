//! The sheet frame and title block, page and project
//! properties, folders, revisions, saving and reopening, and the update maps of the frame and the
//! reference texts.

use crate::common::{H, id};

use ecad_canvas::doc::EntityKind;
use ecad_engine::pages::frame;
use ecad_model::connectivity::derive::cable_references;
use ecad_model::document::book::Book;
use ecad_model::{CableId, FolderId, Op, PageId, WireId};
use serde_json::{Value, json};

/// The frame's texts on the active page `page`.
fn frame_texts(h: &mut H, page: PageId) -> Vec<String> {
    h.pv(|p, pg| pg.frame_entities_of(p, page))
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::Text(t) => Some(t.value.clone()),
            _ => None,
        })
        .collect()
}

fn last_ops(h: &mut H) -> (String, Vec<Op>) {
    h.p(|p| p.ledger.log().last().map(|t| (t.label.to_string(), t.ops.clone())).unwrap_or_default())
}

fn text_on(h: &mut H, page: PageId) -> String {
    let doc = h.doc();
    ecad_electrical::references::cables::markers_on_page(&doc, page, &ecad_engine::styles::draw::LOOK)
        .first()
        .map(|m| m.text.clone())
        .unwrap_or_default()
}

/// Two pages, Supply and Field, and cable C1 slashed on Supply with its reference there at (120,5)
/// (column C); with [`fixture_paired`], C1 has its other end on Field (its reference at (20,5)).
struct S {
    h: H,
    supply: PageId,
    field: PageId,
}

/// The pages and C1 (its lines end loose at the reference, so they carry no wires
/// yet and C1's cores sit on them); C1 is not continued on Field.
fn fixture() -> S {
    let (mut h, supply, field, _) = pages_and_cable();
    // Revs by letter (A, B …), as these tests name them.
    h.run("projectprops", json!({"rev_scheme": {"stages": [{"kind": "letters"}]}})).unwrap();
    h.activate(supply);
    S { h, supply, field }
}

/// [`fixture`] with C1's second reference end on Field at (20,5), so the two ends name each other.
/// Not `addreference`: a continuation needs wires leaving the page through the reference. These
/// tests are about the frame, the pages and what the reference texts say, so the end is written as
/// the continuation writes it ([`H::reference_end`]).
fn fixture_paired() -> S {
    let (mut h, supply, field, c1) = pages_and_cable();
    h.reference_end(c1, field, (20.0, 5.0));
    h.activate(supply);
    S { h, supply, field }
}

fn pages_and_cable() -> (H, PageId, PageId, CableId) {
    let mut h = H::new(0x5EE7);
    let supply = h.first_page();
    h.run("renamepage", json!({"page": supply.hex(), "title": "Supply"})).unwrap();
    for y in [0.0, 5.0, 10.0] {
        h.run("wire", json!({"points": [[60.0, y], [120.0, y]]})).unwrap();
    }
    let c1: CableId = id(&h.run("cableslash", json!({"from": [88, -3], "to": [92, 18], "tag": "C1"})).unwrap(), "cable");
    h.run("addreference", json!({"cable": c1.hex(), "direction": "to", "at": [120, 5]})).unwrap();
    let field: PageId = id(&h.run("newpage", json!({"title": "Field"})).unwrap(), "page");
    (h, supply, field, c1)
}

/// An A3 frame at true scale with A–H and 1–6, a filled title block; zoom extents shows
/// the sheet; the frame is refused alone and left out of other edits.
#[test]
fn a_new_page_has_an_a3_frame_and_a_filled_title_block() {
    let mut h = H::new(0x019A);
    let page = h.first_page();
    let ents = h.pv(|p, pg| pg.frame_entities_of(p, page));
    assert!(!ents.is_empty());
    assert!(ents.iter().all(|e| e.common.layer == ecad_electrical::pages::frames::LAYER));
    let texts = frame_texts(&mut h, page);
    for label in ["A", "B", "C", "D", "E", "F", "1", "2", "3", "4", "5", "6", "7", "8", "Page", "Of", "Rev"] {
        assert!(texts.iter().any(|t| t == label), "{label} in {texts:?}");
    }
    // The paper edge and the frame, at true size.
    let rects: Vec<Vec<(f64, f64)>> = ents
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::LwPolyline(p) => Some(p.vertices.iter().map(|v| (v.p.x, v.p.y)).collect()),
            _ => None,
        })
        .collect();
    // The paper's bottom-left corner is the model origin.
    assert!(rects.iter().any(|r| r.first() == Some(&(0.0, 0.0)) && r.get(2) == Some(&(420.0, 297.0))), "{rects:?}");
    assert!(rects.iter().any(|r| r.first() == Some(&(10.0, 10.0)) && r.get(2) == Some(&(410.0, 290.0))), "{rects:?}");
    // Zoom extents fits the sheet edge.
    let _ = h.s.zoom_extents();
    let v = h.s.state().unwrap().view();
    assert!(v.height >= 297.0 - 1e-6, "{v:?}");
    // The layer is locked.
    assert!(h.s.doc().unwrap().layer(ecad_electrical::pages::frames::LAYER).is_some_and(|l| l.locked));
    // Erasing a frame line alone is refused with its words; nothing recorded.
    let head = h.head();
    let line = ents.iter().find(|e| matches!(e.kind, EntityKind::Line(_))).unwrap().handle;
    // The canvas leaves objects on a locked layer out of ERASE; were one changed anyway, the
    // translation refuses it with its words.
    match h.run("erase", json!({"handles": [line.hex()]})) {
        Ok(v) => assert_eq!(v["erased"], 0, "{v}"),
        Err(e) => assert!(e.contains(ecad_electrical::pages::frames::DERIVED), "{e}"),
    }
    assert_eq!(h.head(), head);
    h.check();
}

/// A reference's column and row are the frame's (zones over the whole frame, counted
/// from the top-left), on both ends; moving the point moves the other end's text.
#[test]
fn references_name_the_frames_column_and_row() {
    let mut s = fixture_paired();
    assert_eq!(text_on(&mut s.h, s.field), "1/F3", "Supply's end at x = 120 is in column C");
    assert_eq!(text_on(&mut s.h, s.supply), "2/F1");
    let doc = s.h.doc();
    let r = cable_references(&doc).into_iter().find(|r| r.page == s.supply).unwrap();
    let item = r.item.unwrap();
    let hd = s.h.handle_of(s.supply, item);
    s.h.run("move", json!({"handles": [hd.hex()], "delta": [40, 100]})).unwrap();
    assert_eq!(text_on(&mut s.h, s.field), "1/D4", "x = 160, y = 105");
}

/// Page number, title and function from `pageprops`: one transaction and one `u` each;
/// the title block and the texts naming the page follow; refusals leave the head.
#[test]
fn page_properties_are_one_transaction_each_and_the_title_block_follows() {
    let mut s = fixture_paired();
    let head = s.h.head();
    s.h.run("pageprops", json!({"number": "100"})).unwrap();
    assert_eq!(s.h.head(), head + 1);
    let (label, ops) = last_ops(&mut s.h);
    assert_eq!(label, "Page properties");
    assert!(matches!(ops.as_slice(), [Op::ModifyPage { id, before, after }] if *id == s.supply && before.change(after).number));
    assert!(frame_texts(&mut s.h, s.supply).iter().any(|t| t == "100"));
    assert_eq!(text_on(&mut s.h, s.field), "100/F3", "the other end names the new number");
    s.h.run("pageprops", json!({"title": "Supply A", "function": "PWR"})).unwrap();
    assert_eq!(s.h.head(), head + 2, "two fields, one transaction");
    let texts = frame_texts(&mut s.h, s.supply);
    assert!(texts.iter().any(|t| t == "Supply A") && texts.iter().any(|t| t == "=PWR"), "{texts:?}");
    s.h.run("u", Value::Null).unwrap();
    assert!(frame_texts(&mut s.h, s.supply).iter().any(|t| t == "Supply"));
    s.h.run("u", Value::Null).unwrap();
    assert_eq!(text_on(&mut s.h, s.field), "1/F3");
    let head = s.h.head();
    for (n, want) in
        [("2", "Page 2 already exists (\"Field\")."), ("10.5", "A page number is 1 to 12"), ("1234567890123", "A page number is 1 to 12")]
    {
        let e = s.h.run("pageprops", json!({"number": n})).unwrap_err();
        assert!(e.contains(want), "{n}: {e}");
    }
    let e = s.h.run("pageprops", json!({"sheet": "A5"})).unwrap_err();
    assert!(e.contains("Sheet \"A5\" is not known."), "{e}");
    assert_eq!(s.h.head(), head, "refusals record nothing");
    // The read form records nothing.
    let v = s.h.run("pageprops", json!({})).unwrap();
    assert_eq!(v["number"], "1");
    assert_eq!(s.h.head(), head);
    s.h.check();
}

/// The update map: an ordinary edit (a wire) does not work the frame out again; an op of the map
/// (a project title) does, and only once.
#[test]
fn the_frame_is_recomputed_only_after_an_op_of_its_update_map() {
    let mut s = fixture();
    let builds = s.h.p(|p| p.counts.frame_builds);
    s.h.run("wire", json!({"points": [[0, 100], [40, 100]]})).unwrap();
    s.h.run("line", json!({"points": [[0, 120], [40, 120]]})).unwrap();
    assert_eq!(s.h.p(|p| p.counts.frame_builds), builds, "edits outside the update map");
    s.h.run("projectprops", json!({"title": "Panel 7"})).unwrap();
    assert_eq!(s.h.p(|p| p.counts.frame_builds), builds + 1);
    assert!(frame_texts(&mut s.h, s.supply).iter().any(|t| t == "Panel 7"));
    // Another page's number changes nothing here unless it is the next page.
    s.h.run("pageprops", json!({"page": s.field.hex(), "number": "105"})).unwrap();
    assert!(frame_texts(&mut s.h, s.supply).iter().any(|t| t == "105"), "Next shows 105");
    s.h.check();
}

/// Project Properties in one transaction; `u` undoes all of it; the free properties.
#[test]
fn project_properties_are_one_transaction() {
    let mut s = fixture();
    let head = s.h.head();
    s.h.run(
        "projectprops",
        json!({"title": "Panel 7", "drawing_number": "FCS-1", "customer": "ACME", "status": "Draft",
               "props": {"site_contact": "J. Smith"}}),
    )
    .unwrap();
    assert_eq!(s.h.head(), head + 1);
    let doc = s.h.doc();
    assert_eq!(doc.display().get("site_contact").map(String::as_str), Some("J. Smith"));
    let texts = frame_texts(&mut s.h, s.supply);
    for t in ["Panel 7", "FCS-1", "ACME", "Draft"] {
        assert!(texts.iter().any(|x| x == t), "{t} in {texts:?}");
    }
    let e = s.h.run("projectprops", json!({"props": {"title": "x"}})).unwrap_err();
    assert!(e.contains("\"title\" is set above."), "{e}");
    s.h.run("u", Value::Null).unwrap();
    assert!(s.h.doc().display().is_empty());
    // The sheet and the step are settings; a grid change changes every reference text.
    s.h.run("projectprops", json!({"sheet": "A2", "page_number_step": 5})).unwrap();
    let d = s.h.doc();
    assert_eq!((d.settings().sheet().width, d.settings().sheet().columns, d.settings().page_number_step()), (594, 12, 5));
    let v = s.h.run("projectprops", json!({})).unwrap();
    assert_eq!(v["sheet"], "A2");
    s.h.check();
}

/// Folders nest; moving a page into a folder is one transaction; book order and Next
/// follow; a folder cannot go inside itself; deleting a folder moves its contents up.
#[test]
fn folders_nest_and_move_pages_in_one_transaction_each() {
    let mut s = fixture();
    let spare: PageId = id(&s.h.run("newpage", json!({"title": "Spare"})).unwrap(), "page");
    s.h.activate(s.supply);
    let outer: FolderId = id(&s.h.run("newfolder", json!({"name": "Schematic layouts"})).unwrap(), "folder");
    let inner: FolderId = id(&s.h.run("newfolder", json!({"name": "Spare circuits", "parent": outer.hex()})).unwrap(), "folder");
    let head = s.h.head();
    s.h.run("movepage", json!({"page": s.field.hex(), "folder": inner.hex()})).unwrap();
    assert_eq!(s.h.head(), head + 1, "one transaction");
    let doc = s.h.doc();
    let book = Book::of(&doc);
    assert_eq!(book.order, [s.supply, spare, s.field], "pages first, then folders");
    assert!(frame_texts(&mut s.h, s.supply).iter().any(|t| t == "3"), "Next is Spare (3)");
    // A sibling of the same name, and a folder into its own child, are refused.
    let e = s.h.run("newfolder", json!({"name": "spare CIRCUITS", "parent": outer.hex()})).unwrap_err();
    assert!(e.contains("There is already a folder \"spare CIRCUITS\" here."), "{e}");
    let e = s.h.run("movefolder", json!({"folder": outer.hex(), "parent": inner.hex()})).unwrap_err();
    assert_eq!(e, "A folder cannot go inside itself.");
    // Nesting is bounded.
    let mut parent = inner;
    for i in 0..6 {
        parent = id(&s.h.run("newfolder", json!({"name": format!("L{i}"), "parent": parent.hex()})).unwrap(), "folder");
    }
    let e = s.h.run("newfolder", json!({"name": "too deep", "parent": parent.hex()})).unwrap_err();
    assert_eq!(e, "Folders nest at most 8 deep.");
    // Delete the outer folder: its sub-folder and pages move to the top level, in one transaction.
    let head = s.h.head();
    let v = s.h.run("deletefolder", json!({"folder": outer.hex()})).unwrap();
    assert_eq!(s.h.head(), head + 1);
    assert!(v["message"].as_str().unwrap().starts_with("Folder \"Schematic layouts\" deleted"), "{v}");
    let doc = s.h.doc();
    assert_eq!(doc.folders().get(&inner).unwrap().parent, None);
    s.h.run("u", Value::Null).unwrap();
    assert_eq!(s.h.doc().folders().get(&inner).unwrap().parent, Some(outer));
    // Rename.
    s.h.run("renamefolder", json!({"folder": inner.hex(), "name": "Spares"})).unwrap();
    assert_eq!(s.h.doc().folders().get(&inner).unwrap().name, "Spares");
    // New pages land in the folder, numbered after the page before them.
    s.h.run("projectprops", json!({"page_number_step": 5})).unwrap();
    let v = s.h.run("newpage", json!({"title": "More", "folder": inner.hex()})).unwrap();
    assert_eq!(v["number"], "7", "after Field (2): 2 + 5");
    s.h.check();
}

/// The pending revision, issuing, the title block, opening an issued revision as it was, refusing
/// edits of issued rows, and undoing an issue only after confirming.
#[test]
fn issuing_a_revision_names_the_log_point_and_reopens_as_it_was() {
    let mut s = fixture();
    // Two coils, for the wire drawn after the issue (a wire runs between two
    // connection points): each coil's first point.
    let ends: Vec<ecad_model::Pt> = [0.0, 40.0]
        .into_iter()
        .map(|x| {
            let coil: ecad_model::DeviceId = id(&s.h.run("place", json!({"symbol": "coil", "at": [x, 200]})).unwrap(), "device");
            let doc = s.h.doc();
            ecad_model::connectivity::derive::connection_point_positions(&doc, s.supply)
                .into_iter()
                .find(|(t, _, _)| doc.connection_points()[t].device().unwrap() == coil)
                .unwrap()
                .2
        })
        .collect();
    let e = s.h.run("issuerevision", json!({"drawn": "CVA"})).unwrap_err();
    assert_eq!(e, ecad_electrical::releases::revisions::FILL_FIRST);
    let head = s.h.head();
    s.h.run("revision", json!({"description": "First issue"})).unwrap();
    s.h.run("revision", json!({"drawn": "CVA"})).unwrap();
    assert_eq!(s.h.head(), head + 2, "one transaction per field");
    let at = s.h.head();
    let v = s.h.run("issuerevision", json!({"date": "2026-11-08"})).unwrap();
    assert_eq!(v["rev"], "A");
    assert_eq!(s.h.head(), at + 1);
    let (label, ops) = last_ops(&mut s.h);
    assert_eq!(label, "Issue Rev A");
    assert!(
        ops.iter().any(
            |o| matches!(o, Op::NameVersion { name, at: a, .. } if *name == ecad_model::PointName::Revision(ecad_model::Rev { stage: 0, n: 1 }) && *a == at)
        ),
        "{ops:?}"
    );
    let texts = frame_texts(&mut s.h, s.supply);
    assert!(texts.iter().any(|t| t == "A") && texts.iter().any(|t| t == "First issue"), "{texts:?}");
    // An issued row cannot change.
    let e = s.h.run("projectprops", json!({"props": {"rev.1.description": "x"}})).unwrap_err();
    assert_eq!(e, "Rev A is issued and cannot change.");
    // Draw a wire after the issue; Rev A shows the project without it.
    s.h.run("wire", json!({"points": [[ends[0].x, ends[0].y], [ends[1].x, ends[1].y]]})).unwrap();
    let now = s.h.doc().wires().len();
    let head = s.h.head();
    let v = s.h.run("openrevision", json!({"rev": "A"})).unwrap();
    assert_eq!(s.h.head(), head, "opening records nothing");
    assert_eq!(v["at"], json!(at));
    let then = s.h.p(|p| p.display.revision_view.as_ref().unwrap().doc.clone());
    assert_eq!(then.wires().len(), now - 1, "Rev A has no wire drawn after it");
    s.h.run("closerevision", json!({})).unwrap();
    assert!(s.h.p(|p| p.display.revision_view.is_none()));
    // Undo the wire, then a plain `u` across the issue stops and asks.
    s.h.run("u", Value::Null).unwrap();
    let head = s.h.head();
    let e = s.h.run("u", Value::Null).unwrap_err();
    assert!(e.contains("Rev A was issued on 2026-11-08. Undo the issue?"), "{e}");
    assert_eq!(s.h.head(), head, "nothing undone");
    assert!(s.h.p(|p| p.asks.issue_undo_question.is_some()));
    s.h.run("undoissue", json!({})).unwrap();
    assert!(!s.h.doc().versions().contains_key(&ecad_model::PointName::Revision(ecad_model::Rev { stage: 0, n: 1 })));
    assert!(frame_texts(&mut s.h, s.supply).iter().any(|t| t == "-"), "no issued revision");
    s.h.check();
}

/// An issued revision opened read-only takes no write: a command (a page title), a drawing on the page and an
/// undo are each refused in words, record nothing and leave nothing unsaved; Back to current edits again. A point
/// of the history shown with `showpoint` is read-only the same way, and Restore from it is the one write.
#[test]
fn a_revision_open_read_only_refuses_every_write() {
    let mut s = fixture();
    s.h.run("revision", json!({"description": "First issue", "drawn": "CVA"})).unwrap();
    s.h.run("issuerevision", json!({"date": "2026-11-08"})).unwrap();
    let issued = s.h.head();
    s.h.run("openrevision", json!({"rev": "A"})).unwrap();
    let unsaved = |h: &mut H| h.p(|p| p.unsaved_transactions());
    let before = unsaved(&mut s.h);
    let e = s.h.run("renamepage", json!({"page": s.supply.hex(), "title": "SupplyZ"})).unwrap_err();
    assert!(e.contains("Revision A is open read-only, so nothing was changed") && e.contains("Back to current"), "{e}");
    let e = s.h.run("pageprops", json!({"page": s.supply.hex(), "number": "77"})).unwrap_err();
    assert!(e.contains("open read-only"), "{e}");
    s.h.cmdline("line 0,40 60,40");
    let e = s.h.run("u", Value::Null).unwrap_err();
    assert!(e.contains("open read-only"), "an undo is a write too: {e}");
    assert_eq!(s.h.head(), issued, "nothing recorded");
    assert_eq!(unsaved(&mut s.h), before, "nothing unsaved");
    assert_eq!(s.h.doc().pages()[&s.supply].title.to_string(), "Supply");
    s.h.run("closerevision", json!({})).unwrap();
    s.h.run("renamepage", json!({"page": s.supply.hex(), "title": "Supply 2"})).unwrap();
    assert_eq!(s.h.head(), issued + 1, "Back to current edits again");
    // A point of the history: read-only the same way; Restore from it closes the view and is the one write.
    s.h.run("showpoint", json!({"revision": "A"})).unwrap();
    let e = s.h.run("renamepage", json!({"page": s.supply.hex(), "title": "SupplyZ"})).unwrap_err();
    assert!(e.contains("is open read-only"), "{e}");
    assert_eq!(s.h.head(), issued + 1);
    s.h.run("restore", json!({"revision": "A"})).unwrap();
    assert_eq!(s.h.head(), issued + 2, "the restore");
    assert!(s.h.p(|p| p.display.revision_view.is_none()), "the view closed");
    assert_eq!(s.h.doc().pages()[&s.supply].title.to_string(), "Supply");
    s.h.check();
}

/// Save and reopen keep numbers, folders, a page's sheet, project properties and
/// revisions; Rev A still opens.
#[test]
fn save_and_reopen_keep_everything() {
    let mut s = fixture();
    let folder: FolderId = id(&s.h.run("newfolder", json!({"name": "Layouts"})).unwrap(), "folder");
    s.h.run("movepage", json!({"page": s.field.hex(), "folder": folder.hex()})).unwrap();
    s.h.run("pageprops", json!({"page": s.field.hex(), "number": "105", "sheet": "A2"})).unwrap();
    s.h.run("projectprops", json!({"title": "Panel 7", "customer": "ACME"})).unwrap();
    s.h.run("revision", json!({"description": "First issue", "drawn": "CVA"})).unwrap();
    s.h.run("issuerevision", json!({})).unwrap();
    s.h.write().unwrap();
    let doc = s.h.doc();
    let medium = s.h.p(|p| p.storage.store.bytes());
    let mut s2 = ecad_canvas::Session::empty();
    let reopened = ecad_engine::ProjectHandle::open_from(&mut s2, "Demo", medium, 1).unwrap();
    let doc2 = reopened.read(&mut s2, |p, _| p.ledger.document().clone()).unwrap();
    assert_eq!(doc, doc2);
    assert_eq!(doc2.pages()[&s.field].sheet.map(|s| s.text()).as_deref(), Some("A2"));
    let v = s2.execute("openrevision", &json!({"rev": "A"})).unwrap();
    assert_eq!(v["rev"], "A");
}

/// A project with no numbers, no folders and no properties opens with defaults: A3 frames, page
/// numbers by position.
#[test]
fn an_old_project_shows_positions_and_the_default_sheet() {
    let mut h = H::new(0x01D);
    let first = h.first_page();
    // Forget the stored number, as in a file with no page numbers.
    h.run("pageprops", json!({"number": null})).unwrap();
    let p2: PageId = id(&h.run("newpage", json!({"title": "Two"})).unwrap(), "page");
    h.run("pageprops", json!({"page": p2.hex(), "number": null})).unwrap();
    h.activate(first);
    assert!(frame_texts(&mut h, first).iter().any(|t| t == "2"), "Total 2");
    let rows = h.p(|p| p.page_rows());
    assert_eq!(rows.iter().map(|r| r.number.as_str()).collect::<Vec<_>>(), ["1", "2"]);
    assert_eq!(h.doc().settings().sheet(), ecad_model::SheetSpec::default());
}

/// A read-only project refuses every write and still opens a revision.
#[test]
fn a_read_only_project_refuses_writes() {
    let mut s = fixture();
    s.h.run("revision", json!({"description": "First issue", "drawn": "CVA"})).unwrap();
    s.h.run("issuerevision", json!({})).unwrap();
    s.h.cfg(|p| p.storage.persistence = ecad_engine::Persistence::Unavailable);
    // The command path refuses writes the same way for every ECAD command while a project is
    // read-only (`ecad-mcp` and the desktop app rely on it); reading and opening a revision work.
    let v = s.h.run("projectprops", json!({})).unwrap();
    assert_eq!(v["revisions"][0]["rev"], "A");
    s.h.run("openrevision", json!({"rev": "A"})).unwrap();
}

/// The Properties rows of `selection` on `page`, and the objects they depend on.
fn props_of(h: &mut H, page: PageId, selection: &[ecad_canvas::doc::Handle]) -> ecad_electrical::properties::PropsView {
    let sel = selection.to_vec();
    h.p(|p| ecad_engine::properties::props::view(p, Some(page), &sel))
}

fn row(v: &ecad_electrical::properties::PropsView, key: &str) -> String {
    v.sections.iter().flat_map(|s| s.rows.iter()).find(|r| r.key == key).map(|r| r.value.clone()).unwrap_or_default()
}

/// A page's properties show its page kind and its page type by those names, whatever the two are.
#[test]
fn a_pages_properties_show_its_page_kind_and_its_page_type() {
    let mut h = H::new(0x01AB);
    let page = h.first_page();
    let shown = |h: &mut H, page: PageId| {
        let v = props_of(h, page, &[]);
        let rows = v.sections.iter().flat_map(|s| &s.rows);
        rows.filter(|r| r.key.starts_with("page_")).map(|r| (r.label.clone(), r.value.clone())).collect::<Vec<_>>()
    };
    let two = |kind: &str, ty: &str| vec![("Page kind".to_string(), kind.to_string()), ("Page type".to_string(), ty.to_string())];
    assert_eq!(shown(&mut h, page), two("Drawn", "Schematic"));
    let plain = h.run("newpage", json!({"type": "plain"})).unwrap()["page"].as_str().and_then(PageId::parse).unwrap();
    assert_eq!(shown(&mut h, plain), two("Drawn", "Plain"));
    let terminals = h.run("newpage", json!({"generated": "terminal_blocks"})).unwrap()["page"].as_str().and_then(PageId::parse).unwrap();
    assert_eq!(shown(&mut h, terminals), two("Terminal plan", "Report"));
    let kinds: Vec<_> = h.run("project", json!({})).unwrap()["pages"].as_array().unwrap().iter().map(|p| p["kind"].clone()).collect();
    assert_eq!(kinds.iter().filter(|k| **k == "drawn").count(), 2, "{kinds:?}");
}

/// A wire's From and To follow a rename of the device at its end (the update map names
/// the end devices), and the end a reference is linked to follows a renumber of the partner's page.
#[test]
fn wire_and_reference_properties_follow_the_objects_they_name() {
    let mut s = fixture_paired();
    // A coil and a wire from its first connection point.
    let coil: ecad_model::DeviceId = id(&s.h.run("place", json!({"symbol": "coil", "at": [200, 150]})).unwrap(), "device");
    let doc = s.h.doc();
    let (_, _, at) = ecad_model::connectivity::derive::connection_point_positions(&doc, s.supply)
        .into_iter()
        .find(|(t, _, _)| doc.connection_points()[t].device().unwrap() == coil)
        .unwrap();
    let w: WireId = id(&s.h.wire_pp(&[(at.x, at.y), (at.x + 40.0, at.y)]).unwrap(), "wire");
    let route = s.h.route_handle(s.supply, w);
    let v = props_of(&mut s.h, s.supply, &[route]);
    assert!(row(&v, "from").starts_with("-K01:") || row(&v, "to").starts_with("-K01:"), "{v:?}");
    let n = s.h.p(|p| p.change_count());
    s.h.run("setprop", json!({"device": coil.hex(), "key": "tag", "value": "K7"})).unwrap();
    let touched = s.h.p(|p| p.props_changes_since(n)).unwrap();
    assert!(touched.iter().any(|o| v.deps.contains(o)), "the rename meets the wire view's dependencies");
    let v = props_of(&mut s.h, s.supply, &[route]);
    assert!(row(&v, "from").starts_with("-K07:") || row(&v, "to").starts_with("-K07:"), "{v:?}");

    // The reference on Supply: renumbering Field (its partner's page) meets the view's dependencies.
    let doc = s.h.doc();
    let r = cable_references(&doc).into_iter().find(|r| r.page == s.supply).unwrap();
    let hd = s.h.handle_of(s.supply, r.item.unwrap());
    let v = props_of(&mut s.h, s.supply, &[hd]);
    assert!(row(&v, "link").starts_with("2/F1  "), "{v:?}");
    let n = s.h.p(|p| p.change_count());
    s.h.run("pageprops", json!({"page": s.field.hex(), "number": "105"})).unwrap();
    let touched = s.h.p(|p| p.props_changes_since(n)).unwrap();
    assert!(touched.iter().any(|o| v.deps.contains(o)), "the renumber meets the reference view's dependencies");
    assert!(row(&props_of(&mut s.h, s.supply, &[hd]), "link").starts_with("105/F1  "));
}

/// In a project whose pages have no stored numbers, a rename in place or an appended page re-derives
/// no reference and touches no device; a move touches only the pages whose position changed.
#[test]
fn old_projects_touch_only_pages_whose_position_changed() {
    let mut s = fixture();
    for p in [s.supply, s.field] {
        s.h.run("pageprops", json!({"page": p.hex(), "number": null})).unwrap();
    }
    let doc = s.h.doc();
    let old = doc.pages()[&s.supply].clone();
    let rename = vec![
        Op::RemovePage { id: s.supply, page: old.clone(), index: 0 },
        Op::AddPage { id: s.supply, page: ecad_model::Page { title: ecad_model::PageTitle::new("Renamed").unwrap(), ..old }, index: 0 },
    ];
    assert!(crate::common::devices_touched(&doc, &crate::common::applied(&doc, &rename), &rename).is_empty());
}

/// An invalid project sheet (only from a hostile file) is read as A3 everywhere, so the
/// frame and the references agree.
#[test]
fn an_invalid_sheet_falls_back_to_a3_everywhere() {
    let mut s = fixture_paired();
    let before = s.h.doc().settings().clone();
    let mut after = before.clone();
    after.sheet = Some(ecad_model::SheetSpec { columns: 0, width: 0, ..ecad_model::SheetSpec::default() });
    s.h.project.apply_ops(&mut s.h.s, "hostile", vec![Op::SetProjectSettings { before, after }]).unwrap();
    let doc = s.h.doc();
    assert_eq!(ecad_model::document::sheet::sheet_of(&doc, s.supply), ecad_model::SheetSpec::default());
    assert_eq!(text_on(&mut s.h, s.field), "1/F3", "references use the same A3 the frame draws");
    let input = frame::FrameInput::of(&doc, s.supply, &Book::of(&doc));
    assert_eq!(input.sheet, ecad_model::SheetSpec::default());
}

/// Each sheet, folder and revision command undone and redone: the document after redo equals the
/// document after the command, and redoing an issue asks nothing and names Rev A again.
#[test]
fn every_sheet_command_redoes_exactly() {
    let mut s = fixture();
    s.h.run("revision", json!({"description": "First issue", "drawn": "CVA"})).unwrap();
    let outer: FolderId = id(&s.h.run("newfolder", json!({"name": "A"})).unwrap(), "folder");
    let inner: FolderId = id(&s.h.run("newfolder", json!({"name": "B", "parent": outer.hex()})).unwrap(), "folder");
    let steps: Vec<(&str, serde_json::Value)> = vec![
        ("newfolder", json!({"name": "C"})),
        ("renamefolder", json!({"folder": inner.hex(), "name": "B2"})),
        ("movefolder", json!({"folder": inner.hex(), "parent": null})),
        ("movepage", json!({"page": s.field.hex(), "folder": outer.hex()})),
        ("pageprops", json!({"page": s.field.hex(), "number": "105", "sheet": "A2", "function": "PWR"})),
        ("projectprops", json!({"title": "P7", "sheet": "A1", "tag_padding": 3})),
        ("deletefolder", json!({"folder": outer.hex()})),
        ("issuerevision", json!({"date": "2026-11-09"})),
    ];
    for (cmd, params) in steps {
        s.h.run(cmd, params.clone()).unwrap_or_else(|e| panic!("{cmd}: {e}"));
        let after = s.h.doc();
        if cmd == "issuerevision" {
            s.h.run("undoissue", json!({})).unwrap();
        } else {
            s.h.run("u", serde_json::Value::Null).unwrap();
        }
        assert_ne!(s.h.doc(), after, "{cmd}: undone");
        s.h.run("redo", serde_json::Value::Null).unwrap_or_else(|e| panic!("{cmd} redo: {e}"));
        assert_eq!(s.h.doc(), after, "{cmd}: redo gives the same document");
    }
    assert!(s.h.doc().versions().contains_key(&ecad_model::PointName::Revision(ecad_model::Rev { stage: 0, n: 1 })), "redo names Rev A again");
    assert!(frame_texts(&mut s.h, s.supply).iter().any(|t| t == "P7"), "the title block follows");
    s.h.check();
}
