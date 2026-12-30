//! The steps of a test in Manage ▸ Tests, and how a test stands there, in the card and in Results, on the demo project, as "The tests of a
//! project" in `docs/user/simulation.md` has them.

use ecad_app::shell::Tab;
use ecad_widgets::Theme;
use eframe::egui::{Key, Modifiers, PointerButton, Role};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};

use super::blocks::{eight, test_of};
use super::stage::Stage;

impl Stage {
    /// Manage ▸ Tests with the test of these steps open. Nothing was run.
    pub(super) fn in_manage(theme: Theme, steps: &Value) -> Stage {
        let mut s = Stage::new(theme);
        s.page("Control");
        s.enter();
        assert!(s.h.state_mut().take_test(&test_of(steps)));
        s.open_tests();
        s
    }

    /// Goes to Manage ▸ Tests.
    pub(super) fn open_tests(&mut self) {
        self.tab(Tab::Manage);
        self.part("Tests");
    }

    /// Goes to this part of Manage.
    pub(super) fn part(&mut self, part: &str) {
        let id = format!("ecad.simulation.manage.part.{}", part.to_lowercase());
        self.h.query_all_by(|n| n.author_id() == Some(id.as_str())).next().unwrap_or_else(|| panic!("no {part}")).click();
        self.wait(1);
    }

    /// Adds the block `word` in Manage, about the device `tag`, that is typed.
    fn add_block(&mut self, word: &str, tag: &str) {
        self.press_label(word);
        self.h.get_by_label("Type a tag").type_text(tag);
        self.h.run_steps(2);
        self.h.key_press(Key::Enter);
        self.wait(1);
    }

    fn tells(&self, words: &str) -> bool {
        self.h.query_all_by_label_contains(words).next().is_some()
    }

    /// How the test `name` stands in the list of Manage: the word in its row.
    fn in_list(&self, name: &str) -> String {
        let row = self.h.query_all_by_role(Role::Row).find(|r| r.accesskit_node().label().is_some_and(|l| l.contains(name)));
        row.and_then(|r| r.accesskit_node().label()).unwrap_or_else(|| {
            let all: Vec<_> = self.h.query_all_by_role(Role::Row).map(|r| r.accesskit_node().label()).collect();
            panic!("no row {name} in {all:?}")
        })
    }

    /// Writes these tests as a file and loads it, whatever is there.
    pub(super) fn load_these(&mut self, tests: &Value) {
        let path = self.file("these.json");
        std::fs::write(&path, json!({"format": "ecad-tests/1", "tests": tests}).to_string()).unwrap();
        self.h.state_mut().load_test(&path);
        self.wait(1);
    }
}

#[test]
fn a_test_has_as_many_steps_as_a_person_adds_beside_the_blocks() {
    let waits: Vec<Value> = (0..15).map(|_| json!({"wait_ms": 100})).collect();
    let mut s = Stage::in_manage(Theme::DARK, &json!(waits));
    // With 15 the card is full, and here it goes on. The blocks stay open.
    s.add_block("press", "S02");
    s.add_block("= ON", "K01");
    s.press_label("wait 500 ms");
    assert_eq!((s.steps().len(), s.short()[15..17].to_vec()), (18, vec!["press -S02".to_string(), "-K01 on".to_string()]));
    // A step that waits for its device ends that when its list is closed, and stays.
    s.press_label("trip");
    s.h.key_press(Key::Escape);
    s.wait(1);
    assert!(s.h.query_by_label("Type a tag").is_none());
    assert_eq!(s.short()[18], "trip");
    // The person closes the blocks, and Add step has them back.
    s.press_label("Close the blocks");
    assert!(s.h.query_by_label("Type to find a block").is_none());
    s.press_label("+ Add step");
    s.h.get_by_label("Type to find a block").type_text("no notice");
    s.h.run_steps(2);
    s.h.key_press(Key::Enter);
    s.wait(1);
    assert_eq!(s.steps().len(), 20);
}

#[test]
fn several_steps_are_picked_removed_and_moved_together_and_a_note_is_typed() {
    let mut s = Stage::in_manage(Theme::LIGHT, &eight());
    let before = s.steps();
    s.pick_step(4, Modifiers::NONE);
    s.h.get_by_label("3 steps picked");
    s.pick_step(7, Modifiers::COMMAND);
    s.h.get_by_label("5 steps picked");
    s.press_label("\u{2212} Remove 5 steps");
    assert_eq!(s.short(), ["-M01 off", "press -S02", "-K01 on"]);
    s.press_label("Put them back");
    assert_eq!(s.steps(), before);

    // Both bars go before the one that was second, with their checks.
    s.pick_step(4, Modifiers::NONE);
    s.pick_step(7, Modifiers::COMMAND);
    let (from, to) = (s.step_row(7), s.step_row(2));
    let grip = |y: f32| eframe::egui::pos2(from.left() + 14.0, y);
    s.hover(grip(from.center().y));
    s.button(grip(from.center().y), PointerButton::Primary, true);
    for part in 1..=5 {
        s.hover(grip(from.center().y + (to.top() - from.center().y) * part as f32 / 5.0));
    }
    s.button(grip(to.top()), PointerButton::Primary, false);
    s.wait(1);
    assert_eq!(s.short(), ["-M01 off", "let_go -S02", "-K01 on", "-M01", "trip -Q03", "-K01 off", "press -S02", "-K01 on"]);

    s.press_label("Note of step 3");
    s.h.run_steps(2);
    s.h.get_by_role_and_label(Role::TextInput, "Note of step 3").type_text("It holds itself");
    s.h.run_steps(2);
    s.h.key_press(Key::Enter);
    s.wait(1);
    assert_eq!(s.steps()[2]["note"], json!("It holds itself"));
    // Taken out again it is none.
    s.press_label("Note of step 3: It holds itself");
    s.h.run_steps(2);
    s.h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    s.h.key_press(Key::Backspace);
    s.h.run_steps(2);
    s.h.key_press(Key::Enter);
    s.wait(1);
    assert_eq!(s.steps()[2].get("note"), None);
}

/// One bad test does not hold up the rest, and none of those that did not run counts as passed.
#[test]
fn run_all_runs_those_that_can_and_says_of_the_others_why_not() {
    let mut s = Stage::new(Theme::DARK);
    s.page("Control");
    s.enter();
    s.open_tests();
    let test = |name: &str, steps: Value| json!({"test": name, "steps": steps});
    let waits = json!([{"wait_ms": 20}]);
    s.load_these(&json!([
        test("Good", waits.clone()),
        test("Empty", json!([])),
        test("Wrong", json!([{"wait_ms": 5}, {"do": "press", "what": "-S99"}])),
        test("Also good", waits),
    ]));
    s.run_all();
    for (name, stands) in [("Good", "passed"), ("Empty", "not run"), ("Wrong", "not run"), ("Also good", "passed")] {
        assert!(s.in_list(name).contains(stands), "{name}: {}", s.in_list(name));
    }
    assert!(s.tells("2 tests did not run"));
    // The reason stands over the steps of each, with the step.
    s.h.get_all_by_label_contains("Wrong").next().unwrap().click();
    s.wait(1);
    assert!(s.tells("It did not run: step 2: nothing is called -S99"));
    s.part("Results");
    assert!(s.tells("2 of them have no result that counts now"));
    for why in ["it has no steps yet", "nothing is called -S99"] {
        assert!(s.tells(why), "{why}");
    }
    // Once it is changed there is nothing left of that.
    s.open_tests();
    s.press_label("Take off step 2");
    assert!(!s.tells("It did not run"));
    s.press_ribbon(ecad_app::commands::ribbon::SimulationRun::RunTest);
    s.wait(3);
    assert!(s.in_list("Wrong").contains("passed"));
}

/// Changed since, each of the three makes a pass one that does not count, and it says so in the card, in Manage and in Results.
#[test]
fn a_pass_from_before_a_change_does_not_count_and_counts_again_when_the_change_is_put_back() {
    let steps = json!([{"do": "press", "what": "-S02"}, {"check": "-K01", "is": "on", "within_ms": 200}]);
    let mut s = Stage::in_manage(Theme::LIGHT, &steps);
    let name = "The pump holds and trips";
    // The word in each of the three places.
    let stands = |s: &mut Stage, word: &str, why: &str| {
        s.open_tests();
        assert!(s.in_list(name).contains(word), "Manage: {}", s.in_list(name));
        assert!(why.is_empty() || s.tells(why), "Manage: {why}");
        assert_eq!(s.h.query_all_by_label_contains("done ").count() > 0, word == "passed", "the marks of its steps");
        s.part("Results");
        let row = s.in_list(name);
        assert!(row.contains(word), "Results: {row}");
        s.tab(Tab::Live);
        assert!(s.tells(if word == "passed" { "Passed in" } else { why }), "the card: {word} {why}");
    };
    assert!(s.in_list(name).contains("not run"));
    s.press_ribbon(ecad_app::commands::ribbon::SimulationRun::RunTest);
    s.wait(5);
    stands(&mut s, "passed", "");

    // The test: another time, and the old one again. A note is no change.
    let other = json!([{"do": "press", "what": "-S02"}, {"check": "-K01", "is": "on", "within_ms": 300}]);
    assert!(s.h.state_mut().take_test(&test_of(&other)));
    s.wait(1);
    stands(&mut s, "outdated", "The test was changed since");
    let noted = json!([{"do": "press", "what": "-S02", "note": "by hand"}, {"check": "-K01", "is": "on", "within_ms": 200}]);
    assert!(s.h.state_mut().take_test(&test_of(&noted)));
    s.wait(1);
    stands(&mut s, "passed", "");

    // The settings.
    s.setup(r#"{ "figures": { "motor_runs_up_ms": 3000 } }"#);
    s.wait(1);
    stands(&mut s, "outdated", "The settings were changed since");
    s.setup("{}");
    s.wait(1);
    stands(&mut s, "passed", "");

    // The drawing, by a change that has nothing to do with the test: nobody can tell.
    s.h.state_mut().choose_workspace(ecad_app::shell::Workspace::Draw);
    s.h.run_steps(3);
    s.run("setprop", json!({"device": "-H01", "key": "description", "value": "Another lamp"}));
    s.enter();
    stands(&mut s, "outdated", "The drawing was changed since");

    // Run again it counts, also after the program was closed. There is no folder for results here, so that its steps have no marks then.
    s.open_tests();
    s.press_ribbon(ecad_app::commands::ribbon::SimulationRun::RunTest);
    s.wait(5);
    stands(&mut s, "passed", "");
    s.restart();
    s.enter();
    s.wait(2);
    s.open_tests();
    assert!(s.in_list(name).contains("passed"), "{}", s.in_list(name));
}

/// One that a person stopped came to nothing, whatever it did before, and the card and the list say the same.
#[test]
fn a_test_that_is_stopped_counts_as_not_run() {
    let mut s = Stage::with_steps(Theme::DARK, &json!([{"wait_ms": 100}, {"wait_ms": 5000}]));
    s.h.state_mut().set_simulation_speed(10.0);
    s.press_label("Run test");
    s.wait(8);
    assert!(s.tells("Passed in"));
    s.h.state_mut().set_simulation_speed(1.0);
    s.press_label("Run test");
    s.wait(4);
    s.press_label("Stop test");
    assert!(s.tells("Stopped at step 2"));
    s.open_tests();
    assert!(s.in_list("The pump holds and trips").contains("stopped"), "{}", s.in_list("The pump holds and trips"));
}

/// From a step that failed in Manage to its device on the page.
#[test]
fn a_step_that_failed_leads_to_its_device_on_the_page() {
    let mut s = Stage::in_manage(Theme::DARK, &json!([{"wait_ms": 10}, {"check": "-M01", "is": "on", "within_ms": 20}]));
    s.press_ribbon(ecad_app::commands::ribbon::SimulationRun::RunTest);
    s.wait(3);
    assert!(s.in_list("The pump holds and trips").contains("failed"));
    let found = s.outcome().steps[1].found.clone().unwrap();
    s.h.get_by_label(&found);
    s.press_label("Go to -M01");
    s.wait(1);
    assert!(s.h.state().shell.state.tab() == Tab::Live);
    let page = s.h.state().panel.active.unwrap();
    assert_ne!(crate::pages::project_panel::doc(&mut s.h).pages()[&page].title.to_string(), "Control", "the motor is on another page");
}
