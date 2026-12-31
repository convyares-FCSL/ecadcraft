//! A test run on the pages of the demo project, as "A test, step by step" in `docs/user/simulation.md` has it, and values set by hand as
//! "Values" there does.

use ecad_app::commands::ribbon::SimulationRun;
use ecad_app::simulation::script::Kept;
use ecad_simulation::run::State;
use ecad_simulation::script::Outcome;
use ecad_widgets::Theme;
use eframe::egui::{Modifiers, PointerButton, Role};
use egui_kittest::kittest::Queryable;

use super::stage::{START, Stage};
use crate::pages::project_panel::{doc, head};

pub(super) const PUMP: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/demo/test-pump.json");

impl Stage {
    /// Lets the test that runs go on to its end.
    pub(super) fn run_out(&mut self) {
        self.h.state_mut().set_simulation_speed(10.0);
        for _ in 0..100 {
            if self.h.query_by_label("Stop test").is_none() {
                return;
            }
            self.wait(1);
        }
        panic!("the test does not end");
    }

    /// The test as it is kept for the project.
    fn kept(&self) -> String {
        let mut of = self.h.state().shell.views.projects.values().filter_map(|v| v.simulated_tests.tests.get(v.simulated_tests.open));
        of.next().map(|t| t.text.clone()).unwrap_or_default()
    }

    pub(super) fn outcome(&mut self) -> Outcome {
        let to = tempfile::tempdir().unwrap();
        let path = to.path().join("result.json");
        self.h.state_mut().save_test(Kept::Outcome, path.to_str().unwrap());
        serde_json::from_str(&std::fs::read_to_string(&path).expect("a result was written")).unwrap()
    }
}

#[test]
fn the_test_of_the_demo_passes_on_the_page_and_leaves_the_project_as_it_was() {
    let mut s = Stage::new(Theme::DARK);
    s.page("Control");
    let before = (head(&mut s.h), doc(&mut s.h));
    s.enter();
    s.run_fed();
    s.h.state_mut().load_test(PUMP);
    s.wait(1);
    s.h.get_by_label("Run test").click();
    s.wait(4);
    assert!(s.h.get_all_by_label("Step 6 of 26").next().is_some());
    assert_eq!(s.state("-K01"), Some(State::PulledIn), "the circuit shown is the test's");

    // What a person does meanwhile is refused, and changes nothing.
    let breaker = s.state("-Q03");
    s.click(super::stage::BREAKER);
    s.wait(1);
    assert_eq!(s.state("-Q03"), breaker);
    let refusal = s.h.state().shell.tools.intent.refusal.clone().expect("it is said");
    assert_eq!(refusal.why, "A test is running. Stop it to work the circuit by hand.");

    s.run_out();
    s.wait(1);
    // In the line, and said to a screen reader.
    assert!(s.h.get_all_by_label("Test passed").next().is_some());
    let outcome = s.outcome();
    assert!(outcome.passed && outcome.steps.iter().all(|x| x.ok == Some(true)), "{outcome:?}");
    // As the test left it, and by hand again.
    assert_eq!(s.state("-K01"), Some(State::Off));
    s.click(START);
    s.wait(3);
    assert_eq!(s.state("-K01"), Some(State::PulledIn));
    s.press_ribbon(SimulationRun::Stop);
    assert_eq!((head(&mut s.h), doc(&mut s.h)), before, "a test writes nothing");
    assert!(s.kept().contains("The pump starts, holds and stops"), "it is there next time");
}

#[test]
fn a_test_that_fails_says_what_it_found_and_no_other_text_takes_its_place() {
    let mut s = Stage::new(Theme::DARK);
    s.page("Control");
    s.enter();
    s.run_fed();
    let text = |ms: u32| {
        format!(
            r#"{{ "format": "ecad-test/1", "test": "Too soon", "steps": [
            {{ "do": "press", "what": "-S02" }}, {{ "check": "-K01", "is": "on", "within_ms": {ms} }}, {{ "wait_ms": 100 }} ] }}"#
        )
    };
    assert!(s.h.state_mut().take_test(&text(10)));
    s.wait(1);
    s.h.get_by_label("Run test").click();
    s.wait(3);
    assert!(s.h.get_all_by_label("Test failed at step 2").next().is_some());
    let outcome = s.outcome();
    let ok: Vec<_> = outcome.steps.iter().map(|x| x.ok).collect();
    assert_eq!((outcome.passed, ok), (false, vec![Some(true), Some(false), None]));
    s.h.get_by_label(outcome.steps[1].found.as_deref().unwrap());

    let old = s.kept();
    for (wrong, says) in [
        ("no test at all", "this is not a test"),
        (r#"{"format":"ecad-test/1","test":"x","steps":[{"wait_ms":1},{"do":"fly","what":"-K01"}]}"#, "Step 2: "),
    ] {
        assert!(!s.h.state_mut().take_test(wrong));
        s.wait(1);
        assert!(s.h.query_all_by_label_contains(says).next().is_some(), "{says}");
        assert_eq!(s.kept(), old, "the old one stays");
    }
    s.h.get_by_label("Put it back").click();
    s.wait(1);
    // A name the circuit does not have is said at its step, and the test does not run.
    assert!(s.h.state_mut().take_test(&text(200).replace("-K01", "-K77")));
    s.wait(1);
    s.h.get_by_label("nothing is called -K77, or more than one thing is");
    s.h.get_by_label("Run test").click();
    s.wait(1);
    assert!(s.h.query_by_label("Stop test").is_none());
}

/// A file with names alone gets its ids whether it is loaded before the first Run or after it, and is as its file has it still. From then on
/// the test follows its devices, says when one is deleted, and does not run until that is put right.
#[test]
fn a_test_follows_the_devices_of_the_drawing() {
    let first = |is_run_first: bool| {
        let mut s = Stage::new(Theme::DARK);
        s.page("Control");
        s.enter();
        if is_run_first {
            s.run_fed();
        }
        s.h.state_mut().load_test(PUMP);
        s.wait(1);
        s
    };
    let (mut s, after) = (first(false), first(true));
    // Every one of its 26 steps is about a device. The demo is another project each time, with ids of its own.
    let ids = |s: &Stage| s.kept().matches("\"id\"").count();
    assert_eq!((ids(&s), ids(&after)), (26, 26), "{}", s.kept());
    let is_saved = |s: &Stage| s.h.state().shell.views.projects.values().any(|v| v.simulated_tests.tests.iter().any(|t| t.saved));
    assert!(is_saved(&s) && is_saved(&after), "ids are no change of a test");
    drop(after);
    s.restart();
    s.page("Control");

    let d = doc(&mut s.h);
    let [contactor, button] = ["-K01", "-S02"].map(|tag| {
        let is_it = |c: &&ecad_model::DeviceId| ecad_electrical::devices::tags::tag_shown_of(&d, **c).as_deref() == Some(tag);
        *d.devices().keys().find(is_it).unwrap()
    });
    s.run("setprop", serde_json::json!({"device": contactor.hex(), "key": "tag", "value": "-K77"}));
    s.enter();
    assert!(s.kept().contains("-K77") && !s.kept().contains("-K01"), "{}", s.kept());
    assert!(!is_saved(&s), "its file has another name");
    s.run_fed();
    s.h.get_by_label("Run test").click();
    s.wait(4);
    s.run_out();
    let outcome = s.outcome();
    assert!(outcome.passed && outcome.steps.iter().any(|x| x.step.contains("-K77")), "{outcome:?}");
    s.press_ribbon(SimulationRun::Stop);

    // Both its symbols, the button and the contact that tells the PLC: with one of them left it is still in the drawing. It has a place on the
    // panel too, with nothing of its own drawn there.
    let of = ecad_model::Subject::Device(button);
    let symbols: Vec<_> = d.representations_of(of).filter(|(_, r)| !r.items.is_empty()).map(|(_, r)| (r.page, r.items[0])).collect();
    assert_eq!(symbols.len(), 2);
    for (page, item) in symbols {
        s.show(page);
        let app = s.h.state_mut();
        let project = app.project().unwrap().clone();
        let handle = project.read(&mut app.cad.session, |p, _| p.pages[&page].map.item(item)).unwrap().unwrap();
        s.run("erase", serde_json::json!({"handles": [handle.hex()]}));
    }
    s.page("Control");
    s.wait(1);
    let kept = s.kept();
    assert!(kept.contains("-S02"), "the step stays");
    // At the step that is about it, and at no other.
    let is_said = |s: &Stage| {
        let at: Vec<f32> = s.h.query_all_by_label("not in the drawing").map(|n| n.rect().top()).collect();
        let steps =
            s.short().iter().enumerate().filter(|(_, step)| step.ends_with("-S02")).map(|(i, _)| s.step_row(i + 1).bottom()).collect::<Vec<_>>();
        !at.is_empty() && at.iter().all(|y| steps.iter().any(|row| (y - row).abs() < 6.0))
    };
    s.tab(ecad_app::shell::Tab::Manage);
    s.h.get_by_label("Tests").click();
    s.wait(1);
    assert!(is_said(&s), "Manage says it before anything runs");
    s.tab(ecad_app::shell::Tab::Live);
    s.run_fed();
    s.h.get_by_label("Run test").click();
    s.wait(1);
    assert!(s.h.query_by_label("Stop test").is_none(), "it does not run");
    assert!(s.h.query_all_by_label("not in the drawing").next().is_some());
    assert_eq!(s.kept(), kept);
}

#[test]
fn a_slider_sets_a_sensor_and_an_output_and_the_inputs_read_them() {
    let mut s = Stage::new(Theme::LIGHT);
    let page = s.analogue_page();
    s.enter();
    s.show(page);
    s.run_fed();
    s.wait(2);
    // Both are on this page, and are put on Operate at once.
    s.h.get_by_label("Operate card menu").click();
    s.wait(1);
    s.h.get_by_label("Add what is on this page").click();
    s.wait(1);
    let value = |s: &mut Stage, name: &str| s.value(name);
    assert_eq!(value(&mut s, "-A94:AI0").as_deref(), Some("4 mA"));
    // To the middle of its range, and the input follows while the button is down.
    let slider = s.h.get_by_role_and_label(Role::Slider, "-B91").rect();
    s.hover(slider.left_center() + eframe::egui::vec2(8.0, 0.0));
    s.button(slider.left_center() + eframe::egui::vec2(8.0, 0.0), PointerButton::Primary, true);
    s.hover(slider.center());
    assert_eq!((value(&mut s, "-B91").as_deref(), value(&mut s, "-A94:AI0").as_deref()), (Some("5 bar"), Some("12 mA")));
    s.button(slider.center(), PointerButton::Primary, false);
    // Typed, by an output; one that is outside is refused in the engine's words and the value stays.
    let field = "Value of -A93:AO0, 4..20 mA";
    for (typed, reads) in [("6.5", "6.5 mA"), ("25", "6.5 mA")] {
        s.h.get_by_label(field).click();
        s.h.run_steps(2);
        s.h.key_press_modifiers(Modifiers::COMMAND, eframe::egui::Key::A);
        s.h.run_steps(1);
        s.h.get_by_label(field).type_text(typed);
        s.h.run_steps(2);
        s.h.key_press(eframe::egui::Key::Enter);
        s.wait(1);
        assert_eq!(value(&mut s, "-A94:AI1").as_deref(), Some(reads));
    }
    s.h.get_by_label("25 is not one of its values: it takes 4..20 mA");
}

#[test]
fn a_step_is_added_by_a_click_on_the_page_and_a_test_brings_its_own_supply() {
    let mut s = Stage::new(Theme::DARK);
    s.page("Control");
    s.enter();
    s.run_fed();
    s.click(START);
    s.wait(3);
    s.click_with(START, PointerButton::Secondary);
    s.wait(1);
    s.h.get_by_label("Add to script\u{2026}").click();
    s.wait(1);
    s.h.get_by_label("Step for -S02");
    s.h.get_by_label("press").click();
    s.wait(1);
    let kept = s.kept();
    assert!(kept.contains(r#""do": "press""#) && kept.contains(r#""what": "-S02""#), "{kept}");

    let text = r#"{ "format": "ecad-test/1", "test": "Other mains", "setup": { "supply": "230 V 1~ 50 Hz" }, "steps": [{ "wait_ms": 20 }] }"#;
    assert!(s.h.state_mut().take_test(text));
    s.wait(1);
    s.h.get_by_label("Run test").click();
    s.wait(2);
    s.run_out();
    assert!(s.outcome().passed);
    assert!(s.h.query_by_label_contains("230 V 1~ 50 Hz").is_some(), "the line says what feeds it");
}

/// Told in German on the screen, and written in English: a file is the same for everyone.
#[test]
fn what_a_test_found_is_told_in_the_language_shown_and_filed_in_english() {
    let mut s = Stage::new(Theme::DARK);
    s.page("Control");
    s.enter();
    s.h.state_mut().language_command("ui.language de");
    s.run_fed();
    let text = r#"{ "format": "ecad-test/1", "test": "Lamp", "steps": [{ "check": "-K01", "is": "on", "within_ms": 20 }] }"#;
    assert!(s.h.state_mut().take_test(text));
    s.h.state_mut().run_test();
    s.wait(5);
    let outcome = s.outcome();
    let found = outcome.steps[0].found.clone().unwrap();
    assert!(found.contains("found off"), "{found}");
    // How it was found to stand is a sentence of its own.
    assert!(s.h.query_all_by_label_contains(": aus").chain(s.h.query_all_by_label_contains("found aus")).next().is_some());
    assert!(s.h.query_all_by_label_contains(&found).next().is_none(), "none of it is left as it was filed");
}
