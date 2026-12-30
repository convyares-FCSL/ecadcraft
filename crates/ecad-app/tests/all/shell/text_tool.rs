//! Text by hand on the demo (docs/user/drawing.md, "Tools and prompts"): a click, then the words, at the size of the project's
//! Free text style; and what Esc says on the line over the page.

use ecad_model::{ItemKind, PageId, Primitive};
use eframe::egui::{Event, Key, Modifiers, PointerButton};
use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::canvas::mouse::{head, screen};
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn new_page(h: &mut H) -> PageId {
    let v = h.state_mut().cad.run("newpage", json!({"type": "schematic", "title": "Words"})).unwrap();
    let page = PageId::parse(v["page"].as_str().unwrap()).unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(4);
    page
}

fn click(h: &mut H, x: f64, y: f64) {
    let pos = screen(h, x, y);
    h.event(Event::PointerMoved(pos));
    h.run_steps(2);
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(2);
    }
    // Longer than a double-click's time.
    h.run_steps(30);
}

/// Text from the keyboard, as a person starts it.
fn press_t(h: &mut H) {
    let pressed = |pressed| Event::Key { key: Key::T, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
    h.input_mut().events.extend([pressed(true), Event::Text("t".into()), pressed(false)]);
    h.run_steps(4);
    assert!(h.state().cad.session.prompt_text().contains("start point of text"), "{}", h.state().cad.session.prompt_text());
}

fn words(h: &mut H, text: &str) {
    h.event(Event::Text(text.into()));
    h.run_steps(2);
}

/// The texts drawn on `page`: words, height and turn.
fn texts(h: &mut H, page: PageId) -> Vec<(String, f64, f64)> {
    let d = doc(h);
    let of = d.items().values().filter(|i| i.page == page);
    of.filter_map(|i| match &i.kind {
        ItemKind::Primitive(Primitive::Text { value, height, rotation, .. }) => Some((value.clone(), *height, rotation.0)),
        _ => None,
    })
    .collect()
}

#[test]
fn a_click_starts_a_text_and_the_words_follow_at_the_projects_size() {
    let (_t, mut h, _) = demo("text-tool");
    let page = new_page(&mut h);
    // The pointer over the page: the keys are the page's.
    let over = screen(&h, 100.0, 150.0);
    h.event(Event::PointerMoved(over));
    h.run_steps(2);
    press_t(&mut h);
    click(&mut h, 100.0, 150.0);
    assert!(h.state().cad.canvas.words.is_some(), "the words are typed at once: {}", h.state().cad.session.prompt_text());
    words(&mut h, "Supply from");
    h.key_press(Key::Enter);
    h.run_steps(2);
    words(&mut h, "the old panel");
    let before = head(&mut h);
    h.key_press_modifiers(Modifiers { ctrl: true, command: true, ..Modifiers::NONE }, Key::Enter);
    h.run_steps(3);
    assert_eq!(texts(&mut h, page), [("Supply from\nthe old panel".to_string(), 2.0, 0.0)]);
    assert_eq!(head(&mut h), before + 1, "one step to undo");
    assert!(h.state().cad.session.running.is_none());
    // Esc while typing leaves nothing behind.
    press_t(&mut h);
    click(&mut h, 100.0, 100.0);
    words(&mut h, "Not this");
    assert!(h.state().intent_text().ends_with("Esc leave the words out"), "{}", h.state().intent_text());
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(h.state().cad.session.running.is_none() && h.state().cad.canvas.words.is_none());
    assert_eq!((texts(&mut h, page).len(), head(&mut h)), (1, before + 1));
    // The size is the setting's; one an agent gives is its own.
    h.state_mut().cad.run("textstyle", json!({"kinds": [{"kind": "free", "height": 3.5}]})).unwrap();
    press_t(&mut h);
    click(&mut h, 100.0, 100.0);
    words(&mut h, "Larger");
    click(&mut h, 200.0, 200.0);
    h.state_mut().cad.run("text", json!({"at": [50, 50], "text": "Given", "height": 5, "rotation": 90})).unwrap();
    let all = texts(&mut h, page);
    assert!(all.contains(&("Larger".into(), 3.5, 0.0)), "{all:?}");
    assert!(all.iter().any(|(w, height, turn)| w == "Given" && *height == 5.0 && (turn - std::f64::consts::FRAC_PI_2).abs() < 1e-9), "{all:?}");
}

/// The size new texts start at is changed with the other text sizes.
#[test]
fn free_text_is_among_the_text_sizes_of_the_settings() {
    let (_t, mut h, _) = demo("text-size");
    h.state_mut().open_project_popout(ecad_app::settings::sheets::Popout::Settings);
    h.run_steps(3);
    let text = h.state().dialogs.project_props.as_ref().unwrap().text.as_ref().unwrap();
    let free = text.rows.iter().find(|r| r.kind == ecad_model::look::TextKind::Free).expect("a row for it");
    assert_eq!(free.height, "2");
}

/// The line over the page says what the next Esc does, and it does that.
#[test]
fn the_line_says_whether_esc_takes_back_a_step_or_finishes() {
    let (_t, mut h, _) = demo("esc-says");
    new_page(&mut h);
    let says = |h: &H, words: &str| {
        let line = h.state().intent_text();
        assert!(line.ends_with(&format!("Esc {words}")), "{words}: {line}");
        assert!(h.query_by_label(words).is_some(), "{words} is on the screen");
    };
    h.state_mut().cad.session.start("wire").unwrap();
    h.run_steps(3);
    says(&h, "finish");
    click(&mut h, 100.0, 150.0);
    click(&mut h, 140.0, 150.0);
    for _ in 0..2 {
        says(&h, "one step back");
        h.key_press(Key::Escape);
        h.run_steps(3);
        assert!(h.state().cad.session.running.is_some(), "Wire still runs");
    }
    says(&h, "finish");
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(h.state().cad.session.running.is_none());
}

/// Text while it is typed, for a person to look at (written only when `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn pictures_of_a_text_being_typed() {
    if crate::pages::project_panel::shots().is_none() {
        return;
    }
    let deltas = crate::canvas::mouse::Deltas::default();
    let (_t, mut h) = crate::plc::counts_on_the_demo::demo(deltas.clone());
    h.set_size(eframe::egui::vec2(1920.0, 1080.0));
    let page = doc(&mut h).page_order()[2];
    h.state_mut().show_page(page).unwrap();
    h.run_steps(4);
    let over = screen(&h, 180.0, 180.0);
    h.event(Event::PointerMoved(over));
    h.run_steps(2);
    press_t(&mut h);
    let take = |h: &H, name: &str| drop(crate::pages::project_panel::take(h, &deltas, name));
    take(&h, "1-place.png");
    click(&mut h, 180.0, 180.0);
    words(&mut h, "Set the timer to 5 s");
    take(&h, "2-typing.png");
    click(&mut h, 260.0, 120.0);
    take(&h, "3-done.png");
}
