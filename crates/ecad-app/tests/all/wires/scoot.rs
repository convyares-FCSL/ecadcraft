//! Scoot on the demo (docs/user/wires.md, "Scoot"): what stands on wires slides along them, and nothing else changes.

use std::collections::BTreeSet;

use ecad_app::commands::actions::{find, search};
use ecad_electrical::wires::scoot::{Reach, Stop, reach, stands_on_wires};
use ecad_model::{Document, PageId, Pt, Representation, RepresentationId, RouteEnd, RouteId, Subject};
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2};
use serde_json::{Value, json};

use crate::canvas::mouse::{head, screen};
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

const TOL: f64 = 1e-3;

/// Everything on the demo's pages that slides both ways, with how far.
fn sliding(d: &Document) -> Vec<(PageId, RepresentationId, Representation, Reach)> {
    let mut out = Vec::new();
    for page in d.page_order() {
        for (id, r) in d.representations_on(*page).filter(|(_, r)| stands_on_wires(r)) {
            if let Ok(way) = reach(d, *page, &[id].into(), TOL)
                && [-1000.0, 1000.0].iter().any(|v| way.go(*v).0 != 0.0)
            {
                out.push((*page, id, r.clone(), way));
            }
        }
    }
    // The same ones first in every run: the ids are new each time.
    let page = |p: &PageId| d.page_order().iter().position(|x| x == p);
    out.sort_by(|a, b| {
        let (p, q) = (a.3.middle(), b.3.middle());
        page(&a.0).cmp(&page(&b.0)).then(p.x.total_cmp(&q.x)).then(p.y.total_cmp(&q.y))
    });
    out
}

/// What a slide leaves as it was: every line's ends, corners and direction, and every wire with its number and order.
fn joined(d: &Document) -> (Vec<(RouteId, [RouteEnd; 2], Vec<Pt>)>, Value) {
    let corners = |r: &ecad_model::Route| {
        let p: Vec<Pt> = r.legs().iter().map(|(a, _, _)| *a).skip(1).collect();
        // Only a place where the line turns.
        p.into_iter()
            .filter(|c| {
                let i = r.points.iter().position(|q| q == c).unwrap_or(0);
                let (a, b) = (r.points[i - 1], r.points[i + 1]);
                ((c.x - a.x) * (b.y - c.y) - (c.y - a.y) * (b.x - c.x)).abs() > 1e-6
            })
            .collect()
    };
    (d.routes().iter().map(|(id, r)| (*id, r.ends, corners(r))).collect(), serde_json::to_value(d.wires()).unwrap())
}

fn show(h: &mut H, page: PageId) {
    h.state_mut().show_page(page).unwrap();
    h.run_steps(3);
}

fn pointer(h: &mut H, at: Pos2, button: PointerButton, pressed: bool) {
    h.event(Event::PointerMoved(at));
    h.run_steps(1);
    h.event(Event::PointerButton { pos: at, button, pressed, modifiers: Modifiers::NONE });
    h.run_steps(2);
}

fn click(h: &mut H, at: Pos2) {
    pointer(h, at, PointerButton::Primary, true);
    pointer(h, at, PointerButton::Primary, false);
    h.run_steps(20);
}

/// The page round `at`, and it on the screen.
fn see(h: &mut H, at: Pt) -> Pos2 {
    let (a, b) = (Pt::new(at.x - 70.0, at.y - 42.0), Pt::new(at.x + 70.0, at.y + 42.0));
    h.state_mut().cad.run("zoom", json!({"mode": "window", "p1": [a.x, a.y], "p2": [b.x, b.y]})).unwrap();
    h.run_steps(20);
    screen(h, at.x, at.y)
}

fn origin(d: &Document, id: RepresentationId) -> Pt {
    ecad_electrical::devices::tags::rep_definition(d, &d.representations()[&id]).unwrap().1.origin
}

/// The symbol of the demo with the longest way to go, of those with wires on `least` points or more.
fn a_symbol(h: &mut H, least: usize) -> (PageId, RepresentationId, Reach) {
    let d = doc(h);
    let wired = |id: &RepresentationId, r: &Representation| {
        ecad_model::connectivity::derive::shown_by(&d, r).iter().filter(|(t, _)| d.routes_at(*t).next().is_some()).count() >= least
            && d.representations()[id].form == ecad_model::Form::Symbol
    };
    let room = |w: &Reach| w.back.zip(w.ahead).map_or(0.0, |(a, b)| a.0.min(b.0));
    let mut all = sliding(&d);
    all.retain(|(_, id, r, _)| matches!(r.subject, Subject::Device(_)) && wired(id, r));
    let (page, id, _, way) = all.into_iter().max_by(|a, b| room(&a.3).total_cmp(&room(&b.3))).expect("a symbol that slides");
    show(h, page);
    (page, id, way)
}

/// A three-pole device held by Scoot, for a person to look at (written only when `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn a_picture_of_a_device_being_slid() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    let deltas: crate::canvas::mouse::Deltas = std::sync::Arc::default();
    let (_t, mut h) = crate::plc::counts_on_the_demo::demo(deltas.clone());
    let (_, id, way) = a_symbol(&mut h, 6);
    let mid = way.middle();
    see(&mut h, mid);
    h.state_mut().cad.session.start("scoot").unwrap();
    let at = {
        let d = doc(&mut h);
        let r = &d.representations()[&id];
        ecad_model::connectivity::derive::shown_by(&d, r)[0].1
    };
    let on = screen(&h, at.x, at.y);
    click(&mut h, on);
    let to = way.step(1000.0_f64.copysign(way.ahead.zip(way.back).map_or(1.0, |(a, b)| a.0 - b.0)));
    let far = way.go(way.along(Pt::default(), to)).0;
    let step = way.step(far * 0.6);
    let to = screen(&h, at.x + step.x, at.y + step.y);
    h.event(Event::PointerMoved(to));
    h.run_steps(20);
    let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("scoot.png"));
}

/// Everything on the demo that slides, slid a step and then as far as it goes, both ways: the same lines end on the same
/// points with the same corners, and the wires keep their numbers and their order. What stopped it is said.
#[test]
fn no_slide_changes_a_connection() {
    let (_tmp, mut h, _) = demo("scoot-joined");
    let all = sliding(&doc(&mut h));
    let kind = |f: &dyn Fn(&Representation) -> bool| all.iter().filter(|(_, _, r, _)| f(r)).count();
    let (devices, marks) = (kind(&|r| matches!(r.subject, Subject::Device(_))), kind(&|r| r.form.slash().is_some()));
    let arrows = kind(&|r| matches!(r.subject, Subject::Aid(_)));
    assert!(devices > 5 && marks > 0 && arrows > 0, "{devices} devices, {marks} marks, {arrows} arrows");
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for (page, id, _, way) in &all {
        show(&mut h, *page);
        let before = joined(&doc(&mut h));
        for far in [-1000.0, -5.0, 5.0, 1000.0] {
            let (want, stop) = way.go(far);
            let at = head(&mut h);
            let v = h.state_mut().cad.run("scoot", json!({"representations": [id.hex()], "by": far})).unwrap();
            let step = way.step(want);
            assert_eq!(v["moved"], json!([step.x, step.y]), "{v}");
            assert_eq!(v["changed"], json!(want != 0.0));
            assert_eq!(v.get("stopped").is_some(), stop.is_some());
            seen.extend(stop.map(Stop::words));
            let d = doc(&mut h);
            let now = joined(&d);
            assert_eq!(now.0, before.0, "{far} {stop:?}: the lines");
            assert!(now.1 == before.1, "{far} {stop:?} on {:?}: the wires", way.middle());
            for line in d.routes().values() {
                assert!(line.legs().iter().all(|(a, b, _)| a.dist(*b) > 1e-6), "no line folds up");
            }
            if want != 0.0 {
                assert_eq!(head(&mut h), at + 1, "one step");
                h.state_mut().cad.session.cmdline("u").unwrap();
                h.run_steps(1);
            }
        }
    }
    assert!(seen.len() >= 3, "{seen:?}");
}

/// Picked by a click, it follows the pointer and lands where it was seen, with its tag; the tool stays for the next pick,
/// and Esc leaves what is held where it was.
#[test]
fn a_device_follows_the_pointer_and_the_tool_stays_on() {
    let (_tmp, mut h, _) = demo("scoot-by-hand");
    let (_, id, way) = a_symbol(&mut h, 2);
    let d = doc(&mut h);
    let held = d.representations()[&id].clone();
    let start = origin(&d, id);
    let grip = ecad_model::connectivity::derive::shown_by(&d, &held)[0].1;
    see(&mut h, way.middle());
    h.state_mut().cad.session.start("scoot").unwrap();
    let on = screen(&h, grip.x, grip.y);
    click(&mut h, on);
    let far = way.go(20.0).0;
    assert!(far > 0.0, "there is room to the right or up");
    // The pointer is off to the side of the wires as well.
    let (a, b) = (way.step(far), 12.0);
    let (x, y) = if way.level { (grip.x + a.x, grip.y + b) } else { (grip.x + b, grip.y + a.y) };
    let there = screen(&h, x, y);
    let before = head(&mut h);
    h.event(Event::PointerMoved(there));
    h.run_steps(3);
    let strip = h.state().intent_text();
    let session = &h.state().cad.session;
    assert!(!session.preview(session.cursor).is_empty() && !session.leaves().is_empty(), "{grip:?} {strip}");
    let says = session.says(session.cursor).unwrap().text;
    assert!(says.starts_with(&format!("{far} mm")), "{says}");
    assert_eq!(head(&mut h), before, "nothing is recorded while it follows");
    click(&mut h, there);
    assert_eq!(head(&mut h), before + 1);
    let now = origin(&doc(&mut h), id);
    let step = way.step(far);
    assert!(now.near(Pt::new(start.x + step.x, start.y + step.y), 1e-6), "{start:?} {now:?}");
    let running = |h: &H| h.state().cad.session.running.as_ref().map(|r| r.id.to_string());
    assert_eq!(running(&h).as_deref(), Some("scoot"), "on for the next pick");
    // Held again, and left.
    let on = screen(&h, grip.x + step.x, grip.y + step.y);
    click(&mut h, on);
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert!(running(&h).is_none());
    assert_eq!((origin(&doc(&mut h), id), head(&mut h)), (now, before + 1));
}

/// With it selected it follows at once, and a length typed goes the way the pointer is, in the project's unit.
#[test]
fn a_length_typed_slides_what_is_selected() {
    let (_tmp, mut h, _) = demo("scoot-typed");
    let (_, id, way) = a_symbol(&mut h, 2);
    let start = origin(&doc(&mut h), id);
    let on = see(&mut h, start);
    click(&mut h, on);
    assert!(!h.state().cad.session.selection().is_empty());
    h.state_mut().run_action(find("edit.scoot").unwrap(), None, None).unwrap();
    let ahead = way.step(way.go(20.0).0);
    let mid = way.middle();
    let there = screen(&h, mid.x + ahead.x, mid.y + ahead.y);
    h.event(Event::PointerMoved(there));
    h.run_steps(3);
    h.state_mut().cad.session.cmdline("5").unwrap();
    let step = way.step(5.0);
    assert!(origin(&doc(&mut h), id).near(Pt::new(start.x + step.x, start.y + step.y), 1e-6));
}

/// Wires that leave both ways hold a device: one sentence says so and names Grab. Nothing is recorded.
#[test]
fn wires_both_ways_are_refused() {
    let (_tmp, mut h, _) = demo("scoot-both-ways");
    let page = doc(&mut h).page_order()[0];
    show(&mut h, page);
    let run = |h: &mut H, id: &str, p: Value| h.state_mut().cad.run(id, p).unwrap();
    let v = run(&mut h, "place", json!({"symbol": "coil", "at": [200, 60]}));
    let id: RepresentationId = serde_json::from_value(v["representation"].clone()).unwrap();
    let d = doc(&mut h);
    let mut points: Vec<Pt> = ecad_model::connectivity::derive::shown_by(&d, &d.representations()[&id]).into_iter().map(|(_, p)| p).collect();
    points.sort_by(|a, b| a.y.total_cmp(&b.y));
    let (low, high) = (points[0], points[points.len() - 1]);
    run(&mut h, "wire", json!({"points": [[high.x, high.y], [high.x, high.y + 20.0]]}));
    run(&mut h, "wire", json!({"points": [[low.x, low.y], [low.x + 20.0, low.y]]}));
    let before = head(&mut h);
    let why = h.state_mut().cad.run("scoot", json!({"representations": [id.hex()], "by": 5})).unwrap_err().to_string();
    assert!(why.contains("cannot slide") && why.contains("Grab"), "{why}");
    assert_eq!(head(&mut h), before);
}

/// Several on the same wires go together as far as the first one that must stop.
#[test]
fn several_stop_with_the_first() {
    let (_tmp, mut h, _) = demo("scoot-several");
    let d = doc(&mut h);
    let mut all = sliding(&d);
    all.retain(|(_, _, r, _)| matches!(r.subject, Subject::Device(_)));
    let (page, two, way) = all
        .iter()
        .flat_map(|a| all.iter().map(move |b| (a, b)))
        .filter(|(a, b)| a.0 == b.0 && a.1 < b.1 && a.3.level == b.3.level)
        .find_map(|(a, b)| {
            let two: BTreeSet<RepresentationId> = [a.1, b.1].into();
            let way = reach(&d, a.0, &two, TOL).ok()?;
            let alone = (a.3.go(1000.0), b.3.go(1000.0));
            let far = way.go(1000.0).0;
            (far > 0.0 && alone.0.0 != alone.1.0 && far <= alone.0.0.min(alone.1.0)).then_some((a.0, two, way))
        })
        .expect("two that can go the same way");
    show(&mut h, page);
    let was: Vec<Pt> = two.iter().map(|id| origin(&d, *id)).collect();
    let before = (joined(&d), head(&mut h));
    let ids: Vec<String> = two.iter().map(|id| id.hex()).collect();
    let v = h.state_mut().cad.run("scoot", json!({"representations": ids, "by": 1000})).unwrap();
    assert!(v["stopped"].is_string(), "{v}");
    let (now, step) = (doc(&mut h), way.step(way.go(1000.0).0));
    for (id, was) in two.iter().zip(was) {
        assert!(origin(&now, *id).near(Pt::new(was.x + step.x, was.y + step.y), 1e-6));
    }
    assert_eq!((joined(&now), head(&mut h)), (before.0, before.1 + 1));
}

/// A number placed by hand stays at its place on the page while its wire still reaches there, and else is on the wire.
#[test]
fn numbers_keep_their_place() {
    let (_tmp, mut h, _) = demo("scoot-numbers");
    let (_, id, way) = a_symbol(&mut h, 2);
    let d = doc(&mut h);
    let lines: Vec<RouteId> =
        ecad_electrical::wires::scoot::lines(&d, d.representations()[&id].page, &[id].into(), way.step(5.0)).into_keys().collect();
    let mut placed = Vec::new();
    for r in lines {
        let route = &d.routes()[&r];
        let (a, b, _) = route.legs()[0];
        let at = [(a.x + b.x) / 2.0, (a.y + b.y) / 2.0];
        if h.state_mut().cad.run("textplace", json!({"kind": "wire_label", "route": r.hex(), "at": at})).is_ok() {
            placed.push(r);
        }
    }
    assert!(!placed.is_empty(), "a number to place");
    let place = |d: &Document, r: &RouteId| d.routes()[r].label_at.first().and_then(|s| d.routes()[r].point_at(*s)).map(|(_, _, p)| p);
    let was = doc(&mut h);
    for far in [5.0, 1000.0, -1000.0] {
        let changed = h.state_mut().cad.run("scoot", json!({"representations": [id.hex()], "by": far})).unwrap()["changed"] == json!(true);
        let now = doc(&mut h);
        for r in &placed {
            let (Some(a), Some(b)) = (place(&was, r), place(&now, r)) else { panic!("a number is off its wire") };
            let (_, off) = {
                let near = now.routes()[r].along(a).and_then(|(s, _)| now.routes()[r].point_at(s)).unwrap().2;
                (near, near.dist(a))
            };
            assert!(if off < 1e-6 { a.near(b, 1e-6) } else { a.dist(b) - off < 1e-6 }, "{a:?} {b:?}");
        }
        if changed {
            h.state_mut().cad.session.cmdline("u").unwrap();
        }
    }
}

/// It is found by what it does, and stands on the right-click of what slides.
#[test]
fn it_is_where_a_person_looks() {
    for word in ["scoot", "slide"] {
        assert!(search(word, 8).iter().any(|a| a.id == "edit.scoot"), "{word}");
    }
    let on = |k| {
        ecad_app::commands::actions::wheel(k).into_iter().flatten().any(|a| {
            let list = ecad_app::commands::actions::ALSO.iter().find(|(id, _)| *id == a.id).map_or(&[][..], |(_, l)| l);
            a.id == "edit.scoot" || list.contains(&"edit.scoot")
        })
    };
    use ecad_electrical::devices::kinds::ObjectKind as K;
    for (k, name) in [(K::Device, "device"), (K::TerminalBlock, "terminal"), (K::Aid, "arrow"), (K::Cable, "cable"), (K::Mixed, "several")] {
        assert!(on(k), "{name}");
    }
}
