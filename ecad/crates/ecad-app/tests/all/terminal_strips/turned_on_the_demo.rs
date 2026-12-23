//! Terminals placed on wires that run across the page, on the demo: each lies along its wire however it got there, the
//! wire runs straight through both clamps, and no number, earth mark, rating or tag is on a wire.

use super::strip_tags_on_the_demo::{Box2, demo_page, faults, lines, overlap, terminals, texts, wires};
use crate::canvas::mouse::doc;
use cadcraft_engine::Input;
use cadcraft_engine::geom::Vec2;
use ecad_app::shell::app::App;
use ecad_electrical::terminal_strips::terminal_blocks::{TYPE_WORDS, level_of, position_label};
use ecad_model::{DeviceId, Document, PageId, Primitive, Pt, RouteEnd, Subject};
use egui_kittest::Harness;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

type H = Harness<'static, App>;

/// The heights of the wires, and the x the terminals are placed at.
const ROWS: [i32; 3] = [200, 170, 140];
const X: i32 = 150;

fn across(h: &mut H) {
    wires(h, &ROWS.map(|y| [90, y, 210, y]));
}

/// The two parts of the wire at `y` the terminal split, left then right: each part's points and the terminal point it
/// lands on.
fn halves(d: &Document, page: PageId, s: DeviceId, y: i32) -> [(Vec<Pt>, ecad_model::ConnectionPointId); 2] {
    let mut out: Vec<(Vec<Pt>, ecad_model::ConnectionPointId)> = Vec::new();
    for r in d.routes_on(page) {
        let route = &d.routes()[&r];
        let far =
            if (route.points[0].x - f64::from(X)).abs() > (route.points.last().unwrap().x - f64::from(X)).abs() { 0 } else { route.points.len() - 1 };
        let on = route.ends.iter().find_map(|e| match e {
            RouteEnd::Point(t) if d.connection_points()[t].device() == Some(s) => Some(*t),
            _ => None,
        });
        if let Some(t) = on
            && (route.points[far].y - f64::from(y)).abs() < 1e-6
        {
            out.push((route.points.clone(), t));
        }
    }
    out.sort_by(|a, b| a.0[0].x.min(a.0.last().unwrap().x).total_cmp(&b.0[0].x.min(b.0.last().unwrap().x)));
    out.try_into().unwrap_or_else(|o| panic!("the wire at {y} is two parts, both on the terminal: {o:?}"))
}

/// The wires at `ys` run straight through strip `s`: clamp 1 on the left, clamp 2 on the right, and nothing written on
/// a wire.
fn straight_and_clear(h: &mut H, page: PageId, s: DeviceId, ys: &[i32], what: &str) {
    let d = doc(h);
    let at: BTreeMap<_, Pt> = ecad_model::connectivity::derive::connection_point_positions(&d, page).into_iter().map(|(t, _, p)| (t, p)).collect();
    for y in ys {
        let [left, right] = halves(&d, page, s, *y);
        for (points, t) in [&left, &right] {
            assert!(points.iter().all(|p| (p.y - f64::from(*y)).abs() < 1e-6), "{what}: the wire at {y} is bent: {points:?}");
            assert!(points.iter().any(|p| p.near(at[t], 1e-6)), "{what}: the wire at {y} stops short of its clamp: {points:?}, {:?}", at[t]);
        }
        assert!(at[&left.1].x < at[&right.1].x, "{what}: one clamp each side");
        assert_eq!(position_label(&d, left.1), position_label(&d, right.1), "{what}");
        assert_eq!([left.1, right.1].map(|t| level_of(&d, t).1.max(1)), [1, 2], "{what}: clamp 1 on the left, clamp 2 on the right");
    }
    let (tags, others) = texts(&d, page);
    assert!(!tags.is_empty() && others.len() >= ys.len(), "{what}: the tag and the numbers are shown");
    let drawn = lines(&d, page);
    for (value, at) in &others {
        assert!(drawn.iter().all(|l| !crosses(l, at)), "{what}: {value} at {at:?} has a line through it");
    }
    let wires: Vec<Box2> = d.routes_on(page).flat_map(|r| d.routes()[&r].points.windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>()).collect();
    for l in marks(&d, page, s) {
        assert!(!wires.iter().any(|w| touch(w, &l)), "{what}: an earth mark is on a wire: {l:?}");
    }
    assert_eq!(faults(&d, page), Vec::<String>::new(), "{what}");
}

fn crosses(l: &Box2, b: &Box2) -> bool {
    let line = (Pt::new(l.0.x.min(l.1.x), l.0.y.min(l.1.y) - 1e-6), Pt::new(l.0.x.max(l.1.x), l.0.y.max(l.1.y) + 1e-6));
    overlap(&(Pt::new(line.0.x - 1e-6, line.0.y), Pt::new(line.1.x + 1e-6, line.1.y)), b)
}

/// Whether two flat or upright lines meet.
fn touch(a: &Box2, b: &Box2) -> bool {
    a.0.x.min(a.1.x) <= b.0.x.max(b.1.x)
        && b.0.x.min(b.1.x) <= a.0.x.max(a.1.x)
        && a.0.y.min(a.1.y) <= b.0.y.max(b.1.y)
        && b.0.y.min(b.1.y) <= a.0.y.max(a.1.y)
}

/// The bars of the earth marks of strip `s`'s PE terminals.
fn marks(d: &Document, page: PageId, s: DeviceId) -> Vec<Box2> {
    let mut out = Vec::new();
    for (_, r) in d.representations_on(page).filter(|(_, r)| r.subject == Subject::Device(s)) {
        for i in &r.items {
            if let ecad_model::ItemKind::Symbol(x) = &d.items()[i].kind {
                let def = &d.definitions()[&x.definition];
                if ecad_electrical::symbols::catalogue::of_definition(def)
                    .is_some_and(|s| s.key == ecad_electrical::symbols::StarterKey::TerminalBlockPe)
                {
                    out.extend(def.graphics.iter().filter_map(|g| match g {
                        Primitive::Line { a, b } => Some((x.placement.apply(*a), x.placement.apply(*b))),
                        _ => None,
                    }));
                }
            }
        }
    }
    out
}

fn place(h: &mut H, v: Value) -> DeviceId {
    let r = h.state_mut().cad.run("place", v.clone()).unwrap_or_else(|e| panic!("place {v}: {e}"));
    h.run_steps(2);
    serde_json::from_value(r["device"].clone()).unwrap()
}

#[test]
fn a_line_across_several_wires_places_every_type_along_them() {
    let mut types: Vec<Value> = TYPE_WORDS.iter().map(|t| json!({ "type": t })).collect();
    // A whole multi-level terminal has its clamps left and right, so it lies along these wires as it is drawn.
    types.extend(["x2", "x3B", "LNPE", "SEN2"].map(|t| json!({"type": t, "level": "All"})));
    types.push(json!({"type": "LNPE", "level": "PE"}));
    for ty in types {
        let (_tmp, mut h, page) = demo_page();
        across(&mut h);
        let s = terminals(&mut h, [X, 210], [X, 130], ty.clone());
        straight_and_clear(&mut h, page, s, &ROWS, &ty.to_string());
    }
}

#[test]
fn one_terminal_on_a_wire_lies_along_it_new_or_added_to_a_strip() {
    use ecad_electrical::symbols::StarterKey as K;
    for key in [K::TerminalBlock, K::TerminalBlockPe, K::TerminalBlockFuse, K::TerminalBlockDisconnect, K::TerminalBlock2L1] {
        let symbol = ecad_model::Word::word(key);
        let (_tmp, mut h, page) = demo_page();
        across(&mut h);
        let s = place(&mut h, json!({"symbol": symbol, "at": [X, ROWS[0]]}));
        assert_eq!(place(&mut h, json!({"symbol": symbol, "at": [X, ROWS[1]], "device": s.hex()})), s);
        straight_and_clear(&mut h, page, s, &ROWS[..2], symbol);
        // And added by a line across to the strip that is there.
        terminals(&mut h, [X, ROWS[2] + 5], [X, ROWS[2] - 5], json!({"strip": s.hex()}));
        straight_and_clear(&mut h, page, s, &ROWS, symbol);
    }
}

#[test]
fn the_place_tool_shows_and_places_the_terminal_along_the_wire() {
    let (_tmp, mut h, page) = demo_page();
    across(&mut h);
    let before: BTreeSet<DeviceId> = doc(&mut h).devices().keys().copied().collect();
    let s = &mut h.state_mut().cad.session;
    s.start("place").unwrap();
    s.input(Input::Text("terminal_block_fuse".into())).unwrap();
    let size = |s: &cadcraft_engine::Session, y: f64| {
        let ps: Vec<(f64, f64)> = s
            .preview(Vec2::new(f64::from(X), y))
            .iter()
            .filter_map(|e| match &e.kind {
                cadcraft_engine::doc::EntityKind::Line(l) => Some([(l.a.x, l.a.y), (l.b.x, l.b.y)]),
                _ => None,
            })
            .flatten()
            .collect();
        let span = |v: Vec<f64>| v.iter().copied().fold(f64::MIN, f64::max) - v.iter().copied().fold(f64::MAX, f64::min);
        (span(ps.iter().map(|p| p.0).collect()), span(ps.iter().map(|p| p.1).collect()))
    };
    let (on, off) = (size(s, f64::from(ROWS[0])), size(s, f64::from(ROWS[0]) + 15.0));
    assert!(on.0 > on.1, "over a wire across, the symbol at the cursor lies along it: {on:?}");
    assert!(off.0 < off.1, "over empty paper it stands up: {off:?}");
    s.input(Input::Point(Vec2::new(f64::from(X), f64::from(ROWS[0])))).unwrap();
    s.cancel();
    h.run_steps(2);
    let new: Vec<DeviceId> = doc(&mut h).devices().keys().copied().filter(|c| !before.contains(c)).collect();
    straight_and_clear(&mut h, page, new[0], &ROWS[..1], "the tool");
}

#[test]
fn jumper_bars_and_ratings_read_right_on_terminals_the_wire_turned() {
    for (ty, bars) in [("Feedthrough", vec!["1-2"]), ("PE", vec!["1-3"]), ("FUSE", vec!["1-2", "2.1/2-3.1/2"]), ("Feedthrough", vec!["1, 3"])] {
        let (_tmp, mut h, page) = demo_page();
        across(&mut h);
        let s = terminals(&mut h, [X, 210], [X, 130], json!({"type": ty}));
        for b in &bars {
            h.state_mut().cad.run("jumper", json!({"strip": s.hex(), "positions": b})).unwrap();
        }
        if ty == "FUSE" {
            for n in 1..=3 {
                h.state_mut().cad.run("setprop", json!({"device": s.hex(), "key": format!("rating.{n}"), "value": "6.3A"})).unwrap();
            }
        }
        h.run_steps(2);
        let parts = ecad_electrical::terminal_strips::jumper_bars::parts_on_page(&doc(&mut h), page);
        assert!(
            !parts.is_empty() && parts.iter().filter(|p| p.dot.is_none()).all(|p| p.a.x == p.b.x),
            "{ty} {bars:?}: a bar along a wire is not seen: {parts:?}"
        );
        straight_and_clear(&mut h, page, s, &ROWS, &format!("{ty} {bars:?}"));
    }
}

#[test]
fn a_wire_down_the_page_and_a_turn_asked_for_are_kept() {
    let (_tmp, mut h, page) = demo_page();
    wires(&mut h, &[[60, 100, 60, 200], [90, 170, 210, 170]]);
    let down = place(&mut h, json!({"symbol": "terminal_block_fuse", "at": [60, 150]}));
    let asked = place(&mut h, json!({"symbol": "terminal_block_fuse", "at": [150, 170], "rotation": 270}));
    let d = doc(&mut h);
    let at = |s: DeviceId, clamp: u8| {
        ecad_model::connectivity::derive::connection_point_positions(&d, page)
            .into_iter()
            .find(|(t, _, _)| d.connection_points()[t].device() == Some(s) && level_of(&d, *t).1 == clamp)
            .unwrap()
            .2
    };
    assert!(at(down, 1).x == at(down, 2).x && at(down, 1).y > at(down, 2).y, "clamp 1 at the top");
    assert!(at(asked, 1).x > at(asked, 2).x, "the turn that was asked for");
}
