//! A selector that goes back by itself, set in the form and worked with the mouse, as "A selector with a spring" in `docs/user/simulation.md`
//! has it.

use ecad_electrical::devices::tags::tag_shown_of;
use ecad_model::PageId;
use ecad_simulation::run::State;
use ecad_simulation::setup::kinds::Of;
use ecad_widgets::Theme;
use eframe::egui::{Key, Modifiers, PointerButton, Role, Shape};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use super::stage::Stage;
use crate::pages::project_panel::doc;

/// The selector of [`Stage::own_page`].
const SELECTOR: [f64; 2] = [100.0, 170.0];
/// A built-in one with three positions, beside it.
const BUILT_IN: [f64; 2] = [300.0, 170.0];
const FIELD: &str = "Goes back by itself";

fn at(position: u32) -> Option<State> {
    Some(State::At { position })
}

impl Stage {
    pub(super) fn describe(&mut self, tag: &str, words: &str) {
        let d = doc(&mut self.h);
        let device = *d.devices().keys().find(|c| tag_shown_of(&d, **c).as_deref() == Some(tag)).expect("it is drawn");
        self.run("setprop", json!({"device": device.hex(), "key": "description", "value": words}));
    }

    pub(super) fn is_there(&self, words: &str) -> bool {
        self.h.query_all_by_label(words).next().is_some()
    }

    fn click_row(&mut self, words: &str) {
        self.h.get_by_role_and_label(Role::Row, words).click();
        self.wait(2);
    }

    /// The page with a selector of one's own that is called -S97, and a built-in one called -S98.
    pub(super) fn selectors(&mut self) -> PageId {
        let page = self.own_page();
        self.run("place", json!({"symbol": "sel3", "at": BUILT_IN, "tag": "S98"}));
        page
    }

    /// Says in the open form that the selector is one of three positions, closed at both ends and going back to the middle.
    pub(super) fn say_springs(&mut self) {
        self.h.get_by_label("Selector with positions").click();
        self.wait(1);
        self.h.get_by_label("Its positions").click();
        self.wait(1);
        self.h.get_by_label("Its positions").type_text("3");
        self.wait(1);
        for (contact, position) in [(0, "0"), (1, "2")] {
            self.h.get_all_by_role_and_label(Role::CheckBox, position).nth(contact).unwrap().click();
            self.wait(1);
        }
        self.pick_in(FIELD, "From the positions below");
        self.pick_in("From 0", "to 1");
        self.pick_in("From 2", "to 1");
    }

    /// Picks `option` in the list called `field`, which has a label of the same name beside it.
    pub(super) fn pick_in(&mut self, field: &str, option: &str) {
        self.h.get_by_role_and_label(Role::Button, field).click();
        self.wait(1);
        self.h.get_all_by_role_and_label(Role::Button, option).last().expect("it is in the list").click();
        self.wait(1);
    }
}

#[test]
fn a_selector_with_a_spring_is_held_with_the_mouse_and_goes_back() {
    let mut s = Stage::new(Theme::DARK);
    let page = s.selectors();
    s.enter();
    s.show(page);
    s.run_fed();
    s.open_form(SELECTOR);
    s.say_springs();
    s.h.get_by_role_and_label(Role::RadioButton, "2").click();
    s.wait(1);
    assert!(s.is_there("Joined: 23-24") && s.is_there("Let go, it goes back to 1"));
    s.h.get_by_role_and_label(Role::Button, "Use").click();
    s.wait(2);
    assert_eq!(s.state("-S97"), at(1), "it stands where it stays");

    let on = s.screen(SELECTOR);
    s.hover(on);
    s.wait(8);
    assert!(s.is_there("At position 1") && s.is_there("Click: turn to position 2, and back to position 1"));
    s.button(on, PointerButton::Primary, true);
    s.wait(30);
    assert_eq!(s.state("-S97"), at(2), "as long as the button is down");
    s.button(on, PointerButton::Primary, false);
    s.wait(1);
    assert_eq!(s.state("-S97"), at(1));

    // From its list it is held until it is let go.
    s.click_with(SELECTOR, PointerButton::Secondary);
    s.wait(1);
    s.click_row("Turn to position 0 and hold");
    s.wait(30);
    assert_eq!(s.state("-S97"), at(0));
    s.click_with(SELECTOR, PointerButton::Secondary);
    s.wait(1);
    s.click_row("Let go, back to position 1");
    assert_eq!(s.state("-S97"), at(1));
}

/// The tip, the list and Operate call a position as the drawing does, and one it says nothing of by its number from 0.
#[test]
fn a_position_has_one_name_wherever_it_is_read() {
    let mut s = Stage::new(Theme::LIGHT);
    let page = s.selectors();
    s.describe("-S97", "Down / Stop / Up");
    s.enter();
    s.show(page);
    s.run_fed();
    s.open_form(SELECTOR);
    s.say_springs();
    s.h.get_by_role_and_label(Role::Button, "Use").click();
    s.wait(2);
    for (at, words) in [(SELECTOR, "At Stop"), (BUILT_IN, "At position 0")] {
        let at = s.screen(at);
        s.hover(at);
        s.wait(8);
        assert!(s.is_there(words), "{words}");
    }
    for of in [SELECTOR, BUILT_IN] {
        s.click_with(of, PointerButton::Secondary);
        s.wait(1);
        let turns = if of == SELECTOR { "Turn to Up, and back to Stop" } else { "Turn to position 1" };
        assert!(s.is_there(turns), "{turns}");
        s.tick("Operate");
        s.h.key_press(Key::Escape);
        s.wait(1);
    }
    let segments = |s: &Stage, names: [&str; 3]| names.map(|n| s.h.query_by_role_and_label(Role::RadioButton, n).is_some());
    assert_eq!([segments(&s, ["Down", "Stop", "Up"]), segments(&s, ["0", "1", "2"])], [[true; 3]; 2]);

    // On Operate too it is held as long as the button is, and does not go there again when that comes up.
    let up = s.h.get_by_role_and_label(Role::RadioButton, "Up").rect().center();
    s.hover(up);
    s.button(up, PointerButton::Primary, true);
    s.wait(20);
    assert_eq!(s.state("-S97"), at(2));
    s.button(up, PointerButton::Primary, false);
    for _ in 0..12 {
        s.h.run_steps(1);
        assert_eq!(s.state("-S97"), at(1));
    }
    // One that stays is turned by a click.
    s.h.get_by_role_and_label(Role::RadioButton, "2").click();
    s.wait(3);
    assert_eq!(s.state("-S98"), at(2));
}

/// The mark on the page, Watch and the steps of a test call a position as the drawing does, and one it says nothing of by its number.
#[test]
fn a_mark_and_a_step_have_the_name_of_the_position() {
    let mut s = Stage::new(Theme::LIGHT);
    let page = s.selectors();
    s.describe("-S97", "Down / Stop / Up");
    s.enter();
    s.show(page);
    s.run_fed();
    s.open_form(SELECTOR);
    s.say_springs();
    s.h.get_by_role_and_label(Role::Button, "Use").click();
    s.wait(2);
    let painted = |s: &Stage, words: &str| {
        let is_it = |c: &&eframe::egui::epaint::ClippedShape| matches!(&c.shape, Shape::Text(t) if t.galley.text() == words);
        s.h.output().shapes.iter().filter(is_it).count()
    };
    assert_eq!(["at Stop", "in position 0", "in position 1"].map(|words| painted(&s, words)), [1, 1, 0]);
    s.click_with(SELECTOR, PointerButton::Secondary);
    s.wait(1);
    s.tick("Watch");
    s.h.key_press(Key::Escape);
    s.wait(1);
    assert_eq!(painted(&s, "at Stop"), 2, "in Watch too");

    let steps = json!([{"do": "turn", "what": "-S97", "to": 2}, {"do": "let_go", "what": "-S97"}, {"do": "turn", "what": "-S98", "to": 1}]);
    s.load_these(&json!([{"test": "Turned", "steps": steps}]));
    s.wait(1);
    assert!(s.is_there("1. turn -S97 to Up") && s.is_there("3. turn -S98 to position 1"));
    // A name is typed over by another, or by its number; the test keeps the number.
    for (was, typed, to, says) in [("Up", "down", 0, "1. turn -S97 to Down"), ("Down", "2", 2, "1. turn -S97 to Up")] {
        s.h.get_by_role_and_label(Role::Button, &format!("A number in step 1: {was}")).click();
        s.wait(1);
        s.h.key_press_modifiers(Modifiers::COMMAND, Key::A);
        s.h.get_by_role_and_label(Role::TextInput, "A number in step 1").type_text(typed);
        s.h.run_steps(2);
        s.h.key_press(Key::Enter);
        s.wait(1);
        assert!(s.is_there(says) && s.steps()[0]["to"] == json!(to), "{typed}: {:?}", s.steps()[0]);
    }
}

/// The form of a built-in selector has its positions already. That every position stays is another thing than nothing said.
#[test]
fn a_built_in_selector_is_given_a_spring_for_one_device() {
    let mut s = Stage::new(Theme::DARK);
    let page = s.selectors();
    s.enter();
    s.show(page);
    s.run_fed();
    s.click_with(BUILT_IN, PointerButton::Secondary);
    s.wait(1);
    s.click_row("Change its kind\u{2026}");
    let can_use = |s: &Stage| !s.h.get_by_role_and_label(Role::Button, "Use").accesskit_node().is_disabled();
    assert!(can_use(&s), "all of it is known");
    s.pick_in(FIELD, "From the positions below");
    assert!(!can_use(&s) && s.is_there("Pick a position it goes back from, to one that stays."));
    s.pick_in("From 2", "to 0");
    s.h.get_by_role_and_label(Role::Button, "Use").click();
    s.wait(2);
    let said = |s: &mut Stage| {
        let mut said = Vec::new();
        s.keep(|v| said = v.setup.kinds.iter().map(|k| (matches!(k.of, Of::Device(_)), serde_json::to_value(&k.springs).unwrap())).collect());
        said
    };
    assert_eq!(said(&mut s), [(true, json!([{"from": 2, "to": 0}]))]);
    s.click_with(BUILT_IN, PointerButton::Secondary);
    s.wait(1);
    s.click_row("Change its kind\u{2026}");
    for (option, stored) in [("Every position stays", json!("all_stay")), ("As the symbol", json!(null))] {
        s.pick_in(FIELD, option);
        s.h.get_by_role_and_label(Role::Button, "Use").click();
        s.wait(2);
        assert_eq!(said(&mut s), [(true, stored)]);
        s.click_with(BUILT_IN, PointerButton::Secondary);
        s.wait(1);
        s.click_row("Change its kind\u{2026}");
    }
}

#[test]
#[ignore = "slow: draws the window again and again, for a person to look at"]
fn pictures_of_a_selector_with_a_spring() {
    let Some(to) = std::env::var_os("ECAD_SPRING_PICTURES").map(std::path::PathBuf::from) else { return };
    std::fs::create_dir_all(&to).unwrap();
    for (theme, name) in [(Theme::DARK, "dark"), (Theme::LIGHT, "light")] {
        let mut s = Stage::new(theme);
        let page = s.selectors();
        s.describe("-S97", "Down / Stop / Up");
        s.enter();
        s.show(page);
        s.run_fed();
        s.open_form(SELECTOR);
        s.say_springs();
        s.h.get_by_role_and_label(Role::RadioButton, "2").click();
        s.wait(1);
        s.take(&to, &format!("1-setup-{name}"));
        s.h.get_by_role_and_label(Role::Button, "Use").click();
        s.wait(2);
        for of in [SELECTOR, BUILT_IN] {
            s.click_with(of, PointerButton::Secondary);
            s.wait(1);
            s.tick("Operate");
            if of == SELECTOR {
                s.take(&to, &format!("2-list-{name}"));
            }
            s.h.key_press(Key::Escape);
            s.wait(1);
        }
        let on = s.screen(SELECTOR);
        s.hover(on);
        s.wait(8);
        s.take(&to, &format!("3-tip-{name}"));
        s.click_with(SELECTOR, PointerButton::Secondary);
        s.wait(1);
        s.click_row("Turn to Up and hold");
        s.hover(on);
        s.wait(8);
        s.take(&to, &format!("4-held-{name}"));
    }
}
