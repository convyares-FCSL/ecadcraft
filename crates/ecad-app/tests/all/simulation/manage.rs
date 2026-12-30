//! Simulation ▸ Manage on the demo project: its settings, its tests and what came of them, as "Settings", "The tests of a project" and
//! "Results" in `docs/user/simulation.md` have it.

use ecad_app::commands::ribbon::SimulationRun;
use ecad_app::shell::Tab;
use ecad_app::simulation::script::Kept;
use ecad_simulation::run::State;
use ecad_simulation::script::{SetOutcome, TestSet};
use ecad_simulation::setup::Setup;
use ecad_widgets::Theme;
use eframe::egui::PointerButton;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use super::export::{APART, LONG};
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

    /// What Results shows, as its file.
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
    s.part("Settings");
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
    s.button(at, PointerButton::Primary, true);
    s.wait(2);
    assert_eq!(s.state("-K01"), Some(State::Off));
    s.wait(4);
    assert_eq!(s.state("-K01"), Some(State::PulledIn));
    s.button(at, PointerButton::Primary, false);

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
fn every_test_of_the_demos_set_runs_without_the_page_and_each_run_can_be_saved() {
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
    s.show_run(&["3 tests", "outdated"]);
    let again = s.ran();
    assert_eq!((again.passed, again.tests.len()), (first.passed, first.tests.len()), "the run that is picked is saved");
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
    s.h.get_by_label("Neither a file nor the project has it as it is now.");
    let name = "The pump starts, holds and stops";
    assert_eq!(s.tests(), [(name.to_string(), false)]);
    s.h.get_by_label("Load").click();
    s.wait(1);
    let both = [(name.to_string(), false), (format!("{name} (2)"), false)];
    assert_eq!(s.tests(), both);

    s.add_to_graph(START, "Graph: on or off");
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

/// "The tests of a project" in `docs/user/simulation.md`: **Add to project**, **In project**, Undo, **Take out** and **Delete**.
#[test]
fn a_test_is_added_to_the_project_follows_it_and_is_taken_out() {
    let mut s = Stage::with_tests(Theme::DARK);
    let kept = |s: &mut Stage| doc(&mut s.h).attachments().values().map(|x| x.name.to_string()).collect::<Vec<_>>();
    let note = |s: &mut Stage, note: &str| {
        let text = s.h.state().shell.views.projects.values().flat_map(|v| v.simulated_tests.tests.clone()).map(|t| t.text);
        let mut test: serde_json::Value = text.map(|t| serde_json::from_str(&t).unwrap()).find(|t: &serde_json::Value| t["test"] == LONG).unwrap();
        test["notes"] = note.into();
        assert!(s.h.state_mut().take_test(&test.to_string()));
        s.wait(1);
    };
    let has_note =
        |s: &Stage, note: &str| s.h.state().shell.views.projects.values().flat_map(|v| v.simulated_tests.tests.iter()).any(|t| t.text.contains(note));
    let undo = |s: &mut Stage| {
        s.run("undo", json!({}));
        s.wait(2);
    };
    s.pick_test(LONG, PointerButton::Primary);
    assert!(!s.row_says(LONG).contains("in the project"));
    let before = head(&mut s.h);
    s.press_ribbon(SimulationRun::AddToProject);
    s.wait(1);
    assert_eq!((kept(&mut s), head(&mut s.h)), (vec![LONG.to_string()], before + 1), "one step");
    assert!(s.row_says(LONG).contains("in the project"), "{}", s.row_says(LONG));
    s.press_ribbon(SimulationRun::AddToProject);
    assert_eq!(head(&mut s.h), before + 1, "it is there as it is");

    note(&mut s, "after the repair");
    assert!(s.row_says(LONG).contains("changed here"), "{}", s.row_says(LONG));
    s.press_ribbon(SimulationRun::AddToProject);
    s.wait(1);
    assert!(s.row_says(LONG).contains("in the project"));
    undo(&mut s);
    assert!(!has_note(&s, "after the repair") && s.row_says(LONG).contains("in the project"), "the list follows the project");

    // One that was changed here too stays, and says so.
    note(&mut s, "of this computer");
    s.run("redo", json!({}));
    s.wait(2);
    assert!(has_note(&s, "of this computer") && s.row_says(LONG).contains("changed here"), "{}", s.row_says(LONG));
    s.press_ribbon(SimulationRun::AddToProject);
    s.wait(1);

    // It is there again after a restart, on a computer that knows nothing of it as well.
    s.restart();
    s.h.state_mut().shell.views.projects.values_mut().for_each(|v| v.simulated_tests = Default::default());
    s.enter();
    s.wait(1);
    assert!(has_note(&s, "of this computer"));

    s.tab(Tab::Manage);
    s.wait(1);
    s.press_ribbon(SimulationRun::TakeOut);
    s.wait(1);
    assert!(kept(&mut s).is_empty() && s.tests().iter().any(|(name, _)| name == LONG), "it stays on this computer");
    undo(&mut s);
    assert_eq!(kept(&mut s), [LONG]);
    s.press_ribbon(SimulationRun::DeleteTest);
    s.wait(1);
    assert!(kept(&mut s).is_empty() && !s.tests().iter().any(|(name, _)| name == LONG), "{:?}", s.tests());
    undo(&mut s);
    assert!(s.tests().iter().any(|(name, _)| name == LONG), "one undo has it back in both");
}

/// "Settings" in `docs/user/simulation.md`: the settings of the project are taken by whoever has none, and else a person chooses.
#[test]
fn the_settings_are_shared_by_the_project() {
    let mut s = Stage::new(Theme::LIGHT);
    s.page("Control");
    s.enter();
    let supply = |s: &Stage| s.h.state().shell.views.projects.values().any(|v| v.simulation.setup.supply.is_some());
    s.setup(r#"{ "supply": "400/230 V 3~ 50 Hz" }"#);
    s.tab(Tab::Manage);
    s.part("Settings");
    s.press_ribbon(SimulationRun::AddToProject);
    s.wait(1);
    assert_eq!(doc(&mut s.h).attachments().len(), 1);
    assert!(s.h.query_by_label("Use the project's").is_none());
    s.setup(r#"{ "figures": { "coil_pulls_in_ms": 400 } }"#);
    s.wait(1);
    s.h.get_by_label("Use the project's").click();
    s.wait(1);
    assert!(supply(&s));
    assert!(s.h.query_by_label("Use the project's").is_none());
    s.setup("{}");
    s.restart();
    s.enter();
    s.wait(1);
    assert!(supply(&s), "whoever has none has the project's");
}

/// "The tests of a project" in `docs/user/simulation.md`: the menu of a test is about that one, not the one that is open.
#[test]
fn a_right_click_on_a_test_runs_copies_and_deletes_that_one() {
    let mut s = Stage::with_tests(Theme::DARK);
    let names = |s: &Stage| s.tests().into_iter().map(|(name, _)| name).collect::<Vec<_>>();
    let before = names(&s);
    s.pick_test(LONG, PointerButton::Primary);
    for (item, count) in [("Copy", before.len() + 1), ("Delete", before.len())] {
        s.pick_test(APART, PointerButton::Secondary);
        s.press_menu(item);
        assert_eq!(names(&s).iter().filter(|n| n.starts_with(APART)).count(), count + 1 - before.len(), "{item}");
        assert_eq!(names(&s).len(), count, "{item}");
    }
    assert!(names(&s).iter().any(|n| n == LONG));
    s.pick_test(LONG, PointerButton::Secondary);
    s.press_menu("Run test");
    for _ in 0..600 {
        if s.h.query_by_label("Stop test").is_none() {
            break;
        }
        s.h.run_steps(1);
    }
    s.wait(1);
    assert!(s.row_says(LONG).contains("passed"), "{}", s.row_says(LONG));
    assert!(!s.row_says(APART).contains("passed"), "{}", s.row_says(APART));
}

/// "Settings" in `docs/user/simulation.md`: a device nothing is known of has its mark from the rows of Checks, and a click lists them.
#[test]
fn a_device_nothing_is_known_of_has_the_mark_of_its_checks() {
    let mut s = Stage::new(Theme::DARK);
    s.safety_page();
    s.enter();
    s.tab(Tab::Manage);
    s.part("Settings");
    s.wait(4);
    let device = doc(&mut s.h).components_tagged("S95")[0];
    let open = {
        let p = s.h.state().project().unwrap().clone();
        let rows = p.read(&mut s.h.state_mut().cad.session, |p, _| p.kept_checks().expect("the checks are read").rows().cloned().collect::<Vec<_>>());
        rows.unwrap()
    };
    let d = doc(&mut s.h);
    let shown = ecad_electrical::checks::shown::Shown::new(&d, [ecad_electrical::checks::About::Device(device)]);
    let worst = open.iter().filter(|c| shown.has(&d, c)).map(|c| c.severity()).min().expect("its points are open");
    let word = match worst {
        ecad_electrical::checks::Severity::Error => "Error",
        ecad_electrical::checks::Severity::Warning => "Warning",
        ecad_electrical::checks::Severity::Note => "Note",
    };
    assert!(s.row_says("S95").contains(word), "{}", s.row_says("S95"));
    let row = s.row("S95").rect();
    let at = eframe::egui::pos2(row.right() - 50.0, row.center().y);
    s.hover(at);
    s.button(at, PointerButton::Primary, true);
    s.button(at, PointerButton::Primary, false);
    s.wait(2);
    assert_eq!(s.h.state().shell.state.tab(), Tab::Checks);
}
