//! Wires to cable, the slash gesture: the crossing rules, the interaction, the JSON form, the
//! drawing, the existing commands and the debugger.
//!
//! Fixture F: three parallel wires W0, W5, W10 (tagged by their y) from x 0 to 60,
//! and a plain line at y 15. The slash S runs from (28,-3) to (32,18).
//!
//! Acceptance checks for the cable slash: fixture F, the crossing table, the messages and the
//! existing-command table.
//!
//! Every check runs through the harness in `common`, which after each step asserts replay equals
//! the live document, the drawing equals the projection and the handle map is one-to-one.

use crate::common;
use crate::common::close_all;
use common::{H, id};
use ecad_canvas::Input;
use ecad_canvas::Session;
use ecad_canvas::doc::EntityKind;
use ecad_canvas::doc::color::Color as CColor;
use ecad_canvas::ext::MarkShape;
use ecad_canvas::geom::Vec2;
use ecad_electrical::cables::slash::MAX_CABLE_MEMBERS;
use ecad_engine::dev::debug::ObjectId;
use ecad_engine::dev::objects::used_by;
use ecad_engine::pointer::hover::hover_lines;
use ecad_engine::pointer::marks::overlay_marks;
use ecad_engine::{Persistence, ProjectHandle};
use ecad_model::Document;
use ecad_model::{
    Author, CableId, Color, CorePosition, Form, ItemId, ItemKind, Op, PageId, Primitive, Pt, RepresentationId, Style, Subject, Transaction, WireId,
};
use serde_json::{Value, json};
use std::path::PathBuf;

/// `wire` point to point: a connection point at each end that has none first ([`H::wire_pp`]).
fn wire_pp(h: &mut H, points: Value) -> Result<Value, String> {
    let p: Vec<(f64, f64)> = points.as_array().into_iter().flatten().filter_map(|q| Some((q[0].as_f64()?, q[1].as_f64()?))).collect();
    h.wire_pp(&p)
}

const SEED: u64 = 40_04;

struct F {
    h: H,
    page: PageId,
    w0: WireId,
    w5: WireId,
    w10: WireId,
    plain: ItemId,
}

fn wire(h: &mut H, points: Value, tag: &str) -> WireId {
    let c: WireId = id(&wire_pp(h, json!(points)).unwrap(), "wire");
    h.run("wirenumber", json!({"wire": c.hex(), "value": tag})).unwrap();
    c
}

fn fixture() -> F {
    let mut h = H::new(SEED);
    h.s.viewport_px = (1280.0, 800.0);
    let w0 = wire(&mut h, json!([[0, 0], [60, 0]]), "W0");
    let w5 = wire(&mut h, json!([[0, 5], [60, 5]]), "W5");
    let w10 = wire(&mut h, json!([[0, 10], [60, 10]]), "W10");
    h.run("line", json!({"points": [[0, 15], [60, 15]]})).unwrap();
    let page = h.first_page();
    let d = h.doc();
    let plain = d.items().keys().copied().find(|i| d.representation_of_item(*i).is_none()).expect("the plain line");
    F { h, page, w0, w5, w10, plain }
}

fn slash(h: &mut H, from: (f64, f64), to: (f64, f64)) -> Result<Value, String> {
    h.run("cableslash", json!({"from": [from.0, from.1], "to": [to.0, to.1]}))
}

fn members(h: &mut H, k: CableId) -> Vec<WireId> {
    h.doc().cables()[&k].cores.iter().filter_map(|m| m.wire()).collect()
}

fn history(h: &mut H) -> Vec<Transaction> {
    h.p(|p| p.ledger.log().iter().map(|t| Transaction { time_ms: None, ..t.clone() }).collect())
}

fn prompt(h: &H) -> String {
    h.s.current_prompt().map(|p| p.display()).unwrap_or_default()
}

fn click(h: &mut H, x: f64, y: f64) {
    let at = Vec2::new(x, y);
    h.s.cursor = at;
    let _ = h.s.input(Input::Point(at));
}

fn uid(h: &mut H, page: PageId) -> u64 {
    h.p(|p| p.pages[&page].uid).expect("page open")
}

/// One transaction (CreateCable, AddItem, LinkRepresentation), members in crossing order with
/// no core, the plain line ignored and reported, nothing else changed.
#[test]
fn a_slash_makes_one_cable_of_the_wires_it_crosses_in_one_transaction() {
    let mut f = fixture();
    let before = f.h.doc();
    let head = f.h.head();
    let r = slash(&mut f.h, (28.0, -3.0), (32.0, 18.0)).unwrap();
    assert_eq!(f.h.head(), head + 1, "one transaction");
    let tx = f.h.p(|p| p.ledger.log().last().cloned().unwrap());
    assert_eq!(tx.label, "Cable slash");
    let names: Vec<&str> = tx.ops.iter().map(Op::name).collect();
    assert_eq!(names, ["CreateCable", "AddItem", "LinkRepresentation"]);
    assert!(matches!(&tx.ops[0], Op::CreateCable { cable, .. } if cable.cores.len() == 3), "the new cable carries its three cores");
    let k: CableId = id(&r, "cable");
    let d = f.h.doc();
    let cable = &d.cables()[&k];
    assert_eq!(members(&mut f.h, k), vec![f.w0, f.w5, f.w10], "crossing order from the first point");
    assert!(cable.cores.iter().all(|m| m.label.is_none()), "no core designations");
    // An automatic tag when none is given, and nothing else.
    assert!(cable.properties.is_empty() && cable.tag().is_some_and(|t| t.starts_with("-W")), "an automatic tag");
    assert_eq!(r["wires"], json!([f.w0.hex(), f.w5.hex(), f.w10.hex()]));
    assert_eq!(r["ignored"], json!([f.plain.hex()]), "the plain line is ignored and reported");
    assert_eq!(r["touched"], json!([]));
    // Nothing that existed changed.
    assert_eq!(d.wires(), before.wires(), "conductor IDs and attachments unchanged");
    for (i, item) in before.items() {
        assert_eq!(d.items().get(i), Some(item), "item {i} unchanged");
    }
    for (rid, rep) in before.representations() {
        assert_eq!(d.representations().get(rid), Some(rep), "representation {rid} unchanged");
    }
    // The slash: a plain line in the wire style, the cable's drawn representation.
    let item: ItemId = id(&r, "item");
    let rid: RepresentationId = id(&r, "representation");
    let rep = &d.representations()[&rid];
    assert_eq!(rep.subject, Subject::Cable(k));
    let cores = d.cables()[&k].cores.iter().map(|c| c.id).collect();
    assert_eq!((&rep.form, rep.role, rep.page), (&Form::Slash { cores }, ecad_model::Role::Slash, f.page), "it shows every core it was drawn over");
    assert_eq!(rep.items, vec![item]);
    assert!(rep.connection_points.is_empty());
    assert_eq!(d.items()[&item].kind, ItemKind::Primitive(Primitive::Line { a: Pt::new(28.0, -3.0), b: Pt::new(32.0, 18.0) }));
    let route = crate::common::wire_line(&d, f.w0, f.page).unwrap().0;
    assert_eq!(d.items()[&item].style, d.items()[&route].style, "the same style as a new wire (O4)");
}

/// The reversed slash gives the reversed order.
#[test]
fn the_order_follows_the_slash_direction() {
    let mut f = fixture();
    let r = slash(&mut f.h, (32.0, 18.0), (28.0, -3.0)).unwrap();
    let k: CableId = id(&r, "cable");
    assert_eq!(members(&mut f.h, k), vec![f.w10, f.w5, f.w0]);
}

/// `tag` names the cable, as `cableadd`'s does.
#[test]
fn a_tag_is_stored_as_the_cable_tag() {
    let mut f = fixture();
    let r = f.h.run("cableslash", json!({"from": [28, -3], "to": [32, 18], "tag": "-W1"})).unwrap();
    let k: CableId = id(&r, "cable");
    assert_eq!(f.h.doc().cables()[&k].tag(), Some("-W01"));
}

/// Two clicks record exactly the JSON form's transaction; before the second
/// click the preview shows three green rings and the count.
#[test]
fn the_interactive_form_records_the_json_forms_transaction() {
    let mut json_form = fixture();
    slash(&mut json_form.h, (28.0, -3.0), (32.0, 18.0)).unwrap();
    let mut clicks = fixture();
    let h = &mut clicks.h;
    let head = h.head();
    h.s.start("cableslash").unwrap();
    assert_eq!(prompt(h), "Specify first point of cable slash or [Cable]:");
    click(h, 28.0, -3.0);
    assert_eq!(prompt(h), "Specify second point of cable slash or [Undo/Cable]:");
    let cursor = Vec2::new(32.0, 18.0);
    h.s.cursor = cursor;
    let preview = h.s.preview(cursor);
    let green_rings = preview.iter().filter(|e| matches!(e.kind, EntityKind::Circle(_)) && e.common.color == CColor::Index(3)).count();
    assert_eq!(green_rings, 9, "three bold rings (three circles each)");
    assert!(
        preview.iter().any(|e| matches!(&e.kind, EntityKind::Text(t) if t.value == "-> 3 wires, 1 other object ignored")),
        "the count shows before the click"
    );
    assert!(preview.iter().any(|e| matches!(e.kind, EntityKind::Line(_))), "the rubber band");
    assert_eq!(h.head(), head, "the preview records nothing");
    click(h, 32.0, 18.0);
    assert!(h.s.running.is_none(), "the command ends after an accepted slash");
    assert_eq!(h.head(), head + 1);
    h.check();
    assert_eq!(history(h), history(&mut json_form.h), "identical transactions");
}

/// Undo drops the first point, Enter at step 2 and Esc write nothing, the same point
/// twice is ignored.
#[test]
fn undo_enter_esc_and_a_repeated_point_write_nothing() {
    let mut f = fixture();
    let h = &mut f.h;
    let head = h.head();
    h.s.start("cableslash").unwrap();
    click(h, 28.0, -3.0);
    click(h, 28.0, -3.0);
    assert_eq!(prompt(h), "Specify second point of cable slash or [Undo/Cable]:", "the same point is ignored");
    h.s.cmdline("U").unwrap();
    assert_eq!(prompt(h), "Specify first point of cable slash or [Cable]:", "Undo drops the first point");
    click(h, 28.0, -3.0);
    h.s.input(Input::Enter).unwrap();
    assert!(h.s.running.is_none(), "Enter at step 2 ends the command");
    h.s.start("cableslash").unwrap();
    click(h, 28.0, -3.0);
    h.s.cancel();
    assert!(h.s.running.is_none());
    assert_eq!(h.head(), head);
    assert!(h.doc().cables().is_empty());
}

/// `u` removes cable and slash in one step; `redo` brings both back with
/// the same IDs.
#[test]
fn undo_and_redo_take_the_cable_and_its_slash_together() {
    let mut f = fixture();
    let before = f.h.doc();
    let r = slash(&mut f.h, (28.0, -3.0), (32.0, 18.0)).unwrap();
    let after = f.h.doc();
    f.h.cmdline("u");
    assert!(f.h.doc() == before, "undo removes cable, members, slash item and representation");
    f.h.cmdline("redo");
    let again = f.h.doc();
    assert!(again == after, "redo restores them");
    let k: CableId = id(&r, "cable");
    let item: ItemId = id(&r, "item");
    assert!(again.cables().contains_key(&k) && again.items().contains_key(&item), "with the same IDs");
}

/// Save, close and reopen give the same cable, members, order and slash;
/// replay equals the live state.
#[test]
fn a_slash_survives_save_and_reopen() {
    let dir = std::env::temp_dir().join(format!("ecad-004-{}", ecad_store::disk::unique()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("slash.ecad").display().to_string();
    let mut f = fixture();
    f.h.cfg(|p| p.storage.persistence = ecad_engine::Persistence::File);
    let r = slash(&mut f.h, (28.0, -3.0), (32.0, 18.0)).unwrap();
    f.h.run("saveas", json!({ "path": path })).unwrap();
    let live = f.h.doc();
    let log = f.h.p(|p| p.ledger.full_log().unwrap());
    while !f.h.s.docs.is_empty() {
        f.h.s.execute("close", &json!({"index": 0})).unwrap();
    }
    let mut s = ecad_canvas::Session::empty();
    let (project, _) = ecad_engine::ProjectHandle::open_file(&mut s, &path, 99).unwrap();
    let mut h2 = H { s, project, trail: Vec::new() };
    assert!(h2.doc() == live, "same document after reopening");
    assert_eq!(h2.p(|p| p.ledger.full_log().unwrap()), log, "same history");
    assert!(h2.p(|p| p.ledger.replay_matches().unwrap()), "replay gives the same state");
    let k: CableId = id(&r, "cable");
    assert_eq!(members(&mut h2, k), vec![f.w0, f.w5, f.w10]);
    h2.check();
    while !h2.s.docs.is_empty() {
        h2.s.execute("close", &json!({"index": 0})).unwrap();
    }
    drop(h2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Crossing rules C1 to C6, one fixture each. `Ok` lists the members (by tag)
/// and the touched wires; `Err` a part of the refusal.
#[test]
fn the_crossing_rules() {
    type Setup = fn(&mut H);
    let none: Setup = |_| {};
    let bend: Setup = |h| {
        wire(h, json!([[0, 20], [10, 20], [10, 30]]), "B");
    };
    let u_shape: Setup = |h| {
        wire(h, json!([[0, 40], [0, 50], [20, 50], [20, 40]]), "U");
    };
    #[allow(clippy::type_complexity)]
    let cases: Vec<(&str, Setup, (f64, f64), (f64, f64), Result<(Vec<&str>, Vec<&str>), &str>)> = vec![
        ("C1 crossing the inside", none, (28.0, -3.0), (32.0, 18.0), Ok((vec!["W0", "W5", "W10"], vec![]))),
        ("C2 through a bend", bend, (7.0, 23.0), (13.0, 17.0), Ok((vec!["B"], vec![]))),
        ("C3 a slash end on the inside", none, (20.0, 0.0), (20.0, -10.0), Ok((vec!["W0"], vec![]))),
        ("C4 only a wire end", none, (60.0, -2.0), (60.0, 2.0), Err("The slash crosses no wires; nothing was created.")),
        ("C4 an end among crossings", none, (28.0, -3.0), (60.0, 10.0), Ok((vec!["W0", "W5"], vec!["W10"]))),
        ("C5 along a wire", none, (10.0, 0.0), (20.0, 0.0), Err("The slash crosses no wires; nothing was created.")),
        ("C6 one wire crossed twice", u_shape, (-5.0, 45.0), (25.0, 45.0), Ok((vec!["U"], vec![]))),
    ];
    for (name, setup, from, to, want) in cases {
        let mut f = fixture();
        setup(&mut f.h);
        let head = f.h.head();
        let got = slash(&mut f.h, from, to);
        let d = f.h.doc();
        let tag = |c: &str| {
            let c = WireId::from(u128::from_str_radix(c, 16).unwrap());
            d.wires()[&c].number_text().unwrap_or_default().to_string()
        };
        let tags = |v: &Value| v.as_array().unwrap().iter().map(|c| tag(c.as_str().unwrap())).collect::<Vec<_>>();
        match want {
            Ok((members, touched)) => {
                let r = got.unwrap_or_else(|e| panic!("{name}: refused: {e}"));
                assert_eq!(tags(&r["wires"]), members, "{name}: members");
                assert_eq!(tags(&r["touched"]), touched, "{name}: touched");
            }
            Err(message) => {
                let e = got.expect_err(name);
                assert!(e.contains(message), "{name}: {e}");
                assert_eq!(f.h.head(), head, "{name}: nothing written");
            }
        }
    }
}

/// Each refusal leaves the head unchanged and says why; the interactive form keeps its first point after a refusal.
#[test]
fn refusals_write_nothing_and_say_why() {
    let mut f = fixture();
    let first = slash(&mut f.h, (28.0, -3.0), (32.0, 18.0)).unwrap();
    let cable: CableId = id(&first, "cable");
    // The cable has an automatic tag, which the message names.
    let cable_tag = f.h.doc().cables()[&cable].tag().unwrap().to_string();
    let cases: Vec<(&str, Value, String)> = vec![
        (
            "a wire already in a cable",
            json!({"from": [40, 3], "to": [40, 7]}),
            format!("Wire W5 is already in cable {cable_tag}; a wire can be in only one cable. Nothing was created."),
        ),
        ("empty space", json!({"from": [100, 100], "to": [110, 110]}), "The slash crosses no wires; nothing was created.".into()),
        (
            "the plain line only",
            json!({"from": [10, 13], "to": [10, 17]}),
            "The slash crosses no wires; nothing was created. It crosses 1 object that is not a wire.".into(),
        ),
        ("no from", json!({"to": [1, 1]}), "`from` (point [x, y]) is required".into()),
        ("no to", json!({"from": [1, 1]}), "`to` (point [x, y]) is required".into()),
        ("equal points", json!({"from": [1, 1], "to": [1, 1]}), "`from` and `to` must differ".into()),
        ("not a point", json!({"from": "x", "to": [1, 1]}), "`from` must be a point [x, y]".into()),
        ("NaN", json!({"from": [f64::NAN, 0], "to": [1, 1]}), "`from` must be a point [x, y]".into()),
        ("beyond 1e12", json!({"from": [1e13, 0], "to": [1, 1]}), "is not a finite [x,y] point".into()),
        ("tag not a string", json!({"from": [28, -3], "to": [32, 18], "tag": 123}), "`tag` must be text".into()),
    ];
    for (name, params, message) in cases {
        let head = f.h.head();
        let e = f.h.run("cableslash", params).expect_err(name);
        assert!(e.contains(&message), "{name}: {e}");
        assert_eq!(f.h.head(), head, "{name}: head unchanged");
    }
    // Typed JSON the parser rejects never reaches the command, and never panics.
    let head = f.h.head();
    let _ = f.h.s.cmdline(r#"cableslash {"from":[1e309,0],"to":[1,1]}"#);
    let _ = f.h.s.cmdline(r#"cableslash {"from":[NaN,0],"to":[1,1]}"#);
    assert_eq!(f.h.head(), head);
    // Interactive: the refusal is shown and the second-point prompt repeats with the first point.
    f.h.s.start("cableslash").unwrap();
    click(&mut f.h, 40.0, 3.0);
    click(&mut f.h, 40.0, 7.0);
    assert!(f.h.s.running.is_some(), "the command goes on after a refusal");
    assert_eq!(prompt(&f.h), "Specify second point of cable slash or [Undo/Cable]:");
    click(&mut f.h, f64::NAN, 0.0);
    assert_eq!(prompt(&f.h), "Specify second point of cable slash or [Undo/Cable]:");
    f.h.s.cancel();
    assert_eq!(f.h.head(), head);
    // The preview says so in red before the click.
    f.h.s.start("cableslash").unwrap();
    click(&mut f.h, 40.0, 3.0);
    let cursor = Vec2::new(40.0, 7.0);
    f.h.s.cursor = cursor;
    let preview = f.h.s.preview(cursor);
    assert!(preview.iter().any(|e| matches!(&e.kind, EntityKind::Text(t)
        if t.value == "-> refused: 1 wire already in a cable")
        && e.common.color == CColor::Index(1)));
    let red_rings = preview.iter().filter(|e| matches!(e.kind, EntityKind::Circle(_)) && e.common.color == CColor::Index(1)).count();
    assert_eq!(red_rings, 3, "one bold red ring on W5");
    // No wires is a refusal too: red text.
    // From the first point (40,3) to (45,4): between W0 and W5, crossing nothing.
    let empty = Vec2::new(45.0, 4.0);
    f.h.s.cursor = empty;
    let preview = f.h.s.preview(empty);
    assert!(preview.iter().any(|e| matches!(&e.kind, EntityKind::Text(t) if t.value == "-> no wires") && e.common.color == CColor::Index(1)));
    f.h.s.cancel();
    assert_eq!(members(&mut f.h, cable), vec![f.w0, f.w5, f.w10]);
}

/// `cableadd` refuses a conductor already in a cable, as the slash does.
#[test]
fn cableadd_refuses_a_wire_already_in_a_cable() {
    let mut f = fixture();
    let r = slash(&mut f.h, (28.0, -3.0), (32.0, 18.0)).unwrap();
    let cable: CableId = id(&r, "cable");
    let head = f.h.head();
    for params in [json!({"wires": [f.w5.hex()], "tag": "-W2"}), json!({"cable": cable.hex(), "wires": [f.w5.hex()]})] {
        let e = f.h.run("cableadd", params).expect_err("refused");
        assert!(e.contains("Wire W5 is already in cable") && e.contains("Nothing was changed."), "{e}");
        assert_eq!(f.h.head(), head);
    }
    // A wire in no cable can still be added.
    let other = wire(&mut f.h, json!([[0, 60], [60, 60]]), "W60");
    let head = f.h.head();
    let e = f.h.run("cableadd", json!({"wires": [other.hex(), other.hex()]})).expect_err("listed twice");
    assert!(e.contains("`wires` lists wire W60 twice"), "{e}");
    assert_eq!(f.h.head(), head);
    f.h.run("cableadd", json!({"wires": [other.hex()]})).unwrap();
}

/// Erasing the slash keeps the cable; `ecaddelete {cable}` keeps every
/// conductor; undo brings the cable back.
#[test]
fn erasing_the_slash_keeps_the_cable_and_deleting_the_cable_keeps_the_wires() {
    let mut f = fixture();
    let r = slash(&mut f.h, (28.0, -3.0), (32.0, 18.0)).unwrap();
    let (k, item, rid): (CableId, ItemId, RepresentationId) = (id(&r, "cable"), id(&r, "item"), id(&r, "representation"));
    let handle = f.h.handle_of(f.page, item);
    f.h.run("erase", json!({"handles": [handle.hex()]})).unwrap();
    let d = f.h.doc();
    assert_eq!(members(&mut f.h, k), vec![f.w0, f.w5, f.w10], "the cable and its members stay");
    assert!(!d.items().contains_key(&item) && !d.representations().contains_key(&rid), "only the slash went");
    f.h.cmdline("u");

    let before = f.h.doc();
    let head = f.h.head();
    let r = f.h.run("ecaddelete", json!({"cable": k.hex()})).unwrap();
    assert_eq!(f.h.head(), head + 1);
    assert_eq!(r["message"], json!("Cable -W01 deleted; its 3 wires are kept."));
    let d = f.h.doc();
    assert!(d.cables().is_empty());
    assert!(!d.items().contains_key(&item) && !d.representations().contains_key(&rid), "the slash goes with it");
    assert_eq!(d.wires(), before.wires(), "every conductor stays");
    for c in [f.w0, f.w5, f.w10] {
        assert_eq!(crate::common::wire_line(&d, c, f.page), crate::common::wire_line(&before, c, f.page), "routes unchanged");
    }
    let tx = f.h.p(|p| p.ledger.log().last().cloned().unwrap());
    let names: Vec<&str> = tx.ops.iter().map(Op::name).collect();
    assert!(!names.contains(&"ModifyCable"), "{names:?}");
    assert_eq!(names.last(), Some(&"DeleteCable"));
    assert!(matches!(tx.ops.last(), Some(Op::DeleteCable { cable, .. }) if cable.cores.len() == 3), "the cable goes with its cores");
    f.h.cmdline("u");
    assert!(f.h.doc() == before, "undo brings the cable and its slash back");
    // Deleting a member keeps the cable.
    f.h.run("ecaddelete", json!({"wire": f.w5.hex()})).unwrap();
    assert_eq!(members(&mut f.h, k), vec![f.w0, f.w10]);
    assert!(f.h.run("ecaddelete", json!({"cable": "zz"})).is_err());
}

/// Magenta dots where the slash crosses its members, hover on the slash and on a member; a moved
/// member keeps its membership but loses its dot.
#[test]
fn the_drawing_shows_the_cable_and_hover_lists_its_wires() {
    let mut f = fixture();
    let r = slash(&mut f.h, (28.0, -3.0), (32.0, 18.0)).unwrap();
    let (k, item): (CableId, ItemId) = (id(&r, "cable"), id(&r, "item"));
    let uid = uid(&mut f.h, f.page);
    let dots = |h: &mut H| -> Vec<Pt> {
        h.p(|p| overlay_marks(p, uid))
            .into_iter()
            .filter(|m| m.shape == MarkShape::Dot && (m.color.0, m.color.1, m.color.2) == (0x7a, 0x3f, 0xe0))
            .map(|m| Pt::new(m.at.x, m.at.y))
            .collect()
    };
    let got = dots(&mut f.h);
    assert_eq!(got.len(), 3, "{got:?}");
    for want in [Pt::new(28.0 + 4.0 * 3.0 / 21.0, 0.0), Pt::new(28.0 + 4.0 * 8.0 / 21.0, 5.0), Pt::new(28.0 + 4.0 * 13.0 / 21.0, 10.0)] {
        assert!(got.iter().any(|p| p.near(want, 1e-9)), "dot at {want:?} in {got:?}");
    }
    let slash_handle = f.h.handle_of(f.page, item);
    let lines = f.h.p(|p| hover_lines(p, uid, slash_handle)).unwrap();
    assert!(lines[0].starts_with("Cable -W"), "{lines:?}");
    assert_eq!(lines[1], format!("id {}", k.hex()));
    // The view follows the `id` line.
    assert_eq!(lines[2..], ["View: traditional", "Wires: 3", "  W0", "  W5", "  W10"]);
    let w5 = f.h.route_handle(f.page, f.w5);
    let lines = f.h.p(|p| hover_lines(p, uid, w5)).unwrap();
    assert!(lines.iter().any(|l| l.starts_with("In cable -W")), "{lines:?}");
    // Move W5's line away: it leaves both its points, so W5 goes (a wire runs
    // between two points), but the core stays in the cable, on the moved line, and the slash is drawn on to it.
    let before = f.h.p(|p| hover_lines(p, uid, slash_handle)).unwrap();
    let line = f.h.route_of(f.page, f.w5);
    f.h.run("move", json!({"handles": [w5.hex()], "delta": [0, 50]})).unwrap();
    let positions: Vec<CorePosition> = f.h.doc().cables()[&k].cores.iter().map(|m| m.position).collect();
    assert_eq!(
        positions,
        vec![CorePosition::Wire(f.w0), CorePosition::Route { route: line, landed: None }, CorePosition::Wire(f.w10)],
        "membership stays"
    );
    let now = dots(&mut f.h);
    assert!(now.len() == 3 && now.iter().any(|p| (p.y - 55.0).abs() < 1e-6), "a dot on the moved line: {now:?}");
    let lines = f.h.p(|p| hover_lines(p, uid, slash_handle)).unwrap();
    assert_eq!(lines.len(), before.len(), "hover still lists three cores: {lines:?}");
    assert!(lines.iter().any(|l| *l == "  W0") && lines.iter().any(|l| *l == "  W10"), "{lines:?}");
}

/// The debugger trail of a cable lists its members first, in member order.
#[test]
fn the_debugger_trail_goes_from_cable_to_its_wires_in_order() {
    let mut f = fixture();
    let r = slash(&mut f.h, (32.0, 18.0), (28.0, -3.0)).unwrap();
    let (k, rid): (CableId, RepresentationId) = (id(&r, "cable"), id(&r, "representation"));
    let d = f.h.doc();
    assert_eq!(
        used_by(&d, ObjectId::Cable(k)),
        vec![ObjectId::Wire(f.w10), ObjectId::Wire(f.w5), ObjectId::Wire(f.w0), ObjectId::Representation(rid)]
    );
}

/// `n` short vertical wires at x = 0, 1, 2 …, committed in one transaction straight to the ledger
/// (a fixture: drawing them one by one would take too long). The page is redrawn by the next edit.
fn many_wires(h: &mut H, n: usize) {
    let xs: Vec<f64> = (0..n).map(|i| i as f64).collect();
    wires_at(h, &xs);
}

/// Short vertical wires from y -1 to 1 at each x, in that order (IDs ascend along `xs`), committed
/// as [`many_wires`] does.
fn wires_at(h: &mut H, xs: &[f64]) {
    h.cfg(|p| {
        let page = p.ledger.document().page_order()[0];
        let style = Style { layer: p.default_layer, color: Color::ByLayer, linetype: "ByLayer".parse().unwrap(), lineweight: -1 };
        let (ops, _) = crate::common::wired_lines(&mut p.ids, page, style, xs.len(), |i| {
            let x = xs.get(i).copied().unwrap_or_default();
            (Pt::new(x, -1.0), Pt::new(x, 1.0))
        });
        p.ledger.commit(Author::User, "many wires", ops).unwrap();
    });
}

/// More than `MAX_CABLE_MEMBERS` crossed wires are refused, exactly that
/// many are accepted, and huge coordinates never panic.
#[test]
#[ignore = "slow: 10,001 wires to reach the cable member cap"]
fn hostile_slashes_never_panic() {
    assert_eq!(MAX_CABLE_MEMBERS, 10_000);
    let mut h = H::new(SEED);
    many_wires(&mut h, MAX_CABLE_MEMBERS + 1);
    let head = h.head();
    let e = h.s.execute("cableslash", &json!({"from": [-1, 0], "to": [MAX_CABLE_MEMBERS as f64 + 1.0, 0]})).unwrap_err();
    assert!(e.to_string().contains("The slash crosses more than 10000 wires; nothing was created."), "{e}");
    assert_eq!(h.head(), head);
    // One fewer: the last wire is outside the slash.
    let r = h.s.execute("cableslash", &json!({"from": [-1, 0], "to": [MAX_CABLE_MEMBERS as f64 - 0.5, 0]})).unwrap();
    assert_eq!(r["wires"].as_array().unwrap().len(), MAX_CABLE_MEMBERS);
    assert_eq!(h.head(), head + 1);
    h.check();
    // The cap holds for the whole cable: one more wire through `cableadd` is refused.
    let cable = r["cable"].as_str().unwrap().to_string();
    // The one wire the slash did not take (IDs do not follow creation order).
    let taken: Vec<&str> = r["wires"].as_array().unwrap().iter().map(|c| c.as_str().unwrap()).collect();
    let last = h.doc().wires().keys().copied().find(|c| !taken.contains(&c.hex().as_str())).unwrap();
    let e = h.s.execute("cableadd", &json!({"cable": cable, "wires": [last.hex()]})).unwrap_err();
    assert!(e.to_string().contains("a cable holds at most 10000 wires"), "{e}");
    assert_eq!(h.head(), head + 1);

    let mut f = fixture();
    let _ = f.h.run("cableslash", json!({"from": [-1e12, -1e12], "to": [1e12, 1e12]}));
    let _ = f.h.run("cableslash", json!({"from": [-1e12, 0], "to": [1e12, 1e-300]}));
    let _ = f.h.run("cableslash", json!({"from": [0, 0], "to": [1e-300, 0]}));
    f.h.s.start("cableslash").unwrap();
    click(&mut f.h, -1e12, -1e12);
    for cursor in [Vec2::new(1e12, 1e12), Vec2::new(f64::NAN, 0.0), Vec2::new(f64::INFINITY, 1.0), Vec2::new(-1e12, -1e12)] {
        f.h.s.cursor = cursor;
        let _ = f.h.s.preview(cursor);
    }
    f.h.s.cancel();
    f.h.check();
}

/// Sort order: crossings closer together than the tolerance, with wire IDs in
/// shuffled order against their positions, never panic (the order must be a total order) and give
/// the same member order every time; crossings within tolerance of each other go by wire ID.
#[test]
fn crossings_closer_than_the_tolerance_are_ordered_without_panicking() {
    const N: usize = 2_000;
    // A fixed shuffle of positions 0.6e-6 apart (tolerance 1e-6): neighbours tie, next-but-one
    // neighbours do not.
    let mut xs: Vec<f64> = (0..N).map(|i| i as f64 * 0.6e-6).collect();
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    for i in (1..N).rev() {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        xs.swap(i, (state >> 33) as usize % (i + 1));
    }
    let run = || {
        let mut h = H::new(SEED);
        wires_at(&mut h, &xs);
        let r = h.s.execute("cableslash", &json!({"from": [-1, 0], "to": [1, 0]})).unwrap();
        r["wires"].as_array().unwrap().iter().map(|c| c.as_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    let first = run();
    assert_eq!(first.len(), N);
    assert_eq!(run(), first, "the same order every time");
    // Two wires at the same point: by ID.
    let mut h = H::new(SEED);
    wires_at(&mut h, &[0.5, 0.0, 0.0]);
    let r = h.s.execute("cableslash", &json!({"from": [-1, 0], "to": [1, 0]})).unwrap();
    let got: Vec<&str> = r["wires"].as_array().unwrap().iter().map(|c| c.as_str().unwrap()).collect();
    let mut tied = got[..2].to_vec();
    tied.sort();
    assert_eq!(got[..2], tied[..], "a tie goes by wire ID");
}

const SEED_CROSSING: u64 = 404;

/// Three parallel wires W0, W5, W10 (by their y) and a plain line at y = 15.
struct FCrossing {
    h: H,
    page: PageId,
    w0: WireId,
    w5: WireId,
    w10: WireId,
    plain: ItemId,
}

fn wire_crossing(h: &mut H, pts: &[(f64, f64)]) -> WireId {
    // These fixtures stack wires on one another on purpose; they stay separate wires (lines are
    // not joined; each wire runs point to point).
    id(&h.wire_pp(pts).unwrap(), "wire")
}

fn fixture_crossing(seed: u64) -> FCrossing {
    let mut h = H::numbered(seed);
    h.s.viewport_px = (1280.0, 800.0);
    let w0 = wire_crossing(&mut h, &[(0.0, 0.0), (60.0, 0.0)]);
    let w5 = wire_crossing(&mut h, &[(0.0, 5.0), (60.0, 5.0)]);
    let w10 = wire_crossing(&mut h, &[(0.0, 10.0), (60.0, 10.0)]);
    h.run("line", json!({"points": [[0, 15], [60, 15]]})).unwrap();
    h.run("zoom", json!({"mode": "extents"})).unwrap();
    let page = h.first_page();
    let plain = plain_items(&h.doc());
    assert_eq!(plain.len(), 1, "one plain line");
    FCrossing { h, page, w0, w5, w10, plain: plain[0] }
}

/// Items that belong to no representation.
fn plain_items(d: &Document) -> Vec<ItemId> {
    d.items().keys().filter(|i| !d.representations().values().any(|r| r.items.contains(i))).copied().collect()
}

fn hexes(v: &Value, key: &str) -> Vec<String> {
    v[key].as_array().map(|a| a.iter().map(|x| x.as_str().unwrap().to_string()).collect()).unwrap_or_default()
}

fn members_crossing(d: &Document, k: CableId) -> Vec<WireId> {
    d.cables()[&k].cores.iter().filter_map(|m| m.wire()).collect()
}

/// Every conductor with its ends and the items of its representations, for "unchanged" checks.
fn conductors_snapshot(d: &Document) -> Vec<String> {
    d.wires()
        .iter()
        .map(|(c, x)| {
            let reps: Vec<String> = ecad_electrical::wires::routes::routes_of_wire(d, *c)
                .into_iter()
                .flat_map(|r| d.representations_of(Subject::Route(r)).map(|(rid, r)| (rid, r.clone())).collect::<Vec<_>>())
                .map(|(rid, r)| format!("{rid:?} {r:?} {:?}", r.items.iter().map(|i| &d.items()[i]).collect::<Vec<_>>()))
                .collect();
            format!("{c:?} {x:?} {reps:?}")
        })
        .collect()
}

fn last_tx(h: &mut H) -> Transaction {
    h.p(|p| p.ledger.log().last().cloned()).unwrap()
}

fn click_crossing(h: &mut H, x: f64, y: f64) {
    let at = Vec2::new(x, y);
    h.s.cursor = at;
    h.s.input(Input::Point(at)).unwrap();
    h.check();
}

fn last_log(h: &H) -> String {
    h.s.log.last().cloned().unwrap_or_default()
}

/// Distinct centres of the circles in a preview (one per ring, however many strokes it has).
fn ring_centres(e: &[ecad_canvas::doc::Entity]) -> Vec<(i64, i64)> {
    let mut out: Vec<(i64, i64)> = e
        .iter()
        .filter_map(|x| match &x.kind {
            ecad_canvas::doc::EntityKind::Circle(c) => Some(((c.center.x * 1e6).round() as i64, (c.center.y * 1e6).round() as i64)),
            _ => None,
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

// ------------------------------------------------------------------ One transaction

/// One transaction, ops exactly CreateCable, AddItem, LinkRepresentation, members in crossing
/// order with `core` None, the plain line ignored and reported, conductors untouched.
#[test]
fn one_transaction_with_members_in_crossing_order_and_conductors_unchanged() {
    for (from, to, reversed) in [((28.0, -3.0), (32.0, 18.0), false), ((32.0, 18.0), (28.0, -3.0), true)] {
        let mut f = fixture_crossing(SEED_CROSSING);
        let before = f.h.doc();
        let head = f.h.head();
        let r = slash(&mut f.h, from, to).unwrap();
        assert_eq!(f.h.head(), head + 1, "exactly one transaction");
        let d = f.h.doc();
        let k: CableId = id(&r, "cable");
        let want = if reversed { vec![f.w10, f.w5, f.w0] } else { vec![f.w0, f.w5, f.w10] };
        assert_eq!(members_crossing(&d, k), want, "crossing order from `from` to `to`");
        assert!(d.cables()[&k].cores.iter().all(|m| m.label.is_none()), "core stays None");
        // An automatic tag when none is given.
        assert!(d.cables()[&k].tag().is_some_and(|t| t.starts_with("-W")), "an automatic tag");
        let want_hex: Vec<String> = want.iter().map(|c| c.hex()).collect();
        assert_eq!(hexes(&r, "wires"), want_hex);
        // The plain line is reported, not taken.
        assert_eq!(hexes(&r, "ignored"), vec![f.plain.hex()]);
        assert!(hexes(&r, "touched").is_empty());
        assert_eq!(conductors_snapshot(&d), conductors_snapshot(&before), "conductors unchanged");
        // The op list, in order.
        let tx = last_tx(&mut f.h);
        assert_eq!(tx.label, "Cable slash");
        assert_eq!(tx.ops.len(), 3, "{:?}", tx.ops);
        // The new cable carries its cores, in crossing order.
        let Op::CreateCable { id: created, cable } = &tx.ops[0] else { panic!("op 0 is CreateCable: {:?}", tx.ops[0]) };
        assert_eq!(*created, k);
        assert_eq!(cable.cores.len(), want.len(), "{:?}", cable.cores);
        for (i, (member, c)) in cable.cores.iter().zip(&want).enumerate() {
            assert!(member.wire() == Some(*c) && member.label.is_none(), "core {i}: {member:?}");
        }
        let item: ItemId = id(&r, "item");
        match &tx.ops[1] {
            Op::AddItem { id, item: it } => {
                assert_eq!(*id, item);
                assert_eq!(it.page, f.page);
                match &it.kind {
                    ItemKind::Primitive(Primitive::Line { a, b }) => {
                        assert_eq!((a.x, a.y, b.x, b.y), (from.0, from.1, to.0, to.1), "slash geometry from -> to");
                    }
                    other => panic!("slash is a line: {other:?}"),
                }
                // The same style as a new wire.
                let wire_item = crate::common::wire_line(&d, f.w0, f.page).unwrap().0;
                assert_eq!(it.style, d.items()[&wire_item].style, "slash in the wire style (O4)");
            }
            other => panic!("op 1 is AddItem: {other:?}"),
        }
        match &tx.ops[2] {
            Op::LinkRepresentation { id: rid, rep } => {
                assert_eq!(rid.hex(), r["representation"].as_str().unwrap());
                assert_eq!(rep.subject, Subject::Cable(k));
                assert_eq!(rep.page, f.page);
                let cores = d.cables()[&k].cores.iter().map(|c| c.id).collect();
                assert_eq!(rep.form, Form::Slash { cores });
                assert_eq!(rep.role, ecad_model::Role::Slash);
                assert_eq!(rep.items, vec![item]);
                assert!(rep.connection_points.is_empty());
            }
            other => panic!("op 2 is LinkRepresentation: {other:?}"),
        }
    }
}

/// 1, 2 and 7 parallel wires each give one cable of exactly those wires.
#[test]
fn n_parallel_wires_give_one_cable_of_exactly_n() {
    for n in [1usize, 2, 7] {
        let mut h = H::new(SEED_CROSSING + n as u64);
        let ws: Vec<WireId> = (0..n).map(|i| wire_crossing(&mut h, &[(0.0, i as f64 * 3.0), (50.0, i as f64 * 3.0)])).collect();
        // A wire elsewhere that the slash does not reach.
        let other = wire_crossing(&mut h, &[(100.0, 0.0), (150.0, 0.0)]);
        let r = slash(&mut h, (25.0, -1.0), (25.0, n as f64 * 3.0)).unwrap();
        let k: CableId = id(&r, "cable");
        let d = h.doc();
        assert_eq!(members_crossing(&d, k), ws, "{n} wires");
        assert!(!members_crossing(&d, k).contains(&other));
        assert_eq!(d.cables().len(), 1);
    }
}

/// The interactive echo names the cable, the wires and the ignored line.
#[test]
fn the_echo_reports_ignored_lines() {
    let mut f = fixture_crossing(SEED_CROSSING);
    f.h.s.start("cableslash").unwrap();
    click_crossing(&mut f.h, 28.0, -3.0);
    click_crossing(&mut f.h, 32.0, 18.0);
    assert!(f.h.s.running.is_none(), "the command ends after a commit");
    let log = f.h.s.log.join("\n");
    let d = f.h.doc();
    let k = *d.cables().keys().next().unwrap();
    assert!(log.contains(&format!("Cable {} created with 3 wires: ", d.cables()[&k].tag().unwrap())), "{log}");
    // A wire is named by its number.
    for w in [f.w0, f.w5, f.w10] {
        let n = d.wires()[&w].number_text().unwrap().to_string();
        assert!(log.contains(&n), "{n} in {log}");
    }
    assert!(log.contains("1 object that is not a wire was ignored."), "{log}");
    assert!(!log.contains("touched at its end"), "{log}");
}

/// Tags name wires; more than five are summarised as "and N more".
#[test]
fn wire_names_use_tags_and_are_capped_at_five() {
    let mut h = H::new(SEED_CROSSING);
    let ws: Vec<WireId> = (0..7).map(|i| wire_crossing(&mut h, &[(0.0, i as f64), (10.0, i as f64)])).collect();
    h.run("wirenumber", json!({"wire": ws[0].hex(), "value": "W1"})).unwrap();
    h.s.start("cableslash").unwrap();
    click_crossing(&mut h, 5.0, -1.0);
    click_crossing(&mut h, 5.0, 7.0);
    let log = h.s.log.join("\n");
    assert!(log.contains("created with 7 wires: W1, "), "{log}");
    assert!(log.contains("and 2 more"), "{log}");
}

// ------------------------------------------------------------------ Undo

/// `u` removes cable, members, slash and representation in one step; `redo`
/// restores all of them with the same IDs.
#[test]
fn undo_removes_cable_and_slash_in_one_step_and_redo_restores_the_same_ids() {
    let mut f = fixture_crossing(SEED_CROSSING);
    let before = f.h.doc();
    let r = slash(&mut f.h, (28.0, -3.0), (32.0, 18.0)).unwrap();
    let after = f.h.doc();
    let head = f.h.head();
    f.h.run("u", Value::Null).unwrap();
    assert_eq!(f.h.head(), head + 1, "one undo transaction");
    let d = f.h.doc();
    assert_eq!(d, before, "cable, members, slash item and representation all gone in one step");
    assert!(d.cables().is_empty());
    let item: ItemId = id(&r, "item");
    assert!(!d.items().contains_key(&item));
    assert!(f.h.lines_on(f.page).len() == 4, "only the three wires and the plain line are drawn");
    f.h.run("redo", Value::Null).unwrap();
    assert_eq!(f.h.doc(), after, "redo gives back the same cable, members, slash and IDs");
    let k: CableId = id(&r, "cable");
    assert_eq!(members_crossing(&f.h.doc(), k), vec![f.w0, f.w5, f.w10]);
    assert!(f.h.doc().items().contains_key(&item));
    // Undo again after redo, then a typed `u` at the command line behaves the same.
    f.h.cmdline("u");
    assert_eq!(f.h.doc(), before);
    f.h.cmdline("redo");
    assert_eq!(f.h.doc(), after);
}

/// For the interactive form, the click commit is undone in one step too.
#[test]
fn undo_after_an_interactive_slash_is_one_step() {
    let mut f = fixture_crossing(SEED_CROSSING);
    let before = f.h.doc();
    f.h.s.start("cableslash").unwrap();
    click_crossing(&mut f.h, 28.0, -3.0);
    click_crossing(&mut f.h, 32.0, 18.0);
    let after = f.h.doc();
    assert_eq!(after.cables().len(), 1);
    f.h.cmdline("u");
    assert_eq!(f.h.doc(), before);
    f.h.cmdline("redo");
    assert_eq!(f.h.doc(), after);
}

// ------------------------------------------------------------------ Save, reopen and replay

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("ecad-tester-004-{name}-{}", ecad_store::disk::unique()));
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

/// Save, close and reopen give the same cable, members, order and representation, and replay
/// equals the live state; the reopened cable still undoes and redoes.
#[test]
fn save_close_reopen_keeps_cable_members_order_and_slash() {
    let dir = TempDir::new("reopen");
    let mut f = fixture_crossing(SEED_CROSSING);
    f.h.cfg(|p| p.storage.persistence = Persistence::File);
    // Reversed slash, so stored order differs from ID or creation order.
    let r = slash(&mut f.h, (32.0, 18.0), (28.0, -3.0)).unwrap();
    f.h.run("cableslash", json!({"from": [80, -1], "to": [80, 1], "tag": "C2"})).unwrap_err();
    let k: CableId = id(&r, "cable");
    let path = dir.path("slash.ecad");
    f.h.run("saveas", json!({"path": path})).unwrap();
    let live = f.h.doc();
    let log = f.h.p(|p| p.ledger.full_log().unwrap());
    close_all(&mut f.h.s);

    let mut s = Session::empty();
    let (project, _) = ProjectHandle::open_file(&mut s, &path, 99).unwrap();
    let mut h2 = H { s, project, trail: Vec::new() };
    let d = h2.doc();
    assert_eq!(d, live, "same cable, members, order, slash item and representation");
    assert_eq!(members_crossing(&d, k), vec![f.w10, f.w5, f.w0]);
    assert_eq!(h2.p(|p| p.ledger.full_log().unwrap()), log, "same history");
    assert!(h2.p(|p| p.ledger.replay_matches().unwrap()), "replay equals the live state");
    h2.check();
    let (rid, rep) = d.representations_of(Subject::Cable(k)).next().unwrap();
    assert_eq!(rid.hex(), r["representation"].as_str().unwrap());
    assert_eq!(rep.role, ecad_model::Role::Slash);
    // The reopened slash still refuses a second cable over the same wire and undoes in one step.
    let head = h2.head();
    let e = h2.run("cableslash", json!({"from": [40, 3], "to": [40, 7]})).unwrap_err();
    assert!(e.contains("already in cable"), "{e}");
    assert_eq!(h2.head(), head);
    h2.run("u", Value::Null).unwrap();
    assert!(h2.doc().cables().is_empty());
    h2.run("redo", Value::Null).unwrap();
    assert_eq!(h2.doc(), live);
    // Save again and reopen once more: still equal.
    h2.write().unwrap();
    let live2 = h2.doc();
    close_all(&mut h2.s);
    let mut s = Session::empty();
    let (project, _) = ProjectHandle::open_file(&mut s, &path, 100).unwrap();
    let mut h3 = H { s, project, trail: Vec::new() };
    assert_eq!(h3.doc(), live2);
    h3.check();
}

/// Replaying the history from scratch gives the same state after every slash step, including
/// refusals, undo, redo, erase and cable delete.
#[test]
fn replay_equals_live_after_every_step() {
    let mut f = fixture_crossing(SEED_CROSSING);
    let r = slash(&mut f.h, (28.0, -3.0), (32.0, 18.0)).unwrap();
    let _ = slash(&mut f.h, (40.0, 3.0), (40.0, 7.0));
    f.h.run("u", Value::Null).unwrap();
    f.h.run("redo", Value::Null).unwrap();
    let item: ItemId = id(&r, "item");
    let hd = f.h.handle_of(f.page, item);
    f.h.run("erase", json!({"handles": [hd.hex()]})).unwrap();
    f.h.run("ecaddelete", json!({"cable": r["cable"]})).unwrap();
    f.h.run("u", Value::Null).unwrap();
    assert!(f.h.p(|p| p.ledger.replay_matches().unwrap()));
    // `check` (run after every step above) already asserted replay and projection each time.
}

// ------------------------------------------------------------------ Refusals

/// Each refusal leaves head and document unchanged, with its message, for the JSON form.
#[test]
fn refusals_leave_the_head_unchanged_with_a_clear_message() {
    let mut f = fixture_crossing(SEED_CROSSING);
    let first = slash(&mut f.h, (28.0, -3.0), (32.0, 18.0)).unwrap();
    let k: CableId = id(&first, "cable");
    let w5 = f.w5.hex();
    let cases: Vec<(&str, (f64, f64), (f64, f64), String)> = vec![
        ("empty space", (100.0, 100.0), (110.0, 110.0), "The slash crosses no wires; nothing was created.".into()),
        (
            "plain line only",
            (10.0, 13.0),
            (10.0, 17.0),
            "The slash crosses no wires; nothing was created. It crosses 1 object that is not a wire.".into(),
        ),
        // The message names the wire by its number after "Wire" ("Wire c4516ba9… is already in
        // cable 5d80fc29…").
        ("W5 already in a cable", (40.0, 3.0), (40.0, 7.0), format!("Wire {} is already in cable ", f.h.doc().wires()[&f.w5].number_text().unwrap())),
    ];
    for (what, from, to, msg) in cases {
        let before = f.h.doc();
        let head = f.h.head();
        let e = slash(&mut f.h, from, to).unwrap_err();
        assert_eq!(f.h.head(), head, "{what}: head unchanged");
        assert_eq!(f.h.doc(), before, "{what}: nothing written");
        assert!(
            e.contains(&msg),
            "{what}: {e:?}
 want {msg:?}"
        );
        if what.starts_with("W5") {
            assert!(e.starts_with("Wire "), "{e}");
            // The cable has a tag, and the message names it.
            assert!(e.contains("cable -W"), "{what}: names the cable: {e}");
            assert!(e.ends_with("; a wire can be in only one cable. Nothing was created."), "{e}");
        }
    }
    // A slash over W5 and a free wire is refused as a whole (no partial cable).
    let free = wire_crossing(&mut f.h, &[(70.0, 0.0), (70.0, 30.0)]);
    let head = f.h.head();
    let e = slash(&mut f.h, (30.0, 4.0), (80.0, 6.0)).unwrap_err();
    assert!(e.contains("already in cable"), "{e}");
    assert_eq!(f.h.head(), head);
    assert!(f.h.doc().cables().values().all(|c| !c.cores.iter().any(|m| m.wire() == Some(free))));
    // With tags, the names are the tags.
    f.h.run("wirenumber", json!({"wire": w5, "value": "W5"})).unwrap();
    f.h.run("setprop", json!({"cable": k.hex(), "key": "tag", "value": "C1"})).unwrap();
    let e = slash(&mut f.h, (40.0, 3.0), (40.0, 7.0)).unwrap_err();
    assert!(e.contains("Wire W5 is already in cable -C01; a wire can be in only one cable. Nothing was created."), "{e}");
}

/// Interactive: a refused second point writes nothing, echoes the message and keeps the first
/// point at the step-2 prompt; another second point then commits.
#[test]
fn interactive_refusal_keeps_the_first_point() {
    let mut f = fixture_crossing(SEED_CROSSING);
    slash(&mut f.h, (28.0, -3.0), (32.0, 18.0)).unwrap();
    let head = f.h.head();
    f.h.s.start("cableslash").unwrap();
    assert_eq!(prompt(&f.h), "Specify first point of cable slash or [Cable]:");
    click_crossing(&mut f.h, 50.0, 3.0);
    assert_eq!(prompt(&f.h), "Specify second point of cable slash or [Undo/Cable]:");
    click_crossing(&mut f.h, 50.0, 7.0);
    assert_eq!(f.h.head(), head, "refused: nothing written");
    assert!(last_log(&f.h).contains("already in cable"), "{}", last_log(&f.h));
    assert!(f.h.s.running.is_some(), "the command goes on");
    assert_eq!(prompt(&f.h), "Specify second point of cable slash or [Undo/Cable]:");
    // Same first point, a second point in empty space: crosses no wires, refused, prompt stays.
    click_crossing(&mut f.h, 50.0, 4.0);
    assert_eq!(f.h.head(), head);
    assert_eq!(last_log(&f.h), "The slash crosses no wires; nothing was created.");
    assert_eq!(prompt(&f.h), "Specify second point of cable slash or [Undo/Cable]:");
    // Esc: nothing written, command ends.
    f.h.s.input(Input::Cancel).unwrap();
    assert!(f.h.s.running.is_none());
    assert_eq!(f.h.head(), head);
}

/// `cableadd` also refuses a conductor already in a cable, head unchanged.
#[test]
fn cableadd_refuses_a_wire_in_a_cable_and_keeps_the_document() {
    let mut f = fixture_crossing(SEED_CROSSING);
    slash(&mut f.h, (28.0, -3.0), (32.0, 18.0)).unwrap();
    let head = f.h.head();
    let before = f.h.doc();
    let e = f.h.run("cableadd", json!({"wires": [f.w5.hex()], "tag": "X"})).unwrap_err();
    assert!(e.contains("already in cable") && e.contains("only one cable"), "{e}");
    assert_eq!(f.h.head(), head);
    assert_eq!(f.h.doc(), before);
}

/// Read-only: the slash behaves like the other ECAD edits on a read-only project, and Save is
/// still refused there, so the other session's file stays as it was.
#[test]
fn read_only_project_treats_the_slash_like_other_ecad_edits() {
    let dir = TempDir::new("readonly");
    let mut f = fixture_crossing(SEED_CROSSING);
    f.h.cfg(|p| p.storage.persistence = Persistence::File);
    let path = dir.path("shared.ecad");
    f.h.run("saveas", json!({"path": path})).unwrap();
    let mut s = Session::empty();
    let (project, summary) = ProjectHandle::open_file(&mut s, &path, 7).unwrap();
    assert!(summary.contains("read-only"), "{summary}");
    let mut h2 = H { s, project, trail: Vec::new() };
    let file = std::fs::read(&path).unwrap();
    let w = h2.run("wire", json!({"points": [[0, 40], [60, 40]]})).is_ok();
    let sl = h2.run("cableslash", json!({"from": [28, -3], "to": [32, 18]}));
    assert_eq!(sl.is_ok(), w, "the slash behaves like `wire_crossing` on a read-only project: {sl:?}");
    assert!(h2.write().is_err(), "Save refused read-only");
    assert_eq!(std::fs::read(&path).unwrap(), file, "the other session's file is untouched");
    // The quick-start limitation: "edits work in memory; use Save As to keep them".
    let k: CableId = id(&sl.unwrap(), "cable");
    let live = h2.doc();
    let copy = dir.path("mine.ecad");
    h2.run("saveas", json!({"path": copy})).unwrap();
    assert!(!h2.p(|p| p.unsaved()));
    assert_eq!(std::fs::read(&path).unwrap(), file, "Save As does not touch the original");
    close_all(&mut h2.s);
    let mut s = Session::empty();
    let (project, summary) = ProjectHandle::open_file(&mut s, &copy, 8).unwrap();
    assert!(!summary.contains("read-only"), "{summary}");
    let mut h3 = H { s, project, trail: Vec::new() };
    assert_eq!(h3.doc(), live, "the copy keeps the wire and the cable made while read-only");
    assert_eq!(members_crossing(&h3.doc(), k), vec![f.w0, f.w5, f.w10]);
    h3.check();
}

// ------------------------------------------------------------------ Erase, delete and move

/// Erasing the slash keeps the cable and members (only the representation
/// goes); `ecaddelete {cable}` then deletes the cable and keeps every conductor.
#[test]
fn erase_keeps_the_cable_and_delete_keeps_the_conductors() {
    let mut f = fixture_crossing(SEED_CROSSING);
    let conductors = conductors_snapshot(&f.h.doc());
    let r = slash(&mut f.h, (28.0, -3.0), (32.0, 18.0)).unwrap();
    let k: CableId = id(&r, "cable");
    let item: ItemId = id(&r, "item");
    let hd = f.h.handle_of(f.page, item);
    f.h.run("erase", json!({"handles": [hd.hex()]})).unwrap();
    let d = f.h.doc();
    assert_eq!(members_crossing(&d, k), vec![f.w0, f.w5, f.w10], "the cable and its members stay");
    assert!(!d.items().contains_key(&item), "the slash item is gone");
    assert_eq!(d.representations_of(Subject::Cable(k)).count(), 0, "the representation is gone");
    let tx = last_tx(&mut f.h);
    assert!(tx.ops.iter().all(|o| matches!(o, Op::RemoveItem { .. } | Op::UnlinkRepresentation { .. })), "{:?}", tx.ops);
    // The cable still blocks: its wires are still members.
    assert!(slash(&mut f.h, (40.0, 3.0), (40.0, 7.0)).unwrap_err().contains("already in cable"));
    // Delete the cable.
    let head = f.h.head();
    f.h.run("ecaddelete", json!({"cable": k.hex()})).unwrap();
    assert_eq!(f.h.head(), head + 1, "one transaction");
    let d = f.h.doc();
    assert!(d.cables().is_empty());
    assert_eq!(conductors_snapshot(&d), conductors, "every conductor, its ends and route kept");
    // Now the wires are free again.
    slash(&mut f.h, (40.0, 3.0), (40.0, 7.0)).unwrap();
}

/// `ecaddelete {cable}` with its slash still drawn removes the slash and the
/// cable (with its cores) in one transaction, in that op order, and undo brings it all back.
#[test]
fn deleting_a_cable_with_its_slash_removes_both_and_undoes() {
    let mut f = fixture_crossing(SEED_CROSSING);
    let conductors = conductors_snapshot(&f.h.doc());
    let r = slash(&mut f.h, (28.0, -3.0), (32.0, 18.0)).unwrap();
    let with = f.h.doc();
    let k: CableId = id(&r, "cable");
    f.h.run("ecaddelete", json!({"cable": k.hex()})).unwrap();
    let echo = last_log(&f.h);
    let tx = last_tx(&mut f.h);
    let kinds: Vec<&str> = tx
        .ops
        .iter()
        .map(|o| match o {
            Op::RemoveItem { .. } => "item",
            Op::UnlinkRepresentation { .. } => "unlink",
            Op::DeleteCable { .. } => "cable",
            _ => "other",
        })
        .collect();
    // `RemoveItem` and `UnlinkRepresentation` replay to the same state in either order (checked by
    // the harness), so either order is accepted here.
    assert!(kinds == ["item", "unlink", "cable"] || kinds == ["unlink", "item", "cable"], "{:?}", tx.ops);
    // The DeleteCable carries the whole cable, its three cores included.
    let deleted = tx.ops.iter().find_map(|o| if let Op::DeleteCable { cable, .. } = o { Some(cable) } else { None }).unwrap();
    assert_eq!(deleted, &with.cables()[&k]);
    assert_eq!(deleted.cores.len(), 3);
    let d = f.h.doc();
    assert!(d.cables().is_empty() && !d.items().contains_key(&id::<ItemId>(&r, "item")));
    assert_eq!(conductors_snapshot(&d), conductors);
    let _ = echo; // the echo text is checked through the command line below
    f.h.run("u", Value::Null).unwrap();
    assert_eq!(f.h.doc(), with);
    f.h.cmdline(&format!("ecaddelete {}", json!({"cable": k.hex()})));
    assert!(f.h.s.log.join("\n").contains("its 3 wires are kept"), "{:?}", f.h.s.log.last());
}

/// Moving member wires (and the slash) changes no membership; deleting a member wire leaves the
/// cable, even empty.
#[test]
fn scope4_moving_wires_or_the_slash_keeps_membership_and_an_emptied_cable_stays() {
    let mut f = fixture_crossing(SEED_CROSSING);
    let r = slash(&mut f.h, (28.0, -3.0), (32.0, 18.0)).unwrap();
    let k: CableId = id(&r, "cable");
    // Moving W5's line off both its points ends W5, but its core stays in the
    // cable, on the moved line; undo brings W5 back.
    let route = f.h.route_handle(f.page, f.w5);
    let line = f.h.route_of(f.page, f.w5);
    f.h.run("move", json!({"handles": [route.hex()], "delta": [0, 50]})).unwrap();
    let positions: Vec<ecad_model::CorePosition> = f.h.doc().cables()[&k].cores.iter().map(|m| m.position).collect();
    assert_eq!(
        positions,
        vec![
            ecad_model::CorePosition::Wire(f.w0),
            ecad_model::CorePosition::Route { route: line, landed: None },
            ecad_model::CorePosition::Wire(f.w10)
        ]
    );
    f.h.run("u", Value::Null).unwrap();
    assert_eq!(members_crossing(&f.h.doc(), k), vec![f.w0, f.w5, f.w10]);
    let slash_h = f.h.handle_of(f.page, id(&r, "item"));
    f.h.run("move", json!({"handles": [slash_h.hex()], "delta": [500, 0]})).unwrap();
    assert_eq!(members_crossing(&f.h.doc(), k), vec![f.w0, f.w5, f.w10]);
    for w in [f.w0, f.w5, f.w10] {
        f.h.run("ecaddelete", json!({"wire": w.hex()})).unwrap();
    }
    let d = f.h.doc();
    assert!(d.cables().contains_key(&k), "an emptied cable stays");
    assert!(d.cables()[&k].cores.is_empty());
}

// ------------------------------------------------------------------ Interactive and JSON forms

fn interactive_slash(h: &mut H, from: (f64, f64), to: (f64, f64)) {
    h.s.start("cableslash").unwrap();
    click_crossing(h, from.0, from.1);
    click_crossing(h, to.0, to.1);
}

/// The interactive form and the JSON form give identical transactions for the
/// same points (the same seed, so even the IDs match; only wall-clock times may differ).
#[test]
fn interactive_and_json_give_identical_transactions() {
    for (from, to) in [((28.0, -3.0), (32.0, 18.0)), ((32.0, 18.0), (28.0, -3.0)), ((28.0, -3.0), (60.0, 10.0))] {
        let mut a = fixture_crossing(SEED_CROSSING);
        slash(&mut a.h, from, to).unwrap();
        let mut b = fixture_crossing(SEED_CROSSING);
        interactive_slash(&mut b.h, from, to);
        assert_eq!(history(&mut a.h), history(&mut b.h), "{from:?} -> {to:?}");
        assert_eq!(a.h.doc(), b.h.doc());
    }
    // Typed points at the prompts, including relative polar input.
    let mut a = fixture_crossing(SEED_CROSSING);
    slash(&mut a.h, (30.0, -3.0), (30.0, 17.0)).unwrap();
    let mut b = fixture_crossing(SEED_CROSSING);
    b.h.s.start("cableslash").unwrap();
    b.h.s.cmdline("30,-3").unwrap();
    b.h.s.cmdline("@20<90").unwrap();
    b.h.check();
    let (ha, hb) = (history(&mut a.h), history(&mut b.h));
    assert_eq!(ha.len(), hb.len());
    // `@20<90` resolves through cos/sin, so the x may differ by rounding: compare the members.
    let (da, db) = (a.h.doc(), b.h.doc());
    let ka = *da.cables().keys().next().unwrap();
    let kb = *db.cables().keys().next().unwrap();
    assert_eq!(members_crossing(&da, ka), members_crossing(&db, kb));
}

/// Undo at step 2 drops the first point; Enter at either step ends with nothing
/// written; a second point equal to the first is ignored; Enter at `Command:` repeats the tool.
#[test]
fn prompt_machine_steps() {
    let mut f = fixture_crossing(SEED_CROSSING);
    let head = f.h.head();
    f.h.s.start("cableslash").unwrap();
    click_crossing(&mut f.h, 100.0, 100.0);
    f.h.s.cmdline("u").unwrap();
    assert_eq!(prompt(&f.h), "Specify first point of cable slash or [Cable]:", "Undo drops the first point");
    click_crossing(&mut f.h, 28.0, -3.0);
    let logs = f.h.s.log.len();
    click_crossing(&mut f.h, 28.0, -3.0);
    assert_eq!(prompt(&f.h), "Specify second point of cable slash or [Undo/Cable]:", "a repeated point is ignored");
    assert_eq!(f.h.s.log.len(), logs, "with no message");
    f.h.s.input(Input::Enter).unwrap();
    assert!(f.h.s.running.is_none(), "Enter at step 2 ends");
    assert_eq!(f.h.head(), head, "and writes nothing");
    f.h.s.start("cableslash").unwrap();
    f.h.s.input(Input::Enter).unwrap();
    assert!(f.h.s.running.is_none(), "Enter at step 1 ends");
    assert_eq!(f.h.head(), head);
    // Repeat by Enter at `Command:`.
    interactive_slash(&mut f.h, (28.0, -3.0), (32.0, 18.0));
    assert_eq!(f.h.head(), head + 1);
    f.h.s.input(Input::Enter).unwrap();
    assert_eq!(prompt(&f.h), "Specify first point of cable slash or [Cable]:", "Enter repeats cableslash");
    f.h.s.input(Input::Cancel).unwrap();
}

/// The preview before the second click shows a green ring per joining wire and the
/// count text; a blocked wire shows red and the refusal text. The preview writes nothing.
#[test]
fn preview_shows_what_the_click_will_do() {
    use ecad_canvas::doc::EntityKind;
    let texts = |e: &[ecad_canvas::doc::Entity]| -> Vec<String> {
        e.iter()
            .filter_map(|x| match &x.kind {
                EntityKind::Text(t) => Some(t.value.clone()),
                _ => None,
            })
            .collect()
    };
    // A bold ring may be drawn as several concentric circles: count distinct centres.
    let circles = |e: &[ecad_canvas::doc::Entity]| ring_centres(e).len();
    let mut f = fixture_crossing(SEED_CROSSING);
    let head = f.h.head();
    f.h.s.start("cableslash").unwrap();
    click_crossing(&mut f.h, 28.0, -3.0);
    let p = f.h.s.preview(Vec2::new(32.0, 18.0));
    assert_eq!(texts(&p), vec!["-> 3 wires, 1 other object ignored".to_string()], "{p:?}");
    assert_eq!(circles(&p), 3, "three rings");
    let p = f.h.s.preview(Vec2::new(28.5, 2.0));
    assert_eq!(texts(&p), vec!["-> 1 wire".to_string()]);
    let p = f.h.s.preview(Vec2::new(20.0, -10.0));
    assert_eq!(texts(&p), vec!["-> no wires".to_string()]);
    let p = f.h.s.preview(Vec2::new(f64::NAN, 0.0));
    assert!(texts(&p).iter().all(|t| !t.contains("wire")) || p.is_empty(), "no preview at NaN: {p:?}");
    assert_eq!(f.h.head(), head, "preview writes nothing");
    click_crossing(&mut f.h, 32.0, 18.0);
    f.h.s.start("cableslash").unwrap();
    click_crossing(&mut f.h, 40.0, 3.0);
    let p = f.h.s.preview(Vec2::new(40.0, 7.0));
    assert_eq!(texts(&p), vec!["-> refused: 1 wire already in a cable".to_string()], "{p:?}");
    let _ = f.h.s.input(Input::Cancel);
}

// ------------------------------------------------------------------ Crossing rules

/// C1 crossing counts, C2 bend counts, C3 slash end on a wire counts, C4 touching a wire's end does
/// not (reported), C5 running along does not, C6 a wire crossed twice is one member; other pages are tested on their own.
#[test]
fn crossing_rules_table() {
    // (case, extra wire, from, to, Ok(members by y-name) or Err(message part), touched by name)
    type Case = (&'static str, Option<Vec<(f64, f64)>>, (f64, f64), (f64, f64), Result<Vec<&'static str>, &'static str>, Vec<&'static str>);
    let cases: Vec<Case> = vec![
        ("C1 plain crossing", None, (20.0, -1.0), (20.0, 1.0), Ok(vec!["W0"]), vec![]),
        ("C2 through a bend", Some(vec![(0.0, 20.0), (10.0, 20.0), (10.0, 30.0)]), (5.0, 15.0), (15.0, 25.0), Ok(vec!["X"]), vec![]),
        ("C3 slash end on a wire", None, (20.0, 0.0), (20.0, -10.0), Ok(vec!["W0"]), vec![]),
        ("C3 other end on a wire", None, (20.0, -10.0), (20.0, 0.0), Ok(vec!["W0"]), vec![]),
        ("C4 only a wire end", None, (60.0, -2.0), (60.0, 2.0), Err("The slash crosses no wires; nothing was created."), vec![]),
        ("C4 with others", None, (28.0, -3.0), (60.0, 10.0), Ok(vec!["W0", "W5"]), vec!["W10"]),
        ("C5 along a wire", None, (10.0, 0.0), (20.0, 0.0), Err("The slash crosses no wires; nothing was created."), vec![]),
        (
            "C6 U-shaped wire crossed twice",
            Some(vec![(70.0, 0.0), (70.0, 10.0), (80.0, 10.0), (80.0, 0.0)]),
            (65.0, 5.0),
            (85.0, 5.0),
            Ok(vec!["X"]),
            vec![],
        ),
        ("C7 wire and plain line", None, (5.0, 8.0), (5.0, 17.0), Ok(vec!["W10"]), vec![]),
    ];
    for (case, extra, from, to, want, touched) in cases {
        let mut f = fixture_crossing(SEED_CROSSING);
        let x = extra.map(|pts| wire_crossing(&mut f.h, &pts));
        let name = |n: &str| match n {
            "W0" => f.w0,
            "W5" => f.w5,
            "W10" => f.w10,
            _ => x.unwrap(),
        };
        let head = f.h.head();
        match (slash(&mut f.h, from, to), want) {
            (Ok(r), Ok(names)) => {
                let want: Vec<String> = names.iter().map(|n| name(n).hex()).collect();
                assert_eq!(hexes(&r, "wires"), want, "{case}");
                let t: Vec<String> = touched.iter().map(|n| name(n).hex()).collect();
                assert_eq!(hexes(&r, "touched"), t, "{case}: touched");
            }
            (Err(e), Err(msg)) => {
                assert!(e.contains(msg), "{case}: {e}");
                assert_eq!(f.h.head(), head, "{case}: head unchanged");
            }
            (got, want) => panic!("{case}: got {got:?}, want {want:?}"),
        }
    }
    // C4 echo line for the interactive form.
    let mut f = fixture_crossing(SEED_CROSSING);
    interactive_slash(&mut f.h, (28.0, -3.0), (60.0, 10.0));
    let log = f.h.s.log.join("\n");
    assert!(log.contains("1 wire touched at its end or along its length was not included."), "{log}");
}

/// Wires on another page are never members, and a slash on the second page does not reach the
/// first page's wires.
#[test]
fn crossing_ignores_other_pages() {
    let mut f = fixture_crossing(SEED_CROSSING);
    let r = f.h.run("newpage", json!({"title": "two"})).unwrap();
    let p2: PageId = id(&r, "page");
    f.h.activate(p2);
    let e = slash(&mut f.h, (28.0, -3.0), (32.0, 18.0)).unwrap_err();
    assert!(e.contains("crosses no wires"), "{e}");
    let w = wire_crossing(&mut f.h, &[(0.0, 5.0), (60.0, 5.0)]);
    let r = slash(&mut f.h, (28.0, -3.0), (32.0, 18.0)).unwrap();
    assert_eq!(hexes(&r, "wires"), vec![w.hex()]);
    let d = f.h.doc();
    assert_eq!(d.items()[&id::<ItemId>(&r, "item")].page, p2, "slash on the active page");
}

/// Equal crossing distances are ordered by conductor ID ascending as hex text.
#[test]
fn equal_distances_are_ordered_by_id() {
    let mut h = H::new(SEED_CROSSING);
    // Two wires crossing each other at (10,10); the slash passes through that point.
    let a = wire_crossing(&mut h, &[(0.0, 0.0), (20.0, 20.0)]);
    let b = wire_crossing(&mut h, &[(0.0, 20.0), (20.0, 0.0)]);
    let r = slash(&mut h, (10.0, 5.0), (10.0, 15.0)).unwrap();
    let mut want = vec![a.hex(), b.hex()];
    want.sort();
    assert_eq!(hexes(&r, "wires"), want);
}

// ------------------------------------------------------------------ Hostile input

/// Malformed JSON params are refused with their messages, nothing is written and nothing panics.
#[test]
fn hostile_json_params_are_refused_without_panic() {
    let mut f = fixture_crossing(SEED_CROSSING);
    let head = f.h.head();
    let before = f.h.doc();
    let cases: Vec<(Value, &str)> = vec![
        (json!({"to": [1, 1]}), "`from` (point [x, y]) is required"),
        (json!({"from": [1, 1]}), "`to` (point [x, y]) is required"),
        (json!({"from": [28, -3], "to": [28, -3]}), "`from` and `to` must differ"),
        (json!({"from": [28, -3], "to": [28.0 + 1e-12, -3]}), "`from` and `to` must differ"),
        (json!({"from": [null, 0], "to": [1, 1]}), "`from` must be a point [x, y]"),
        (json!({"from": [1e13, 0], "to": [1, 1]}), "is not a finite [x,y] point"),
        (json!({"from": [0, 0], "to": [-1e13, 1]}), "is not a finite [x,y] point"),
        (json!({"from": "28,-3", "to": [1, 1]}), "`from` must be a point [x, y]"),
        (json!({"from": [1], "to": [1, 1]}), "`from` must be a point [x, y]"),
        (json!({"from": [28, -3], "to": [32, 18], "tag": 123}), "`tag` must be text"),
        (json!({"from": [28, -3], "to": [32, 18], "tag": null}), ""),
        // The shared point parser reads the first two numbers (as `wire` does): no panic either way.
        (json!({"from": [1, 2, 3], "to": [1, 1]}), ""),
        (json!([1, 2]), ""),
        (Value::Null, ""),
    ];
    for (params, msg) in cases {
        let r = f.h.run("cableslash", params.clone());
        if msg.is_empty() {
            // Either refused or (tag null) accepted; never a panic. Restore when accepted.
            if r.is_ok() {
                f.h.run("u", Value::Null).unwrap();
                assert_eq!(f.h.doc(), before);
            }
            continue;
        }
        let e = r.expect_err(&params.to_string());
        assert!(e.contains(msg), "{params}: {e}");
        assert!(!e.to_lowercase().contains("panic"), "{params}: {e}");
    }
    // Text forms serde cannot carry as numbers (NaN, 1e309) through the command line.
    for text in [
        r#"cableslash {"from":[NaN,0],"to":[1,1]}"#,
        r#"cableslash {"from":[1e309,0],"to":[1,1]}"#,
        r#"cableslash {"from":[0,0],"to":[1,1],"tag":"#,
        "cableslash {}",
    ] {
        let _ = f.h.s.cmdline(text);
        if f.h.s.running.is_some() {
            let _ = f.h.s.input(Input::Cancel);
        }
        f.h.check();
    }
    let _ = head;
    assert_eq!(f.h.doc().cables().len(), 0, "no hostile input created a cable");
}

/// Typed hostile points at both prompts are refused with `Point out of range.`; huge but
/// valid coordinates on FCrossing never panic; the tag is stored when given.
#[test]
fn hostile_typed_points_and_huge_valid_coordinates() {
    let mut f = fixture_crossing(SEED_CROSSING);
    let head = f.h.head();
    f.h.s.start("cableslash").unwrap();
    for text in ["nan,0", "1e309,0", "1e13,0", "0,-1e13"] {
        let _ = f.h.s.cmdline(text);
        assert!(f.h.s.running.is_some(), "{text}: the prompt repeats");
        assert_eq!(prompt(&f.h), "Specify first point of cable slash or [Cable]:", "{text}");
    }
    click_crossing(&mut f.h, 28.0, -3.0);
    for text in ["nan,0", "inf,0", "1e13,0", "@1e13,0"] {
        let _ = f.h.s.cmdline(text);
        assert_eq!(prompt(&f.h), "Specify second point of cable slash or [Undo/Cable]:", "{text}");
    }
    let _ = f.h.s.input(Input::Point(Vec2::new(f64::NAN, 1.0)));
    let _ = f.h.s.input(Input::Point(Vec2::new(f64::INFINITY, 1.0)));
    let _ = f.h.s.input(Input::Cancel);
    f.h.check();
    assert_eq!(f.h.head(), head);
    // Huge but valid: across the whole range.
    let r = slash(&mut f.h, (-1e12, -1e12), (1e12, 1e12));
    if let Ok(v) = &r {
        let got = hexes(v, "wires");
        assert!(got.len() <= 3, "{v}");
    }
    f.h.check();
    // Wires out at ±1e12 and a slash there.
    let mut h = H::new(SEED_CROSSING);
    let a = wire_crossing(&mut h, &[(1e12 - 100.0, 1e12 - 1.0), (1e12, 1e12 - 1.0)]);
    let _ = wire_crossing(&mut h, &[(-1e12, -1e12), (1e12, 1e12)]);
    let r = slash(&mut h, (1e12 - 50.0, 1e12 - 2.0), (1e12 - 50.0, 1e12 - 0.5));
    if let Ok(v) = r {
        assert!(hexes(&v, "wires").contains(&a.hex()), "{v}");
    }
    h.check();
    // Tag stored.
    let mut f = fixture_crossing(SEED_CROSSING);
    let r = f.h.run("cableslash", json!({"from": [28, -3], "to": [32, 18], "tag": "K1"})).unwrap();
    let k: CableId = id(&r, "cable");
    assert_eq!(f.h.doc().cables()[&k].tag(), Some("-K01"));
}

/// A reopened project with `n` + 1 parallel unit wires at y = 0 ..= n (x from 0 to 1), made in one
/// transaction to keep the run short ([`crate::common::wired_lines`]), committed to the ledger,
/// saved, and the project reopened so its pages are projected from the history like any opened
/// project. Returns the wires bottom to top.
fn bulk_wires(n: usize) -> (H, Vec<WireId>) {
    use ecad_model::Author;
    let mut h = H::new(SEED_CROSSING);
    let (ops, made) = h.cfg(|p| {
        let page = p.ledger.document().page_order()[0];
        let style =
            ecad_model::Style { layer: p.default_layer, color: ecad_model::Color::ByLayer, linetype: "ByLayer".parse().unwrap(), lineweight: -1 };
        crate::common::wired_lines(&mut p.ids, page, style, n + 1, |i| (Pt::new(0.0, i as f64), Pt::new(1.0, i as f64)))
    });
    let ws: Vec<WireId> = made.into_iter().map(|(w, _, _)| w).collect();
    // The old session's page is not reprojected after this direct commit, so it is saved without
    // the harness checks and only the reopened project is used.
    h.cfg(|p| p.ledger.commit(Author::User, "bulk wires", ops)).unwrap();
    ecad_engine::write_project(&mut h.s).unwrap();
    let medium = h.p(|p| p.storage.store.bytes());
    let mut s = Session::empty();
    let project = ProjectHandle::open_from(&mut s, "Big", medium, 5).unwrap();
    let mut h = H { s, project, trail: Vec::new() };
    assert_eq!(h.doc().wires().len(), n + 1);
    h.check();
    (h, ws)
}

/// `MAX_CABLE_MEMBERS` (10 000) crossed wires are accepted; 10 001 are refused with
/// the cap's message; neither panics, and the preview caps its rings at 200.
#[test]
#[ignore = "slow: builds a cable at the member cap, about 2 min in a debug build"]
fn max_cable_members_is_the_cap() {
    let max = ecad_electrical::cables::slash::MAX_CABLE_MEMBERS;
    assert_eq!(max, 10_000);
    let (mut h, _) = bulk_wires(max);
    // Exactly 10 000 (y = 0 ..= 9 999): accepted.
    let head = h.head();
    let r = h.run("cableslash", json!({"from": [0.5, -0.5], "to": [0.5, max as f64 - 0.5]})).unwrap();
    assert_eq!(r["wires"].as_array().unwrap().len(), max);
    assert_eq!(h.head(), head + 1);
    h.run("u", Value::Null).unwrap();
    // 10 001: refused, head unchanged.
    let head = h.head();
    let e = h.run("cableslash", json!({"from": [0.5, -0.5], "to": [0.5, max as f64 + 0.5]})).unwrap_err();
    assert!(e.contains("The slash crosses more than 10000 wires; nothing was created."), "{e}");
    assert_eq!(h.head(), head);
    // The preview says so too, never panics, and draws at most 200 rings.
    h.s.start("cableslash").unwrap();
    h.s.input(Input::Point(Vec2::new(0.5, -0.5))).unwrap();
    let p = h.s.preview(Vec2::new(0.5, max as f64 + 0.5));
    let text: Vec<String> = p
        .iter()
        .filter_map(|e| match &e.kind {
            ecad_canvas::doc::EntityKind::Text(t) => Some(t.value.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(text, vec!["-> refused: more than 10000 wires".to_string()]);
    let rings = ring_centres(&p).len();
    assert!(rings <= 200, "rings capped at 200: {rings}");
    // The interactive commit is refused the same way and keeps the first point.
    click_crossing(&mut h, 0.5, max as f64 + 0.5);
    assert_eq!(h.head(), head);
    assert_eq!(last_log(&h), "The slash crosses more than 10000 wires; nothing was created.");
    h.s.input(Input::Cancel).unwrap();
    h.check();
}

// ------------------------------------------------------------------ Debugger trail

/// The debugger trail from the slash item reaches the representation, the
/// cable, and then the members in member order before the representations.
#[test]
fn scope5_debugger_trail_slash_cable_conductors() {
    use ecad_engine::dev::debug::ObjectId;
    use ecad_engine::dev::objects::used_by;
    let mut f = fixture_crossing(SEED_CROSSING);
    let r = slash(&mut f.h, (32.0, 18.0), (28.0, -3.0)).unwrap();
    let k: CableId = id(&r, "cable");
    let d = f.h.doc();
    let rep = d.representations_of(Subject::Cable(k)).next().unwrap().0;
    let related = used_by(&d, ObjectId::Cable(k));
    assert_eq!(related, vec![ObjectId::Wire(f.w10), ObjectId::Wire(f.w5), ObjectId::Wire(f.w0), ObjectId::Representation(rep)]);
    // Each conductor lists the cable.
    for w in [f.w0, f.w5, f.w10] {
        assert!(used_by(&d, ObjectId::Wire(w)).contains(&ObjectId::Cable(k)));
    }
    let _ = Pt::new(0.0, 0.0);
}

// ------------------------------------------------------------------ Member order, preview colour and cap

/// The members a JSON slash gives, or the error.
fn slash_members(h: &mut H, from: (f64, f64), to: (f64, f64)) -> Result<Vec<String>, String> {
    slash(h, from, to).map(|r| hexes(&r, "wires"))
}

fn sorted(mut v: Vec<String>) -> Vec<String> {
    v.sort();
    v
}

/// Crossings equal or within the tolerance (1e-6) of each other are ordered by wire ID whichever
/// way the slash is drawn; crossings further apart keep distance order; the same input gives the same order on repeated runs; nothing panics.
#[test]
fn near_tolerance_crossings_order_by_id_and_are_deterministic() {
    // (case, wire heights, expect ID order for the whole set)
    let cases: Vec<(&str, Vec<f64>, bool)> = vec![
        ("identical", vec![5.0, 5.0, 5.0], true),
        ("within tol", vec![5.0, 5.0 + 4e-7, 5.0 - 4e-7], true),
        ("chain each within tol", vec![5.0, 5.0 + 6e-7, 5.0 + 1.2e-6, 5.0 + 1.8e-6], true),
        ("apart", vec![5.0, 5.0 + 1e-3, 5.0 + 2e-3], false),
    ];
    for (case, ys, by_id) in cases {
        let mut runs = Vec::new();
        for _ in 0..3 {
            let mut h = H::new(SEED_CROSSING);
            // Stacked on purpose: each wire between its own two points (`wire` lands
            // on the points already there, so identical lines are drawn as ops).
            let ws: Vec<WireId> = h.cfg(|p| {
                let page = p.ledger.document().page_order()[0];
                let style = ecad_model::Style {
                    layer: p.default_layer,
                    color: ecad_model::Color::ByLayer,
                    linetype: "ByLayer".parse().unwrap(),
                    lineweight: -1,
                };
                let (ops, made) = crate::common::wired_lines(&mut p.ids, page, style, ys.len(), |i| {
                    let y = ys.get(i).copied().unwrap_or_default();
                    (Pt::new(0.0, y), Pt::new(10.0, y))
                });
                p.ledger.commit(ecad_model::Author::User, "stacked wires", ops).unwrap();
                made.into_iter().map(|(w, _, _)| w).collect()
            });
            let up = slash_members(&mut h, (5.0, 0.0), (5.0, 10.0)).unwrap();
            h.run("u", Value::Null).unwrap();
            let down = slash_members(&mut h, (5.0, 10.0), (5.0, 0.0)).unwrap();
            let want_up: Vec<String> = if by_id { sorted(ws.iter().map(|w| w.hex()).collect()) } else { ws.iter().map(|w| w.hex()).collect() };
            assert_eq!(up, want_up, "{case}: upward");
            if by_id {
                assert_eq!(down, want_up, "{case}: ID order whichever way the slash runs");
            } else {
                assert_eq!(down, want_up.iter().rev().cloned().collect::<Vec<_>>(), "{case}: downward");
            }
            runs.push((up, down));
        }
        assert!(runs.windows(2).all(|w| w[0] == w[1]), "{case}: same order every run");
    }
}

/// Many wires through (nearly) one point of the slash, at huge coordinates and
/// next to non-finite input: no panic, ID order, deterministic.
#[test]
fn many_wires_crossing_at_nearly_one_point() {
    for (case, cx, cy, jitter) in [("origin exact", 10.0, 10.0, 0.0), ("origin jitter", 10.0, 10.0, 1e-9), ("huge", 1e11, -1e11, 1e-3)] {
        let mut runs = Vec::new();
        for _ in 0..2 {
            let mut h = H::new(SEED_CROSSING);
            let mut ws = Vec::new();
            for i in 0..60 {
                // Angles from 5 to 64 degrees, never along the vertical slash.
                let a = (5.0 + i as f64).to_radians();
                let off = jitter * (i % 7) as f64;
                let (dx, dy) = (a.cos() * 5.0, a.sin() * 5.0);
                ws.push(wire_crossing(&mut h, &[(cx - dx, cy - dy + off), (cx + dx, cy + dy + off)]));
            }
            let r = slash_members(&mut h, (cx, cy - 20.0), (cx, cy + 20.0));
            // NaN-adjacent: the preview at a non-finite cursor after a valid first point.
            h.s.start("cableslash").unwrap();
            click_crossing(&mut h, cx, cy - 20.0);
            let _ = h.s.preview(Vec2::new(f64::NAN, cy));
            let _ = h.s.preview(Vec2::new(cx, f64::INFINITY));
            let _ = h.s.preview(Vec2::new(cx, cy + 1e300));
            h.s.input(Input::Cancel).unwrap();
            h.check();
            let got = r.unwrap_or_else(|e| panic!("{case}: {e}"));
            assert_eq!(sorted(got.clone()), sorted(ws.iter().map(|w| w.hex()).collect()), "{case}: all 60 wires");
            if jitter == 0.0 {
                assert_eq!(got, sorted(got.clone()), "{case}: all at one point, so ID order");
            }
            runs.push(got);
        }
        assert_eq!(runs[0], runs[1], "{case}: deterministic");
    }
}

/// The preview text is red whenever the slash would be refused, including `-> no wires`, and green when it would be accepted.
#[test]
fn preview_text_is_red_when_refused() {
    use ecad_canvas::doc::EntityKind;
    use ecad_canvas::doc::color::Color as CColor;
    let text = |e: &[ecad_canvas::doc::Entity]| {
        e.iter().find_map(|x| match &x.kind {
            EntityKind::Text(t) => Some((t.value.clone(), x.common.color)),
            _ => None,
        })
    };
    let mut f = fixture_crossing(SEED_CROSSING);
    f.h.s.start("cableslash").unwrap();
    click_crossing(&mut f.h, 28.0, -3.0);
    let (green, red) = (CColor::Index(3), CColor::Index(1));
    for (to, want, colour) in
        [((32.0, 18.0), "-> 3 wires, 1 other object ignored", green), ((28.5, 2.0), "-> 1 wire", green), ((20.0, -10.0), "-> no wires", red)]
    {
        let p = f.h.s.preview(Vec2::new(to.0, to.1));
        assert_eq!(text(&p), Some((want.to_string(), colour)), "{want}");
    }
    f.h.s.input(Input::Cancel).unwrap();
    // Plain line only: still `no wires`, red.
    f.h.s.start("cableslash").unwrap();
    click_crossing(&mut f.h, 10.0, 13.0);
    let p = f.h.s.preview(Vec2::new(10.0, 17.0));
    assert_eq!(text(&p).map(|t| t.1), Some(red), "{:?}", text(&p));
    f.h.s.input(Input::Cancel).unwrap();
    // Blocked: red.
    slash(&mut f.h, (28.0, -3.0), (32.0, 18.0)).unwrap();
    f.h.s.start("cableslash").unwrap();
    click_crossing(&mut f.h, 40.0, 3.0);
    let p = f.h.s.preview(Vec2::new(40.0, 7.0));
    assert_eq!(text(&p), Some(("-> refused: 1 wire already in a cable".to_string(), red)));
    f.h.s.input(Input::Cancel).unwrap();
}

/// `cableadd` refuses a wire listed twice, with a clear message, head and document
/// unchanged; also on an existing cable.
#[test]
fn cableadd_refuses_a_wire_listed_twice() {
    let mut f = fixture_crossing(SEED_CROSSING);
    let (w0, w5) = (f.w0.hex(), f.w5.hex());
    for params in [json!({"wires": [w0, w0]}), json!({"wires": [w0, w5, w0], "tag": "X"}), json!({"wires": [w5, w5.to_uppercase()]})] {
        let (head, before) = (f.h.head(), f.h.doc());
        let r = f.h.run("cableadd", params.clone());
        assert_eq!(f.h.head(), head, "{params}");
        assert_eq!(f.h.doc(), before, "{params}");
        let e = r.expect_err(&params.to_string());
        assert!(e.contains("twice") && e.contains("nothing was changed"), "{params}: {e}");
    }
    let r = f.h.run("cableadd", json!({"wires": [w0], "tag": "K"})).unwrap();
    let k = r["cable"].as_str().unwrap().to_string();
    let (head, before) = (f.h.head(), f.h.doc());
    let e = f.h.run("cableadd", json!({"cable": k, "wires": [w5, w5]})).unwrap_err();
    assert!(e.contains(&format!("`wires` lists wire {} twice; nothing was changed", before.wires()[&f.w5].number_text().unwrap())), "{e}");
    assert_eq!((f.h.head(), f.h.doc()), (head, before));
    // Adding a member again (already in this cable) is refused too.
    assert!(f.h.run("cableadd", json!({"cable": k, "wires": [w0]})).is_err());
    assert_eq!(f.h.head(), head);
}

/// The cap holds for the whole cable. A new cable of exactly 10 000 wires is accepted and 10 001
/// refused; an existing cable of 9 999 takes one more (10 000) but not two, and a full cable takes
/// none. Every refusal leaves head and document unchanged.
#[test]
#[ignore = "slow: builds a cable at the member cap, about 2 min in a debug build"]
fn cableadd_cap_holds_for_the_whole_cable() {
    let max = ecad_electrical::cables::slash::MAX_CABLE_MEMBERS;
    let (mut h, ws) = bulk_wires(max);
    let hx = |r: std::ops::Range<usize>| ws[r].iter().map(|w| w.hex()).collect::<Vec<_>>();
    let refused = |h: &mut H, params: Value, why: &str| {
        let (head, before) = (h.head(), h.doc());
        let r = h.run("cableadd", params);
        assert!(r.is_err(), "{why}: accepted");
        assert_eq!(h.head(), head, "{why}");
        assert_eq!(h.doc(), before, "{why}");
        r.unwrap_err()
    };
    // New cable: exactly max, then max + 1.
    let r = h.run("cableadd", json!({"wires": hx(0..max)})).unwrap();
    let k: CableId = id(&r, "cable");
    assert_eq!(h.doc().cables()[&k].cores.len(), max);
    h.run("u", Value::Null).unwrap();
    let e = refused(&mut h, json!({"wires": hx(0..max + 1)}), "new cable of max + 1");
    assert!(!e.to_lowercase().contains("panic"), "{e}");
    // Existing cable of max - 1.
    let r = h.run("cableadd", json!({"wires": hx(0..max - 1)})).unwrap();
    let kid: CableId = id(&r, "cable");
    let k = kid.hex();
    let e = refused(&mut h, json!({"cable": k, "wires": hx(max - 1..max + 1)}), "max - 1 + 2");
    assert_eq!(e, format!("a cable holds at most {max} wires; nothing was changed"));
    h.run("cableadd", json!({"cable": k, "wires": hx(max - 1..max)})).unwrap();
    assert_eq!(h.doc().cables()[&kid].cores.len(), max, "exactly max via an existing cable");
    let e = refused(&mut h, json!({"cable": k, "wires": hx(max..max + 1)}), "full + 1");
    assert_eq!(e, format!("a cable holds at most {max} wires; nothing was changed"));
}

/// Hover cards, refusals and answers name a wire, a line and a cable that have no number and no tag by where they run,
/// never by a part of an id.
#[test]
fn no_part_of_an_id_names_a_wire_line_or_cable() {
    let mut h = H::new(0x38);
    h.points_at(&[(0.0, 0.0), (60.0, 0.0), (0.0, 10.0)]);
    let w = h.run("wire", json!({"points": [[0, 0], [60, 0]]})).unwrap()["wire"].clone();
    h.run("wire", json!({"points": [[0, 10], [60, 10]]})).unwrap();
    let k = h.run("cableslash", json!({"from": [30, -3], "to": [30, 13]})).unwrap()["cable"].clone();
    h.run("setprop", json!({"cable": k, "key": "tag", "value": null})).unwrap();
    let doc = h.doc();
    let (cable, wire) = (*doc.cables().keys().next().unwrap(), *doc.wires().keys().next().unwrap());
    let page = doc.page_order()[0];
    let mut said: Vec<String> = Vec::new();
    let mut hover = |lines: Vec<ecad_electrical::hover::HoverLine>| said.extend(lines.into_iter().map(|l| l.text).filter(|t| !t.starts_with("id ")));
    hover(ecad_electrical::cables::hover::cable_lines(&doc, page, cable, None));
    hover(ecad_electrical::wires::hover::wire_lines(&doc, Some(wire), None, page));
    for t in doc.connection_points().keys() {
        hover(ecad_electrical::devices::hover::connection_point_lines(&doc, *t));
    }
    said.push(h.run("cableslash", json!({"from": [40, -3], "to": [40, 3]})).unwrap_err());
    said.push(h.run("cableslash", json!({"from": [40, 7], "to": [40, 13]})).unwrap_err());
    said.push(h.run("cableadd", json!({"wires": [w]})).unwrap_err());
    said.push(h.run("ecaddelete", json!({"cable": k})).unwrap()["message"].as_str().unwrap_or_default().to_string());
    let ids = doc.wires().keys().map(|x| x.hex()).chain(doc.routes().keys().map(|x| x.hex())).chain([cable.hex()]);
    for id in ids.chain(doc.devices().keys().map(|x| x.hex())) {
        for line in &said {
            assert!(!line.contains(&id[..8]), "{line}");
        }
    }
    assert!(said.iter().any(|l| l.contains(":1 to ") || l.contains(" to ")), "a wire is named by its ends: {said:?}");
}
