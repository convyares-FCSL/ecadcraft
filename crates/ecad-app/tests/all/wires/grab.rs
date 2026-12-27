//! Grab on the demo: a moved symbol keeps every wire, and the lines that follow it stay square and clear of the symbols.

use std::collections::{BTreeMap, BTreeSet};

use ecad_canvas::doc::EntityKind;
use ecad_canvas::geom::Vec2;
use ecad_model::connectivity::derive::connection_point_position;
use ecad_model::{Document, Form, PageId, Pt, RepresentationId, RouteEnd, RouteId, Subject, WireId};
use eframe::egui::Key;
use serde_json::json;

use crate::canvas::mouse::Deltas;
use crate::pages::project_panel::{doc, head, ok, pointer, take};
use crate::shell::on_the_demo::{H, demo};

/// Each wire: its ends, its place in its net, and its number.
pub(crate) fn wires(d: &Document) -> BTreeMap<WireId, String> {
    d.wires().iter().map(|(id, w)| (*id, format!("{w:?} {:?}", ecad_model::connectivity::wiring::wire_number(d, *id)))).collect()
}

/// The page's connection points and what is on them, after a symbol was put on another line and joined to it.
fn joined(before: &Document, after: &Document) -> bool {
    let on_points = |d: &Document| d.routes().values().flat_map(|r| r.ends).filter(|e| matches!(e, RouteEnd::Point(_))).count();
    on_points(after) > on_points(before)
}

/// What each line lands on, without where a T lies.
pub(crate) fn landings(d: &Document) -> BTreeMap<RouteId, [String; 2]> {
    let word = |e: &RouteEnd| match e {
        RouteEnd::On { route, .. } => format!("on {route}"),
        e => format!("{e:?}"),
    };
    d.routes().iter().map(|(id, r)| (*id, [word(&r.ends[0]), word(&r.ends[1])])).collect()
}

fn corners(points: impl Iterator<Item = (f64, f64)>) -> String {
    points.map(|(x, y)| format!("{x:.3},{y:.3} ")).collect()
}

fn square(points: &[Pt]) -> bool {
    points.windows(2).all(|w| (w[0].x - w[1].x).abs() < 1e-6 || (w[0].y - w[1].y).abs() < 1e-6)
}

/// Whether a line through `points` runs through the inside of any of `bodies`.
fn over(points: &[Pt], bodies: &[(Pt, Pt)]) -> bool {
    points.windows(2).any(|w| {
        let (a, b) = (w[0], w[1]);
        bodies.iter().any(|(lo, hi)| a.x.max(b.x) > lo.x + 0.6 && a.x.min(b.x) < hi.x - 0.6 && a.y.max(b.y) > lo.y + 0.6 && a.y.min(b.y) < hi.y - 0.6)
    })
}

/// The symbols of devices on `page`, each with its drawing object.
fn symbols(h: &mut H, page: PageId) -> Vec<(RepresentationId, String)> {
    let d = doc(h);
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| {
        let map = &p.pages[&page].map;
        d.representations_on(page)
            .filter(|(_, r)| r.form == Form::Symbol && matches!(r.subject, Subject::Device(_)))
            .filter_map(|(id, r)| Some((id, map.item(*r.items.first()?)?.hex())))
            .collect()
    })
    .unwrap()
}

/// Every symbol of the demo's Control page grabbed a little and further: one step, every line lands on what it did, and one
/// that was square is square and on its points. After a move of up to 10 mm the wires, their order and their numbers are
/// the same.
#[test]
fn a_grabbed_symbol_keeps_its_wires_and_their_order() {
    let (_tmp, mut h, _) = demo("grab");
    let page = doc(&mut h).page_order()[2];
    let (mut lines, mut reordered, mut covered) = (0, 0, Vec::new());
    h.state_mut().show_page(page).unwrap();
    h.run_steps(3);
    for (rep, handle) in symbols(&mut h, page) {
        for by in [[5.0, 0.0], [0.0, -5.0], [-5.0, 5.0], [10.0, 0.0], [0.0, 10.0], [0.0, -10.0], [20.0, 10.0], [-15.0, 0.0]] {
            let (before, n) = (doc(&mut h), head(&mut h));
            let r = h.state_mut().cad.session.execute("grab", &json!({"handles": [handle], "delta": by}));
            assert!(r.is_ok(), "{rep} {by:?}: {r:?}");
            assert_eq!(head(&mut h), n + 1, "one step");
            let after = doc(&mut h);
            if joined(&before, &after) {
                assert!(by.iter().any(|d: &f64| d.abs() > 5.0), "{rep} by {by:?} is joined to nothing new");
                ok(&mut h, "u");
                continue;
            }
            let (now, was) = (wires(&after), wires(&before));
            let differs: Vec<_> = now.iter().filter(|(k, v)| was.get(k) != Some(v)).map(|(k, v)| (k, v, was.get(k))).collect();
            let small = by.iter().all(|d: &f64| d.abs() <= 10.0);
            assert!(!small || differs.is_empty(), "{rep} by {by:?}: {differs:#?}");
            reordered += usize::from(!differs.is_empty());
            assert_eq!(landings(&after), landings(&before), "{rep} by {by:?}");
            let bodies = ecad_electrical::wires::router::Obstacles::of_page(&after, page).bodies;
            let was_bodies = ecad_electrical::wires::router::Obstacles::of_page(&before, page).bodies;
            for (id, r) in after.routes() {
                let was = &before.routes()[id];
                if r.points == was.points {
                    continue;
                }
                lines += 1;
                assert!(!square(&was.points) || square(&r.points), "{id} by {by:?}: {:?} -> {:?}", was.points, r.points);
                for (e, at) in r.ends.iter().zip(r.end_points().unwrap()) {
                    if let RouteEnd::Point(t) = e {
                        let shown = connection_point_position(&after, page, *t).unwrap();
                        assert!(shown.near(at, 1e-6), "{id} stops at {at:?}, its point is at {shown:?}");
                    }
                }
                if over(&r.points, &bodies) && !over(&was.points, &was_bodies) {
                    covered.push(format!("{id} by {by:?}: {:?} -> {:?}", was.points, r.points));
                }
            }
            ok(&mut h, "u");
            assert!(doc(&mut h) == before, "one undo takes it back");
        }
    }
    let covered: BTreeSet<String> = covered.into_iter().collect();
    println!("{lines} lines, {} over a symbol; {reordered} longer moves changed an order", covered.len());
    for c in &covered {
        println!("{c}");
    }
    assert!(lines > 100, "{lines}");
    assert!(covered.len() * 50 <= lines, "{} of {lines} lines run over a symbol", covered.len());
}

/// G with a symbol selected: two clicks move it, its lines are seen following on the way, and one undo takes it back.
#[test]
fn the_grab_key_moves_the_selected_symbol_with_its_wires() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = crate::plc::counts_on_the_demo::demo(deltas.clone());
    let page = doc(&mut h).page_order()[2];
    h.state_mut().show_page(page).unwrap();
    h.run_steps(4);
    // The start button, with a contact beside it on the same two lines.
    let d = doc(&mut h);
    let start = |rep: &RepresentationId| match d.representations()[rep].subject {
        Subject::Device(c) => ecad_electrical::devices::tags::tag_words(&d, c) == "-S02",
        _ => false,
    };
    let (_, handle) = symbols(&mut h, page).into_iter().find(|(rep, _)| start(rep)).unwrap();
    let handle = ecad_canvas::doc::Handle::parse_hex(&handle).unwrap();
    h.state_mut().cad.session.set_selection(vec![handle]);
    h.state_mut().submit_command("zoom {\"mode\":\"extents\"}");
    h.run_steps(4);
    let _ = take(&h, &deltas, "grab-1-before.png");
    let xf = h.state().cad.canvas.xf.unwrap();
    let from = Vec2::new(100.0, 100.0);
    let to = Vec2::new(from.x + 10.0, from.y + 5.0);
    let click = |h: &mut H, at: Vec2, pressed: &[Option<bool>]| {
        for p in pressed {
            pointer(h, xf.to_screen(at), *p);
        }
        h.run_steps(2);
    };
    click(&mut h, from, &[None]);
    h.key_press(Key::G);
    h.run_steps(3);
    assert_eq!(h.state().cad.session.running.as_ref().map(|r| r.id.clone()).as_deref(), Some("grab"));
    click(&mut h, from, &[Some(true), Some(false)]);
    click(&mut h, to, &[None]);
    let seen: BTreeSet<String> = h
        .state()
        .cad
        .session
        .drag(to)
        .expect("it follows the cursor")
        .1
        .iter()
        .filter_map(|e| if let EntityKind::LwPolyline(p) = &e.kind { Some(corners(p.vertices.iter().map(|v| (v.p.x, v.p.y)))) } else { None })
        .collect();
    assert!(!seen.is_empty(), "its lines are seen following");
    let _ = take(&h, &deltas, "grab-2-dragging.png");
    click(&mut h, to, &[Some(true), Some(false)]);
    assert!(h.state().cad.session.running.is_none());
    let after = doc(&mut h);
    let changed: BTreeSet<String> = after
        .routes()
        .iter()
        .filter(|(id, r)| r.points != d.routes()[id].points)
        .map(|(_, r)| corners(r.points.iter().map(|p| (p.x, p.y))))
        .collect();
    assert_eq!(changed, seen, "what was seen is written");
    assert_eq!(landings(&after), landings(&d));
    let bends = |d: &Document| d.routes_on(page).filter_map(|r| d.routes().get(&r)).map(|r| r.points.len() - 2).sum::<usize>();
    assert!(bends(&after) <= bends(&d) + 4, "only the two lines on it get corners: {} -> {}", bends(&d), bends(&after));
    h.state_mut().cad.session.set_selection(Vec::new());
    h.run_steps(2);
    let _ = take(&h, &deltas, "grab-3-after.png");
    ok(&mut h, "u");
    assert!(doc(&mut h) == d);
}
