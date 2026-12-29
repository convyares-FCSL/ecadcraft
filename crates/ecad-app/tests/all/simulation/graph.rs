//! The graph of a circuit tried on the pages of the demo project, as "The graph" in `docs/user/simulation.md` has it.

use ecad_app::commands::ribbon::SimulationRun;
use ecad_app::simulation::graph::GraphFile;
use ecad_widgets::Theme;
use eframe::egui::{PointerButton, Pos2, pos2};
use egui_kittest::kittest::Queryable;

use super::stage::{START, Stage};

/// On "Control", the contactor's coil.
pub(super) const COIL: [f64; 2] = [45.0, 155.0];

impl Stage {
    /// Puts what is drawn at `at` on the graph by the list of a right-click, the line of it that says `what`.
    pub(super) fn add_to_graph(&mut self, at: [f64; 2], what: &str) {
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
