//! Simulation ▸ Manage on the demo project: its settings, its tests and what came of them, as "Settings", "The tests of a project" and
//! "Results" in `docs/user/simulation.md` have it.

use ecad_app::commands::ribbon::SimulationRun;
use ecad_app::shell::Tab;
use ecad_app::simulation::script::Kept;
use ecad_electrical::circuits::simulation::run::State;
use ecad_electrical::circuits::simulation::script::{SetOutcome, TestSet};
use ecad_electrical::circuits::simulation::setup::Setup;
use ecad_widgets::Theme;
use egui_kittest::kittest::Queryable;

use super::script::PUMP;
use super::stage::{START, Stage};
use crate::pages::project_panel::{doc, head};

pub(super) const SET: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/demo/tests-pump.json");

impl Stage {
    /// Runs every test and waits for them.
    pub(super) fn run_all(&mut self) {
        self.press_ribbon(SimulationRun::RunAll);
        for _ in 0..600 {
            if self.h.query_by_label("Stop test").is_none() {
                return;
            }
            self.h.run_steps(1);
        }
        panic!("the tests do not end");
    }

    /// What came of the run picked in Results.
    fn ran(&mut self) -> SetOutcome {
        let path = self.file("ran.json");
        self.h.state_mut().save_test(Kept::Ran, &path);
        serde_json::from_str(&std::fs::read_to_string(path).expect("a result was written")).unwrap()
    }

    /// The tests that are kept, by name, and whether a file has each.
    fn tests(&self) -> Vec<(String, bool)> {
        let all = self.h.state().shell.views.projects.values().flat_map(|v| v.simulated_tests.tests.clone());
        let name = |text: &str| serde_json::from_str::<serde_json::Value>(text).unwrap()["test"].as_str().unwrap().to_string();
        all.map(|t| (name(&t.text), t.saved)).collect()
    }

    pub(super) fn setup(&mut self, json: &str) {
        let setup = Setup::from_json(json).unwrap();
        self.keep(|v| v.setup = setup);
    }
}

#[test]
fn a_figure_that_was_changed_holds_for_the_next_run_and_for_a_test() {
    let mut s = Stage::new(Theme::DARK);
    s.page("Control");
    s.enter();
    s.run_fed();
    s.setup(r#"{ "supply": "400/230 V 3~ 50 Hz", "figures": { "coil_pulls_in_ms": 400 } }"#);
    s.tab(Tab::Manage);
    // The circuit that runs still has the old one.
    s.h.get_by_label("Begin again").click();
    s.wait(1);
    assert!(s.h.query_by_label("Begin again").is_none());
    s.tab(Tab::Live);
    s.h.state_mut().fit_sheet();
    s.wait(1);
    // Held for longer than the coil takes.
    let at = s.screen(START);
    s.hover(at);
    s.button(at, eframe::egui::PointerButton::Primary, true);
    s.wait(2);
    assert_eq!(s.state("-K01"), Some(State::Off));
    s.wait(4);
    assert_eq!(s.state("-K01"), Some(State::PulledIn));
    s.button(at, eframe::egui::PointerButton::Primary, false);

    s.h.state_mut().load_test(PUMP);
    s.h.state_mut().run_test();
    s.wait(1);
    s.run_out();
    let outcome = s.outcome();
    let failed = outcome.steps.iter().find(|x| x.ok == Some(false)).expect("the contactor is too slow for the test");
    assert_eq!(failed.step, "check -K01 is on within 200 ms");
}

#[test]
fn a_sensor_follows_a_device_as_the_settings_have_it() {
    let mut s = Stage::new(Theme::DARK);
    s.analogue_page();
    s.enter();
    s.page("Control");
    s.setup(
        r#"{ "supply": "400/230 V 3~ 50 Hz", "sensors": [{ "sensor": "-B91", "follows": "-K01", "after_ms": 500, "to": 8 }],
            "start": [{ "do": "set", "what": "-A93:AO0", "to": 12 }] }"#,
    );
    s.press_ribbon(SimulationRun::Run);
    s.wait(2);
    assert_eq!((s.value("-B91").as_deref(), s.value("-A94:AI1").as_deref()), (Some("0 bar"), Some("12 mA")));
    s.click(START);
    s.wait(9);
    assert_eq!(s.value("-B91").as_deref(), Some("8 bar"));
}

#[test]
fn every_test_of_the_demos_set_runs_without_the_page_and_two_runs_are_compared() {
    let mut s = Stage::new(Theme::DARK);
    s.page("Control");
    let before = (head(&mut s.h), doc(&mut s.h));
    s.enter();
    s.tab(Tab::Manage);
    s.h.state_mut().load_test(SET);
    s.wait(1);
    assert_eq!(s.tests().len(), 3);
    assert!(!s.h.state().is_simulating());
    s.run_all();
    let first = s.ran();
    assert_eq!((first.passed, first.tests.len()), (3, 3));

    // One of them is made to fail, and one is gone.
    let mut set = TestSet::from_json(&std::fs::read_to_string(SET).unwrap()).unwrap();
    set.tests.remove(0);
    let text = set.to_json().unwrap().replacen(r#""is": "off""#, r#""is": "on""#, 1);
    let path = s.file("other.json");
    std::fs::write(&path, text).unwrap();
    s.press_ribbon(SimulationRun::DeleteTest);
    s.h.state_mut().load_test(&path);
    s.wait(1);
    assert!(s.h.query_all_by_label("Tests that are there already").next().is_some());
    s.h.get_by_label("Replace").click();
    s.wait(1);
    s.h.get_by_label("Load").click();
    s.wait(1);
    s.run_all();
    let second = s.ran();
    assert_eq!((second.passed, second.tests.len()), (1, 2));

    // The one that failed says at its step what was found.
    let failed = second.tests.iter().find(|t| !t.passed).unwrap();
    let found = failed.steps.iter().find_map(|x| x.found.clone().filter(|_| x.ok == Some(false))).unwrap();
    s.h.get_all_by_label_contains(&failed.test).next().unwrap().click();
    s.wait(1);
    assert!(s.h.query_all_by_label_contains(&found).next().is_some(), "{}: {found}", failed.test);
    s.h.get_by_label("Results").click();
    s.wait(1);
    s.h.get_all_by_label("Compare with").next().unwrap().click();
    s.wait(1);
    s.h.get_all_by_label_contains("  3 tests").last().unwrap().click();
    s.wait(1);
    for word in ["now fails", "gone"] {
        assert!(s.h.query_all_by_label_contains(word).next().is_some(), "{word}");
    }
    assert_eq!((head(&mut s.h), doc(&mut s.h)), before, "nothing of it is in the project");
}

#[test]
fn a_test_no_file_has_is_asked_about_before_it_is_lost_and_all_is_there_after_a_restart() {
    let mut s = Stage::new(Theme::LIGHT);
    s.page("Control");
    let before = (head(&mut s.h), doc(&mut s.h));
    s.enter();
    s.run_fed();
    let own = r#"{ "format": "ecad-test/1", "test": "The pump starts, holds and stops", "steps": [{ "do": "press", "what": "-S02" }] }"#;
    assert!(s.h.state_mut().take_test(own));
    s.wait(1);
    // On Live: it is asked, and the one that is there stays.
    s.h.state_mut().load_test(PUMP);
    s.wait(1);
    s.h.get_by_label("No file has it as it is now.");
    let name = "The pump starts, holds and stops";
    assert_eq!(s.tests(), [(name.to_string(), false)]);
    s.h.get_by_label("Load").click();
    s.wait(1);
    let both = [(name.to_string(), false), (format!("{name} (2)"), false)];
    assert_eq!(s.tests(), both);

    s.add_to_graph(START, "Add to graph: on or off");
    s.setup(r#"{ "supply": "400/230 V 3~ 50 Hz", "start": [{ "do": "off", "what": "-Q11" }] }"#);
    s.h.state_mut().set_simulation_speed(0.5);
    s.wait(1);
    s.restart();
    assert_eq!((head(&mut s.h), doc(&mut s.h)), before, "nothing of it is in the project");
    s.enter();
    assert_eq!(s.tests(), both);
    s.press_ribbon(SimulationRun::Run);
    s.press_ribbon(SimulationRun::Graph);
    s.wait(1);
    assert!(s.h.query_all_by_label_contains("-S02, on or off, ").next().is_some());
    assert_eq!(s.state("-Q11"), Some(State::Off));
    s.h.get_by_label("\u{d7}0.5");
}
