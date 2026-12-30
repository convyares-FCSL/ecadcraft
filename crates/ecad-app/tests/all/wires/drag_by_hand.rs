//! Symbols dragged with the mouse on the demo's Control page: they go as Grab takes them, their wires with them, in one step.
//! (See `docs/user/drawing.md`, "Move, turn, copy, delete".)

use std::collections::BTreeMap;

use ecad_canvas::doc::{EntityKind, Handle};
use ecad_canvas::geom::Vec2;
use ecad_model::connectivity::derive::connection_point_position;
use ecad_model::{Document, Form, ItemKind, PageId, Pt, Representation, RepresentationId, RouteId, Subject};
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, Shape, vec2};
use serde_json::json;

use super::grab::{landings, wires};
use crate::canvas::mouse::{Deltas, screen};
use crate::common::{click, drag_with};
use crate::pages::project_panel::{doc, head, ok};
use crate::shell::on_the_demo::H;

struct Page {
    _tmp: tempfile::TempDir,
    h: H,
    page: PageId,
}

fn control_page(deltas: Deltas) -> Page {
    let (tmp, mut h) = crate::plc::counts_on_the_demo::demo(deltas);
    let page = doc(&mut h).page_order()[2];
    h.state_mut().show_page(page).unwrap();
    h.run_steps(4);
    h.state_mut().fit_sheet();
    h.run_steps(5);
    Page { _tmp: tmp, h, page }
}

fn origin(d: &Document, r: &Representation) -> Option<Pt> {
    match &d.items().get(r.items.first()?)?.kind {
        ItemKind::Symbol(s) => Some(s.placement.origin),
        ItemKind::Primitive(_) => None,
    }
}

impl Page {
    /// The first symbol on the page of the device `tag`.
    fn symbol(&mut self, tag: &str) -> RepresentationId {
        let d = doc(&mut self.h);
        let of = |r: &Representation| match r.subject {
            Subject::Device(c) => r.form == Form::Symbol && ecad_electrical::devices::tags::tag_words(&d, c) == tag,
            _ => false,
        };
        d.representations_on(self.page).find(|(_, r)| of(r)).unwrap_or_else(|| panic!("{tag} is on the page")).0
    }

    fn stands(&mut self, rep: RepresentationId) -> Pt {
        let d = doc(&mut self.h);
        origin(&d, &d.representations()[&rep]).unwrap()
    }

    fn handle(&mut self, rep: RepresentationId) -> Handle {
        let item = *doc(&mut self.h).representations()[&rep].items.first().unwrap();
        let (t, page) = (self.h.state_mut(), self.page);
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| p.pages[&page].map.item(item)).unwrap().unwrap()
    }

    /// A place on the screen where a click picks symbol `rep`, moved by `by` millimetres.
    fn on(&mut self, rep: RepresentationId, by: [f64; 2]) -> Pos2 {
        let h = self.handle(rep);
        let b = {
            let d = self.h.state().cad.session.doc().unwrap();
            ecad_canvas::doc::entity_bounds(d, d.entity(h).unwrap(), 0)
        };
        let mut spots = Vec::new();
        for i in 1..8 {
            for j in 1..8 {
                spots.push(Vec2::new(b.min.x + b.width() * f64::from(i) / 8.0, b.min.y + b.height() * f64::from(j) / 8.0));
            }
        }
        let session = &self.h.state().cad.session;
        let at = spots.into_iter().find(|p| session.pick_candidates(*p).first().is_none_or(|x| *x == h)).expect("part of it is free");
        screen(&self.h, at.x + by[0], at.y + by[1])
    }

    /// A place on the screen on a line of symbol `rep`.
    fn on_a_line(&mut self, rep: RepresentationId) -> Pos2 {
        let h = self.handle(rep);
        let session = &self.h.state().cad.session;
        let d = session.doc().unwrap();
        let b = ecad_canvas::doc::entity_bounds(d, d.entity(h).unwrap(), 0);
        let spots = (0..=40).flat_map(|i| (0..=40).map(move |j| (f64::from(i) / 40.0, f64::from(j) / 40.0)));
        let mut spots = spots.map(|(i, j)| Vec2::new(b.min.x + b.width() * i, b.min.y + b.height() * j));
        let at = spots.find(|p| session.pick_candidates(*p).first() == Some(&h)).expect("a line of it is free");
        screen(&self.h, at.x, at.y)
    }

    /// The button goes down at `from` and the pointer goes to `to` with it held.
    fn hold(&mut self, from: Pos2, to: Pos2) {
        self.h.event(Event::PointerMoved(from));
        self.h.run_steps(1);
        self.button(from, PointerButton::Primary, true);
        for k in 1..=4 {
            self.h.event(Event::PointerMoved(from + (to - from) * (k as f32 / 4.0)));
            self.h.run_steps(2);
        }
    }

    fn button(&mut self, pos: Pos2, button: PointerButton, pressed: bool) {
        self.h.event(Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE });
        self.h.run_steps(3);
    }

    fn drag(&mut self, from: Pos2, to: Pos2, keys: Modifiers) {
        self.h.event(Event::ModifiersChanged(keys));
        drag_with(&mut self.h, from, to, keys);
        self.h.event(Event::ModifiersChanged(Modifiers::NONE));
        self.h.run_steps(3);
    }

    fn running(&self) -> Option<String> {
        self.h.state().cad.session.running.as_ref().map(|r| r.id.clone())
    }

    fn selected(&self) -> Vec<Handle> {
        self.h.state().cad.session.selection()
    }

    fn lines(&mut self) -> BTreeMap<RouteId, Vec<Pt>> {
        doc(&mut self.h).routes().iter().map(|(id, r)| (*id, r.points.clone())).collect()
    }
}

/// The start button and the contact beside it.
const START: &str = "-S02";
const OTHER: &str = "-S01";

#[test]
fn a_symbol_not_picked_is_dragged_alone_as_grab_moves_it() {
    let mut p = control_page(Default::default());
    let (rep, other) = (p.symbol(START), p.symbol(OTHER));
    let (h, picked) = (p.handle(rep), p.handle(other));
    p.h.state_mut().cad.session.set_selection(vec![picked]);
    let (was, n, stood) = (doc(&mut p.h), head(&mut p.h), p.stands(other));
    let (from, to) = (p.on(rep, [0.0, 0.0]), p.on(rep, [10.0, 5.0]));
    p.hold(from, to);
    assert_eq!(p.running().as_deref(), Some("grab"), "it goes as Grab takes it");
    assert_eq!(head(&mut p.h), n, "nothing is recorded while it is held");
    let session = &p.h.state().cad.session;
    let following = session.drag(session.cursor).expect("it follows the pointer").1;
    assert!(following.iter().any(|e| matches!(e.kind, EntityKind::LwPolyline(_))), "its lines are seen following");
    p.button(to, PointerButton::Primary, false);
    assert!(p.running().is_none());
    assert_eq!(head(&mut p.h), n + 1, "one step");
    let (now, before) = (p.stands(rep), origin(&was, &was.representations()[&rep]).unwrap());
    let by = [now.x - before.x, now.y - before.y];
    assert!((by[0] - 10.0).abs() <= 2.5 && (by[1] - 5.0).abs() <= 2.5, "{by:?}");
    assert_eq!(p.stands(other), stood, "what was picked before stays");
    assert_eq!(p.selected(), vec![h], "the one dragged is picked");
    let after = doc(&mut p.h);
    assert_eq!((landings(&after), wires(&after)), (landings(&was), wires(&was)), "every wire is on what it was");
    for r in after.routes().values() {
        for (e, at) in r.ends.iter().zip(r.end_points().unwrap()) {
            if let ecad_model::RouteEnd::Point(t) = e
                && let Some(shown) = connection_point_position(&after, r.page, *t)
            {
                assert!(shown.near(at, 1e-6), "a line ends at {at:?}, its point is at {shown:?}");
            }
        }
    }
    // The same by Grab itself.
    let dragged = p.lines();
    ok(&mut p.h, "u");
    assert!(doc(&mut p.h) == was, "one undo takes it back");
    p.h.state_mut().cad.run("grab", json!({"handles": [h.hex()], "delta": by})).unwrap();
    assert_eq!(p.lines(), dragged);
}

#[test]
fn a_drag_of_one_of_several_picked_takes_them_all() {
    let mut p = control_page(Default::default());
    let (a, b) = (p.symbol(START), p.symbol(OTHER));
    let mut both = vec![p.handle(a), p.handle(b)];
    p.h.state_mut().cad.session.set_selection(both.clone());
    p.h.run_steps(2);
    let (was, n) = ([p.stands(a), p.stands(b)], head(&mut p.h));
    let (from, to) = (p.on(a, [0.0, 0.0]), p.on(a, [5.0, 0.0]));
    p.drag(from, to, Modifiers::NONE);
    assert_eq!(head(&mut p.h), n + 1, "one step");
    let now = [p.stands(a), p.stands(b)];
    let by = |k: usize| Pt::new(now[k].x - was[k].x, now[k].y - was[k].y);
    assert!(by(0).near(by(1), 1e-6) && by(0).x > 2.0, "{was:?} {now:?}");
    let mut selected = p.selected();
    selected.sort();
    both.sort();
    assert_eq!(selected, both, "and they are still picked");
}

#[test]
fn a_reference_arrow_is_dragged_with_its_wire() {
    let mut p = control_page(Default::default());
    let d = doc(&mut p.h);
    let arrow = |r: &Representation| r.form == Form::Symbol && matches!(r.subject, Subject::Aid(_));
    let rep = d.representations_on(p.page).find(|(_, r)| arrow(r)).expect("the page has a reference arrow").0;
    let was = p.stands(rep);
    let (from, to) = (p.on(rep, [0.0, 0.0]), p.on(rep, [20.0, 0.0]));
    p.drag(from, to, Modifiers::NONE);
    let now = p.stands(rep);
    assert!((now.x - was.x - 20.0).abs() <= 5.0, "{was:?} {now:?}");
    assert_eq!(landings(&doc(&mut p.h)), landings(&d));
}

#[test]
fn a_click_with_a_shaking_hand_picks_and_shift_moves_nothing() {
    let mut p = control_page(Default::default());
    let rep = p.symbol(START);
    let (h, n) = (p.handle(rep), head(&mut p.h));
    let (from, away) = (p.on(rep, [0.0, 0.0]), p.on(rep, [15.0, 0.0]));
    p.drag(from, from + vec2(3.0, 2.0), Modifiers::NONE);
    assert_eq!((p.selected(), p.running()), (vec![h], None));
    p.drag(from, away, Modifiers::SHIFT);
    assert_eq!((head(&mut p.h), p.running()), (n, None));
}

#[test]
fn esc_the_right_button_and_letting_go_off_the_page_put_it_back() {
    let mut p = control_page(Default::default());
    let rep = p.symbol(START);
    let (h, was, n) = (p.handle(rep), doc(&mut p.h), head(&mut p.h));
    let (from, to) = (p.on(rep, [0.0, 0.0]), p.on(rep, [20.0, 10.0]));
    for by_key in [true, false] {
        p.hold(from, to);
        assert_eq!(p.running().as_deref(), Some("grab"));
        if by_key {
            p.h.key_press(Key::Escape);
            p.h.run_steps(2);
        } else {
            p.button(to, PointerButton::Secondary, true);
            p.button(to, PointerButton::Secondary, false);
        }
        assert!(p.running().is_none(), "by the key: {by_key}");
        p.h.event(Event::PointerMoved(from));
        p.h.run_steps(2);
        p.button(from, PointerButton::Primary, false);
        assert!(p.running().is_none() && p.h.state().wheel_target().is_none());
        assert_eq!(p.selected(), vec![h], "it is picked");
        assert_eq!(head(&mut p.h), n);
        assert!(doc(&mut p.h) == was);
        p.h.run_steps(60);
    }
    // Over the ribbon.
    p.drag(from, Pos2::new(from.x, 20.0), Modifiers::NONE);
    assert_eq!((head(&mut p.h), p.running()), (n, None));
}

/// The words painted in the last frame and where.
pub(crate) fn painted(h: &H) -> Vec<(String, Rect)> {
    let of = |c: &eframe::egui::epaint::ClippedShape| match &c.shape {
        Shape::Text(t) => Some((t.galley.text().to_string(), t.visual_bounding_rect())),
        _ => None,
    };
    h.output().shapes.iter().filter_map(of).collect()
}

/// The line over the page says the sentence once, and that Esc puts it back. The box at the pointer has the two figures only.
pub(crate) fn held_says_it_once(h: &H) -> Rect {
    let line = h.state().intent_text();
    assert!(line.contains("Let go where it goes") && line.ends_with("Esc put it back"), "{line}");
    let page = h.state().cad.canvas.xf.unwrap().rect;
    let all = painted(h);
    assert_eq!(all.iter().filter(|(t, _)| t.contains("Let go where it goes")).count(), 1, "the sentence is in the line only");
    all.into_iter().find(|(t, r)| t.ends_with('\u{b0}') && page.contains_rect(*r)).expect("the angle stands in the box").1
}

#[test]
fn while_it_is_held_the_line_says_esc_puts_it_back_and_the_box_leaves_the_wires_in_sight() {
    let mut p = control_page(Default::default());
    let (a, b) = (p.symbol(START), p.symbol(OTHER));
    let both = vec![p.handle(a), p.handle(b)];
    p.h.state_mut().cad.session.set_selection(both);
    let from = p.on(a, [0.0, 0.0]);
    for by in [[15.0, 0.0], [40.0, 5.0], [15.0, -30.0]] {
        let to = p.on(a, by);
        p.hold(from, to);
        let angle = held_says_it_once(&p.h);
        let t = p.h.state();
        let (xf, session) = (t.cad.canvas.xf.unwrap(), &t.cad.session);
        let (drag, with) = session.drag(t.cad.canvas.cursor.unwrap()).unwrap();
        let d = session.doc().unwrap();
        for h in &drag.handles {
            let b = ecad_canvas::doc::entity_bounds(d, d.entity(*h).unwrap(), 0);
            let r = Rect::from_two_pos(xf.to_screen(drag.matrix.apply(b.min)), xf.to_screen(drag.matrix.apply(b.max)));
            assert!(!r.intersects(angle), "{by:?}: {angle:?} on a symbol at {r:?}");
        }
        for e in &with {
            let EntityKind::LwPolyline(l) = &e.kind else { continue };
            for w in l.vertices.windows(2) {
                let r = Rect::from_two_pos(xf.to_screen(w[0].p), xf.to_screen(w[1].p));
                assert!(!r.intersects(angle), "{by:?}: {angle:?} on a wire at {r:?}");
            }
        }
        p.h.key_press(Key::Escape);
        p.h.run_steps(2);
        p.button(to, PointerButton::Primary, false);
    }
    // Grab by its key: the box says what is asked, and once it hangs on the pointer Esc puts it back too.
    p.h.state_mut().cad.session.start("grab").unwrap();
    p.h.run_steps(2);
    assert!(p.h.state().intent_text().ends_with("Esc finish"), "{}", p.h.state().intent_text());
    let base = p.on(a, [0.0, 0.0]);
    click(&mut p.h, base);
    let to = p.on(a, [15.0, 0.0]);
    p.h.event(Event::PointerMoved(to));
    p.h.run_steps(3);
    assert!(p.h.state().intent_text().ends_with("Esc put it back"), "{}", p.h.state().intent_text());
    assert!(painted(&p.h).iter().filter(|(t, _)| t.contains("Specify second point")).count() >= 2, "in the line and in the box");
}

/// The tip would cover the wires of what was just let go, so it waits until the hand is still, or goes elsewhere.
#[test]
fn after_a_drag_no_tip_comes_while_the_pointer_moves_on_the_symbol() {
    let mut p = control_page(Default::default());
    p.h.state_mut().hover.delay = 0.5;
    let rep = p.symbol(START);
    let (from, to) = (p.on(rep, [0.0, 0.0]), p.on(rep, [30.0, 0.0]));
    p.drag(from, to, Modifiers::NONE);
    let to = p.on_a_line(rep);
    let now = |p: &Page| p.h.ctx.input(|i| i.time);
    let began = now(&p);
    let mut k = 0;
    while now(&p) < began + 2.0 {
        k += 1;
        p.h.event(Event::PointerMoved(to + vec2(if k % 2 == 0 { 1.0 } else { 0.0 }, 0.0)));
        p.h.run_steps(1);
        assert!(p.h.state().hover_lines().is_none(), "{} s after it was let go", now(&p) - began);
    }
    let rested = now(&p);
    while now(&p) < rested + 1.0 {
        p.h.run_steps(1);
    }
    assert!(p.h.state().hover_lines().is_some(), "at rest it comes as after any press");
    // Another symbol names itself after its usual wait, also under a hand that moves.
    p.drag(to, to + vec2(60.0, 0.0), Modifiers::NONE);
    let other = p.symbol(OTHER);
    let at = p.on_a_line(other);
    let began = now(&p);
    while now(&p) < began + 1.5 {
        k += 1;
        p.h.event(Event::PointerMoved(at + vec2(if k % 2 == 0 { 1.0 } else { 0.0 }, 0.0)));
        p.h.run_steps(1);
    }
    assert!(p.h.state().hover_lines().is_some());
}

/// Enter while it is held is no place to put it: where it is held is not how far it goes.
#[test]
fn enter_while_it_is_held_moves_nothing() {
    let mut p = control_page(Default::default());
    let rep = p.symbol(START);
    let n = head(&mut p.h);
    let (from, to) = (p.on(rep, [0.0, 0.0]), p.on(rep, [10.0, 0.0]));
    p.hold(from, to);
    p.h.key_press(Key::Enter);
    p.h.run_steps(2);
    assert_eq!((head(&mut p.h), p.running().as_deref()), (n, Some("grab")));
    p.button(to, PointerButton::Primary, false);
    assert_eq!(head(&mut p.h), n + 1);
}

#[test]
fn a_symbol_locked_in_place_goes_back_and_says_what_grab_says() {
    let mut p = control_page(Default::default());
    let rep = p.symbol(START);
    let h = p.handle(rep);
    p.h.state_mut().cad.session.set_selection(vec![h]);
    p.h.run_steps(2);
    let lock = ecad_app::commands::actions::find("symbol.lock").unwrap();
    p.h.state_mut().start_tool(lock);
    p.h.run_steps(3);
    assert!(doc(&mut p.h).representations()[&rep].locked);
    let grab = p.h.state_mut().cad.run("grab", json!({"handles": [h.hex()], "delta": [10, 0]})).unwrap_err().to_string();
    let (was, n) = (doc(&mut p.h), head(&mut p.h));
    let (from, to) = (p.on(rep, [0.0, 0.0]), p.on(rep, [10.0, 0.0]));
    p.drag(from, to, Modifiers::NONE);
    assert_eq!((head(&mut p.h), p.running()), (n, None));
    assert!(doc(&mut p.h) == was);
    let said = p.h.state().shell.tools.intent.refusal.as_ref().map(|r| r.why.clone()).unwrap_or_default();
    assert!(!said.is_empty() && grab.contains(&said), "{said:?}, and Grab: {grab:?}");
}

#[test]
fn a_drag_from_empty_paper_or_a_wire_moves_no_symbol_and_a_running_tool_keeps_its_clicks() {
    let mut p = control_page(Default::default());
    let rep = p.symbol(START);
    let (h, n) = (p.handle(rep), head(&mut p.h));
    let b = {
        let d = p.h.state().cad.session.doc().unwrap();
        ecad_canvas::doc::entity_bounds(d, d.entity(h).unwrap(), 0)
    };
    // A box round it, begun where nothing is drawn.
    let clear = |p: &Page, at: Vec2| p.h.state().cad.session.pick_candidates(at).is_empty();
    let corner = (1..12).map(|k| b.min - Vec2::new(f64::from(k), f64::from(k))).find(|at| clear(&p, *at)).unwrap();
    let (from, to) = (screen(&p.h, corner.x, corner.y), screen(&p.h, b.max.x + 1.0, b.max.y + 1.0));
    p.drag(from, to, Modifiers::NONE);
    assert!(p.selected().contains(&h), "the box took it");
    assert_eq!(head(&mut p.h), n);
    // The middle of a line's longest piece.
    let d = doc(&mut p.h);
    let pieces = d.routes().values().filter(|r| r.page == p.page).flat_map(|r| r.points.windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>());
    let (a, z) = pieces.max_by(|x, y| x.0.dist(x.1).total_cmp(&y.0.dist(y.1))).unwrap();
    let from = screen(&p.h, (a.x + z.x) / 2.0, (a.y + z.y) / 2.0);
    p.hold(from, from + vec2(40.0, 40.0));
    assert_ne!(p.running().as_deref(), Some("grab"), "it is the wire's, or its number's");
    p.h.key_press(Key::Escape);
    p.h.run_steps(2);
    p.button(from + vec2(40.0, 40.0), PointerButton::Primary, false);
    assert_eq!(head(&mut p.h), n);
    // A tool that asks for a point.
    p.h.state_mut().cad.session.start("line").unwrap();
    let (from, to) = (p.on(rep, [0.0, 0.0]), p.on(rep, [15.0, 0.0]));
    p.hold(from, to);
    assert_eq!(p.running().as_deref(), Some("line"));
    p.button(to, PointerButton::Primary, false);
    p.h.key_press(Key::Escape);
    p.h.run_steps(2);
    assert_eq!(doc(&mut p.h).representations()[&rep], d.representations()[&rep]);
}

/// A symbol held, let go, and several held, for a person to look at (written only when `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn pictures_of_a_drag() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    let deltas: Deltas = std::sync::Arc::default();
    let mut p = control_page(deltas.clone());
    let (a, b) = (p.symbol(START), p.symbol(OTHER));
    let shot = |p: &mut Page, name: &str| {
        p.h.run_steps(20);
        let _ = crate::canvas::mouse::shot(&p.h, &deltas, &out.join(format!("{name}.png")));
    };
    let (from, to) = (p.on(a, [0.0, 0.0]), p.on(a, [20.0, 10.0]));
    p.hold(from, to);
    shot(&mut p, "1-held");
    p.button(to, PointerButton::Primary, false);
    shot(&mut p, "2-let-go");
    ok(&mut p.h, "u");
    let at = p.on(b, [0.0, 0.0]);
    click(&mut p.h, at);
    let both = vec![p.handle(a), p.handle(b)];
    p.h.state_mut().cad.session.set_selection(both);
    let (from, to) = (p.on(a, [0.0, 0.0]), p.on(a, [15.0, 0.0]));
    p.hold(from, to);
    shot(&mut p, "3-two-held");
    shot(&mut p, "5-held-box");
    p.button(to, PointerButton::Primary, false);
    shot(&mut p, "4-two-let-go");
}
