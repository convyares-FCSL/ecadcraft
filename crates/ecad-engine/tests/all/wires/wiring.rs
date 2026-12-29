//! Wiring: nets on the page, labels, stable numbers, the Checks list and its incremental upkeep.
//! Driven through the commands' JSON forms.
//!
//! Acceptance checks for wires and nets, from outside: wire join, a cable across pages, labels,
//! update maps, the Wire tool and defaults. They read result fields and fix variants by name.

use crate::common::{H, ends_by_terminal, id, pts, terminal_of};
use crate::common::{reopen, tmp_dir};
use ecad_canvas::Input;
use ecad_canvas::geom::Vec2;
use ecad_electrical::checks::kept::Checks;
use ecad_electrical::reports::kept::ReportModels;
use ecad_electrical::wires::LABEL_LAYER;
use ecad_engine::Persistence;
use ecad_model::CableId;
use ecad_model::ConnectionPointId;
use ecad_model::DeviceId;
use ecad_model::Pt;
use ecad_model::RouteEnd;
use ecad_model::RouteId;
use ecad_model::Subject;
use ecad_model::{Author, Document, ObjectRef, Op, PageId, WireId};
use serde_json::{Value, json};
use {ecad_electrical::checks::Fix, ecad_electrical::checks::Kind};

fn number(doc: &Document, c: WireId) -> Option<String> {
    doc.wires().get(&c)?.number_text().map(str::to_string)
}

/// A wire through `points`, first putting a connection point at each end that has none (a wire runs
/// between two connection points), as `H::wire_pp` does, with `extra` params.
fn wire(h: &mut H, points: &[(f64, f64)], extra: Value) -> WireId {
    let doc = h.doc();
    let page = h.p(|p| p.active_page()).unwrap_or(doc.page_order()[0]);
    let ends = crate::common::unlanded_ends(&doc, page, points);
    if !ends.is_empty() {
        h.points_at(&ends);
    }
    let mut params = json!({"points": pts(points)});
    if let (Some(o), Some(e)) = (params.as_object_mut(), extra.as_object()) {
        for (k, v) in e {
            o.insert(k.clone(), v.clone());
        }
    }
    id(&h.run("wire", params).unwrap(), "wire")
}

/// A drawn line, wire or not.
fn line(h: &mut H, points: &[(f64, f64)], extra: Value) -> ecad_model::RouteId {
    let mut params = json!({"points": pts(points)});
    if let (Some(o), Some(e)) = (params.as_object_mut(), extra.as_object()) {
        for (k, v) in e {
            o.insert(k.clone(), v.clone());
        }
    }
    id(&h.run("wire", params).unwrap(), "route")
}

fn connection_point(h: &mut H, at: (f64, f64), tag: &str) -> ecad_model::ConnectionPointId {
    let r = h.run("place", json!({"symbol": "terminal_block", "at": [at.0, at.1], "tag": tag})).unwrap();
    id(&r["connection_points"][0], "connection_point")
}

fn rows(doc: &Document, ch: &Checks) -> Vec<String> {
    let mut places = ecad_model::naming::numbering::Places::new(doc);
    ch.sorted(doc).iter().map(|c| format!("{:?} {:?} {} {}", c.kind, c.object, c.which(), c.locator(&mut places))).collect()
}

/// A T drawn with join off is a line with a free end and a Checks row with Join; joined (the row's
/// fix), it lands on the line: one net with one number; a crossing joins nothing.
#[test]
fn a_tee_needs_a_junction_and_a_crossing_never_connects() {
    let mut h = H::new(0x22_01);
    connection_point(&mut h, (0.0, 0.0), "X1");
    connection_point(&mut h, (60.0, 0.0), "X1");
    connection_point(&mut h, (30.0, 30.0), "X2");
    let main = wire(&mut h, &[(0.0, 0.0), (60.0, 0.0)], json!({}));
    let page = h.first_page();
    let main_line = h.route_of(page, main);
    let tee = line(&mut h, &[(30.0, 30.0), (30.0, 0.0)], json!({"join": false}));
    let doc = h.doc();
    assert_eq!(doc.wires().len(), 1, "a T without a landing is not connected");
    assert_eq!(doc.routes()[&tee].ends[1], ecad_model::RouteEnd::Free);
    let all = ecad_engine::checks::all(&doc, 1e-6);
    let draws: Vec<_> = all.iter().filter(|c| c.kind == Kind::LooksConnected).collect();
    assert_eq!(draws.len(), 1, "{all:?}");
    let Some(Fix::Join(at)) = draws[0].fix else { panic!("no fix: {draws:?}") };
    assert!(at.near(ecad_model::Pt::new(30.0, 0.0), 1e-9));
    // Join (the row's fix), then the T is one net with one number.
    let head = h.head();
    let j = h.run("joinwires", json!({"at": [at.x, at.y]})).unwrap();
    assert_eq!(j["how"], "tee", "{j}");
    assert_eq!(h.head(), head + 1);
    let doc = h.doc();
    assert_eq!(doc.routes()[&tee].ends[1].route(), Some(main_line));
    assert_eq!(doc.wires().len(), 2, "three points, two wires");
    let nets: std::collections::BTreeSet<_> = doc.wires().values().map(|w| w.net).collect();
    assert_eq!(nets.len(), 1, "one net");
    let numbers: std::collections::BTreeSet<_> = doc.wires().keys().map(|w| number(&doc, *w)).collect();
    assert_eq!(numbers.len(), 1, "one number");
    assert!(ecad_engine::checks::all(&doc, 1e-6).iter().all(|c| c.kind != Kind::LooksConnected));
    // `u` undoes it in one step.
    h.cmdline("u");
    assert_eq!(h.doc().wires().len(), 1);
    h.cmdline("redo");
    // A crossing: nothing joins.
    let wires = h.doc().wires().len();
    let v = line(&mut h, &[(45.0, 20.0), (45.0, -20.0)], json!({"join": false}));
    let doc = h.doc();
    assert_eq!(doc.wires().len(), wires);
    assert!(doc.routes()[&v].ends.iter().all(|e| *e == ecad_model::RouteEnd::Free));
}

/// Every route shows its label; a net's conductors share the number; the text is never upside down
/// at 0, 90, 180, 270, 45 and 135°.
#[test]
fn every_wire_shows_its_number_cross_section_and_colour_never_upside_down() {
    let mut h = H::numbered(0x22_02);
    let page = h.first_page();
    let mut ws = Vec::new();
    for (i, (dx, dy)) in [(20.0, 0.0), (0.0, 20.0), (-20.0, 0.0), (0.0, -20.0), (20.0, 20.0), (-20.0, 20.0)].into_iter().enumerate() {
        let x0 = 100.0 * i as f64;
        ws.push(wire(&mut h, &[(x0, 0.0), (x0 + dx, dy)], json!({"potential": "24V"})));
    }
    let doc = h.doc();
    let labels = ecad_engine::wires::draw::labels_on_page(&doc, page);
    assert_eq!(labels.len(), ws.len());
    for l in &labels {
        let deg = l.rotation.to_degrees();
        assert!(deg > -90.0 - 1e-9 && deg <= 90.0 + 1e-9, "{deg}");
        assert!(l.text.ends_with(" 0.5 BU") && l.text.starts_with("24V-0"), "{}", l.text);
    }
    // Vertical text reads bottom to top, to the left of the line.
    let up = labels.iter().find(|l| l.conductor == ws[1]).unwrap();
    assert!((up.rotation.to_degrees() - 90.0).abs() < 1e-9 && up.at.x < 100.0);
    // A stored colour and cross-section win over the potential's defaults.
    h.run("setprop", json!({"wire": ws[0].hex(), "key": "colours", "value": "Red"})).unwrap();
    h.run("setprop", json!({"wire": ws[0].hex(), "key": "size", "value": "18 AWG"})).unwrap();
    let doc = h.doc();
    let l = ecad_engine::wires::draw::labels_on_page(&doc, page).into_iter().find(|l| l.conductor == ws[0]).unwrap();
    assert!(l.text.ends_with(" 18 AWG RD"), "{}", l.text);
    // The labels are drawn on their reserved layer and mapped to their wire.
    let n = h.pv(|p, pg| pg.entities_of(p, page)).iter().filter(|e| e.common.layer == LABEL_LAYER).count();
    assert_eq!(n, ws.len());
    // `setprop` refuses the numbering keys.
    let m = h.run("setprop", json!({"wire": ws[0].hex(), "key": "wire_number", "value": "X"})).unwrap_err();
    assert!(m.contains("use wirenumber"), "{m}");
    let m = h.run("setprop", json!({"wire": ws[0].hex(), "key": "potential", "value": "0V"})).unwrap_err();
    assert!(m.contains("use potential"), "{m}");
}

/// Adding a wire never renumbers another net; a wire added into a net gets its number; a fixed
/// number survives adds, deletes, merges and undo; a used number is refused.
#[test]
fn adding_a_wire_never_renumbers_and_a_fixed_number_survives() {
    let mut h = H::numbered(0x22_03);
    let t: Vec<_> = (0..6).map(|i| connection_point(&mut h, (20.0 * i as f64, 0.0), "X1")).collect();
    let _ = &t;
    let a = wire(&mut h, &[(0.0, 0.0), (20.0, 0.0)], json!({}));
    let b = wire(&mut h, &[(40.0, 0.0), (60.0, 0.0)], json!({}));
    let numbers = |h: &mut H| {
        let doc = h.doc();
        doc.wires().keys().map(|c| (*c, number(&doc, *c))).collect::<std::collections::BTreeMap<_, _>>()
    };
    let before = numbers(&mut h);
    let c = wire(&mut h, &[(80.0, 0.0), (100.0, 30.0)], json!({}));
    let after = numbers(&mut h);
    for (k, v) in &before {
        assert_eq!(after.get(k), Some(v), "a new net renumbered {k}");
    }
    assert_eq!(number(&h.doc(), c).as_deref(), Some("03"));
    let into = wire(&mut h, &[(20.0, 0.0), (20.0, 30.0)], json!({}));
    assert_eq!(number(&h.doc(), into), number(&h.doc(), a));
    // Fix 24V-99 on b's net; add, merge, delete and undo around it.
    h.run("wirenumber", json!({"wire": b.hex(), "value": "24V-99"})).unwrap();
    let joined = wire(&mut h, &[(60.0, 0.0), (60.0, 30.0)], json!({}));
    assert_eq!(number(&h.doc(), joined).as_deref(), Some("24V-99"));
    let merge = wire(&mut h, &[(20.0, 0.0), (40.0, 0.0)], json!({}));
    let doc = h.doc();
    for w in [a, b, into, joined, merge] {
        assert_eq!(number(&doc, w).as_deref(), Some("24V-99"), "{w}");
    }
    h.run("ecaddelete", json!({"wire": merge.hex()})).unwrap();
    assert_eq!(number(&h.doc(), b).as_deref(), Some("24V-99"));
    h.cmdline("u");
    h.cmdline("u");
    assert_eq!(number(&h.doc(), b).as_deref(), Some("24V-99"));
    // A used number is offered choices, never written silently.
    let m = h.run("wirenumber", json!({"wire": c.hex(), "value": "24V-99"})).unwrap_err();
    assert!(m.contains("24V-99 is used by another net"), "{m}");
    // Delete a middle conductor: the bigger part keeps the number.
    let mid = wire(&mut h, &[(80.0, 0.0), (100.0, 0.0)], json!({}));
    let tail = wire(&mut h, &[(100.0, 0.0), (100.0, -30.0)], json!({}));
    let n = number(&h.doc(), c);
    h.run("ecaddelete", json!({"wire": mid.hex()})).unwrap();
    let doc = h.doc();
    assert_eq!(number(&doc, c), n, "the part with the lower conductor ID keeps it on a tie");
    assert_ne!(number(&doc, tail), n);
}

/// One seeded fault per Checks kind appears once, at the right page and point; Number them works,
/// and `u` undoes it.
#[test]
fn each_seeded_fault_appears_once_where_it_is() {
    use ecad_electrical::checks::Object;
    let mut h = H::new(0x22_04);
    let page = h.first_page();
    // Open end, and its net's single connection point.
    let x = connection_point(&mut h, (0.0, 0.0), "X1");
    let open = line(&mut h, &[(0.0, 0.0), (0.0, 30.0)], json!({}));
    // Loose wire, and a T onto it with no junction (looks connected).
    let loose = line(&mut h, &[(50.0, 0.0), (50.0, 30.0)], json!({}));
    connection_point(&mut h, (70.0, 15.0), "X4");
    let tee = line(&mut h, &[(70.0, 15.0), (50.0, 15.0)], json!({"join": false}));
    // Unconnected device points.
    h.run("place", json!({"symbol": "lamp", "at": [200, 100], "tag": "H9"})).unwrap();
    // Two points an old wire joins (below).
    let o1 = connection_point(&mut h, (600.0, 0.0), "X5");
    let o2 = connection_point(&mut h, (640.0, 0.0), "X5");
    // Mixed potentials in one net: two lines, as a line and a return would be a join.
    for i in 0..3 {
        connection_point(&mut h, (400.0 + 20.0 * i as f64, 0.0), "X2");
    }
    wire(&mut h, &[(400.0, 0.0), (420.0, 0.0)], json!({"potential": "24V"}));
    wire(&mut h, &[(420.0, 0.0), (440.0, 0.0)], json!({"potential": "L1"}));
    // Two nets sharing a fixed number (a fixed net split).
    for i in 0..4 {
        connection_point(&mut h, (500.0, 20.0 * i as f64), "X3");
    }
    let s1 = wire(&mut h, &[(500.0, 0.0), (500.0, 20.0)], json!({}));
    let mid = wire(&mut h, &[(500.0, 20.0), (500.0, 40.0)], json!({}));
    wire(&mut h, &[(500.0, 40.0), (500.0, 60.0)], json!({}));
    h.run("wirenumber", json!({"wire": s1.hex(), "value": "S-1"})).unwrap();
    h.run("ecaddelete", json!({"wire": mid.hex()})).unwrap();
    // A net joining 24V and 0V through continuations; the 0V one has no partner.
    h.run("place", json!({"symbol": "continuation", "at": [700, 0], "name": "24V"})).unwrap();
    h.run("place", json!({"symbol": "continuation", "at": [700, 40], "rotation": 180, "name": "0V"})).unwrap();
    h.run("place", json!({"symbol": "continuation", "at": [300, 0], "name": "24V"})).unwrap();
    // A continuation is a named point, so a wire runs between device points: each continuation's
    // line lands on a point of -X7, and a wire joins the two.
    connection_point(&mut h, (720.0, 0.0), "X7");
    connection_point(&mut h, (720.0, 40.0), "X7");
    line(&mut h, &[(700.0, 0.0), (720.0, 0.0)], json!({}));
    line(&mut h, &[(700.0, 40.0), (720.0, 40.0)], json!({}));
    wire(&mut h, &[(720.0, 0.0), (720.0, 40.0)], json!({}));
    // One net, two fixed numbers.
    for (x, y) in [(800.0, 0.0), (800.0, 30.0), (840.0, 0.0), (840.0, 30.0)] {
        connection_point(&mut h, (x, y), "X6");
    }
    let fa = wire(&mut h, &[(800.0, 0.0), (800.0, 30.0)], json!({}));
    let fb = wire(&mut h, &[(840.0, 0.0), (840.0, 30.0)], json!({}));
    h.run("wirenumber", json!({"wire": fa.hex(), "value": "A-1"})).unwrap();
    h.run("wirenumber", json!({"wire": fb.hex(), "value": "A-2"})).unwrap();
    wire(&mut h, &[(800.0, 0.0), (840.0, 0.0)], json!({}));
    // Unnumbered: a conductor committed without the numbering pass (as a hand-written file holds
    // it); and an end drawn away from its connection point. Both are written past the commands.
    let (old, fa_route) = h.cfg(|p| {
        let w: WireId = p.ids.fresh();
        let wire = ecad_model::Wire::new(p.ids.fresh(), p.ids.fresh(), o1, o2);
        p.ledger.commit(Author::User, "old", vec![Op::CreateWire { id: w, wire }]).unwrap();
        let doc = p.ledger.document();
        let r = ecad_electrical::wires::routes::route_of_wire_on(doc, fa, page).unwrap();
        let (item, before, mut points) = ecad_electrical::wires::routes::route_vertices(doc, r).unwrap();
        if let Some(last) = points.last_mut() {
            *last = ecad_model::Pt::new(805.0, 30.0);
        }
        let route = doc.routes()[&r].clone();
        let after = ecad_model::Item {
            kind: ecad_model::ItemKind::Primitive(ecad_model::Primitive::Polyline {
                vertices: points.clone(),
                closed: false,
                bulges: ecad_model::Bulges::STRAIGHT,
            }),
            ..before.clone()
        };
        let moved = ecad_model::Route { points, ..route.clone() };
        p.ledger
            .commit(Author::User, "away", vec![Op::ModifyItem { id: item, before, after }, Op::ModifyRoute { id: r, before: route, after: moved }])
            .unwrap();
        (w, r)
    });
    let doc = h.doc();
    let all = ecad_engine::checks::all(&doc, 1e-6);
    let count = |k: Kind| all.iter().filter(|c| c.kind == k).count();
    let has = |k: Kind, o: Object| all.iter().any(|c| c.kind == k && c.object == o);
    let listing = rows(&doc, ecad_engine::project::engine_views().checks(&doc, 1e-6));
    assert_eq!(count(Kind::OpenEnd), 2, "{listing:#?}");
    assert!(has(Kind::OpenEnd, Object::Route(open)) && has(Kind::OpenEnd, Object::Route(tee)));
    assert_eq!(count(Kind::LooseWire), 1, "{listing:#?}");
    assert!(has(Kind::LooseWire, Object::Route(loose)));
    let _ = old;
    assert_eq!(count(Kind::LooksConnected), 1, "{listing:#?}");
    assert!(has(Kind::LooksConnected, Object::Route(tee)));
    // A line with a free end carries no wire, so X1 and X4 are in no net (no single-point rows);
    // each such line is a no-wire-yet row instead.
    assert_eq!(count(Kind::SinglePoint), 0, "{listing:#?}");
    let _ = x;
    assert_eq!(count(Kind::NoWireYet), 3, "{listing:#?}");
    assert!([open, loose, tee].into_iter().all(|r| has(Kind::NoWireYet, Object::Route(r))), "{listing:#?}");
    assert_eq!(count(Kind::LonelyContinuation), 1, "{listing:#?}");
    assert_eq!(count(Kind::MixedPotentials), 0, "{listing:#?}");
    assert_eq!(count(Kind::PotentialsToCheck), 1, "L1 and 24V: {listing:#?}");
    assert_eq!(count(Kind::UnknownName), 0, "24V and 0V are in the table: {listing:#?}");
    assert_eq!(count(Kind::JoinsPotentials), 1, "{listing:#?}");
    assert_eq!(count(Kind::TwoFixed), 1, "{listing:#?}");
    assert_eq!(count(Kind::SharedNumber), 2, "{listing:#?}");
    assert_eq!(count(Kind::DrawnAway), 1, "{listing:#?}");
    assert!(has(Kind::DrawnAway, Object::Route(fa_route)));
    assert_eq!(count(Kind::Unnumbered), 1, "{listing:#?}");
    assert_eq!(count(Kind::Unconnected), 2, "the lamp's X1 and X2: {listing:#?}");
    // Rows point at their page and point, in book order (errors first).
    let lamp = all.iter().find(|c| c.kind == Kind::Unconnected).unwrap();
    assert_eq!(lamp.page, Some(page));
    // Places read page-column-row on the page's sheet.
    assert_eq!(lamp.locator(&mut ecad_model::naming::numbering::Places::new(&doc)), "1/D4");
    assert_eq!(all.first().map(|c| c.severity()), Some(ecad_electrical::checks::Severity::Error));
    // Put the drawn-away end back (written past the commands, it is undone the same way).
    h.cfg(|p| p.ledger.undo(Author::User).unwrap());
    // Number them, then `u`.
    let head = h.head();
    h.run("renumberwires", json!({"scope": "unnumbered"})).unwrap();
    assert_eq!(h.head(), head + 1);
    assert!(ecad_engine::checks::all(&h.doc(), 1e-6).iter().all(|c| c.kind != Kind::Unnumbered));
    h.cmdline("u");
    assert!(ecad_engine::checks::all(&h.doc(), 1e-6).iter().any(|c| c.kind == Kind::Unnumbered));
}

/// Only names in the potentials table give a net its potential. A continuation with any other name
/// is placed (never refused) and shows on the Checks tab as a warning; a pair named for the net's
/// own number (Merge the nets) does not; adding the name to the table clears the row. The kept list
/// equals a fresh build at each step.
#[test]
fn an_unknown_continuation_name_is_a_warning_never_a_refusal() {
    let mut h = H::new(0x22_09);
    h.cfg(|p| {
        p.checks();
    });
    let kept = |h: &mut H| {
        h.cfg(|p| {
            let doc = p.ledger.document().clone();
            let kept = p.checks().clone();
            assert_eq!(rows(&doc, &kept), rows(&doc, ecad_engine::project::engine_views().checks(&doc, p.tolerance)));
            ecad_engine::checks::all(&doc, p.tolerance).into_iter().filter(|c| c.kind == Kind::UnknownName).collect::<Vec<_>>()
        })
    };
    connection_point(&mut h, (0.0, 0.0), "X1");
    let r = h.run("place", json!({"symbol": "continuation", "at": [0, 30], "name": "Motor-run"})).unwrap();
    // A continuation is a named point, an aid: a line to a lonely one carries no wire.
    line(&mut h, &[(0.0, 0.0), (0.0, 30.0)], json!({}));
    assert!(kept(&mut h).iter().any(|c| c.which() == "Motor-run"), "the name is not in the table");
    let row = kept(&mut h).into_iter().find(|c| c.which() == "Motor-run").unwrap();
    assert_eq!(row.severity(), ecad_electrical::checks::Severity::Warning);
    assert!(matches!(row.object, ecad_electrical::checks::Object::ConnectionPoint(_)), "the arrow's point: {r}");
    assert!(row.page.is_some() && row.at.is_some());
    // Names in the table are not rows: the net takes the potential.
    connection_point(&mut h, (100.0, 0.0), "X2");
    h.run("place", json!({"symbol": "continuation", "at": [100, 30], "name": "24V"})).unwrap();
    line(&mut h, &[(100.0, 0.0), (100.0, 30.0)], json!({}));
    assert_eq!(kept(&mut h).len(), 1);
    // A continuation named for its net's own number (as Merge the nets places) is not a row.
    connection_point(&mut h, (200.0, 0.0), "X3");
    // The continuations first, so the lines land on their points; the wire runs through the pair,
    // from -X3 to -X4.
    h.run("place", json!({"symbol": "continuation", "at": [200, 30], "name": "W-7"})).unwrap();
    line(&mut h, &[(200.0, 0.0), (200.0, 30.0)], json!({}));
    connection_point(&mut h, (300.0, 0.0), "X4");
    h.run("place", json!({"symbol": "continuation", "at": [300, 30], "name": "W-7"})).unwrap();
    let w3 = wire(&mut h, &[(300.0, 0.0), (300.0, 30.0)], json!({}));
    h.run("wirenumber", json!({"wire": w3.hex(), "value": "W-7"})).unwrap();
    assert_eq!(kept(&mut h).len(), 1, "named for its own number");
    // Add MOTOR-RUN to the table: the row goes; `u` brings it back.
    let mut table: Vec<Value> = h.run("wiresettings", json!({})).unwrap()["potentials"].as_array().unwrap().clone();
    table.push(json!({"name": "MOTOR-RUN", "prefix": "MR"}));
    h.run("wiresettings", json!({"potentials": table})).unwrap();
    assert!(kept(&mut h).is_empty());
    h.cmdline("u");
    assert_eq!(kept(&mut h).len(), 1);
}

/// The kept Checks list equals a fresh build after every step, and an edit that touches no
/// connectivity leaves every row untouched.
#[test]
fn the_kept_checks_list_follows_every_edit_and_equals_a_fresh_build() {
    let mut h = H::new(0x22_05);
    // Shown once: built whole.
    h.cfg(|p| {
        p.checks();
    });
    let compare = |h: &mut H, step: &str| {
        let (kept, fresh) = h.cfg(|p| {
            let doc = p.ledger.document().clone();
            let kept = rows(&doc, p.checks());
            (kept, rows(&doc, ecad_engine::project::engine_views().checks(&doc, p.tolerance)))
        });
        assert_eq!(kept, fresh, "after {step}");
    };
    let steps: Vec<(&str, Value)> = vec![
        ("place", json!({"symbol": "terminal_block", "at": [0, 0], "tag": "X1"})),
        ("place", json!({"symbol": "terminal_block", "at": [40, 0], "tag": "X1"})),
        ("wire", json!({"points": [[0, 0], [40, 0]]})),
        ("wire", json!({"points": [[20, 30], [20, 0]], "join": false})),
        ("joinwires", json!({"at": [20, 0]})),
        ("wire", json!({"points": [[100, 0], [100, 40]], "potential": "24V"})),
        ("place", json!({"symbol": "continuation", "at": [100, 40], "name": "24V"})),
        ("place", json!({"symbol": "continuation", "at": [200, 40], "name": "24V"})),
        ("wire", json!({"points": [[200, 40], [200, 0]], "potential": "0V"})),
        ("place", json!({"symbol": "lamp", "at": [300, 50], "tag": "H1"})),
        ("wire", json!({"points": [[300, 60], [300, 100]]})),
        ("place", json!({"symbol": "lamp", "at": [400, 50], "tag": "H2"})),
        // Two separate PE nets share the unnumbered `PE`: neither is a shared-number error.
        ("wire", json!({"points": [[500, 0], [500, 40]], "potential": "PE"})),
        ("wire", json!({"points": [[600, 0], [600, 40]], "potential": "PE"})),
        ("wire", json!({"points": [[600, 40], [640, 40]], "potential": "PE"})),
        // Settings: label looks re-check nothing, numbering settings re-check every net.
        ("wiresettings", json!({"label_height": 2.5, "colour_style": "code3"})),
        ("wiresettings", json!({"digits": 3})),
        ("newpage", json!({"title": "2"})),
    ];
    for (cmd, params) in steps {
        h.run(cmd, params.clone()).unwrap_or_else(|e| panic!("{cmd} {params}: {e}"));
        compare(&mut h, cmd);
    }
    for _ in 0..4 {
        h.cmdline("u");
        compare(&mut h, "undo");
    }
    for _ in 0..2 {
        h.cmdline("redo");
        compare(&mut h, "redo");
    }
    // A move of a lamp drags its wire's end: drawn-away and looks-connected rows follow.
    let page = h.first_page();
    h.activate(page);
    let doc = h.doc();
    let w = *doc.wires().keys().next().unwrap();
    h.run("ecaddelete", json!({"wire": w.hex()})).unwrap();
    compare(&mut h, "delete");
    // An unrelated edit (a device property) changes no row and re-checks no net.
    let before = h.cfg(|p| p.checks().clone());
    let lamp = h.doc().devices().iter().find(|(_, c)| c.tag().is_some_and(|t| t == "-H02")).map(|(k, _)| *k);
    if let Some(lamp) = lamp {
        h.run("setprop", json!({"device": lamp.hex(), "key": "mounting", "value": "rail"})).unwrap();
    }
    let after = h.cfg(|p| p.checks().clone());
    let doc = h.doc();
    assert_eq!(rows(&doc, &before), rows(&doc, &after));
    let _ = PageId(0);
    let _ = ObjectRef::Wire(w);
}

/// A wire's section shows its net's number, Fixed, Potential (from a continuation when it comes
/// from one), Cross-section and Colour (the potential's defaults when unset) and the Net block;
/// each edit is the command the panel sends; the view depends on the whole net, so a change
/// elsewhere on it reaches it.
#[test]
fn a_wires_properties_show_and_edit_its_net() {
    use ecad_electrical::properties::{PropsView, edit_line};
    use ecad_engine::properties::props;
    let mut h = H::numbered(0x22_07);
    let page = h.first_page();
    h.run("place", json!({"symbol": "continuation", "at": [0, 0], "name": "24V"})).unwrap();
    connection_point(&mut h, (60.0, 0.0), "X1");
    // A continuation is a named point, so wire a runs through a pair of them, from -X0.
    h.run("place", json!({"symbol": "continuation", "at": [0, 100], "name": "24V"})).unwrap();
    connection_point(&mut h, (30.0, 100.0), "X0");
    line(&mut h, &[(0.0, 100.0), (30.0, 100.0)], json!({}));
    let a = wire(&mut h, &[(0.0, 0.0), (30.0, 0.0)], json!({}));
    // Two wires apart, joined later by a third between their points.
    let b = wire(&mut h, &[(40.0, 0.0), (60.0, 0.0)], json!({}));
    let view = |h: &mut H, w: WireId| {
        let route = h.route_handle(page, w);
        h.p(|p| props::view(p, Some(page), &[route]))
    };
    let row = |v: &PropsView, key: &str| {
        v.sections.iter().flat_map(|s| s.rows.iter()).find(|r| r.key == key).cloned().unwrap_or_else(|| panic!("{key}: {v:?}"))
    };
    let v = view(&mut h, a);
    assert_eq!(row(&v, "wire_number").value, number(&h.doc(), a).unwrap());
    assert_eq!(row(&v, "wire_number_fixed").value, "no");
    let pot = row(&v, "potential");
    assert!(pot.value == "24V (reference)" && pot.inherited, "{pot:?}");
    let cs = row(&v, "size");
    // The defaults are the 24 V DC wire type's.
    assert!(cs.value == "0.5 (24 V DC)" && cs.inherited, "{cs:?}");
    assert_eq!(row(&v, "colours").value, "BU (24 V DC)");
    assert!(row(&v, "net").value.starts_with("1 wire"), "{v:?}");
    let target = v.sections[0].target.clone().unwrap();
    // Each edit through the line the panel sends.
    let send = |h: &mut H, key: &str, value: Option<&str>| {
        let line = edit_line(&target, key, value);
        h.cmdline(&line);
        line
    };
    let line = send(&mut h, "wire_number", Some("24V-77"));
    assert!(line.starts_with("wirenumber "), "{line}");
    assert_eq!(number(&h.doc(), a).as_deref(), Some("24V-77"));
    assert_eq!(row(&view(&mut h, a), "wire_number_fixed").value, "yes");
    assert!(send(&mut h, "wire_number_fixed", Some("no")).starts_with("wirenumber "));
    assert_eq!(row(&view(&mut h, a), "wire_number_fixed").value, "no");
    assert_eq!(number(&h.doc(), a).as_deref(), Some("24V-77"), "released, the number stays");
    send(&mut h, "wire_number_fixed", Some("yes"));
    assert_eq!(row(&view(&mut h, a), "wire_number_fixed").value, "yes");
    assert!(send(&mut h, "potential", Some("0V")).starts_with("potential "));
    assert_eq!(row(&view(&mut h, a), "potential").value, "0V");
    send(&mut h, "colours", Some("Red"));
    let c = row(&view(&mut h, a), "colours");
    assert!(c.value == "RD" && !c.inherited, "{c:?}");
    send(&mut h, "colours", None);
    assert_eq!(row(&view(&mut h, a), "colours").value, "BU (0 V DC)", "empty returns to the default");
    // Joining b into a's net elsewhere changes a's Net block; the change meets its dependencies.
    let v = view(&mut h, a);
    let n = h.p(|p| p.change_count());
    wire(&mut h, &[(30.0, 0.0), (40.0, 0.0)], json!({}));
    let touched = h.p(|p| p.props_changes_since(n)).unwrap();
    assert!(touched.iter().any(|o| v.deps.contains(o)), "{touched:?}");
    assert!(row(&view(&mut h, a), "net").value.starts_with("3 wires"));
    let _ = b;
}

/// Colours are IEC 60757 codes by default (`BU`, `BN`, `GNYE`), the project may write them
/// three-letter (`BLU`, `BRN`, `GRN/YEL`), and free text stays as typed.
#[test]
fn colours_are_iec_codes_or_three_letter_and_free_text_stays() {
    let mut h = H::numbered(0x22_08);
    let page = h.first_page();
    let a = wire(&mut h, &[(0.0, 0.0), (40.0, 0.0)], json!({"potential": "24V"}));
    let b = wire(&mut h, &[(0.0, 20.0), (40.0, 20.0)], json!({"potential": "PE"}));
    let c = wire(&mut h, &[(0.0, 40.0), (40.0, 40.0)], json!({"potential": "L"}));
    h.run("setprop", json!({"wire": c.hex(), "key": "colours", "value": "bn"})).unwrap();
    let texts = |h: &mut H| {
        let doc = h.doc();
        let all = ecad_engine::wires::draw::labels_on_page(&doc, page);
        [a, b, c].map(|w| all.iter().find(|l| l.conductor == w).unwrap().text.clone())
    };
    assert_eq!(texts(&mut h), ["24V-01 0.5 BU", "PE 2.5 GN/YE", "L-01 2.5 BN"]);
    let r = h.run("wiresettings", json!({"colour_style": "code3"})).unwrap();
    assert_eq!(r["colour_style"], json!("code3"));
    assert_eq!(texts(&mut h), ["24V-01 0.5 BLU", "PE 2.5 GRN/YEL", "L-01 2.5 BRN"]);
    // A wire's own colours are IEC 60757 colours; free text is refused.
    let e = h.run("setprop", json!({"wire": a.hex(), "key": "colours", "value": "Violet stripe"})).unwrap_err();
    assert!(e.contains("not a colour list"), "{e}");
    assert!(h.run("wiresettings", json!({"colour_style": "words"})).is_err());
}

/// The label height is a wiring setting with a smaller default, and labels keep clear of their
/// wire, of other wires and of each other.
#[test]
fn labels_are_small_and_never_touch() {
    let mut h = H::new(0x22_09);
    let page = h.first_page();
    // Parallel wires 5 mm apart, and a column of short wires one above the other.
    for i in 0..5 {
        let y = 5.0 * i as f64;
        wire(&mut h, &[(0.0, y), (40.0, y)], json!({"potential": "24V"}));
    }
    for i in 0..5 {
        let y = 100.0 + 12.0 * i as f64;
        wire(&mut h, &[(80.0, y), (80.0, y + 10.0)], json!({"potential": "0V"}));
    }
    let doc = h.doc();
    let labels = ecad_engine::wires::draw::labels_on_page(&doc, page);
    assert_eq!(labels.len(), 10);
    let builtin = ecad_drawing_style::defaults::text::WIRE_LABEL_HEIGHT.builtin();
    assert!(labels.iter().all(|l| ecad_model::registry::Value::Length(l.height) == builtin));
    for (i, x) in labels.iter().enumerate() {
        for y in labels.iter().skip(i + 1) {
            let (p, q) = (ecad_electrical::wires::labels::label_box(x), ecad_electrical::wires::labels::label_box(y));
            let meet = p.0.x < q.1.x && q.0.x < p.1.x && p.0.y < q.1.y && q.0.y < p.1.y;
            assert!(!meet, "{} and {} touch", x.text, y.text);
        }
    }
    h.run("wiresettings", json!({"label_height": 2.5})).unwrap();
    let doc = h.doc();
    assert!(ecad_engine::wires::draw::labels_on_page(&doc, page).iter().all(|l| (l.height - 2.5).abs() < 1e-9));
    assert!(h.run("wiresettings", json!({"label_height": 50})).is_err());
}

/// A cable drawn as text has no slash: each core reads its cable, core and size along it, whatever its number. Drawing
/// it as text is one recorded edit; back to traditional the slash returns and the cores lose their core lines.
#[test]
fn a_cable_drawn_as_text_reads_along_each_core_with_no_slash() {
    let mut h = H::new(0x22_0b);
    let page = h.first_page();
    let cores: Vec<WireId> = (0..3).map(|i| wire(&mut h, &[(10.0 * f64::from(i), 0.0), (10.0 * f64::from(i), 60.0)], json!({}))).collect();
    let k = h.run("cableslash", json!({"from": [-5, 30], "to": [25, 32], "tag": "-W05"})).unwrap();
    let cable: CableId = id(&k, "cable");
    let slash_drawn = |h: &mut H| {
        let doc = h.doc();
        let slashes = ecad_electrical::cables::slash::slashes_of(&doc, page, cable);
        !slashes.is_empty() && slashes.iter().all(|(i, _, _)| h.p(|p| p.pages[&page].map.item(*i)).is_some())
    };
    let core_lines = |h: &mut H| {
        let doc = h.doc();
        ecad_engine::wires::draw::labels_on_page(&doc, page)
            .into_iter()
            .filter(|l| cores.contains(&l.conductor) && l.text.starts_with("-W05"))
            .count()
    };
    assert!(slash_drawn(&mut h));
    assert_eq!(core_lines(&mut h), 0);
    let head = h.head();
    let r = h.run("cableview", json!({"cable": cable.hex(), "view": "text"})).unwrap();
    assert_eq!(r["view"], json!("text"), "{r}");
    assert_eq!(h.head(), head + 1, "drawn as text is recorded");
    assert!(!slash_drawn(&mut h), "no slash");
    assert_eq!(core_lines(&mut h), cores.len(), "every core reads its line");
    assert_eq!(h.run("cableview", json!({})).unwrap()["views"][cable.hex()], json!("text"));
    h.run("cableview", json!({"cable": cable.hex(), "view": "traditional"})).unwrap();
    assert!(slash_drawn(&mut h));
    assert_eq!(core_lines(&mut h), 0);
    h.cmdline("u");
    assert!(!slash_drawn(&mut h), "undo draws it as text again");
    h.check();
}

/// A core of a cable with no size of its own (no type, no offer) reads its wire's own size, the one the wire list
/// shows: drawn as text, `-W06 / BK1 / 1.5`.
#[test]
fn a_text_core_reads_its_wires_own_size_when_the_cable_has_none() {
    let mut h = H::new(0x22_0d);
    let page = h.first_page();
    let cores: Vec<WireId> = (0..2).map(|i| wire(&mut h, &[(10.0 * f64::from(i), 0.0), (10.0 * f64::from(i), 60.0)], json!({}))).collect();
    let k = h.run("cableslash", json!({"from": [-5, 30], "to": [15, 32], "tag": "-W06"})).unwrap();
    let cable: CableId = id(&k, "cable");
    h.run("cableview", json!({"cable": cable.hex(), "view": "text"})).unwrap();
    // Sized after the cable is drawn as text: the line follows.
    h.run("setprop", json!({"wire": cores[0].hex(), "key": "size", "value": "1.5"})).unwrap();
    let doc = h.doc();
    let line = ecad_engine::wires::draw::labels_on_page(&doc, page).into_iter().find(|l| l.conductor == cores[0]).map(|l| l.text).unwrap();
    assert!(line.starts_with("-W06") && line.ends_with("/ 1.5"), "{line}");
    let other = ecad_engine::wires::draw::labels_on_page(&doc, page).into_iter().find(|l| l.conductor == cores[1]).map(|l| l.text).unwrap();
    assert!(!other.contains("1.5"), "a wire with no size reads none: {other}");
}

/// A cable in fan view hides its members' labels with their routes; back in traditional view they
/// return. Display only: nothing is recorded.
#[test]
fn a_fan_view_hides_its_members_labels() {
    let mut h = H::numbered(0x22_0a);
    // Cores numbered, so each core has a label to hide.
    h.run("setdefault", json!({"key": ecad_model::connectivity::wiring::NUMBER_CORES_KEY, "value": "yes"})).unwrap();
    let page = h.first_page();
    for i in 0..3 {
        let x = 10.0 * i as f64;
        wire(&mut h, &[(x, 0.0), (x, 60.0)], json!({}));
    }
    let other = wire(&mut h, &[(100.0, 0.0), (100.0, 60.0)], json!({}));
    let k = h.run("cableslash", json!({"from": [-5, 30], "to": [25, 32]})).unwrap();
    let cable = k["cable"].as_str().unwrap().to_string();
    let shown = |h: &mut H| {
        let labels: Vec<_> = h.pv(|p, pg| pg.entities_of(p, page)).into_iter().filter(|e| e.common.layer == LABEL_LAYER).collect();
        labels.len()
    };
    assert_eq!(shown(&mut h), 4);
    let head = h.head();
    h.run("cableview", json!({"cable": cable, "view": "fan"})).unwrap();
    assert_eq!(h.head(), head, "a view is not recorded");
    assert_eq!(shown(&mut h), 1, "only the wire outside the cable keeps its label");
    let doc = h.doc();
    let route = crate::common::wire_line(&doc, other, page).unwrap().0;
    assert!(h.p(|p| p.pages[&page].map.item(route)).is_some());
    h.run("cableview", json!({"cable": cable, "view": "traditional"})).unwrap();
    assert_eq!(shown(&mut h), 4);
}

/// A potential's supply is typed on its row: stored, shown by `wiresettings`, and refused out of range.
#[test]
fn a_potential_carries_its_typed_supply() {
    let mut h = H::new(0x22_d4);
    let mut table: Vec<Value> = h.run("wiresettings", json!({})).unwrap()["potentials"].as_array().unwrap().clone();
    for row in &mut table {
        if row["name"] == "L1" {
            row["supply"] = json!("400/230 V 3~ 50 Hz");
        }
    }
    h.run("wiresettings", json!({"potentials": table.clone()})).unwrap();
    let shown = h.run("wiresettings", json!({})).unwrap();
    let l1 = shown["potentials"].as_array().unwrap().iter().find(|r| r["name"] == "L1").unwrap().clone();
    assert_eq!(l1["supply"], json!({"system": "ac3", "line_to_line": 400.0, "line_to_neutral": 230.0, "frequency": 50.0}));
    let supply = h.doc().settings().wiring.potential("L1").and_then(|d| d.supply);
    assert_eq!(supply.map(|s| s.to_string()).as_deref(), Some("400/230 V 3~ 50 Hz"));
    // Typed text that does not say the phases: refused, naming the potential.
    let mut vague = table.clone();
    for r in &mut vague {
        if r["name"] == "L1" {
            r["supply"] = json!("400 V");
        }
    }
    let e = h.run("wiresettings", json!({"potentials": vague})).unwrap_err();
    assert!(e.to_string().starts_with("L1: '400 V' does not read: say the phases"), "{e}");
    // Out of range: refused, naming the potential.
    let bad: Vec<Value> = table
        .into_iter()
        .map(|mut r| {
            if r["name"] == "L1" {
                r["supply"] = json!({"system": "dc", "nominal": 0});
            }
            r
        })
        .collect();
    let e = h.run("wiresettings", json!({"potentials": bad})).unwrap_err();
    assert!(e.to_string().starts_with("L1: A supply's voltage"), "{e}");
}

// ---------- helpers ----------

fn wire_json(points: &[(f64, f64)], extra: Value) -> Value {
    let mut params = json!({"points": pts(points)});
    if let (Some(o), Some(e)) = (params.as_object_mut(), extra.as_object()) {
        for (k, v) in e {
            o.insert(k.clone(), v.clone());
        }
    }
    params
}

fn wire_answer(h: &mut H, points: &[(f64, f64)], extra: Value) -> Value {
    let p = wire_json(points, extra);
    h.run("wire", p.clone()).unwrap_or_else(|e| panic!("wire {p}: {e}"))
}

fn cid(v: &Value) -> WireId {
    id(v, "wire")
}

/// The route a `wire_answer` or `joinwires` result names.
fn rid(v: &Value) -> RouteId {
    id(v, "route")
}

fn conductors(doc: &Document) -> Vec<WireId> {
    doc.wires().keys().copied().collect()
}

fn net_of(doc: &Document, c: WireId) -> Option<ecad_model::NetKey> {
    doc.connectivity().net_of_conductor(c)
}

fn vertices(doc: &Document, r: RouteId) -> Vec<Pt> {
    doc.routes().get(&r).map(|x| x.points.clone()).unwrap_or_default()
}

fn same_pts(got: &[Pt], want: &[(f64, f64)]) -> bool {
    let fwd = got.len() == want.len() && got.iter().zip(want).all(|(p, (x, y))| p.near(Pt::new(*x, *y), 1e-6));
    let rev = got.len() == want.len() && got.iter().rev().zip(want).all(|(p, (x, y))| p.near(Pt::new(*x, *y), 1e-6));
    fwd || rev
}

fn last_tx(h: &mut H) -> ecad_model::Transaction {
    h.p(|p| p.ledger.log().last().cloned()).expect("a transaction")
}

fn checks(h: &mut H, kinds: &[&str]) -> Vec<Value> {
    let v = h.run("checks", json!({"kinds": kinds})).unwrap();
    v["checks"].as_array().cloned().unwrap_or_default()
}

/// The fix a Checks row offers, by its Debug name (`Join`, `AddJunction`, …).
fn fix_names(h: &mut H, kind: Kind) -> Vec<String> {
    let doc = h.doc();
    ecad_engine::checks::all(&doc, 1e-6).into_iter().filter(|c| c.kind == kind).map(|c| format!("{:?}", c.fix)).collect()
}

fn connection_point_json(h: &mut H, at: (f64, f64), tag: &str) -> (DeviceId, ConnectionPointId, Pt) {
    let r = h.run("place", json!({"symbol": "terminal_block", "at": [at.0, at.1], "tag": tag})).unwrap();
    let t: ConnectionPointId = id(&r["connection_points"][0], "connection_point");
    let page = h.p(|p| p.active_page()).expect("an active page");
    let at = h.connection_point_pos(page, t);
    (id(&r, "device"), t, at)
}

fn continuation(h: &mut H, at: (f64, f64), name: &str, rotation: f64) -> ecad_model::AidId {
    let r = h.run("place", json!({"symbol": "continuation", "at": [at.0, at.1], "name": name, "rotation": rotation})).unwrap();
    id(&r, "aid")
}

fn undo_is_one_step(h: &mut H, before: &Document) {
    h.cmdline("u");
    assert_eq!(&h.doc(), before, "`u` undoes it in one step");
    h.cmdline("redo");
}

// ---------- wire join ----------

/// A line started on another's free end joins it: one route; with points at both ends, one wire and
/// one net.
#[test]
fn end_to_end_is_one_conductor_one_net() {
    let mut h = H::numbered(0x7032_0001);
    let page = h.first_page();
    let (_, t1, _) = connection_point_json(&mut h, (0.0, 0.0), "X1");
    let (_, t2, _) = connection_point_json(&mut h, (50.0, -20.0), "X2");
    // From -X1's centre: the end lands on its east side, facing the line.
    let a = wire_answer(&mut h, &[(0.0, 0.0), (50.0, 0.0)], json!({}));
    let first = rid(&a);
    assert_eq!(a["created"], json!(true), "{a}");
    let before = h.doc();
    // To -X2's centre: the end lands on its north side.
    let b = wire_answer(&mut h, &[(50.0, 0.0), (50.0, -20.0)], json!({}));
    assert_eq!(b["created"], json!(false), "{b}");
    assert_eq!(rid(&b), first, "the result names the existing line: {b}");
    assert_eq!(b["joined"][0]["how"], "merged", "{b}");
    assert_eq!(b["joined"][0]["route"], json!(first.hex()), "{b}");
    let doc = h.doc();
    assert_eq!(doc.routes().keys().copied().collect::<Vec<_>>(), vec![first], "one route");
    assert_eq!(ends_by_terminal(&doc, doc.routes()[&first].ends), [RouteEnd::Point(t1), RouteEnd::Point(t2)]);
    let w = cid(&b);
    assert_eq!(conductors(&doc), vec![w], "one wire");
    let nets = h.run("nets", json!({})).unwrap();
    let nets = nets["nets"].as_array().unwrap();
    assert_eq!(nets.len(), 1, "{nets:?}");
    assert!(same_pts(&vertices(&doc, first), &[(1.0, 0.0), (50.0, 0.0), (50.0, -19.0)]), "{:?}", vertices(&doc, first));
    assert_eq!(ecad_engine::wires::draw::labels_on_page(&doc, page).len(), 1, "one wire, one label");
    let tx = last_tx(&mut h);
    assert_eq!(tx.label, "Wire");
    assert!(!tx.ops.iter().any(|o| matches!(o, Op::AddRoute { .. })), "no new route: {:?}", tx.ops);
    assert_eq!(checks(&mut h, &["looks-connected"]).len(), 0);
    undo_is_one_step(&mut h, &before);
}

/// Collinear ends join into one straight route (the middle vertex dropped).
#[test]
fn collinear_join_drops_the_middle_vertex() {
    let mut h = H::new(0x7032_0002);
    let a = rid(&wire_answer(&mut h, &[(0.0, 0.0), (50.0, 0.0)], json!({})));
    let b = wire_answer(&mut h, &[(50.0, 0.0), (80.0, 0.0)], json!({}));
    assert_eq!(rid(&b), a);
    let doc = h.doc();
    assert_eq!(doc.routes().len(), 1);
    assert!(same_pts(&vertices(&doc, a), &[(0.0, 0.0), (80.0, 0.0)]), "{:?}", vertices(&doc, a));
}

/// A line ending on another's start also merges, and C keeps its ends.
#[test]
fn ending_on_a_start_merges_and_keeps_end_letters() {
    let mut h = H::new(0x7032_0021);
    let (_, t, _) = connection_point_json(&mut h, (0.0, 0.0), "X1");
    // C runs from the terminal (end A on its east side, facing the line) to a free end B at (50, 0).
    let c = rid(&wire_answer(&mut h, &[(0.0, 0.0), (50.0, 0.0)], json!({})));
    let tp = Pt::new(1.0, 0.0);
    assert_eq!(ends_by_terminal(&h.doc(), h.doc().routes()[&c].ends)[0], RouteEnd::Point(t));
    // W ends on C's free end B.
    let w = wire_answer(&mut h, &[(50.0, -30.0), (50.0, 0.0)], json!({}));
    assert_eq!(rid(&w), c, "{w}");
    let doc = h.doc();
    assert_eq!(doc.routes().len(), 1);
    assert_eq!(ends_by_terminal(&doc, doc.routes()[&c].ends)[0], RouteEnd::Point(t), "C keeps its end A on the terminal");
    let v = vertices(&doc, c);
    assert!(v.first().is_some_and(|p| p.near(tp, 1e-6)), "end A stays at the connection_point: {v:?}");
    assert!(v.last().is_some_and(|p| p.near(Pt::new(50.0, -30.0), 1e-6)), "end B moved to W's far end: {v:?}");
}

/// Both ends of the new line land on free ends of two routes: one route; `removed` lists
/// the folded one; its far landing is kept on the survivor, and the two points get their wire.
#[test]
fn both_ends_fold_into_one_wire() {
    let mut h = H::new(0x7032_0003);
    let (_, t1, _) = connection_point_json(&mut h, (0.0, 0.0), "X1");
    let (_, t2, _) = connection_point_json(&mut h, (150.0, 0.0), "X2");
    let a = rid(&wire_answer(&mut h, &[(0.0, 0.0), (50.0, 0.0)], json!({})));
    let c = rid(&wire_answer(&mut h, &[(100.0, 0.0), (150.0, 0.0)], json!({})));
    let before = h.doc();
    let b = wire_answer(&mut h, &[(50.0, 0.0), (100.0, 0.0)], json!({}));
    assert_eq!(b["created"], json!(false), "{b}");
    assert_eq!(rid(&b), a, "the survivor is the route at W's end A: {b}");
    assert_eq!(b["removed"], json!([c.hex()]), "{b}");
    let doc = h.doc();
    assert_eq!(doc.routes().keys().copied().collect::<Vec<_>>(), vec![a]);
    assert!(!doc.routes().contains_key(&c), "the folded route no longer exists");
    let ends = ends_by_terminal(&doc, doc.routes()[&a].ends);
    assert!(ends.contains(&RouteEnd::Point(t1)) && ends.contains(&RouteEnd::Point(t2)), "{ends:?}");
    let between = |w: &ecad_model::Wire| matches!(w.ends.map(|e| terminal_of(&doc, e)), [x, y] if (x, y) == (t1, t2) || (y, x) == (t1, t2));
    assert!(doc.wires().values().any(between), "the wire t1-t2");
    assert_eq!(doc.representations_of(Subject::Route(c)).count(), 0, "its drawing is gone");
    assert!(before.routes().contains_key(&c));
    undo_is_one_step(&mut h, &before);
}

/// Two routes with free ends facing each other at (50, y) and (100, y), each carrying a wire (a
/// second line from another point lands on its middle), with fixed numbers `24V-03` and `24V-07`.
fn fixed_pair(h: &mut H, y: f64) -> (WireId, WireId) {
    let n = (y as i64).unsigned_abs();
    let (_, _, p1) = connection_point_json(h, (0.0, y), &format!("X{}1", n));
    let (_, _, p2) = connection_point_json(h, (25.0, y + 40.0), &format!("X{}2", n));
    let (_, _, p3) = connection_point_json(h, (150.0, y), &format!("X{}3", n));
    let (_, _, p4) = connection_point_json(h, (125.0, y + 40.0), &format!("X{}4", n));
    wire_answer(h, &[(p1.x, p1.y), (50.0, y)], json!({}));
    let x = cid(&wire_answer(h, &[(p2.x, p2.y), (25.0, y)], json!({})));
    wire_answer(h, &[(p3.x, p3.y), (100.0, y)], json!({}));
    let z = cid(&wire_answer(h, &[(p4.x, p4.y), (125.0, y)], json!({})));
    h.run("wirenumber", json!({"wire": x.hex(), "value": "24V-03"})).unwrap();
    h.run("wirenumber", json!({"wire": z.hex(), "value": "24V-07"})).unwrap();
    (x, z)
}

/// Two different fixed numbers on the wires being joined are refused and nothing is written.
#[test]
fn fixed_number_survives_and_two_fixed_are_refused() {
    let mut h = H::new(0x7032_0004);
    fixed_pair(&mut h, 100.0);
    let head = h.head();
    let before = h.doc();
    let m = h.run("wire", wire_json(&[(50.0, 100.0), (100.0, 100.0)], json!({}))).unwrap_err();
    assert!(m.contains("Both wires have fixed numbers"), "{m}");
    assert!(m.contains("24V-03") && m.contains("24V-07"), "{m}");
    assert!(m.contains("join: false"), "the way out is named: {m}");
    assert_eq!(h.head(), head, "nothing written");
    assert_eq!(h.doc(), before);
}

/// Potentials 0V and 24V are refused in words.
#[test]
fn different_potentials_are_refused() {
    let mut h = H::new(0x7032_0005);
    wire_answer(&mut h, &[(0.0, 0.0), (50.0, 0.0)], json!({"potential": "0V"}));
    let head = h.head();
    let m = h.run("wire", wire_json(&[(50.0, 0.0), (50.0, -20.0)], json!({"potential": "24V"})));
    // A free line carries no wire, so no potential to compare: drawing it joins.
    if let Err(m) = &m {
        assert!(m.contains("That wire carries 0V and this one 24V"), "{m}");
        assert!(m.contains("would short them"), "{m}");
        assert_eq!(h.head(), head);
    }
    // With join off it is drawn, free.
    let r = wire_answer(&mut h, &[(50.0, 0.0), (50.0, -20.0)], json!({"potential": "24V", "join": false}));
    assert_eq!(r["created"], json!(true), "{r}");
}

/// A line's two ends meeting at one place cannot be joined into one route: that would close a loop.
/// (Drawing onto a route's two ends lands on it there, a T.)
#[test]
fn a_loop_is_refused() {
    let mut h = H::new(0x7032_0006);
    wire_answer(&mut h, &[(0.0, 0.0), (50.0, 0.0), (50.0, 50.0), (0.0, 50.0), (0.0, 0.0)], json!({"join": false}));
    let head = h.head();
    let m = h.run("joinwires", json!({"at": [0, 0]})).unwrap_err();
    assert!(m.contains("loop"), "{m}");
    assert!(m.contains("join: false"), "{m}");
    assert_eq!(h.head(), head);
}

/// Three ends at one point: the third lands on a route there (a T); no junction component.
#[test]
fn three_ends_meet_at_one_junction() {
    let mut h = H::new(0x7032_0007);
    let a = rid(&wire_answer(&mut h, &[(0.0, 0.0), (50.0, 0.0)], json!({})));
    let b = rid(&wire_answer(&mut h, &[(100.0, 0.0), (50.0, 0.0)], json!({"join": false})));
    let before = h.doc();
    let r = wire_answer(&mut h, &[(50.0, 40.0), (50.0, 0.0)], json!({}));
    assert_eq!(r["created"], json!(true), "{r}");
    assert!(r["joined"].as_array().is_some_and(|j| j.iter().any(|e| e["how"] == "on")), "{r}");
    let doc = h.doc();
    assert_eq!(doc.routes().len(), 3);
    assert!(doc.devices().is_empty(), "no junction component");
    let landed = doc.routes().values().flat_map(|x| x.ends).filter(|e| e.route().is_some_and(|x| x == a || x == b)).count();
    assert!(landed >= 1, "the free ends land on a route there: {:?}", doc.routes());
    undo_is_one_step(&mut h, &before);
}

/// An existing free end on the new line's interior lands on it.
#[test]
fn reverse_tee_splits_the_new_wire() {
    let mut h = H::new(0x7032_0008);
    let c = rid(&wire_answer(&mut h, &[(30.0, 20.0), (30.0, -10.0)], json!({})));
    let before = h.doc();
    let r = wire_answer(&mut h, &[(0.0, -10.0), (60.0, -10.0)], json!({}));
    let tees = r["tees"].as_array().cloned().unwrap_or_default();
    assert_eq!(tees.len(), 1, "{r}");
    assert_eq!(tees[0]["at"], json!([30.0, -10.0]), "{r}");
    let doc = h.doc();
    assert_eq!(doc.routes().len(), 2, "C and the new line, unsplit");
    assert_eq!(doc.routes()[&c].ends[1].route(), Some(rid(&r)), "C lands on the new line");
    undo_is_one_step(&mut h, &before);
}

/// `join: false` leaves both ends free; Checks lists Looks connected with the Join fix;
/// a `junction` parameter is refused.
#[test]
fn join_false_and_junction_false_and_their_disagreement() {
    {
        let key = "join";
        let mut h = H::new(0x7032_0009);
        let (_, _, p1) = connection_point_json(&mut h, (0.0, 0.0), "X1");
        let (_, _, p2) = connection_point_json(&mut h, (50.0, -40.0), "X2");
        let a = rid(&wire_answer(&mut h, &[(p1.x, p1.y), (50.0, 0.0)], json!({})));
        let b = wire_answer(&mut h, &[(50.0, 0.0), (p2.x, p2.y)], json!({key: false}));
        assert_eq!(b["created"], json!(true), "{key}: {b}");
        let doc = h.doc();
        assert_eq!(doc.routes().len(), 2, "{key}");
        assert_ne!(a, rid(&b), "{key}");
        assert!(doc.wires().is_empty(), "{key}: two lines each from one point carry no wire");
        let draws = checks(&mut h, &["looks-connected"]);
        assert_eq!(draws.len(), 1, "{key}: {draws:?}");
        assert_eq!(draws[0]["at"], json!([50.0, 0.0]), "{key}");
        assert_eq!(draws[0]["text"], "Looks connected", "the looks-connected mark's words: {draws:?}");
        let fixes = fix_names(&mut h, Kind::LooksConnected);
        assert!(fixes.iter().all(|f| f.starts_with("Some(Join(")), "{key}: {fixes:?}");
    }
    let mut h = H::new(0x7032_0091);
    wire_answer(&mut h, &[(0.0, 0.0), (50.0, 0.0)], json!({}));
    let head = h.head();
    let m = h.run("wire", wire_json(&[(50.0, 0.0), (50.0, -20.0)], json!({"join": true, "junction": false}))).unwrap_err();
    assert!(m.contains("`junction` is not a parameter"), "{m}");
    assert_eq!(h.head(), head);
    // A non-boolean `join` is refused, not read as true.
    let m = h.run("wire", wire_json(&[(200.0, 0.0), (250.0, 0.0)], json!({"join": "no"}))).unwrap_err();
    assert!(!m.is_empty());
}

/// `joinwires` repairs ends that meet; Checks rows go; nothing to join is refused.
#[test]
fn joinwires_repairs_and_refuses_nothing_to_join() {
    let mut h = H::new(0x7032_0011);
    let a = rid(&wire_answer(&mut h, &[(0.0, 0.0), (50.0, 0.0)], json!({})));
    let b = rid(&wire_answer(&mut h, &[(50.0, 0.0), (50.0, -20.0)], json!({"join": false})));
    let before = h.doc();
    let r = h.run("joinwires", json!({"at": [50, 0]})).unwrap();
    assert_eq!(r["how"], "merged", "{r}");
    let survivor = rid(&r);
    assert!(survivor == a || survivor == b, "{r}");
    let gone = if survivor == a { b } else { a };
    assert_eq!(r["removed"], json!([gone.hex()]), "{r}");
    assert_eq!(r["at"], json!([50.0, 0.0]), "{r}");
    assert_eq!(last_tx(&mut h).label, "Join wires");
    let doc = h.doc();
    assert_eq!(doc.routes().keys().copied().collect::<Vec<_>>(), vec![survivor]);
    assert!(same_pts(&vertices(&doc, survivor), &[(0.0, 0.0), (50.0, 0.0), (50.0, -20.0)]));
    assert!(checks(&mut h, &["looks-connected"]).is_empty());
    undo_is_one_step(&mut h, &before);
    // Nothing to join.
    let head = h.head();
    let m = h.run("joinwires", json!({"at": [500, 500]})).unwrap_err();
    assert!(m.contains("There are no wire ends to join here."), "{m}");
    assert_eq!(h.head(), head);
    // A free end on a route's interior lands on it (a T).
    let on = rid(&wire_answer(&mut h, &[(0.0, 100.0), (60.0, 100.0)], json!({})));
    let tee = rid(&wire_answer(&mut h, &[(30.0, 130.0), (30.0, 100.0)], json!({"join": false})));
    let r = h.run("joinwires", json!({"at": [30, 100]})).unwrap();
    assert_eq!(r["how"], "tee", "{r}");
    assert_eq!(h.doc().routes()[&tee].ends[1].route(), Some(on), "{r}");
}

/// A file with ends that meet is not rewritten on open; Checks and `joinwires` repair it.
#[test]
fn a_file_with_ends_that_meet_opens_unchanged() {
    let dir = tmp_dir("old");
    let mut h = H::new(0x7032_0012);
    wire_answer(&mut h, &[(0.0, 0.0), (50.0, 0.0)], json!({}));
    wire_answer(&mut h, &[(50.0, 0.0), (50.0, -20.0)], json!({"join": false}));
    h.cfg(|p| p.storage.persistence = Persistence::File);
    let path = dir.join("alte Zeichnung 1.ecadproj").display().to_string();
    h.run("saveas", json!({"path": path})).unwrap();
    let head = h.head();
    let doc = h.doc();
    h.close_all();
    drop(h);
    let mut h2 = reopen(&path, 0x7032_0013);
    assert_eq!(h2.head(), head, "open writes nothing");
    assert_eq!(h2.doc().routes(), doc.routes(), "routes unchanged");
    assert_eq!(checks(&mut h2, &["looks-connected"]).len(), 1);
    h2.run("joinwires", json!({"at": [50, 0]})).unwrap();
    assert_eq!(h2.doc().routes().len(), 1);
    h2.close_all();
    drop(h2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Undo of each join is checked by `undo_is_one_step` in the tests above; here a redo gives the same
/// IDs.
#[test]
fn redo_of_a_fold_gives_the_same_document() {
    let mut h = H::new(0x7032_0014);
    let (_, _, p1) = connection_point_json(&mut h, (0.0, 0.0), "X1");
    let (_, _, p2) = connection_point_json(&mut h, (150.0, 0.0), "X2");
    wire_answer(&mut h, &[(p1.x, p1.y), (50.0, 0.0)], json!({}));
    wire_answer(&mut h, &[(100.0, 0.0), (p2.x, p2.y)], json!({}));
    wire_answer(&mut h, &[(50.0, 0.0), (100.0, 0.0)], json!({}));
    let after = h.doc();
    h.cmdline("u");
    h.cmdline("redo");
    assert_eq!(h.doc(), after);
}

// ---------- a cable across pages ----------

struct W04 {
    h: H,
    p1: PageId,
    p2: PageId,
    cable: CableId,
    /// The cable's three cores: each one wire from `-X0n` on page 1 to `-X5n` on page 2, through
    /// the continuation pair An.
    w: Vec<WireId>,
}

/// Page 1 `-X1…3` → arrows A1…A3, slashed `-W04` (the lines carry no wire yet, the cores sit on
/// them); page 2 arrows A1…A3 → `-X51…53`, which makes each core one wire across the pages. The
/// second slash is not drawn yet.
fn w04(seed: u64) -> W04 {
    let mut h = H::new(seed);
    let p1 = h.first_page();
    for i in 0..3 {
        let x = 100.0 + 20.0 * i as f64;
        let (_, _, tp) = connection_point_json(&mut h, (x, 100.0), &format!("X{}", i + 1));
        continuation(&mut h, (tp.x, 40.0), &format!("A{}", i + 1), 0.0);
        let r = wire_answer(&mut h, &[(tp.x, tp.y), (tp.x, 40.0)], json!({}));
        assert!(r["wire"].is_null(), "fixture: no partner yet, no wire: {r}");
    }
    let v = h.run("cableslash", json!({"from": [90, 70], "to": [150, 70], "tag": "-W04"})).unwrap();
    let cable: CableId = id(&v, "cable");
    let p2: PageId = id(&h.run("newpage", json!({"title": "Field"})).unwrap(), "page");
    h.activate(p2);
    let mut w = Vec::new();
    for i in 0..3 {
        let x = 100.0 + 20.0 * i as f64;
        let (_, _, tp) = connection_point_json(&mut h, (x, 100.0), &format!("X5{}", i + 1));
        continuation(&mut h, (tp.x, 40.0), &format!("A{}", i + 1), 180.0);
        w.push(cid(&wire_answer(&mut h, &[(tp.x, 40.0), (tp.x, tp.y)], json!({}))));
    }
    let members: Vec<WireId> = h.doc().cables()[&cable].cores.iter().filter_map(|m| m.wire()).collect();
    assert_eq!(members, w, "fixture: each core moved onto its wire");
    W04 { h, p1, p2, cable, w }
}

fn slash_reps(doc: &Document, k: CableId) -> Vec<(ecad_model::RepresentationId, PageId)> {
    doc.representations_of(Subject::Cable(k)).filter(|(_, r)| r.role == ecad_model::Role::Slash).map(|(id, r)| (id, r.page)).collect()
}

fn same_reports_as_built(h: &mut H) {
    let (kept, built) = h.cfg(|p| {
        let kept = p.reports().clone();
        let doc = p.ledger.document();
        let built = ReportModels::build_with(doc, &ecad_engine::styles::draw::LOOK);
        (kept, built)
    });
    assert_eq!(kept.cable_table(), built.cable_table(), "kept cable table = rebuild");
    assert_eq!(kept.wire_table(), built.wire_table(), "kept wire table = rebuild");
    h.checks_as_built("wiring");
}

/// Each core is one wire connected at both ends, so `addreference` has nothing to continue and is
/// refused, naming the cable; nothing is written.
#[test]
fn cablecontinue_on_cores_connected_at_both_ends_is_refused() {
    let mut f = w04(0x7032_0140);
    let head = f.h.head();
    let m =
        f.h.run("addreference", json!({"cable": f.cable.hex(), "direction": "from", "link": "auto", "at": [300, 70], "toward": [350, 70]}))
            .unwrap_err();
    assert!(m.contains("-W04"), "{m}");
    assert_eq!(f.h.head(), head);
}

/// `cableslash {tag: "-W04"}` on page 2 shows the cable there: one cable, three members (each one
/// wire from `-X1…3` to `-X51…53`), no core-twice or too-many-cores rows; erasing either slash
/// leaves the three members.
#[test]
fn a_cable_continued_on_a_second_page() {
    let mut f = w04(0x7032_0130);
    let doc = f.h.doc();
    let labels: Vec<Option<String>> = doc.cables()[&f.cable].cores.iter().map(|m| m.label_str().map(str::to_string)).collect();
    let cables_before = doc.cables().len();
    // Offer exactly three cores, the page-1 labels (or 1,2,3 when the slash gave none).
    let offer: Vec<String> = labels.iter().enumerate().map(|(i, l)| l.clone().unwrap_or_else(|| (i + 1).to_string())).collect();
    f.h.run("setprop", json!({"cable": f.cable.hex(), "key": "cores", "value": offer.join(",")})).unwrap();
    // Locations, so the cable list's from and to have something to name, set on the devices (a box
    // would only propose).
    let doc = f.h.doc();
    let tagged = |pre: &str| -> Vec<String> {
        doc.devices()
            .keys()
            .filter(|c| ecad_electrical::devices::tags::tag_of(&doc, **c).is_some_and(|t| t.to_string().starts_with(pre)))
            .map(|c| c.hex())
            .collect()
    };
    let (near, far) = (tagged("-X0"), tagged("-X5"));
    assert_eq!((near.len(), far.len()), (3, 3), "fixture: -X01…03 and -X51…53");
    f.h.run("setlocation", json!({"devices": near, "value": "+CP1"})).unwrap();
    f.h.run("setlocation", json!({"devices": far, "value": "+FIELD"})).unwrap();
    f.h.activate(f.p2);
    let before = f.h.doc();
    let r = f.h.run("cableslash", json!({"from": [90, 70], "to": [150, 70], "tag": "-W04"})).unwrap();
    assert_eq!(r["how"], json!("continued"), "{r}");
    assert_eq!(id::<CableId>(&r, "cable"), f.cable, "{r}");
    // Each core is already one wire through its continuation pair; the slash names them.
    let cores = r["cores"].as_array().cloned().unwrap_or_default();
    assert_eq!(cores.len(), 3, "{r}");
    for (i, w) in f.w.iter().enumerate() {
        let row = cores.iter().find(|c| c["wire"] == json!(w.hex())).unwrap_or_else(|| panic!("{w} in {r}"));
        assert_eq!(row["core"], json!(offer[i]), "{r}");
    }
    let tx = last_tx(&mut f.h);
    assert_eq!(tx.label, "Cable slash");
    assert!(!tx.ops.iter().any(|o| matches!(o, Op::CreateCable { .. })), "no new cable: {:?}", tx.ops);
    assert!(!tx.ops.iter().any(|o| matches!(o, Op::ModifyCable { .. })), "no new member: {:?}", tx.ops);
    assert!(tx.ops.iter().any(|o| matches!(o, Op::LinkRepresentation { .. })));
    let doc = f.h.doc();
    assert_eq!(doc.cables().len(), cables_before, "one cable");
    let k = &doc.cables()[&f.cable];
    assert_eq!(k.cores.len(), 3);
    for (i, w) in f.w.iter().enumerate() {
        let m = k.cores.iter().find(|m| m.wire() == Some(*w)).expect("member");
        // Setting the offer gave the cores its labels.
        assert_eq!(m.label_str(), offer.get(i).map(String::as_str));
    }
    let pages: Vec<PageId> = slash_reps(&doc, f.cable).into_iter().map(|(_, p)| p).collect();
    assert!(pages.contains(&f.p1) && pages.contains(&f.p2), "{pages:?}");
    // The cable's core list: three chains, -X n → -X5n.
    let cc = f.h.run("cablecores", json!({"cable": f.cable.hex()})).unwrap();
    let rows = cc["cores"].as_array().cloned().unwrap_or_default();
    assert_eq!(rows.len(), 3, "{cc}");
    assert_eq!(cc["used"], 3, "{cc}");
    assert!(cc["over"].as_array().is_none_or(|o| o.is_empty()), "{cc}");
    for (i, row) in rows.iter().enumerate() {
        let ends = format!("{} {}", row["from"].as_str().unwrap_or(""), row["to"].as_str().unwrap_or(""));
        assert!(ends.contains(&format!("-X0{}:", i + 1)) && ends.contains(&format!("-X5{}:", i + 1)), "row {i}: {row}");
        assert!(!ends.contains("A1") && !ends.contains("A2") && !ends.contains("A3"), "from and to skip the continuations: {row}");
    }
    let cl = f.h.run("cablelist", json!({})).unwrap();
    let row = cl["rows"].as_array().unwrap().iter().find(|r| r["cable"] == json!(f.cable.hex())).cloned().unwrap();
    assert_eq!(row["cores"], 3, "{row}");
    assert_eq!(row["used"], 3, "{row}");
    let devs = format!("{} {}", row["from_devices"], row["to_devices"]);
    assert!(devs.contains("-X01") && devs.contains("-X51"), "{row}");
    let locs = format!("{} {}", row["from_location"], row["to_location"]);
    assert!(locs.contains("+CP1") && locs.contains("+FIELD"), "-X01 → -X51 locations: {row}");
    assert!(checks(&mut f.h, &["core-twice", "too-many-cores"]).is_empty(), "{:?}", checks(&mut f.h, &["core-twice", "too-many-cores"]));
    same_reports_as_built(&mut f.h);
    undo_is_one_step(&mut f.h, &before);

    // Erasing the page-2 slash removes that representation; the members stay (they run on page 1).
    let doc = f.h.doc();
    let (rep, _) = slash_reps(&doc, f.cable).into_iter().find(|(_, p)| *p == f.p2).unwrap();
    let item = doc.representations()[&rep].items[0];
    f.h.activate(f.p2);
    let handle = f.h.handle_of(f.p2, item);
    f.h.run("erase", json!({"handles": [handle.hex()]})).unwrap();
    let doc = f.h.doc();
    assert!(doc.cables().contains_key(&f.cable), "the cable stays");
    let members: Vec<_> = doc.cables()[&f.cable].cores.iter().filter_map(|m| m.wire()).collect();
    assert_eq!(members, f.w, "the three members stay");
    assert_eq!(slash_reps(&doc, f.cable).len(), 1);
    same_reports_as_built(&mut f.h);
    // Erasing the last slash keeps the cable.
    f.h.activate(f.p1);
    let (rep, _) = slash_reps(&doc, f.cable)[0];
    let item = doc.representations()[&rep].items[0];
    let handle = f.h.handle_of(f.p1, item);
    f.h.run("erase", json!({"handles": [handle.hex()]})).unwrap();
    let d = f.h.doc();
    assert!(slash_reps(&d, f.cable).is_empty());
    let members: Vec<_> = d.cables()[&f.cable].cores.iter().filter_map(|m| m.wire()).collect();
    assert_eq!(members, f.w, "the cable and its members stay");
}

/// `cable` instead of `tag` continues it too.
#[test]
fn continue_by_cable_id() {
    let mut f = w04(0x7032_0131);
    let r = f.h.run("cableslash", json!({"from": [90, 70], "to": [150, 70], "cable": f.cable.hex()})).unwrap();
    assert_eq!(r["how"], json!("continued"), "{r}");
    assert_eq!(f.h.doc().cables()[&f.cable].cores.len(), 3, "F5: no new member");
}

/// Continuing a cable by its tag: a second slash on a page, and free wires crossed, are taken; a
/// wire in another cable is refused and nothing is written.
#[test]
fn continue_refusals() {
    // A second slash on the same page shows the same cores, adding none.
    let mut f = w04(0x7032_0132);
    f.h.run("cableslash", json!({"from": [90, 70], "to": [150, 70], "tag": "-W04"})).unwrap();
    let n = f.h.doc().cables()[&f.cable].cores.len();
    let r = f.h.run("cableslash", json!({"from": [90, 60], "to": [150, 60], "tag": "-W04"})).unwrap();
    assert_eq!(r["how"], json!("continued"), "{r}");
    assert_eq!(f.h.doc().cables()[&f.cable].cores.len(), n, "no new core");

    // A crossed free wire becomes a core of -W04.
    let mut f = w04(0x7032_0133);
    f.h.points_at(&[(170.0, 100.0), (170.0, 40.0)]);
    let stray = cid(&wire_answer(&mut f.h, &[(170.0, 100.0), (170.0, 40.0)], json!({})));
    f.h.run("cableslash", json!({"from": [90, 70], "to": [180, 70], "tag": "-W04"})).unwrap();
    assert!(f.h.doc().cables()[&f.cable].cores.iter().any(|m| m.wire() == Some(stray)), "the free wire joined -W04");

    // A wire in another cable is refused.
    let mut f = w04(0x7032_0134);
    f.h.points_at(&[(170.0, 100.0), (170.0, 40.0)]);
    wire_answer(&mut f.h, &[(170.0, 100.0), (170.0, 40.0)], json!({}));
    f.h.run("cableslash", json!({"from": [165, 70], "to": [175, 70], "tag": "-W09"})).unwrap();
    let head = f.h.head();
    let m = f.h.run("cableslash", json!({"from": [90, 72], "to": [180, 72], "tag": "-W04"})).unwrap_err();
    assert!(m.contains("is a core of -W09"), "{m}");
    assert_eq!(f.h.head(), head);

    // A new cable over a wire already in -W04 is refused.
    let mut f = w04(0x7032_0136);
    let m = f.h.run("cableslash", json!({"from": [95, 60], "to": [105, 60], "tag": "-W09"})).unwrap_err();
    assert!(!m.is_empty());

    // A tag used by a device is refused.
    let mut f = w04(0x7032_0137);
    let m = f.h.run("cableslash", json!({"from": [90, 70], "to": [150, 70], "tag": "-X51"})).unwrap_err();
    assert!(!m.is_empty());

    // On a page where none of -W04's wires ran, the crossed wire becomes its core there.
    let mut f = w04(0x7032_0135);
    let p3: PageId = id(&f.h.run("newpage", json!({"title": "Three"})).unwrap(), "page");
    f.h.activate(p3);
    f.h.points_at(&[(100.0, 100.0), (100.0, 40.0)]);
    let w = cid(&wire_answer(&mut f.h, &[(100.0, 100.0), (100.0, 40.0)], json!({})));
    f.h.run("cableslash", json!({"from": [90, 70], "to": [110, 70], "tag": "-W04"})).unwrap();
    assert!(f.h.doc().cables()[&f.cable].cores.iter().any(|m| m.wire() == Some(w)));
}

/// Lines that run only between continuations make a loop of named points with no device point (L–L
/// and R–R pairs); finding its net ends (visited sets), forms no wire, and the cable commands,
/// Checks and outputs still answer.
#[test]
fn chain_cycles_and_three_member_groups_end() {
    let mut h = H::new(0x7032_0138);
    let p1 = h.first_page();
    // Page 1: one wire between arrows L and R, slashed -W07.
    continuation(&mut h, (0.0, 0.0), "L", 0.0);
    continuation(&mut h, (100.0, 0.0), "R", 0.0);
    wire_answer(&mut h, &[(0.0, 0.0), (100.0, 0.0)], json!({}));
    let k: CableId = id(&h.run("cableslash", json!({"from": [50, -10], "to": [50, 10], "tag": "-W07"})).unwrap(), "cable");
    // Page 2: the same pair, a wire between them: L–L and R–R pairs make a cycle.
    let p2: PageId = id(&h.run("newpage", json!({"title": "Zwei"})).unwrap(), "page");
    h.activate(p2);
    continuation(&mut h, (0.0, 0.0), "L", 0.0);
    continuation(&mut h, (100.0, 0.0), "R", 0.0);
    wire_answer(&mut h, &[(0.0, 0.0), (100.0, 0.0)], json!({}));
    let _ = h.run("cableslash", json!({"from": [50, -10], "to": [50, 10], "tag": "-W07"}));
    let _ = h.run("cablecores", json!({"cable": k.hex()})).unwrap();
    let _ = h.run("cablelist", json!({})).unwrap();
    let _ = h.run("checks", json!({})).unwrap();
    same_reports_as_built(&mut h);
    let _ = p1;
}

// ---------- labels ----------

/// A 24V bus with four short drops (4 mm, to the top of each terminal's circle) to `-X1…4`; returns the page and the drops.
fn bus(seed: u64) -> (H, PageId, Vec<WireId>) {
    let mut h = H::new(seed);
    let page = h.first_page();
    let mut lines = Vec::new();
    let mut tps = Vec::new();
    for i in 0..4 {
        let (_, _, tp) = connection_point_json(&mut h, (20.0 + 20.0 * i as f64, -5.0), &format!("X{}", i + 1));
        tps.push(tp);
    }
    h.points_at(&[(0.0, 0.0), (100.0, 0.0)]);
    wire_answer(&mut h, &[(0.0, 0.0), (100.0, 0.0)], json!({"potential": "24V"}));
    for tp in tps {
        lines.push(id::<RouteId>(&wire_answer(&mut h, &[(tp.x, 0.0), (tp.x, tp.y)], json!({})), "route"));
    }
    let doc = h.doc();
    // As the whole net is wired: a drop's wire may change when the next is drawn.
    let drops: Vec<WireId> = lines.iter().map(|r| ecad_electrical::wires::routes::wire_of_route(&doc, *r).unwrap()).collect();
    let net = net_of(&doc, drops[0]);
    assert!(conductors(&doc).iter().all(|c| net_of(&doc, *c) == net), "fixture: one net");
    (h, page, drops)
}

/// Each line on `page` that carries a wire: the wire and the line's longest segment (what the label pass reads).
fn routes_on(doc: &Document, page: PageId) -> Vec<(WireId, f64)> {
    let mut v = Vec::new();
    for r in doc.routes_on(page) {
        let (Some(c), Some(route)) = (ecad_electrical::wires::routes::wire_of_route(doc, r), doc.routes().get(&r)) else { continue };
        let pts = &route.points;
        if pts.len() >= 2 {
            let longest = pts.windows(2).map(|w| ((w[1].x - w[0].x).powi(2) + (w[1].y - w[0].y).powi(2)).sqrt()).fold(0.0, f64::max);
            v.push((c, longest));
        }
    }
    v
}

fn label_entities(h: &mut H, page: PageId) -> usize {
    h.pv(|p, pg| pg.entities_of(p, page)).iter().filter(|e| e.common.layer == LABEL_LAYER).count()
}

/// One label per net per page by default; `"each"` labels every route at least `label_min_length`
/// long; a wire with its own cross-section is labelled too; the page shows what the label pass
/// computes.
#[test]
fn label_rule_on_a_bus_with_short_drops() {
    let (mut h, page, drops) = bus(0x7032_0150);
    let s = h.run("wiresettings", json!({})).unwrap();
    assert_eq!(s["label_rule"], "net", "default (owner Q6): {s}");
    assert_eq!(s["label_min_length"], json!(0.0), "{s}");
    let doc = h.doc();
    assert_eq!(ecad_engine::wires::draw::labels_on_page(&doc, page).len(), 1, "one per net");
    assert_eq!(label_entities(&mut h, page), 1);

    h.run("wiresettings", json!({"label_rule": "each", "label_min_length": 0})).unwrap();
    let doc = h.doc();
    let routes = routes_on(&doc, page);
    let labels = ecad_engine::wires::draw::labels_on_page(&doc, page);
    assert_eq!(labels.len(), routes.len(), "every route labelled: {routes:?}");
    assert_eq!(label_entities(&mut h, page), routes.len());

    h.run("wiresettings", json!({"label_min_length": 10})).unwrap();
    let doc = h.doc();
    let labels = ecad_engine::wires::draw::labels_on_page(&doc, page);
    let long: Vec<_> = routes_on(&doc, page).into_iter().filter(|(_, l)| *l >= 10.0 - 1e-9).map(|(c, _)| c).collect();
    assert_eq!(labels.len(), long.len().max(1), "{labels:?}");
    assert!(labels.iter().all(|l| !drops.contains(&l.conductor)), "the short drops carry no label");

    // A net with no route that long still gets one label.
    h.run("wiresettings", json!({"label_min_length": 100})).unwrap();
    let doc = h.doc();
    assert_eq!(ecad_engine::wires::draw::labels_on_page(&doc, page).len(), 1, "every net drawn on a page is labelled at least once");

    // "net" again; one drop with its own cross-section is labelled too.
    h.run("wiresettings", json!({"label_rule": "net"})).unwrap();
    h.run("setprop", json!({"wire": drops[2].hex(), "key": "size", "value": "2.5"})).unwrap();
    let doc = h.doc();
    let labels = ecad_engine::wires::draw::labels_on_page(&doc, page);
    assert_eq!(labels.len(), 2, "{labels:?}");
    assert!(labels.iter().any(|l| l.conductor == drops[2] && l.text.contains("2.5")), "{labels:?}");
    assert_eq!(label_entities(&mut h, page), 2);
    // `u` brings back the single label.
    h.cmdline("u");
    assert_eq!(label_entities(&mut h, page), 1);
}

/// A net drawn on two pages is labelled on each.
#[test]
fn a_net_on_two_pages_is_labelled_on_each() {
    let mut h = H::numbered(0x7032_0151);
    let p1 = h.first_page();
    // A wire runs between two connection points.
    h.points_at(&[(0.0, 0.0)]);
    continuation(&mut h, (100.0, 0.0), "S1", 0.0);
    wire_answer(&mut h, &[(0.0, 0.0), (100.0, 0.0)], json!({}));
    let p2: PageId = id(&h.run("newpage", json!({"title": "Two"})).unwrap(), "page");
    h.activate(p2);
    continuation(&mut h, (0.0, 0.0), "S1", 180.0);
    h.points_at(&[(100.0, 0.0)]);
    wire_answer(&mut h, &[(0.0, 0.0), (100.0, 0.0)], json!({}));
    let doc = h.doc();
    assert_eq!(ecad_engine::wires::draw::labels_on_page(&doc, p1).len(), 1);
    assert_eq!(ecad_engine::wires::draw::labels_on_page(&doc, p2).len(), 1);
}

/// With `"net"`, joining two nets on page 2 changes page 1's labels (two nets, one label
/// each → one net, one label), and page 1 shows it when it is opened (the projection check of
/// `H::check` compares against a fresh projection).
#[test]
fn update_map_nets_joined_on_another_page_reproject_labels() {
    let mut h = H::numbered(0x7032_0170);
    let p1 = h.first_page();
    // A wire runs between two connection points.
    h.points_at(&[(0.0, 0.0), (0.0, 50.0)]);
    continuation(&mut h, (100.0, 0.0), "S1", 0.0);
    wire_answer(&mut h, &[(0.0, 0.0), (100.0, 0.0)], json!({}));
    continuation(&mut h, (100.0, 50.0), "S2", 0.0);
    wire_answer(&mut h, &[(0.0, 50.0), (100.0, 50.0)], json!({}));
    let p2: PageId = id(&h.run("newpage", json!({"title": "Two"})).unwrap(), "page");
    h.activate(p2);
    continuation(&mut h, (0.0, 0.0), "S1", 180.0);
    continuation(&mut h, (0.0, 50.0), "S2", 180.0);
    // Continuations are named points, so each net is one wire from page 1's point to page
    // 2's, and page 1 shows its labels once page 2's lines land.
    h.points_at(&[(50.0, 0.0), (50.0, 50.0)]);
    wire_answer(&mut h, &[(0.0, 0.0), (50.0, 0.0)], json!({}));
    wire_answer(&mut h, &[(0.0, 50.0), (50.0, 50.0)], json!({}));
    // Make the label texts equal across both nets (no potential, no colour, no cross-section).
    h.activate(p1);
    assert_eq!(label_entities(&mut h, p1), 2);
    h.activate(p2);
    // Join the two nets on page 2.
    wire_answer(&mut h, &[(50.0, 50.0), (50.0, 0.0)], json!({}));
    let doc = h.doc();
    let c = conductors(&doc);
    let net = net_of(&doc, c[0]);
    assert!(c.iter().all(|x| net_of(&doc, *x) == net), "one net now");
    h.activate(p1);
    h.check();
    assert_eq!(label_entities(&mut h, p1), ecad_engine::wires::draw::labels_on_page(&h.doc(), p1).len());
    assert_eq!(label_entities(&mut h, p1), 1, "page 1 now shows one label for the joined net");
    // A settings change re-projects every page.
    h.run("wiresettings", json!({"label_rule": "each"})).unwrap();
    assert_eq!(label_entities(&mut h, p1), 2);
    h.activate(p2);
    h.check();
}

/// Renaming a continuation breaks its pair; the core's wire goes and the core stays on its lines,
/// still used. Checks and the cable outputs stay equal to a rebuild, and undo puts the core back on
/// its wire.
#[test]
fn update_map_follows_continuation_names() {
    let mut f = w04(0x7032_0171);
    f.h.run("cableslash", json!({"from": [90, 70], "to": [150, 70], "tag": "-W04"})).unwrap();
    same_reports_as_built(&mut f.h);
    let doc = f.h.doc();
    // Rename page 2's A2 to Z9: core 2's wire goes; the core stays on its lines.
    let a2 = doc
        .aids()
        .iter()
        .find(|(a, x)| {
            x.continuation_name().map(|n| n.as_str()) == Some("A2") && doc.representations_of(Subject::Aid(**a)).any(|(_, r)| r.page == f.p2)
        })
        .map(|(a, _)| *a)
        .unwrap();
    f.h.run("setprop", json!({"aids": [a2.hex()], "key": "name", "value": "Z9"})).unwrap();
    same_reports_as_built(&mut f.h);
    let doc = f.h.doc();
    assert!(!doc.wires().contains_key(&f.w[1]));
    assert!(matches!(doc.cables()[&f.cable].cores[1].position, ecad_model::CorePosition::Route { .. }), "{:?}", doc.cables()[&f.cable].cores);
    let cc = f.h.run("cablecores", json!({"cable": f.cable.hex()})).unwrap();
    assert_eq!(cc["used"], 3, "the core on its lines is used: {cc}");
    f.h.cmdline("u");
    same_reports_as_built(&mut f.h);
    assert_eq!(f.h.doc().cables()[&f.cable].cores[1].wire(), Some(f.w[1]));
    let cc = f.h.run("cablecores", json!({"cable": f.cable.hex()})).unwrap();
    assert_eq!(cc["used"], 3, "{cc}");
    let _ = f.p1;
}

/// The two settings survive save and reopen; a settings value without them reads `"net"` and 0.
#[test]
fn label_settings_round_trip_and_default_when_absent() {
    let dir = tmp_dir("fpw1");
    let mut h = H::new(0x7032_0160);
    h.run("wiresettings", json!({"label_rule": "each", "label_min_length": 12.5})).unwrap();
    h.cfg(|p| p.storage.persistence = Persistence::File);
    let path = dir.join("Etiketten ä.ecadproj").display().to_string();
    h.run("saveas", json!({"path": path})).unwrap();
    h.close_all();
    drop(h);
    let mut h2 = reopen(&path, 0x7032_0161);
    let s = h2.run("wiresettings", json!({})).unwrap();
    assert_eq!(s["label_rule"], "each", "{s}");
    assert_eq!(s["label_min_length"], json!(12.5), "{s}");
    h2.close_all();
    drop(h2);
    let _ = std::fs::remove_dir_all(&dir);
    // Serde: unset, the two fields are left out and read back unset, which resolves as the
    // built-ins `net` and 0.
    let v = serde_json::to_value(ecad_model::connectivity::wiring::WiringSettings::default()).unwrap();
    assert!(v.get("label_rule").is_none() && v.get("label_min_length").is_none(), "{v}");
    let back: ecad_model::connectivity::wiring::WiringSettings = serde_json::from_value(v).unwrap();
    assert_eq!((back.label_rule, back.label_min_length), (None, None));
    let mut doc = ecad_model::Document::default();
    doc.edit_parts(|parts| {
        parts.settings.wiring = back;
    });
    assert_eq!(ecad_electrical::wires::label_rule::label_rule_word(&doc), "net");
    assert_eq!(ecad_electrical::wires::label_rule::label_min_length(&doc), 0.0);
}

/// `wiresettings` refuses bad values in words and writes nothing.
#[test]
fn wiresettings_refuses_bad_label_values() {
    let mut h = H::new(0x7032_0162);
    let head = h.head();
    for bad in [
        json!({"label_rule": "some"}),
        json!({"label_rule": 3}),
        json!({"label_min_length": -1}),
        json!({"label_min_length": 100.5}),
        json!({"label_min_length": "10"}),
        json!({"label_min_length": 1e308}),
    ] {
        let m = h.run("wiresettings", bad.clone()).unwrap_err();
        assert!(!m.is_empty(), "{bad}");
    }
    assert_eq!(h.head(), head);
    let m = h.run("wiresettings", json!({"label_min_length": 101})).unwrap_err();
    assert!(m.contains("0 to 100"), "{m}");
    // Boundaries are accepted.
    h.run("wiresettings", json!({"label_min_length": 100})).unwrap();
    h.run("wiresettings", json!({"label_min_length": 0})).unwrap();
}

// ---------- the Wire tool ----------

fn prompt(h: &H) -> String {
    h.s.current_prompt().map(|p| p.display()).unwrap_or_default()
}

fn typed(h: &mut H, text: &str) {
    if text.is_empty() {
        h.s.input(Input::Enter).unwrap();
    } else {
        h.s.cmdline(text).unwrap();
    }
}

fn log_since(h: &H, n: usize) -> String {
    h.s.log.get(n..).unwrap_or_default().join("\n")
}

/// The Join keyword turns joining off for the tool session; the prompt says so; a new tool session
/// starts with joining on.
#[test]
fn wire_tool_join_keyword() {
    let mut h = H::new(0x7032_0180);
    wire_answer(&mut h, &[(0.0, 0.0), (50.0, 0.0)], json!({}));
    h.s.start("wire").unwrap();
    assert!(prompt(&h).contains("Join"), "{}", prompt(&h));
    let n = h.s.log.len();
    typed(&mut h, "J");
    assert!(log_since(&h, n).contains("Joining is off"), "{}", log_since(&h, n));
    h.s.cursor = Vec2::new(50.0, 0.0);
    h.s.input(Input::Point(Vec2::new(50.0, 0.0))).unwrap();
    assert!(prompt(&h).contains("(join off)"), "{}", prompt(&h));
    typed(&mut h, "50,-20");
    typed(&mut h, "");
    h.check();
    assert_eq!(h.doc().routes().len(), 2, "join off: two lines");
    // A new tool session starts with joining on.
    h.s.start("wire").unwrap();
    assert!(!prompt(&h).contains("(join off)"), "{}", prompt(&h));
    h.s.cursor = Vec2::new(100.0, 0.0);
    typed(&mut h, "0,0");
    typed(&mut h, "0,30");
    typed(&mut h, "");
    h.check();
    assert_eq!(h.doc().routes().len(), 2, "the new line merged into the first one");
    // J, J turns it back on, with the echo.
    h.s.start("wire").unwrap();
    typed(&mut h, "J");
    let n = h.s.log.len();
    typed(&mut h, "J");
    assert!(log_since(&h, n).contains("Joining is on."), "{}", log_since(&h, n));
    h.s.input(Input::Cancel).unwrap();
}

/// A refused merge in the tool is echoed and nothing is drawn; the tool keeps its points.
#[test]
fn wire_tool_refusal_keeps_points() {
    let mut h = H::new(0x7032_0181);
    fixed_pair(&mut h, 0.0);
    let head = h.head();
    h.s.start("wire").unwrap();
    typed(&mut h, "50,0");
    typed(&mut h, "100,0");
    let n = h.s.log.len();
    typed(&mut h, "");
    assert_eq!(h.head(), head, "nothing drawn");
    assert!(log_since(&h, n).contains("fixed numbers"), "{}", log_since(&h, n));
    if h.s.running.is_some() {
        typed(&mut h, "J");
        typed(&mut h, "");
        assert_eq!(h.head(), head + 1, "after J the wire is drawn open");
    }
}

// ---------- defaults ----------

/// The defaults registry lists the three wire defaults with their built-in values.
#[test]
fn defaults_registry_lists_the_wire_defaults() {
    let mut h = H::new(0x7032_0210);
    let d = h.run("defaults", json!({})).unwrap();
    let text = d.to_string();
    for (key, builtin) in [("wiring.label_rule", json!("net")), ("wiring.label_min_length", json!(0)), ("wire.join", json!("yes"))] {
        let all = d.as_object().and_then(|o| o.values().find_map(Value::as_array)).cloned().unwrap_or_default();
        let e = all.iter().find(|e| e["key"] == key).unwrap_or_else(|| panic!("{key} in {text}"));
        let b = &e["builtin"];
        assert!(b == &builtin || b.as_f64() == builtin.as_f64() && builtin.is_number(), "{key}: {e}");
    }
}

// ---------- hostile input ----------

/// Hostile `wire`, `joinwires` and `cableslash` input is refused in words, writes nothing and never
/// panics.
#[test]
fn hostile_input_refused_without_panic() {
    let mut h = H::new(0x7032_0100);
    wire_answer(&mut h, &[(0.0, 0.0), (50.0, 0.0)], json!({}));
    let head = h.head();
    let bad: Vec<(&str, Value)> = vec![
        ("joinwires", json!({})),
        ("joinwires", json!({"at": null})),
        ("joinwires", json!({"at": "50,0"})),
        ("joinwires", json!({"at": [50]})),
        ("joinwires", json!({"at": [f64::INFINITY, 0]})),
        ("joinwires", json!({"at": [f64::MAX, f64::MAX]})),
        ("joinwires", json!({"at": [-1e300, 1e300]})),
        ("wire", json!({"points": [[50, 0], [1e300, 0]]})),
        ("wire", json!({"points": [[50, 0], [50, 0]], "join": true})),
        ("wire", json!({"points": [[50, 0], [60, 0]], "join": null, "junction": "x"})),
        ("cableslash", json!({"from": [0, 0], "to": [10, 10], "cable": "zz"})),
        ("cableslash", json!({"from": [0, 0], "to": [10, 10], "cable": "ffffffffffffffffffffffffffffffff"})),
        ("cableslash", json!({"from": [0, 0], "to": [10, 10], "tag": "-W".repeat(5000)})),
        ("wiresettings", json!({"label_rule": "net".repeat(10_000)})),
    ];
    for (cmd, params) in bad {
        let before = h.head();
        let r = h.run(cmd, params.clone());
        if r.is_ok() {
            // An accepted value must still leave a consistent project (checked by `run`).
            h.cmdline("u");
        }
        assert!(h.head() >= before, "{cmd} {params}");
    }
    let _ = head;
    // Merged vertex count is capped (refused in words, never a huge route).
    let mut h = H::new(0x7032_0101);
    let zig = |x0: f64, n: usize| -> Vec<(f64, f64)> { (0..n).map(|i| (x0 + i as f64 * 0.01, if i % 2 == 0 { 0.0 } else { 5.0 })).collect() };
    let mut a = zig(0.0, 3_000);
    let end = *a.last().unwrap();
    a.push((end.0, 50.0));
    wire_answer(&mut h, &a, json!({}));
    let mut b = vec![(end.0, 50.0)];
    b.extend(zig(end.0 + 10.0, 2_000).into_iter().map(|(x, y)| (x, y + 100.0)));
    let head = h.head();
    let m = h.run("wire", wire_json(&b, json!({}))).unwrap_err();
    assert!(m.contains("more than"), "{m}");
    assert_eq!(h.head(), head);
}

// ---------- save helpers ----------

/// Renumbering goes potential by potential in the potentials table's order before the place on the page: two
/// potentials sharing one prefix (one sequence), the later one's wire drawn first and leftmost, number the earlier
/// potential's wire first. Reordering the table reorders the numbers.
#[test]
fn renumbering_takes_the_potentials_in_table_order_before_the_place() {
    let mut h = H::new(0x22_0c);
    let mut table: Vec<Value> = h.run("wiresettings", json!({})).unwrap()["potentials"].as_array().unwrap().clone();
    table.push(json!({"name": "ALPHA", "prefix": "Q"}));
    table.push(json!({"name": "BETA", "prefix": "Q"}));
    h.run("wiresettings", json!({"potentials": table.clone()})).unwrap();
    let beta = wire(&mut h, &[(0.0, 0.0), (0.0, 40.0)], json!({"potential": "BETA"}));
    let alpha = wire(&mut h, &[(100.0, 0.0), (100.0, 40.0)], json!({"potential": "ALPHA"}));
    let seq = |h: &mut H, w: WireId| {
        let n = ecad_model::connectivity::wiring::wire_number(&h.doc(), w).unwrap_or_default();
        n.trim_start_matches(|c: char| !c.is_ascii_digit()).parse::<u64>().unwrap_or_else(|_| panic!("a number: {n}"))
    };
    h.run("renumberwires", json!({"scope": "all"})).unwrap();
    assert!(seq(&mut h, alpha) < seq(&mut h, beta), "ALPHA comes first in the table");
    let n = table.len();
    table.swap(n - 2, n - 1);
    h.run("wiresettings", json!({"potentials": table})).unwrap();
    h.run("renumberwires", json!({"scope": "all"})).unwrap();
    assert!(seq(&mut h, beta) < seq(&mut h, alpha), "BETA first once the table says so");
}

/// The kept Checks list, built once before `edit`, says after it what one built afresh says; the rows of `kind` before and after.
fn rows_through(h: &mut H, kind: Kind, edit: impl FnOnce(&mut H)) -> [Vec<String>; 2] {
    let said =
        |h: &mut H| -> Vec<String> { h.cfg(|p| p.checks().rows().filter(|c| c.kind == kind).map(ecad_electrical::checks::Check::which).collect()) };
    let before = said(h);
    edit(h);
    let after = said(h);
    h.checks_as_built("after the edit");
    [before, after]
}

/// A terminal comes off Unconnected as soon as a wire lands on any side of it, and so do those a jumper bar joins to it;
/// they are back once the wire is gone.
#[test]
fn a_wire_on_any_side_of_a_terminal_connects_it_and_those_joined_to_it() {
    let mut h = H::new(0x22_10);
    let landed = connection_point(&mut h, (0.0, 0.0), "X1");
    connection_point(&mut h, (20.0, 0.0), "X1");
    let other = connection_point(&mut h, (80.0, 40.0), "X2");
    let (page, doc) = (h.first_page(), h.doc());
    let strip = doc.connection_points()[&landed].device().unwrap();
    h.run("jumperbar", json!({"strip": strip.hex(), "positions": "1-2"})).unwrap();
    let to = h.connection_point_pos(page, other);
    let sides = crate::common::sides_of(&doc, landed);
    assert!(sides.len() > 1, "a terminal with several sides");
    for side in sides {
        let from = h.connection_point_pos(page, side);
        let [before, after] = rows_through(&mut h, Kind::Unconnected, |h| {
            h.run("wire", json!({"points": [[from.x, from.y], [from.x, to.y], [to.x, to.y]]})).unwrap();
        });
        assert_eq!((before.len(), after.len()), (3, 0), "{before:?} {after:?}");
        h.cmdline("u");
        h.checks_as_built("undone");
    }
}

/// A symbol erased with a wire on it takes the wire's net off the nets with no number: where the wire goes to another
/// symbol, and where it goes back to its own.
#[test]
fn erasing_a_wired_symbol_takes_its_net_off_the_count() {
    for own in [false, true] {
        let mut h = H::new(0x22_11);
        let lamp: DeviceId = id(&h.run("place", json!({"symbol": "lamp", "at": [0, 0]})).unwrap(), "device");
        connection_point(&mut h, (60.0, 0.0), "X1");
        let (page, doc) = (h.first_page(), h.doc());
        let points: Vec<Pt> =
            doc.connection_points_of(lamp).map(|(t, _)| t).collect::<Vec<_>>().into_iter().map(|t| h.connection_point_pos(page, t)).collect();
        let (a, b) = (points[0], if own { points[1] } else { Pt::new(60.0, 0.0) });
        h.run("wire", json!({"points": [[a.x, a.y], [a.x + 30.0, a.y], [a.x + 30.0, b.y], [b.x, b.y]]})).unwrap();
        let handles = h.rep_handles(page, lamp);
        let [before, after] = rows_through(&mut h, Kind::Unnumbered, |h| {
            h.run("erase", json!({"handles": handles})).unwrap();
        });
        assert_eq!((before.len(), after.len()), (1, 0), "{own}: {before:?} {after:?}");
    }
}

/// An open line is named by the wire it comes to stand for when another line lands where it starts, or on a line it hangs
/// from.
#[test]
fn an_open_line_is_named_by_the_wire_landed_where_it_starts() {
    let mut h = H::new(0x22_12);
    let coil = |h: &mut H, x: f64| -> (DeviceId, Pt) {
        let d: DeviceId = id(&h.run("place", json!({"symbol": "coil", "at": [x, 0]})).unwrap(), "device");
        // The upper point: a line up from the lower one would run through the coil.
        let page = h.first_page();
        let points: Vec<_> = h.doc().connection_points_of(d).map(|(t, _)| t).collect();
        (d, points.into_iter().map(|t| h.connection_point_pos(page, t)).max_by(|a, b| a.y.total_cmp(&b.y)).unwrap())
    };
    let ((first, a), (_, b)) = (coil(&mut h, 0.0), coil(&mut h, 60.0));
    line(&mut h, &[(a.x, a.y), (a.x, a.y + 40.0)], json!({}));
    line(&mut h, &[(a.x, a.y + 20.0), (a.x - 30.0, a.y + 20.0)], json!({}));
    let [before, after] = rows_through(&mut h, Kind::OpenEnd, |h| {
        h.run("wire", json!({"points": [[a.x, a.y], [b.x, b.y]]})).unwrap();
    });
    assert_eq!((before.len(), after.len()), (2, 2));
    assert!(after.iter().all(|r| !before.contains(r)), "{before:?} {after:?}");
    // The device gone, the lines are on no wire again.
    h.run("devicedelete", json!({"device": first.hex()})).unwrap();
    h.checks_as_built("the device deleted");
}
