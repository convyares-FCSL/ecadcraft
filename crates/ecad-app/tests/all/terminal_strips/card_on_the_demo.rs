//! Terminal's lines in the tool card, on the demo project (docs/user/terminal-strips.md, "Place terminal blocks").

use ecad_app::shell::terminal_card::{NUMBER, STRIP, TYPES};
use ecad_canvas::Input;
use ecad_engine::terminal_strips::next::{Choice, Onto};
use ecad_model::{Document, PageId};
use eframe::egui::{Event, Key, Modifiers, PointerButton, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};

use crate::canvas::mouse::{Deltas, screen, shot};
use crate::common::ById;
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, p: Value) -> Value {
    let r = h.state_mut().cad.run(id, p.clone()).unwrap_or_else(|e| panic!("{id} {p}: {e}"));
    h.run_steps(2);
    r
}

/// A new page with four wires down it, clear of the card.
fn wires(h: &mut H) {
    h.state_mut().cad.session.cancel();
    let v = run(h, "newpage", json!({"type": "schematic", "title": "Terminals"}));
    h.state_mut().show_page(PageId::parse(v["page"].as_str().unwrap()).unwrap()).unwrap();
    h.run_steps(4);
    for x in [150, 170, 190, 210] {
        run(h, "wire", json!({"points": [[x, 60], [x, 180]]}));
    }
    run(h, "zoom", json!({"mode": "window", "p1": [20, 40], "p2": [300, 200]}));
    h.run_steps(20);
}

fn start(h: &mut H, action: &str) {
    h.state_mut().start_tool(ecad_app::commands::actions::find(action).unwrap());
    h.run_steps(4);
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

fn space(h: &mut H) {
    let pressed = |pressed| Event::Key { key: Key::Space, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
    let events = &mut h.input_mut().events;
    events.extend([pressed(true), Event::Text(" ".into()), pressed(false)]);
    h.run_steps(4);
}

fn choice(h: &mut H) -> Choice {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.defaults.terminals.clone()).unwrap()
}

/// Type `text` into the card's box `id`, and Enter.
fn fill(h: &mut H, id: &str, text: &str) {
    h.get_by_id(id).click();
    h.run_steps(3);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.event(Event::Text(text.into()));
    h.run_steps(3);
    h.key_press(Key::Enter);
    h.run_steps(4);
}

fn value(h: &H, id: &str) -> String {
    h.get_by_id(id).accesskit_node().value().unwrap_or_default()
}

/// The numbers on the strip tagged `tag`, in order along the rail.
fn on_strip(d: &Document, tag: &str) -> Vec<String> {
    let c = ecad_electrical::devices::tags::device_named(d, tag).unwrap();
    let strip = d.devices()[&c].device_type.as_strip().unwrap();
    strip.blocks().map(|(_, b)| b.label.to_string()).collect()
}

#[test]
fn a_type_and_a_new_strip_are_chosen_on_the_card_and_placed_at_clicks() {
    let (_t, mut h, _) = demo("terminal-card");
    wires(&mut h);
    start(&mut h, "place.terminal_block");
    assert!(!choice(&mut h).across, "one at each click");
    h.get_by_id("ecad.terminal.type.terminal_block_disconnect").click();
    h.run_steps(3);
    assert_eq!(choice(&mut h).ty.offer, "DIS");
    fill(&mut h, STRIP, "-X77");
    assert_eq!(choice(&mut h).strip, Onto::New(Some("-X77".into())));
    assert!(h.query_by_label_contains("New strip -X77").is_some(), "it says the strip is made");
    assert!(h.state().cad.session.running.is_some(), "Enter in the box is the box's");
    assert_eq!(value(&h, NUMBER), "1");
    click(&mut h, 150.0, 120.0);
    assert_eq!(value(&h, NUMBER), "2", "the next number");
    fill(&mut h, NUMBER, "9");
    click(&mut h, 170.0, 120.0);
    assert_eq!(value(&h, NUMBER), "10");
    assert_eq!(on_strip(&doc(&mut h), "-X77"), ["1", "9"]);
    // The next time it starts there, in the next session too.
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(h.state().cad.session.running.is_none());
    let kept = h.state().shell.state.terminal.clone();
    assert_eq!(kept.terminal_type, "terminal_block_disconnect");
    let next: ecad_app::shell::state::ShellState = serde_json::from_str(&serde_json::to_string(&h.state().shell.state).unwrap()).unwrap();
    assert_eq!(next.terminal, kept);
    start(&mut h, "place.terminal_block");
    assert_eq!((value(&h, STRIP).as_str(), choice(&mut h).ty.offer), ("-X77", "DIS"));
}

#[test]
fn space_changes_between_one_terminal_and_a_line_across_wires() {
    let (_t, mut h, _) = demo("terminal-card");
    wires(&mut h);
    start(&mut h, "place.terminal_block");
    fill(&mut h, STRIP, "-X78");
    space(&mut h);
    assert!(choice(&mut h).across);
    space(&mut h);
    assert!(!choice(&mut h).across, "and back");
    space(&mut h);
    click(&mut h, 140.0, 120.0);
    click(&mut h, 220.0, 120.0);
    assert_eq!(on_strip(&doc(&mut h), "-X78"), ["1", "2", "3", "4"]);
    // The other button of the group starts with the line.
    start(&mut h, "place.terminal_blocks");
    assert!(choice(&mut h).across);
}

#[test]
fn what_is_typed_over_the_page_answers_the_prompt_and_shows_on_the_card() {
    let (_t, mut h, _) = demo("terminal-card");
    wires(&mut h);
    start(&mut h, "place.terminal_block");
    assert!(!ecad_canvas::view::framework::widget_has_keyboard(&h.ctx), "the page has the keyboard");
    for answer in ["-X79", "x3B", "2", "5"] {
        crate::canvas::mouse::type_enter(&mut h, answer);
    }
    let c = choice(&mut h);
    assert_eq!((c.strip, c.ty.offer, c.level, c.position.as_deref()), (Onto::New(Some("-X79".into())), "x3B", Some(2), Some("5")));
    assert_eq!((value(&h, STRIP).as_str(), value(&h, NUMBER).as_str()), ("-X79", "5"));
    // A type of several levels is in the list, by its full name.
    assert_eq!(h.get_by_id(TYPES).accesskit_node().value().as_deref(), Some("Three-level terminal, bridged"));
    assert!(h.query_by_label_contains("x3B").is_none());
    h.state_mut().cad.session.input(Input::Cancel).unwrap();
}

/// The pictures of the card, for a person to look at (written only when `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn pictures_of_the_terminal_card() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    for (w, tall) in [(1920.0, 1080.0), (1366.0, 768.0)] {
        let deltas: Deltas = std::sync::Arc::default();
        let (_t, mut h) = crate::plc::counts_on_the_demo::demo(deltas.clone());
        h.set_size(vec2(w, tall));
        h.state_mut().shell.state.theme = ecad_app::shell::theme::Choice::One(ecad_widgets::Theme::DARK);
        wires(&mut h);
        let take = |h: &H, name: &str| drop(shot(h, &deltas, &out.join(format!("{name}-{w}x{tall}.png"))));
        let point = |h: &mut H, x: f64, y: f64| {
            let at = screen(h, x, y);
            h.event(Event::PointerMoved(at));
            h.run_steps(6);
        };
        start(&mut h, "place.terminal_block");
        click(&mut h, 150.0, 120.0);
        point(&mut h, 170.0, 120.0);
        take(&h, "1-one-terminal");
        space(&mut h);
        click(&mut h, 160.0, 100.0);
        point(&mut h, 220.0, 100.0);
        take(&h, "2-line-across-wires");
        space(&mut h);
        h.get_by_id(STRIP).click();
        h.run_steps(3);
        h.key_press_modifiers(Modifiers::COMMAND, Key::A);
        h.event(Event::Text("-X33".into()));
        h.run_steps(6);
        take(&h, "3-new-strip-typed");
        h.key_press(Key::Enter);
        h.run_steps(3);
        h.get_by_id(TYPES).click();
        h.run_steps(8);
        take(&h, "4-all-types-open");
        h.get_by_label("Sensor terminal, two decks").click();
        h.run_steps(8);
        point(&mut h, 190.0, 120.0);
        take(&h, "5-several-levels");
        h.state_mut().cad.session.cancel();
        h.run_steps(3);
        h.state_mut().cad.session.start("text").unwrap();
        h.state_mut().cad.session.input(Input::Keyword("Justify".into())).unwrap();
        h.run_steps(6);
        take(&h, "6-more-than-four-options");
        h.get_by_id("ecad.tool_card.options").click();
        h.run_steps(8);
        take(&h, "7-options-open");
    }
}
