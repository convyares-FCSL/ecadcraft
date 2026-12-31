//! The graph of a circuit tried on the pages of the demo project, as "The graph" in `docs/user/simulation.md` has it.

use ecad_app::commands::ribbon::SimulationRun;
use ecad_app::simulation::graph::GraphFile;
use ecad_widgets::Theme;
use eframe::egui::accesskit::Role;
use eframe::egui::{Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, TouchPhase, pos2, vec2};
use egui_kittest::kittest::Queryable;

use super::stage::{COIL, Place, START, Stage};

const TIME_SHOWN: &str = "Time shown";

impl Stage {
    /// Puts what is drawn at `at` on the graph by the list of a right-click, the line of it that says `what`.
    pub(super) fn add_to_graph(&mut self, at: impl Place, what: &str) {
        self.click_with(at, PointerButton::Secondary);
        self.wait(1);
        self.tick(what);
        self.h.key_press(eframe::egui::Key::Escape);
        self.wait(1);
    }

    /// The graph as CSV: the time and the rows' cells, line by line, without the names.
    fn csv(&mut self) -> Vec<Vec<String>> {
        let path = self.file("graph.csv");
        self.h.state_mut().save_graph(GraphFile::Csv, &path);
        let text = std::fs::read_to_string(path).expect("a file was written");
        text.trim_start_matches('\u{feff}').lines().map(|l| l.split(',').map(str::to_string).collect()).collect()
    }

    /// Where the time `ms` of the row that begins with `name` is, with `cursors` set.
    pub(super) fn on_graph(&self, name: &str, ms: f64, cursors: f32) -> Pos2 {
        let row = self.h.get_all_by_label_contains(&format!("{name}, on or off, ")).next().expect("its row").rect();
        let cross = self.h.get_by_label(&format!("Take {name}, on or off, off the graph")).rect();
        let (left, right) = (row.left() + 190.0, cross.right() - 28.0 - 84.0 * (1.0 + cursors));
        // Twelve seconds are shown, from the beginning.
        pos2(left + (ms / 12_000.0) as f32 * (right - left), row.center().y)
    }

    pub(super) fn click_graph(&mut self, at: Pos2) {
        self.hover(at);
        self.button(at, PointerButton::Primary, true);
        self.button(at, PointerButton::Primary, false);
        self.h.run_steps(20);
    }
}

#[test]
fn a_pulse_shorter_than_a_frame_is_on_the_graph_and_in_its_table() {
    let mut s = Stage::new(Theme::DARK);
    s.page("Control");
    s.enter();
    s.run_fed();
    s.add_to_graph(START, "Graph: on or off");
    s.add_to_graph(COIL, "Graph: on or off");
    let text = r#"{ "format": "ecad-test/1", "test": "Short", "steps": [{ "wait_ms": 100 }, { "do": "press", "what": "-S02" }, { "wait_ms": 5 },
        { "do": "let_go", "what": "-S02" }, { "wait_ms": 200 } ] }"#;
    assert!(s.h.state_mut().take_test(text));
    s.h.state_mut().set_simulation_speed(10.0);
    s.h.state_mut().run_test();
    s.wait(1);
    s.run_out();
    let csv = s.csv();
    assert_eq!(csv[0], ["time (ms)", "'-S02 (0/1)", "'-K01 (0/1)"]);
    // Pressed for 5 ms, as a test of one frame has it; the contactor does not get so far.
    assert_eq!(csv[1..], [["0", "0", "0"], ["100", "1", "0"], ["105", "0", "0"]]);
}

#[test]
fn two_clicks_near_changes_measure_the_time_between_them() {
    let mut s = Stage::new(Theme::DARK);
    s.page("Control");
    s.enter();
    s.run_fed();
    s.add_to_graph(START, "Graph: on or off");
    s.add_to_graph(COIL, "Graph: on or off");
    s.wait(5);
    s.click(START);
    s.wait(5);
    s.press_ribbon(SimulationRun::Pause);
    let csv = s.csv();
    let at = |col: usize| csv.iter().find(|l| l[col] == "1").map(|l| l[0].parse::<f64>().unwrap()).expect("it was on");
    let (pressed, pulled) = (at(1), at(2));
    let first = s.on_graph("-S02", pressed, 0.0);
    s.click_graph(first);
    let second = s.on_graph("-K01", pulled, 1.0);
    s.click_graph(second);
    s.h.get_by_label(&format!("{} ms between the cursors", pulled - pressed));
    // A third click begins again.
    let third = s.on_graph("-K01", pulled, 2.0);
    s.click_graph(third);
    assert!(s.h.query_by_label_contains("First cursor at").is_some());

    let picture = s.file("graph.png");
    s.h.state_mut().save_graph(GraphFile::Picture, &picture);
    assert!(std::fs::read(picture).unwrap().starts_with(b"\x89PNG"));
}

impl Stage {
    /// The time the graph shows, as its list says it.
    pub(super) fn time_shown(&self) -> String {
        self.h.get_by_role_and_label(Role::Button, TIME_SHOWN).value().expect("it says a time")
    }

    pub(super) fn open_times(&mut self) {
        self.h.get_by_role_and_label(Role::Button, TIME_SHOWN).click();
        self.h.run_steps(3);
    }

    pub(super) fn pick_time(&mut self, time: &str) {
        self.open_times();
        self.h.get_by_role_and_label(Role::ListBoxOption, time).click();
        self.h.run_steps(3);
    }

    pub(super) fn type_time(&mut self, time: &str) {
        self.open_times();
        self.h.event(Event::Text(time.into()));
        self.h.run_steps(2);
        self.h.key_press(Key::Enter);
        self.h.run_steps(3);
    }

    /// On the lines of the first row, away from their ends.
    pub(super) fn graph_middle(&self) -> Pos2 {
        let row = self.h.get_all_by_label_contains("-S02, on or off, ").next().expect("its row").rect();
        pos2(row.left() + 240.0, row.center().y)
    }

    /// Turns the wheel at `at`: up is a shorter time.
    pub(super) fn wheel(&mut self, at: Pos2, up: f32) {
        self.hover(at);
        self.h.event(Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, up),
            modifiers: Modifiers::NONE,
            phase: TouchPhase::Move,
            source: MouseWheelSource::Wheel,
        });
        self.h.run_steps(20);
    }

    pub(super) fn drag(&mut self, from: Pos2, by: f32) {
        self.hover(from);
        self.button(from, PointerButton::Primary, true);
        self.hover(from + vec2(by / 2.0, 0.0));
        self.hover(from + vec2(by, 0.0));
        self.button(from + vec2(by, 0.0), PointerButton::Primary, false);
        self.h.run_steps(2);
    }

    /// Lets the trial go on until `ms`, and pauses it.
    pub(super) fn go_on_until(&mut self, ms: u64) {
        let project = self.h.state().project().unwrap().clone();
        let session = &mut self.h.state_mut().cad.session;
        let done = project.configure(session, |p| {
            let trial = p.trial_mut().expect("a trial");
            trial.step_ms = ecad_engine::simulation::MOST_MS;
            while trial.run().now_ms() < ms {
                trial.step();
            }
        });
        done.unwrap();
        self.h.run_steps(3);
    }

    /// The time at `at`, where nothing changes near it, by a cursor set there. Both cursors stand before and after.
    fn time_at(&mut self, at: Pos2) -> f64 {
        self.click_graph(at);
        let said = self.h.get_by_label_contains("First cursor at").value().unwrap();
        self.click_graph(at);
        let time = said.trim_start_matches("First cursor at ").split(" s").next().unwrap();
        time.parse().unwrap_or_else(|_| panic!("{said}"))
    }

    /// How far the graph says it was moved back.
    pub(super) fn moved_back(&self) -> Option<String> {
        self.h.query_by_label_contains(" back").and_then(|n| n.value())
    }
}

/// The start button and the contactor on the graph, `ms` after Run, and paused.
fn paused_at(ms: u64) -> Stage {
    let mut s = Stage::new(Theme::DARK);
    s.page("Control");
    s.enter();
    s.run_fed();
    s.add_to_graph(START, "Graph: on or off");
    s.add_to_graph(COIL, "Graph: on or off");
    s.go_on_until(ms);
    s
}

#[test]
fn the_time_shown_is_picked_or_typed_and_is_there_again() {
    let mut s = paused_at(20_000);
    assert_eq!(s.time_shown(), "12 s");
    s.open_times();
    for time in ["1 s", "5 s", "12 s", "30 s", "1 min", "5 min", "All"] {
        s.h.get_by_role_and_label(Role::ListBoxOption, time);
    }
    s.h.key_press(Key::Escape);
    s.h.run_steps(3);
    s.pick_time("1 min");
    assert_eq!(s.time_shown(), "1 min");
    for (typed, shown) in [("2.5 s", "2.5 s"), ("90 s", "1 min 30 s"), ("3 min", "3 min"), ("0,5", "0.5 s")] {
        s.type_time(typed);
        assert_eq!(s.time_shown(), shown, "{typed}");
    }
    // What is no time changes nothing, and says so.
    s.type_time("soon");
    assert_eq!(s.time_shown(), "0.5 s");
    s.h.get_by_label_contains("soon is not a time");
    s.pick_time("All");
    assert!(s.h.query_by_label_contains("is not a time").is_none());

    s.restart();
    s.page("Control");
    s.enter();
    s.press_ribbon(SimulationRun::Graph);
    assert_eq!(s.time_shown(), "All");
}

#[test]
fn the_wheel_keeps_the_time_under_the_pointer_and_the_list_says_what_it_made() {
    let mut s = paused_at(60_000);
    s.pick_time("30 s");
    let row = s.h.get_all_by_label_contains("-S02, on or off, ").next().unwrap().rect();
    let at = pos2(row.left() + 700.0, row.center().y);
    // With both cursors set the lines have the width they keep.
    s.time_at(at);
    let mut widths = Vec::new();
    for up in [120.0, 80.0, -40.0] {
        s.time_at(at);
        let before = s.time_at(at);
        s.wheel(at, up);
        let shown = s.time_shown();
        assert!(!widths.contains(&shown) && shown.ends_with(" s"), "{shown}");
        widths.push(shown);
        // The first click stands where the lines were, both cursors shown.
        let after = s.time_at(at);
        assert!((after - before).abs() < 0.05, "{before} s became {after} s");
    }
    assert!(s.moved_back().is_some());
}

#[test]
fn moved_back_it_says_how_far_and_goes_to_now_again() {
    let mut s = paused_at(60_000);
    let at = s.on_graph("-S02", 3_000.0, 0.0);
    assert!(s.moved_back().is_none() && s.h.query_by_label("Now").is_none());
    s.drag(at, 300.0);
    let far = s.moved_back().expect("it says so");
    assert!(far.ends_with(" s back"), "{far}");
    // Another time shown stays there.
    s.pick_time("5 s");
    assert_eq!(s.moved_back(), Some(far));
    s.h.get_by_label("Now").click();
    s.h.run_steps(3);
    assert!(s.moved_back().is_none() && s.h.query_by_label("Now").is_none());

    s.drag(at, 300.0);
    assert!(s.moved_back().is_some());
    s.h.run_steps(30);
    for pressed in [true, false, true, false] {
        s.button(at, PointerButton::Primary, pressed);
    }
    s.h.run_steps(3);
    assert!(s.moved_back().is_none());
}

/// While the circuit runs the wheel stays at now, until a drag moved the graph back.
#[test]
fn while_the_circuit_runs_the_wheel_does_not_move_the_graph_back() {
    let mut s = paused_at(60_000);
    let row = s.h.get_all_by_label_contains("-S02, on or off, ").next().unwrap().rect();
    let at = pos2(row.left() + 700.0, row.center().y);
    s.press_ribbon(SimulationRun::Run);
    for up in [120.0, 120.0, -40.0] {
        let was = s.time_shown();
        s.wheel(at, up);
        assert!(s.moved_back().is_none() && s.time_shown() != was, "{was}");
    }
    s.drag(at, 300.0);
    assert!(s.moved_back().is_some());
    s.wheel(at, 120.0);
    assert!(s.moved_back().is_some());
}

/// All is from the start of the trial to now: there is nothing to go back to. A drag and the wheel make a time of its own of it.
#[test]
fn all_of_a_long_trial_is_shown_and_its_times_read_as_a_clock() {
    let mut s = paused_at(3_750_000);
    s.pick_time("All");
    let row = s.h.get_all_by_label_contains("-S02, on or off, ").next().unwrap().rect();
    let at = pos2(row.left() + 700.0, row.center().y);
    s.drag(at, 300.0);
    assert!(s.moved_back().is_none() && s.time_shown().starts_with("1 h "), "{}", s.time_shown());
    s.pick_time("All");
    s.click_graph(at);
    let said = s.h.get_by_label_contains("First cursor at").value().unwrap();
    let time = said.trim_start_matches("First cursor at ").split('.').next().unwrap().to_string();
    assert_eq!(time.split(':').count(), 2, "minutes and seconds: {said}");
    s.wheel(at, -80.0);
    assert_eq!(s.time_shown(), "All", "there is no more");
    s.wheel(at, 80.0);
    assert!(s.time_shown().ends_with("min") || s.time_shown().contains(" min "), "{}", s.time_shown());
}
