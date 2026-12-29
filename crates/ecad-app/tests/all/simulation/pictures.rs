//! Pictures of the workspace, to look at. Only a run with `ECAD_TESTER_SHOTS` set to a folder takes them.

use std::path::Path;

use ecad_app::commands::ribbon::SimulationRun;
use ecad_canvas::geom::{Bounds2, Vec2};
use ecad_widgets::Theme;
use eframe::egui::{PointerButton, Rect, pos2};
use egui_kittest::kittest::Queryable;
use serde_json::json;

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
