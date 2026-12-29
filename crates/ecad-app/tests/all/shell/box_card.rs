//! The box a person draws for a location or a function, asked about in the tool card, on the demo project
//! (docs/user/locations.md, "Location boxes and function boxes").

use ecad_app::shell::box_card::{BOX_FOR, CORNER, DESCRIPTION, DIRECTION, LIST, SIDE};
use ecad_canvas::Input;
use ecad_electrical::locations::{LocBox, boxes_on};
use ecad_model::{BoxLabel, Compass8, PageId, TextTurn};
use eframe::egui::{Event, Key, Modifiers, PointerButton, vec2};
use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::canvas::mouse::{Deltas, screen, shot};
use crate::common::ById;
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

/// A new page with a motor's symbols on it, in view beside the card.
fn page(h: &mut H) -> PageId {
    h.state_mut().cad.session.cancel();
    let cad = &mut h.state_mut().cad;
    let v = cad.run("newpage", json!({"type": "schematic", "title": "Boxes"})).unwrap();
    let id = PageId::parse(v["page"].as_str().unwrap()).unwrap();
    h.state_mut().show_page(id).unwrap();
    h.run_steps(4);
    let cad = &mut h.state_mut().cad;
    for (symbol, x) in [("coil", 165), ("coil", 195)] {
        cad.run("place", json!({"symbol": symbol, "at": [x, 120]})).unwrap();
    }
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

/// Start `action` and draw the box round the symbols.
fn draw(h: &mut H, action: &str) {
    draw_within(h, action, 0.0);
}

/// The same box, `less` smaller at every side: a box in another one says what the devices in both have.
fn draw_within(h: &mut H, action: &str, less: f64) {
    h.state_mut().start_tool(ecad_app::commands::actions::find(action).unwrap());
    h.run_steps(4);
    click(h, 145.0 + less, 90.0 + less);
    click(h, 210.0 - less, 150.0 - less);
}

fn press(h: &mut H, id: &str) {
    h.get_by_id(id).click();
    h.run_steps(4);
}

fn typed(h: &mut H, id: &str, text: &str) {
    press(h, id);
    h.event(Event::Text(text.into()));
    h.run_steps(4);
}

fn find() -> String {
    format!("{LIST}.find")
}

fn boxes(h: &mut H, page: PageId) -> Vec<LocBox> {
    boxes_on(&doc(h), page)
}

#[test]
fn a_box_drawn_asks_in_the_card_and_enter_there_makes_it_with_its_name() {
    let (_t, mut h, _) = demo("box-card");
    let page = page(&mut h);
    let locations = ecad_electrical::locations::designations::entries(&doc(&mut h), ecad_electrical::locations::designations::Aspect::Location);
    let first = locations.first().expect("the demo has locations").designation.clone();
    draw(&mut h, "box.location");
    assert!(boxes(&mut h, page).is_empty(), "nothing is made before Enter");
    assert!(!ecad_canvas::view::framework::widget_has_keyboard(&h.ctx), "the page has the keyboard");
    h.get_by_label(&first).click();
    h.run_steps(4);
    press(&mut h, &format!("{CORNER}.bottom right"));
    press(&mut h, &format!("{SIDE}.outside"));
    press(&mut h, &format!("{DIRECTION}.vertical"));
    h.get_by_label("Enter").click();
    h.run_steps(4);
    let made = boxes(&mut h, page);
    let label = BoxLabel { anchor: Compass8::Se, rotation: TextTurn::Quarter, outside: true };
    assert_eq!((made[0].location.as_deref(), made[0].label), (Some(first.as_str()), Some(label)));
    assert!(h.state().cad.session.running.is_none(), "the tool is done");
}

#[test]
fn a_new_function_is_typed_on_the_card_with_its_description() {
    let (_t, mut h, _) = demo("box-card-new");
    let page = page(&mut h);
    draw(&mut h, "box.function");
    typed(&mut h, &find(), "=NEWPUMP");
    h.key_press(Key::Enter);
    h.run_steps(4);
    assert!(h.query_by_label_contains("New function =NEWPUMP").is_some(), "it says the function is made");
    typed(&mut h, DESCRIPTION, "Pump 9");
    h.key_press(Key::Enter);
    h.run_steps(4);
    assert!(boxes(&mut h, page).is_empty(), "Enter in a field is the field's");
    h.key_press(Key::Enter);
    h.run_steps(4);
    let made = boxes(&mut h, page);
    assert_eq!((made[0].function.as_deref(), made[0].function_description.as_deref()), (Some("=NEWPUMP"), Some("Pump 9")));
    assert_eq!(made[0].location, None);
}

/// What is typed over the page answers; Location and Function change on the card; Cancel makes nothing.
#[test]
fn the_page_keeps_the_keyboard_and_cancel_makes_nothing() {
    let (_t, mut h, _) = demo("box-card-typed");
    let page = page(&mut h);
    draw(&mut h, "box.location");
    press(&mut h, &format!("{BOX_FOR}.function"));
    h.get_by_label("Cancel").click();
    h.run_steps(4);
    assert!(boxes(&mut h, page).is_empty() && h.state().cad.session.running.is_none());
    draw(&mut h, "box.location");
    crate::canvas::mouse::type_enter(&mut h, "+TYPED");
    assert_eq!(boxes(&mut h, page)[0].location.as_deref(), Some("+TYPED"));
}

/// docs/user/locations.md, "Proposals and the conflict list".
#[test]
fn devices_with_another_function_are_asked_about_in_the_card_and_named_so() {
    use ecad_app::shell::conflicts::LIST as ASKED;
    for (w, tall) in [(1920.0, 1080.0), (1366.0, 768.0)] {
        for (action, tag, title) in [("box.function", "=OTHER", "Another function"), ("box.location", "+OTHER", "Another location")] {
            let (_t, mut h, _) = demo("box-card-conflicts");
            h.set_size(vec2(w, tall));
            page(&mut h);
            for (had, less) in [(tag.replace("OTHER", "FIRST"), 0.0), (tag.to_string(), 5.0)] {
                draw_within(&mut h, action, less);
                crate::canvas::mouse::type_enter(&mut h, &had);
            }
            h.run_steps(6);
            assert!(h.query_by_label(title).is_some(), "{title} in the card's head");
            let list = h.get_by_id(ASKED).rect();
            let slots = h.state().shell.slots.unwrap();
            assert!(slots.clear().contains_rect(list), "{list:?} clear of the ribbon and the panels: {:?}", slots.clear());
            let card = h.state().shell.tools.card.rect.expect("the tool card has it");
            assert!(card.contains_rect(list));
            let before = doc(&mut h);
            h.get_by_label("Move all").click();
            h.run_steps(4);
            assert!(h.state().shell.tools.card.rect.is_none(), "answered");
            assert_ne!(doc(&mut h).devices(), before.devices(), "they have the box's now");
        }
    }
}

/// The pictures of the card, for a person to look at (written only when `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn pictures_of_the_box_card() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    for (w, tall) in [(1920.0, 1080.0), (1366.0, 768.0)] {
        let deltas: Deltas = std::sync::Arc::default();
        let (_t, mut h) = crate::plc::counts_on_the_demo::demo(deltas.clone());
        h.set_size(vec2(w, tall));
        h.state_mut().shell.state.theme = ecad_app::shell::theme::Choice::One(ecad_widgets::Theme::DARK);
        page(&mut h);
        let take = |h: &H, name: &str| drop(shot(h, &deltas, &out.join(format!("{name}-{w}x{tall}.png"))));
        draw(&mut h, "box.location");
        take(&h, "1-box-drawn-card-asks");
        typed(&mut h, &find(), "+YARD");
        take(&h, "2-new-location-typed");
        h.key_press(Key::Enter);
        h.run_steps(4);
        typed(&mut h, DESCRIPTION, "Pump yard");
        take(&h, "3-new-location-described");
        press(&mut h, &format!("{CORNER}.top right"));
        press(&mut h, &format!("{SIDE}.outside"));
        press(&mut h, &format!("{DIRECTION}.vertical"));
        take(&h, "4-name-outside-and-vertical");
        h.state_mut().cad.session.input(Input::Enter).unwrap();
        h.run_steps(20);
        take(&h, "5-box-made-in-properties");
        h.state_mut().cad.session.undo().unwrap();
        h.run_steps(6);
        draw(&mut h, "box.function");
        take(&h, "6-function-box");
        crate::canvas::mouse::type_enter(&mut h, "=OTHER");
        h.run_steps(6);
        draw_within(&mut h, "box.function", 5.0);
        crate::canvas::mouse::type_enter(&mut h, "=THIRD");
        h.run_steps(6);
        take(&h, "7-devices-with-another-function");
        h.state_mut().cad.session.cancel();
    }
}
