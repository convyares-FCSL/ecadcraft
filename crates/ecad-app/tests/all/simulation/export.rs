//! Manage ▸ Results on the demo project: how each test went, its page, an earlier run and the PDF, as "Results" and "The results as a PDF" in
//! `docs/user/simulation.md` have it.

use std::path::Path;

use ecad_app::commands::ribbon::SimulationRun;
use ecad_app::shell::{Tab, Workspace};
use ecad_widgets::Theme;
use eframe::egui::{Key, Modifiers, PointerButton, Role};
use egui_kittest::Node;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};

use super::stage::Stage;
use crate::canvas::mouse::shot;
use crate::pages::project_panel::{doc, head, shots};

const HOLDS: &str = "The pump holds and trips";
const LOST: &str = "The supply is lost while it runs";
pub(super) const LONG: &str = "The pump starts and stops";
pub(super) const APART: &str = "Nothing happens by itself";
/// The button that writes the file, and the box of the runs.
const GO: &str = "ecad.simulation.export.go";
const WHICH: &str = "ecad.simulation.results.which";
const PAPER: &str = "ecad.simulation.export.paper";

/// A test that passes, one that fails at step 8, one of 28 steps and a short one.
fn tests() -> Value {
    let start = json!([{"do": "press", "what": "-S02"}, {"check": "-K01", "is": "on", "within_ms": 200}, {"do": "let_go", "what": "-S02"}]);
    let part = |of: &Value| of.as_array().unwrap().clone();
    let mut holds = vec![json!({"check": "-M01", "is": "off"})];
    holds.extend(part(&start));
    holds.extend(part(&json!([
        {"check": "-K01", "is": "on", "for_ms": 500}, {"check": "-M01", "above": 99, "of": "speed", "within_ms": 2000, "note": "At full speed"},
        {"do": "trip", "what": "-Q03"}, {"check": "-K01", "is": "off", "within_ms": 100}
    ])));
    let mut lost = part(&start);
    lost.extend(part(&json!([
        {"wait_ms": 1500}, {"do": "lose", "what": "L1"}, {"check": "-K01", "is": "off", "within_ms": 200}, {"do": "give_back", "what": "L1"},
        {"check": "-K01", "is": "on", "for_ms": 1000}, {"check": "-H02", "is": "on"}
    ])));
    let stop = part(&json!([
        {"check": "-M01", "above": 99, "of": "speed", "within_ms": 2000}, {"do": "press", "what": "-S01"},
        {"check": "-K01", "is": "off", "within_ms": 200}, {"do": "let_go", "what": "-S01"}
    ]));
    let long: Vec<Value> = (0..12).flat_map(|_| part(&start).into_iter().chain(stop.clone())).collect();
    json!([
        {"test": HOLDS, "notes": "Started by its button it holds itself. Its breaker stops it.", "steps": holds},
        {"test": LONG, "steps": long},
        {"test": LOST, "notes": "It does not start by itself when the supply comes back.", "steps": lost},
        {"test": APART, "steps": [{"wait_ms": 200}, {"check": "-K01", "is": "off"}]},
    ])
}

impl Stage {
    /// Manage ▸ Tests with [`tests`] and the supply of the demo.
    pub(super) fn with_tests(theme: Theme) -> Stage {
        let mut s = Stage::new(theme);
        s.page("Control");
        s.enter();
        s.setup(r#"{ "supply": "400/230 V 3~ 50 Hz" }"#);
        s.open_tests();
        s.load_these(&tests());
        s
    }

    /// The one with this id.
    fn by_id<'s>(&'s self, id: &'s str) -> Node<'s> {
        self.h.query_all_by(|n| n.author_id() == Some(id)).next().unwrap_or_else(|| panic!("no {id}"))
    }

    fn press_id(&mut self, id: &str) {
        self.by_id(id).click();
        self.wait(1);
    }

    /// Whether the button of the ribbon called so is there, and whether it can be pressed.
    fn in_ribbon(&self, name: &str) -> Option<bool> {
        // The ribbon stands over all that Manage shows.
        let top = self.by_id("ecad.simulation.manage.part.tests").rect().top();
        let mut all = self.h.query_all_by_role_and_label(Role::Button, name);
        all.find(|n| n.rect().bottom() < top).map(|n| !n.accesskit_node().is_disabled())
    }

    /// Shows the run of the box whose line has all of `words`.
    pub(super) fn show_run(&mut self, words: &[&str]) {
        self.press_id(WHICH);
        let has = |n: &Node<'_>| n.accesskit_node().label().is_some_and(|l| l != "Results of" && words.iter().all(|w| l.contains(w)));
        let top = self.by_id(WHICH).rect().bottom();
        let line = self.h.query_all_by(|_| true).find(|n| has(n) && n.accesskit_node().bounding_box().is_some() && n.rect().top() >= top);
        line.unwrap_or_else(|| panic!("no run {words:?}")).click();
        self.wait(1);
    }

    /// The row of the test `name`.
    pub(super) fn row(&self, name: &str) -> Node<'_> {
        self.h
            .query_all_by_role(Role::Row)
            .find(|r| r.accesskit_node().label().is_some_and(|l| l.contains(name)))
            .unwrap_or_else(|| panic!("no {name}"))
    }

    pub(super) fn row_says(&self, name: &str) -> String {
        self.row(name).accesskit_node().label().unwrap()
    }

    /// Clicks the test `name` in the list, beside its tick.
    pub(super) fn pick_test(&mut self, name: &str, button: PointerButton) {
        let at = self.row(name).rect().left_center() + eframe::egui::vec2(140.0, 0.0);
        self.hover(at);
        self.button(at, button, true);
        self.button(at, button, false);
        self.wait(1);
    }

    /// Presses `item` of the menu of a row, not the button of the ribbon with the same name.
    pub(super) fn press_menu(&mut self, item: &str) {
        let top = self.by_id("ecad.simulation.manage.part.tests").rect().top();
        self.h.query_all_by_label(item).rfind(|n| n.rect().top() > top).unwrap_or_else(|| panic!("no {item}")).click();
        self.wait(1);
    }

    /// What the page shown says, with which one it is before it.
    fn paper(&self) -> String {
        self.by_id(PAPER).accesskit_node().label().expect("it says what is on it")
    }

    fn reads(&self, words: &str) -> bool {
        self.h.query_all_by_label_contains(words).next().is_some()
    }

    /// Ticks the test at `place` of the list, or takes its tick off.
    fn tick_test(&mut self, name: &str) {
        let at = self.row(name).rect().left_center() + eframe::egui::vec2(20.0, 0.0);
        self.hover(at);
        self.button(at, eframe::egui::PointerButton::Primary, true);
        self.button(at, eframe::egui::PointerButton::Primary, false);
        self.wait(1);
    }

    /// Types where the file goes.
    fn export_to(&mut self, path: &str) {
        let at = Path::new(path);
        for (label, text) in [("Folder", at.parent().unwrap().to_str().unwrap()), ("Name", at.file_name().unwrap().to_str().unwrap())] {
            self.h.get_by_role_and_label(Role::TextInput, label).click();
            self.h.run_steps(2);
            self.h.key_press_modifiers(eframe::egui::Modifiers::COMMAND, Key::A);
            self.h.run_steps(1);
            self.h.get_by_role_and_label(Role::TextInput, label).type_text(text);
            self.h.run_steps(2);
        }
        self.wait(1);
    }

    /// Until what was asked for is over.
    fn until_written(&mut self) {
        for _ in 0..900 {
            if self.reads("Wrote ") || self.reads("was not written") {
                return;
            }
            self.h.run_steps(1);
        }
        panic!("nothing was written");
    }

    /// Puts another test in place of the first, and goes to Results.
    fn change_first(&mut self, json: &str) {
        self.part("Tests");
        self.pick_test(HOLDS, PointerButton::Primary);
        assert!(self.h.state_mut().take_test(json));
        self.part("Results");
    }
}

/// The three parts and the buttons of each; the grey one says why.
#[test]
fn manage_opens_on_tests_with_results_and_settings_after_it_and_buttons_of_their_own() {
    let mut s = Stage::new(Theme::LIGHT);
    s.enter();
    s.tab(Tab::Manage);
    let at = |s: &Stage, part: &str| s.by_id(&format!("ecad.simulation.manage.part.{}", part.to_lowercase())).rect().left();
    assert!(at(&s, "Tests") < at(&s, "Results") && at(&s, "Results") < at(&s, "Settings"));
    // On Tests without being asked.
    assert!(s.reads("+ Add step"));
    assert_eq!((s.in_ribbon("New"), s.in_ribbon("Export PDF"), s.in_ribbon("Add to project")), (Some(true), None, Some(false)));
    let grey = s.h.get_by_role_and_label(Role::Button, "Add to project").rect().center();
    s.hover(grey);
    s.wait(10);
    assert!(s.reads("The project file has no place for tests yet. A test is kept on this computer, or in a file with Save."));

    // With no test there is a line and no paper.
    s.part("Results");
    assert!(s.reads("There is no test yet. Make one in Tests, or load one there.") && !s.reads("As it will print"));
    assert_eq!((s.in_ribbon("New"), s.in_ribbon("Add to project")), (None, None));
    assert!(["Run test", "Run all", "Export PDF", "Save result\u{2026}"].iter().all(|name| s.in_ribbon(name) == Some(false)));
    s.press_id("ecad.simulation.manage.part.settings");
    assert_eq!((s.in_ribbon("New"), s.in_ribbon("Export PDF"), s.in_ribbon("Add to project")), (Some(true), None, None));
}

#[test]
fn a_click_shows_the_page_of_a_test_ticks_say_what_goes_in_and_tests_stays_as_it_was() {
    let mut s = Stage::with_tests(Theme::DARK);
    s.press_label("Close the blocks");
    s.pick_test(LONG, PointerButton::Primary);
    s.run_all();
    let before = (head(&mut s.h), doc(&mut s.h));
    s.part("Results");
    assert!(s.reads("4 of 4 ticked") && s.reads("page 1 of 7"));
    let summary = s.paper();
    assert!(summary.contains("1 OF 4 FAILED") && summary.contains("FAILED at step 8"), "{summary}");
    assert!(s.row_says(LOST).contains("failed at step 8"));
    s.pick_test(LOST, PointerButton::Primary);
    let page = s.paper();
    assert!(page.contains("Test 3 of 4") && page.contains("Pump contactor, page 3, column 2, row D"), "{page}");
    // It stays in sight while others are taken out before it.
    s.tick_test(HOLDS);
    assert!(s.paper().contains("Test 2 of 3") && s.paper().contains(LOST));
    s.press_label("Only failed");
    assert!(s.reads("1 of 4 ticked") && s.reads("page 2 of 2"));
    // One that does not go in can be read too.
    s.pick_test(APART, PointerButton::Primary);
    assert!(s.reads("not in the PDF") && s.paper().contains(APART) && s.paper().contains("PASSED"));
    s.press_label("Summary");
    let summary = s.paper();
    assert!(summary.contains("The project has 4 tests. 3 are not in this report:"), "{summary}");
    assert!([HOLDS, LONG, APART].iter().all(|name| summary.contains(name)), "{summary}");
    s.press_label("None");
    assert!(s.reads("Tick a test at the left.") && s.h.query_all_by(|n| n.author_id() == Some(PAPER)).next().is_none());
    assert!(s.by_id(GO).accesskit_node().is_disabled() && s.in_ribbon("Export PDF") == Some(false));

    // Escape leaves it as it is, and there is nothing to close it with.
    s.h.key_press(Key::Escape);
    s.wait(1);
    assert!(s.reads("0 of 4 ticked") && s.h.query_by_label("Cancel").is_none() && s.h.query_by_label("Close").is_none());
    s.part("Tests");
    assert!(s.reads("+ Add step") && !s.reads("As it will print"));
    assert!(s.h.query_by_label("Type to find a block").is_none(), "the blocks are closed as they were");
    let name = s.h.get_by_role_and_label(Role::TextInput, "Name of the test").accesskit_node().value();
    assert_eq!(name.as_deref(), Some(LONG), "the same test is open");
    // A tick belongs to its test, also where one before it is gone.
    s.part("Results");
    s.tick_test(LOST);
    s.part("Tests");
    s.pick_test(HOLDS, PointerButton::Primary);
    s.press_ribbon(SimulationRun::DeleteTest);
    s.wait(1);
    s.part("Results");
    assert!(s.reads("1 of 3 ticked") && s.paper().contains(LOST));
    assert_eq!((head(&mut s.h), doc(&mut s.h)), before, "nothing of it is in the project");
}

/// What came of each then, and what was changed since makes it outdated there as everywhere.
#[test]
fn an_earlier_run_shows_what_came_of_it_then_and_counts_nothing_from_before_a_change() {
    let mut s = Stage::with_tests(Theme::LIGHT);
    s.run_all();
    let changed = json!({"format": "ecad-test/1", "test": HOLDS, "steps": [{"check": "-K01", "is": "on"}]}).to_string();
    s.change_first(&changed);
    s.run_all();
    assert!(s.row_says(HOLDS).contains("failed at step 1") && s.reads("page 1 of 7"));
    assert!(s.paper().contains("2 OF 4 FAILED"));

    s.show_run(&["4 tests", "outdated: 1 of 4 failed"]);
    assert!(s.row_says(HOLDS).contains(", 8, outdated"), "its steps of then: {}", s.row_says(HOLDS));
    assert!(s.row_says(LONG).contains("passed") && s.row_says(LOST).contains("failed at step 8"));
    let summary = s.paper();
    assert!(summary.contains("1 OF 4 FAILED, 1 NOT PROVEN") && summary.contains("Ran on") && summary.contains("The run had 4 tests."), "{summary}");
    s.pick_test(HOLDS, PointerButton::Primary);
    let page = s.paper();
    assert!(page.contains("OLD TEST") && page.contains("-Q03") && page.contains("Ran on"), "{page}");

    // Its ticks are its own.
    s.tick_test(LONG);
    assert!(s.reads("3 of 4 ticked"));
    s.show_run(&["the last run of each test"]);
    assert!(s.reads("4 of 4 ticked"));

    // Another drawing: nothing of either counts.
    s.run("setprop", json!({"device": "-K01", "key": "description", "value": "First pump"}));
    s.wait(1);
    s.show_run(&["outdated: 1 of 4 failed"]);
    assert!([HOLDS, LONG, LOST, APART].iter().all(|name| s.row_says(name).contains("outdated")));
    assert!(s.paper().contains("4 OF 4 NOT PROVEN"));
    // To run them first is to go back to the last run of each, with the same ticks.
    s.tick_test(LOST);
    s.press_label("Run these 3 first");
    assert!(s.reads("Run 3 tests and export") && s.reads("3 of 4 ticked") && s.paper().contains("The project has 4 tests. 1 is not in this report:"));
}

#[test]
fn a_test_that_failed_leads_to_its_device_from_its_row() {
    let mut s = Stage::with_tests(Theme::DARK);
    s.run_all();
    s.part("Results");
    s.pick_test(HOLDS, PointerButton::Secondary);
    assert!(!s.reads("Go to "), "it passed");
    s.pick_test(LOST, PointerButton::Secondary);
    s.press_label("Go to -K01");
    assert!(s.h.state().shell.state.tab() == Tab::Live);
}

/// Run test means the test whose page is shown.
#[test]
fn a_test_is_run_from_results_and_stays_there() {
    let mut s = Stage::with_tests(Theme::LIGHT);
    s.part("Results");
    assert!(s.reads("Nothing was run yet. Press Run all, and the page of each test is shown here."));
    assert_eq!(s.in_ribbon("Run test"), Some(false), "none is picked");
    s.pick_test(APART, PointerButton::Primary);
    s.press_ribbon(SimulationRun::RunTest);
    s.wait(5);
    assert!(s.row_says(APART).contains("passed") && s.row_says(LOST).contains("not run"));
    assert!(s.paper().contains("Test 4 of 4") && s.paper().contains("PASSED"));
}

/// Found by its name it leads to Results from another workspace and from another part of Manage, and writes nothing.
#[test]
fn export_pdf_found_by_its_name_leads_to_results() {
    let mut s = Stage::with_tests(Theme::DARK);
    s.run_all();
    let search = |s: &mut Stage| {
        s.h.key_press_modifiers(Modifiers::COMMAND, Key::Space);
        s.wait(1);
        s.h.state_mut().search.query = "export pdf".into();
        s.wait(1);
        s.h.get_all_by_label_contains("Export PDF of the test results").next().unwrap().click();
        s.wait(2);
    };
    let is_there = |s: &Stage| {
        s.h.state().shell.state.workspace == Workspace::Simulation && s.reads("As it will print") && !s.reads("Wrote ") && s.reads("4 of 4 ticked")
    };
    search(&mut s);
    assert!(is_there(&s), "from Tests");
    s.part("Tests");
    s.h.state_mut().choose_workspace(Workspace::Draw);
    s.wait(1);
    search(&mut s);
    assert!(is_there(&s), "from Draw");
}

/// One for each cause, and none of them ever counts as passed.
#[test]
fn a_result_that_does_not_count_is_named_with_its_cause_and_never_passes() {
    let mut s = Stage::with_tests(Theme::LIGHT);
    s.part("Results");
    assert!(s.reads("4 of them have no result that counts now") && s.reads("Run 4 tests and export"));
    s.run_all();

    // Only the first was changed.
    s.change_first(&json!({"format": "ecad-test/1", "test": HOLDS, "steps": [{"wait_ms": 5}]}).to_string());
    assert!(s.reads("1 of them has no result that counts now") && s.reads("the test was changed after it ran"));
    s.press_label("Put them in as they are");
    let page = s.paper();
    let one_line = page.replace('\n', " ");
    assert!(page.contains("OLD TEST") && one_line.contains("before the test was changed"), "{page}");
    assert!(page.contains("1 OF 4 FAILED, 1 NOT PROVEN"), "{page}");
    s.press_label("Leave them out");
    let page = s.paper();
    assert!(page.contains("1 is not in this report:") && page.contains("1 OF 3 FAILED"), "{page}");

    s.setup(r#"{ "supply": "400/230 V 3~ 50 Hz", "figures": { "coil_pulls_in_ms": 25 } }"#);
    s.wait(1);
    s.press_label("Put them in as they are");
    assert!(s.reads("the Settings were changed after it ran"));
    let page = s.paper();
    assert!(page.contains("OLD SETTINGS") && page.contains("4 OF 4 NOT PROVEN"), "{page}");

    s.run("setprop", json!({"device": "-K01", "key": "description", "value": "First pump"}));
    s.wait(1);
    assert!(s.reads("the drawing was changed after it ran") && !s.reads("the Settings were changed after it ran"));
    let page = s.paper();
    assert!(page.contains("OLD DRAWING") && !page.lines().any(|line| line == "FAILED"), "{page}");
}

#[test]
fn those_without_a_result_run_first_and_one_that_cannot_goes_in_with_the_reason() {
    let mut s = Stage::with_tests(Theme::DARK);
    s.load_these(&json!([{"test": "Wrong", "steps": [{"do": "press", "what": "-S99"}]}]));
    s.part("Results");
    assert!(s.reads("5 of them have no result that counts now") && s.reads("Wrong: cannot run: "));
    let path = s.file("new/all of them.pdf");
    s.export_to(&path);
    // By the ribbon, as the choices stand.
    s.press_ribbon(SimulationRun::ExportTests);
    s.until_written();
    let page = s.paper();
    assert!(
        page.contains("1 OF 5 FAILED, 1 NOT PROVEN") && page.contains("NOT RUN") && page.contains("-S99") && !page.contains("runs first"),
        "{page}"
    );
    let file = std::fs::read(&path).unwrap();
    assert!(file.starts_with(b"%PDF-") && file.len() > 5_000);
    // They stand so in the list from then on.
    assert!(s.reads("1 of them has no result that counts now"));

    // Stopped, nothing is written, and nothing runs on.
    s.setup(r#"{ "supply": "400/230 V 3~ 50 Hz", "figures": { "coil_pulls_in_ms": 25 } }"#);
    s.wait(1);
    let other = s.file("other.pdf");
    s.export_to(&other);
    // One that takes a while.
    s.load_these(&json!([{"test": "Slow", "steps": [{"wait_ms": 500_000}]}]));
    s.press_ribbon(SimulationRun::ExportTests);
    s.press_label("Stop test");
    s.wait(3);
    assert!(!Path::new(&other).exists() && s.h.query_by_label("Stop test").is_none());
}

#[test]
fn a_file_that_is_there_is_named_and_one_that_cannot_be_written_loses_nothing() {
    let mut s = Stage::with_tests(Theme::LIGHT);
    s.run_all();
    s.part("Results");
    let path = s.file("tests.pdf");
    std::fs::write(&path, "another").unwrap();
    s.export_to(&path);
    assert!(s.reads("A file of that name is there from Today "));
    s.press_id(GO);
    assert!(s.reads("Wrote "));
    assert!(std::fs::read(&path).unwrap().starts_with(b"%PDF-"));

    // One that came there after the person read that there is none is not written over at once.
    let path = s.file("later.pdf");
    s.export_to(&path);
    assert!(!s.reads("A file of that name"));
    std::fs::write(&path, "another").unwrap();
    s.press_id(GO);
    assert!(s.reads("A file of that name has come there meanwhile"));
    assert_eq!(std::fs::read(&path).unwrap(), b"another");
    s.press_id(GO);
    assert!(s.reads("Wrote "));

    // Its folder is a file.
    let path = format!("{path}/no.pdf");
    s.export_to(&path);
    s.press_id(GO);
    assert!(s.reads("was not written") && s.reads("The results are all still here."));
    assert!(s.reads("4 of 4 ticked") && s.paper().contains("1 OF 4 FAILED"));
}

/// As a reader has it that lets nobody else write: only Windows has that.
#[cfg(windows)]
#[test]
fn a_file_that_is_open_in_a_reader_is_said_and_stays_as_it_is() {
    use std::os::windows::fs::OpenOptionsExt;
    let mut s = Stage::with_tests(Theme::DARK);
    s.run_all();
    s.part("Results");
    let path = s.file("open.pdf");
    std::fs::write(&path, "in the reader").unwrap();
    s.export_to(&path);
    let reader = std::fs::OpenOptions::new().read(true).share_mode(1).open(&path).unwrap();
    s.press_id(GO);
    assert!(s.reads("was not written") && s.reads("If it is open in a reader"));
    drop(reader);
    assert_eq!(std::fs::read(&path).unwrap(), b"in the reader");
    s.press_id(GO);
    assert!(s.reads("Wrote "));
}

fn take(s: &mut Stage, to: &Path, name: &str) {
    s.hover(eframe::egui::pos2(960.0, 1040.0));
    s.wait(1);
    println!("{name}");
    shot(&s.h, &s.deltas, &to.join(format!("{name}.png"))).expect("a graphics adapter, also one in software");
}

/// The file of an issued project that has no report page: on A4, upright.
#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_file_on_a4() {
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let mut s = Stage::with_tests(Theme::LIGHT);
    let d = doc(&mut s.h);
    let made = d.page_order().iter().filter(|page| ecad_electrical::pages::generated::kind_of(&d, **page).is_some());
    for page in made.map(|page| page.hex()).collect::<Vec<_>>() {
        s.run("deletepage", json!({"page": page}));
    }
    s.run("projectprops", json!({"title": "Demo pump", "drawing_number": "DEMO-001"}));
    s.run("revision", json!({"description": "First issue", "drawn": "AB"}));
    s.run("issuerevision", json!({}));
    s.run_all();
    s.part("Results");
    take(&mut s, &to, "20-a4-light");
    s.export_to(to.join("demo-tests-a4.pdf").to_str().unwrap());
    s.press_id(GO);
    s.until_written();
}

/// Tests, and Results with a test that failed, the summary, an earlier run, outdated ones and nothing yet, the grey button's words, in German
/// and in a small window, and the file itself.
fn pictures_of_results(to: &Path, theme: Theme, name: &str) {
    let mut s = Stage::with_tests(theme);
    take(&mut s, to, &format!("01-tests-{name}"));
    let grey = s.h.get_by_role_and_label(Role::Button, "Add to project").rect().center();
    s.hover(grey);
    s.wait(10);
    println!("grey");
    shot(&s.h, &s.deltas, &to.join(format!("02-add-to-project-{name}.png"))).expect("a graphics adapter, also one in software");
    s.part("Results");
    take(&mut s, to, &format!("03-nothing-yet-{name}"));
    s.run_all();
    take(&mut s, to, &format!("04-summary-{name}"));
    s.pick_test(LOST, PointerButton::Primary);
    take(&mut s, to, &format!("05-failed-{name}"));
    s.pick_test(LOST, PointerButton::Secondary);
    s.wait(4);
    println!("menu");
    shot(&s.h, &s.deltas, &to.join(format!("06-go-to-{name}.png"))).expect("a graphics adapter, also one in software");
    s.h.key_press(Key::Escape);
    s.wait(1);
    s.tick_test(APART);
    s.pick_test(APART, PointerButton::Primary);
    take(&mut s, to, &format!("07-not-ticked-{name}"));
    s.tick_test(APART);
    s.change_first(&json!({"format": "ecad-test/1", "test": HOLDS, "steps": [{"wait_ms": 5}]}).to_string());
    s.pick_test(HOLDS, PointerButton::Primary);
    s.press_label("Put them in as they are");
    take(&mut s, to, &format!("08-one-outdated-{name}"));
    s.run_all();
    s.press_id(WHICH);
    s.wait(4);
    println!("box");
    shot(&s.h, &s.deltas, &to.join(format!("09-the-runs-{name}.png"))).expect("a graphics adapter, also one in software");
    s.h.key_press(Key::Escape);
    s.wait(1);
    s.show_run(&["outdated: 1 of 4 failed"]);
    take(&mut s, to, &format!("10-earlier-run-{name}"));
    s.export_to(to.join("demo-tests-earlier.pdf").to_str().unwrap());
    s.press_id(GO);
    if !s.reads("Wrote ") {
        s.press_id(GO);
    }
    s.until_written();
    take(&mut s, to, &format!("11-written-{name}"));
    s.show_run(&["the last run of each test"]);
    s.h.set_size(eframe::egui::vec2(1100.0, 700.0));
    s.wait(2);
    println!("small");
    shot(&s.h, &s.deltas, &to.join(format!("12-small-{name}.png"))).expect("a graphics adapter, also one in software");
    s.h.set_size(eframe::egui::vec2(1920.0, 1080.0));
    s.wait(1);
    s.h.state_mut().language_command("ui.language de");
    s.wait(2);
    s.pick_test(LOST, PointerButton::Primary);
    take(&mut s, to, &format!("13-german-{name}"));
    s.h.set_size(eframe::egui::vec2(1100.0, 700.0));
    s.wait(2);
    println!("small german");
    shot(&s.h, &s.deltas, &to.join(format!("14-small-german-{name}.png"))).expect("a graphics adapter, also one in software");
    let mut s = Stage::new(theme);
    s.enter();
    s.tab(Tab::Manage);
    s.part("Results");
    take(&mut s, to, &format!("15-no-test-{name}"));
}

#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_pictures_of_results_in_the_dark() {
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    pictures_of_results(&to, Theme::DARK, "dark");
}

#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_pictures_of_results_in_the_light() {
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    pictures_of_results(&to, Theme::LIGHT, "light");
}
