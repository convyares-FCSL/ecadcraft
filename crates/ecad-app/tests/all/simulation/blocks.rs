//! The Script card as blocks, the box beside a right-click, and a device given to a step by a click, on the demo project, as "A test, step by
//! step" in `docs/user/simulation.md` has them.

use ecad_app::commands::ribbon::SimulationRun;
use ecad_electrical::circuits::simulation::run::State;
use ecad_widgets::Theme;
use eframe::egui::{Key, Modifiers, PointerButton, Pos2, Rect, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};

use super::stage::{BREAKER, START, Stage};

/// The coil of the contactor -K01, on "Control".
pub(super) const COIL: [f64; 2] = [45.0, 155.0];
/// Where nothing is drawn there.
pub(super) const NOTHING: [f64; 2] = [140.0, 140.0];

pub(super) fn test_of(steps: &Value) -> String {
    json!({"format": "ecad-test/1", "test": "The pump holds and trips", "steps": steps}).to_string()
}

/// The test of the agreed eight steps.
pub(super) fn eight() -> Value {
    json!([
        {"check": "-M01", "is": "off"},
        {"do": "press", "what": "-S02"}, {"check": "-K01", "is": "on", "within_ms": 200},
        {"do": "let_go", "what": "-S02"}, {"check": "-K01", "is": "on", "for_ms": 500}, {"check": "-M01", "above": 99, "of": "speed", "within_ms": 2000},
        {"do": "trip", "what": "-Q03"}, {"check": "-K01", "is": "off", "within_ms": 100},
    ])
}

impl Stage {
    /// The steps of the test that is open, as its file has them, without their ids.
    pub(super) fn steps(&self) -> Vec<Value> {
        let mut of = self.h.state().shell.views.projects.values().filter_map(|v| v.simulated_tests.tests.get(v.simulated_tests.open));
        let text = of.next().map(|t| t.text.clone()).unwrap_or_default();
        let test: Value = serde_json::from_str(&text).unwrap_or_default();
        let mut steps = test["steps"].as_array().cloned().unwrap_or_default();
        steps.iter_mut().for_each(|step| _ = step.as_object_mut().unwrap().remove("id"));
        steps
    }

    /// What each step is about, and what is done: `press -S02`, `-K01 on`.
    pub(super) fn short(&self) -> Vec<String> {
        let word = |step: &Value, of: &str| step[of].as_str().unwrap_or_default().to_string();
        let of = |step: &Value| {
            if step.get("check").is_some() {
                format!("{} {}", word(step, "check"), word(step, "is"))
            } else {
                format!("{} {}", word(step, "do"), word(step, "what"))
            }
        };
        self.steps().iter().map(|step| of(step).trim().to_string()).collect()
    }

    /// Where the row of step `n` is, counted from 1.
    pub(super) fn step_row(&self, n: usize) -> Rect {
        let id = format!("ecad.simulation.step.{n}");
        let is_it = |node: &egui_kittest::Node<'_>| node.accesskit_node().author_id() == Some(id.as_str());
        self.h.query_all_by(|_| true).find(is_it).unwrap_or_else(|| panic!("no step {n}")).rect()
    }

    pub(super) fn click_at(&mut self, at: Pos2, modifiers: Modifiers) {
        self.hover(at);
        for pressed in [true, false] {
            self.h.event_modifiers(eframe::egui::Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers }, modifiers);
            self.h.run_steps(1);
        }
        self.h.run_steps(2);
    }

    /// Whether the line over the page asks for this.
    fn is_waiting(&self, asks: &str) -> bool {
        // What was said to a screen reader stays there; the line itself goes.
        self.h.query_all_by_label(asks).next().is_some() && self.h.query_by_label("Esc ends it").is_some()
    }

    /// A click on the step, beside its fields.
    pub(super) fn pick_step(&mut self, n: usize, modifiers: Modifiers) {
        let row = self.step_row(n);
        self.click_at(row.left_center() + vec2(36.0, 0.0), modifiers);
    }

    pub(super) fn press_label(&mut self, label: &str) {
        self.h.get_by_label(label).click();
        self.wait(1);
    }

    /// Opens the test of these steps, with the circuit running on "Control".
    pub(super) fn with_steps(theme: Theme, steps: &Value) -> Stage {
        let mut s = Stage::new(theme);
        s.page("Control");
        s.enter();
        s.run_fed();
        assert!(s.h.state_mut().take_test(&test_of(steps)));
        s.wait(1);
        s
    }

    pub(super) fn add_to_script(&mut self, at: [f64; 2]) {
        self.click_with(at, PointerButton::Secondary);
        self.wait(1);
        self.press_label("Add to script\u{2026}");
    }
}

#[test]
fn a_block_is_added_its_device_is_clicked_on_the_page_and_the_click_works_nothing() {
    let mut s = Stage::with_steps(Theme::DARK, &json!([]));
    s.press_label("+ Add step");
    s.h.get_by_label("Lands at the end");
    s.press_label("press");
    // The step is there and waits, and a click on the breaker does not switch it: it does not fit, and that is said.
    assert!(s.is_waiting("Pick a device for step 1"));
    let breaker = s.state("-Q03");
    s.click(BREAKER);
    s.wait(1);
    assert_eq!(s.state("-Q03"), breaker, "a click works nothing while a step waits");
    assert!(s.is_waiting("Pick a device for step 1"));
    s.click(START);
    s.wait(1);
    assert_eq!((s.short(), s.state("-S02")), (vec!["press -S02".to_string()], Some(State::Off)));
    assert!(!s.is_waiting("Pick a device for step 1"));

    // Without the mouse: found by typing, and its device by its tag.
    s.press_label("+ Add step");
    s.h.get_by_label("Type to find a block").type_text("expect on");
    s.h.run_steps(2);
    s.h.key_press(Key::Enter);
    s.wait(1);
    assert!(s.is_waiting("Pick a device for step 2"));
    s.h.get_by_label("Type a tag, or click it on the page").type_text("K01");
    s.h.run_steps(2);
    s.h.key_press(Key::Enter);
    s.wait(1);
    assert_eq!(s.short(), ["press -S02", "-K01 on"]);

    // Escape ends the wait, and the step stays as one that has no device yet: the test does not run.
    s.press_label("+ Add step");
    s.press_label("trip");
    s.h.key_press(Key::Escape);
    s.wait(1);
    s.h.key_press(Key::Escape);
    s.wait(1);
    assert!(!s.is_waiting("Pick a device for step 3"));
    assert_eq!(s.short()[2], "trip");
    s.press_label("Run test");
    assert!(s.h.query_by_label("Stop test").is_none());
    // A click beside every device ends it too, and nothing was picked.
    s.press_label("Device of step 3: Pick a device");
    assert!(s.is_waiting("Pick a device for step 3"));
    s.click(NOTHING);
    s.wait(1);
    assert!(!s.is_waiting("Pick a device for step 3"));
    assert_eq!(s.short()[2], "trip");
}

/// The menu has all it had, and the box every block that fits the device.
#[test]
fn add_to_script_opens_beside_the_whole_menu_and_only_by_a_click() {
    use ecad_electrical::circuits::simulation::script::Group;
    use ecad_model::Word;
    let mut s = Stage::with_steps(Theme::LIGHT, &json!([]));
    s.click_with(BREAKER, PointerButton::Secondary);
    s.wait(1);
    let menu = ["Operate: -Q03", "Watch: -Q03", "Graph: on or off: -Q03", "Switch off", "Trip"];
    for item in menu {
        assert!(s.h.query_by_label(item).is_some(), "{item}");
    }
    let row = s.h.get_by_label("Add to script\u{2026}").rect();
    s.hover(row.center());
    s.wait(3);
    assert!(s.h.query_by_label("Step for -Q03").is_none(), "hovering opens nothing");
    s.press_label("Add to script\u{2026}");
    s.h.get_by_label("Step for -Q03");
    assert!(menu.iter().all(|item| s.h.query_by_label(item).is_some()), "the menu stays whole");

    // Each block that the engine has for it, and Wait.
    let project = s.h.state().project().unwrap().clone();
    let offered = project
        .read(&mut s.h.state_mut().cad.session, |p, _| {
            let t = p.trial().unwrap();
            let thing = t.things().into_iter().find(|x| t.name(*x) == "-Q03").unwrap();
            t.blocks_for(thing).into_iter().filter(|(_, step)| step.is_ok()).map(|(block, _)| block).collect::<Vec<_>>()
        })
        .unwrap();
    assert!(Group::ALL.iter().filter(|g| **g != Group::Fault).all(|g| offered.iter().any(|b| b.group() == *g)), "{offered:?}");
    let shown = |s: &Stage| {
        let all = s.h.query_all_by(|_| true);
        let ids = all.filter_map(|n| n.accesskit_node().author_id()?.strip_prefix("ecad.simulation.block.").map(str::to_string));
        ids.collect::<std::collections::BTreeSet<String>>()
    };
    assert_eq!(shown(&s), offered.iter().map(|b| b.word().to_string()).collect());

    // Escape closes the box and then the menu.
    s.h.key_press(Key::Escape);
    s.wait(1);
    assert!(s.h.query_by_label("Step for -Q03").is_none() && s.h.query_by_label("Trip").is_some());
    s.press_label("Add to script\u{2026}");
    s.press_label("All blocks\u{2026}");
    assert_eq!(shown(&s).len(), ecad_electrical::circuits::simulation::script::Block::ALL.len());
    // One that does not fit is grey and adds nothing.
    s.press_label("press");
    assert_eq!(s.steps().len(), 0);
    s.press_label("trip");
    assert_eq!(s.short(), ["trip -Q03"]);

    // A click beside both closes them, adds nothing and works nothing.
    s.add_to_script(COIL);
    s.click([380.0, 150.0]);
    s.wait(1);
    assert!(s.h.query_by_label("Step for -K01").is_none() && s.h.query_by_label("Add to script\u{2026}").is_none());
    assert_eq!(s.steps().len(), 1);
}

#[test]
fn a_bar_is_moved_with_its_checks_and_what_is_taken_off_can_be_put_back() {
    let mut s = Stage::with_steps(Theme::DARK, &eight());
    let before = s.steps();
    s.h.get_by_label("At the start");
    // By its dots, over the block before it.
    let (from, to) = (s.step_row(7), s.step_row(4));
    s.hover(from.left_center() + vec2(14.0, 0.0));
    s.button(from.left_center() + vec2(14.0, 0.0), PointerButton::Primary, true);
    for part in 1..=5 {
        let y = from.center().y + (to.top() - from.center().y) * part as f32 / 5.0;
        s.hover(eframe::egui::pos2(from.left() + 14.0, y));
    }
    s.button(eframe::egui::pos2(from.left() + 14.0, to.top()), PointerButton::Primary, false);
    s.wait(1);
    let moved = ["-M01 off", "press -S02", "-K01 on", "trip -Q03", "-K01 off", "let_go -S02", "-K01 on", "-M01"];
    assert_eq!(s.short(), moved);
    // It is still picked, and Alt with an arrow takes it back.
    s.pick_step(4, Modifiers::NONE);
    s.h.key_press_modifiers(Modifiers::ALT, Key::ArrowDown);
    s.wait(1);
    assert_eq!(s.steps(), before);
    // A check alone.
    s.pick_step(5, Modifiers::NONE);
    s.h.key_press_modifiers(Modifiers::ALT, Key::ArrowDown);
    s.wait(1);
    assert_eq!(s.short()[4..6], ["-M01", "-K01 on"]);
    s.h.key_press_modifiers(Modifiers::ALT, Key::ArrowUp);
    s.wait(1);
    assert_eq!(s.steps(), before);

    // Several at once, and back again.
    s.pick_step(2, Modifiers::NONE);
    s.press_label("\u{2212} Remove 2 steps");
    assert_eq!(s.steps().len(), 6);
    s.press_label("Put them back");
    assert_eq!(s.steps(), before);
    s.pick_step(4, Modifiers::NONE);
    s.pick_step(8, Modifiers::COMMAND);
    s.press_label("\u{2212} Remove 4 steps");
    assert_eq!(s.short(), ["-M01 off", "press -S02", "-K01 on", "trip -Q03"]);
    s.press_label("Put them back");
    s.press_label("Take off step 7");
    assert_eq!(s.steps().len(), 6, "a bar goes with its checks");
    s.press_label("Put them back");
    assert_eq!(s.steps(), before);
}

#[test]
fn a_new_step_lands_after_what_is_picked() {
    let mut s = Stage::with_steps(Theme::DARK, &eight());
    s.pick_step(3, Modifiers::NONE);
    s.press_label("+ Add step");
    s.h.get_by_label("Lands after the picked step 3");
    s.press_label("wait 500 ms");
    assert_eq!(s.steps()[3], json!({"wait_ms": 500}));
    s.pick_step(5, Modifiers::NONE);
    s.add_to_script(COIL);
    s.press_label("= ON");
    // After the bar and its checks, that are picked together.
    assert_eq!((s.steps().len(), s.short()[7].as_str()), (10, "-K01 on"));
}

#[test]
fn a_value_a_time_and_what_is_expected_are_changed_in_their_boxes() {
    let mut s = Stage::with_steps(Theme::DARK, &eight());
    s.press_label("A number in step 3: 200 ms");
    s.h.run_steps(2);
    s.h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    s.h.get_by_label("A number in step 3").type_text("1.5 s");
    s.h.run_steps(2);
    s.h.key_press(Key::Enter);
    s.wait(1);
    assert_eq!(s.steps()[2]["within_ms"], json!(1500));
    s.press_label("What step 3 expects: ON");
    s.press_label("= OFF");
    assert_eq!((s.steps()[2]["is"].clone(), s.steps().len()), (json!("off"), 8));
    // Another device: its list is open, and a click on the page is as good.
    s.press_label("Device of step 7: -Q03");
    assert!(s.is_waiting("Pick a device for step 7"));
    s.h.key_press(Key::Escape);
    s.wait(1);
    s.h.key_press(Key::Escape);
    s.wait(1);
    assert_eq!(s.short()[6], "trip -Q03");
}

/// With 15 steps the card is full, and one with more is only followed there.
#[test]
fn the_card_is_for_small_tests_and_a_large_one_is_followed() {
    let waits = |n: usize| Value::Array((0..n).map(|_| json!({"wait_ms": 100})).collect());
    let mut s = Stage::with_steps(Theme::DARK, &waits(15));
    s.h.get_by_label("For more, go on in Manage");
    s.press_label("+ Add step");
    assert!(s.h.query_by_label("Type to find a block").is_none(), "it is full");
    s.click_with(BREAKER, PointerButton::Secondary);
    s.wait(1);
    s.press_label("Add to script\u{2026}");
    assert!(s.h.query_by_label("Step for -Q03").is_none());
    s.click(NOTHING);
    s.press_label("Take off step 1");
    s.press_label("+ Add step");
    s.h.get_by_label("Type to find a block");

    let mut s = Stage::with_steps(Theme::DARK, &waits(26));
    s.h.get_by_label("view only");
    assert!(s.h.query_by_label("+ Add step").is_none() && s.h.query_by_label("Take off step 1").is_none());
    s.press_label("Run test");
    s.wait(5);
    // The step at work is in sight, however far it is.
    let at_work = |s: &Stage| {
        let says = s.h.query_all_by_label_contains("Test at step ").next().and_then(|n| n.accesskit_node().label().or(n.accesskit_node().value()));
        says.and_then(|says| says.split_whitespace().nth(3)?.parse::<usize>().ok()).expect("a test runs")
    };
    for _ in 0..3 {
        s.wait(4);
        let row = s.step_row(at_work(&s));
        assert!(row.top() > 400.0 && row.bottom() < 950.0, "step {}: {row}", at_work(&s));
    }
    // Also where another card takes room from it meanwhile, as Check does when something trips.
    let mut trips = Stage::with_steps(Theme::DARK, &waits(26));
    trips.h.state_mut().load_test(super::script::PUMP);
    trips.wait(1);
    trips.press_label("Run test");
    trips.wait(37);
    let row = trips.step_row(at_work(&trips));
    let foot = trips.h.get_by_label("Open in Manage").rect();
    assert!(at_work(&trips) > 19 && row.bottom() < foot.top(), "{row} over {foot}");
    // Its own Pause holds the circuit, as that of the ribbon does.
    let now = |s: &mut Stage| {
        let project = s.h.state().project().unwrap().clone();
        project.read(&mut s.h.state_mut().cad.session, |p, _| p.trial().unwrap().run().now_ms()).unwrap()
    };
    let button = s.h.query_all_by_label("Pause").map(|n| n.rect().center()).max_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
    s.click_at(button, Modifiers::NONE);
    let held = now(&mut s);
    s.wait(5);
    assert_eq!(now(&mut s), held);
    s.press_label("Go on");
    s.run_out();
    assert!(s.outcome().passed);
    s.press_ribbon(SimulationRun::Stop);
    s.press_label("Open in Manage");
    assert!(s.h.state().shell.state.tab() == ecad_app::shell::Tab::Manage);
}

/// The list under the name opens another test, and a new one beside it.
#[test]
fn another_test_is_opened_from_the_card() {
    let mut s = Stage::with_steps(Theme::DARK, &eight());
    s.press_label("Other tests");
    s.press_label("New test");
    assert_eq!(s.steps().len(), 0);
    s.press_label("Other tests");
    s.press_label("The pump holds and trips");
    assert_eq!(s.steps().len(), 8);
}

/// A name typed over in the text counts, though its id was left there.
#[test]
fn a_name_changed_in_the_text_is_the_one_that_is_meant() {
    let mut s = Stage::with_steps(Theme::DARK, &json!([{"check": "-K01", "is": "off"}]));
    let kept = |s: &Stage| {
        let mut of = s.h.state().shell.views.projects.values().filter_map(|v| v.simulated_tests.tests.get(v.simulated_tests.open));
        of.next().map(|t| t.text.clone()).unwrap_or_default()
    };
    let before = kept(&s);
    assert!(before.contains("\"id\""));
    assert!(s.h.state_mut().take_test(&before.replace("-K01", "-M01")));
    s.wait(1);
    assert_eq!(s.short(), ["-M01 off"]);
    let after: Value = serde_json::from_str(&kept(&s)).unwrap();
    assert!(after["steps"][0]["id"]["device"].is_string() && kept(&s) != before.replace("-K01", "-M01"), "with the id of that device");
}

/// None of its devices is here: it is asked once. Some are: the others were deleted, and that is said at their steps.
#[test]
fn a_file_from_another_project_is_asked_about_once() {
    let other = "0123456789abcdef0123456789abcdef";
    let steps =
        json!([{"do": "press", "what": "-S02", "id": {"device": other}}, {"check": "-K01", "id": {"device": other}, "is": "on", "within_ms": 200}]);
    let mut s = Stage::with_steps(Theme::DARK, &json!([]));
    let path = s.file("other.json");
    std::fs::write(&path, test_of(&steps).replace("The pump holds and trips", "From elsewhere")).unwrap();
    s.h.state_mut().load_test(&path);
    s.wait(1);
    s.press_label("Cancel");
    assert_eq!(s.steps().len(), 0, "nothing is loaded");
    s.h.state_mut().load_test(&path);
    s.wait(1);
    s.press_label("Find by tag");
    assert_eq!(s.short(), ["press -S02", "-K01 on"]);
    s.press_label("Run test");
    s.wait(3);
    s.run_out();
    assert!(s.outcome().passed);

    // One of the two is of this project: no question.
    let mut test: Value = {
        let mut of = s.h.state().shell.views.projects.values().filter_map(|v| v.simulated_tests.tests.get(v.simulated_tests.open));
        serde_json::from_str(&of.next().unwrap().text).unwrap()
    };
    test["test"] = json!("One is gone");
    test["steps"][1]["id"]["device"] = json!(other);
    std::fs::write(&path, test.to_string()).unwrap();
    s.h.state_mut().load_test(&path);
    s.wait(1);
    assert!(s.h.query_by_label("Find by tag").is_none());
    assert!(s.h.query_all_by_label_contains("not in the drawing").next().is_some());
    // Its step has the way to another device.
    s.press_label("Pick another device");
    s.click(COIL);
    s.wait(1);
    assert!(s.h.query_all_by_label_contains("not in the drawing").next().is_none());
    assert_eq!(s.short(), ["press -S02", "-K01 on"]);
}

/// Right-click, among the faults: the output gives 3.5 mA, the input at the other end says so, and Mend all has it give what was set again.
#[test]
fn an_analogue_output_fails_under_its_range_by_a_right_click() {
    let mut s = Stage::new(Theme::DARK);
    let page = s.analogue_page();
    s.enter();
    s.show(page);
    s.run_fed();
    s.wait(2);
    let at = s.pin(page, "A93", "1");
    s.click_with(at, PointerButton::Secondary);
    s.wait(1);
    s.press_label("Set to 20 mA");
    assert_eq!(s.value("-A94:AI1").as_deref(), Some("20 mA"));
    for (fault, reads) in [("Under range", "3.5 mA"), ("Over range", "22 mA")] {
        s.click_with(at, PointerButton::Secondary);
        s.wait(1);
        s.press_label(fault);
        assert_eq!((s.value("-A93:AO0").as_deref(), s.value("-A94:AI1").as_deref()), (Some(reads), Some(reads)));
        s.wait(1);
        // In Check, at the input, which is where a person looks.
        let says = format!("{reads}, {} its range of 4 to 20 mA", if fault.starts_with('U') { "under" } else { "over" });
        let says = says.replace("22 mA", "22.0 mA");
        assert!(s.h.query_all_by_label_contains(&says).next().is_some(), "{says}");
        s.press_ribbon(SimulationRun::MendAll);
        s.wait(1);
        assert_eq!(s.value("-A94:AI1").as_deref(), Some("20 mA"));
    }
}
