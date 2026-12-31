//! Pictures of the workspace, to look at. Only a run with `ECAD_TESTER_SHOTS` set to a folder takes them.

use std::path::Path;

use ecad_app::commands::ribbon::SimulationRun;
use ecad_canvas::geom::{Bounds2, Vec2};
use ecad_widgets::Theme;
use eframe::egui::{PointerButton, Rect, Role, pos2};
use egui_kittest::kittest::Queryable;
use serde_json::json;

use super::kind::{RELAY, STOP};
use super::script::PUMP;
use super::stage::{BREAKER, START, Stage, WIRE};
use crate::canvas::mouse::shot;
use crate::pages::project_panel::shots;

impl Stage {
    pub(super) fn take(&mut self, to: &Path, name: &str) {
        println!("{name}");
        shot(&self.h, &self.deltas, &to.join(format!("{name}.png"))).expect("a graphics adapter, also one in software");
    }

    /// The pointer where nothing is.
    pub(super) fn aside(&mut self) {
        self.hover(eframe::egui::pos2(960.0, 1040.0));
    }

    /// Goes on to a frame where what went wrong is strong.
    fn strong(&mut self) {
        while (self.h.ctx.input(|i| i.time) / 0.35).floor() % 2.0 != 0.0 {
            self.h.run_steps(1);
        }
    }

    fn start_pump(&mut self) {
        self.page("Control");
        self.click(START);
        self.wait(20);
        self.aside();
    }

    /// Brings this part of the page as near as a person does to read it.
    pub(super) fn near(&mut self, from: [f64; 2], to: [f64; 2]) {
        let part = Bounds2 { min: Vec2::new(from[0], from[1]), max: Vec2::new(to[0], to[1]) };
        let room = Rect::from_min_max(pos2(300.0, 185.0), pos2(1560.0, 1010.0));
        assert!(self.h.state_mut().fit_bounds(part, room));
        self.h.run_steps(4);
    }

    fn control(&mut self) {
        self.page("Control");
        self.near([20.0, 90.0], [345.0, 288.0]);
    }

    fn power(&mut self) {
        self.page("Motor starter");
        self.near([195.0, 80.0], [295.0, 285.0]);
    }
}

#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_pictures_of_a_trial() {
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let mut s = Stage::new(Theme::DARK);
    s.page("Control");
    s.enter();
    s.control();
    s.take(&to, "01-not-running");
    s.press_ribbon(SimulationRun::Run);
    s.wait(3);
    s.take(&to, "02-supply-line");
    s.run_fed();
    s.wait(3);
    s.take(&to, "03-stopped");
    s.start_pump();
    s.take(&to, "04-running-whole-page");
    s.control();
    s.take(&to, "05-running-control");
    s.power();
    s.take(&to, "06-running-power");
    s.page("Field");
    s.near([30.0, 150.0], [170.0, 285.0]);
    s.take(&to, "07-running-motor");
    s.control();
    s.click_with(super::stage::COIL, PointerButton::Secondary);
    s.wait(2);
    s.take(&to, "08-right-click");
    s.click_with(super::blocks::NOTHING, PointerButton::Primary);
    s.press_ribbon(SimulationRun::Cut);
    let at = s.screen(WIRE);
    s.hover(at);
    s.wait(5);
    s.take(&to, "09-cutting-a-wire");
    s.click(WIRE);
    s.press_ribbon(SimulationRun::Cut);
    s.aside();
    s.wait(5);
    s.take(&to, "10-wire-cut");
    s.click_with(super::stage::COIL, PointerButton::Secondary);
    s.wait(2);
    let why = s.h.get_by_label("Why is it off?").rect().center();
    s.hover(why);
    s.button(why, PointerButton::Primary, true);
    s.button(why, PointerButton::Primary, false);
    s.wait(2);
    s.take(&to, "11-why-is-it-off");
    s.click_with(super::blocks::NOTHING, PointerButton::Primary);
    s.press_ribbon(SimulationRun::MendAll);
    s.wait(3);
    let at = s.screen(BREAKER);
    s.hover(at);
    s.wait(5);
    s.take(&to, "12-under-the-pointer");
    s.press_ribbon(SimulationRun::SupplyLost);
    s.aside();
    s.wait(5);
    s.take(&to, "13-supply-lost");
}

/// The picture of the main README: the pump running, on the page that starts it.
#[test]
#[ignore = "run by `cargo xtask readme-shots`, which sets ECAD_README_PICTURES to a folder"]
fn child_takes_the_readmes_picture_of_simulation() {
    let Some(to) = std::env::var_os("ECAD_README_PICTURES").map(std::path::PathBuf::from) else { return };
    ecad_app::canvas::register_sheet_faces();
    let mut s = Stage::new(Theme::DARK);
    // The stage leaves an edge round the window, which is cut off.
    let edge = 8.0;
    let window = eframe::egui::Rect::from_min_size(eframe::egui::pos2(edge, edge), eframe::egui::vec2(1975.0, 1039.0));
    s.h.set_size(window.max.to_vec2() + eframe::egui::Vec2::splat(edge));
    s.page("Control");
    s.enter();
    // The demo says what supply comes in.
    s.press_ribbon(SimulationRun::Run);
    s.press_ribbon(SimulationRun::AllOn);
    let motor = s.pin_of("Field", "M01");
    s.click_with([motor[0], motor[1] - 10.0], PointerButton::Secondary);
    s.wait(1);
    s.tick("Watch");
    s.h.key_press(eframe::egui::Key::Escape);
    s.start_pump();
    s.wait(10);
    let to = to.join("simulation.png");
    let whole = shot(&s.h, &s.deltas, &to).expect("a graphics adapter, also one in software");
    ecad_canvas::view::control::save_picture(&whole.region(&window, None), &to).unwrap();
}

/// With the ratings typed that the demo leaves out, the motor's too high for its breaker.
#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_pictures_of_a_breaker_that_trips() {
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let mut s = Stage::new(Theme::LIGHT);
    for (device, key, value) in [
        ("-K01", "rating", "24VDC 6W"),
        ("-H01", "rating.current", "0.02 A"),
        ("-M01", "rating.voltage", "400 V"),
        ("-M01", "rating.current", "9.5 A"),
        ("-Q11", "rating", "2.5-4A"),
        ("-Q03", "rating", "2A C"),
    ] {
        s.run("setprop", json!({"device": device, "key": key, "value": value}));
    }
    s.enter();
    s.run_fed();
    s.page("Control");
    s.click(START);
    s.wait(5);
    s.aside();
    s.power();
    s.take(&to, "14-too-much-current");
    s.wait(60);
    s.strong();
    s.take(&to, "15-tripped");
    s.control();
    s.strong();
    s.take(&to, "16-tripped-on-another-page");
}

#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_pictures_of_a_plc_page() {
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let mut s = Stage::new(Theme::LIGHT);
    let page = s.plc_page();
    s.enter();
    s.show(page);
    s.run_fed();
    s.wait(3);
    s.take(&to, "17-plc-off");
    for (tag, label) in [("A91", "1"), ("A91", "2")] {
        let at = s.pin(page, tag, label);
        s.click(at);
    }
    s.click([260.0, 200.0]);
    s.aside();
    s.wait(10);
    s.take(&to, "18-plc-on");
    s.near([45.0, 95.0], [170.0, 240.0]);
    s.take(&to, "19-plc-near");
}

/// Values: a sensor and an output with their sliders, what the inputs read, and one that is forced.
#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_pictures_of_values() {
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    for (theme, name) in [(Theme::LIGHT, "light"), (Theme::DARK, "dark")] {
        let mut s = Stage::new(theme);
        let page = s.analogue_page();
        s.enter();
        s.show(page);
        s.run_fed();
        s.wait(3);
        for card in ["Operate", "Watch"] {
            s.h.get_by_label(&format!("{card} card menu")).click();
            s.wait(1);
            s.h.get_by_label("Add what is on this page").click();
            s.wait(1);
        }
        let slider = s.h.get_by_role_and_label(Role::Slider, "-B91").rect().center();
        s.hover(slider);
        s.button(slider, PointerButton::Primary, true);
        s.button(slider, PointerButton::Primary, false);
        s.aside();
        s.wait(3);
        s.take(&to, &format!("30-slider-at-the-middle-{name}"));
        s.near([30.0, 105.0], [215.0, 265.0]);
        s.take(&to, &format!("31-values-near-{name}"));
        let at = s.pin(page, "A94", "13");
        s.click_with(at, PointerButton::Secondary);
        s.wait(2);
        s.take(&to, &format!("32-force-to-{name}"));
        s.h.get_by_label("Force to 20 mA").click();
        s.aside();
        s.wait(3);
        s.take(&to, &format!("33-forced-{name}"));
    }
}

/// A test that the card shows whole, to work on: a long one it only shows.
const SHORT: &str = r#"{ "format": "ecad-test/1", "test": "Start and run up", "setup": { "supply": "400/230 V 3~ 50 Hz" }, "steps": [
    { "do": "press", "what": "-S02" },
    { "check": "-K01", "is": "on", "within_ms": 200 },
    { "do": "let_go", "what": "-S02" },
    { "check": "-M01", "above": 99, "of": "speed", "within_ms": 2000 }
] }"#;

/// The section Script: the steps, one at work, passed, failed with what was found, as text, and what came of it.
#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_pictures_of_a_test() {
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    for (theme, name) in [(Theme::DARK, "dark"), (Theme::LIGHT, "light")] {
        let mut s = Stage::new(theme);
        s.page("Control");
        s.enter();
        s.run_fed();
        s.wait(2);
        s.take(&to, &format!("40-no-test-{name}"));
        let short = s.file("short.json");
        std::fs::write(&short, SHORT).unwrap();
        s.h.state_mut().load_test(&short);
        s.control();
        s.take(&to, &format!("41-steps-{name}"));
        s.open_tests();
        s.press_label("Note of step 3");
        s.h.run_steps(2);
        s.h.get_by_role_and_label(Role::TextInput, "Note of step 3").type_text("It holds itself");
        s.h.run_steps(2);
        s.take(&to, &format!("51-note-typed-{name}"));
        s.h.key_press(eframe::egui::Key::Escape);
        s.wait(1);
        s.tab(ecad_app::shell::Tab::Live);
        s.h.get_by_label("Run test").click();
        s.wait(8);
        s.take(&to, &format!("42-at-work-{name}"));
        s.click(BREAKER);
        s.wait(1);
        s.take(&to, &format!("43-a-click-refused-{name}"));
        s.h.state_mut().set_simulation_speed(10.0);
        s.wait(15);
        s.take(&to, &format!("44-ten-times-as-fast-{name}"));
        s.wait(40);
        s.aside();
        s.take(&to, &format!("45-passed-{name}"));
        for (tab, shot) in [("JSON", "46-json"), ("Result", "47-result")] {
            s.h.get_by_label(tab).click();
            s.wait(1);
            s.take(&to, &format!("{shot}-{name}"));
        }
        let text = SHORT.replacen("\"within_ms\": 200", "\"within_ms\": 10", 1);
        assert!(s.h.state_mut().take_test(&text));
        s.h.state_mut().set_simulation_speed(1.0);
        s.wait(1);
        s.h.get_by_label("Run test").click();
        s.wait(5);
        s.take(&to, &format!("48-failed-{name}"));
        assert!(!s.h.state_mut().take_test(&text.replacen("press", "pres", 1).replacen("above", "abov", 1)));
        s.wait(1);
        s.take(&to, &format!("49-text-refused-{name}"));
        s.press_ribbon(SimulationRun::Speed);
        s.wait(2);
        s.take(&to, &format!("50-speed-{name}"));
    }
}

/// The graph: a start and a stop of the pump with both cursors, low and high, the list that puts a row on it, and its own picture.
#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_pictures_of_the_graph() {
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    for (theme, name) in [(Theme::DARK, "dark"), (Theme::LIGHT, "light")] {
        let mut s = Stage::new(theme);
        s.page("Control");
        s.enter();
        s.press_ribbon(SimulationRun::Graph);
        s.aside();
        s.take(&to, &format!("60-graph-empty-{name}"));
        s.run_fed();
        s.add_to_graph(START, "Graph: on or off");
        s.click_with(super::stage::COIL, PointerButton::Secondary);
        s.wait(2);
        s.take(&to, &format!("61-add-to-graph-{name}"));
        s.tick("Graph: on or off");
        s.h.key_press(eframe::egui::Key::Escape);
        s.wait(1);
        let lamp = s.pin_of("Control", "H01");
        s.add_to_graph(lamp, "Graph: on or off");
        s.page("Field");
        let [x, y] = s.pin_of("Field", "M01");
        let motor = [x, y - 10.0];
        s.add_to_graph(motor, "Graph: speed");
        s.page("Control");
        s.wait(10);
        s.click(START);
        s.wait(35);
        let stop = s.pin_of("Control", "S01");
        s.click(stop);
        s.wait(25);
        s.press_ribbon(SimulationRun::Pause);
        s.aside();
        s.take(&to, &format!("62-graph-low-{name}"));
        let first = s.on_graph("-S02", 1_500.0, 0.0);
        s.click_graph(first);
        let second = s.on_graph("-K01", 5_000.0, 1.0);
        s.click_graph(second);
        let grip = s.h.get_by_label("Drag to make the graph higher or lower").rect().center();
        s.hover(grip);
        s.button(grip, PointerButton::Primary, true);
        s.hover(grip - eframe::egui::vec2(0.0, 60.0));
        s.hover(grip - eframe::egui::vec2(0.0, 160.0));
        s.button(grip - eframe::egui::vec2(0.0, 160.0), PointerButton::Primary, false);
        s.aside();
        s.wait(1);
        s.take(&to, &format!("63-graph-high-with-cursors-{name}"));
        s.h.state_mut().save_graph(ecad_app::simulation::graph::GraphFile::Picture, to.join("64-graph-saved.png").to_str().unwrap());
    }
}

/// The settings and the tests of Manage, and a set with one test that fails.
#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_pictures_of_manage() {
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    for (theme, name) in [(Theme::DARK, "dark"), (Theme::LIGHT, "light")] {
        let mut s = Stage::new(theme);
        s.analogue_page();
        s.page("Control");
        s.enter();
        s.run_fed();
        s.tab(ecad_app::shell::Tab::Manage);
        s.part("Settings");
        s.aside();
        s.take(&to, &format!("70-settings-{name}"));
        s.setup(
            r#"{ "supply": "400/230 V 3~ 50 Hz", "start": [{ "do": "off", "what": "-Q11" }, { "do": "set", "what": "-A93:AO0", "to": 12 },
                { "do": "off", "what": "-Q77" }], "figures": { "coil_pulls_in_ms": 40, "motor_runs_up_ms": 3000 },
                "sensors": [{ "sensor": "-B91", "follows": "-M01", "after_ms": 2000, "to": 8 }] }"#,
        );
        s.wait(2);
        s.take(&to, &format!("71-settings-filled-{name}"));
        s.setup(r#"{ "supply": "400/230 V 3~ 50 Hz" }"#);
        s.h.get_by_label("Tests").click();
        s.wait(2);
        s.take(&to, &format!("72-tests-none-{name}"));
        s.h.state_mut().load_test(super::manage::SET);
        s.run_all();
        s.aside();
        s.take(&to, &format!("73-tests-ran-{name}"));
        s.h.get_by_label("Change\u{2026}").click();
        s.wait(2);
        s.aside();
        s.take(&to, &format!("74-setup-of-a-test-{name}"));
        s.h.get_by_label("Back to the steps").click();
        s.wait(1);
        let text = std::fs::read_to_string(super::manage::SET).unwrap();
        let path = s.file("fails.json");
        std::fs::write(&path, text.replace(r#""-M01", "is": "off", "for_ms": 1000 }"#, r#""-M01", "is": "on", "for_ms": 1000 }"#)).unwrap();
        s.h.state_mut().load_test(&path);
        s.wait(2);
        s.take(&to, &format!("75-names-that-are-there-{name}"));
        for i in 0..s.h.query_all_by_label("Replace").count() {
            s.h.query_all_by_label("Replace").nth(i).unwrap().click();
            s.wait(1);
        }
        s.h.get_by_label("Load").click();
        s.wait(1);
        s.run_all();
        s.h.get_all_by_label_contains("The motor breaker is off").next().unwrap().click();
        s.wait(1);
        s.aside();
        s.take(&to, &format!("76-one-fails-{name}"));
    }
}

impl Stage {
    /// The middle between the points of `tag` on the page called `page`.
    fn pin_of(&mut self, page: &str, tag: &str) -> [f64; 2] {
        let page = self.page(page);
        let d = crate::pages::project_panel::doc(&mut self.h);
        // The whole tag: the slot -N11S01 ends as the button -S01 does.
        let device = d.components_tagged(&format!("-{tag}"))[0];
        let points = d.connection_points_of(device);
        let at: Vec<_> = points.filter_map(|(t, _)| ecad_model::connectivity::derive::connection_point_position(&d, page, t)).collect();
        let n = at.len() as f64;
        [at.iter().map(|p| p.x).sum::<f64>() / n, at.iter().map(|p| p.y).sum::<f64>() / n]
    }
}

/// The form of a kind for a safety relay, an emergency stop, a selector and a load, how its contacts are tried, what is dead without it, and
/// what was given.
#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_pictures_of_a_kind_that_is_given() {
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    for (theme, name) in [(Theme::DARK, "dark"), (Theme::LIGHT, "light")] {
        let mut s = Stage::new(theme);
        let others = s.own_page();
        let page = s.safety_page();
        s.enter();
        s.show(page);
        s.run_fed();
        s.aside();
        s.take(&to, &format!("80-dead-behind-it-{name}"));
        s.click_with(RELAY, PointerButton::Secondary);
        s.wait(2);
        s.take(&to, &format!("81-right-click-{name}"));
        s.h.get_by_role_and_label(Role::Row, "Give it a kind\u{2026}").click();
        s.wait(2);
        s.pick("Reset, 1", "\u{2014}");
        s.take(&to, &format!("82-relay-one-point-missing-{name}"));
        s.pick("Reset, 1", "S12");
        s.take(&to, &format!("83-relay-right-at-rest-{name}"));
        s.h.get_by_label("Alternative").click();
        s.wait(1);
        s.take(&to, &format!("84-relay-right-in-{name}"));
        s.pick("Contact 1, point 2", "24");
        s.pick("Feedback loop, 1", "41");
        s.take(&to, &format!("85-relay-wrong-{name}"));
        s.pick("Feedback loop, 1", "\u{2014}");
        s.pick("Contact 1, point 2", "14");
        s.h.get_by_role_and_label(Role::Button, "Use").click();
        s.wait(2);
        s.open_form(STOP);
        s.take(&to, &format!("86-emergency-stop-{name}"));
        s.h.get_by_role_and_label(Role::Button, "Use").click();
        s.wait(2);
        s.click([95.0, 200.0]);
        s.aside();
        s.wait(3);
        s.take(&to, &format!("87-it-runs-{name}"));
        s.show(others);
        s.open_form([100.0, 170.0]);
        s.h.get_by_label("Selector with positions").click();
        s.wait(1);
        s.h.get_by_label("Its positions").click();
        s.wait(1);
        s.h.get_by_label("Its positions").type_text("3");
        s.wait(1);
        for (n, position) in [(0, "1"), (1, "2")] {
            s.h.get_all_by_role_and_label(Role::CheckBox, position).nth(n).unwrap().click();
            s.wait(1);
        }
        s.take(&to, &format!("88-selector-{name}"));
        s.h.key_press(eframe::egui::Key::Escape);
        s.wait(1);
        s.open_form([200.0, 170.0]);
        s.h.get_by_label("Other load").click();
        s.wait(1);
        s.take(&to, &format!("89-load-{name}"));
        s.h.key_press(eframe::egui::Key::Escape);
        s.wait(1);
        s.tab(ecad_app::shell::Tab::Manage);
        s.part("Settings");
        s.aside();
        s.take(&to, &format!("90-given-kinds-{name}"));
    }
}

/// The graph after Stop.
#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_pictures_of_the_graph_after_stop() {
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    for (theme, name) in [(Theme::DARK, "dark"), (Theme::LIGHT, "light")] {
        let mut s = Stage::new(theme);
        s.page("Control");
        s.enter();
        s.run_fed();
        s.add_to_graph(START, "Graph: on or off");
        s.add_to_graph(super::stage::COIL, "Graph: on or off");
        s.wait(10);
        s.click(START);
        s.wait(35);
        s.press_ribbon(SimulationRun::Stop);
        let first = s.on_graph("-S02", 1_000.0, 0.0);
        s.click_graph(first);
        s.aside();
        s.wait(1);
        s.take(&to, &format!("91-graph-after-stop-{name}"));
    }
}

/// The form in the smallest window.
#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_pictures_of_a_kind_in_a_small_window() {
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let mut s = Stage::new(Theme::LIGHT);
    let page = s.safety_page();
    s.enter();
    s.show(page);
    s.run_fed();
    s.open_form(RELAY);
    s.h.set_size(eframe::egui::vec2(900.0, 560.0));
    s.wait(2);
    s.take(&to, "92-relay-in-the-smallest-window");
}

/// The four cards, and a thing on page 3 watched from page 2, as a person comes to them on the demo.
#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_pictures_of_the_cards() {
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    for (theme, name) in [(Theme::LIGHT, "light"), (Theme::DARK, "dark")] {
        let mut s = Stage::new(theme);
        s.page("Power distribution");
        s.enter();
        s.press_ribbon(SimulationRun::Run);
        s.aside();
        s.wait(5);
        s.take(&to, &format!("90-right-after-run-{name}"));
        s.press_ribbon(SimulationRun::Stop);
        s.page("Control");
        s.click_with(super::stage::COIL, PointerButton::Secondary);
        s.wait(2);
        s.tick("Watch");
        s.take(&to, &format!("91-right-click-before-run-{name}"));
        s.frame_the_buttons();
        s.tick("Operate");
        s.take(&to, &format!("92-several-before-run-{name}"));
        s.h.key_press(eframe::egui::Key::Escape);
        s.page("Field");
        let [x, y] = s.pin_of("Field", "M01");
        s.click_with([x, y - 10.0], PointerButton::Secondary);
        s.wait(1);
        s.tick("Watch");
        s.h.key_press(eframe::egui::Key::Escape);
        s.page("Control");
        s.aside();
        s.wait(3);
        s.take(&to, &format!("93-cards-before-run-{name}"));
        s.press_ribbon(SimulationRun::Run);
        s.press_ribbon(SimulationRun::AllOn);
        s.aside();
        s.wait(3);
        s.take(&to, &format!("94-control-default-{name}"));
        s.click(START);
        s.wait(20);
        s.aside();
        s.take(&to, &format!("95-motor-watched-from-control-{name}"));
        s.control();
        s.take(&to, &format!("96-control-started-near-{name}"));
        let stop = s.screen(super::stage::STOP);
        s.hover(stop);
        s.button(stop, PointerButton::Primary, true);
        s.wait(3);
        s.take(&to, &format!("97-control-stop-pressed-{name}"));
        s.button(stop, PointerButton::Primary, false);
        s.wait(20);
        s.power();
        s.take(&to, &format!("98-power-off-{name}"));
        s.page("Control");
        s.click(START);
        s.wait(20);
        s.power();
        s.take(&to, &format!("99-power-running-{name}"));
        s.trip("-Q11");
        s.wait(3);
        s.take(&to, &format!("100-power-tripped-{name}"));
        s.press_ribbon(SimulationRun::MendAll);
        s.page("Control");
        s.control();
        s.click_with(BREAKER, PointerButton::Secondary);
        s.wait(2);
        s.take(&to, &format!("101-right-click-breaker-{name}"));
        s.click_with(WIRE, PointerButton::Secondary);
        s.wait(2);
        s.take(&to, &format!("102-right-click-wire-{name}"));
        s.h.key_press(eframe::egui::Key::Escape);
        s.h.state_mut().toggle_side(ecad_app::shell::cards::Column::Right);
        s.aside();
        s.wait(3);
        s.take(&to, &format!("103-cards-folded-{name}"));
    }
}

/// A short circuit on Check, with what a person did, and what is over.
#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_pictures_of_a_short() {
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    for (theme, name) in [(Theme::LIGHT, "light"), (Theme::DARK, "dark")] {
        let mut s = Stage::new(theme);
        let page = s.shorting_page();
        s.enter();
        s.run_fed();
        s.page("Control");
        s.press_ribbon(SimulationRun::Cut);
        s.click(WIRE);
        s.press_ribbon(SimulationRun::Cut);
        s.trip("-Q11");
        s.show(page);
        s.wait(10);
        s.click(super::cards::SHORT);
        s.wait(5);
        s.aside();
        s.strong();
        s.take(&to, &format!("110-a-short-{name}"));
        s.click(super::cards::SHORT);
        s.press_ribbon(SimulationRun::MendAll);
        s.wait(5);
        s.aside();
        s.take(&to, &format!("111-a-short-that-is-over-{name}"));
    }
}

/// A push button with a lamp in it: its form, pressed and not lit, lit and not pressed; and a change-over switch both ways.
#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_pictures_of_a_button_with_a_lamp() {
    use super::functions::{CHANGE_OVER, CONTACT, FEEDS_LAMP};
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    for (theme, name) in [(Theme::LIGHT, "light"), (Theme::DARK, "dark")] {
        let mut s = Stage::new(theme);
        let page = s.functions_page();
        s.enter();
        s.show(page);
        s.press_ribbon(SimulationRun::Run);
        s.open_form(CONTACT);
        s.take(&to, &format!("120-button-with-a-lamp-form-{name}"));
        s.h.get_all_by_label("Lamp").next().unwrap().click();
        s.wait(1);
        s.take(&to, &format!("121-its-lamp-{name}"));
        s.h.get_by_role_and_label(Role::Button, "Use").click();
        s.wait(1);
        s.open_form(CHANGE_OVER);
        s.h.get_by_label("Switch or emergency stop").click();
        s.wait(1);
        s.h.get_by_role_and_label(Role::Button, "Use").click();
        s.wait(1);
        s.near([60.0, 95.0], [250.0, 260.0]);
        let button = s.screen(CONTACT);
        s.hover(button);
        s.button(button, PointerButton::Primary, true);
        s.wait(3);
        s.take(&to, &format!("122-pressed-and-not-lit-{name}"));
        s.button(button, PointerButton::Primary, false);
        s.click(FEEDS_LAMP);
        s.click(CHANGE_OVER);
        s.aside();
        s.wait(3);
        s.take(&to, &format!("123-lit-and-not-pressed-{name}"));
    }
}

/// The form of a drive, and the drive with its motor running backward at half speed.
#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_pictures_of_a_drive() {
    use super::functions::{BACKWARD, DRIVE, ENABLE};
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    for (theme, name) in [(Theme::LIGHT, "light"), (Theme::DARK, "dark")] {
        let mut s = Stage::new(theme);
        let page = s.drive_page();
        s.enter();
        s.show(page);
        s.press_ribbon(SimulationRun::Run);
        s.open_form(DRIVE);
        s.take(&to, &format!("124-drive-proposed-{name}"));
        s.say_the_drive();
        s.take(&to, &format!("125-drive-filled-in-{name}"));
        s.h.get_by_role_and_label(Role::Button, "Use").click();
        s.wait(1);
        s.click(ENABLE);
        s.click(BACKWARD);
        s.click_with(DRIVE, PointerButton::Secondary);
        s.wait(1);
        s.tick("Operate");
        s.tick("Watch");
        s.h.key_press(eframe::egui::Key::Escape);
        s.near([85.0, 95.0], [215.0, 255.0]);
        s.aside();
        s.wait(20);
        s.take(&to, &format!("126-drive-backward-at-half-speed-{name}"));
    }
}

/// Check with a line that could be fed in two ways and with every breaker off, and Motor starter whole with its breaker on and off.
#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_pictures_of_two_supplies_and_breakers_off() {
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    for (theme, name) in [(Theme::LIGHT, "light"), (Theme::DARK, "dark")] {
        let mut s = Stage::new(theme);
        let page = s.two_supplies_page();
        s.enter();
        s.tab(ecad_app::shell::Tab::Manage);
        s.part("Settings");
        s.h.get_by_label("Breakers off").click();
        s.aside();
        s.wait(1);
        s.take(&to, &format!("127-breakers-off-at-the-start-{name}"));
        s.tab(ecad_app::shell::Tab::Live);
        s.show(page);
        s.press_ribbon(SimulationRun::Run);
        s.aside();
        s.wait(3);
        s.take(&to, &format!("128-two-supplies-everything-off-{name}"));
        s.page("Control");
        s.click_with(super::stage::COIL, PointerButton::Secondary);
        s.wait(1);
        s.h.get_by_label("Why is it off?").click();
        s.wait(1);
        s.take(&to, &format!("129-why-is-it-off-{name}"));
        s.h.key_press(eframe::egui::Key::Escape);
        s.page("Motor starter");
        s.aside();
        s.wait(2);
        s.take(&to, &format!("130-motor-starter-off-{name}"));
        s.press_ribbon(SimulationRun::AllOn);
        s.page("Control");
        s.click(START);
        s.wait(15);
        s.page("Motor starter");
        s.aside();
        s.wait(2);
        s.take(&to, &format!("131-motor-starter-on-{name}"));
    }
}

/// Control in German: a test that failed, with what it found, what is wrong and how things stand.
#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_pictures_in_german() {
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let mut s = Stage::new(Theme::LIGHT);
    let page = s.shorting_page();
    s.enter();
    s.show(page);
    s.run_fed();
    s.click_with(super::cards::SHORT, PointerButton::Secondary);
    s.wait(1);
    s.tick("Watch");
    s.h.key_press(eframe::egui::Key::Escape);
    s.h.state_mut().language_command("ui.language de");
    let text = r#"{ "format": "ecad-test/1", "test": "Kurzschluss", "steps": [{ "do": "press", "what": "-S97" }, { "wait_ms": 200 },
        { "check": "-S97", "is": "off", "within_ms": 100 }] }"#;
    assert!(s.h.state_mut().take_test(text));
    s.h.state_mut().run_test();
    s.wait(10);
    s.aside();
    s.strong();
    s.take(&to, "132-in-german");
}

/// The Script card as it is built up, run and followed.
fn pictures_of_the_blocks(to: &Path, theme: Theme, word: &str) {
    use super::blocks::{NOTHING, eight};
    use super::stage::COIL;
    let name = |of: &str| format!("{of}-{word}");
    let mut s = Stage::with_steps(theme, &json!([]));
    s.control();
    s.aside();
    s.take(to, &name("01-empty"));
    s.h.get_by_label("+ Add step").click();
    s.wait(1);
    s.h.get_by_label("press").click();
    s.wait(1);
    s.aside();
    s.take(to, &name("02-a-slot-waits"));
    s.click(START);
    s.wait(1);
    assert!(s.h.state_mut().take_test(&super::blocks::test_of(&eight())));
    s.aside();
    s.wait(1);
    s.take(to, &name("03-eight-steps"));
    s.pick_step(8, eframe::egui::Modifiers::NONE);
    s.h.get_by_label("+ Add step").click();
    s.aside();
    s.wait(1);
    s.take(to, &name("04-add-step"));
    s.h.key_press(eframe::egui::Key::Escape);
    s.wait(1);
    s.click_with(BREAKER, PointerButton::Secondary);
    s.wait(1);
    s.take(to, &name("05-the-menu"));
    s.h.get_by_label("Add to script\u{2026}").click();
    s.wait(1);
    s.take(to, &name("06-add-to-script"));
    s.click(NOTHING);
    s.wait(1);
    let (from, over) = (s.step_row(7), s.step_row(4));
    let grip = |y: f32| pos2(from.left() + 14.0, y);
    s.hover(grip(from.center().y));
    s.button(grip(from.center().y), PointerButton::Primary, true);
    s.hover(grip(from.top()));
    s.hover(grip(over.top() + 6.0));
    s.take(to, &name("07-dragged"));
    s.h.key_press(eframe::egui::Key::Escape);
    s.h.run_steps(1);
    s.button(grip(over.top()), PointerButton::Primary, false);
    s.aside();
    s.h.get_by_label("Run test").click();
    s.wait(6);
    s.take(to, &name("08-running"));
    s.run_out();
    s.wait(1);
    s.take(to, &name("09-passed"));
    let mut fails = eight();
    fails[2]["within_ms"] = json!(5);
    assert!(s.h.state_mut().take_test(&super::blocks::test_of(&fails)));
    s.wait(1);
    s.h.get_by_label("Run test").click();
    s.wait(4);
    s.aside();
    s.take(to, &name("10-failed"));
    let more: Vec<_> = eight().as_array().unwrap().iter().chain(&eight().as_array().unwrap()[..7]).cloned().collect();
    assert!(s.h.state_mut().take_test(&super::blocks::test_of(&json!(more))));
    s.wait(1);
    s.take(to, &name("11-fifteen"));
    s.h.state_mut().load_test(PUMP);
    s.h.state_mut().set_simulation_speed(1.0);
    s.wait(1);
    s.h.get_by_label("Run test").click();
    s.wait(38);
    s.take(to, &name("12-a-large-one"));
    s.run_out();
    let gone = json!([{"do": "press", "what": "-S02"}, {"check": "-K99", "id": {"device": "0".repeat(32)}, "is": "on", "within_ms": 200}]);
    assert!(s.h.state_mut().take_test(&super::blocks::test_of(&gone)));
    s.aside();
    s.wait(1);
    s.take(to, &name("13-a-missing-device"));
    s.h.state_mut().language_command("ui.language de");
    assert!(s.h.state_mut().take_test(&super::blocks::test_of(&eight())));
    s.wait(1);
    s.pick_step(8, eframe::egui::Modifiers::NONE);
    s.h.get_by_label("+ Schritt hinzuf\u{fc}gen").click();
    s.aside();
    s.wait(1);
    s.take(to, &name("14-german"));
    s.h.key_press(eframe::egui::Key::Escape);
    s.wait(1);
    s.click_with(COIL, PointerButton::Secondary);
    s.wait(1);
    s.h.get_by_label("Zum Skript\u{2026}").click();
    s.wait(1);
    s.take(to, &name("15-german-box"));

    let mut s = Stage::new(theme);
    let page = s.analogue_page();
    s.enter();
    s.show(page);
    s.run_fed();
    s.near([165.0, 90.0], [330.0, 260.0]);
    let at = s.pin(page, "A93", "1");
    s.click_with(at, PointerButton::Secondary);
    s.wait(1);
    s.take(to, &name("16-faults-of-an-output"));
    s.h.get_by_label("Under range").click();
    s.aside();
    s.wait(3);
    s.take(to, &name("17-under-its-range"));
}

#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_pictures_of_the_blocks_in_the_dark() {
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    pictures_of_the_blocks(&to, Theme::DARK, "dark");
}

#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_pictures_of_the_blocks_in_the_light() {
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    pictures_of_the_blocks(&to, Theme::LIGHT, "light");
}

/// Manage ▸ Tests with a small test and a large one, several picked, a drag, one that failed, outdated ones, and in German.
fn pictures_of_the_steps_in_manage(to: &Path, theme: Theme, word: &str) {
    use super::blocks::eight;
    use eframe::egui::Modifiers;
    let name = |of: &str| format!("{of}-{word}");
    let open = |s: &mut Stage, name: &str| {
        s.h.get_all_by_label_contains(name).next().unwrap().click();
        s.wait(1);
    };
    let mut s = Stage::in_manage(theme, &eight());
    s.aside();
    s.take(to, &name("20-manage-small"));
    s.h.state_mut().load_test(PUMP);
    s.h.state_mut().load_test(super::manage::SET);
    s.wait(1);
    s.run_all();
    open(&mut s, "The pump holds and trips");
    s.aside();
    s.take(to, &name("21-manage-small-ran"));
    open(&mut s, "The pump starts, holds and stops");
    s.pick_step(19, Modifiers::NONE);
    s.aside();
    s.wait(1);
    s.take(to, &name("22-manage-large-four-picked"));
    let (from, over) = (s.step_row(19), s.step_row(13));
    let grip = |y: f32| pos2(from.left() + 14.0, y);
    s.hover(grip(from.center().y));
    s.button(grip(from.center().y), PointerButton::Primary, true);
    s.hover(grip(from.top()));
    s.hover(grip(over.top() - 4.0));
    s.take(to, &name("23-manage-dragged"));
    s.h.key_press(eframe::egui::Key::Escape);
    s.h.run_steps(1);
    s.button(grip(over.top()), PointerButton::Primary, false);
    let row = s.step_row(12);
    s.hover(row.center());
    s.wait(1);
    s.take(to, &name("24-manage-a-note-offered"));
    // One fails, one was changed since, one cannot run.
    let mut fails = eight();
    fails[2]["within_ms"] = json!(5);
    let test = |name: &str, steps: serde_json::Value| json!({"test": name, "steps": steps});
    s.load_these(&json!([
        test("The contactor is too slow", fails),
        test("A button that is not there", json!([{"do": "press", "what": "-S99"}, {"check": "-K01", "is": "on"}])),
        test("Later", json!([])),
        test("The lamp says that it runs", json!([{"check": "-H01", "is": "off", "note": "Nothing runs yet"}, {"do": "press", "what": "-S02"}, {"check": "-H01", "is": "on", "within_ms": 200}])),
    ]));
    s.run_all();
    open(&mut s, "The contactor is too slow");
    s.aside();
    s.take(to, &name("25-manage-one-failed"));
    open(&mut s, "The lamp says that it runs");
    s.press_label("Take off step 1");
    open(&mut s, "A button that is not there");
    s.aside();
    s.take(to, &name("26-manage-one-cannot-run"));
    open(&mut s, "The lamp says that it runs");
    s.aside();
    s.take(to, &name("27-manage-outdated"));
    s.tab(ecad_app::shell::Tab::Live);
    s.wait(1);
    s.take(to, &name("29-card-outdated"));
    s.open_tests();
    s.h.state_mut().language_command("ui.language de");
    open(&mut s, "The contactor is too slow");
    s.aside();
    s.take(to, &name("30-manage-german"));
    s.h.state_mut().language_command("ui.language en");
    s.wait(1);
    s.press_label("Close the blocks");
    s.aside();
    s.take(to, &name("31-manage-blocks-closed"));
    s.press_label("+ Add step");
    s.h.set_size(eframe::egui::vec2(1100.0, 700.0));
    s.wait(2);
    s.take(to, &name("32-manage-small-window"));
}

/// The slider of the demo's output, and of its transmitter: at rest, pointed at, dragged, with a fault, near and far out.
fn pictures_of_the_slider(to: &Path, theme: Theme, word: &str) {
    let name = |of: &str| format!("{of}-{word}");
    let mut s = Stage::new(theme);
    s.enter();
    s.press_ribbon(SimulationRun::Run);
    s.page("PLC analogue");
    s.aside();
    s.wait(2);
    s.take(to, &name("40-slider-whole-page"));
    println!("{:?}", s.sliders());
    let all: Vec<String> = s.sliders().into_iter().map(|(n, _)| n.trim_end_matches(" on the page").to_string()).collect();
    for (n, of) in all.iter().enumerate() {
        let id = |shot: &str| name(&format!("{}{shot}", 41 + n * 10));
        s.page("PLC analogue");
        let xf = s.h.state().cad.canvas.xf.unwrap();
        let at = xf.to_world(s.slider(of).center());
        s.near([at.x - 55.0, at.y - 40.0], [at.x + 55.0, at.y + 40.0]);
        s.aside();
        s.wait(1);
        s.take(to, &id("-slider-at-rest"));
        let at = s.slider(of).center();
        s.hover(at);
        s.wait(4);
        s.take(to, &id("a-slider-pointed-at"));
        s.button(at, PointerButton::Primary, true);
        s.hover(at + eframe::egui::vec2(9.0, 0.0));
        s.take(to, &id("b-slider-dragged"));
        s.button(at, PointerButton::Primary, false);
        for (fault, shot) in [("Under range", "c-slider-under"), ("Over range", "d-slider-over")] {
            s.hover(at);
            s.button(at, PointerButton::Secondary, true);
            s.button(at, PointerButton::Secondary, false);
            s.wait(1);
            s.press_label(fault);
            s.aside();
            s.wait(2);
            s.take(to, &id(shot));
        }
        s.press_ribbon(SimulationRun::MendAll);
    }
    s.page("PLC analogue");
    s.h.state_mut().cad.session.zoom_about(0.7, Vec2::new(210.0, 150.0)).unwrap();
    s.aside();
    s.wait(1);
    s.take(to, &name("60-slider-far-out"));
    let mut s = Stage::new(theme);
    let page = s.analogue_page();
    s.enter();
    s.show(page);
    s.run_fed();
    s.aside();
    s.wait(2);
    s.take(to, &name("61-slider-page-of-its-own"));
}

#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_pictures_of_manage_and_the_slider_in_the_dark() {
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    pictures_of_the_slider(&to, Theme::DARK, "dark");
    pictures_of_the_steps_in_manage(&to, Theme::DARK, "dark");
}

#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_pictures_of_manage_and_the_slider_in_the_light() {
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    pictures_of_the_slider(&to, Theme::LIGHT, "light");
    pictures_of_the_steps_in_manage(&to, Theme::LIGHT, "light");
}

/// What of a trial is in the project: tests as it has them and otherwise, settings other than its own, and a potential that was just added.
#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_pictures_of_tests_in_the_project() {
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    for (theme, name) in [(Theme::DARK, "dark"), (Theme::LIGHT, "light")] {
        let mut s = Stage::with_tests(theme);
        for test in [super::export::APART, super::export::LONG] {
            s.pick_test(test, PointerButton::Primary);
            s.press_ribbon(SimulationRun::AddToProject);
            s.wait(1);
        }
        s.h.get_by_role_and_label(Role::TextInput, "Note").click();
        s.wait(1);
        s.h.get_by_role_and_label(Role::TextInput, "Note").type_text("After the repair");
        s.wait(2);
        s.aside();
        s.take(&to, &format!("sim9-tests-in-project-{name}"));
        s.part("Settings");
        s.press_ribbon(SimulationRun::AddToProject);
        s.setup(r#"{ "supply": "400/230 V 3~ 50 Hz", "figures": { "coil_pulls_in_ms": 400 } }"#);
        s.wait(2);
        s.aside();
        s.take(&to, &format!("sim9-settings-of-the-project-{name}"));
        s.h.state_mut().open_potentials();
        s.wait(2);
        s.h.get_by_label("Add potential").click();
        s.wait(2);
        s.h.state_mut().settings.potentials.table.edit.as_mut().unwrap().text = "24V2".into();
        s.wait(1);
        s.h.key_press(eframe::egui::Key::Enter);
        s.wait(3);
        s.aside();
        s.take(&to, &format!("wir97-potential-added-{name}"));
    }
}

/// The time the graph shows: a second, twelve, all of a long trial, moved back, its list, what is no time, and a narrow window.
#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_pictures_of_the_time_shown_on_the_graph() {
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    for (theme, name) in [(Theme::DARK, "dark"), (Theme::LIGHT, "light")] {
        let mut s = Stage::new(theme);
        s.page("Control");
        s.enter();
        s.run_fed();
        s.add_to_graph(START, "Graph: on or off");
        s.add_to_graph(super::stage::COIL, "Graph: on or off");
        s.page("Field");
        let [x, y] = s.pin_of("Field", "M01");
        s.add_to_graph([x, y - 10.0], "Graph: speed");
        s.page("Control");
        s.wait(10);
        let stop = s.pin_of("Control", "S01");
        for _ in 0..2 {
            s.click(START);
            s.wait(25);
            s.click(stop);
            s.wait(20);
        }
        s.press_ribbon(SimulationRun::Pause);
        let take = |s: &mut Stage, what: &str| {
            s.aside();
            s.wait(1);
            s.take(&to, &format!("graph-time-{what}-{name}"));
        };
        take(&mut s, "1-twelve-seconds");
        s.pick_time("1 s");
        take(&mut s, "2-one-second");
        s.pick_time("5 s");
        let at = s.graph_middle();
        s.drag(at, 320.0);
        take(&mut s, "3-moved-back");
        s.open_times();
        take(&mut s, "4-list");
        s.h.key_press(eframe::egui::Key::Escape);
        s.type_time("soon");
        take(&mut s, "5-no-time");
        for until in [900_000, 2_400_000, 3_750_000] {
            s.go_on_until(until);
            s.press_ribbon(SimulationRun::Run);
            s.click(START);
            s.wait(20);
            s.go_on_until(until + 300_000);
            s.press_ribbon(SimulationRun::Run);
            s.click(stop);
            s.wait(20);
            s.press_ribbon(SimulationRun::Pause);
        }
        s.pick_time("All");
        take(&mut s, "6-all-of-a-long-trial");
        s.h.state_mut().save_graph(ecad_app::simulation::graph::GraphFile::Picture, to.join("graph-time-6-saved.png").to_str().unwrap());
        s.pick_time("12 s");
        take(&mut s, "7-twelve-seconds-after-an-hour");
        s.h.set_size(eframe::egui::vec2(1100.0, 700.0));
        s.wait(2);
        let at = s.graph_middle();
        s.drag(at, 60.0);
        for _ in 0..2 {
            s.click_graph(at);
        }
        take(&mut s, "8-narrow-moved-back");
        s.pick_time("All");
        take(&mut s, "9-narrow-all");
        s.h.set_size(eframe::egui::vec2(900.0, 560.0));
        s.wait(2);
        take(&mut s, "10-smallest-all");
    }
}
