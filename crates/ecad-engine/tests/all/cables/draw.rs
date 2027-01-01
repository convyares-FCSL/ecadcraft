//! The look of a cable and its cores: core labels (`cablecore`), the restyled fan, core labels at the
//! slash, reference ends (a `reference` representation of the cable holding one Point
//! item) and hover. Every `cablecore` check drives the JSON form, so it can run through the MCP
//! harness as well.
//!
//! Fixture H: two drawn components with connection points at x = 0 and x = 120,
//! y = 0, 5, 10, 15; four attached wires W1–W4 between them; the slash C1 from (58,-3) to (62,18),
//! with type `4/C #10`.
//!
//! Contract tests for the look of a cable and its cores. Reference ends use a
//! `reference` representation of the cable holding one Point item, built directly here (the
//! `cablecore` tests do not need the `addreference` command).
//!
//! - One-sided fans at either end (fixture H1 and its mirror H1′), both ends at references, a
//!   third reference that stops nothing.
//! - `cablecore` undo, redo, save and reopen, replay equal to the live state, also in fan view.
//! - Core labels at the slash for vertical and right-to-left wires; labels at the tail start
//!   on both sides of fixture H.
//! - The interactive and JSON forms record identical transactions for a table of inputs,
//!   including picks of a fan tail and of a traditional core label.
//! - A `cablecore` JSON contract table (valid, missing, invalid, wrong types, out of range);
//!   long and empty labels stored by another route; NaN, infinite and overflowing geometry; a
//!   20-core cable at a tight pitch, horizontal and vertical.
//! - The cable view behaviour (switching, nothing written, fan geometry) with cores and a reference
//!   end present.

use crate::common;
use common::{H, id};
use ecad_canvas::Input;
use ecad_canvas::Session;
use ecad_canvas::doc::{EntityKind, Handle, Lineweight};
use ecad_canvas::ext::MarkShape;
use ecad_canvas::geom::Vec2;
use ecad_electrical::cables::layout::{self, MarkerEnd, Role, Shape};
use ecad_engine::cables::draw;
use ecad_engine::cables::views::Settings;
use ecad_engine::cables::views::{self, FanOnPage};
use ecad_engine::pointer::hover::hover_lines;
use ecad_engine::pointer::marks::overlay_marks;
use ecad_engine::{Persistence, Project, ProjectHandle};
use ecad_model::Core;
use ecad_model::{
    CableId, Color, Form, Item, ItemId, ItemKind, Op, PageId, Primitive, Pt, Representation, RepresentationId, Style, Subject, Transaction, WireId,
};
use serde_json::{Value, json};
use std::path::PathBuf;

/// `wire` point to point (a wire runs between two connection points): a connection point at each
/// end that has none first ([`H::wire_pp`]).
fn wire_pp(h: &mut H, points: Value) -> Result<Value, String> {
    let p: Vec<(f64, f64)> = points.as_array().into_iter().flatten().filter_map(|q| Some((q[0].as_f64()?, q[1].as_f64()?))).collect();
    h.wire_pp(&p)
}

const SEED: u64 = 9_009;

struct Fx {
    h: H,
    page: PageId,
    c1: CableId,
    wires: [WireId; 4],
}

fn component(h: &mut H, page: PageId, line: &str, x: f64) {
    let before = h.lines_on(page);
    h.cmdline(line);
    let lines: Vec<Handle> = h.lines_on(page).into_iter().filter(|l| !before.contains(l)).collect();
    h.run("convertcomponent", json!({"handles": lines.iter().map(|l| l.hex()).collect::<Vec<_>>()})).unwrap();
    for y in [0.0, 5.0, 10.0, 15.0] {
        h.run("addconnectionpoint", json!({"handle": lines[0].hex(), "at": [x, y]})).unwrap();
    }
}

/// A core shows the number of its wire, past its label.
fn number_cores(h: &mut H) {
    h.run("setdefault", json!({"key": "wiring.number_cores", "value": "yes"})).unwrap();
}

/// Fixture H, or H1 (`right` false: no right-hand component, the wires end loose at x = 120).
fn fixture(right: bool) -> Fx {
    let mut h = H::new(SEED);
    h.s.viewport_px = (1280.0, 800.0);
    number_cores(&mut h);
    let page = h.first_page();
    component(&mut h, page, "line -10,-5 0,-5 0,20 -10,20 c", 0.0);
    if right {
        component(&mut h, page, "line 120,-5 130,-5 130,20 120,20 c", 120.0);
    }
    let mut wires = Vec::new();
    for (i, y) in [0.0, 5.0, 10.0, 15.0].into_iter().enumerate() {
        let w: WireId = id(&wire_pp(&mut h, json!([[0.0, y], [120.0, y]])).unwrap(), "wire");
        h.run("wirenumber", json!({"wire": w.hex(), "value": format!("W{}", i + 1)})).unwrap();
        wires.push(w);
    }
    let c1: CableId = id(&h.run("cableslash", json!({"from": [58, -3], "to": [62, 18], "tag": "C1"})).unwrap(), "cable");
    h.run("cableedit", json!({"cable": c1.hex(), "set": {"cable_type": "4/C #10"}})).unwrap();
    h.run("zoom", json!({"mode": "window", "p1": [-20, -30], "p2": [140, 50]})).unwrap();
    let wires = [wires[0], wires[1], wires[2], wires[3]];
    Fx { h, page, c1, wires }
}

fn core(h: &mut H, w: WireId, core: Value) -> Result<Value, String> {
    h.run("cablecore", json!({"wire": w.hex(), "core": core}))
}

fn cores(h: &mut H, k: CableId) -> Vec<Option<String>> {
    h.doc().cables()[&k].cores.iter().map(|m| m.label_str().map(str::to_string)).collect()
}

fn last_tx(h: &mut H) -> Transaction {
    h.p(|p| p.ledger.log().last().cloned().map(|t| Transaction { time_ms: None, ..t }).unwrap())
}

fn view(h: &mut H, k: CableId, v: &str) {
    h.run("cableview", json!({"cable": k.hex(), "view": v})).unwrap();
}

fn fan(h: &mut H, page: PageId, k: CableId) -> views::Fan {
    let doc = h.doc();
    let tol = h.p(|p| p.tolerance);
    match views::fan_on_page(&doc, page, k, tol) {
        FanOnPage::Drawn(f) => *f,
        other => panic!("not drawn: {other:?}"),
    }
}

fn of_role(f: &views::Fan, role: Role) -> Vec<&Shape> {
    f.parts.iter().filter(|p| p.role == role).map(|p| &p.shape).collect()
}

fn path(s: &Shape) -> Vec<Pt> {
    match s {
        Shape::Path { points, .. } => points.clone(),
        other => panic!("not a path: {other:?}"),
    }
}

fn near(a: Pt, b: Pt) -> bool {
    a.near(b, 1e-9)
}

fn same_segment(p: &[Pt], a: Pt, b: Pt) -> bool {
    matches!(p, [x, y] if (near(*x, a) && near(*y, b)) || (near(*x, b) && near(*y, a)))
}

fn click(h: &mut H, x: f64, y: f64) -> ecad_canvas::Result<()> {
    let at = Vec2::new(x, y);
    h.s.cursor = at;
    h.s.input(Input::Point(at))
}

fn prompt(h: &H) -> String {
    h.s.current_prompt().map(|p| p.display()).unwrap_or_default()
}

/// What a refused input said: its error, or the line the engine echoed for it.
fn said(h: &H, r: ecad_canvas::Result<()>) -> String {
    match r {
        Err(e) => e.to_string(),
        Ok(()) => last_echo(h),
    }
}

fn last_echo(h: &H) -> String {
    h.s.log.last().cloned().unwrap_or_default()
}

/// Add a reference end of `cable` at `at` on `page`: a Point item and a
/// `reference` representation holding it (one transaction).
fn reference_end(h: &mut H, page: PageId, cable: CableId, at: Pt, n: u128) -> (ItemId, RepresentationId) {
    // The first reference end of a cable on a page is placed with `addreference`; a second one
    // there (`addreference` refuses it; only a hand-edited file has one) is built with the ops.
    if let Ok(r) = h.run("addreference", json!({"cable": cable.hex(), "direction": "to", "at": [at.x, at.y]})) {
        h.check();
        return (id(&r, "item"), id(&r, "reference"));
    }
    let layer = h.p(|p| p.default_layer);
    let item = ItemId::from(0x0900_0000_0000_0000_0000_0000_0000_0000 + n);
    let rep = RepresentationId::from(0x0901_0000_0000_0000_0000_0000_0000_0000 + n);
    let style = Style { layer, color: Color::ByLayer, linetype: "ByLayer".parse().unwrap(), lineweight: -1 };
    let ops = vec![
        Op::AddItem { id: item, item: Item::new(page, style, ItemKind::Primitive(Primitive::Point { at })) },
        Op::LinkRepresentation {
            id: rep,
            rep: Representation {
                texts: Default::default(),
                description: None,
                subject: Subject::Cable(cable),
                page,
                form: Form::CableEnd { direction: ecad_model::objects::aid::ReferenceDirection::From, link: None },
                role: ecad_model::Role::Reference,
                items: vec![item],
                connection_points: Default::default(),
                locked: false,
                draws: Default::default(),
            },
        },
    ];
    let before = h.head();
    h.project.apply_ops(&mut h.s, "Cable reference", ops).unwrap();
    assert_eq!(h.head(), before + 1);
    h.check();
    (item, rep)
}

// --------------------------------------------------------------------------- cablecore

/// The JSON form records exactly the remove/add pair at the member's index, and
/// nothing else changes.
#[test]
fn json_core_label_is_one_transaction_of_one_modify_cable() {
    let mut f = fixture(true);
    let (before, head) = (f.h.doc(), f.h.head());
    let r = core(&mut f.h, f.wires[0], json!("1")).unwrap();
    assert_eq!(r, json!({"cable": f.c1.hex(), "wire": f.wires[0].hex(), "index": 0, "core": "1", "changed": true, "form": "one"}));
    assert_eq!(f.h.head(), head + 1);
    let t = last_tx(&mut f.h);
    assert_eq!(t.label, "Core label: -C01");
    let mut expect = before.clone();
    expect.edit_parts(|parts| {
        parts.cables.get_mut(&f.c1).unwrap().cores[0].label = ecad_model::CoreLabel::new("1").ok();
    });
    assert_eq!(t.ops, vec![Op::ModifyCable { id: f.c1, before: before.cables()[&f.c1].clone(), after: expect.cables()[&f.c1].clone() }]);
    let after = f.h.doc();
    assert_eq!(after, expect, "only the core changed");
    // The same value again: no transaction.
    let r = core(&mut f.h, f.wires[0], json!("1")).unwrap();
    assert_eq!(r["changed"], false);
    assert_eq!(f.h.head(), head + 1);
    f.h.check();
}

/// The interactive form records the same transaction as the JSON form.
#[test]
fn interactive_and_json_forms_record_identical_transactions() {
    let mut a = fixture(true);
    core(&mut a.h, a.wires[0], json!("1")).unwrap();
    let json_tx = last_tx(&mut a.h);
    let mut b = fixture(true);
    b.h.s.start("cablecore").unwrap();
    assert_eq!(prompt(&b.h), "Select a wire in a cable:");
    click(&mut b.h, 30.0, 0.0).unwrap();
    assert_eq!(prompt(&b.h), "Core number or colour for W1 <none>:");
    b.h.s.input(Input::Text("1".into())).unwrap();
    assert_eq!(last_echo(&b.h), "Wire W1 is now core 1 of cable -C01.");
    assert_eq!(prompt(&b.h), "Select a wire in a cable:", "back to step 1");
    b.h.s.input(Input::Enter).unwrap();
    assert!(b.h.s.running.is_none());
    assert_eq!(last_tx(&mut b.h).ops, json_tx.ops);
    assert_eq!(last_tx(&mut b.h).label, json_tx.label);
    b.h.check();
}

/// The prompts, the picked wire named, and picks that are not a member.
#[test]
fn a_interactive_prompts_and_refusals() {
    let mut f = fixture(true);
    f.h.s.start("cablecore").unwrap();
    click(&mut f.h, 30.0, 10.0).unwrap();
    assert_eq!(prompt(&f.h), "Core number or colour for W3 <none>:");
    f.h.s.input(Input::Text("3".into())).unwrap();
    assert_eq!(last_echo(&f.h), "Wire W3 is now core 3 of cable -C01.");
    // Empty space, the slash, a component.
    let r = click(&mut f.h, 60.0, 40.0);
    let e = said(&f.h, r);
    assert!(e.contains("Nothing there. Click a wire in a cable."), "{e}");
    let r = click(&mut f.h, 58.0 + 4.0 * 0.5 / 21.0, -2.5);
    let e = said(&f.h, r);
    assert!(e.contains("That is the cable; click one of its wires."), "{e}");
    let r = click(&mut f.h, -10.0, 2.0);
    let e = said(&f.h, r);
    assert!(e.contains("That is not a wire in a cable."), "{e}");
    // Enter with nothing typed changes nothing; `.` clears; `.` on an unset label writes nothing.
    click(&mut f.h, 30.0, 10.0).unwrap();
    assert_eq!(prompt(&f.h), "Core number or colour for W3 <3>:");
    let head = f.h.head();
    f.h.s.input(Input::Enter).unwrap();
    assert_eq!(last_echo(&f.h), "Core of W3 unchanged.");
    assert_eq!(f.h.head(), head);
    click(&mut f.h, 30.0, 10.0).unwrap();
    f.h.s.input(Input::Text(".".into())).unwrap();
    assert_eq!(last_echo(&f.h), "Core label of W3 cleared.");
    assert_eq!(f.h.head(), head + 1);
    click(&mut f.h, 30.0, 10.0).unwrap();
    f.h.s.input(Input::Text(".".into())).unwrap();
    assert_eq!(last_echo(&f.h), "W3 has no core label.");
    assert_eq!(f.h.head(), head + 1);
    // A refused label repeats the same wire's prompt.
    click(&mut f.h, 30.0, 10.0).unwrap();
    let r = f.h.s.input(Input::Text("x".repeat(33)));
    let e = said(&f.h, r);
    assert!(e.contains("A core label can be at most 32 characters."), "{e}");
    assert_eq!(prompt(&f.h), "Core number or colour for W3 <none>:");
    f.h.s.input(Input::Cancel).unwrap();
    assert!(f.h.s.running.is_none());
    f.h.check();
}

/// Undo and redo restore the label in one step; replay equals the live state.
#[test]
fn undo_redo_and_replay() {
    let mut f = fixture(true);
    let before = f.h.doc();
    core(&mut f.h, f.wires[0], json!("1")).unwrap();
    let head = f.h.head();
    f.h.run("u", Value::Null).unwrap();
    assert_eq!(cores(&mut f.h, f.c1)[0], None);
    assert_eq!(f.h.doc(), before, "one step back");
    assert_eq!(f.h.head(), head + 1, "the undo is one transaction");
    f.h.run("redo", Value::Null).unwrap();
    assert_eq!(cores(&mut f.h, f.c1)[0].as_deref(), Some("1"));
    f.h.check();
}

/// `null`, `""` and spaces clear with the same transaction; clearing an unset label writes nothing;
/// labels are trimmed.
#[test]
fn every_clear_is_the_same_transaction() {
    let mut txs = Vec::new();
    for clear in [json!(null), json!(""), json!("   ")] {
        let mut f = fixture(true);
        core(&mut f.h, f.wires[1], json!("  2 ")).unwrap();
        assert_eq!(cores(&mut f.h, f.c1)[1].as_deref(), Some("2"), "trimmed");
        let head = f.h.head();
        let r = core(&mut f.h, f.wires[1], clear.clone()).unwrap();
        assert_eq!(r["core"], Value::Null);
        assert_eq!(f.h.head(), head + 1);
        txs.push(last_tx(&mut f.h).ops);
        let r = core(&mut f.h, f.wires[1], clear).unwrap();
        assert_eq!((r["changed"].as_bool(), f.h.head()), (Some(false), head + 1));
    }
    assert!(txs.windows(2).all(|w| w[0] == w[1]));
}

/// For `cablecore`, hostile input never panics and is refused with nothing written.
#[test]
fn hostile_core_input_is_refused() {
    let mut f = fixture(true);
    let head = f.h.head();
    let refused = |h: &mut H, params: Value, words: &str| {
        let e = h.run("cablecore", params.clone()).unwrap_err();
        assert!(e.contains(words), "{params}: {e}");
    };
    let w = f.wires[0].hex();
    refused(&mut f.h, json!({"wire": w, "core": "x".repeat(33)}), "A core label can be at most 32 characters.");
    refused(&mut f.h, json!({"wire": w, "core": "a\nb"}), "A core label cannot contain control characters.");
    refused(&mut f.h, json!({"wire": w, "core": 7}), "`core` must be text, or null");
    refused(&mut f.h, json!({"wire": w}), "`core` must be a string, or null to clear it");
    refused(&mut f.h, json!({"core": "1"}), "`wire` (wire number or hex id) is required");
    refused(&mut f.h, json!({"wire": "zz", "core": "1"}), "No wire is numbered zz.");
    refused(&mut f.h, json!({"wire": "000000000000000000000000000000ab", "core": "1"}), "No such wire.");
    refused(&mut f.h, json!({"cable": f.c1.hex(), "cores": ["1"]}), "`cores` must list one label (or null) per member: cable -C01 has 4 members");
    refused(&mut f.h, json!({"cable": f.c1.hex(), "cores": "1"}), "`cores` must be a list of texts");
    refused(&mut f.h, json!({"cable": f.c1.hex(), "cores": ["1", "2", "a\tb", "4"]}), "Core 3: A core label cannot");
    assert_eq!(f.h.head(), head, "nothing written");
    // 32 characters (counted in characters, not bytes) are accepted.
    let long = "é".repeat(32);
    assert_eq!(core(&mut f.h, f.wires[0], json!(long)).unwrap()["core"], json!(long));
    // A wire in no cable.
    let loose: WireId = id(&wire_pp(&mut f.h, json!([[0, 60], [50, 60]])).unwrap(), "wire");
    f.h.run("wirenumber", json!({"wire": loose.hex(), "value": "W9"})).unwrap();
    refused(&mut f.h, json!({"wire": loose.hex(), "core": "1"}), "Wire W9 is not in a cable.");
    f.h.check();
}

/// The batch form records one transaction with a pair per changed member, in member order.
#[test]
fn batch_cores_are_one_transaction_in_member_order() {
    let mut f = fixture(true);
    core(&mut f.h, f.wires[2], json!("3")).unwrap();
    let head = f.h.head();
    let r = f.h.run("cablecore", json!({"cable": f.c1.hex(), "cores": ["1", "2", null, "4"]})).unwrap();
    assert_eq!(r, json!({"cable": f.c1.hex(), "cores": ["1", "2", null, "4"], "changed": true, "form": "all"}));
    assert_eq!(f.h.head(), head + 1);
    let t = last_tx(&mut f.h);
    assert_eq!(t.label, "Core labels: -C01");
    // One ModifyCable whose cores keep their order and places; only the labels change.
    let [Op::ModifyCable { id, before, after }] = t.ops.as_slice() else { panic!("{:?}", t.ops) };
    assert_eq!(*id, f.c1);
    let places = |c: &ecad_model::Cable| c.cores.iter().map(|m| m.position).collect::<Vec<_>>();
    assert_eq!(places(before), places(after), "member order and places are kept");
    let labels: Vec<Option<&str>> = after.cores.iter().map(|m| m.label_str()).collect();
    assert_eq!(labels, vec![Some("1"), Some("2"), None, Some("4")]);
    assert_eq!(cores(&mut f.h, f.c1), vec![Some("1".into()), Some("2".into()), None, Some("4".into())]);
    let r = f.h.run("cablecore", json!({"cable": f.c1.hex(), "cores": ["1", "2", null, "4"]})).unwrap();
    assert_eq!((r["changed"].as_bool(), f.h.head()), (Some(false), head + 1));
    f.h.check();
}

/// Duplicate labels are accepted with a note.
#[test]
fn duplicates_are_allowed_with_a_note() {
    let mut f = fixture(true);
    core(&mut f.h, f.wires[0], json!("1")).unwrap();
    let r = core(&mut f.h, f.wires[1], json!("1")).unwrap();
    assert_eq!(r["duplicates"], json!([f.wires[0].hex()]));
    f.h.s.start("cablecore").unwrap();
    click(&mut f.h, 30.0, 10.0).unwrap();
    f.h.s.input(Input::Text("1".into())).unwrap();
    let log = f.h.s.log.clone();
    assert!(log.iter().any(|l| l == "Note: core 1 is also used by W1, W2 in this cable."), "{log:?}");
}

// --------------------------------------------------------------------------- drawing

/// Core labels just past the slash crossings in traditional view, none for a member without a
/// label.
#[test]
fn traditional_core_labels_at_the_slash() {
    let mut f = fixture(true);
    f.h.run("cablecore", json!({"cable": f.c1.hex(), "cores": ["1", "2", null, "4"]})).unwrap();
    let texts: Vec<(Pt, String)> =
        f.h.pv(|p, pg| pg.entities_of(p, f.page))
            .iter()
            .filter(|e| e.common.layer == views::LAYER)
            .filter_map(|e| match &e.kind {
                EntityKind::Text(t) => Some((Pt::new(t.insert.x, t.insert.y), t.value.clone())),
                _ => None,
            })
            .collect();
    assert_eq!(texts.len(), 5, "core labels 1, 2 and 4, and the tag with its type: {texts:?}");
    // The slash (58,-3)–(62,18) crosses y = 0, 5, 15 at these x.
    for (y, label) in [(0.0, "1"), (5.0, "2"), (15.0, "4")] {
        let x = 58.0 + 4.0 * (y + 3.0) / 21.0;
        let want = Pt::new(x + 0.5 * hh(), y + 0.3 * hh());
        assert!(texts.iter().any(|(at, v)| v == label && at.near(want, 1e-9)), "{label} at {want:?} in {texts:?}");
    }
    f.h.check();
}

/// The fan of H with cores 1 to 4: spines, bends and tails in place, the trunk joining the middle of
/// each spine through the centred label box, the labels at the tail start, and the lineweights.
#[test]
fn fan_is_the_worked_example() {
    let mut f = fixture(true);
    f.h.run("cablecore", json!({"cable": f.c1.hex(), "cores": ["1", "2", "3", "4"]})).unwrap();
    view(&mut f.h, f.c1, "fan");
    let fan = fan(&mut f.h, f.page, f.c1);
    let spines: Vec<Vec<Pt>> = of_role(&fan, Role::Spine).into_iter().map(path).collect();
    assert_eq!(spines.len(), 2);
    // The join at the middle (y = 7.5): each core bends away from it; the spine spans the bends.
    assert!(spines.iter().any(|s| same_segment(s, Pt::new(22.5, 2.5), Pt::new(22.5, 12.5))), "{spines:?}");
    assert!(spines.iter().any(|s| same_segment(s, Pt::new(97.5, 2.5), Pt::new(97.5, 12.5))), "{spines:?}");
    let bends: Vec<(Pt, f64)> = of_role(&fan, Role::Bend)
        .into_iter()
        .map(|s| match s {
            Shape::Arc { center, radius, .. } => (*center, *radius),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(bends.len(), 8);
    // Each tail in two pieces, round its core's label.
    let tails: Vec<Vec<Pt>> = of_role(&fan, Role::Tail).into_iter().map(path).collect();
    assert_eq!(tails.len(), 16);
    let reaches = |from: Pt, to: Pt| [from, to].iter().all(|p| tails.iter().flatten().any(|q| near(*p, *q)));
    for y in [0.0, 5.0, 10.0, 15.0] {
        let cy = if y < 7.5 { y + 2.5 } else { y - 2.5 };
        for cx in [20.0, 100.0] {
            assert!(bends.iter().any(|(c, r)| near(*c, Pt::new(cx, cy)) && *r == 2.5), "bend at {cx},{y}");
        }
        assert!(reaches(Pt::new(20.0, y), Pt::new(0.0, y)), "left tail {y}");
        assert!(reaches(Pt::new(100.0, y), Pt::new(120.0, y)), "right tail {y}");
    }
    // The trunk runs along y = 7.5 between the junctions, clipped by the box centred at (60,7.5).
    let trunk: Vec<Vec<Pt>> = of_role(&fan, Role::Trunk).into_iter().map(path).collect();
    assert_eq!(trunk.len(), 2, "{trunk:?}");
    assert!(trunk.iter().flatten().all(|p| (p.y - 7.5).abs() < 1e-9));
    let xs: Vec<f64> = trunk.iter().flatten().map(|p| p.x).collect();
    assert!(xs.iter().any(|x| (x - 22.5).abs() < 1e-9) && xs.iter().any(|x| (x - 97.5).abs() < 1e-9));
    let frame = path(of_role(&fan, Role::LabelBox)[0]);
    let centre = Pt::new(frame.iter().map(|p| p.x).sum::<f64>() / 4.0, frame.iter().map(|p| p.y).sum::<f64>() / 4.0);
    assert!(near(centre, Pt::new(60.0, 7.5)), "{centre:?}");
    let lines: Vec<String> = of_role(&fan, Role::BoxText)
        .into_iter()
        .map(|s| match s {
            Shape::Text { value, .. } => value.clone(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(lines, ["-C01", "4/C #10"]);
    // On the left, `1` stands on its core, its room ending at x = 19, and `W1` further left.
    let text = |role: Role, value: &str| -> Pt {
        fan.parts
            .iter()
            .find_map(|p| match &p.shape {
                Shape::Text { at, value: v, .. } if p.role == role && v == value => Some(*at),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{value}"))
    };
    let one = fan
        .parts
        .iter()
        .filter(|p| p.role == Role::CoreLabel)
        .filter_map(|p| match &p.shape {
            Shape::Text { at, value, .. } if value == "1" && at.x < 60.0 => Some(*at),
            _ => None,
        })
        .next()
        .unwrap();
    let widest = ["1", "2", "3", "4"].map(draw::font_width).into_iter().fold(0.0, f64::max) * hh();
    let middle = Pt::new(one.x + draw::font_width("1") * hh() / 2.0, one.y + hh() / 2.0);
    assert!(near(middle, Pt::new(19.0 - widest / 2.0, 0.0)), "{one:?}");
    let _ = text(Role::WireNumber, "W1");
    // Drawn on the reserved layer, trunk and spines thick, bends, tails and frame thin.
    let ents = f.h.pv(|p, pg| pg.entities_of(p, f.page));
    let on_layer: Vec<_> = ents.iter().filter(|e| e.common.layer == views::LAYER).collect();
    assert_eq!(on_layer.len(), fan.parts.len());
    let thick = on_layer.iter().filter(|e| e.common.lineweight == Lineweight::Mm100(70)).count();
    let thin = on_layer.iter().filter(|e| e.common.lineweight == Lineweight::Mm100(25)).count();
    assert_eq!(thick, 2 + 2, "two trunk pieces and two spines");
    assert_eq!(thin, 8 + 16 + 1, "bends, tails and the box frame");
    f.h.check();
}

/// One end stops at a reference end; erasing it fans that end again; undo brings
/// it back.
#[test]
fn one_sided_fan_stops_at_the_reference_end() {
    let mut f = fixture(false);
    view(&mut f.h, f.c1, "fan");
    let (point, rep) = reference_end(&mut f.h, f.page, f.c1, Pt::new(125.0, 21.25), 1);
    let fan = fan(&mut f.h, f.page, f.c1);
    assert_eq!(fan.markers.get(&rep), Some(&MarkerEnd::B), "the r₁ side (x = 120)");
    assert_eq!(of_role(&fan, Role::Spine).len(), 1, "only the left end fans");
    let tails: Vec<Vec<Pt>> = of_role(&fan, Role::Tail).into_iter().map(path).collect();
    assert_eq!(tails.len(), 4);
    assert!(tails.iter().all(|t| t.iter().all(|p| p.x <= 20.0 + 1e-9)), "{tails:?}");
    // The trunk runs from J₀ (the middle of the left spine) to the attach point M = (123.75, 22.5),
    // in axis-aligned steps.
    let trunk: Vec<Pt> = of_role(&fan, Role::Trunk).into_iter().flat_map(path).collect();
    assert!(trunk.iter().any(|p| near(*p, Pt::new(22.5, 7.5))), "{trunk:?}");
    assert!(trunk.iter().any(|p| near(*p, Pt::new(125.0 - 0.5 * hh(), 21.25 + 0.5 * hh()))), "{trunk:?}");
    for piece in of_role(&fan, Role::Trunk).into_iter().map(path) {
        assert!(piece.windows(2).all(|w| (w[0].x - w[1].x).abs() < 1e-9 || (w[0].y - w[1].y).abs() < 1e-9));
    }
    // The flag points right, away from the cable.
    let flag = path(of_role(&fan, Role::Flag)[0]);
    assert!(flag.iter().any(|p| p.x > 125.0 + (draw::font_width(layout::REFERENCE_PLACEHOLDER) * hh()) + 0.5 * hh() + 1e-9));
    // No loose-end squares at x = 120.
    let uid = f.h.p(|p| p.pages[&f.page].uid).unwrap();
    let squares: Vec<Vec2> = f.h.p(|p| overlay_marks(p, uid)).into_iter().filter(|m| m.shape == MarkShape::Square).map(|m| m.at).collect();
    assert!(squares.iter().all(|q| (q.x - 120.0).abs() > 1e-6), "{squares:?}");
    // Hover of the reference point.
    let h_point = f.h.handle_of(f.page, point);
    let lines = f.h.p(|p| hover_lines(p, uid, h_point)).unwrap();
    // A reference end hovers with the cable reference lens (one source of hover text).
    assert_eq!(lines.first().map(|l| l.text.as_str()), Some("Cable reference  ?"), "{lines:?}");
    // ERASE the reference point: both ends fan again; `u` brings it back.
    f.h.run("erase", json!({"handles": [h_point.hex()]})).unwrap();
    assert!(!f.h.doc().representations().contains_key(&rep));
    assert_eq!(of_role(&fan_again(&mut f), Role::Spine).len(), 2);
    f.h.run("u", Value::Null).unwrap();
    assert!(f.h.doc().representations().contains_key(&rep));
    assert_eq!(of_role(&fan_again(&mut f), Role::Spine).len(), 1);
    f.h.check();
}

fn fan_again(f: &mut Fx) -> views::Fan {
    let (page, k) = (f.page, f.c1);
    fan(&mut f.h, page, k)
}

/// Both ends at reference ends: a straight trunk between the attach points, no spines, bends or
/// tails.
#[test]
fn both_ends_at_reference_ends() {
    let mut f = fixture(false);
    view(&mut f.h, f.c1, "fan");
    reference_end(&mut f.h, f.page, f.c1, Pt::new(125.0, 21.25), 1);
    reference_end(&mut f.h, f.page, f.c1, Pt::new(-30.0, 21.25), 2);
    let fan = fan(&mut f.h, f.page, f.c1);
    assert!(of_role(&fan, Role::Spine).is_empty() && of_role(&fan, Role::Tail).is_empty());
    assert!(of_role(&fan, Role::Bend).is_empty());
    let trunk: Vec<Pt> = of_role(&fan, Role::Trunk).into_iter().flat_map(path).collect();
    // Each flag points away from the wires: the right one reaches right, the left one (wires to its
    // right) reaches left, so both flat sides, where the trunk attaches, face the cable, h/2 from
    // their points.
    assert!(trunk.iter().any(|p| near(*p, Pt::new(125.0 - 0.5 * hh(), 21.25 + 0.5 * hh()))), "{trunk:?}");
    assert!(trunk.iter().any(|p| near(*p, Pt::new(-30.0 + 0.5 * hh(), 21.25 + 0.5 * hh()))), "{trunk:?}");
    assert_eq!(of_role(&fan, Role::Flag).len(), 2);
    f.h.check();
}

/// Switching views with cores and a reference end present changes nothing in the project.
#[test]
fn switching_stays_presentation_only() {
    let mut f = fixture(false);
    f.h.run("cablecore", json!({"cable": f.c1.hex(), "cores": ["1", "2", "3", "4"]})).unwrap();
    reference_end(&mut f.h, f.page, f.c1, Pt::new(125.0, 21.25), 1);
    let (doc, head, nets) = (f.h.doc(), f.h.head(), ecad_model::connectivity::derive::nets(&f.h.doc()));
    let unsaved = f.h.p(|p| p.unsaved_transactions());
    for _ in 0..10 {
        f.h.run("cableview", json!({"cable": f.c1.hex()})).unwrap();
        f.h.check();
    }
    assert_eq!((f.h.doc(), f.h.head()), (doc, head));
    assert_eq!(ecad_model::connectivity::derive::nets(&f.h.doc()), nets);
    assert_eq!(f.h.p(|p| p.unsaved_transactions()), unsaved);
}

/// Hover names cores, type and reference ends; the debugger trail labels a
/// member with its core.
#[test]
fn hover_and_trail_show_cores() {
    let mut f = fixture(true);
    core(&mut f.h, f.wires[2], json!("3")).unwrap();
    let uid = f.h.p(|p| p.pages[&f.page].uid).unwrap();
    let route = f.h.route_handle(f.page, f.wires[2]);
    let lines = f.h.p(|p| hover_lines(p, uid, route)).unwrap();
    assert!(lines.iter().any(|l| l == "In cable -C01, core 3"), "{lines:?}");
    let slash = f.h.doc().representations().values().find(|r| r.subject == Subject::Cable(f.c1)).unwrap().items[0];
    let h_slash = f.h.handle_of(f.page, slash);
    let lines = f.h.p(|p| hover_lines(p, uid, h_slash)).unwrap();
    for want in ["Cable type: 4/C #10", "  W3  core 3", "  W1"] {
        assert!(lines.iter().any(|l| l == want), "{want} in {lines:?}");
    }
    // A tail in fan view.
    view(&mut f.h, f.c1, "fan");
    let tail = f.h.p(|p| {
        let map = &p.pages[&f.page].map;
        map.fan_handles().find(|h| map.core_of(*h) == Some(f.wires[2])).unwrap()
    });
    let lines = f.h.p(|p| hover_lines(p, uid, tail)).unwrap();
    assert_eq!(lines.get(1).map(|l| l.text.as_str()), Some("Core: 3 (W3)"), "{lines:?}");
    let doc = f.h.doc();
    assert_eq!(ecad_engine::dev::objects::object_label(&doc, ecad_engine::dev::debug::ObjectId::Wire(f.wires[2])), "W3 · core 3");
    let snap = f.h.run("ecadinspect", json!({})).unwrap();
    assert!(snap.to_string().contains("\"label\":\"3\""), "ecadinspect shows the core");
}

/// Computed drawing cannot be edited; the reference point can be moved.
#[test]
fn edits_of_computed_parts_are_refused() {
    let mut f = fixture(true);
    core(&mut f.h, f.wires[0], json!("1")).unwrap();
    // A traditional core label.
    let label = f.h.p(|p| p.pages[&f.page].map.fan_handles().next().unwrap());
    let head = f.h.head();
    let e = f.h.run("erase", json!({"handles": [label.hex()]})).unwrap_err();
    assert!(e.contains(views::DRAWN_REFUSED), "{e}");
    // A tail and the label box in fan view.
    view(&mut f.h, f.c1, "fan");
    let tail = f.h.p(|p| {
        let map = &p.pages[&f.page].map;
        map.fan_handles().find(|h| map.core_of(*h).is_some()).unwrap()
    });
    let e = f.h.run("erase", json!({"handles": [tail.hex()]})).unwrap_err();
    assert!(e.contains(views::FAN_REFUSED), "{e}");
    assert_eq!(f.h.head(), head);
    f.h.check();
}

// --------------------------------------------------------------------------- hostile geometry

/// A 20-core cable fans with 20 bends and tails per end; long tags are drawn
/// shortened; non-finite reference points and routes never panic.
#[test]
fn hostile_geometry_never_panics() {
    let mut h = H::new(SEED + 1);
    number_cores(&mut h);
    let page = h.first_page();
    let mut wires = Vec::new();
    for i in 0..20 {
        let y = f64::from(i) * 5.0;
        wires.push(id::<WireId>(&wire_pp(&mut h, json!([[0.0, y], [120.0, y]])).unwrap(), "wire"));
    }
    h.run("wirenumber", json!({"wire": wires[0].hex(), "value": "x".repeat(24)})).unwrap();
    let k: CableId = id(&h.run("cableslash", json!({"from": [60, -3], "to": [60, 100]})).unwrap(), "cable");
    let cores: Vec<String> = (1..=20).map(|i| i.to_string()).collect();
    h.run("cablecore", json!({"cable": k.hex(), "cores": cores})).unwrap();
    view(&mut h, k, "fan");
    let f = fan(&mut h, page, k);
    assert_eq!((of_role(&f, Role::Bend).len(), of_role(&f, Role::Tail).len()), (40, 80), "each tail in two pieces, round its label");
    // A wire number is at most 24 characters: the longest is shown whole.
    let long = "x".repeat(24);
    assert!(f.parts.iter().any(|p| matches!(&p.shape, Shape::Text { value, .. } if *value == long)));
    // Spines lie beyond every tail.
    for s in of_role(&f, Role::Spine).into_iter().map(path) {
        let x = s[0].x;
        assert!(of_role(&f, Role::Tail).into_iter().map(path).all(|t| t.iter().all(|p| (p.x - x).abs() > 1e-9)));
    }
    h.check();
    // A reference point that is not finite, and a route near ±1e12: no panic.
    let mut doc = h.doc();
    let layer = h.p(|p| p.default_layer);
    let style = Style { layer, color: Color::ByLayer, linetype: "ByLayer".parse().unwrap(), lineweight: -1 };
    let item = ItemId::from(77);
    doc.edit_parts(|parts| {
        parts.items.insert(item, Item::new(page, style, ItemKind::Primitive(Primitive::Point { at: Pt::new(f64::NAN, 0.0) })));
    });
    doc.edit_parts(|parts| {
        parts.representations.insert(
            RepresentationId::from(78),
            Representation {
                texts: Default::default(),
                description: None,
                subject: Subject::Cable(k),
                page,
                form: Form::CableEnd { direction: ecad_model::objects::aid::ReferenceDirection::From, link: None },
                role: ecad_model::Role::Reference,
                items: vec![item],
                connection_points: Default::default(),
                locked: false,
                draws: Default::default(),
            },
        );
    });
    let d = layout::cable_on_page(&doc, page, k, true, 1e-6, &draw::font_width, &ecad_engine::styles::draw::LOOK);
    assert!(d.is_fan());
    let (route, _) = crate::common::wire_line(&doc, wires[3], page).unwrap();
    doc.edit_parts(|parts| {
        parts.items.get_mut(&route).unwrap().kind = ItemKind::Primitive(Primitive::Line { a: Pt::new(-1e12, 15.0), b: Pt::new(f64::INFINITY, 15.0) });
    });
    let d = layout::cable_on_page(&doc, page, k, true, 1e-6, &draw::font_width, &ecad_engine::styles::draw::LOOK);
    assert!(!d.is_fan(), "drawn traditional when a value is not finite");
    // Two wires ending at the same point (pitch 0).
    let mut doc = h.doc();
    let (r1, _) = crate::common::wire_line(&doc, wires[1], page).unwrap();
    doc.edit_parts(|parts| {
        parts.items.get_mut(&r1).unwrap().kind = ItemKind::Primitive(Primitive::Line { a: Pt::new(0.0, 0.0), b: Pt::new(120.0, 0.0) });
    });
    let _ = layout::cable_on_page(&doc, page, k, true, 1e-6, &draw::font_width, &ecad_engine::styles::draw::LOOK);
}

// --------------------------------------------------------------------------- selections with core labels

/// A labelled cable of three loose lines (no wires; its cores sit on the lines), its handles
/// (lines, slash, core labels) and the labels'.
fn loose_labelled_cable(h: &mut H) -> (PageId, CableId, Vec<Handle>, Vec<Handle>) {
    let page = h.first_page();
    for y in [0.0, 5.0, 10.0] {
        h.run("wire", json!({"points": [[0.0, y], [60.0, y]]})).unwrap();
    }
    let k: CableId = id(&h.run("cableslash", json!({"from": [28, -3], "to": [32, 13]})).unwrap(), "cable");
    h.run("cablecore", json!({"cable": k.hex(), "cores": ["1", "2", "3"]})).unwrap();
    let (all, labels) = h.p(|p| {
        let map = &p.pages[&page].map;
        let labels: Vec<Handle> = map.fan_handles().collect();
        (map.handles().collect::<Vec<_>>(), labels)
    });
    assert_eq!(labels.len(), 4, "three core labels at the slash, and its tag");
    (page, k, all, labels)
}

/// A selection holding a labelled cable's core labels and its wires and slash moves,
/// copies or erases the wires and slash; the labels are left out and drawn again. Labels alone
/// are still refused.
#[test]
fn selections_with_core_labels_edit_the_rest() {
    for (cmd, extra) in [("move", json!({"delta": [0, 40]})), ("copy", json!({"delta": [0, 40]})), ("erase", json!({}))] {
        let mut h = H::new(SEED + 2);
        let (page, k, all, _) = loose_labelled_cable(&mut h);
        let head = h.head();
        let mut params = extra.clone();
        params["handles"] = json!(all.iter().map(|x| x.hex()).collect::<Vec<_>>());
        h.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
        assert_eq!(h.head(), head + 1, "{cmd}: one transaction");
        h.check();
        let doc = h.doc();
        let texts =
            h.pv(|p, pg| pg.entities_of(p, page)).iter().filter(|e| e.common.layer == views::LAYER && matches!(e.kind, EntityKind::Text(_))).count();
        match cmd {
            "move" => {
                assert_eq!(texts, 4, "{cmd}: labels and tag drawn again at the moved slash");
                assert!(doc.items().values().all(|i| !matches!(i.kind, ItemKind::Primitive(Primitive::Text { .. }))));
            }
            "copy" => assert_eq!(texts, 4, "{cmd}: the copy is no cable; its labels and tag are not copied as text"),
            _ => {
                assert!(slash_items(&doc, page, k).is_empty(), "{cmd}: the slash is gone");
                assert_eq!(texts, 0, "{cmd}: no slash, no labels");
            }
        }
        // Labels alone: refused, nothing written.
        let mut h = H::new(SEED + 2);
        let (_, _, _, labels_only) = loose_labelled_cable(&mut h);
        let head = h.head();
        let mut params = extra;
        params["handles"] = json!(labels_only.iter().map(|x| x.hex()).collect::<Vec<_>>());
        let e = h.run(cmd, params).unwrap_err();
        assert!(e.contains(views::DRAWN_REFUSED), "{cmd}: {e}");
        assert_eq!(h.head(), head);
    }
}

fn slash_items(doc: &ecad_model::Document, page: PageId, k: CableId) -> Vec<ItemId> {
    ecad_electrical::cables::slash::slashes_of(doc, page, k).into_iter().map(|(i, _, _)| i).collect()
}

// --------------------------------------------------------------------------- the fan's join

fn join_of(f: &views::Fan, left: bool) -> Pt {
    // The junction: the trunk point on that end's spine line (x = 22.5 left, 97.5 right).
    let x = if left { 22.5 } else { 97.5 };
    of_role(f, Role::Trunk).into_iter().flat_map(path).find(|p| (p.x - x).abs() < 1e-9).unwrap_or_else(|| panic!("no junction at x = {x}"))
}

/// The trunk joins the middle of each spine by default; `cablefan` moves one end's join along its
/// spine (a point snapped and clamped onto the spine, a fraction from 0 to 1, or null for the
/// middle), as one transaction of existing ops; undo, redo and replay work; hostile values are
/// refused. JSON-form contract, ready for the MCP harness.
#[test]
fn cablefan_moves_the_join_along_the_spine() {
    let mut f = fixture(true);
    view(&mut f.h, f.c1, "fan");
    let k = f.c1.hex();
    assert!(near(join_of(&fan(&mut f.h, f.page, f.c1), true), Pt::new(22.5, 7.5)), "the middle by default");
    let (head, before) = (f.h.head(), f.h.doc());
    // A point snapped onto the spine: (30, 11) -> (22.5, 11) on the left end.
    let r = f.h.run("cablefan", json!({"cable": k, "at": [30, 11]})).unwrap();
    assert_eq!(r, json!({"cable": k, "end": "A", "at": [22.5, 11.0], "changed": true}));
    assert_eq!(f.h.head(), head + 1);
    let t = last_tx(&mut f.h);
    assert_eq!(t.label, "Cable join: -C01");
    assert!(matches!(t.ops.as_slice(), [Op::AddItem { .. }, Op::LinkRepresentation { .. }]), "{:?}", t.ops);
    let fan1 = fan(&mut f.h, f.page, f.c1);
    assert!(near(join_of(&fan1, true), Pt::new(22.5, 11.0)));
    assert!(near(join_of(&fan1, false), Pt::new(97.5, 7.5)), "the other end stays in the middle");
    f.h.check();
    // Clamped to the cores' range: far above -> the top core's level (y = 15).
    let r = f.h.run("cablefan", json!({"cable": k, "end": "A", "at": [22.5, 400]})).unwrap();
    assert_eq!(r["at"], json!([22.5, 15.0]));
    assert!(matches!(last_tx(&mut f.h).ops.as_slice(), [Op::ModifyItem { .. }]), "moving it is one ModifyItem");
    // A fraction, on the other end; the same value again changes nothing.
    let r = f.h.run("cablefan", json!({"cable": k, "end": "B", "at": 0.0})).unwrap();
    assert_eq!(r["changed"], true);
    let h1 = f.h.head();
    let r = f.h.run("cablefan", json!({"cable": k, "end": "B", "at": 0.0})).unwrap();
    assert_eq!((r["changed"].as_bool(), f.h.head()), (Some(false), h1));
    // The stored joins are not drawn; the page is consistent; undo and redo; null resets.
    let anchors = f.h.doc().representations().values().filter(|r| r.role == ecad_model::Role::FanAnchor).count();
    assert_eq!(anchors, 2);
    f.h.check();
    f.h.run("u", Value::Null).unwrap();
    f.h.run("redo", Value::Null).unwrap();
    f.h.check();
    f.h.run("cablefan", json!({"cable": k, "end": "A", "at": null})).unwrap();
    f.h.run("cablefan", json!({"cable": k, "end": "B", "at": null})).unwrap();
    assert!(near(join_of(&fan(&mut f.h, f.page, f.c1), true), Pt::new(22.5, 7.5)));
    assert_eq!(f.h.doc().representations().len(), before.representations().len(), "both joins removed");
    // Works whatever the view (programmatic calls ignore views).
    view(&mut f.h, f.c1, "traditional");
    f.h.run("cablefan", json!({"cable": k, "end": "A", "at": 1.0})).unwrap();
    f.h.check();
    // Hostile input: nothing written.
    let head = f.h.head();
    let cases = [
        (json!({"cable": k, "at": [1e300, 0]}), "Point out of range."),
        (json!({"cable": k, "at": 1.5, "end": "A"}), "`at` as a fraction must be from 0 to 1"),
        (json!({"cable": k, "at": 0.5}), "is required unless `at` is a point"),
        (json!({"cable": k, "at": "x"}), "`at` must be a point"),
        (json!({"cable": k, "end": "C", "at": 0.5}), "`end` must be"),
        (json!({"cable": "zz", "at": 0.5}), "No cable \"zz\""),
        (json!({"cable": "000000000000000000000000000000ab", "end": "A", "at": 0.5}), "No such cable."),
    ];
    for (params, words) in cases {
        let e = f.h.run("cablefan", params.clone()).unwrap_err();
        assert!(e.contains(words), "{params}: {e}");
    }
    assert_eq!(f.h.head(), head);
}

/// The interactive form commits the same transaction as the JSON form; an end that stops at a
/// reference has no spine.
#[test]
fn cablefan_interactive_equals_json_and_reference_ends_have_no_spine() {
    let mut a = fixture(true);
    view(&mut a.h, a.c1, "fan");
    a.h.run("cablefan", json!({"cable": a.c1.hex(), "end": "A", "at": [22.5, 11.0]})).unwrap();
    let json_ops = last_tx(&mut a.h).ops;
    let mut b = fixture(true);
    view(&mut b.h, b.c1, "fan");
    b.h.s.start("cablefan").unwrap();
    assert_eq!(prompt(&b.h), "Select a cable shown as a fan, near the end to change:");
    click(&mut b.h, 22.5, 4.0).unwrap();
    assert_eq!(prompt(&b.h), "Specify where the cable joins or [Middle]:");
    click(&mut b.h, 30.0, 11.0).unwrap();
    assert_eq!(last_echo(&b.h), "Cable -C01 now joins end A at 22.5, 11.");
    assert!(b.h.s.running.is_none());
    let ops = last_tx(&mut b.h).ops;
    // Same ops apart from the fresh IDs of the new item and representation.
    let strip = |ops: &[Op]| -> Vec<Op> {
        ops.iter()
            .map(|o| match o.clone() {
                Op::AddItem { item, .. } => Op::AddItem { id: ItemId::from(1), item },
                Op::LinkRepresentation { mut rep, .. } => {
                    rep.items = vec![ItemId::from(1)];
                    Op::LinkRepresentation { id: RepresentationId::from(2), rep }
                }
                other => other,
            })
            .collect()
    };
    assert_eq!(strip(&ops), strip(&json_ops));
    // A one-sided fan: the end at the reference has no spine.
    let mut c = fixture(false);
    view(&mut c.h, c.c1, "fan");
    reference_end(&mut c.h, c.page, c.c1, Pt::new(125.0, 21.25), 1);
    let e = c.h.run("cablefan", json!({"cable": c.c1.hex(), "end": "B", "at": 0.5})).unwrap_err();
    assert!(e.contains("End B of cable -C01 stops at a reference; it has no spine."), "{e}");
    c.h.run("cablefan", json!({"cable": c.c1.hex(), "end": "A", "at": 1.0})).unwrap();
    c.h.check();
}

/// The cable look's text height in a project with the built-in styles (the `CableText` text
/// style's).
fn hh() -> f64 {
    ecad_electrical::cables::words::label_height(&ecad_model::Document::default(), &ecad_engine::styles::draw::LOOK)
}

const SEED_CORES: u64 = 0x0009_7e57;

// ------------------------------------------------------------------------------------- helpers

struct Tmp(PathBuf);

impl Tmp {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("ecad-009-tester-{name}-{}", ecad_store::disk::unique()));
        std::fs::create_dir_all(&p).unwrap();
        Tmp(p)
    }
    fn path(&self, name: &str) -> String {
        self.0.join(name).display().to_string()
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct FxCores {
    h: H,
    page: PageId,
    c1: CableId,
    wires: Vec<WireId>,
}

/// A drawn component at `x` with connection points at y = 0, 5, 10, 15.
fn component_cores(h: &mut H, page: PageId, line: &str, x: f64) {
    let before = h.lines_on(page);
    h.cmdline(line);
    let lines: Vec<_> = h.lines_on(page).into_iter().filter(|l| !before.contains(l)).collect();
    h.run("convertcomponent", json!({"handles": lines.iter().map(|l| l.hex()).collect::<Vec<_>>()})).unwrap();
    for y in [0.0, 5.0, 10.0, 15.0] {
        h.run("addconnectionpoint", json!({"handle": lines[0].hex(), "at": [x, y]})).unwrap();
    }
}

/// Fixture H on `h`; `left` / `right`: draw the component on that side (H1 has no
/// right component, H1′ no left one).
fn fixture_on(h: H, left: bool, right: bool) -> FxCores {
    fixture_of(h, left, right, 120.0)
}

/// [`fixture_on`] with wires `long` mm long.
fn fixture_of(mut h: H, left: bool, right: bool, long: f64) -> FxCores {
    h.s.viewport_px = (1280.0, 800.0);
    number_cores(&mut h);
    let page = h.first_page();
    if left {
        component_cores(&mut h, page, "line -10,-5 0,-5 0,20 -10,20 c", 0.0);
    }
    if right {
        let far = long + 10.0;
        component_cores(&mut h, page, &format!("line {long},-5 {far},-5 {far},20 {long},20 c"), long);
    }
    let mut wires = Vec::new();
    for (i, y) in [0.0, 5.0, 10.0, 15.0].into_iter().enumerate() {
        let w: WireId = id(&wire_pp(&mut h, json!([[0.0, y], [long, y]])).unwrap(), "wire");
        h.run("wirenumber", json!({"wire": w.hex(), "value": format!("W{}", i + 1)})).unwrap();
        wires.push(w);
    }
    let c1: CableId = id(&h.run("cableslash", json!({"from": [long / 2.0 - 2.0, -3], "to": [long / 2.0 + 2.0, 18], "tag": "C1"})).unwrap(), "cable");
    h.run("cableedit", json!({"cable": c1.hex(), "set": {"cable_type": "4/C #10"}})).unwrap();
    h.run("zoom", json!({"mode": "window", "p1": [-30, -30], "p2": [140, 50]})).unwrap();
    FxCores { h, page, c1, wires }
}

fn fixture_cores(left: bool, right: bool) -> FxCores {
    fixture_on(H::new(SEED_CORES), left, right)
}

fn drawing(h: &mut H, page: PageId, k: CableId, fan: bool) -> layout::CableDrawing {
    let doc = h.doc();
    let tol = h.p(|p| p.tolerance);
    layout::cable_on_page(&doc, page, k, fan, tol, &draw::font_width, &ecad_engine::styles::draw::LOOK)
}

fn of_role_cores(f: &layout::CableDrawing, role: Role) -> Vec<&layout::Part> {
    f.parts.iter().filter(|p| p.role == role).collect()
}

fn text_of(p: &layout::Part) -> (Pt, f64, String) {
    match &p.shape {
        Shape::Text { at, rotation, value } => (*at, *rotation, value.clone()),
        other => panic!("not a text: {other:?}"),
    }
}

fn all_finite(d: &layout::CableDrawing) -> bool {
    d.parts.iter().all(|p| match &p.shape {
        Shape::Path { points, .. } => points.iter().all(|q| q.is_finite()),
        Shape::Arc { center, radius, start, end } => center.is_finite() && radius.is_finite() && start.is_finite() && end.is_finite(),
        Shape::Text { at, rotation, .. } => at.is_finite() && rotation.is_finite(),
    })
}

fn style(h: &mut H) -> Style {
    let layer = h.p(|p| p.default_layer);
    Style { layer, color: Color::ByLayer, linetype: "ByLayer".parse().unwrap(), lineweight: -1 }
}

/// A reference end of `cable` at `at` (one Point item in a `reference` representation), one
/// transaction.
fn reference_end_cores(h: &mut H, page: PageId, cable: CableId, at: Pt, n: u128) -> (ItemId, RepresentationId) {
    // The first reference end of a cable on a page is placed with `addreference`; a second one
    // there (`addreference` refuses it; only a hand-edited file has one) is built with the ops.
    if let Ok(r) = h.run("addreference", json!({"cable": cable.hex(), "direction": "to", "at": [at.x, at.y]})) {
        h.check();
        return (id(&r, "item"), id(&r, "reference"));
    }
    let item = ItemId::from(0x0977_0000_0000_0000_0000_0000_0000_0000 + n);
    let rep = RepresentationId::from(0x0978_0000_0000_0000_0000_0000_0000_0000 + n);
    let style = style(h);
    let ops = vec![
        Op::AddItem { id: item, item: Item::new(page, style, ItemKind::Primitive(Primitive::Point { at })) },
        Op::LinkRepresentation {
            id: rep,
            rep: Representation {
                texts: Default::default(),
                description: None,
                subject: Subject::Cable(cable),
                page,
                form: Form::CableEnd { direction: ecad_model::objects::aid::ReferenceDirection::From, link: None },
                role: ecad_model::Role::Reference,
                items: vec![item],
                connection_points: Default::default(),
                locked: false,
                draws: Default::default(),
            },
        },
    ];
    let before = h.head();
    h.project.apply_ops(&mut h.s, "Cable reference", ops).unwrap();
    assert_eq!(h.head(), before + 1);
    h.check();
    (item, rep)
}

/// Store `core` on member `index` of `cable` with one ModifyCable, bypassing `cablecore`'s
/// validation.
fn store_core_raw(h: &mut H, cable: CableId, index: usize, core: Option<&str>) {
    let before = h.doc().cables()[&cable].clone();
    let mut after = before.clone();
    let m = &mut after.cores[index];
    *m = Core { id: m.id, position: m.position, ..Core::unplaced(core.and_then(|c| ecad_model::CoreLabel::new(c).ok())) };
    let ops: Vec<Op> = Op::modify_cable(cable, &before, after).into_iter().collect();
    if ops.is_empty() {
        return;
    }
    h.project.apply_ops(&mut h.s, "Core label", ops).unwrap();
    h.check();
}

/// The squares (loose ends) of the overlay on `page`.
fn squares(h: &mut H, page: PageId) -> Vec<Vec2> {
    let uid = h.p(|p| p.pages[&page].uid).unwrap();
    h.p(|p| overlay_marks(p, uid)).into_iter().filter(|m| m.shape == ecad_canvas::ext::MarkShape::Square).map(|m| m.at).collect()
}

/// Texts on the reserved layer on `page`: (insert, rotation, value).
fn layer_texts(h: &mut H, page: PageId) -> Vec<(Pt, f64, String)> {
    h.pv(|p, pg| pg.entities_of(p, page))
        .iter()
        .filter(|e| e.common.layer == views::LAYER)
        .filter_map(|e| match &e.kind {
            EntityKind::Text(t) => Some((Pt::new(t.insert.x, t.insert.y), t.rotation, t.value.clone())),
            _ => None,
        })
        .collect()
}

// --------------------------------------------------------------------------- JSON table

/// `cablecore` JSON form contract: one row per input. `Ok(core)` rows write one transaction storing
/// `core` at member 0; `Err(words)` rows write nothing.
#[test]
fn cablecore_json_contract_table() {
    struct Row {
        name: &'static str,
        params: fn(&FxCores) -> Value,
        want: Result<Option<&'static str>, &'static str>,
    }
    let rows = [
        Row { name: "string", params: |f| json!({"wire": f.wires[0].hex(), "core": "1"}), want: Ok(Some("1")) },
        Row {
            name: "colour with spaces inside, trimmed outside",
            params: |f| json!({"wire": f.wires[0].hex(), "core": "  gn/ye 1 "}),
            want: Ok(Some("gn/ye 1")),
        },
        Row {
            name: "32 scalar values",
            params: |f| json!({"wire": f.wires[0].hex(), "core": "ü".repeat(32)}),
            want: Ok(Some("üüüüüüüüüüüüüüüüüüüüüüüüüüüüüüüü")),
        },
        Row { name: "upper-case hex id", params: |f| json!({"wire": f.wires[0].hex().to_uppercase(), "core": "1"}), want: Ok(Some("1")) },
        Row {
            name: "33 characters",
            params: |f| json!({"wire": f.wires[0].hex(), "core": "x".repeat(33)}),
            want: Err("A core label can be at most 32 characters."),
        },
        Row {
            name: "1000 characters",
            params: |f| json!({"wire": f.wires[0].hex(), "core": "x".repeat(1000)}),
            want: Err("A core label can be at most 32 characters."),
        },
        Row { name: "carriage return", params: |f| json!({"wire": f.wires[0].hex(), "core": "1\r"}), want: Ok(Some("1")) },
        Row {
            name: "tab inside",
            params: |f| json!({"wire": f.wires[0].hex(), "core": "1\t2"}),
            want: Err("A core label cannot contain control characters."),
        },
        Row {
            name: "NUL inside",
            params: |f| json!({"wire": f.wires[0].hex(), "core": "1\u{0}2"}),
            want: Err("A core label cannot contain control characters."),
        },
        Row { name: "core a number", params: |f| json!({"wire": f.wires[0].hex(), "core": 7}), want: Err("`core` must be text, or null") },
        Row { name: "core a bool", params: |f| json!({"wire": f.wires[0].hex(), "core": true}), want: Err("`core` must be text, or null") },
        Row { name: "core an array", params: |f| json!({"wire": f.wires[0].hex(), "core": ["1"]}), want: Err("`core` must be text, or null") },
        Row { name: "core an object", params: |f| json!({"wire": f.wires[0].hex(), "core": {"v": "1"}}), want: Err("`core` must be text, or null") },
        Row { name: "core missing", params: |f| json!({"wire": f.wires[0].hex()}), want: Err("`core` must be a string, or null to clear it") },
        Row { name: "empty object", params: |_| json!({}), want: Err("`wire` (wire number or hex id) is required") },
        Row { name: "null params", params: |_| Value::Null, want: Err("`wire` (wire number or hex id) is required") },
        Row {
            name: "conductor a number",
            params: |_| json!({"wire": 12, "core": "1"}),
            want: Err("`wire` must be a wire number or a hex id, or null"),
        },
        Row { name: "conductor not hex", params: |_| json!({"wire": "zz", "core": "1"}), want: Err("No wire is numbered zz.") },
        Row { name: "conductor overflows 128 bits", params: |_| json!({"wire": "f".repeat(40), "core": "1"}), want: Err("No wire is numbered ffff") },
        Row { name: "a cable id as conductor", params: |f| json!({"wire": f.c1.hex(), "core": "1"}), want: Err("No such wire.") },
        Row {
            name: "batch, cores too short",
            params: |f| json!({"cable": f.c1.hex(), "cores": []}),
            want: Err("`cores` must list one label (or null) per member: cable -C01 has 4 members"),
        },
        Row {
            name: "batch, cores too long (out of range core 5)",
            params: |f| json!({"cable": f.c1.hex(), "cores": ["1", "2", "3", "4", "5"]}),
            want: Err("`cores` must list one label (or null) per member: cable -C01 has 4 members"),
        },
        Row {
            name: "batch, cores an object",
            params: |f| json!({"cable": f.c1.hex(), "cores": {"0": "1"}}),
            want: Err("`cores` must be a list of texts, or null"),
        },
        Row {
            name: "batch, cores null",
            params: |f| json!({"cable": f.c1.hex(), "cores": null}),
            want: Err("`wire` (wire number or hex id) is required"),
        },
        Row {
            name: "batch, an entry a number",
            params: |f| json!({"cable": f.c1.hex(), "cores": ["1", 2, "3", "4"]}),
            want: Err("`cores` must be a list of texts, or null"),
        },
        Row {
            name: "batch, an entry too long",
            params: |f| json!({"cable": f.c1.hex(), "cores": ["1", "2", "3", "y".repeat(33)]}),
            want: Err("Core 4: A core label can be at most 32 characters."),
        },
        Row { name: "batch, cable missing", params: |_| json!({"cores": ["1", "2", "3", "4"]}), want: Err("`cable` (tag or hex id) is required") },
        Row {
            name: "batch, no such cable",
            params: |f| json!({"cable": f.wires[0].hex(), "cores": ["1", "2", "3", "4"]}),
            want: Err("No such cable."),
        },
    ];
    let mut failures = Vec::new();
    for row in &rows {
        let mut f = fixture_cores(true, true);
        let (head, doc) = (f.h.head(), f.h.doc());
        let params = (row.params)(&f);
        let r = f.h.run("cablecore", params.clone());
        match (&row.want, r) {
            (Ok(core), Ok(v)) => {
                if f.h.head() != head + 1 || cores(&mut f.h, f.c1)[0].as_deref() != *core {
                    failures.push(format!("{}: {params} gave {v}, cores {:?}", row.name, cores(&mut f.h, f.c1)));
                }
            }
            (Err(words), Err(e)) => {
                if !e.contains(words) || f.h.head() != head || f.h.doc() != doc {
                    failures.push(format!("{}: {params} refused with {e:?}, want {words:?}, nothing written", row.name));
                }
            }
            (want, got) => failures.push(format!("{}: {params}: want {want:?}, got {got:?}", row.name)),
        }
        f.h.check();
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A core label survives save and reopen, also with a reference end and in fan view after the
/// reopen; the reopened log and document equal the saved ones and replay equals the live state.
#[test]
fn save_and_reopen_keep_core_labels_and_replay_matches() {
    let work = Tmp::new("reopen");
    let settings = Tmp::new("reopen-settings");
    ecad_engine::install();
    let mut s = Session::empty();
    let handle = Project::create_with(&mut s, "Cores", SEED_CORES, Persistence::File).unwrap();
    let mut f = fixture_on(H { s, project: handle, trail: Vec::new() }, true, false);
    f.h.run("cablecore", json!({"cable": f.c1.hex(), "cores": ["1", "BK", "grün/gelb", null]})).unwrap();
    f.h.run("cablecore", json!({"wire": f.wires[3].hex(), "core": "PE"})).unwrap();
    let (_, rep) = reference_end_cores(&mut f.h, f.page, f.c1, Pt::new(125.0, 21.25), 1);
    let path = work.path("cores.ecadproj");
    f.h.run("saveas", json!({"path": path})).unwrap();
    assert!(!f.h.p(|p| p.unsaved()));
    let (doc, log) = (f.h.doc(), f.h.p(|p| p.ledger.full_log().unwrap()));
    while !f.h.s.docs.is_empty() {
        f.h.s.execute("close", &json!({"index": 0})).unwrap();
    }
    let mut s = Session::empty();
    let (handle, summary) = ProjectHandle::open_file_in(&mut s, &path, 3, Settings::at(&settings.0)).unwrap();
    assert!(!summary.contains("could not"), "{summary}");
    let mut h = H { s, project: handle, trail: Vec::new() };
    assert_eq!(h.doc(), doc, "document unchanged by save and reopen");
    assert_eq!(h.p(|p| p.ledger.full_log().unwrap()), log, "log unchanged by save and reopen");
    assert_eq!(cores(&mut h, f.c1), vec![Some("1".into()), Some("BK".into()), Some("grün/gelb".into()), Some("PE".into())]);
    assert!(h.p(|p| p.ledger.replay_matches().unwrap()));
    h.check();
    // The labels are drawn at once (traditional, at the slash) and in fan view after a switch.
    let texts: Vec<String> = layer_texts(&mut h, f.page).into_iter().map(|t| t.2).collect();
    for want in ["1", "BK", "grün/gelb", "PE"] {
        assert!(texts.iter().any(|t| t == want), "{want} in {texts:?}");
    }
    view(&mut h, f.c1, "fan");
    let d = fan(&mut h, f.page, f.c1);
    assert_eq!(d.markers.get(&rep), Some(&MarkerEnd::B));
    let labels: Vec<String> = of_role_cores(&d, Role::CoreLabel).into_iter().map(|p| text_of(p).2).collect();
    assert_eq!(labels.len(), 4, "{labels:?}");
    // Undo after the reopen takes back the last real edit (the reference end), then the PE label.
    h.run("u", Value::Null).unwrap();
    assert!(!h.doc().representations().contains_key(&rep));
    h.run("u", Value::Null).unwrap();
    assert_eq!(cores(&mut h, f.c1)[3], None);
    h.run("redo", Value::Null).unwrap();
    assert_eq!(cores(&mut h, f.c1)[3].as_deref(), Some("PE"));
    h.check();
}

/// Undo and redo of a core label in fan view change the drawn tail label in the same step,
/// and the projection equals a fresh one each time (`check`).
#[test]
fn undo_redo_in_fan_view_redraws_the_label() {
    let mut f = fixture_cores(true, true);
    view(&mut f.h, f.c1, "fan");
    let labels = |h: &mut H| -> Vec<String> {
        let mut v: Vec<String> = layer_texts(h, f.page).into_iter().map(|t| t.2).filter(|t| t == "7").collect();
        v.sort();
        v
    };
    assert!(labels(&mut f.h).is_empty());
    f.h.run("cablecore", json!({"wire": f.wires[2].hex(), "core": "7"})).unwrap();
    assert_eq!(labels(&mut f.h).len(), 2, "one label at each fanned end");
    let head = f.h.head();
    f.h.run("u", Value::Null).unwrap();
    assert_eq!(f.h.head(), head + 1, "undo is one transaction");
    assert!(labels(&mut f.h).is_empty());
    f.h.run("redo", Value::Null).unwrap();
    assert_eq!(labels(&mut f.h).len(), 2);
    assert!(f.h.p(|p| p.ledger.replay_matches().unwrap()));
    f.h.check();
}

// --------------------------------------------------------------------------- interactive and JSON forms

/// For each typed input, the interactive form records exactly the JSON form's transaction (ops and
/// label), whether the wire is picked by its route, by its fan tail or by its traditional core
/// label.
#[test]
fn interactive_equals_json_for_a_table_of_inputs() {
    // (typed text, the JSON `core`, the wire's label before)
    let cases: [(&str, Value, Option<&str>); 6] = [
        ("1", json!("1"), None),
        ("  BK  ", json!("  BK  "), None),
        ("grün/gelb", json!("grün/gelb"), None),
        (&"z".repeat(32), json!("z".repeat(32)), None),
        ("2", json!("2"), Some("1")),
        (".", Value::Null, Some("1")),
    ];
    // How the wire (W3, y = 10) is picked: (name, fan view, point on the canvas).
    let picks: [(&str, bool, (f64, f64)); 3] =
        [("route", false, (30.0, 10.0)), ("fan tail", true, (10.0, 10.0)), ("traditional core label", false, (0.0, 0.0))];
    for (typed, value, before) in &cases {
        for (how, fan_view, at) in picks {
            if how == "traditional core label" && before.is_none() {
                continue; // no label to pick
            }
            let setup = |f: &mut FxCores| {
                if let Some(b) = before {
                    f.h.run("cablecore", json!({"wire": f.wires[2].hex(), "core": b})).unwrap();
                }
                if fan_view {
                    view(&mut f.h, f.c1, "fan");
                }
            };
            let mut a = fixture_cores(true, true);
            setup(&mut a);
            a.h.run("cablecore", json!({"wire": a.wires[2].hex(), "core": value})).unwrap();
            let json_tx = last_tx(&mut a.h);
            let mut b = fixture_cores(true, true);
            setup(&mut b);
            let at = if how == "traditional core label" {
                // The label's own insertion point, just past the slash crossing on W3.
                layer_texts(&mut b.h, b.page).into_iter().find(|t| Some(t.2.as_str()) == *before).unwrap().0
            } else {
                Pt::new(at.0, at.1)
            };
            let head = b.h.head();
            b.h.s.start("cablecore").unwrap();
            click(&mut b.h, at.x + 0.2, at.y + 0.2).unwrap();
            assert_eq!(prompt(&b.h), format!("Core number or colour for W3 <{}>:", before.unwrap_or("none")), "{how}, {typed:?}");
            b.h.s.input(Input::Text((*typed).to_string())).unwrap();
            b.h.s.input(Input::Enter).unwrap();
            assert!(b.h.s.running.is_none());
            assert_eq!(b.h.head(), head + 1, "{how}, {typed:?}: one transaction");
            let tx = last_tx(&mut b.h);
            assert_eq!((&tx.ops, &tx.label), (&json_tx.ops, &json_tx.label), "{how}, {typed:?}");
            assert_eq!(b.h.doc(), a.h.doc(), "{how}, {typed:?}");
            b.h.check();
        }
    }
}

/// Typed through the command line exactly like a user: the bare command starts the interactive
/// form; Esc at the text prompt writes nothing.
#[test]
fn cablecore_typed_at_the_command_line() {
    let mut f = fixture_cores(true, true);
    let head = f.h.head();
    f.h.s.cmdline("cablecore").unwrap();
    assert_eq!(prompt(&f.h), "Select a wire in a cable:");
    f.h.s.cmdline("30,5").unwrap();
    assert_eq!(prompt(&f.h), "Core number or colour for W2 <none>:");
    f.h.s.input(Input::Cancel).unwrap();
    assert!(f.h.s.running.is_none());
    assert_eq!(f.h.head(), head, "Esc writes nothing");
    // A typed point that is not finite or far out of range at the pick prompt: refused, no panic.
    f.h.s.cmdline("cablecore").unwrap();
    for typed in ["1e400,0", "-1e400,5", "nan,nan", "1e300,1e300"] {
        let _ = f.h.s.cmdline(typed);
        assert_eq!(f.h.head(), head, "{typed}");
    }
    let _ = f.h.s.input(Input::Cancel);
    assert!(f.h.s.running.is_none());
    f.h.check();
}

// --------------------------------------------------------------------------- label placement

/// Both ends of H, every core: the core label centred on its core, its room (as wide as the widest label) starting `g`
/// past the tail start S, then the wire number 0.3h over the core, reading left to right away from S on both sides.
#[test]
fn fan_labels_stand_on_their_cores_and_wire_numbers_past_them_on_both_sides() {
    let mut f = fixture_cores(true, true);
    f.h.run("cablecore", json!({"cable": f.c1.hex(), "cores": ["1", "2", "3", "4"]})).unwrap();
    view(&mut f.h, f.c1, "fan");
    let d = fan(&mut f.h, f.page, f.c1);
    let (g, lift) = (layout::LABEL_GAP, 0.3 * hh());
    let wide = ["1", "2", "3", "4"].map(draw::font_width).into_iter().fold(0.0, f64::max) * hh();
    let numbers = g + wide + layout::label_spacing(hh());
    for (i, y) in [0.0, 5.0, 10.0, 15.0].into_iter().enumerate() {
        let (core, wire) = (format!("{}", i + 1), format!("W{}", i + 1));
        let (wc, ww) = ((draw::font_width(&core) * hh()), (draw::font_width(&wire) * hh()));
        let find = |role: Role, value: &str, left: bool| -> Pt {
            of_role_cores(&d, role)
                .into_iter()
                .map(text_of)
                .find(|(at, rot, v)| v == value && (at.x < 60.0) == left && *rot == 0.0)
                .unwrap_or_else(|| panic!("{value} on the {} side", if left { "left" } else { "right" }))
                .0
        };
        // Left: S = (20, y).
        assert!(near(find(Role::CoreLabel, &core, true), Pt::new(20.0 - g - (wide + wc) / 2.0, y - hh() / 2.0)), "left core {core}");
        assert!(near(find(Role::WireNumber, &wire, true), Pt::new(20.0 - numbers - ww, y + lift)), "left {wire}");
        // Right: S = (100, y).
        assert!(near(find(Role::CoreLabel, &core, false), Pt::new(100.0 + g + (wide - wc) / 2.0, y - hh() / 2.0)), "right core {core}");
        assert!(near(find(Role::WireNumber, &wire, false), Pt::new(100.0 + numbers, y + lift)), "right {wire}");
        // Labels sit on their own wire's tail, never on the spine side of the tail start.
        let tail_end_x = |left: bool| if left { 0.0 } else { 120.0 };
        for left in [true, false] {
            let at = find(Role::WireNumber, &wire, left);
            assert!((at.x - tail_end_x(left)).abs() <= 20.0, "{wire} within its tail");
        }
    }
    f.h.check();
}

/// A vertical wire's label reads bottom to top (w = +y), a right-to-left wire's label reads left to
/// right (w turned to +x); both just past the crossing.
#[test]
fn traditional_labels_on_vertical_and_reversed_wires() {
    let mut h = H::new(SEED_CORES + 1);
    let page = h.first_page();
    let mut wires = Vec::new();
    // Two vertical wires drawn top to bottom, two horizontal wires drawn right to left.
    for pts in [[[0.0, 40.0], [0.0, 0.0]], [[5.0, 40.0], [5.0, 0.0]]] {
        wires.push(id::<WireId>(&wire_pp(&mut h, json!(pts)).unwrap(), "wire"));
    }
    let v: CableId = id(&h.run("cableslash", json!({"from": [-3, 20], "to": [8, 20]})).unwrap(), "cable");
    h.run("cablecore", json!({"cable": v.hex(), "cores": ["A", "B"]})).unwrap();
    for pts in [[[100.0, 0.0], [50.0, 0.0]], [[100.0, 5.0], [50.0, 5.0]]] {
        wires.push(id::<WireId>(&wire_pp(&mut h, json!(pts)).unwrap(), "wire"));
    }
    let r: CableId = id(&h.run("cableslash", json!({"from": [75, -3], "to": [75, 8]})).unwrap(), "cable");
    h.run("cablecore", json!({"cable": r.hex(), "cores": ["C", "D"]})).unwrap();
    let hh = hh();
    let texts = layer_texts(&mut h, page);
    let want = [
        ("A", Pt::new(0.0 - 0.3 * hh, 20.0 + 0.5 * hh), std::f64::consts::FRAC_PI_2),
        ("B", Pt::new(5.0 - 0.3 * hh, 20.0 + 0.5 * hh), std::f64::consts::FRAC_PI_2),
        ("C", Pt::new(75.0 + 0.5 * hh, 0.0 + 0.3 * hh), 0.0),
        ("D", Pt::new(75.0 + 0.5 * hh, 5.0 + 0.3 * hh), 0.0),
    ];
    for (value, at, rot) in want {
        assert!(
            texts.iter().any(|(p, r, v)| v == value && p.near(at, 1e-6) && (r - rot).abs() < 1e-9),
            "{value} at {at:?} rotated {rot} in {texts:?}"
        );
    }
    h.check();
}

// --------------------------------------------------------------------------- one-sided fans

/// Mirror fixture H1′: the component on the right, the wires loose at x = 0, the
/// reference end on the left: the left end stops at the reference (flag pointing left), the right
/// end fans; no loose-end squares at x = 0; the attached ends keep their marks.
#[test]
fn mirror_one_sided_fan_stops_on_the_left() {
    let mut f = fixture_cores(false, true);
    view(&mut f.h, f.c1, "fan");
    let (point, rep) = reference_end_cores(&mut f.h, f.page, f.c1, Pt::new(-20.0, 21.25), 1);
    let d = fan(&mut f.h, f.page, f.c1);
    assert_eq!(d.markers.get(&rep), Some(&MarkerEnd::A), "the r₀ side (x = 0)");
    let spines: Vec<Vec<Pt>> = of_role_cores(&d, Role::Spine).into_iter().map(|p| path(&p.shape)).collect();
    assert_eq!(spines.len(), 1, "{spines:?}");
    assert!(spines[0].iter().all(|p| (p.x - 97.5).abs() < 1e-9), "right spine at x = 97.5: {spines:?}");
    let tails: Vec<Vec<Pt>> = of_role_cores(&d, Role::Tail).into_iter().map(|p| path(&p.shape)).collect();
    assert_eq!(tails.len(), 4);
    assert!(tails.iter().all(|t| t.iter().all(|p| p.x >= 100.0 - 1e-9)), "{tails:?}");
    assert!(of_role_cores(&d, Role::CoreLabel).is_empty(), "no cores set");
    assert_eq!(of_role_cores(&d, Role::WireNumber).len(), 4, "wire numbers on the right only");
    // The flag's flat side faces the cable (right); the point is on the left. The whole flag reaches
    // left of the reference point, away from the wires, so M is h/2 right of the point.
    let m = Pt::new(-20.0 + 0.5 * hh(), 21.25 + 0.5 * hh());
    let flag = path(&of_role_cores(&d, Role::Flag)[0].shape);
    assert!(flag.iter().all(|p| p.x <= m.x + 1e-9), "the flag stays left of M: {flag:?}");
    let min_x = flag.iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
    assert!(min_x < -20.0 - 0.5 * hh() - 1e-9, "the point is on the left: {flag:?}");
    // The trunk runs from the junction at the middle of the spine (97.5, 7.5) to M on the flag's
    // flat (right) side, in axis-aligned steps.
    let trunk: Vec<Pt> = of_role_cores(&d, Role::Trunk).into_iter().flat_map(|p| path(&p.shape)).collect();
    assert!(trunk.iter().any(|p| near(*p, Pt::new(97.5, 7.5))), "{trunk:?}");
    assert!(trunk.iter().any(|p| near(*p, m)), "{m:?} in {trunk:?}");
    // No loose-end squares at x = 0 (the reference end); none expected anywhere here.
    let sq = squares(&mut f.h, f.page);
    assert!(sq.iter().all(|q| q.x.abs() > 1e-6), "{sq:?}");
    // The hover of the reference names the A side.
    let uid = f.h.p(|p| p.pages[&f.page].uid).unwrap();
    let hp = f.h.handle_of(f.page, point);
    let lines = f.h.p(|p| hover_lines(p, uid, hp)).unwrap();
    // The cable reference lens; the A side is checked through `markers` above.
    assert!(lines.first().is_some_and(|l| l.starts_with("Cable reference")), "{lines:?}");
    // Traditional view: the reference end is drawn (flag) and nothing else changes; the wires end
    // on connection points at x = 0, so no loose-end squares there either.
    view(&mut f.h, f.c1, "traditional");
    let t = drawing(&mut f.h, f.page, f.c1, false);
    assert!(!t.is_fan() && t.hidden.is_empty());
    assert_eq!(of_role_cores(&t, Role::Flag).len(), 1);
    let sq = squares(&mut f.h, f.page);
    assert!(sq.is_empty(), "{sq:?}");
    f.h.check();
}

/// The H1 marker moved (one `ModifyItem` of the stored point) from the right to the left
/// changes which end stops; a third reference stops no end and says so in its hover; erasing the
/// stopping reference and undoing it toggles the fan of that end. Everything stays consistent.
#[test]
fn moving_and_extra_references() {
    let mut f = fixture_cores(false, false);
    view(&mut f.h, f.c1, "fan");
    let (item, rep) = reference_end_cores(&mut f.h, f.page, f.c1, Pt::new(125.0, 21.25), 1);
    assert_eq!(fan(&mut f.h, f.page, f.c1).markers.get(&rep), Some(&MarkerEnd::B));
    // Move it to the left of the wires.
    let before = f.h.doc().items()[&item].clone();
    let after = Item { kind: ItemKind::Primitive(Primitive::Point { at: Pt::new(-20.0, 21.25) }), ..before.clone() };
    f.h.project.apply_ops(&mut f.h.s, "Move", vec![Op::ModifyItem { id: item, before, after }]).unwrap();
    f.h.check();
    let d = fan(&mut f.h, f.page, f.c1);
    assert_eq!(d.markers.get(&rep), Some(&MarkerEnd::A), "the end is worked out again");
    let tails: Vec<Vec<Pt>> = of_role_cores(&d, Role::Tail).into_iter().map(|p| path(&p.shape)).collect();
    assert!(tails.iter().all(|t| t.iter().all(|p| p.x >= 100.0 - 1e-9)), "the right end fans: {tails:?}");
    // A second at the right and a third: the third is extra.
    let (_, r2) = reference_end_cores(&mut f.h, f.page, f.c1, Pt::new(125.0, 21.25), 2);
    let (p3, r3) = reference_end_cores(&mut f.h, f.page, f.c1, Pt::new(60.0, 60.0), 3);
    let d = fan(&mut f.h, f.page, f.c1);
    assert_eq!(d.markers.get(&r2), Some(&MarkerEnd::B));
    assert_eq!(d.markers.get(&r3), Some(&MarkerEnd::Extra));
    assert!(of_role_cores(&d, Role::Tail).is_empty(), "both ends stop");
    assert_eq!(of_role_cores(&d, Role::Flag).len(), 3, "every reference keeps its flag");
    let uid = f.h.p(|p| p.pages[&f.page].uid).unwrap();
    let h3 = f.h.handle_of(f.page, p3);
    let lines = f.h.p(|p| hover_lines(p, uid, h3)).unwrap();
    // A reference end hovers with the cable reference lens; that it stops no end is in `markers`
    // above.
    assert!(lines.first().is_some_and(|l| l.starts_with("Cable reference")), "{lines:?}");
    // Erase the third: nothing changes at the ends. Then erase the right one: the right end fans
    // again; undo: it stops again.
    let h3 = f.h.handle_of(f.page, p3);
    f.h.run("erase", json!({"handles": [h3.hex()]})).unwrap();
    let d = fan(&mut f.h, f.page, f.c1);
    assert_eq!((of_role_cores(&d, Role::Spine).len(), of_role_cores(&d, Role::Flag).len()), (0, 2));
    let r2_item = f.h.doc().representations()[&r2].items[0];
    let h2 = f.h.handle_of(f.page, r2_item);
    f.h.run("erase", json!({"handles": [h2.hex()]})).unwrap();
    let d = fan(&mut f.h, f.page, f.c1);
    assert_eq!(of_role_cores(&d, Role::Spine).len(), 1);
    f.h.run("u", Value::Null).unwrap();
    let d = fan(&mut f.h, f.page, f.c1);
    assert_eq!(of_role_cores(&d, Role::Spine).len(), 0);
    f.h.check();
}

// --------------------------------------------------------------------------- hostile labels and geometry

/// Labels stored by another route (bypassing `cablecore`): the longest a core label holds (32
/// characters; longer labels or control characters do not store), only spaces, empty cable tag and
/// wire tag, a 1000-character type. Both views draw them whole, shortened or not at all,
/// never panic, and the projection stays consistent.
#[test]
fn long_and_empty_labels_draw_safely_in_both_views() {
    // Long enough for the longest labels at both ends.
    let mut f = fixture_of(H::new(SEED_CORES), true, true, 300.0);
    let long = "L".repeat(ecad_model::MAX_CORE_LABEL);
    store_core_raw(&mut f.h, f.c1, 0, Some(&long));
    store_core_raw(&mut f.h, f.c1, 1, Some(&"ü".repeat(ecad_model::MAX_CORE_LABEL)));
    store_core_raw(&mut f.h, f.c1, 2, Some("   "));
    store_core_raw(&mut f.h, f.c1, 3, Some(""));
    f.h.run("setprop", json!({"cable": f.c1.hex(), "key": "tag", "value": ""})).ok();
    // The longest name a cable type takes (a longer one is refused).
    f.h.run("cableedit", json!({"cable": f.c1.hex(), "set": {"cable_type": "D".repeat(64)}})).unwrap();
    assert!(f.h.run("cableedit", json!({"cable": f.c1.hex(), "set": {"cable_type": "D".repeat(1000)}})).is_err());
    f.h.run("wirenumber", json!({"wire": f.wires[1].hex(), "value": ""})).ok();
    f.h.run("wirenumber", json!({"wire": f.wires[2].hex(), "value": "T".repeat(24)})).unwrap();
    f.h.check();
    let shown32 = "L".repeat(32);
    let shown24 = |c: &str| format!("{}…", c.repeat(23));
    for fan_view in [false, true] {
        view(&mut f.h, f.c1, if fan_view { "fan" } else { "traditional" });
        f.h.check();
        let texts: Vec<String> = layer_texts(&mut f.h, f.page).into_iter().map(|t| t.2).collect();
        assert!(texts.contains(&shown32), "a 32-character core drawn whole: {texts:?}");
        assert!(texts.contains(&"ü".repeat(32)), "32 scalar values drawn whole: {texts:?}");
        assert!(texts.iter().all(|t| !t.trim().is_empty()), "blank labels draw nothing: {texts:?}");
        assert!(texts.iter().all(|t| t.chars().count() <= 32), "{texts:?}");
        assert!(texts.iter().all(|t| !t.chars().any(char::is_control)), "{texts:?}");
        if fan_view {
            assert!(texts.contains(&"T".repeat(24)), "a 24-character wire number shown whole: {texts:?}");
            assert!(texts.contains(&shown24("D")), "type shortened to 24: {texts:?}");
            let d = fan(&mut f.h, f.page, f.c1);
            assert!(all_finite(&d));
            // The tails are long enough for the longest labels on their side.
            let wc = draw::font_width(&shown32) * hh();
            let ww = draw::font_width(&"T".repeat(24)) * hh();
            // The gap between core label and wire number is one text height; the gaps at either end
            // stay `ecad.label-gap`.
            let need = 2.0 * layout::LABEL_GAP + layout::label_spacing(hh()) + wc + ww;
            let tails: Vec<Pt> = of_role_cores(&d, Role::Tail).into_iter().flat_map(|t| path(&t.shape)).collect();
            for y in [0.0, 5.0, 10.0, 15.0] {
                for (end, inwards) in [(0.0, 1.0), (300.0, -1.0)] {
                    let from_end = tails.iter().filter(|p| (p.y - y).abs() < 1e-9).map(|p| (p.x - end) * inwards).filter(|a| *a < 150.0);
                    let long = from_end.fold(0.0, f64::max);
                    assert!((long - need).abs() < 1e-6, "tail {long} long, want {need}");
                }
            }
        }
    }
    // Hover lines with the long values are capped and never contain control characters.
    let uid = f.h.p(|p| p.pages[&f.page].uid).unwrap();
    view(&mut f.h, f.c1, "traditional");
    let slash = f.h.doc().representations().values().find(|r| r.subject == Subject::Cable(f.c1)).unwrap().items[0];
    let hs = f.h.handle_of(f.page, slash);
    let lines = f.h.p(|p| hover_lines(p, uid, hs)).unwrap();
    // The core part of each member line is shortened like the drawing; no control characters reach
    // the hover.
    assert!(lines.iter().any(|l| l.ends_with(&format!("core {shown32}"))), "{lines:?}");
    assert!(lines.iter().all(|l| !l.chars().any(char::is_control)), "{lines:?}");
    f.h.check();
}

/// An empty cable tag shows `?` in the label box; a cable with no type has a
/// one-line box.
#[test]
fn unnamed_cable_box_shows_a_question_mark() {
    let mut h = H::new(SEED_CORES + 2);
    let page = h.first_page();
    for y in [0.0, 5.0] {
        wire_pp(&mut h, json!([[0.0, y], [60.0, y]])).unwrap();
    }
    let k: CableId = id(&h.run("cableslash", json!({"from": [30, -3], "to": [30, 8]})).unwrap(), "cable");
    // A new cable is tagged; clear the tag to see an unnamed one.
    h.run("setprop", json!({"cable": k.hex(), "key": "tag", "value": null})).unwrap();
    view(&mut h, k, "fan");
    let d = fan(&mut h, page, k);
    let lines: Vec<String> = of_role_cores(&d, Role::BoxText).into_iter().map(|p| text_of(p).2).collect();
    assert_eq!(lines, ["?"]);
    h.check();
}

/// NaN, infinite and overflowing geometry. Committed edits refuse non-finite values (nothing
/// written); documents holding them (as a hand-edited file could) draw without panic: the fan
/// falls back to traditional, every computed shape is finite, a non-finite reference is ignored.
#[test]
fn nan_infinite_and_overflowing_geometry_never_panics() {
    let mut f = fixture_cores(true, false);
    f.h.run("cablecore", json!({"cable": f.c1.hex(), "cores": ["1", "2", "3", "4"]})).unwrap();
    view(&mut f.h, f.c1, "fan");
    reference_end_cores(&mut f.h, f.page, f.c1, Pt::new(125.0, 21.25), 1);
    let base = f.h.doc();
    let (route, _) = crate::common::wire_line(&base, f.wires[1], f.page).unwrap();
    let bad = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];
    // Committing a non-finite route or reference point is refused; nothing written.
    for x in bad {
        let head = f.h.head();
        let before = base.items()[&route].clone();
        let after = Item { kind: ItemKind::Primitive(Primitive::Line { a: Pt::new(0.0, 5.0), b: Pt::new(x, 5.0) }), ..before.clone() };
        assert!(f.h.project.apply_ops(&mut f.h.s, "Bad", vec![Op::ModifyItem { id: route, before, after }]).is_err());
        assert_eq!(f.h.head(), head);
        let rep_item = base.representations().values().find(|r| r.role == ecad_model::Role::Reference).unwrap().items[0];
        let before = base.items()[&rep_item].clone();
        let after = Item { kind: ItemKind::Primitive(Primitive::Point { at: Pt::new(x, 0.0) }), ..before.clone() };
        let r = f.h.project.apply_ops(&mut f.h.s, "Bad", vec![Op::ModifyItem { id: rep_item, before, after }]);
        assert!(r.is_err(), "a non-finite reference point is refused");
        assert_eq!(f.h.head(), head);
        f.h.check();
    }
    // Documents that hold them anyway, drawn directly, in both views.
    let route_cases: Vec<(&str, Primitive)> = vec![
        ("NaN end", Primitive::Line { a: Pt::new(0.0, 5.0), b: Pt::new(f64::NAN, 5.0) }),
        ("infinite end", Primitive::Line { a: Pt::new(f64::NEG_INFINITY, 5.0), b: Pt::new(120.0, 5.0) }),
        ("NaN start", Primitive::Line { a: Pt::new(f64::NAN, f64::NAN), b: Pt::new(120.0, 5.0) }),
        ("huge finite", Primitive::Line { a: Pt::new(-1e308, 5.0), b: Pt::new(1e308, 5.0) }),
        ("near ±1e12", Primitive::Line { a: Pt::new(-1e12, 5.0), b: Pt::new(1e12, 5.0) }),
        (
            "overflowing polyline",
            Primitive::Polyline {
                vertices: vec![Pt::new(0.0, 5.0), Pt::new(1.7e308, 5.0), Pt::new(-1.7e308, 5.0), Pt::new(120.0, 5.0)],
                closed: false,
                bulges: ecad_model::Bulges::STRAIGHT,
            },
        ),
        ("zero length", Primitive::Line { a: Pt::new(0.0, 5.0), b: Pt::new(0.0, 5.0) }),
    ];
    for (name, prim) in route_cases {
        let mut doc = base.clone();
        doc.edit_parts(|parts| {
            parts.items.get_mut(&route).unwrap().kind = ItemKind::Primitive(prim);
        });
        for fan_view in [false, true] {
            let d = layout::cable_on_page(&doc, f.page, f.c1, fan_view, 1e-6, &draw::font_width, &ecad_engine::styles::draw::LOOK);
            assert!(all_finite(&d), "{name}, fan {fan_view}: every shape finite");
        }
    }
    let point_cases = [Pt::new(f64::NAN, 0.0), Pt::new(0.0, f64::INFINITY), Pt::new(-1e12, 1e12)];
    let rep_item = base.representations().values().find(|r| r.role == ecad_model::Role::Reference).unwrap().items[0];
    for at in point_cases {
        let mut doc = base.clone();
        doc.edit_parts(|parts| {
            parts.items.get_mut(&rep_item).unwrap().kind = ItemKind::Primitive(Primitive::Point { at });
        });
        for fan_view in [false, true] {
            let d = layout::cable_on_page(&doc, f.page, f.c1, fan_view, 1e-6, &draw::font_width, &ecad_engine::styles::draw::LOOK);
            assert!(all_finite(&d), "reference at {at:?}, fan {fan_view}: every shape finite");
        }
    }
    // Hostile tolerances and measuring functions.
    for tol in [f64::NAN, f64::INFINITY, -1.0, 0.0, 1e300] {
        let d = layout::cable_on_page(&base, f.page, f.c1, true, tol, &draw::font_width, &ecad_engine::styles::draw::LOOK);
        assert!(all_finite(&d), "tol {tol}");
    }
    for m in [f64::NAN, f64::INFINITY, -5.0, 1e308] {
        let d = layout::cable_on_page(&base, f.page, f.c1, true, 1e-6, &move |_| m, &ecad_engine::styles::draw::LOOK);
        assert!(all_finite(&d), "measure {m}");
    }
    // Through the JSON form: wires at ±1e12 and at 1e300 (finite but overflowing in products),
    // slashed, labelled and fanned.
    for big in [1e12, 1e300] {
        let mut h = H::new(SEED_CORES + 3);
        let page = h.first_page();
        let mut ws = Vec::new();
        for y in [0.0, 5.0, 10.0] {
            match wire_pp(&mut h, json!([[-big, y], [big, y]])) {
                Ok(v) => ws.push(id::<WireId>(&v, "wire")),
                Err(e) => eprintln!("wire at {big} refused: {e}"),
            }
        }
        if ws.len() < 2 {
            continue;
        }
        if let Ok(v) = h.run("cableslash", json!({"from": [0, -3], "to": [0, 13]})) {
            let k: CableId = id(&v, "cable");
            let cores: Vec<String> = (1..=ws.len()).map(|i| i.to_string()).collect();
            h.run("cablecore", json!({"cable": k.hex(), "cores": cores})).unwrap();
            view(&mut h, k, "fan");
            let d = drawing(&mut h, page, k, true);
            assert!(all_finite(&d), "{big}");
            h.run("zoom", json!({"mode": "extents"})).ok();
            h.check();
        }
    }
}

/// A 20-core cable at a 1-unit pitch between two components with terminals, cores
/// `1`–`20` in one batch: 40 bends of radius 0.5 (half the pitch), 40 tails, no tail crossing the
/// spine or another tail, labels on their own tails; undo and redo of the batch; save-free replay
/// equals the live state. Then the same cable turned vertical (labels rotated 90°).
#[test]
fn twenty_core_cable_at_a_tight_pitch() {
    for vertical in [false, true] {
        let mut h = H::new(SEED_CORES + 4);
        number_cores(&mut h);
        let page = h.first_page();
        let p = |a: f64, b: f64| if vertical { [b, a] } else { [a, b] };
        let mut ws = Vec::new();
        for i in 0..20 {
            let t = f64::from(i);
            let w: WireId = id(&wire_pp(&mut h, json!([p(0.0, t), p(80.0, t)])).unwrap(), "wire");
            h.run("wirenumber", json!({"wire": w.hex(), "value": format!("X{i:02}")})).unwrap();
            ws.push(w);
        }
        let k: CableId = id(&h.run("cableslash", json!({"from": p(40.0, -2.0), "to": p(40.0, 21.0)})).unwrap(), "cable");
        assert_eq!(h.doc().cables()[&k].cores.len(), 20);
        let head = h.head();
        let labels: Vec<String> = (1..=20).map(|i| i.to_string()).collect();
        h.run("cablecore", json!({"cable": k.hex(), "cores": labels})).unwrap();
        assert_eq!(h.head(), head + 1, "one transaction for 20 labels");
        assert!(matches!(last_tx(&mut h).ops.as_slice(), [Op::ModifyCable { .. }]), "one ModifyCable for 20 labels");
        view(&mut h, k, "fan");
        h.check();
        let d = fan(&mut h, page, k);
        assert!(all_finite(&d));
        let bends: Vec<f64> = of_role_cores(&d, Role::Bend)
            .into_iter()
            .map(|b| match b.shape {
                Shape::Arc { radius, .. } => radius,
                _ => f64::NAN,
            })
            .collect();
        assert_eq!(bends.len(), 40);
        assert!(bends.iter().all(|r| (r - 0.5).abs() < 1e-9), "radius = pitch / 2: {bends:?}");
        let tails: Vec<Vec<Pt>> = of_role_cores(&d, Role::Tail).into_iter().map(|t| path(&t.shape)).collect();
        assert_eq!(tails.len(), 80, "each in two pieces, round its core's label");
        // Each tail lies on its own wire's line (no two tails share a line on the same side).
        let across = |q: Pt| if vertical { q.x } else { q.y };
        let along = |q: Pt| if vertical { q.y } else { q.x };
        let mut lines: Vec<(bool, i64)> = tails.iter().map(|t| (along(t[0]) < 40.0, (across(t[0]) * 1000.0).round() as i64)).collect();
        lines.sort();
        lines.dedup();
        assert_eq!(lines.len(), 40, "tails on distinct lines");
        // Spines lie beyond the tail starts (towards the middle) and do not touch any tail.
        for s in of_role_cores(&d, Role::Spine).into_iter().map(|s| path(&s.shape)) {
            let a = along(s[0]);
            for t in &tails {
                let (lo, hi) = (along(t[0]).min(along(t[1])), along(t[0]).max(along(t[1])));
                assert!(a < lo - 1e-9 || a > hi + 1e-9, "spine at {a} touches tail {t:?}");
            }
        }
        // Core labels: 40, rotated 90° for the vertical cable, horizontal otherwise.
        let core_labels = of_role_cores(&d, Role::CoreLabel);
        assert_eq!(core_labels.len(), 40);
        let want_rot = if vertical { std::f64::consts::FRAC_PI_2 } else { 0.0 };
        assert!(core_labels.iter().all(|l| (text_of(l).1 - want_rot).abs() < 1e-9));
        assert_eq!(of_role_cores(&d, Role::WireNumber).len(), 40);
        // Undo the batch: no labels; redo: all back.
        h.run("u", Value::Null).unwrap();
        assert!(of_role_cores(&fan(&mut h, page, k), Role::CoreLabel).is_empty());
        h.run("redo", Value::Null).unwrap();
        assert_eq!(of_role_cores(&fan(&mut h, page, k), Role::CoreLabel).len(), 40);
        assert!(h.p(|p| p.ledger.replay_matches().unwrap()));
        h.check();
    }
}

// --------------------------------------------------------------------------- switching views

/// With cores and a reference end present, ten switches, by JSON and interactively, leave head,
/// log, IDs and nets unchanged and the project saved; undo after the switches takes back the last
/// real edit (a core label), never a switch; redo restores it, still in the view last chosen.
#[test]
fn switching_stays_presentation_only_with_cores_and_references() {
    let work = Tmp::new("ac7");
    ecad_engine::install();
    let mut s = Session::empty();
    let handle = Project::create_with(&mut s, "Views", SEED_CORES, Persistence::File).unwrap();
    let mut f = fixture_on(H { s, project: handle, trail: Vec::new() }, true, false);
    f.h.run("cablecore", json!({"cable": f.c1.hex(), "cores": ["1", "2", "3", "4"]})).unwrap();
    reference_end_cores(&mut f.h, f.page, f.c1, Pt::new(125.0, 21.25), 1);
    f.h.run("cablecore", json!({"wire": f.wires[0].hex(), "core": "PE"})).unwrap();
    f.h.run("saveas", json!({"path": work.path("v.ecadproj")})).unwrap();
    let doc = f.h.doc();
    let log = f.h.p(|p| p.ledger.full_log().unwrap());
    let head = f.h.head();
    let nets = ecad_model::connectivity::derive::nets(&doc);
    for i in 0..10 {
        if i % 2 == 0 {
            f.h.run("cableview", json!({"cable": f.c1.hex()})).unwrap();
        } else {
            let was = f.h.run("cableview", json!({})).unwrap()["views"][f.c1.hex()].clone();
            f.h.s.start("cableview").unwrap();
            // The slash in traditional view, a tail in fan view.
            if was == "fan" {
                click(&mut f.h, 10.0, 5.0).unwrap();
            } else {
                click(&mut f.h, 60.0, 7.5).unwrap();
            }
            f.h.s.input(Input::Enter).unwrap();
            assert!(f.h.s.running.is_none());
            let now = f.h.run("cableview", json!({})).unwrap()["views"][f.c1.hex()].clone();
            assert_ne!(now, was, "switch {i} by clicking");
        }
        f.h.check();
        assert!(!f.h.p(|p| p.unsaved()), "switch {i} is not an unsaved change");
    }
    assert_eq!(f.h.doc(), doc);
    assert_eq!(f.h.p(|p| p.ledger.full_log().unwrap()), log);
    assert_eq!(f.h.head(), head);
    assert_eq!(ecad_model::connectivity::derive::nets(&f.h.doc()), nets);
    view(&mut f.h, f.c1, "fan");
    f.h.run("u", Value::Null).unwrap();
    assert_eq!(cores(&mut f.h, f.c1)[0].as_deref(), Some("1"), "undo took back the PE label, not a switch");
    let v = f.h.run("cableview", json!({})).unwrap()["views"][f.c1.hex()].clone();
    assert_eq!(v, "fan", "the view is untouched by undo");
    f.h.run("redo", Value::Null).unwrap();
    assert_eq!(cores(&mut f.h, f.c1)[0].as_deref(), Some("PE"));
    f.h.check();
}

/// A reference point that is finite but huge (1e308, as a hand-edited file or a future
/// command without a range check could store; the model accepts it) must not put non-finite
/// geometry into the drawing: every computed entity on the reserved layer stays finite, in both
/// views, and the page stays consistent.
#[test]
fn huge_finite_reference_point_draws_only_finite_geometry() {
    for at in [Pt::new(1e308, 1e308), Pt::new(-1.7e308, 21.25), Pt::new(125.0, 1.7e308)] {
        let mut f = fixture_cores(true, false);
        reference_end_cores(&mut f.h, f.page, f.c1, at, 1);
        for v in ["traditional", "fan"] {
            view(&mut f.h, f.c1, v);
            f.h.check();
            let d = drawing(&mut f.h, f.page, f.c1, v == "fan");
            let bad: Vec<_> =
                d.parts.iter().filter(|p| !all_finite(&layout::CableDrawing { parts: vec![(*p).clone()], ..Default::default() })).collect();
            assert!(bad.is_empty(), "reference at {at:?}, {v}: non-finite parts {bad:?}");
        }
    }
}

/// Typing only spaces at the prompt for a wire with no label writes nothing and says `W3 has no
/// core label.`, as `.` does; for a wire with a label it records the same clear transaction as `.`.
#[test]
fn interactive_spaces_clear_like_a_dot() {
    let mut f = fixture_cores(true, true);
    let head = f.h.head();
    f.h.s.start("cablecore").unwrap();
    click(&mut f.h, 30.0, 10.0).unwrap();
    f.h.s.input(Input::Text("   ".into())).unwrap();
    assert_eq!(f.h.head(), head, "nothing written");
    let echo = f.h.s.log.last().cloned().unwrap_or_default();
    f.h.s.input(Input::Cancel).unwrap();
    // With a label: spaces and `.` give the same transaction.
    let mut txs = Vec::new();
    for typed in ["   ", "."] {
        let mut g = fixture_cores(true, true);
        g.h.run("cablecore", json!({"wire": g.wires[2].hex(), "core": "3"})).unwrap();
        g.h.s.start("cablecore").unwrap();
        click(&mut g.h, 30.0, 10.0).unwrap();
        g.h.s.input(Input::Text(typed.into())).unwrap();
        g.h.s.input(Input::Cancel).unwrap();
        assert_eq!(cores(&mut g.h, g.c1)[2], None, "{typed:?} clears");
        txs.push(last_tx(&mut g.h).ops);
        g.h.check();
    }
    assert_eq!(txs[0], txs[1]);
    assert_eq!(echo, "W3 has no core label.", "the echo for clearing an unset label");
}

// --------------------------------------------------------------------------- cablefan

/// The junction of the fan's trunk with the spine at x = `x` (22.5 left, 97.5 right in H).
fn junction(d: &layout::CableDrawing, x: f64) -> Pt {
    of_role_cores(d, Role::Trunk)
        .into_iter()
        .flat_map(|p| path(&p.shape))
        .find(|p| (p.x - x).abs() < 1e-9)
        .unwrap_or_else(|| panic!("no junction at x = {x}"))
}

/// `cablefan` JSON contract: one row per input; `Ok(y)` rows write one transaction and put the left
/// (A) join at `y`; `Err(words)` rows write nothing.
#[test]
fn cablefan_json_contract_table() {
    struct Row {
        name: &'static str,
        params: fn(&str) -> Value,
        want: Result<f64, &'static str>,
    }
    let rows = [
        Row { name: "point on the spine", params: |k| json!({"cable": k, "at": [22.5, 11]}), want: Ok(11.0) },
        Row { name: "point off the spine snaps", params: |k| json!({"cable": k, "at": [5, 2]}), want: Ok(2.0) },
        Row { name: "point above clamps", params: |k| json!({"cable": k, "end": "A", "at": [0, 1e12]}), want: Ok(15.0) },
        Row { name: "point below clamps", params: |k| json!({"cable": k, "end": "A", "at": [0, -1e12]}), want: Ok(0.0) },
        Row { name: "fraction 0", params: |k| json!({"cable": k, "end": "A", "at": 0}), want: Ok(0.0) },
        Row { name: "fraction 1", params: |k| json!({"cable": k, "end": "A", "at": 1}), want: Ok(15.0) },
        Row { name: "fraction 0.2", params: |k| json!({"cable": k, "end": "A", "at": 0.2}), want: Ok(3.0) },
        Row {
            name: "fraction just over 1",
            params: |k| json!({"cable": k, "end": "A", "at": 1.000001}),
            want: Err("`at` as a fraction must be from 0 to 1"),
        },
        Row {
            name: "negative fraction",
            params: |k| json!({"cable": k, "end": "A", "at": -0.1}),
            want: Err("`at` as a fraction must be from 0 to 1"),
        },
        Row { name: "huge fraction", params: |k| json!({"cable": k, "end": "A", "at": 1e308}), want: Err("`at` as a fraction must be from 0 to 1") },
        Row { name: "point beyond 1e12", params: |k| json!({"cable": k, "end": "A", "at": [0, 1.0000001e12]}), want: Err("Point out of range.") },
        Row { name: "point 1e308", params: |k| json!({"cable": k, "at": [1e308, 1e308]}), want: Err("Point out of range.") },
        Row { name: "at missing", params: |k| json!({"cable": k, "end": "A"}), want: Err("`at` (point [x, y], or null) is required") },
        Row { name: "at a bool", params: |k| json!({"cable": k, "end": "A", "at": true}), want: Err("`at` must be a point") },
        Row { name: "at a string", params: |k| json!({"cable": k, "end": "A", "at": "0.5"}), want: Err("`at` must be a point") },
        Row { name: "at an object", params: |k| json!({"cable": k, "end": "A", "at": {"x": 0, "y": 1}}), want: Err("`at` must be a point") },
        Row { name: "at one number", params: |k| json!({"cable": k, "end": "A", "at": [1]}), want: Err("`at` must be a point") },
        Row { name: "at strings", params: |k| json!({"cable": k, "end": "A", "at": ["1", "2"]}), want: Err("`at` must be a point") },
        Row { name: "end lower case", params: |k| json!({"cable": k, "end": "a", "at": 0.5}), want: Err("`end` must be") },
        Row { name: "end a number", params: |k| json!({"cable": k, "end": 0, "at": 0.5}), want: Err("`end` must be") },
        Row { name: "cable missing", params: |_| json!({"end": "A", "at": 0.5}), want: Err("`cable` (tag or hex id) is required") },
        Row { name: "null params", params: |_| Value::Null, want: Err("`cable` (tag or hex id) is required") },
    ];
    let mut failures = Vec::new();
    for row in &rows {
        let mut f = fixture_cores(true, true);
        view(&mut f.h, f.c1, "fan");
        let (head, doc) = (f.h.head(), f.h.doc());
        let params = (row.params)(&f.c1.hex());
        let r = f.h.run("cablefan", params.clone());
        match (&row.want, r) {
            (Ok(y), Ok(v)) => {
                let j = junction(&fan(&mut f.h, f.page, f.c1), 22.5);
                if f.h.head() != head + 1 || (j.y - y).abs() > 1e-9 || v["end"] != "A" {
                    failures.push(format!("{}: {params} gave {v}, junction {j:?}", row.name));
                }
            }
            (Err(words), Err(e)) => {
                if !e.contains(words) || f.h.head() != head || f.h.doc() != doc {
                    failures.push(format!("{}: {params} refused with {e:?}, want {words:?}, nothing written", row.name));
                }
            }
            (want, got) => failures.push(format!("{}: {params}: want {want:?}, got {got:?}", row.name)),
        }
        f.h.check();
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Save and reopen keep the moved joins (a real `.ecadproj` file); undo after the reopen takes the last
/// join back; the reopened log equals the saved one and replay matches.
#[test]
fn cablefan_join_survives_save_and_reopen() {
    let work = Tmp::new("fan-reopen");
    let settings = Tmp::new("fan-reopen-settings");
    ecad_engine::install();
    let mut s = Session::empty();
    let handle = Project::create_with(&mut s, "Join", SEED_CORES, Persistence::File).unwrap();
    let mut f = fixture_on(H { s, project: handle, trail: Vec::new() }, true, true);
    view(&mut f.h, f.c1, "fan");
    f.h.run("cablefan", json!({"cable": f.c1.hex(), "end": "A", "at": [22.5, 15]})).unwrap();
    f.h.run("cablefan", json!({"cable": f.c1.hex(), "end": "B", "at": 0.0})).unwrap();
    let saved = fan(&mut f.h, f.page, f.c1);
    let (left, right) = (junction(&saved, 22.5), junction(&saved, 97.5));
    assert!(near(left, Pt::new(22.5, 15.0)), "{left:?}");
    // Fraction 0 on end B is the top core (y = 15), on end A the bottom one.
    let path = work.path("join.ecadproj");
    f.h.run("saveas", json!({"path": path})).unwrap();
    let (doc, log) = (f.h.doc(), f.h.p(|p| p.ledger.full_log().unwrap()));
    while !f.h.s.docs.is_empty() {
        f.h.s.execute("close", &json!({"index": 0})).unwrap();
    }
    let mut s = Session::empty();
    let (handle, _) = ProjectHandle::open_file_in(&mut s, &path, 3, Settings::at(&settings.0)).unwrap();
    let mut h = H { s, project: handle, trail: Vec::new() };
    assert_eq!(h.doc(), doc);
    assert_eq!(h.p(|p| p.ledger.full_log().unwrap()), log);
    assert!(h.p(|p| p.ledger.replay_matches().unwrap()));
    h.check();
    // The view is per user (a fresh settings folder: traditional); switch to fan to see the joins.
    view(&mut h, f.c1, "fan");
    let d = fan(&mut h, f.page, f.c1);
    assert!(near(junction(&d, 22.5), left), "left join kept");
    assert!(near(junction(&d, 97.5), right), "right join kept: {:?}", junction(&d, 97.5));
    h.run("u", Value::Null).unwrap();
    let d = fan(&mut h, f.page, f.c1);
    assert!(near(junction(&d, 97.5), Pt::new(97.5, 7.5)), "undo after reopen: right join back to the middle");
    assert!(near(junction(&d, 22.5), left));
    h.check();
}

/// The stored join is clamped between the outermost wires when wires move or are removed, and
/// the cable's other lifecycle edits (delete the cable, undo, erase the slash) stay consistent.
#[test]
fn cablefan_join_follows_wires_and_cable_lifecycle() {
    let mut f = fixture_cores(false, false);
    view(&mut f.h, f.c1, "fan");
    f.h.run("cablefan", json!({"cable": f.c1.hex(), "end": "A", "at": [22.5, 15]})).unwrap();
    assert!(near(junction(&fan(&mut f.h, f.page, f.c1), 22.5), Pt::new(22.5, 15.0)));
    // Delete the top wire (W4, y = 15): the join is clamped to the new top core (y = 10).
    f.h.run("ecaddelete", json!({"wire": f.wires[3].hex()})).unwrap();
    f.h.check();
    let d = fan(&mut f.h, f.page, f.c1);
    let j = junction(&d, 22.5);
    assert!(j.y <= 10.0 + 1e-9 && j.y >= -1e-9, "clamped between the outermost wires: {j:?}");
    assert!(all_finite(&d));
    // Move the remaining wires down by 50 (loose wires, in traditional view): still clamped.
    view(&mut f.h, f.c1, "traditional");
    let routes: Vec<String> = f.wires[..3].iter().map(|w| f.h.route_handle(f.page, *w).hex()).collect();
    f.h.run("move", json!({"handles": routes, "delta": [0, -50]})).unwrap();
    f.h.check();
    view(&mut f.h, f.c1, "fan");
    let d = fan(&mut f.h, f.page, f.c1);
    let spine: Vec<Pt> = of_role_cores(&d, Role::Spine).into_iter().flat_map(|p| path(&p.shape)).collect();
    let (lo, hi) = spine.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| (a.min(p.y), b.max(p.y)));
    assert!(hi < -30.0, "the spines moved with the wires: {lo}..{hi}");
    let j = junction(&d, 22.5);
    assert!((-50.0 - 1e-9..=-40.0 + 1e-9).contains(&j.y), "join within the moved wires: {j:?}");
    // Undo both, redo both.
    f.h.run("u", Value::Null).unwrap();
    f.h.run("u", Value::Null).unwrap();
    assert!(near(junction(&fan(&mut f.h, f.page, f.c1), 22.5), Pt::new(22.5, 15.0)));
    f.h.run("redo", Value::Null).unwrap();
    f.h.run("redo", Value::Null).unwrap();
    f.h.check();
    // Delete the whole cable with a stored join: the document stays valid; undo restores both.
    let anchors = |h: &mut H| h.doc().representations().values().filter(|r| r.role == ecad_model::Role::FanAnchor).count();
    assert_eq!(anchors(&mut f.h), 1);
    f.h.run("ecaddelete", json!({"cable": f.c1.hex()})).unwrap();
    f.h.check();
    assert!(!f.h.doc().cables().contains_key(&f.c1));
    assert_eq!(anchors(&mut f.h), 0, "the join goes with the cable");
    f.h.run("u", Value::Null).unwrap();
    f.h.check();
    assert_eq!(anchors(&mut f.h), 1);
    // ERASE of the slash in traditional view with a stored join present: never an invalid document.
    view(&mut f.h, f.c1, "traditional");
    let slash = ecad_electrical::cables::slash::slashes_of(&f.h.doc(), f.page, f.c1)[0].0;
    let hs = f.h.handle_of(f.page, slash);
    let r = f.h.run("erase", json!({"handles": [hs.hex()]}));
    f.h.check();
    eprintln!("erase slash with a stored join: {r:?}");
}

/// A hand-edited stored join far off the spine (finite or not) never puts non-finite geometry in
/// the drawing and keeps the join on the spine.
#[test]
fn cablefan_hostile_stored_join_draws_finite() {
    let mut f = fixture_cores(true, true);
    view(&mut f.h, f.c1, "fan");
    f.h.run("cablefan", json!({"cable": f.c1.hex(), "end": "A", "at": 0.5})).unwrap();
    let base = f.h.doc();
    let item = base.representations().values().find(|r| r.role == ecad_model::Role::FanAnchor).unwrap().items[0];
    for at in [Pt::new(1e308, 1e308), Pt::new(-1e308, 1e308), Pt::new(f64::NAN, 0.0), Pt::new(0.0, f64::INFINITY)] {
        let mut doc = base.clone();
        doc.edit_parts(|parts| {
            parts.items.get_mut(&item).unwrap().kind = ItemKind::Primitive(Primitive::Point { at });
        });
        let d = layout::cable_on_page(&doc, f.page, f.c1, true, 1e-6, &draw::font_width, &ecad_engine::styles::draw::LOOK);
        assert!(d.is_fan(), "{at:?}");
        assert!(all_finite(&d), "{at:?}");
        let j = junction(&d, 22.5);
        assert!((-1e-9..=15.0 + 1e-9).contains(&j.y), "{at:?}: join on the spine {j:?}");
    }
    // Committed through the model, a finite far point is accepted and still drawn on the spine.
    let before = base.items()[&item].clone();
    let after = Item { kind: ItemKind::Primitive(Primitive::Point { at: Pt::new(1e308, -1e308) }), ..before.clone() };
    f.h.project.apply_ops(&mut f.h.s, "Bad", vec![Op::ModifyItem { id: item, before, after }]).unwrap();
    f.h.check();
    let d = fan(&mut f.h, f.page, f.c1);
    assert!(all_finite(&d));
}

/// The interactive form: `Middle` resets like `at: null`; points out of range and typed text are
/// refused without writing; Esc writes nothing.
#[test]
fn cablefan_interactive_middle_and_refusals() {
    let mut a = fixture_cores(true, true);
    view(&mut a.h, a.c1, "fan");
    a.h.run("cablefan", json!({"cable": a.c1.hex(), "end": "A", "at": 1.0})).unwrap();
    let mut b = fixture_cores(true, true);
    view(&mut b.h, b.c1, "fan");
    b.h.run("cablefan", json!({"cable": b.c1.hex(), "end": "A", "at": 1.0})).unwrap();
    a.h.run("cablefan", json!({"cable": a.c1.hex(), "end": "A", "at": null})).unwrap();
    let json_ops = last_tx(&mut a.h).ops;
    let head = b.h.head();
    b.h.s.start("cablefan").unwrap();
    click(&mut b.h, 22.5, 4.0).unwrap();
    for typed in ["1e400,0", "nan,nan", "hello"] {
        let _ = b.h.s.cmdline(typed);
        assert_eq!(b.h.head(), head, "{typed}");
    }
    let _ = b.h.s.input(Input::Point(Vec2::new(1e300, 0.0)));
    assert_eq!(b.h.head(), head);
    b.h.s.input(Input::Keyword("Middle".into())).unwrap();
    assert_eq!(b.h.head(), head + 1);
    assert_eq!(last_tx(&mut b.h).ops, json_ops, "Middle equals at: null");
    assert_eq!(b.h.doc(), a.h.doc());
    // Esc after picking: nothing written.
    b.h.s.start("cablefan").unwrap();
    click(&mut b.h, 22.5, 4.0).unwrap();
    b.h.s.input(Input::Cancel).unwrap();
    assert_eq!(b.h.head(), head + 1);
    b.h.check();
}

/// A crossing-window selection made the way a user makes it (every entity in a
/// window round a labelled cable of attached wires, components included): MOVE, COPY and ERASE
/// each record one transaction and leave the page consistent.
#[test]
fn window_round_a_labelled_cable_with_components() {
    for (cmd, extra) in [("move", json!({"delta": [0, 60]})), ("copy", json!({"delta": [0, 60]})), ("erase", json!({}))] {
        let mut f = fixture_cores(true, true);
        f.h.run("cablecore", json!({"cable": f.c1.hex(), "cores": ["1", "2", "3", "4"]})).unwrap();
        let all: Vec<String> = f.h.p(|p| p.pages[&f.page].map.handles().map(|h| h.hex()).collect());
        let head = f.h.head();
        let mut params = extra.clone();
        params["handles"] = json!(all);
        let r = f.h.run(cmd, params);
        assert!(r.is_ok(), "{cmd}: {r:?}");
        assert_eq!(f.h.head(), head + 1, "{cmd}: one transaction");
        f.h.check();
        if cmd == "move" {
            let texts = layer_texts(&mut f.h, f.page);
            assert_eq!(texts.len(), 6, "{cmd}: labels, and the tag with its type, drawn again");
            assert!(texts.iter().all(|t| t.0.y > 55.0), "{cmd}: labels follow the moved slash: {texts:?}");
        }
    }
}

/// A blank stored core (empty or spaces, by another route) is shown in the hover as no core at all:
/// `  W4`, and `In cable -C01` on the wire.
#[test]
fn hover_shows_blank_cores_as_unset() {
    let mut f = fixture_cores(true, true);
    store_core_raw(&mut f.h, f.c1, 3, Some(""));
    store_core_raw(&mut f.h, f.c1, 2, Some("   "));
    let uid = f.h.p(|p| p.pages[&f.page].uid).unwrap();
    let slash = ecad_electrical::cables::slash::slashes_of(&f.h.doc(), f.page, f.c1)[0].0;
    let hs = f.h.handle_of(f.page, slash);
    let lines = f.h.p(|p| hover_lines(p, uid, hs)).unwrap();
    assert!(lines.iter().any(|l| l == "  W4"), "{lines:?}");
    assert!(lines.iter().any(|l| l == "  W3"), "{lines:?}");
    assert!(lines.iter().all(|l| !l.ends_with("core ") && !l.contains("core    ")), "{lines:?}");
    let route = f.h.route_handle(f.page, f.wires[3]);
    let lines = f.h.p(|p| hover_lines(p, uid, route)).unwrap();
    assert!(lines.iter().any(|l| l == "In cable -C01"), "{lines:?}");
}

/// The tag letter of a cable is set with the other tag letters (docs/user/devices.md, "Tag settings"), and only the cables
/// made after it have it.
#[test]
fn a_new_cable_takes_the_projects_tag_letter() {
    let mut h = H::new(8611);
    let cable = |h: &mut H, x: f64| {
        h.run("wire", json!({"points": [[x, 0.0], [x + 40.0, 0.0]]})).unwrap();
        let v = h.run("cableslash", json!({"from": [x + 20.0, -3.0], "to": [x + 24.0, 3.0]})).unwrap();
        let cable: ecad_model::CableId = id(&v, "cable");
        h.doc().cables()[&cable].tag().unwrap_or_default().to_string()
    };
    let first = cable(&mut h, 20.0);
    assert!(first.starts_with("-W0") || first.starts_with("-W1"), "{first}");
    h.run("tagsettings", json!({"prefixes": {"cable": "WC"}})).unwrap();
    assert!(cable(&mut h, 100.0).starts_with("-WC"));
    // The built-in letter is stored as none of the project's own.
    h.run("tagsettings", json!({"prefixes": {"cable": "W"}})).unwrap();
    assert!(h.doc().settings().cable_prefix.is_none());
}
