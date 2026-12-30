//! The debugger's data (persistence stage 2b): a selected drawing object leads to its ECAD IDs,
//! the model objects, the transactions that touched them with before/after values, and the saved
//! record's offset and bytes. Pending and saved transactions are told apart; snapshots are copied
//! under a short lock and never wait for a busy project; checks run only when asked; history views
//! never change the live project.

use crate::common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use common::{H, small_project};
use ecad_canvas::Session;
use ecad_engine::dev::checks::{read_branches, read_row, read_storage, state_at, verify_projection, verify_replay, verify_store};
use ecad_engine::dev::debug::{DebugSnapshot, ObjectId, RecordState, StateCounts, TxCursor};
use ecad_engine::dev::objects::{self, op_view, resolve, touches};
use ecad_engine::{Mapped, Persistence, ProjectError};
use ecad_model::{Subject, Transaction};
use serde_json::{Value, json};

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("ecad-debugger-{name}-{}", ecad_store::disk::unique()));
        std::fs::create_dir_all(&p).unwrap();
        TempDir(p)
    }
    fn path(&self, name: &str) -> String {
        self.0.join(name).display().to_string()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The panel's side: its copy of the history, extended from each snapshot.
#[derive(Default)]
struct Panel {
    log: Vec<Transaction>,
    snap: Option<DebugSnapshot>,
}

impl Panel {
    fn cursor(&self) -> TxCursor {
        TxCursor { len: self.log.len() as u64, last: self.log.last().map(|t| t.id) }
    }
    /// Refresh like the panel does: `Ok(true)` when a new snapshot was taken.
    fn refresh(&mut self, h: &mut H) -> Result<bool, ProjectError> {
        let key = self.snap.as_ref().map(|s| s.key.clone());
        let Some(s) = h.project.debug_snapshot(&mut h.s, key.as_ref(), self.cursor())? else { return Ok(false) };
        self.log.truncate(s.log_from as usize);
        self.log.extend(s.new_transactions.iter().cloned());
        self.snap = Some(s);
        Ok(true)
    }
    fn snap(&self) -> &DebugSnapshot {
        self.snap.as_ref().unwrap()
    }
    fn tx(&self, seq: u64) -> &Transaction {
        &self.log[seq as usize - 1]
    }
}

#[test]
fn the_trail_leads_from_a_selected_wire_to_its_saved_record() {
    let d = TempDir::new("trail");
    let (mut h, c1, _c2, w) = small_project(41);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    let first = h.first_page();
    let path = d.path("trail.ecadproj");
    h.run("saveas", json!({"path": path})).unwrap();

    // Select the wire's route on the page.
    let route = h.route_handle(first, w);
    h.s.set_selection(vec![route]);
    let mut panel = Panel::default();
    assert!(panel.refresh(&mut h).unwrap());
    let snap = panel.snap();
    assert_eq!(snap.label(), format!("live at seq {}", snap.head));
    assert_eq!(snap.log_from, 0, "the first snapshot copies the whole history");
    assert_eq!(panel.log.len() as u64, snap.head);
    assert_eq!(snap.active_page, Some(first));

    // Selected drawing object → ECAD IDs → model objects.
    let sel = &snap.selection[0];
    assert_eq!(sel.handle, route);
    assert_eq!(sel.entity, "Polyline");
    let Some(mapped @ Mapped::Item(item)) = sel.mapped else { panic!("the route is an ECAD item: {sel:?}") };
    let r = resolve(&snap.doc, mapped);
    assert_eq!(r.item, Some(item));
    let line = ecad_electrical::wires::routes::route_of_wire_on(&snap.doc, w, first).unwrap();
    assert_eq!(r.subject, Some(Subject::Route(line)));
    assert_eq!(r.connection_points.len(), 2, "both attached terminals");
    let conductor = objects::object_json(&snap.doc, ObjectId::Wire(w)).unwrap();
    assert_eq!(conductor["ends"].as_array().unwrap().len(), 2);

    // → the transactions that touched them, with before/after values.
    let ids: BTreeSet<ObjectId> = r.ids.iter().copied().collect();
    let touching: Vec<u64> = panel.log.iter().filter(|t| touches(t, &ids)).map(|t| t.seq).collect();
    let wire_seq = panel.log.iter().find(|t| t.ops.iter().any(|o| matches!(o, ecad_model::Op::CreateWire { id, .. } if *id == w))).unwrap().seq;
    assert!(touching.contains(&wire_seq), "{touching:?}");
    // The wire transaction draws its route landing on both points.
    let route = panel.tx(wire_seq).ops.iter().map(op_view).find(|v| v.name == "AddRoute").expect("the wire transaction draws its route");
    assert!(route.before.is_none());
    assert_eq!(route.after.as_ref().unwrap()["ends"].as_array().map(Vec::len), Some(2));
    let made = panel.tx(wire_seq).ops.iter().map(op_view).find(|v| v.name == "CreateWire").expect("and makes the wire");
    assert_eq!(made.targets[0], ObjectId::Wire(w));

    // → the saved row (a row of the version 2 file's transactions table), read from the file,
    // decodes to exactly that transaction.
    assert_eq!(snap.record_state(wire_seq), RecordState::Saved);
    let store = snap.store_arc().expect("a version 2 file");
    let rec = read_row(&store, wire_seq, Some(panel.tx(wire_seq))).unwrap();
    assert_eq!(rec.check, Ok(()));
    assert!(!rec.truncated);
    assert_eq!(rec.seq, wire_seq);
    assert!(rec.shown.starts_with(b"{\""), "the decompressed record");

    // Moving the component is pending: in memory only, no row yet.
    let handles = h.rep_handles(first, c1);
    h.run("move", json!({"handles": handles, "delta": [0, 5]})).unwrap();
    assert!(panel.refresh(&mut h).unwrap());
    let snap = panel.snap();
    let move_seq = snap.head;
    assert_eq!(snap.log_from, move_seq - 1, "only the new transaction is copied");
    assert_eq!(snap.new_transactions.len(), 1);
    assert_eq!(snap.record_state(move_seq), RecordState::Pending);
    assert!(!snap.record_state(move_seq).durable());
    assert!(snap.record_state(wire_seq).durable(), "earlier history stays saved");
    assert_eq!(snap.unsaved, 1);
    // The move modified the wire's route: before and after differ.
    let modify = panel.tx(move_seq).ops.iter().map(op_view).find(|v| v.targets[0] == ObjectId::Item(item)).unwrap();
    assert_eq!(modify.name, "ModifyItem");
    assert_ne!(modify.before, modify.after);

    // Save: the pending transaction becomes saved, a new row after the last.
    h.write().unwrap();
    assert!(panel.refresh(&mut h).unwrap());
    assert_eq!(panel.snap().record_state(move_seq), RecordState::Saved);
    let rec = read_row(&store, move_seq, Some(panel.tx(move_seq))).unwrap();
    assert_eq!(rec.check, Ok(()));
    // A row read against the wrong transaction is reported, not trusted.
    let wrong = read_row(&store, move_seq, Some(panel.tx(wire_seq))).unwrap();
    assert!(wrong.check.is_err());
    assert!(read_row(&store, move_seq + 1, None).is_err(), "no row past the head");

    // Undo is a new, pending transaction naming what it undoes.
    h.run("u", Value::Null).unwrap();
    assert!(panel.refresh(&mut h).unwrap());
    let undo_seq = panel.snap().head;
    assert_eq!(ecad_file::history::tx_kind(panel.tx(undo_seq), &panel.log), format!("undo of #{move_seq}"));
    assert_eq!(panel.snap().record_state(undo_seq), RecordState::Pending);
    assert_eq!(panel.snap().file.path.as_deref(), Some(path.as_str()));
    assert!(panel.snap().file.lock_file.is_some(), "the writer lock is held");
}

#[test]
fn an_unchanged_project_is_not_copied_again() {
    let (mut h, ..) = small_project(42);
    let mut panel = Panel::default();
    assert!(panel.refresh(&mut h).unwrap());
    assert!(!panel.refresh(&mut h).unwrap(), "nothing changed: no new snapshot");
    // A selection change is a new snapshot, with no history to copy.
    let first = h.first_page();
    let some = h.lines_on(first)[0];
    h.s.set_selection(vec![some]);
    assert!(panel.refresh(&mut h).unwrap());
    assert!(panel.snap().new_transactions.is_empty());
    assert_eq!(panel.snap().selection.len(), 1);
    // A copy that does not end in this project's history (another project's transaction) is
    // replaced, not extended.
    let mut stale = Panel { log: panel.log[..2].to_vec(), snap: None };
    stale.log[1].id = ecad_model::TxId(7);
    assert!(stale.refresh(&mut h).unwrap());
    assert_eq!(stale.snap().log_from, 0);
    assert_eq!(stale.log, panel.log);
}

#[test]
fn a_busy_project_is_not_waited_for() {
    let (mut h, ..) = small_project(43);
    let other = h.project.clone();
    let r = h.cfg(|_held| {
        let mut elsewhere = Session::empty();
        (other.debug_snapshot(&mut elsewhere, None, TxCursor::default()).err(), other.debug_projection_inputs(&mut elsewhere).err())
    });
    assert_eq!(r, (Some(ProjectError::Busy), Some(ProjectError::Busy)));
}

#[test]
fn history_and_checks_work_on_copies_and_leave_the_live_project_alone() {
    let d = TempDir::new("checks");
    let (mut h, c1, ..) = small_project(44);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    let path = d.path("checks.ecadproj");
    h.run("saveas", json!({"path": path})).unwrap();
    let first = h.first_page();
    let handles = h.rep_handles(first, c1);
    h.run("move", json!({"handles": handles, "delta": [5, 0]})).unwrap();
    let mut panel = Panel::default();
    panel.refresh(&mut h).unwrap();
    let live = h.doc();
    let head = h.head();
    let events = h.p(|p| p.events.events().count());

    // History at every seq is rebuilt from the panel's copy; the live project is unchanged.
    for n in 0..=head {
        assert_eq!(state_at(&panel.log, n).unwrap(), h.p(|p| p.ledger.state_at(n).unwrap()));
    }
    assert!(state_at(&panel.log, head + 1).is_err());
    assert_eq!(h.doc(), live);
    assert_eq!(h.head(), head);
    assert!(!panel.refresh(&mut h).unwrap(), "nothing about the project changed");

    // The checks, on request.
    let snap = panel.snap();
    let replay = verify_replay(&panel.log, &snap.doc);
    assert!(replay.ok, "{:?}", replay.lines);
    assert_eq!(replay.at_seq, head);
    let inputs = h.project.debug_projection_inputs(&mut h.s).unwrap();
    let projection = verify_projection(&inputs);
    assert!(projection.ok, "{:?}", projection.lines);
    let store = snap.store_arc().expect("a version 2 file");
    let len = std::fs::metadata(&path).unwrap().len();
    let file = verify_store(&store, snap.base, &panel.log, snap.persisted);
    assert!(file.ok, "{:?}", file.lines);
    assert!(file.lines.iter().any(|l| l.contains("1 pending in memory")), "{:?}", file.lines);
    assert_eq!(std::fs::metadata(&path).unwrap().len(), len, "checking reads only");
    // None of it touched the project or recorded anything.
    assert_eq!(h.doc(), live);
    assert_eq!(h.p(|p| p.events.events().count()), events);
    assert!(h.p(|p| p.unsaved()));

    // A replay check against a document that is not the history's result fails.
    let mut other = snap.doc.clone();
    other.edit_parts(|parts| {
        parts.pages.clear();
    });
    assert!(!verify_replay(&panel.log, &other).ok);
    // A history that differs from the file's fails the file check.
    let mut other_log = panel.log.clone();
    other_log[1].label = "not what was saved".parse().unwrap();
    let file = verify_store(&store, snap.base, &other_log, snap.persisted);
    assert!(!file.ok, "{:?}", file.lines);
}

#[test]
fn saved_and_pending_transactions_are_told_apart() {
    let d = TempDir::new("states");
    let mut h = H::new(45);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    let mut panel = Panel::default();
    panel.refresh(&mut h).unwrap();
    assert_eq!(panel.snap().record_state(1), RecordState::Pending);
    assert!(panel.snap().file.path.is_none());
    assert!(panel.snap().file.storage.is_none(), "no file yet");

    let path = d.path("states.ecadproj");
    h.run("saveas", json!({"path": path})).unwrap();
    panel.refresh(&mut h).unwrap();
    assert!(panel.snap().record_state(1).durable());
    assert_eq!(panel.snap().state_counts(), StateCounts { saved: 1, unconfirmed: 0, pending: 0 });
    let storage = panel.snap().file.storage.clone().unwrap();
    assert_eq!(storage.head, 1);
    assert!(storage.writable);

    // A new transaction is pending until Save writes it; a save that is refused (the project is
    // read-only) leaves it pending.
    h.run("newpage", json!({"title": "2"})).unwrap();
    panel.refresh(&mut h).unwrap();
    let seq = panel.snap().head;
    assert_eq!(panel.snap().record_state(seq), RecordState::Pending);
    assert_eq!(panel.snap().state_counts(), StateCounts { saved: seq - 1, unconfirmed: 0, pending: 1 });
    h.write().unwrap();
    panel.refresh(&mut h).unwrap();
    assert!(panel.snap().record_state(seq).durable());
    let storage = panel.snap().file.storage.clone().unwrap();
    assert_eq!(storage.head, seq);
    assert_eq!(storage.last_save.unwrap().last_seq, seq);
    // The Branches and Storage reads.
    let store = panel.snap().store_arc().unwrap();
    let branches = read_branches(&store).unwrap();
    assert_eq!(branches.len(), 1);
    assert_eq!((branches[0].name.as_str(), branches[0].head, branches[0].rows), ("main", seq, seq));
    let st = read_storage(&store, Some(Path::new(&path))).unwrap();
    assert!(st.file_bytes > 0);
    assert_eq!(st.tables.iter().find(|t| t.name == "transactions").unwrap().rows, seq);
    assert!(st.versions.iter().any(|v| v.1 == "Auto"), "the head snapshot of the first save");
}

#[test]
fn a_project_without_persistence_saves_nothing() {
    let mut h = H::new(46);
    h.cfg(|p| p.storage.persistence = Persistence::Unavailable);
    let mut panel = Panel::default();
    panel.refresh(&mut h).unwrap();
    assert_eq!(panel.snap().record_state(1), RecordState::NotSaved);
}

#[test]
fn exported_snapshots_carry_the_persistence_facts() {
    let d = TempDir::new("export");
    let (mut h, ..) = small_project(47);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    let path = d.path("export.ecadproj");
    h.run("saveas", json!({"path": path})).unwrap();
    let snap = h.project.snapshot(&mut h.s, None).unwrap();
    assert_eq!(snap["format"], "ecad-inspect/2");
    let f = &snap["persistence"];
    assert_eq!(f["path"], path);
    // The file's storage facts.
    assert_eq!(f["storage"]["head"], h.head());
    assert_eq!(f["storage"]["snapshot_every"], 2000);
    let historical = h.project.snapshot(&mut h.s, Some(1)).unwrap();
    assert!(historical["persistence"].is_null());
}

#[test]
fn record_bytes_are_shown_as_text_with_control_bytes_escaped() {
    assert_eq!(objects::printable(b"{\"crc\":\"00\"}\n"), "{\"crc\":\"00\"}\\n");
    assert_eq!(objects::printable("é\t".as_bytes()), "é\\t");
    assert_eq!(objects::printable(b"a\xffb"), "a\\xffb");
}

#[test]
fn relations_lead_from_a_definition_to_its_instances_and_from_a_connection_point_to_its_wires() {
    let (mut h, c1, c2, w) = small_project(48);
    let doc = h.doc();
    let def = doc.devices()[&c2].definition.unwrap();
    let users = objects::used_by(&doc, ObjectId::Definition(def));
    assert!(users.contains(&ObjectId::Device(c2)));
    assert!(users.iter().any(|u| matches!(u, ObjectId::Item(_))), "the symbol instance");
    let t = doc.wires()[&w].ends[0];
    let r = h.route_of(doc.page_order()[0], w);
    assert_eq!(objects::used_by(&doc, ObjectId::ConnectionPoint(t)), vec![ObjectId::Wire(w), ObjectId::Route(r)]);
    let of_c1 = objects::used_by(&doc, ObjectId::Device(c1));
    assert!(of_c1.iter().any(|u| matches!(u, ObjectId::ConnectionPoint(_))));
    assert!(of_c1.iter().any(|u| matches!(u, ObjectId::Representation(_))));
}

/// A sub-part in the debugger: its saved record decodes and carries its `part_of` (Raw), and its label is its
/// printed name (Readable).
#[test]
fn a_sub_part_reads_raw_and_readable() {
    let d = TempDir::new("subpart");
    let (mut h, c1, _c2, _w) = small_project(43);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": d.path("subpart.ecadproj")})).unwrap();
    h.run("setprop", json!({"device": c1.hex(), "key": "tag", "value": "-B07"})).unwrap();
    let x: ecad_model::DeviceId =
        common::id(&h.run("connector", json!({"halves": "plug", "pins": 2, "layout": "row", "at": [0, 60]})).unwrap(), "device");
    h.run("subpart", json!({"device": x.hex(), "of": "-B07", "name": "X01"})).unwrap();
    h.write().unwrap();
    let mut panel = Panel::default();
    assert!(panel.refresh(&mut h).unwrap());
    let snap = panel.snap();
    // Readable.
    assert_eq!(objects::object_label(&snap.doc, ObjectId::Device(x)), "-B07 X01");
    // Raw: the op's after names its device and its name, and the saved row decodes to that transaction.
    let seq = panel
        .log
        .iter()
        .rev()
        .find(|t| t.ops.iter().any(|o| matches!(o, ecad_model::Op::ModifyDevice { id, .. } if *id == x)))
        .expect("the subpart transaction")
        .seq;
    let v = panel.tx(seq).ops.iter().map(op_view).find(|v| v.name == "ModifyDevice").unwrap();
    let after = v.after.expect("after");
    assert_eq!(after["part_of"]["name"], json!("X01"));
    assert_eq!(after["part_of"]["device"], json!(c1.hex()));
    let rec = read_row(&snap.store_arc().expect("a version 2 file"), seq, Some(panel.tx(seq))).unwrap();
    assert_eq!(rec.check, Ok(()));
    assert!(objects::printable(&rec.shown).contains("part_of"), "the record holds it");
}

/// A wire type's label form in the debugger: its saved record decodes and carries `label_form` (Raw).
#[test]
fn a_wire_type_label_form_reads_raw() {
    let d = TempDir::new("labelform");
    let (mut h, _c1, _c2, _w) = small_project(44);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": d.path("labelform.ecadproj")})).unwrap();
    h.run("setstyle", json!({"catalogue": "wire", "id": "panel", "fields": {"label_form": "inline"}})).unwrap();
    h.write().unwrap();
    let mut panel = Panel::default();
    assert!(panel.refresh(&mut h).unwrap());
    let snap = panel.snap();
    let seq =
        panel.log.iter().rev().find(|t| t.ops.iter().any(|o| matches!(o, ecad_model::Op::SetStyle { .. }))).expect("the setstyle transaction").seq;
    let v = panel.tx(seq).ops.iter().map(op_view).find(|v| v.name == "SetStyle").unwrap();
    assert!(v.after.as_ref().is_some_and(|a| a.to_string().contains("\"label_form\":\"inline\"")), "{:?}", v.after);
    let rec = read_row(&snap.store_arc().expect("a version 2 file"), seq, Some(panel.tx(seq))).unwrap();
    assert_eq!(rec.check, Ok(()));
    assert!(objects::printable(&rec.shown).contains("label_form"), "the record holds it");
}

/// An item's supplier and pack in the debugger: its saved record carries both (Raw).
#[test]
fn an_item_supplier_and_pack_read_raw() {
    let d = TempDir::new("pack_size");
    let (mut h, _c1, _c2, _w) = small_project(45);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": d.path("pack_size.ecadproj")})).unwrap();
    h.run("bomitem", json!({"description": "Cable ties", "qty": 2, "supplier": "Example Supplies", "pack_size": 100})).unwrap();
    h.write().unwrap();
    let mut panel = Panel::default();
    assert!(panel.refresh(&mut h).unwrap());
    let snap = panel.snap();
    let seq = panel.log.iter().rev().find(|t| t.ops.iter().any(|o| matches!(o, ecad_model::Op::CreateLoosePart { .. }))).expect("the item").seq;
    let v = panel.tx(seq).ops.iter().map(op_view).find(|v| v.name == "CreateLoosePart").unwrap();
    let after = v.after.expect("after").to_string();
    assert!(after.contains("\"supplier\":\"Example Supplies\"") && after.contains("\"pack_size\":[100]"), "{after}");
    let rec = read_row(&snap.store_arc().expect("a version 2 file"), seq, Some(panel.tx(seq))).unwrap();
    assert_eq!(rec.check, Ok(()));
    assert!(objects::printable(&rec.shown).contains("\"pack_size\""), "the record holds it");
}

/// An item with no description and an enclosure's part line in the debugger: the records decode and hold
/// them (Raw), and the item's label reads without a description (Readable).
#[test]
fn a_blank_item_and_an_enclosure_part_read_raw_and_readable() {
    let d = TempDir::new("blank-item");
    let (mut h, _c1, _c2, _w) = small_project(47);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": d.path("blank.ecadproj")})).unwrap();
    let item: ecad_model::LoosePartId = common::id(&h.run("bomitem", json!({"qty": 2})).unwrap(), "item");
    h.run("designationadd", json!({"aspect": "location", "tag": "+P1"})).unwrap();
    h.run("enclosure", json!({"location": "+P1", "manufacturer_part_no": "NSY-86", "supplier_part_no": "S-1"})).unwrap();
    h.write().unwrap();
    let mut panel = Panel::default();
    assert!(panel.refresh(&mut h).unwrap());
    let snap = panel.snap();
    assert_eq!(objects::object_label(&snap.doc, ObjectId::LoosePart(item)), "loose part");
    for (name, holds) in [("CreateLoosePart", "\"qty\":\"2\""), ("CreateEnclosure", "\"manufacturer_part_no\":\"NSY-86\"")] {
        let seq = panel.log.iter().rev().find(|t| t.ops.iter().map(op_view).any(|v| v.name == name)).expect(name).seq;
        let v = panel.tx(seq).ops.iter().map(op_view).find(|v| v.name == name).unwrap();
        let after = v.after.expect("after").to_string();
        assert!(after.contains(holds) && !after.contains("\"description\""), "{name}: {after}");
        let rec = read_row(&snap.store_arc().expect("a version 2 file"), seq, Some(panel.tx(seq))).unwrap();
        assert_eq!(rec.check, Ok(()));
    }
}

/// A core's drain purpose reads in the op's Readable view and is in the stored record.
#[test]
fn a_drain_core_reads_raw() {
    let d = TempDir::new("drain");
    let (mut h, _c1, _c2, _w) = small_project(46);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": d.path("drain.ecadproj")})).unwrap();
    let k = h.run("cablenew", json!({"tag": "-W70", "cores": "2x2x0.5"})).unwrap()["cable"].as_str().unwrap().to_string();
    h.run("setprop", json!({"cable": k, "key": "drain.1a", "value": "yes"})).unwrap();
    h.write().unwrap();
    let mut panel = Panel::default();
    assert!(panel.refresh(&mut h).unwrap());
    let snap = panel.snap();
    let seq = panel.log.iter().rev().find(|t| t.ops.iter().any(|o| matches!(o, ecad_model::Op::ModifyCable { .. }))).expect("the tick").seq;
    let v = panel.tx(seq).ops.iter().map(op_view).find(|v| v.name == "ModifyCable").unwrap();
    let after = v.after.expect("after").to_string();
    assert!(after.contains("\"purpose\":\"drain\""), "{after}");
    let rec = read_row(&snap.store_arc().expect("a version 2 file"), seq, Some(panel.tx(seq))).unwrap();
    assert_eq!(rec.check, Ok(()));
    assert!(objects::printable(&rec.shown).contains("drain"), "the record holds it");
}

/// An additional main symbol in the debugger: the op's Readable view names its role, and the saved record
/// decodes and holds it (Raw).
#[test]
fn an_additional_main_symbol_reads_raw_and_readable() {
    let d = TempDir::new("additional");
    let (mut h, _c1, _c2, _w) = small_project(47);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": d.path("additional.ecadproj")})).unwrap();
    let k: ecad_model::DeviceId = common::id(&h.run("place", json!({"symbol": "coil", "at": [0, 80]})).unwrap(), "device");
    let r = h.run("place", json!({"symbol": "coil", "at": [60, 80], "device": k.hex()})).unwrap();
    assert_eq!(r["additional"], true, "{r}");
    h.write().unwrap();
    let mut panel = Panel::default();
    assert!(panel.refresh(&mut h).unwrap());
    let snap = panel.snap();
    let seq = panel.log.iter().rev().find(|t| t.ops.iter().any(|o| matches!(o, ecad_model::Op::LinkRepresentation { .. }))).expect("the place").seq;
    let v = panel.tx(seq).ops.iter().map(op_view).find(|v| v.name == "LinkRepresentation").unwrap();
    let after = v.after.expect("after");
    assert_eq!(after["role"], json!("additional"), "{after}");
    let rec = read_row(&snap.store_arc().expect("a version 2 file"), seq, Some(panel.tx(seq))).unwrap();
    assert_eq!(rec.check, Ok(()));
    assert!(objects::printable(&rec.shown).contains("\"additional\""), "the record holds it");
}

/// What a fuse bank's output and a single fuse supply, and a revision's checked date, read in the ops' Readable view and are in the stored records.
#[test]
fn what_a_fuse_supplies_and_a_checked_date_read_raw() {
    let d = TempDir::new("serves");
    let (mut h, _c1, _c2, _w) = small_project(48);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": d.path("serves.ecadproj")})).unwrap();
    let bank = h.run("place", json!({"symbol": "fusebank4", "at": [100, 200], "tag": "F20"})).unwrap()["device"].as_str().unwrap().to_string();
    h.run("setprop", json!({"device": bank, "key": "serves.1", "value": "Control circuit"})).unwrap();
    let fuse = h.run("place", json!({"symbol": "fuse", "at": [200, 200], "tag": "F21"})).unwrap()["device"].as_str().unwrap().to_string();
    h.run("setprop", json!({"device": fuse, "key": "serves", "value": "Panel lights"})).unwrap();
    h.run("revision", json!({"description": "First", "fields": {"checked_date": "2026-03-11"}})).unwrap();
    h.write().unwrap();
    let mut panel = Panel::default();
    assert!(panel.refresh(&mut h).unwrap());
    let snap = panel.snap();
    for (op, word) in [("ModifyDevice", "Control circuit"), ("ModifyDevice", "Panel lights"), ("ModifyProject", "2026-03-11")] {
        let seq = panel
            .log
            .iter()
            .rev()
            .find(|t| t.ops.iter().map(op_view).any(|v| v.name == op && v.after.as_ref().is_some_and(|a| a.to_string().contains(word))))
            .unwrap_or_else(|| panic!("{op} with {word}"))
            .seq;
        let rec = read_row(&snap.store_arc().expect("a version 2 file"), seq, Some(panel.tx(seq))).unwrap();
        assert_eq!(rec.check, Ok(()));
        assert!(objects::printable(&rec.shown).contains(word), "{op}: the record holds it");
    }
}

/// A reference's description in the debugger: the op's Readable view carries it, and the saved record holds it (Raw).
#[test]
fn a_reference_description_reads_raw_and_readable() {
    let d = TempDir::new("description");
    let (mut h, _c1, _c2, _w) = small_project(48);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": d.path("description.ecadproj")})).unwrap();
    h.run("addreference", json!({"direction": "to", "at": [60, 80], "description": "TO PSU"})).unwrap();
    h.write().unwrap();
    let mut panel = Panel::default();
    assert!(panel.refresh(&mut h).unwrap());
    let snap = panel.snap();
    let seq = panel.log.iter().rev().find(|t| t.ops.iter().any(|o| matches!(o, ecad_model::Op::LinkRepresentation { .. }))).expect("the edit").seq;
    let v = panel.tx(seq).ops.iter().map(op_view).find(|v| v.name == "LinkRepresentation").unwrap();
    assert_eq!(v.after.expect("after")["description"], json!("TO PSU"));
    let rec = read_row(&snap.store_arc().expect("a version 2 file"), seq, Some(panel.tx(seq))).unwrap();
    assert_eq!(rec.check, Ok(()));
    assert!(objects::printable(&rec.shown).contains("TO PSU"), "the record holds it");
}

/// How far a symbol's texts stand off and a user field shown beside it, in the debugger: the op's Readable view names the key
/// and its value, and the saved record holds them (Raw).
#[test]
fn a_symbols_offset_and_user_field_read_raw_and_readable() {
    let d = TempDir::new("offset");
    let (mut h, _c1, _c2, _w) = small_project(52);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": d.path("offset.ecadproj")})).unwrap();
    let rep = h.run("place", json!({"symbol": "coil", "at": [200, 200]})).unwrap()["representation"].as_str().unwrap().to_string();
    h.write().unwrap();
    for (command, params, value) in [
        ("setdefault", json!({"key": "text.offset", "level": "object", "representation": rep, "value": "4"}), "4"),
        ("showtext", json!({"kind": "user_2", "show": "yes", "representation": rep}), "yes"),
    ] {
        h.run(command, params).unwrap();
        h.write().unwrap();
        let mut panel = Panel::default();
        assert!(panel.refresh(&mut h).unwrap());
        let snap = panel.snap();
        let seq = panel.log.last().expect("the edit").seq;
        let v = panel.tx(seq).ops.iter().map(op_view).find(|v| v.name == "SetProperty").unwrap();
        let after = v.after.expect("after");
        assert!(after.as_object().unwrap().values().any(|x| *x == json!(value)), "{after}");
        let rec = read_row(&snap.store_arc().expect("a version 2 file"), seq, Some(panel.tx(seq))).unwrap();
        assert_eq!(rec.check, Ok(()));
        let shown = objects::printable(&rec.shown);
        assert!(shown.contains(if command == "showtext" { ".user_2.show" } else { ".offset" }) && shown.contains(value), "{shown}");
    }
}

/// The neutral and earth bond, and a neutral, in the debugger: the op's Readable view and the Settings object name them, and
/// the saved record holds them (Raw).
#[test]
fn a_neutral_and_earth_bond_reads_raw_and_readable() {
    let d = TempDir::new("bond");
    let (mut h, c1, _c2, _w) = small_project(51);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": d.path("bond.ecadproj")})).unwrap();
    let t = h.doc().connection_points_of(c1).next().unwrap().0.hex();
    h.run("wiresettings", json!({"neutral_earth_bond": t})).unwrap();
    h.write().unwrap();
    let mut panel = Panel::default();
    assert!(panel.refresh(&mut h).unwrap());
    let snap = panel.snap();
    let tx = panel.log.last().unwrap();
    let after = tx.ops.iter().map(op_view).next().unwrap().after.expect("after").to_string();
    assert!(after.contains("neutral_earth_bond") && after.contains(&t), "{after}");
    let rec = read_row(&snap.store_arc().expect("a version 2 file"), tx.seq, Some(tx)).unwrap();
    assert_eq!(rec.check, Ok(()));
    assert!(objects::printable(&rec.shown).contains("neutral_earth_bond"), "the record holds it");
    let settings = objects::object_json(&snap.doc, ObjectId::Settings).unwrap();
    assert_eq!(settings["wiring"]["neutral_earth_bond"], json!(t), "{settings}");
    let n = settings["wiring"]["potentials"].as_array().unwrap().iter().find(|p| p["name"] == json!("N")).unwrap();
    assert_eq!(n["kind"], json!("neutral"), "{n}");
}

/// Required-field rules in the debugger: the op's Readable view names the level and field, the saved records hold
/// them (Raw), and the Settings object shows both stored places (the project's and the standard's).
#[test]
fn field_rules_read_raw_and_readable_at_both_levels() {
    let d = TempDir::new("fieldrules");
    let (mut h, _c1, _c2, _w) = small_project(49);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": d.path("fieldrules.ecadproj")})).unwrap();
    h.run("standard", json!({"new": "House"})).unwrap();
    h.run("fieldrule", json!({"field": "part.supplier", "level": "standard", "required": "yes"})).unwrap();
    h.run("fieldrule", json!({"field": "part.supplier_part_no", "name": "Article No"})).unwrap();
    h.write().unwrap();
    let mut panel = Panel::default();
    assert!(panel.refresh(&mut h).unwrap());
    let snap = panel.snap();
    for (at, field, holds) in [("standard", "part.supplier", r#""required":true"#), ("project", "part.supplier_part_no", "Article No")] {
        let seq = panel
            .log
            .iter()
            .rev()
            .find(|t| t.ops.iter().map(op_view).any(|v| v.name == "SetFieldRule" && v.after.as_ref().is_some_and(|a| a["field"] == field)))
            .expect(field)
            .seq;
        let v = panel.tx(seq).ops.iter().map(op_view).find(|v| v.name == "SetFieldRule").unwrap();
        let after = v.after.expect("after");
        assert_eq!(after["at"], json!(at), "{after}");
        assert!(after["rule"].to_string().contains(holds), "{after}");
        let rec = read_row(&snap.store_arc().expect("a version 2 file"), seq, Some(panel.tx(seq))).unwrap();
        assert_eq!(rec.check, Ok(()));
        assert!(objects::printable(&rec.shown).contains(field), "the record holds it");
    }
    let settings = objects::object_json(&snap.doc, ObjectId::Settings).unwrap();
    assert_eq!(settings["fields"]["part.supplier_part_no"]["name"], json!("Article No"), "{settings}");
    assert_eq!(settings["standard_fields"]["part.supplier"]["required"], json!(true), "{settings}");
}

/// The reports in the debugger: each op's Readable view shows the whole record, the saved record holds it (Raw), and the
/// Settings object shows the reports stored.
#[test]
fn a_report_reads_raw_and_readable() {
    let d = TempDir::new("reports");
    let (mut h, _c1, _c2, _w) = small_project(49);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": d.path("reports.ecadproj")})).unwrap();
    let made = h.run("report", json!({"name": "Thin wires", "filter": [{"field": "cross_section", "test": {"is": "0.75"}}]})).unwrap();
    h.run("report", json!({"report": "Thin wires", "group": {"field": "from_device", "new_sheet": true}})).unwrap();
    h.run("report", json!({"name": "Spare"})).unwrap();
    h.run("reportremove", json!({"report": "spare"})).unwrap();
    h.write().unwrap();
    let mut panel = Panel::default();
    assert!(panel.refresh(&mut h).unwrap());
    let snap = panel.snap();
    for (op, holds) in [("CreateReport", "Spare"), ("ModifyReport", "new_sheet"), ("DeleteReport", "Spare")] {
        let seq = panel.log.iter().rev().find(|t| t.ops.iter().any(|o| o.name() == op)).expect(op).seq;
        let v = panel.tx(seq).ops.iter().map(op_view).find(|v| v.name == op).unwrap();
        let side = if op == "DeleteReport" { v.before } else { v.after };
        assert!(side.expect("a side").to_string().contains(holds), "{op}");
        let rec = read_row(&snap.store_arc().expect("a version 2 file"), seq, Some(panel.tx(seq))).unwrap();
        assert_eq!(rec.check, Ok(()));
        assert!(objects::printable(&rec.shown).contains(holds), "the record holds it");
    }
    let settings = objects::object_json(&snap.doc, ObjectId::Settings).unwrap();
    let id = made["report"].as_str().unwrap();
    let id = ecad_model::ReportId::parse(id).unwrap().hex();
    let stored = &settings["reports"][&id];
    assert_eq!(stored["name"], json!("Thin wires"), "{settings}");
    assert_eq!(stored["lists"]["wires"]["filter"][0], json!({"field": "cross_section", "test": {"is": "0.75"}}), "{settings}");
}

/// A change-over in a contact offer: the op's Readable view names its kind, and the saved record holds it (Raw).
#[test]
fn a_change_over_offer_reads_raw_and_readable() {
    let d = TempDir::new("changeover");
    let (mut h, _c1, _c2, _w) = small_project(49);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": d.path("changeover.ecadproj")})).unwrap();
    let k: ecad_model::DeviceId = common::id(&h.run("place", json!({"symbol": "coil", "at": [0, 80]})).unwrap(), "device");
    h.run("setprop", json!({"device": k.hex(), "key": "contacts", "value": "11/12/14 CO"})).unwrap();
    h.write().unwrap();
    let mut panel = Panel::default();
    assert!(panel.refresh(&mut h).unwrap());
    let snap = panel.snap();
    let seq = panel.log.iter().rev().find(|t| t.ops.iter().any(|o| matches!(o, ecad_model::Op::ModifyDevice { .. }))).expect("the edit").seq;
    let v = panel.tx(seq).ops.iter().map(op_view).find(|v| v.name == "ModifyDevice").unwrap();
    let after = v.after.expect("after").to_string();
    assert!(after.contains("\"co\"") && after.contains("\"changeover\""), "{after}");
    let rec = read_row(&snap.store_arc().expect("a version 2 file"), seq, Some(panel.tx(seq))).unwrap();
    assert_eq!(rec.check, Ok(()));
    assert!(objects::printable(&rec.shown).contains("changeover"), "the record holds it");
}

/// A contact table hiding its descriptions and listing its used contacts only: the op's Readable view carries each choice, and the saved record holds it.
#[test]
fn a_hidden_description_choice_reads_raw_and_readable() {
    let d = TempDir::new("tabledesc");
    let (mut h, _c1, _c2, _w) = small_project(50);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": d.path("tabledesc.ecadproj")})).unwrap();
    let k: ecad_model::DeviceId = common::id(&h.run("place", json!({"symbol": "coil", "at": [0, 80]})).unwrap(), "device");
    h.run("setprop", json!({"device": k.hex(), "key": "contact_descriptions", "value": "hidden"})).unwrap();
    h.run("setprop", json!({"device": k.hex(), "key": "contact_rows", "value": "used"})).unwrap();
    h.write().unwrap();
    let mut panel = Panel::default();
    assert!(panel.refresh(&mut h).unwrap());
    let snap = panel.snap();
    let seq = panel.log.iter().rev().find(|t| t.ops.iter().any(|o| matches!(o, ecad_model::Op::ModifyDevice { .. }))).expect("the edit").seq;
    let v = panel.tx(seq).ops.iter().map(op_view).find(|v| v.name == "ModifyDevice").unwrap();
    let after = v.after.expect("after").to_string();
    assert!(after.contains("\"contact_table_descriptions\":\"hidden\"") && after.contains("\"contact_table_rows\":\"used\""), "{after}");
    // Each edit's record holds the field it changed, and not the other's.
    let store = snap.store_arc().expect("a version 2 file");
    let [rows, descriptions] = [seq, seq - 1].map(|seq| {
        let rec = read_row(&store, seq, Some(panel.tx(seq))).unwrap();
        assert_eq!(rec.check, Ok(()));
        objects::printable(&rec.shown)
    });
    assert!(rows.contains("contact_table_rows") && !rows.contains("contact_table_descriptions"), "{rows}");
    assert!(descriptions.contains("contact_table_descriptions"), "{descriptions}");
}

/// A contact table row symbol of the project's own: the op's Readable view names its row texts, and the saved
/// record holds them (Raw).
#[test]
fn a_table_row_symbols_texts_read_raw_and_readable() {
    let d = TempDir::new("tablerow");
    let (mut h, _c1, _c2, _w) = small_project(51);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": d.path("tablerow.ecadproj")})).unwrap();
    h.run(
        "symbolnew",
        json!({
            "name": "Our NO row", "key": "contact_no",
            "graphics": [{"kind": "line", "a": [-4, 0], "b": [4, 0]}],
            "slots": [{"text": "contact_label.1", "at": [-5, 0]}, {"text": "contact_place", "at": [20, 0]}],
        }),
    )
    .unwrap();
    h.write().unwrap();
    let mut panel = Panel::default();
    assert!(panel.refresh(&mut h).unwrap());
    let snap = panel.snap();
    let seq = panel.log.last().expect("the symbol").seq;
    let after: String = panel.tx(seq).ops.iter().map(op_view).filter_map(|v| v.after.map(|a| a.to_string())).collect();
    assert!(after.contains("contact_label.1") && after.contains("contact_place"), "{after}");
    let rec = read_row(&snap.store_arc().expect("a version 2 file"), seq, Some(panel.tx(seq))).unwrap();
    assert_eq!(rec.check, Ok(()));
    assert!(objects::printable(&rec.shown).contains("contact_place"), "the record holds it");
}

/// A busbar in the debugger: the ops' Readable view names the busbar device and the run's link to it, and the saved
/// record decodes and holds both (Raw).
#[test]
fn a_busbar_and_its_run_read_raw_and_readable() {
    let d = TempDir::new("busbar");
    let (mut h, _c1, _c2, w) = small_project(51);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": d.path("busbar.ecadproj")})).unwrap();
    let bar: ecad_model::DeviceId = common::id(&h.run("busbar", json!({"wires": [w.hex()]})).unwrap(), "device");
    h.write().unwrap();
    let mut panel = Panel::default();
    assert!(panel.refresh(&mut h).unwrap());
    let snap = panel.snap();
    let seq = panel.log.iter().rev().find(|t| t.ops.iter().any(|o| matches!(o, ecad_model::Op::CreateDevice { .. }))).expect("the busbar").seq;
    let views: Vec<_> = panel.tx(seq).ops.iter().map(op_view).collect();
    let made = views.iter().find(|v| v.name == "CreateDevice").and_then(|v| v.after.clone()).expect("the device");
    assert!(made.to_string().contains("\"busbar\""), "{made}");
    let run = views.iter().find(|v| v.name == "ModifyWire").and_then(|v| v.after.clone()).expect("the run");
    assert!(run.to_string().contains(&bar.hex()), "the run names its busbar: {run}");
    let rec = read_row(&snap.store_arc().expect("a version 2 file"), seq, Some(panel.tx(seq))).unwrap();
    assert_eq!(rec.check, Ok(()));
    assert!(objects::printable(&rec.shown).contains("busbar"), "the record holds it");
}

/// A cable drawn as text in the debugger: the edit's Readable view shows the cable's form, and the saved record decodes
/// and holds it (Raw).
#[test]
fn a_cable_drawn_as_text_reads_raw_and_readable() {
    let d = TempDir::new("cable-form");
    let (mut h, _c1, _c2, _w) = small_project(52);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": d.path("cable-form.ecadproj")})).unwrap();
    let cable: ecad_model::CableId = common::id(&h.run("cablenew", json!({"tag": "-W09"})).unwrap(), "cable");
    h.run("cableview", json!({"cable": cable.hex(), "view": "text"})).unwrap();
    h.write().unwrap();
    let mut panel = Panel::default();
    assert!(panel.refresh(&mut h).unwrap());
    let snap = panel.snap();
    let seq = panel.log.iter().rev().find(|t| t.ops.iter().any(|o| matches!(o, ecad_model::Op::ModifyCable { .. }))).expect("the form edit").seq;
    let views: Vec<_> = panel.tx(seq).ops.iter().map(op_view).collect();
    let after = views.iter().find(|v| v.name == "ModifyCable").and_then(|v| v.after.clone()).expect("the cable");
    assert!(after.to_string().contains("\"form\":\"text\""), "{after}");
    let rec = read_row(&snap.store_arc().expect("a version 2 file"), seq, Some(panel.tx(seq))).unwrap();
    assert_eq!(rec.check, Ok(()));
    assert!(objects::printable(&rec.shown).contains("form"), "the record holds it");
}

/// A device's symbol link reads in the inspector's Raw and Readable views, and the stored record holds it.
#[test]
fn a_symbol_link_reads_raw_and_readable() {
    let d = TempDir::new("symbol-link");
    let (mut h, _c1, _c2, _w) = small_project(52);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": d.path("symbol-link.ecadproj")})).unwrap();
    let a = h.run("place", json!({"symbol": "nc", "at": [300, 100], "tag": "S9"})).unwrap();
    let b = h.run("place", json!({"symbol": "nc", "at": [340, 100], "tag": "S9"})).unwrap();
    assert_eq!(a["device"], b["device"], "{a} {b}");
    h.run("linksymbols", json!({"symbols": [a["representation"], b["representation"]]})).unwrap();
    h.write().unwrap();
    let mut panel = Panel::default();
    assert!(panel.refresh(&mut h).unwrap());
    let snap = panel.snap();
    let seq = panel.log.iter().rev().find(|t| t.ops.iter().any(|o| matches!(o, ecad_model::Op::ModifyDevice { .. }))).expect("the link").seq;
    let views: Vec<_> = panel.tx(seq).ops.iter().map(op_view).collect();
    let after = views.iter().find(|v| v.name == "ModifyDevice").and_then(|v| v.after.clone()).expect("the device");
    assert!(after.to_string().contains("symbol_links"), "{after}");
    let rec = read_row(&snap.store_arc().expect("a version 2 file"), seq, Some(panel.tx(seq))).unwrap();
    assert_eq!(rec.check, Ok(()));
    assert!(objects::printable(&rec.shown).contains("symbol_links"), "the record holds it");
}

/// An AI channel's points (`U+`, `U-`, `Uv`, `I+`) read in the inspector's Raw and Readable views,
/// and the stored record holds their roles.
#[test]
fn an_ai_channels_points_read_raw_and_readable() {
    let d = TempDir::new("ai_points");
    let (mut h, _c1, _c2, _w) = small_project(52);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": d.path("ai.ecadproj")})).unwrap();
    h.run("place", json!({"symbol": "chai", "at": [300, 100]})).unwrap();
    h.write().unwrap();
    let mut panel = Panel::default();
    assert!(panel.refresh(&mut h).unwrap());
    let snap = panel.snap();
    let seq = panel.log.iter().rev().find(|t| t.ops.iter().any(|o| matches!(o, ecad_model::Op::AddConnectionPoint { .. }))).expect("the cell").seq;
    let points: Vec<String> =
        panel.tx(seq).ops.iter().map(op_view).filter(|v| v.name == "AddConnectionPoint").filter_map(|v| v.after.map(|a| a.to_string())).collect();
    for role in [".0.U+", ".0.U-", ".0.Uv", ".0.I+"] {
        assert!(points.iter().any(|p| p.contains(role)), "{role} in {points:?}");
    }
    let rec = read_row(&snap.store_arc().expect("a version 2 file"), seq, Some(panel.tx(seq))).unwrap();
    assert_eq!(rec.check, Ok(()));
    let shown = objects::printable(&rec.shown);
    assert!(shown.contains(".0.Uv"), "the record holds the roles");
}

/// An IO-Link port's points (`C`, `RES`, `US`, `M`) read in the inspector's Readable view by their roles, and the
/// stored record decodes and holds them (Raw).
#[test]
fn an_io_link_ports_points_read_raw_and_readable() {
    let d = TempDir::new("iol_points");
    let (mut h, _c1, _c2, _w) = small_project(54);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": d.path("iol.ecadproj")})).unwrap();
    h.run("place", json!({"symbol": "chiol", "at": [300, 100]})).unwrap();
    h.write().unwrap();
    let mut panel = Panel::default();
    assert!(panel.refresh(&mut h).unwrap());
    let snap = panel.snap();
    let seq = panel.log.iter().rev().find(|t| t.ops.iter().any(|o| matches!(o, ecad_model::Op::AddConnectionPoint { .. }))).expect("the cell").seq;
    let points: Vec<String> =
        panel.tx(seq).ops.iter().map(op_view).filter(|v| v.name == "AddConnectionPoint").filter_map(|v| v.after.map(|a| a.to_string())).collect();
    for role in [".0.C\"", ".0.RES", ".0.US", ".0.M\""] {
        assert!(points.iter().any(|p| p.contains(role)), "{role} in {points:?}");
    }
    let rec = read_row(&snap.store_arc().expect("a version 2 file"), seq, Some(panel.tx(seq))).unwrap();
    assert_eq!(rec.check, Ok(()));
    assert!(objects::printable(&rec.shown).contains(".0.RES"), "the record holds the roles");
}

/// A PLC node's own slots and a slot's own pin layout and address style, a cable's type as written with the cores its notation
/// names, and a wire's run length read in the inspector's Raw and Readable views as typed fields, and the stored
/// records hold them.
#[test]
fn typed_plc_cable_and_wire_values_read_raw_and_readable() {
    let d = TempDir::new("typed_values");
    let (mut h, _c1, _c2, w) = small_project(53);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": d.path("typed.ecadproj")})).unwrap();
    let node: ecad_model::DeviceId = common::id(&h.run("place", json!({"symbol": "plccpu", "at": [300, 100]})).unwrap(), "node");
    let slot: ecad_model::DeviceId = common::id(&h.run("place", json!({"symbol": "plcai", "at": [360, 100]})).unwrap(), "device");
    h.run("setprop", json!({"device": node.hex(), "key": "plc.slots", "value": "12"})).unwrap();
    h.run("setprop", json!({"device": slot.hex(), "key": "plc.pins", "value": "channel"})).unwrap();
    h.run("plcaddress", json!({"slot": slot.hex(), "style": "slot"})).unwrap();
    h.run("cablenew", json!({"cores": "7G1.5"})).unwrap();
    h.run("setprop", json!({"wire": w.hex(), "key": "length", "value": "12.5"})).unwrap();
    h.write().unwrap();
    let mut panel = Panel::default();
    assert!(panel.refresh(&mut h).unwrap());
    let snap = panel.snap();
    let store = snap.store_arc().expect("a version 2 file");
    for (field, op) in [
        ("\"slots\":12", "ModifyDevice"),
        ("\"pins\":\"channel\"", "ModifyDevice"),
        ("\"address_style\":\"slot\"", "ModifyDevice"),
        ("\"offer\"", "CreateCable"),
        ("\"length\":\"12.5\"", "ModifyWire"),
    ] {
        // The step that wrote it: the first after which the object has it.
        let found = panel.log.iter().find_map(|t| {
            let raw = panel.tx(t.seq).ops.iter().map(op_view).filter(|v| v.name == op).find_map(|v| v.after.map(|a| a.to_string()));
            raw.filter(|a| a.contains(field)).map(|_| t.seq)
        });
        let seq = found.unwrap_or_else(|| panic!("{field} in a {op}"));
        let rec = read_row(&store, seq, Some(panel.tx(seq))).unwrap();
        assert_eq!(rec.check, Ok(()));
        let field_name = field.split(':').next().unwrap_or(field).trim_matches('"');
        assert!(objects::printable(&rec.shown).contains(field_name), "the record holds {field_name}");
    }
}

/// A fuse terminal's rating place in the debugger: the `textplace` edit's Readable view shows the symbol's `rating`
/// place and that it is hidden, and the saved record decodes and holds it (Raw).
#[test]
fn a_fuse_terminals_rating_place_reads_raw_and_readable() {
    let d = TempDir::new("fuse-rating");
    let (mut h, _c1, _c2, _w) = small_project(53);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": d.path("fuse-rating.ecadproj")})).unwrap();
    h.run("wire", json!({"points": [[200, 100], [200, 0]]})).unwrap();
    let placed = h.run("terminalblocks", json!({"type": "FUSE", "from": [190, 50], "to": [210, 50]})).unwrap();
    let point: ecad_model::ConnectionPointId = serde_json::from_value(placed["connection_points"][0]["connection_point"].clone()).unwrap();
    let rep = h.doc().representations_showing(point).next().map(|(id, _)| id).expect("the fuse terminal's symbol");
    h.run("textplace", json!({"representation": rep.hex(), "kind": "rating", "anchor": "e", "shown": false})).unwrap();
    h.write().unwrap();
    let mut panel = Panel::default();
    assert!(panel.refresh(&mut h).unwrap());
    let snap = panel.snap();
    let seq = panel.log.iter().rev().find(|t| t.ops.iter().any(|o| matches!(o, ecad_model::Op::ModifyRepresentation { .. }))).expect("the edit").seq;
    let views: Vec<_> = panel.tx(seq).ops.iter().map(op_view).collect();
    let after = views.iter().find(|v| v.name == "ModifyRepresentation").and_then(|v| v.after.clone()).expect("the symbol");
    assert!(after.to_string().contains(r#""rating":{"place":{"anchor":"e"},"shown":false}"#), "{after}");
    let rec = read_row(&snap.store_arc().expect("a version 2 file"), seq, Some(panel.tx(seq))).unwrap();
    assert_eq!(rec.check, Ok(()));
    assert!(objects::printable(&rec.shown).contains("rating"), "the record holds it");
}

/// A cable mark (a twist on two cores of a cable) reads in the inspector's Raw and Readable views, and the stored
/// record holds its `cable-mark` role.
#[test]
fn a_cable_mark_reads_raw_and_readable() {
    let d = TempDir::new("cable-mark");
    let (mut h, _c1, _c2, _w) = small_project(53);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": d.path("cable-mark.ecadproj")})).unwrap();
    h.points_at(&[(300.0, 100.0), (300.0, 140.0), (305.0, 100.0), (305.0, 140.0)]);
    let a = h.wire_pp(&[(300.0, 100.0), (300.0, 140.0)]).unwrap();
    let b = h.wire_pp(&[(305.0, 100.0), (305.0, 140.0)]).unwrap();
    h.run("cableadd", json!({"wires": [a["wire"], b["wire"]]})).unwrap();
    let k = h.doc().cables().keys().copied().last().expect("the cable");
    h.run("cablemark", json!({"cable": k.hex(), "symbol": "twist", "at": [302.5, 120]})).unwrap();
    h.write().unwrap();
    let mut panel = Panel::default();
    assert!(panel.refresh(&mut h).unwrap());
    let snap = panel.snap();
    let seq = panel.log.iter().rev().find(|t| t.label.starts_with("Twisted pair mark: -W")).expect("the mark").seq;
    let views: Vec<_> = panel.tx(seq).ops.iter().map(op_view).collect();
    let rep = views.iter().find(|v| v.name == "LinkRepresentation").and_then(|v| v.after.clone()).expect("the mark's representation");
    assert!(rep.to_string().contains("cable-mark"), "{rep}");
    let rec = read_row(&snap.store_arc().expect("a version 2 file"), seq, Some(panel.tx(seq))).unwrap();
    assert_eq!(rec.check, Ok(()));
    assert!(objects::printable(&rec.shown).contains("cable-mark"), "the record holds it");
}

/// A panel busbar and a rail page's hidden cable-entry list read in the debugger: the edits' Readable views show the
/// busbar's rail and end devices and the page's `cable_entry`, and the saved records decode and hold them (Raw).
#[test]
fn a_panel_busbar_and_a_hidden_cable_entry_list_read_raw_and_readable() {
    let d = TempDir::new("panel-busbar");
    let (mut h, _c1, _c2, _w) = small_project(53);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": d.path("panel-busbar.ecadproj")})).unwrap();
    let k: Vec<String> = (0..2)
        .map(|i| {
            let v = common::place(&mut h, "coil", (300.0 + 40.0 * i as f64, 100.0));
            let dev = v["device"].as_str().unwrap().to_string();
            for (key, value) in [("location", "+CP1"), ("size", "45x90x75"), ("mounting", "rail")] {
                h.run("setprop", json!({"device": dev, "key": key, "value": value})).unwrap();
            }
            dev
        })
        .collect();
    let page = h.run("newpage", json!({"location": "+CP1"})).unwrap()["page"].as_str().unwrap().to_string();
    let rail = h.run("rail", json!({"location": "+CP1", "from": [20, 600], "length": 400})).unwrap()["item"].as_str().unwrap().to_string();
    for (i, dev) in k.iter().enumerate() {
        h.run("placefootprint", json!({"device": dev, "page": page, "at": [100.0 + 45.0 * i as f64, 600], "rail": rail})).unwrap();
    }
    h.run("newpage", json!({"location": "+CP1", "rail": rail})).unwrap();
    h.run("panelbusbar", json!({"from": k[0], "to": k[1]})).unwrap();
    h.write().unwrap();
    let mut panel = Panel::default();
    assert!(panel.refresh(&mut h).unwrap());
    let snap = panel.snap();
    let store = snap.store_arc().expect("a version 2 file");
    let made = |op: fn(&ecad_model::Op) -> bool| panel.log.iter().rev().find(|t| t.ops.iter().any(op)).expect("the edit").seq;
    let bar = made(|o| matches!(o, ecad_model::Op::CreatePanelItem { item, .. } if matches!(item.kind, ecad_model::PanelItemKind::Busbar { .. })));
    let after = panel.tx(bar).ops.iter().map(op_view).find(|v| v.name == "CreatePanelItem").and_then(|v| v.after).expect("the busbar");
    assert!(after.to_string().contains("\"busbar\"") && after.to_string().contains(&k[0]) && after.to_string().contains(&rail), "{after}");
    let rec = read_row(&store, bar, Some(panel.tx(bar))).unwrap();
    assert_eq!(rec.check, Ok(()));
    assert!(objects::printable(&rec.shown).contains("busbar"), "the record holds it");
    let detail = made(
        |o| matches!(o, ecad_model::Op::AddPage { page, .. } if matches!(page.kind, ecad_model::PageKind::PanelLayout { view, .. } if !view.is_overview())),
    );
    let after = panel.tx(detail).ops.iter().map(op_view).find(|v| v.name == "AddPage").and_then(|v| v.after).expect("the rail page");
    assert!(after.to_string().contains("\"cable_entry\":\"hidden\""), "{after}");
    let rec = read_row(&store, detail, Some(panel.tx(detail))).unwrap();
    assert_eq!(rec.check, Ok(()));
    assert!(objects::printable(&rec.shown).contains("cable_entry"), "the record holds it");
}

/// The drawing language: the edit's Readable view names the setting and its word, and the saved record decodes and holds
/// both (Raw).
#[test]
fn the_drawing_language_reads_raw_and_readable() {
    let d = TempDir::new("language");
    let (mut h, _c1, _c2, _w) = small_project(51);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": d.path("language.ecadproj")})).unwrap();
    h.run("setdefault", json!({"key": "print.language", "level": "project", "value": "german"})).unwrap();
    h.write().unwrap();
    let mut panel = Panel::default();
    assert!(panel.refresh(&mut h).unwrap());
    let snap = panel.snap();
    let sets = |o: &ecad_model::Op| matches!(o, ecad_model::Op::SetProperty { key, .. } if key == "print.language");
    let seq = panel.log.iter().rev().find(|t| t.ops.iter().any(sets)).expect("the edit").seq;
    let v = panel.tx(seq).ops.iter().map(op_view).find(|v| v.name == "SetProperty").unwrap();
    assert!(v.after.expect("after").to_string().contains("german"));
    let rec = read_row(&snap.store_arc().expect("a version 2 file"), seq, Some(panel.tx(seq))).unwrap();
    assert_eq!(rec.check, Ok(()));
    let shown = objects::printable(&rec.shown);
    assert!(shown.contains("print.language") && shown.contains("german"), "the record holds it: {shown}");
}
