//! The results of the tests as a PDF, on the demo project, as "The results as a PDF" in `docs/user/simulation.md` has it.

use std::path::Path;

use ecad_app::commands::ribbon::SimulationRun;
use ecad_widgets::Theme;
use eframe::egui::{Key, Role};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};

use super::stage::Stage;
use crate::canvas::mouse::shot;
use crate::pages::project_panel::{doc, head, shots};

const HOLDS: &str = "The pump holds and trips";
const LOST: &str = "The supply is lost while it runs";
const LONG: &str = "The pump starts and stops";
const APART: &str = "Nothing happens by itself";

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
    fn with_tests(theme: Theme) -> Stage {
        let mut s = Stage::new(theme);
        s.page("Control");
        s.enter();
        s.setup(r#"{ "supply": "400/230 V 3~ 50 Hz" }"#);
        s.open_tests();
        s.load_these(&tests());
        s
    }

    fn export(&mut self) {
        self.press_ribbon(SimulationRun::ExportTests);
        self.wait(1);
    }

    /// What the page shown says, with which one it is before it.
    fn paper(&self) -> String {
        let is_it = |n: &egui_kittest::Node<'_>| n.accesskit_node().label().is_some_and(|l| l.contains(" of ") && l.contains('\n'));
        self.h.query_all_by_role(Role::Image).find(is_it).and_then(|n| n.accesskit_node().label()).expect("a page is shown")
    }

    fn reads(&self, words: &str) -> bool {
        self.h.query_all_by_label_contains(words).next().is_some()
    }

    /// Ticks the test at `place` of the list, or takes its tick off.
    fn tick_test(&mut self, name: &str) {
        let row = self.h.query_all_by_role(Role::Row).find(|r| r.accesskit_node().label().is_some_and(|l| l.contains(name))).expect("a row");
        let at = row.rect().left_center() + eframe::egui::vec2(20.0, 0.0);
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

    /// Sets the check of the first test at `from` to look for another thing: the test is changed.
    fn change_first(&mut self, json: &str) {
        self.h.get_all_by_label_contains(HOLDS).next().unwrap().click();
        self.wait(1);
        assert!(self.h.state_mut().take_test(json));
        self.wait(1);
    }
}

#[test]
fn what_is_ticked_goes_in_and_closing_it_puts_manage_back() {
    let mut s = Stage::with_tests(Theme::DARK);
    s.press_label("Close the blocks");
    s.run_all();
    let before = (head(&mut s.h), doc(&mut s.h));
    s.export();
    assert!(s.reads("4 of 4 ticked") && s.reads("page 1 of 7"));
    let summary = s.paper();
    assert!(summary.contains("1 OF 4 FAILED") && summary.contains("FAILED at step 8"), "{summary}");
    // A click on a test leads to its page, and the ticks to what is in it.
    s.h.get_all_by_label_contains(LOST).next().unwrap().click();
    s.wait(1);
    let page = s.paper();
    assert!(page.contains("Test 3 of 4") && page.contains("Pump contactor, page 3, column 1, row C"), "{page}");
    s.press_label("Only failed");
    assert!(s.reads("1 of 4 ticked") && s.reads("page 2 of 2"));
    s.press_label("Previous page");
    let summary = s.paper();
    assert!(summary.contains("The project has 4 tests. 3 are not in this report:"), "{summary}");
    assert!([HOLDS, LONG, APART].iter().all(|name| summary.contains(name)), "{summary}");
    s.tick_test(APART);
    assert!(s.reads("2 of 4 ticked") && s.reads("page 1 of 3"));
    s.press_label("None");
    let go = s.h.get_by_role_and_label(Role::Button, "Export PDF");
    assert!(go.accesskit_node().is_disabled());

    // The cross, Cancel, the button again and Escape: the steps are there as before, with the blocks closed.
    for close in ["Close", "Cancel", "", "Escape"] {
        if close == "Escape" {
            s.h.key_press(Key::Escape);
            s.wait(1);
        } else if close.is_empty() {
            s.export();
        } else {
            s.press_label(close);
        }
        assert!(!s.reads("As it will print") && s.reads("+ Add step"), "{close}");
        assert!(s.h.query_by_label("Type to find a block").is_none(), "{close}");
        s.export();
        assert!(s.reads("4 of 4 ticked"), "{close}");
    }
    assert_eq!((head(&mut s.h), doc(&mut s.h)), before, "nothing of it is in the project");
}

/// One for each cause, and none of them ever counts as passed.
#[test]
fn a_result_that_does_not_count_is_named_with_its_cause_and_never_passes() {
    let mut s = Stage::with_tests(Theme::LIGHT);
    s.export();
    assert!(s.reads("4 of them have no result that counts now") && s.reads("Run 4 tests and export"));
    assert!(s.paper().contains("runs first") && s.paper().contains("4 OF 4 NOT PROVEN"));
    s.press_label("Cancel");
    s.run_all();

    // Only the first was changed.
    s.change_first(&json!({"format": "ecad-test/1", "test": HOLDS, "steps": [{"wait_ms": 5}]}).to_string());
    s.export();
    assert!(s.reads("1 of them has no result that counts now") && s.reads("the test was changed after it ran"));
    s.press_label("Put them in as they are");
    let page = s.paper();
    let one_line = page.replace('\n', " ");
    assert!(page.contains("OLD TEST") && one_line.contains("before the test was changed"), "{page}");
    assert!(page.contains("1 OF 4 FAILED, 1 NOT PROVEN"), "{page}");
    s.press_label("Leave them out");
    let page = s.paper();
    assert!(page.contains("1 is not in this report:") && page.contains("1 OF 3 FAILED"), "{page}");
    s.press_label("Cancel");

    s.setup(r#"{ "supply": "400/230 V 3~ 50 Hz", "figures": { "coil_pulls_in_ms": 25 } }"#);
    s.wait(1);
    s.export();
    assert!(s.reads("the Settings were changed after it ran"));
    s.press_label("Put them in as they are");
    let page = s.paper();
    assert!(page.contains("OLD SETTINGS") && page.contains("4 OF 4 NOT PROVEN"), "{page}");
    s.press_label("Cancel");

    s.run("setprop", json!({"device": "-K01", "key": "description", "value": "First pump"}));
    s.wait(1);
    s.export();
    assert!(s.reads("the drawing was changed after it ran") && !s.reads("the Settings were changed after it ran"));
    s.press_label("Put them in as they are");
    let page = s.paper();
    assert!(page.contains("OLD DRAWING") && !page.lines().any(|line| line == "FAILED"), "{page}");
}

#[test]
fn those_without_a_result_run_first_and_one_that_cannot_goes_in_with_the_reason() {
    let mut s = Stage::with_tests(Theme::DARK);
    s.load_these(&json!([{"test": "Wrong", "steps": [{"do": "press", "what": "-S99"}]}]));
    s.export();
    assert!(s.reads("5 of them have no result that counts now") && s.reads("Wrong: cannot run: "));
    let page = s.paper();
    assert!(page.contains("NOT RUN") && page.contains("-S99"), "{page}");
    let path = s.file("new/all of them.pdf");
    s.export_to(&path);
    s.press_label("Run 4 tests and export");
    s.until_written();
    let page = s.paper();
    assert!(page.contains("1 OF 5 FAILED, 1 NOT PROVEN") && !page.contains("runs first"), "{page}");
    let file = std::fs::read(&path).unwrap();
    assert!(file.starts_with(b"%PDF-") && file.len() > 5_000);
    // They stand so in the list from then on.
    assert!(s.reads("1 of them has no result that counts now"));

    // Stopped by Cancel nothing is written, and nothing runs on.
    s.setup(r#"{ "supply": "400/230 V 3~ 50 Hz", "figures": { "coil_pulls_in_ms": 25 } }"#);
    s.wait(1);
    let other = s.file("other.pdf");
    s.export_to(&other);
    s.h.get_by_label("Run 4 tests and export").click();
    s.h.run_steps(1);
    s.press_label("Cancel");
    s.wait(3);
    assert!(!Path::new(&other).exists() && s.h.query_by_label("Stop test").is_none());
}

#[test]
fn a_file_that_is_there_is_named_and_one_that_cannot_be_written_loses_nothing() {
    let mut s = Stage::with_tests(Theme::LIGHT);
    s.run_all();
    s.export();
    let path = s.file("tests.pdf");
    std::fs::write(&path, "another").unwrap();
    s.export_to(&path);
    assert!(s.reads("A file of that name is there from Today "));
    s.press_label("Export PDF");
    assert!(s.reads("Wrote "));
    assert!(std::fs::read(&path).unwrap().starts_with(b"%PDF-"));

    // One that came there after the person read that there is none is not written over at once.
    let path = s.file("later.pdf");
    s.export_to(&path);
    assert!(!s.reads("A file of that name"));
    std::fs::write(&path, "another").unwrap();
    s.press_label("Export PDF");
    assert!(s.reads("A file of that name has come there meanwhile"));
    assert_eq!(std::fs::read(&path).unwrap(), b"another");
    s.press_label("Export PDF");
    assert!(s.reads("Wrote "));

    // Its folder is a file.
    let path = format!("{path}/no.pdf");
    s.export_to(&path);
    s.press_label("Export PDF");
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
    s.export();
    let path = s.file("open.pdf");
    std::fs::write(&path, "in the reader").unwrap();
    s.export_to(&path);
    let reader = std::fs::OpenOptions::new().read(true).share_mode(1).open(&path).unwrap();
    s.press_label("Export PDF");
    assert!(s.reads("was not written") && s.reads("If it is open in a reader"));
    drop(reader);
    assert_eq!(std::fs::read(&path).unwrap(), b"in the reader");
    s.press_label("Export PDF");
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
    s.export();
    take(&mut s, &to, "10-a4-light");
    s.export_to(to.join("demo-tests-a4.pdf").to_str().unwrap());
    s.press_label("Export PDF");
    s.until_written();
}

/// The export with its three choices, and the file itself, in English and in German.
#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_pictures_of_the_export() {
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    for (theme, name) in [(Theme::DARK, "dark"), (Theme::LIGHT, "light")] {
        let mut s = Stage::with_tests(theme);
        s.export();
        take(&mut s, &to, &format!("01-nothing-ran-{name}"));
        s.press_label("Cancel");
        s.run_all();
        s.export();
        take(&mut s, &to, &format!("02-all-ran-{name}"));
        s.press_label("Next page");
        take(&mut s, &to, &format!("03-second-page-{name}"));
        s.export_to(to.join("demo-tests.pdf").to_str().unwrap());
        s.press_label("Export PDF");
        s.until_written();
        take(&mut s, &to, &format!("04-written-{name}"));
        s.press_label("Cancel");
        s.change_first(&json!({"format": "ecad-test/1", "test": HOLDS, "steps": [{"wait_ms": 5}]}).to_string());
        s.export();
        for (choice, shot) in [("Run it first", "05"), ("Put them in as they are", "06"), ("Leave them out", "07")] {
            s.press_label(choice);
            take(&mut s, &to, &format!("{shot}-old-test-{name}"));
        }
        s.press_label("Cancel");
        s.run("setprop", json!({"device": "-K01", "key": "description", "value": "Pump contactor of the first pump"}));
        s.wait(2);
        s.export();
        s.press_label("Put them in as they are");
        take(&mut s, &to, &format!("08-old-drawing-{name}"));
        s.export_to(to.join("demo-tests-old.pdf").to_str().unwrap());
        s.press_label("Export PDF");
        if !s.reads("Wrote ") {
            s.press_label("Export PDF");
        }
        s.until_written();
        s.press_label("Cancel");
        s.run("setdefault", json!({"key": "print.language", "value": "german"}));
        s.wait(1);
        s.run_all();
        s.h.state_mut().language_command("ui.language de");
        s.wait(2);
        s.export();
        take(&mut s, &to, &format!("09-german-{name}"));
        s.h.state_mut().language_command("ui.language en");
        s.wait(2);
        s.export_to(to.join("demo-tests-german.pdf").to_str().unwrap());
        s.press_label("Export PDF");
        s.until_written();
    }
}
