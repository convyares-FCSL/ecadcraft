//! A wire's number on the demo (docs/user/wires.md, "Label form"): moved along its wire by its wheel, by M and by a drag.

use ecad_app::commands::actions::{find, wheel_for};
use ecad_canvas::doc::EntityKind;
use ecad_canvas::geom::Vec2;
use ecad_electrical::wires::labels::{Which, WireLabel, label_box};
use ecad_model::{Pt, Route, RouteId, Subject};
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2};
use serde_json::json;

use crate::canvas::mouse::{head, screen};
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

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

/// The first number of page `n` on a wire with a corner, and `straight` mm at least to one side of it on its own straight.
fn a_number(h: &mut H, n: usize) -> (WireLabel, RouteId, Route) {
    let page = doc(h).page_order()[n];
    h.state_mut().show_page(page).unwrap();
    h.run_steps(3);
    let d = doc(h);
    let labels = ecad_engine::wires::draw::labels_on_page(&d, page);
    let found = labels.into_iter().find_map(|l| {
        let Some(Subject::Route(r)) = d.representations().get(&l.rep).map(|r| r.subject) else { return None };
        let route = d.routes().get(&r)?.clone();
        let long = |far: f64| l.slid(&route, Pt::new(l.at.x + far, l.at.y + far)).is_some_and(|(_, by)| by.x.hypot(by.y) > 12.0);
        (route.legs().len() > 1 && (long(500.0) || long(-500.0))).then_some((l, r, route))
    });
    found.expect("a number with room to move on a wire with a corner")
}

/// The number of line `r` now: its place on the page, and what is stored on its line.
fn now(h: &mut H, l: &WireLabel, r: RouteId) -> (Pt, Vec<f64>) {
    let d = doc(h);
    let page = d.routes()[&r].page;
    let at = ecad_engine::wires::draw::labels_on_page(&d, page).into_iter().find(|x| x.rep == l.rep).unwrap().at;
    (at, d.routes()[&r].label_at.clone())
}

/// The page round number `l`, and the middle of its text on the screen.
fn see(h: &mut H, l: &WireLabel) -> Pos2 {
    let (a, b) = (Pt::new(l.at.x - 60.0, l.at.y - 35.0), Pt::new(l.at.x + 60.0, l.at.y + 35.0));
    h.state_mut().cad.run("zoom", json!({"mode": "window", "p1": [a.x, a.y], "p2": [b.x, b.y]})).unwrap();
    h.run_steps(20);
    let (a, b) = label_box(l);
    screen(h, (a.x + b.x) / 2.0, (a.y + b.y) / 2.0)
}

fn slot(h: &mut H, on: Pos2, id: &str) {
    pointer(h, on, PointerButton::Secondary, true);
    pointer(h, on, PointerButton::Secondary, false);
    let t = h.state().wheel_target().cloned().expect("the number's wheel");
    h.key_press(Key::Escape);
    h.run_steps(2);
    h.state_mut().run_action(find(id).unwrap(), Some(&t), None).unwrap();
    h.run_steps(2);
}

/// By its wheel, by M and by a drag alike: it follows the pointer, which need not be on the wire, along its own straight,
/// stops short of the corner, and stays where the click or the button's release leaves it, in one step.
#[test]
fn a_number_moves_the_same_by_its_wheel_by_a_key_and_by_a_drag() {
    let (_tmp, mut h, _) = demo("number-moves");
    let (l, r, route) = a_number(&mut h, 0);
    let on = see(&mut h, &l);
    // Off to the side of the wire, and far past the end of its straight.
    for far in [14.0, 900.0] {
        let (c, s) = (l.rotation.cos(), l.rotation.sin());
        let ahead = l.slid(&route, Pt::new(l.at.x + c * 900.0, l.at.y + s * 900.0)).unwrap().1;
        let way = if ahead.x.hypot(ahead.y) > 12.0 { 1.0 } else { -1.0 };
        let to = Pt::new(l.at.x + c * way * far - s * 6.0, l.at.y + s * way * far + c * 6.0);
        // As far as the page shows.
        let there = screen(&h, to.x, to.y);
        let there = Pos2::new(there.x.clamp(320.0, 1540.0), there.y.clamp(180.0, 1000.0));
        for way in ["wheel", "key", "drag"] {
            let before = head(&mut h);
            match way {
                "wheel" => slot(&mut h, on, "text.move"),
                "key" => {
                    click(&mut h, on);
                    h.key_press(Key::M);
                    h.run_steps(2);
                }
                _ => {
                    pointer(&mut h, on, PointerButton::Primary, true);
                    h.event(Event::PointerMoved(there));
                    h.run_steps(3);
                }
            }
            h.event(Event::PointerMoved(there));
            h.run_steps(3);
            let session = &h.state().cad.session;
            assert_eq!(session.running_title(), Some("Move wire number"), "{way}");
            let seen = session.preview(session.cursor);
            assert!(!seen.is_empty(), "{way}: the number is seen where it will go");
            assert!(!session.leaves().is_empty(), "{way}: its old place is faded");
            let strip = h.state().intent_text();
            assert!(strip.contains("Click its new place on the wire"), "{way}: {strip}");
            assert_eq!(head(&mut h), before, "{way}: nothing is recorded while it follows");
            if way == "drag" {
                pointer(&mut h, there, PointerButton::Primary, false);
            } else {
                click(&mut h, there);
            }
            assert_eq!(head(&mut h), before + 1, "{way}: one step");
            assert!(h.state().cad.session.running.is_none(), "{way}: it is done");
            let (at, stored) = now(&mut h, &l, r);
            let drawn = h.state().cad.session.doc().unwrap();
            let same = |k: &EntityKind| drawn.model.iter().any(|e| e.kind.text().is_some() && e.kind.grips() == k.grips());
            assert!(seen.iter().any(|e| same(&e.kind)), "{way}: where it was seen");
            assert!((at.x - l.at.x).hypot(at.y - l.at.y) > 2.0, "{way}: it moved");
            let leg = |s: f64| route.legs()[route.leg_of(s).unwrap()];
            let (a, b, start) = leg(stored[0]);
            assert!(
                stored[0] - start >= l.width / 2.0 - 1e-6 && start + a.dist(b) - stored[0] >= l.width / 2.0 - 1e-6,
                "{way}: short of the corners"
            );
            h.state_mut().cad.session.cmdline("u").unwrap();
            h.run_steps(3);
            assert_eq!(now(&mut h, &l, r).1, route.label_at, "{way}: undo takes it back");
        }
    }
    // Esc leaves it.
    let before = head(&mut h);
    slot(&mut h, on, "text.move");
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert!(h.state().cad.session.running.is_none() && head(&mut h) == before);
}

/// Of a number shown at two places, the one picked moves.
#[test]
fn of_two_places_the_one_picked_moves() {
    let (_tmp, mut h, _) = demo("number-two");
    let (l, r, route) = a_number(&mut h, 0);
    let (first, _) = route.along(l.at).unwrap();
    let far = [500.0, -500.0].map(|f| l.slid(&route, Pt::new(l.at.x + f, l.at.y + f)).unwrap().0);
    let other = far.into_iter().max_by(|a, b| (a - first).abs().total_cmp(&(b - first).abs())).unwrap();
    let p = route.point_at(other).unwrap().2;
    h.state_mut().cad.run("textplace", json!({"kind": "wire_label", "route": r.hex(), "at": [p.x, p.y], "another": true})).unwrap();
    h.run_steps(3);
    let places = doc(&mut h).routes()[&r].label_at.clone();
    assert_eq!(places.len(), 2);
    let page = doc(&mut h).routes()[&r].page;
    let second =
        ecad_engine::wires::draw::labels_on_page(&doc(&mut h), page).into_iter().find(|x| x.rep == l.rep && x.which == Which::Place(1)).unwrap();
    let on = see(&mut h, &second);
    let to = second.slid(&route, l.at).unwrap().1;
    click(&mut h, on);
    h.key_press(Key::M);
    h.run_steps(2);
    let k = 20.0 / to.x.hypot(to.y);
    let there = screen(&h, second.at.x + to.x * k, second.at.y + to.y * k);
    click(&mut h, there);
    let after = doc(&mut h).routes()[&r].label_at.clone();
    assert_eq!(after.len(), 2);
    let moved = places.iter().filter(|s| !after.iter().any(|x| (x - *s).abs() < 1e-6)).count();
    assert_eq!(moved, 1, "one of them moved: {places:?} {after:?}");
}

/// Every slot of a number's wheel does something to the number, or says why not; the places round a symbol are not there.
#[test]
fn a_numbers_wheel_offers_what_works_on_it() {
    let (_tmp, mut h, _) = demo("number-wheel");
    let (l, r, _) = a_number(&mut h, 0);
    let on = see(&mut h, &l);
    pointer(&mut h, on, PointerButton::Secondary, true);
    pointer(&mut h, on, PointerButton::Secondary, false);
    let t = h.state().wheel_target().cloned().unwrap();
    let ids: Vec<&str> = wheel_for(&t).into_iter().flatten().map(|a| a.id).collect();
    assert_eq!(ids, ["wire.editnumber", "wire.inline", "wire.net", "wire.row", "object.properties", "text.hide", "edit.scoot", "text.align"]);
    h.key_press(Key::Escape);
    h.run_steps(2);
    slot(&mut h, on, "wire.editnumber");
    assert!(h.state().cad.session.running.is_some(), "a new number is asked for");
    h.state_mut().cad.session.cancel();
    // Hidden on its wire, and shown again by the same tool on the wire.
    let before = head(&mut h);
    slot(&mut h, on, "text.hide");
    assert_eq!(head(&mut h), before + 1);
    let shown = |h: &mut H| {
        let d = doc(h);
        ecad_engine::wires::draw::labels_on_page(&d, d.routes()[&r].page).iter().any(|x| x.rep == l.rep)
    };
    assert!(!shown(&mut h), "the number is hidden");
    let (a, b, _) = doc(&mut h).routes()[&r].legs()[0];
    h.state_mut().cad.session.cmdline("showtext").unwrap();
    let p = Vec2::new(a.x + (b.x - a.x) * 0.3, a.y + (b.y - a.y) * 0.3);
    h.state_mut().cad.session.input(ecad_canvas::Input::Point(p)).unwrap();
    h.run_steps(2);
    assert!(shown(&mut h), "and shown again from its wire");
}

/// A number held by Move, for a person to look at (written only when `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn a_picture_of_a_number_being_moved() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    let deltas: crate::canvas::mouse::Deltas = std::sync::Arc::default();
    let (_t, mut h) = crate::plc::counts_on_the_demo::demo(deltas.clone());
    let (l, _, route) = a_number(&mut h, 0);
    let on = see(&mut h, &l);
    slot(&mut h, on, "text.move");
    let far = [500.0, -500.0].map(|f| l.slid(&route, Pt::new(l.at.x + f, l.at.y + f)).unwrap().1);
    let by = far.into_iter().max_by(|a, b| a.x.hypot(a.y).total_cmp(&b.x.hypot(b.y))).unwrap();
    let k = (25.0 / by.x.hypot(by.y)).min(1.0);
    let to = screen(&h, l.at.x + by.x * k + 4.0, l.at.y + by.y * k + 5.0);
    h.event(Event::PointerMoved(to));
    h.run_steps(20);
    let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("number-move.png"));
}
