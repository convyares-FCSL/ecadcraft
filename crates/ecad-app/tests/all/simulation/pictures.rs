//! Pictures of the workspace, to look at. Only a run with `ECAD_TESTER_SHOTS` set to a folder takes them.

use std::path::Path;

use ecad_app::commands::ribbon::SimulationRun;
use ecad_canvas::geom::{Bounds2, Vec2};
use ecad_widgets::Theme;
use eframe::egui::{PointerButton, Rect, Role, pos2};
use egui_kittest::kittest::Queryable;
use serde_json::json;

use super::script::PUMP;
use super::stage::{BREAKER, START, Stage, WIRE};
use crate::canvas::mouse::shot;
use crate::pages::project_panel::shots;

impl Stage {
    fn take(&mut self, to: &Path, name: &str) {
        println!("{name}");
        shot(&self.h, &self.deltas, &to.join(format!("{name}.png"))).expect("a graphics adapter, also one in software");
    }

    /// The pointer where nothing is.
    fn aside(&mut self) {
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
    fn near(&mut self, from: [f64; 2], to: [f64; 2]) {
        let part = Bounds2 { min: Vec2::new(from[0], from[1]), max: Vec2::new(to[0], to[1]) };
        let room = Rect::from_min_max(pos2(300.0, 185.0), pos2(1560.0, 1010.0));
        assert!(self.h.state_mut().fit_bounds(part, room));
        self.h.run_steps(4);
    }

    fn control(&mut self) {
        self.page("Control");
        self.near([20.0, 130.0], [150.0, 285.0]);
    }

    fn power(&mut self) {
        self.page("Motor starter");
        self.near([20.0, 95.0], [150.0, 285.0]);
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
    s.near([20.0, 150.0], [160.0, 285.0]);
    s.take(&to, "07-running-motor");
    s.control();
    s.click_with([45.0, 155.0], PointerButton::Secondary);
    s.wait(2);
    s.take(&to, "08-right-click");
    s.click_with([140.0, 140.0], PointerButton::Primary);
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
    s.click_with([45.0, 155.0], PointerButton::Secondary);
    s.wait(2);
    let why = s.h.get_by_label("Why is it off?").rect().center();
    s.hover(why);
    s.button(why, PointerButton::Primary, true);
    s.button(why, PointerButton::Primary, false);
    s.wait(2);
    s.take(&to, "11-why-is-it-off");
    s.click_with([140.0, 140.0], PointerButton::Primary);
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
        s.h.state_mut().load_test(PUMP);
        s.control();
        s.take(&to, &format!("41-steps-{name}"));
        s.h.get_by_label("Note").click();
        s.wait(2);
        s.take(&to, &format!("51-note-typed-{name}"));
        s.h.key_press(eframe::egui::Key::Escape);
        s.wait(1);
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
        let text = std::fs::read_to_string(PUMP).unwrap().replacen("\"within_ms\": 200", "\"within_ms\": 10", 1);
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
