//! docs/user/references.md, "Add a reference": two wire ends on two pages joined from the card, one that waits found in
//! its list, and what each arrow shows. `ECAD_TESTER_SHOTS` takes the pictures.

use ecad_app::shell::reference_card::{DESCRIPTION, WHAT};
use ecad_electrical::references::waiting;
use ecad_model::PageId;
use eframe::egui::{Event, Key, Modifiers, PointerButton, vec2};
use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::canvas::mouse::{Deltas, screen, shot};
use crate::common::{ById, press};
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

const UPPER: f64 = 140.0;
const LOWER: f64 = 100.0;

/// A page with two coils, a line from the top of each to the right, open at its end: one at [`UPPER`] and one at [`LOWER`].
fn page(h: &mut H, title: &str, potential: Option<&str>) -> PageId {
    let cad = &mut h.state_mut().cad;
    cad.session.cancel();
    let v = cad.run("newpage", json!({"type": "schematic", "title": title})).unwrap();
    let id = PageId::parse(v["page"].as_str().unwrap()).unwrap();
    show(h, id);
    for y in [UPPER, LOWER] {
        let cad = &mut h.state_mut().cad;
        cad.run("place", json!({"symbol": "coil", "at": [130, y - 5.0]})).unwrap();
        cad.run("wire", json!({"points": [[130, y], [190, y]], "potential": potential})).unwrap();
    }
    let ends = ecad_model::connectivity::derive::connection_point_positions(&doc(h), id);
    assert!(
        [UPPER, LOWER].iter().all(|y| ends.iter().any(|(_, _, p)| p.dist(ecad_model::Pt::new(130.0, *y)) < 1e-6)),
        "the lines start at points: {ends:?}"
    );
    look(h);
    id
}

fn look(h: &mut H) {
    h.state_mut().cad.run("zoom", json!({"mode": "window", "p1": [60, 60], "p2": [260, 170]})).unwrap();
    h.run_steps(20);
}

fn show(h: &mut H, page: PageId) {
    h.state_mut().show_page(page).unwrap();
    h.run_steps(8);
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

fn typed(h: &mut H, id: &str, text: &str) {
    h.get_by_id(id).click();
    h.run_steps(4);
    h.event(Event::Text(text.into()));
    h.run_steps(4);
    h.key_press(Key::Enter);
    h.run_steps(4);
}

fn arrows(h: &mut H) -> usize {
    doc(h).aids().values().filter(|a| a.kind() == ecad_model::AidKind::Continuation).count()
}

/// The whole way, `take` taking a picture at each step.
fn join(h: &mut H, take: &dyn Fn(&H, &str)) -> [PageId; 2] {
    let far = page(h, "Power supplies", Some("24V"));
    let here = page(h, "Pump control", Some("24V"));
    let before = arrows(h);

    press(h, "Add Reference");
    h.get_by_id(&format!("{WHAT}.join two ends")).click();
    h.run_steps(4);
    typed(h, DESCRIPTION, "TO PSU");
    click(h, 170.0, UPPER);
    assert_eq!(arrows(h), before, "nothing is made before the other end is known");
    take(h, "1-first-end-chosen");
    show(h, far);
    look(h);
    assert!(h.state().cad.session.running.is_some(), "the tool goes on over the page change");
    typed(h, DESCRIPTION, "FROM PUMP CONTROL");
    click(h, 170.0, UPPER);
    assert_eq!(arrows(h), before + 2);
    h.state_mut().cad.session.cancel();
    take(h, "2-the-other-end");
    h.state_mut().cad.session.cmdline("u").unwrap();
    h.run_steps(6);
    assert_eq!(arrows(h), before, "one undo takes both");
    h.state_mut().cad.session.cmdline("redo").unwrap();

    // One end alone, on the other wire of this page.
    press(h, "Add Reference");
    h.get_by_id(&format!("{WHAT}.one end")).click();
    h.run_steps(4);
    typed(h, DESCRIPTION, "TO PUMP 2");
    click(h, 170.0, LOWER);
    let waits: Vec<_> = waiting::all(&doc(h)).into_iter().filter(|w| w.page == far).collect();
    assert_eq!(waits.iter().map(|w| w.description.as_str()).collect::<Vec<_>>(), ["TO PUMP 2"]);
    h.state_mut().cad.session.cancel();
    take(h, "3-one-waits");

    // Found in the list, on the page where it goes on.
    show(h, here);
    look(h);
    press(h, "Add Reference");
    h.get_by_id(&format!("{WHAT}.join two ends")).click();
    h.run_steps(4);
    click(h, 170.0, LOWER);
    take(h, "4-the-ends-that-wait");
    h.query_all_by_label(&waits[0].words()).next().expect("its row in the list").click();
    h.run_steps(8);
    assert!(waiting::all(&doc(h)).iter().all(|w| w.page != far), "joined");
    h.state_mut().cad.session.cancel();
    take(h, "5-both-joined");
    [far, here]
}

#[test]
fn two_ends_on_two_pages_are_joined_from_the_card_and_one_that_waits_is_found_in_its_list() {
    let (_t, mut h, _) = demo("join-references");
    join(&mut h, &|_, _| {});
}

/// The pictures of each step, for a person to look at (written only when `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn pictures_of_joining_references() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    for (w, tall) in [(1920.0, 1080.0), (1366.0, 768.0)] {
        let deltas: Deltas = std::sync::Arc::default();
        let (_t, mut h) = crate::plc::counts_on_the_demo::demo(deltas.clone());
        h.set_size(vec2(w, tall));
        h.state_mut().shell.state.theme = ecad_app::shell::theme::Choice::One(ecad_widgets::Theme::DARK);
        let pages = join(&mut h, &|h, name| drop(shot(h, &deltas, &out.join(format!("{name}-{w}x{tall}.png")))));
        let d = doc(&mut h);
        let number = |p: PageId| ecad_electrical::references::cables::page_number_words(&d, p).replace("page ", "");
        let scope = json!({"pages": pages.map(number).join(", ")});
        h.state_mut().cad.run("printbook", json!({"path": out.join("6-printed.pdf"), "scope": scope, "colour": "colour"})).unwrap();
    }
}
