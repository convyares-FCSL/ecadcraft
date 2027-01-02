//! The terminal types a project keeps: a copy of each type its strips use, made and taken away in the step that changes the strip, the same
//! on every branch, with the library it came from.

use std::collections::BTreeSet;

use ecad_electrical::libraries::{report_edited, style_edited};
use ecad_electrical::terminal_strips::terminal_blocks::{TYPES, by_type_ref, type_ref};
use ecad_electrical::terminal_strips::type_records::record;
use ecad_model::objects::devices::TerminalTypeRef;
use ecad_model::objects::report::{WIRE_LIST, ready_made};
use ecad_model::objects::styles::{StyleBody, StyleName};
use ecad_model::{DeviceId, Document, Op, StyleCatalogue, StyleLayer, StyleRecord};
use serde_json::json;

use crate::common::{H, close_all, id, reopen};
use crate::history::branches_and_versions::{TempDir, raw, verify};
use crate::history::strip_items::{merged, project};

/// The names of the terminal types `doc` keeps. They are to be those its strips name.
fn kept(doc: &Document) -> Vec<String> {
    let records = doc.styles().get(&StyleCatalogue::TerminalType).cloned().unwrap_or_default();
    let have: BTreeSet<_> = records.keys().filter_map(TerminalTypeRef::of_style).collect();
    let strips = doc.devices().values().filter_map(|d| d.device_type.as_strip());
    let named: BTreeSet<_> = strips.flat_map(|s| s.types()).collect();
    assert_eq!(have, named, "one record of each type that is named, and no other");
    have.iter().filter_map(|t| by_type_ref(doc, *t)).map(|t| t.offer.to_string()).collect::<BTreeSet<_>>().into_iter().collect()
}

/// Make terminal `at` of strip `c` one of type `to`.
fn change(h: &mut H, c: DeviceId, at: &str, to: &str) {
    raw(h, "stripposition", json!({"strip": c.hex(), "edit": "type", "at": at, "type": to})).unwrap();
}

/// The record a project keeps of the type called `offer`.
fn of(offer: &str) -> (TerminalTypeRef, StyleRecord) {
    let t = TYPES.iter().find(|t| t.offer == offer).unwrap();
    (type_ref(t), record(t).unwrap())
}

/// A hand-made edit, with nothing of what follows a command.
fn by_hand(h: &mut H, op: Op) {
    crate::styles::contracts::inject(h, vec![op]);
}

/// The record of `t` changed from `before` to `after`.
fn set(t: TerminalTypeRef, before: Option<StyleRecord>, after: Option<StyleRecord>) -> Op {
    Op::SetStyle { layer: StyleLayer::Project, catalogue: StyleCatalogue::TerminalType, id: t.style(), before, after }
}

#[test]
fn a_type_comes_and_goes_in_the_step_that_changes_the_strip() {
    let d = TempDir::new("types-one-step");
    let (mut h, path, c) = project(&d, 0x7e1);
    let first = h.doc();
    let plain = kept(&first);
    assert_eq!(plain.len(), 1, "{plain:?}");
    let steps = |h: &mut H| h.p(|p| p.ledger.log().len());
    let n = steps(&mut h);
    change(&mut h, c, "2", "DIS");
    assert_eq!(steps(&mut h), n + 1, "the type is copied in the step itself");
    let two = h.doc();
    assert_eq!(kept(&two).len(), 2);
    let (dis, as_taken) = of("DIS");
    assert_eq!(two.terminal_type_record(dis), Some(&as_taken));
    let origin = as_taken.origin.as_ref().unwrap();
    assert_eq!((origin.library, style_edited(&as_taken)), (ecad_electrical::symbols::STARTER_LIBRARY, Some(false)));
    raw(&mut h, "u", json!({})).unwrap();
    assert!(h.doc() == first, "one undo takes both back");
    raw(&mut h, "redo", json!({})).unwrap();
    assert!(h.doc() == two);
    change(&mut h, c, "2", "Feedthrough");
    assert_eq!(kept(&h.doc()), plain, "a type changed back leaves nothing");
    // It is in the file, and read again as it was.
    change(&mut h, c, "3", "DIS");
    let saved = h.doc();
    close_all(&mut h.s);
    drop(h);
    verify(&path);
    let mut h = reopen(&path, 0x7e2);
    assert!(h.doc() == saved);
    // A project made from it has the types its strips have.
    assert_eq!(kept(&ecad_electrical::template::emptied(&saved)), kept(&saved));
    close_all(&mut h.s);
}

#[test]
fn two_branches_that_take_one_type_have_one_record() {
    let d = TempDir::new("types-two-branches");
    let (mut h, _, c) = project(&d, 0x7e3);
    raw(&mut h, "branch", json!({"name": "S"})).unwrap();
    change(&mut h, c, "1", "DIS");
    raw(&mut h, "switchbranch", json!({"branch": "main"})).unwrap();
    change(&mut h, c, "3", "DIS");
    merged(&mut h);
    let doc = h.doc();
    assert_eq!(kept(&doc).len(), 2);
    let used = doc.devices()[&c].device_type.as_strip().unwrap().blocks().filter(|(_, b)| b.terminal_type == of("DIS").0).count();
    assert_eq!(used, 2);
    close_all(&mut h.s);
}

/// One branch stops using a type, so its record goes there, while the other puts it on one terminal more.
#[test]
fn a_record_one_branch_drops_stays_while_the_other_uses_it() {
    let d = TempDir::new("types-dropped");
    let (mut h, _, c) = project(&d, 0x7e4);
    change(&mut h, c, "2", "DIS");
    raw(&mut h, "checkpoint", json!({"name": "A"})).unwrap();
    raw(&mut h, "branch", json!({"name": "S"})).unwrap();
    change(&mut h, c, "2", "Feedthrough");
    assert_eq!(kept(&h.doc()).len(), 1);
    raw(&mut h, "switchbranch", json!({"branch": "main"})).unwrap();
    change(&mut h, c, "3", "DIS");
    let main = h.doc();
    merged(&mut h);
    assert_eq!(kept(&h.doc()).len(), 2);
    raw(&mut h, "undomerge", json!({})).unwrap();
    assert!(h.doc() == main);
    // A version brought back brings its types.
    for at in ["2", "3"] {
        change(&mut h, c, at, "Feedthrough");
    }
    assert_eq!(kept(&h.doc()).len(), 1);
    raw(&mut h, "restore", json!({"checkpoint": "A"})).unwrap();
    assert_eq!(kept(&h.doc()).len(), 2);
    close_all(&mut h.s);
}

#[test]
fn a_pasted_strip_brings_no_second_record() {
    let d = TempDir::new("types-pasted");
    let (mut h, _, c) = project(&d, 0x7e5);
    change(&mut h, c, "2", "DIS");
    let before = h.doc();
    let page = h.first_page();
    let handles = h.rep_handles(page, c);
    assert!(!handles.is_empty());
    raw(&mut h, "copyclip", json!({"handles": handles})).unwrap();
    raw(&mut h, "pasteclip", json!({"at": [1000, 400]})).unwrap();
    let after = h.doc();
    assert!(after.items().len() > before.items().len(), "it was pasted");
    assert_eq!(after.styles(), before.styles());
    kept(&after);
    close_all(&mut h.s);
}

/// A copy edited in the project says so, and is not lost with its last terminal: no library can give it back.
#[test]
fn an_edited_type_is_told_from_its_library_and_kept() {
    let d = TempDir::new("types-edited");
    let (mut h, _, c) = project(&d, 0x7e6);
    change(&mut h, c, "2", "DIS");
    let (dis, as_taken) = of("DIS");
    let ours = StyleRecord { name: Some(StyleName::new("Ours").unwrap()), ..as_taken.clone() };
    assert_eq!(style_edited(&ours), Some(true));
    by_hand(&mut h, set(dis, Some(as_taken.clone()), Some(ours.clone())));
    change(&mut h, c, "2", "Feedthrough");
    assert_eq!(h.doc().terminal_type_record(dis), Some(&ours));
    by_hand(&mut h, set(dis, Some(ours), Some(as_taken)));
    change(&mut h, c, "2", "DIS");
    change(&mut h, c, "2", "Feedthrough");
    assert_eq!(h.doc().terminal_type_record(dis), None, "as its library has it, and not used");
    close_all(&mut h.s);
}

#[test]
fn every_type_has_a_record_with_every_word_its_library_says() {
    for t in TYPES.iter() {
        let r = record(t).unwrap_or_else(|| panic!("{} has no record", t.name));
        let StyleBody::TerminalType(body) = &r.body else { panic!("{r:?}") };
        assert_eq!(r.name.as_ref().map(ToString::to_string).as_deref(), Some(t.name));
        // A type of one level has no name for it in the library.
        let levels: Vec<String> = body.levels.iter().map(ToString::to_string).collect();
        assert!(levels == t.levels || (levels.is_empty() && t.levels == ["1"]), "{}: {levels:?}", t.name);
        assert_eq!((body.breaks, body.pe_level.map(u32::from)), (t.breaks, t.pe_level), "{}", t.name);
        assert_eq!(style_edited(&r), Some(false));
    }
}

/// A ready-made report that is changed says the library it came from; changed back, nothing of it is kept.
#[test]
fn a_changed_ready_made_report_says_where_it_came_from() {
    let mut h = H::new(0x7e7);
    h.run("report", json!({"report": WIRE_LIST.hex(), "name": "Our wires"})).unwrap();
    let ours = h.doc().reports()[&WIRE_LIST].clone();
    let origin = ours.origin.as_ref().unwrap();
    assert_eq!((origin.library, origin.key.as_str()), (h.doc().standard_layers().last().unwrap().0, "wire_list"));
    assert_eq!(report_edited(&ours), Some(true));
    // One made from it is the project's own.
    let v = h.run("report", json!({"copy": WIRE_LIST.hex(), "name": "Panel wires"})).unwrap();
    let own: ecad_model::ReportId = id(&v, "report");
    assert_eq!((h.doc().reports()[&own].origin.as_ref(), report_edited(&h.doc().reports()[&own])), (None, None));
    h.run("report", json!({"report": WIRE_LIST.hex(), "name": ready_made(WIRE_LIST).unwrap().name.as_str()})).unwrap();
    assert!(!h.doc().reports().contains_key(&WIRE_LIST));
}
