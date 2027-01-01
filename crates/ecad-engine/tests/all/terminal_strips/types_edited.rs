//! What a terminal type is comes from the project's copy: one edited in the project, one of the project's own and one of another library work
//! as the program's do, on the strip, the drawing, the plan, the jumper bars, the nets and the lists.

use ecad_electrical::reports::kept::ReportModels;
use ecad_electrical::terminal_strips::terminal_blocks::{self as tt, TYPES, type_ref};
use ecad_electrical::terminal_strips::type_records::record;
use ecad_model::objects::devices::TerminalTypeRef;
use ecad_model::objects::styles::{StyleBody, StyleName};
use ecad_model::{DeviceId, Document, LibraryId, Node, ObjectRef, Op, StyleCatalogue, StyleLayer, StyleRecord};
use serde_json::{Value, json};

use crate::common::{H, close_all, id, props_touched, reopen};
use crate::history::branches_and_versions::{TempDir, raw, saved, verify};

/// Six wires down the page, a strip of three x2 terminals, level 1 of each drawn, and a plain strip of three.
fn two_strips(h: &mut H) -> (DeviceId, DeviceId) {
    for i in 0..6 {
        let x = 1000.0 + 40.0 * f64::from(i);
        h.run("wire", json!({"points": [[x, 100], [x, 0]]})).unwrap();
    }
    let a = h.run("terminalblocks", json!({"type": "x2", "from": [980, 50], "to": [1100, 50]})).unwrap();
    let b = h.run("terminalblocks", json!({"from": [1110, 50], "to": [1230, 50]})).unwrap();
    (id(&a, "strip"), id(&b, "strip"))
}

/// The label of each terminal drawn on strip `c`, as the page shows it.
fn labels(doc: &Document, c: DeviceId) -> Vec<String> {
    let mut all: Vec<String> = doc.connection_points_of(c).filter_map(|(t, _)| tt::shown_label(doc, t)).collect();
    all.sort();
    all.dedup();
    all
}

/// Each position of strip `c` with the name of its type, the drawn ones.
fn typed(doc: &Document, c: DeviceId) -> Vec<(String, &'static str)> {
    tt::positions(doc, c).into_iter().map(|p| (p.label, p.ty.name)).collect()
}

/// What the terminal plan of strip `c` says each of its types is called on the BOM.
fn bought(doc: &Document, c: DeviceId) -> Vec<(String, usize, usize)> {
    let lists = ReportModels::build(doc);
    let strip = lists.sorted_strips().into_iter().find(|s| s.component == c).unwrap();
    strip.types.iter().map(|t| (t.description.clone(), t.drawn, t.spare)).collect()
}

fn edit(h: &mut H, params: Value) -> Value {
    h.run("terminaltype", params).unwrap()
}

fn refused(h: &mut H, params: Value) -> String {
    let before = h.doc();
    let why = h.run("terminaltype", params).unwrap_err();
    assert!(h.doc() == before, "a refusal changes nothing");
    why
}

#[test]
fn what_the_projects_copy_says_is_what_the_terminals_are() {
    let mut h = H::new(0x7e_2001);
    let (a, b) = two_strips(&mut h);
    let first = h.doc();
    assert_eq!(labels(&first, a), ["1.1", "2.1", "3.1"]);
    let r = edit(&mut h, json!({"type": "x2", "levels": ["A", "B"], "name": "Slim two-level", "short_name": "slim", "code": "SL"}));
    assert_eq!((r["code"].as_str(), r["strips"].as_u64()), (Some("sl"), Some(1)), "{r}");
    let doc = h.doc();
    assert_eq!(labels(&doc, a), ["1.A", "2.A", "3.A"]);
    assert_eq!(labels(&doc, b), labels(&first, b));
    assert_eq!(bought(&doc, a), [("Slim two-level".to_string(), 3, 0)]);
    h.checks_as_built("an edited type");
    // Its code counts it, and the one it had no longer does.
    h.run("strip", json!({"strip": a.hex(), "offer": "5SL"})).unwrap();
    assert_eq!(bought(&h.doc(), a), [("Slim two-level".to_string(), 3, 2)]);
    assert!(h.run("strip", json!({"strip": a.hex(), "offer": "5x2"})).unwrap_err().contains("SL"));
    // A bar names a level as the type does, and a name of the strip's own still comes first.
    h.run("jumperbar", json!({"strip": a.hex(), "positions": "1.A-3.A"})).unwrap();
    h.run("setprop", json!({"device": a.hex(), "key": "terminal_block.terminal_block2.levels", "value": "X,Y"})).unwrap();
    assert_eq!(labels(&h.doc(), a), ["1.X", "2.X", "3.X"]);
    for _ in 0..4 {
        h.cmdline("u");
    }
    assert!(h.doc() == first, "one undo each");
}

#[test]
fn a_type_of_the_projects_own_is_used_like_any_other() {
    let d = TempDir::new("types-own");
    let (mut h, path) = saved(&d, 0x7e_2002);
    let (a, b) = two_strips(&mut h);
    let of: String =
        edit(&mut h, json!({"type": "x2", "new": "Motor terminal", "code": "MOT", "levels": ["U", "V"]}))["type"].as_str().unwrap().into();
    assert!(h.doc().terminal_type_records().any(|(t, _)| t.to_string() == of), "one that nothing uses yet is kept");
    // Two terminals of a strip that has others with the same symbol.
    h.run("stripposition", json!({"strip": a.hex(), "edit": "type", "at": ["1", "3"], "type": "Motor terminal"})).unwrap();
    let doc = h.doc();
    assert_eq!(typed(&doc, a), [("1".into(), "Motor terminal"), ("2".into(), "Two-level terminal"), ("3".into(), "Motor terminal")]);
    assert_eq!(labels(&doc, a), ["1.U", "2.1", "3.U"]);
    // The offer, a spare, and that spare drawn.
    h.run("strip", json!({"strip": b.hex(), "offer": "3+2MOT"})).unwrap();
    assert_eq!(bought(&h.doc(), b), [("Feed-through terminal".to_string(), 3, 0), ("Motor terminal".to_string(), 0, 2)]);
    h.run("wire", json!({"points": [[1300, 100], [1300, 0]]})).unwrap();
    h.run("terminalblocks", json!({"strip": b.hex(), "type": "MOT", "level": "U", "from": [1290, 50], "to": [1310, 50]})).unwrap();
    assert_eq!(typed(&h.doc(), b).last(), Some(&("4".into(), "Motor terminal")));
    // A strip begun with it.
    h.run("wire", json!({"points": [[1400, 100], [1400, 0]]})).unwrap();
    let c: DeviceId = id(&h.run("terminalblocks", json!({"type": of, "from": [1390, 50], "to": [1410, 50]})).unwrap(), "strip");
    assert_eq!(typed(&h.doc(), c), [("1".into(), "Motor terminal")]);
    assert!(refused(&mut h, json!({"type": "MOT", "delete": true})).contains("Give its terminals another type first"));
    // The same in the file, read again.
    h.checks_as_built("a type of one's own");
    let doc = h.doc();
    close_all(&mut h.s);
    drop(h);
    verify(&path);
    let mut h = reopen(&path, 0x7e_2003);
    assert!(h.doc() == doc);
    assert_eq!(labels(&h.doc(), a), ["1.U", "2.1", "3.U"]);
    close_all(&mut h.s);
}

/// What joins the clamps of a terminal is its symbol, which an edit of the type's bridges changes with it.
#[test]
fn levels_joined_in_the_type_are_joined_on_the_drawing() {
    let mut h = H::new(0x7e_2004);
    let (a, _) = two_strips(&mut h);
    // Level 2 of terminal 1, on a wire of its own.
    h.run("wire", json!({"points": [[1500, 100], [1500, 0]]})).unwrap();
    h.run("terminalblocks", json!({"strip": a.hex(), "type": "x2", "level": "2", "position": "1", "from": [1490, 50], "to": [1510, 50]})).unwrap();
    let one_net = |doc: &Document| {
        let p = tt::positions(doc, a).remove(0);
        let nets: std::collections::BTreeSet<_> = p.levels.values().map(|l| doc.connectivity().net_of(&Node::ConnectionPoint(l[0]))).collect();
        nets.len() == 1
    };
    let apart = h.doc();
    assert!(!one_net(&apart));
    edit(&mut h, json!({"type": "x2", "bridged": [[2, 1]]}));
    let joined = h.doc();
    assert!(one_net(&joined));
    assert_eq!(typed(&joined, a).first(), Some(&("1".into(), "Two-level terminal")), "it is the same type still");
    h.checks_as_built("bridged");
    // A new one of it is drawn so as well, with the type it is.
    h.run("wire", json!({"points": [[1600, 100], [1600, 0]]})).unwrap();
    h.run("terminalblocks", json!({"strip": a.hex(), "type": "x2", "from": [1590, 50], "to": [1610, 50]})).unwrap();
    assert!(typed(&h.doc(), a).iter().all(|(_, name)| *name == "Two-level terminal"));
    edit(&mut h, json!({"type": "x2", "bridged": []}));
    assert!(!one_net(&h.doc()));
    assert!(refused(&mut h, json!({"type": "x2", "levels": ["1"]})).contains("that goes is drawn"));
    assert!(refused(&mut h, json!({"type": "x2", "levels": ["1", "2", "3", "4"]})).contains("the wires go by the symbol"));
    assert!(refused(&mut h, json!({"type": "x2", "code": "PE"})).contains("already"));
}

/// The record of a type as library 99 has it, drawn by the built-in symbol of a two-level terminal.
fn of_another_library() -> (TerminalTypeRef, StyleRecord) {
    let mut r = record(TYPES.iter().find(|t| t.offer == "x2").unwrap()).unwrap();
    r.name = Some(StyleName::new("Maker's two-level").unwrap());
    let StyleBody::TerminalType(t) = &mut r.body else { unreachable!() };
    t.levels = ["In", "Out"].into_iter().map(|l| ecad_model::naming::text::Text::new(l).unwrap()).collect();
    r.origin.as_mut().unwrap().library = LibraryId(99);
    (TerminalTypeRef::of(LibraryId(99), "slim"), r)
}

/// Its code is that of a type of the program, which keeps it.
#[test]
fn a_type_of_another_library_works_wholly() {
    let mut h = H::new(0x7e_2005);
    let (a, _) = two_strips(&mut h);
    let (t, r) = of_another_library();
    let op = Op::SetStyle { layer: StyleLayer::Project, catalogue: StyleCatalogue::TerminalType, id: t.style(), before: None, after: Some(r) };
    crate::styles::contracts::inject(&mut h, vec![op]);
    let doc = h.doc();
    let theirs = tt::by_type_ref(&doc, t).unwrap();
    assert_eq!((theirs.offer, tt::by_word(&doc, "x2").map(type_ref)), ("x2v2", Some(type_ref(&TYPES[2]))));
    raw(&mut h, "stripposition", json!({"strip": a.hex(), "edit": "type", "at": "2", "type": t.to_string()})).unwrap();
    assert_eq!(labels(&h.doc(), a), ["1.1", "2.In", "3.1"]);
    h.run("jumperbar", json!({"strip": a.hex(), "positions": "1.1-3.1"})).unwrap();
    h.run("strip", json!({"strip": a.hex(), "offer": "3x2+2x2v2"})).unwrap();
    assert_eq!(bought(&h.doc(), a), [("Two-level terminal".to_string(), 2, 1), ("Maker's two-level".to_string(), 1, 1)]);
    h.checks_as_built("a type of another library");
}

/// An edit of a type reaches the strips that use it, and no others.
#[test]
fn an_edit_of_a_type_reaches_the_strips_that_use_it_alone() {
    let mut h = H::new(0x7e_2006);
    let (a, b) = two_strips(&mut h);
    let before = h.doc();
    edit(&mut h, json!({"type": "x2", "levels": ["A", "B"]}));
    let (after, ops) = (h.doc(), h.p(|p| p.ledger.log().last().unwrap().ops.clone()));
    assert_eq!(ops.len(), 1, "one record, and nothing of the drawing");
    let reached = props_touched(&before, &after, &ops, &ops).expect("not every object");
    assert!(reached.contains(&ObjectRef::Device(a)) && !reached.contains(&ObjectRef::Device(b)), "{reached:?}");
    let drawn = |h: &mut H, c: DeviceId| {
        let page = h.first_page();
        h.rep_handles(page, c)
    };
    assert_eq!((drawn(&mut h, a).len(), drawn(&mut h, b).len()), (3, 3));
}

/// The sizes of wire that a type takes count where the part says none.
#[test]
fn a_wire_that_the_type_does_not_take_is_said() {
    let mut h = H::new(0x7e_2007);
    let (a, _) = two_strips(&mut h);
    // A strip more across the same wires, so that each joins two terminals.
    h.run("terminalblocks", json!({"from": [980, 20], "to": [1100, 20]})).unwrap();
    let wire = {
        let doc = h.doc();
        let first = tt::positions(&doc, a).remove(0);
        first.connection_points().find_map(|t| doc.ends_at(t).into_iter().next()).unwrap().0
    };
    h.run("setprop", json!({"wire": wire.hex(), "key": "size", "value": "16"})).unwrap();
    let said = |h: &mut H| {
        h.checks_as_built("sizes");
        h.cfg(|p| {
            let doc = p.ledger.document().clone();
            p.checks().sorted(&doc).iter().filter(|c| c.kind == ecad_electrical::checks::Kind::WireSizeNotTaken).count()
        })
    };
    assert_eq!(said(&mut h), 0);
    edit(&mut h, json!({"type": "x2", "wire_sizes": "0.14-4", "rated_current": 32, "rated_voltage": 800}));
    assert_eq!(said(&mut h), 1);
    h.run("strippart", json!({"strip": a.hex(), "item": "x2", "wire_sizes": "0.5-25"})).unwrap();
    assert_eq!(said(&mut h), 0, "the part says more");
    assert!(refused(&mut h, json!({"type": "x2", "rated_current": -1})).contains("more than 0"));
}
