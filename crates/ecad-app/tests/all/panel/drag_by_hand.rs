//! What stands on a panel layout dragged with the mouse, on the demo project's +CP1: it follows as Move takes it and stays where
//! the button comes up, in one step. (See `docs/user/panel-layout.md`, "Drag it".)

use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2};
use serde_json::{Value, json};

use crate::canvas::mouse::{doc, head, screen};
use crate::common::{click, drag_with};
use crate::shell::on_the_demo::H;
use ecad_electrical::panel::geometry::item_rect;
use ecad_electrical::panel::{footprint_of, footprints};
use ecad_model::objects::panel::{Face, FacePt, PanelPlacement};
use ecad_model::{DeviceId, PageId, PageKind, PanelItemId};

struct Panel {
    _tmp: tempfile::TempDir,
    h: H,
    page: PageId,
}

/// The demo's panel layout page, with an empty rail far below its own.
fn panel() -> (Panel, PanelItemId) {
    panel_with(Default::default())
}

fn panel_with(deltas: crate::canvas::mouse::Deltas) -> (Panel, PanelItemId) {
    let (tmp, mut h) = crate::plc::counts_on_the_demo::demo(deltas);
    let d = doc(&mut h);
    let page = *d.page_order().iter().find(|p| matches!(d.pages()[p].kind, PageKind::PanelLayout { .. })).unwrap();
    h.state_mut().show_page(page).unwrap();
    let mut p = Panel { _tmp: tmp, h, page };
    let rail = p.run("rail", json!({"location": "+CP1", "from": [50, 200], "length": 400}));
    crate::common::to_panels(&mut p.h);
    p.h.state_mut().fit_sheet();
    p.h.run_steps(5);
    (p, PanelItemId::parse(rail["item"].as_str().unwrap()).unwrap())
}

impl Panel {
    fn run(&mut self, cmd: &str, params: Value) -> Value {
        let v = self.h.state_mut().cad.run(cmd, params.clone()).unwrap_or_else(|e| panic!("{cmd} {params}: {e}"));
        self.h.run_steps(3);
        v
    }

    fn at(&mut self, face: Face, x: f64, y: f64) -> Pos2 {
        let d = doc(&mut self.h);
        let enclosure = d.enclosures().values().next().unwrap();
        let q = ecad_electrical::panel::layout::layout(&d, self.page, enclosure).unwrap().to_page(face, FacePt::new(x, y)).unwrap();
        screen(&self.h, q.x, q.y)
    }

    fn place(&mut self, d: DeviceId) -> PanelPlacement {
        footprint_of(&doc(&mut self.h), d).expect("on the panel").place
    }

    /// The middle of device `d` on the screen, moved by `by` millimetres.
    fn on(&mut self, d: DeviceId, by: [f64; 2]) -> Pos2 {
        let p = self.place(d);
        self.at(p.face, p.at.x.0 + by[0], p.at.y.0 + by[1])
    }

    /// The devices on the demo's upper rail from left to right, and that rail: well clear of the empty one.
    fn on_the_rail(&mut self) -> (Vec<DeviceId>, PanelItemId) {
        let d = doc(&mut self.h);
        let mut all = footprints(&d, *d.enclosures().keys().next().unwrap());
        all.retain(|f| f.place.rail.is_some());
        all.sort_by(|a, b| a.place.at.x.0.total_cmp(&b.place.at.x.0));
        let rail = all.iter().max_by(|a, b| a.place.at.y.0.total_cmp(&b.place.at.y.0)).unwrap().place.rail.unwrap();
        all.retain(|f| f.place.rail == Some(rail));
        assert!(all.len() >= 2, "the demo's rail holds devices");
        (all.into_iter().map(|f| f.device).collect(), rail)
    }

    fn drag(&mut self, from: Pos2, to: Pos2) {
        drag_with(&mut self.h, from, to, Modifiers::NONE);
        self.h.run_steps(3);
    }

    /// [`Self::drag`] with Shift held; to where it began it is a click.
    fn with_shift(&mut self, from: Pos2, to: Pos2) {
        self.h.event(Event::ModifiersChanged(Modifiers::SHIFT));
        drag_with(&mut self.h, from, to, Modifiers::SHIFT);
        self.h.event(Event::ModifiersChanged(Modifiers::NONE));
        self.h.run_steps(3);
    }

    /// The button goes down at `from` and the pointer goes to `to` with it held.
    fn hold(&mut self, from: Pos2, to: Pos2) {
        self.h.event(Event::PointerMoved(from));
        self.h.run_steps(1);
        self.button(from, true);
        for k in 1..=4 {
            self.h.event(Event::PointerMoved(from + (to - from) * (k as f32 / 4.0)));
            self.h.run_steps(2);
        }
    }

    fn button(&mut self, pos: Pos2, pressed: bool) {
        self.h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        self.h.run_steps(3);
    }

    /// The devices and items selected.
    fn selected(&mut self) -> usize {
        use ecad_engine::project::Mapped;
        let t = self.h.state_mut();
        let selected = t.cad.session.selection();
        let (p, page) = (t.project().unwrap().clone(), self.page);
        let of = p.read(&mut t.cad.session, |p, _| {
            let map = &p.pages[&page].map;
            let of = selected.iter().filter_map(|h| if let Some(Mapped::Panel(of)) = map.get(*h) { Some(of) } else { None });
            of.collect::<std::collections::HashSet<_>>()
        });
        of.unwrap().len()
    }

    fn running(&self) -> Option<String> {
        self.h.state().cad.session.running.as_ref().map(|r| r.id.clone())
    }

    fn says(&self) -> String {
        self.h.state().shell.tools.intent.refusal.as_ref().map(|r| r.why.clone()).unwrap_or_default()
    }
}

#[test]
fn while_a_device_is_held_the_line_says_esc_puts_it_back() {
    let (mut p, _) = panel();
    let (on, _) = p.on_the_rail();
    let (from, to) = (p.on(on[0], [0.0, 0.0]), p.on(on[0], [30.0, 0.0]));
    let n = head(&mut p.h);
    p.hold(from, to);
    assert_eq!(p.running().as_deref(), Some("panelmove"));
    crate::wires::drag_by_hand::held_says_it_once(&p.h);
    p.h.key_press(Key::Escape);
    p.h.run_steps(2);
    p.button(to, false);
    assert_eq!((head(&mut p.h), p.running()), (n, None));
}

#[test]
fn a_device_is_dragged_along_its_rail_in_one_step() {
    let (mut p, _) = panel();
    let (on, rail) = p.on_the_rail();
    let k = *on.last().unwrap();
    let (before, was) = (head(&mut p.h), p.place(k));
    // The hand drifts off the line, and the device does not.
    let (from, to) = (p.on(k, [0.0, 0.0]), p.on(k, [-40.0, 8.0]));
    p.hold(from, to);
    assert_eq!(p.running().as_deref(), Some("panelmove"), "it goes as Move takes it");
    assert_eq!(head(&mut p.h), before, "nothing is recorded while it is held");
    let session = &p.h.state().cad.session;
    assert!(session.preview(session.cursor).len() >= 2, "where it lands is seen, and its rail");
    p.button(to, false);
    let now = p.place(k);
    assert_eq!(head(&mut p.h), before + 1, "one step");
    assert_eq!((now.rail, now.at.y), (Some(rail), was.at.y));
    assert!((now.at.x.0 - was.at.x.0 + 40.0).abs() <= 15.0, "{was:?} {now:?}");
    assert!(p.running().is_none());
    assert_eq!(p.h.state_mut().target_from_selection().unwrap().component, Some(k), "it is still selected");
    p.run("undo", json!({}));
    assert_eq!(p.place(k), was);
}

/// It is held anywhere, so the corner of a rail beside the pointer is no point to take.
#[test]
fn what_is_drawn_beside_the_pointer_does_not_pull_what_is_held() {
    let (mut p, _) = panel();
    p.h.state_mut().cad.session.settings.snapmode = false;
    let k = p.on_the_rail().0[0];
    // Two millimetres inside the end of the empty rail.
    let (from, to) = (p.on(k, [0.0, 0.0]), p.at(Face::Plate, 448.0, 215.5));
    p.hold(from, to);
    assert_eq!(p.running().as_deref(), Some("panelmove"));
    let t = p.h.state();
    let (pointer, taken) = (t.cad.canvas.xf.unwrap().to_world(to), t.cad.session.cursor);
    assert!(pointer.near(taken, 0.02), "the pointer is at {pointer:?} and the point taken is {taken:?}");
    p.button(to, false);
}

#[test]
fn pulled_off_its_rail_it_is_free_and_near_another_it_takes_that_one() {
    let (mut p, other) = panel();
    let k = p.on_the_rail().0[0];
    let was = p.place(k);
    // Between the two rails, clear of the trunking or not: what it lands over is for Checks to say.
    let half = (was.at.y.0 - 200.0) / 2.0;
    let (from, to) = (p.on(k, [0.0, 0.0]), p.on(k, [0.0, -half]));
    p.drag(from, to);
    let free = p.place(k);
    assert_eq!(free.rail, None, "well away from its rail it leaves it");
    assert!((free.at.y.0 - was.at.y.0 + half).abs() <= 15.0);
    let (from, to) = (p.on(k, [0.0, 0.0]), p.at(Face::Plate, 250.0, 207.0));
    p.drag(from, to);
    let now = p.place(k);
    assert_eq!((now.rail, now.at.y.0), (Some(other), 200.0), "on the middle of the rail it came near");
}

#[test]
fn esc_or_letting_go_off_the_page_puts_it_back() {
    let (mut p, _) = panel();
    let k = p.on_the_rail().0[0];
    let (before, was) = (head(&mut p.h), p.place(k));
    let (from, to) = (p.on(k, [0.0, 0.0]), p.on(k, [0.0, -120.0]));
    p.hold(from, to);
    p.h.key_press(Key::Escape);
    p.h.run_steps(2);
    assert!(p.running().is_none());
    p.h.event(Event::PointerMoved(from));
    p.h.run_steps(2);
    p.button(from, false);
    assert_eq!((head(&mut p.h), p.place(k)), (before, was.clone()));
    // Over the ribbon.
    p.drag(from, Pos2::new(from.x, 20.0));
    assert!(p.running().is_none());
    assert_eq!((head(&mut p.h), p.place(k)), (before, was));
}

#[test]
fn a_click_with_a_shaking_hand_picks_and_shift_does_not_drag() {
    let (mut p, _) = panel();
    let on = p.on_the_rail().0;
    let before = head(&mut p.h);
    let (from, away) = (p.on(on[0], [0.0, 0.0]), p.on(on[0], [0.0, -120.0]));
    p.drag(from, from + eframe::egui::vec2(3.0, 2.0));
    assert_eq!(p.h.state_mut().target_from_selection().unwrap().component, Some(on[0]));
    assert_eq!(p.selected(), 1);
    p.with_shift(from, away);
    assert!(p.running().is_none());
    assert_eq!(head(&mut p.h), before);
}

/// By a drag of one of them and by M alike; and the one pressed alone when it is not among them.
#[test]
fn several_picked_devices_go_together_in_one_step() {
    let (mut p, other) = panel();
    let on = p.on_the_rail().0;
    let (a, b) = (on[0], on[1]);
    let was = [p.place(a), p.place(b)];
    let apart = was[1].at.x.0 - was[0].at.x.0;
    for by_key in [false, true] {
        let (one, two) = (p.on(a, [0.0, 0.0]), p.on(b, [0.0, 0.0]));
        p.h.state_mut().cad.session.set_selection(Vec::new());
        click(&mut p.h, one);
        p.h.run_steps(60);
        p.with_shift(two, two);
        assert_eq!(p.selected(), 2);
        let before = head(&mut p.h);
        let to = p.on(b, [0.0, 200.0 - was[1].at.y.0]);
        if by_key {
            p.h.key_press(Key::M);
            p.h.run_steps(2);
            click(&mut p.h, two);
            p.h.run_steps(2);
            click(&mut p.h, to);
            p.h.run_steps(3);
        } else {
            p.drag(two, to);
        }
        assert_eq!(head(&mut p.h), before + 1, "one step, by its key: {by_key}");
        let now = [p.place(a), p.place(b)];
        assert!(now.iter().all(|n| n.rail == Some(other)), "both took the rail: {now:?}");
        assert!((now[1].at.x.0 - now[0].at.x.0 - apart).abs() < 1e-6, "as far apart as before");
        assert_eq!(p.selected(), 2, "both are still selected");
        p.run("undo", json!({}));
        assert_eq!([p.place(a), p.place(b)], was);
    }
    p.h.state_mut().cad.session.set_selection(Vec::new());
    let one = p.on(a, [0.0, 0.0]);
    click(&mut p.h, one);
    let (from, to) = (p.on(b, [0.0, 0.0]), p.on(b, [0.0, 200.0 - was[1].at.y.0]));
    p.drag(from, to);
    assert_eq!((p.place(a), p.place(b).rail), (was[0].clone(), Some(other)), "the one pressed, alone");
}

#[test]
fn a_rail_brings_its_devices_and_trunking_goes_by_itself() {
    let (mut p, _) = panel();
    let (on, rail) = p.on_the_rail();
    let rect = |p: &mut Panel, i: PanelItemId| item_rect(&doc(&mut p.h).panel_items()[&i].kind).unwrap();
    let r = rect(&mut p, rail);
    let trunking = doc(&mut p.h).panel_items().iter().find(|(_, it)| !it.is_rail() && item_rect(&it.kind).is_some()).map(|(i, _)| *i).unwrap();
    let was: Vec<_> = on.iter().map(|d| p.place(*d)).collect();
    let before = head(&mut p.h);
    // Past its last device.
    let end = r.x1 - 4.0;
    let (from, to) = (p.at(Face::Plate, end, r.centre().y.0), p.at(Face::Plate, end, r.centre().y.0 + 50.0));
    p.hold(from, to);
    let session = &p.h.state().cad.session;
    assert!(session.preview(session.cursor).len() > on.len(), "its devices are seen to come along");
    p.button(to, false);
    assert_eq!(head(&mut p.h), before + 1);
    let dy = rect(&mut p, rail).y0 - r.y0;
    assert!((dy - 50.0).abs() <= 15.0, "{dy}");
    for (d, was) in on.iter().zip(&was) {
        let now = p.place(*d);
        assert!((now.at.y.0 - was.at.y.0 - dy).abs() < 1e-6 && now.at.x == was.at.x && now.rail == was.rail, "{was:?} {now:?}");
    }
    p.run("undo", json!({}));

    let t = rect(&mut p, trunking);
    let (x, y) = (t.x0 + 6.0, t.centre().y.0);
    let (from, to) = (p.at(Face::Plate, x, y), p.at(Face::Plate, x, y - 40.0));
    p.drag(from, to);
    assert!((rect(&mut p, trunking).y0 - t.y0 + 40.0).abs() <= 15.0);
    assert_eq!(on.iter().map(|d| p.place(*d)).collect::<Vec<_>>(), was, "and nothing else");
}

#[test]
fn a_device_on_the_door_is_dragged_there_and_a_dimension_says_why_not() {
    let (mut p, _) = panel();
    let d = doc(&mut p.h);
    let e = d.enclosures().iter().next().map(|(_, e)| e.clone()).unwrap();
    let door = e.face(Face::DoorOutside).expect("the demo's door");
    let made = p.run("cutout", json!({"location": "+CP1", "face": "door-outside", "at": [door.width.0 / 2.0, 150], "size": "60x60"}));
    let hole = PanelItemId::parse(made["item"].as_str().unwrap()).unwrap();
    let middle = |p: &mut Panel| item_rect(&doc(&mut p.h).panel_items()[&hole].kind).unwrap().centre();
    let was = middle(&mut p);
    let (from, to) = (p.at(Face::DoorOutside, was.x.0, was.y.0), p.at(Face::DoorOutside, was.x.0 + 50.0, was.y.0 + 50.0));
    p.drag(from, to);
    let now = middle(&mut p);
    assert!((now.x.0 - was.x.0 - 50.0).abs() <= 15.0 && (now.y.0 - was.y.0 - 50.0).abs() <= 15.0, "{was:?} {now:?}");

    let at_the = |point: &str| json!({"face": {"face": "door-outside", "point": point}});
    let dimension = json!({"location": "+CP1", "face": "door-outside", "a": at_the("bottom-left"), "b": at_the("bottom-right"), "axis": "horizontal", "offset": 60});
    p.run("dimension", dimension);
    let before = head(&mut p.h);
    let (from, to) = (p.at(Face::DoorOutside, 30.0, 60.0), p.at(Face::DoorOutside, 30.0, 130.0));
    p.drag(from, to);
    assert_eq!(head(&mut p.h), before);
    assert!(p.running().is_none());
    assert!(p.says().contains("A dimension follows what it measures"), "as Move says it: {:?}", p.says());
}

/// A device held along its rail, off it and over another rail, and a rail with its devices, for a person to look at (written only
/// when `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn pictures_of_a_drag() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    let deltas: crate::canvas::mouse::Deltas = std::sync::Arc::default();
    let (mut p, _) = panel_with(deltas.clone());
    let (on, rail) = p.on_the_rail();
    let k = on[0];
    // Room to slide in.
    for d in &on[1..3] {
        p.run("removefootprint", json!({"device": d.hex()}));
    }
    let was = p.place(k);
    let r = item_rect(&doc(&mut p.h).panel_items()[&rail].kind).unwrap();
    let from = p.on(k, [0.0, 0.0]);
    let to = [
        ("along-its-rail", from, p.on(k, [45.0, 6.0])),
        ("off-its-rail", from, p.on(k, [60.0, -75.0])),
        ("onto-another-rail", from, p.at(Face::Plate, 250.0, 207.0)),
        ("a-rail-with-its-devices", p.at(Face::Plate, r.x1 - 4.0, was.at.y.0), p.at(Face::Plate, r.x1 - 4.0, was.at.y.0 - 100.0)),
    ];
    for (name, from, to) in to {
        p.hold(from, to);
        p.h.run_steps(20);
        let _ = crate::canvas::mouse::shot(&p.h, &deltas, &out.join(format!("{name}.png")));
        p.h.key_press(Key::Escape);
        p.h.run_steps(2);
        p.button(to, false);
    }
}
