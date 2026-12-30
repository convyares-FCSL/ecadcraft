//! A cable drawn is asked about in the tool card, on the demo project
//! (docs/user/cables.md, "Make a cable with a slash").

use ecad_app::shell::cable_card::{COLOUR, DONT_ASK, LENGTH, NEW_TYPE, TAG, TYPE, WIRE, WRONG};
use ecad_model::connectivity::derive::connection_point_position;
use ecad_model::{Cable, CableId, DeviceId, PageId, Pt};
use eframe::egui::{Event, Key, Modifiers, PointerButton, vec2};
use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::canvas::mouse::{Deltas, head, screen, shot, type_enter};
use crate::common::ById;
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

const FOUR: &str = "H07RN-F 4G1.5";

/// A coil placed at `x`, `y`: where its connection points are.
fn coil(h: &mut H, page: PageId, x: usize, y: i32) -> Vec<Pt> {
    let v = h.state_mut().cad.run("place", json!({"symbol": "coil", "at": [x, y]})).unwrap();
    let k = DeviceId::parse(v["device"].as_str().unwrap()).unwrap();
    let d = doc(h);
    d.connection_points_of(k).filter_map(|(t, _)| connection_point_position(&d, page, t)).collect()
}

/// A new page with `wires` upright wires between coils, numbered 101 on, in view beside the card.
fn page(h: &mut H, wires: usize) -> PageId {
    h.state_mut().cad.session.cancel();
    let cad = &mut h.state_mut().cad;
    let v = cad.run("newpage", json!({"type": "schematic", "title": "Cables"})).unwrap();
    let id = PageId::parse(v["page"].as_str().unwrap()).unwrap();
    h.state_mut().show_page(id).unwrap();
    h.run_steps(4);
    for i in 0..wires {
        let x = 150 + 15 * i;
        let coils: Vec<Vec<Pt>> = [80, 160].iter().map(|y| coil(h, id, x, *y)).collect();
        // The two points that face each other.
        let pairs = coils[0].iter().flat_map(|a| coils[1].iter().map(move |b| (*a, *b)));
        let (a, b) = pairs.min_by(|p, q| p.0.dist(p.1).total_cmp(&q.0.dist(q.1))).unwrap();
        let cad = &mut h.state_mut().cad;
        let w = cad.run("wire", json!({"points": [[a.x, a.y], [b.x, b.y]]})).unwrap();
        cad.run("wirenumber", json!({"wire": w["wire"], "value": format!("{}", 101 + i)})).unwrap();
    }
    let cad = &mut h.state_mut().cad;
    cad.run("zoom", json!({"mode": "window", "p1": [-2, 40], "p2": [278, 200]})).unwrap();
    h.run_steps(20);
    id
}

fn click(h: &mut H, x: f64, y: f64) {
    let at = screen(h, x, y);
    h.event(Event::PointerMoved(at));
    h.run_steps(2);
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(2);
    }
    h.run_steps(30);
}

/// Draw a cable across the `wires` of the page.
fn draw(h: &mut H, wires: usize) {
    h.state_mut().start_tool(ecad_app::commands::actions::find("cable.slash").unwrap());
    h.run_steps(4);
    click(h, 142.0, 119.0);
    click(h, 143.0 + 15.0 * wires as f64, 122.0);
}

fn press(h: &mut H, id: &str) {
    h.get_by_id(id).click();
    h.run_steps(4);
}

/// Replace what stands in box `id`; Enter there is the box's own.
fn typed(h: &mut H, id: &str, text: &str) {
    press(h, id);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.event(Event::Text(text.into()));
    h.run_steps(4);
    h.key_press(Key::Enter);
    h.run_steps(4);
}

fn pick(h: &mut H, id: &str, words: &str) {
    press(h, id);
    h.get_all_by_label(words).last().unwrap().click();
    h.run_steps(6);
}

fn cables(h: &mut H) -> Vec<CableId> {
    doc(h).cables().keys().copied().collect()
}

fn made(h: &mut H, before: &[CableId]) -> Cable {
    let d = doc(h);
    let new: Vec<&Cable> = d.cables().iter().filter(|(k, _)| !before.contains(k)).map(|(_, c)| c).collect();
    assert_eq!(new.len(), 1, "one cable is made");
    new[0].clone()
}

/// The core of `c` that takes the wire numbered `number`.
fn core_of(h: &mut H, c: &Cable, number: &str) -> Option<String> {
    let d = doc(h);
    let on = |w| d.wires().get(&w).and_then(|w| w.number_text().map(str::to_string)).is_some_and(|n| n == number);
    c.cores.iter().find(|m| m.wire().is_some_and(on)).and_then(|m| m.label_str().map(str::to_string))
}

#[test]
fn a_cable_drawn_over_three_wires_is_made_as_answered_and_one_undo_takes_it_away() {
    let (_t, mut h, _) = demo("cable-card");
    page(&mut h, 3);
    let (before, was) = (cables(&mut h), head(&mut h));
    draw(&mut h, 3);
    assert_eq!((cables(&mut h), head(&mut h)), (before.clone(), was), "nothing is written before Enter");
    assert!(!ecad_canvas::view::framework::widget_has_keyboard(&h.ctx), "the page has the keyboard");
    typed(&mut h, TAG, "-W77");
    pick(&mut h, TYPE, FOUR);
    assert!((0..4).all(|i| h.query_by_id(&format!("{WIRE}.{i}")).is_some()), "all four cores on one page of the card");
    typed(&mut h, LENGTH, "12.5");
    // Core 1 takes the wire of core 3, which takes core 1's.
    pick(&mut h, &format!("{WIRE}.0"), "103");
    assert_eq!(head(&mut h), was, "the answers are written with the cable");
    h.get_by_label("Enter").click();
    h.run_steps(6);
    assert_eq!(head(&mut h), was + 1, "the drawing and the answers are one step");
    let c = made(&mut h, &before);
    assert_eq!(c.tag(), Some("-W77"));
    let k = *cables(&mut h).iter().find(|k| !before.contains(k)).unwrap();
    let read = |d: &ecad_model::Document, f| ecad_electrical::cables::read(d, k, f);
    let d = doc(&mut h);
    assert_eq!(read(&d, ecad_electrical::cables::CableField::Length).as_deref(), Some("12.5"));
    assert_eq!(
        c.cable_type.as_ref().map(|t| ecad_model::registry::styles::name(&d, &ecad_electrical::styles::cable::CATALOGUE, t)).as_deref(),
        Some(FOUR)
    );
    let on: Vec<_> = ["101", "102", "103"].iter().map(|n| core_of(&mut h, &c, n)).collect();
    assert_eq!(on, [Some("3".into()), Some("2".into()), Some("1".into())]);
    assert_eq!(c.cores.len(), 4, "the core left over is spare");
    h.state_mut().cad.session.undo().unwrap();
    h.run_steps(4);
    assert_eq!(cables(&mut h), before, "one undo");
}

#[test]
fn cancel_and_esc_take_the_drawn_cable_away() {
    let (_t, mut h, _) = demo("cable-card-cancel");
    page(&mut h, 3);
    let was = head(&mut h);
    draw(&mut h, 3);
    h.get_by_label("Cancel").click();
    h.run_steps(6);
    assert!(h.state().cad.session.running.is_none());
    draw(&mut h, 3);
    h.key_press(Key::Escape);
    h.run_steps(6);
    assert!(h.state().cad.session.running.is_none());
    assert_eq!(head(&mut h), was, "nothing was written");
}

#[test]
fn what_is_wrong_is_said_and_the_card_stays_open() {
    let (_t, mut h, _) = demo("cable-card-wrong");
    page(&mut h, 4);
    let (before, was) = (cables(&mut h), head(&mut h));
    draw(&mut h, 4);
    typed(&mut h, TAG, "-W01");
    assert!(h.query_by_id(WRONG).is_some(), "the taken name is said before Enter");
    h.get_by_label("Enter").click();
    h.run_steps(6);
    assert!(h.state().cad.session.running.is_some() && head(&mut h) == was, "it goes on asking");
    typed(&mut h, TAG, "-W78");
    assert!(h.query_by_id(WRONG).is_none());
    // A new type by its name, with fewer cores than wires, then with enough.
    pick(&mut h, TYPE, "New type…");
    typed(&mut h, NEW_TYPE, "H07RN-F 3G1.5");
    assert!(h.query_by_id(WRONG).is_some(), "three cores for four wires");
    typed(&mut h, NEW_TYPE, "H07RN-F 7G1.5");
    assert!(h.query_by_id(WRONG).is_none());
    // The page has the keyboard again: Enter there takes it.
    h.key_press(Key::Enter);
    h.run_steps(6);
    let c = made(&mut h, &before);
    assert_eq!((c.tag(), c.cores.len()), (Some("-W78"), 7));
}

#[test]
fn with_the_question_off_a_cable_is_drawn_with_the_next_tag() {
    let (_t, mut h, _) = demo("cable-card-off");
    page(&mut h, 3);
    draw(&mut h, 3);
    press(&mut h, DONT_ASK);
    assert!(!h.state().shell.state.ask_cable, "it is the person's setting");
    h.get_by_label("Cancel").click();
    h.run_steps(6);
    let before = cables(&mut h);
    draw(&mut h, 3);
    assert!(h.state().cad.session.running.is_none(), "nothing is asked");
    let c = made(&mut h, &before);
    assert!(c.tag().is_some() && c.cores.len() == 3);
}

#[test]
fn a_name_typed_over_the_page_is_the_cables() {
    let (_t, mut h, _) = demo("cable-card-typed");
    page(&mut h, 3);
    let before = cables(&mut h);
    draw(&mut h, 3);
    type_enter(&mut h, "-W79");
    assert_eq!(made(&mut h, &before).tag(), Some("-W79"));
}

/// A core's colour is picked on the card (docs/user/wires.md, "Choosing a colour"): it is that core's own, the others keep
/// the cable type's, and another type starts from its own colours.
#[test]
fn a_core_takes_the_colour_picked_for_it() {
    let (_t, mut h, _) = demo("cable-card-colour");
    page(&mut h, 3);
    let before = cables(&mut h);
    draw(&mut h, 3);
    pick(&mut h, TYPE, FOUR);
    let id = |i: usize, part: &str| format!("{COLOUR}.{i}{part}");
    press(&mut h, &id(1, ""));
    for part in [".1.WH", ".2.BU", ".3.RD", ".own"] {
        press(&mut h, &id(1, part));
    }
    h.key_press(Key::Enter);
    h.run_steps(20);
    let c = made(&mut h, &before);
    let own: Vec<Option<String>> = c.cores.iter().map(|m| m.colours.as_ref().map(ToString::to_string)).collect();
    assert_eq!(own[..3], [None, Some("WH/BU/RD".to_string()), None], "the second core alone");
}

/// The pictures of the card and of a printed page, for a person to look at (written only when `ECAD_TESTER_SHOTS` names a
/// folder).
#[test]
fn pictures_of_the_cable_card() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    for (w, tall) in [(1920.0, 1080.0), (1366.0, 768.0)] {
        let deltas: Deltas = std::sync::Arc::default();
        let (_t, mut h) = crate::plc::counts_on_the_demo::demo(deltas.clone());
        h.set_size(vec2(w, tall));
        h.state_mut().shell.state.theme = ecad_app::shell::theme::Choice::One(ecad_widgets::Theme::DARK);
        page(&mut h, 4);
        let take = |h: &H, name: &str| drop(shot(h, &deltas, &out.join(format!("{name}-{w}x{tall}.png"))));
        draw(&mut h, 4);
        take(&h, "1-cable-just-drawn");
        pick(&mut h, TYPE, FOUR);
        typed(&mut h, LENGTH, "12.5");
        take(&h, "2-type-and-length-chosen");
        typed(&mut h, TAG, "-W01");
        take(&h, "3-name-taken");
        typed(&mut h, TAG, "-W77");
        h.key_press(Key::Enter);
        h.run_steps(20);
        take(&h, "4-cable-made");
        if w > 1900.0 {
            for colour in ["colour", "mono"] {
                let path = out.join(format!("5-printed-{colour}.pdf"));
                let scope = json!({"pages": "11"});
                h.state_mut().cad.run("printbook", json!({"path": path.to_string_lossy(), "scope": scope, "colour": colour})).unwrap();
            }
        }
    }
}
