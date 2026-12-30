//! A push button with a lamp in it, a drive, breakers that are off at the start and a line that two supplies come to, on the demo project, as
//! "Tell it what your own symbols are", "Settings" and "Two supplies onto one line" in `docs/user/simulation.md` have them.

use ecad_app::commands::ribbon::SimulationRun;
use ecad_app::shell::{Tab, Workspace};
use ecad_model::PageId;
use ecad_simulation::run::State;
use ecad_simulation::setup::Breakers;
use ecad_simulation::setup::kinds::FunctionKind;
use ecad_widgets::Theme;
use eframe::egui::{Event, Key, PointerButton, Role};
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

use super::kind::{line, outline};
use super::stage::{COIL, Stage};
use crate::pages::project_panel::doc;

/// On the page "Functions", the contact and the lamp of the push button, the switch that feeds the lamp, and the change-over switch.
pub(super) const CONTACT: [f64; 2] = [90.0, 180.0];
pub(super) const LAMP: [f64; 2] = [110.0, 180.0];
pub(super) const FEEDS_LAMP: [f64; 2] = [110.0, 220.0];
pub(super) const CHANGE_OVER: [f64; 2] = [200.0, 180.0];
/// On the page "Drive", the drive, and the switches that enable it and turn it round.
pub(super) const DRIVE: [f64; 2] = [130.0, 180.0];
pub(super) const ENABLE: [f64; 2] = [155.0, 215.0];
pub(super) const BACKWARD: [f64; 2] = [175.0, 215.0];

impl Stage {
    fn new_page(&mut self, title: &str) -> PageId {
        self.run("newpage", json!({"title": title}));
        let page = *doc(&mut self.h).page_order().last().unwrap();
        self.show(page);
        page
    }

    fn wire(&mut self, points: &[[f64; 2]]) {
        self.run("wire", json!({"points": points}));
    }

    /// A page with symbols of a person's own: a push button with a lamp in it, that pulls a contactor in and has its lamp fed by a switch, and
    /// a change-over switch between two lamps.
    pub(super) fn functions_page(&mut self) -> PageId {
        let page = self.new_page("Functions");
        let points = [("13", -10.0, 15.0), ("14", -10.0, -15.0), ("X1", 10.0, 15.0), ("X2", 10.0, -15.0)];
        let graphics = [
            outline([[-18.0, -9.0], [18.0, -9.0], [18.0, 9.0], [-18.0, 9.0]]),
            line([-10.0, 15.0], [-10.0, 5.0]),
            line([-10.0, -15.0], [-10.0, -5.0]),
            line([-10.0, -5.0], [-14.0, 6.0]),
            json!({"kind": "circle", "center": [10.0, 0.0], "radius": 4.0}),
            line([10.0, 15.0], [10.0, 4.0]),
            line([10.0, -15.0], [10.0, -4.0]),
        ];
        self.own_symbol("Push button with a lamp", "pb_lamp", "S", &graphics, &points, [-20.0, 0.0]);
        let points = [("11", 0.0, -15.0), ("12", -5.0, 15.0), ("14", 5.0, 15.0)];
        let graphics =
            [line([0.0, -15.0], [0.0, -6.0]), line([-5.0, 15.0], [-5.0, 6.0]), line([5.0, 15.0], [5.0, 6.0]), line([0.0, -6.0], [-6.0, 8.0])];
        self.own_symbol("Change-over switch", "co_own", "S", &graphics, &points, [-8.0, 0.0]);

        self.run("place", json!({"symbol": "pb_lamp", "at": [100.0, 180.0], "tag": "S98"}));
        self.run("place", json!({"symbol": "sel", "at": FEEDS_LAMP, "tag": "S99"}));
        self.run("place", json!({"symbol": "coil", "at": [90.0, 135.0], "tag": "K98"}));
        self.arrow_over(page, "24V", "S98", "13", 250.0);
        self.arrow_over(page, "24V", "S99", "13", 250.0);
        let (from, to) = (self.pin(page, "S99", "14"), self.pin(page, "S98", "X1"));
        self.wire(&[from, to]);
        let (from, to) = (self.pin(page, "S98", "14"), self.pin(page, "K98", "A1"));
        self.wire(&[from, to]);
        self.arrow_under(page, "0V", "S98", "X2", 145.0);
        self.arrow_under(page, "0V", "K98", "A2", 105.0);

        self.run("place", json!({"symbol": "co_own", "at": CHANGE_OVER, "tag": "S97"}));
        self.arrow_under(page, "24V", "S97", "11", 140.0);
        for (tag, x, from) in [("H98", 170.0, "12"), ("H99", 230.0, "14")] {
            self.run("place", json!({"symbol": "lamp", "at": [x, 225.0], "tag": tag}));
            let (from, to) = (self.pin(page, "S97", from), self.pin(page, tag, "X2"));
            self.wire(&[from, [from[0], 202.0], [x, 202.0], to]);
            self.arrow_over(page, "0V", tag, "X1", 250.0);
        }
        page
    }

    /// A page with a drive that has a symbol of a person's own, its motor, and a switch each for its enable and its direction.
    pub(super) fn drive_page(&mut self) -> PageId {
        let page = self.new_page("Drive");
        let over = [("L1", -30.0), ("L2", -20.0), ("L3", -10.0), ("24", 15.0), ("EN", 25.0), ("DIR", 45.0)].map(|(l, x)| (l, x, 15.0));
        let under = [("U", -30.0), ("V", -20.0), ("W", -10.0), ("13", 25.0), ("14", 35.0)].map(|(l, x)| (l, x, -15.0));
        let points: Vec<(&str, f64, f64)> = over.into_iter().chain(under).collect();
        let mut graphics = vec![outline([[-35.0, -10.0], [50.0, -10.0], [50.0, 10.0], [-35.0, 10.0]])];
        graphics.extend(points.iter().map(|(_, x, y): &(&str, f64, f64)| line([*x, *y], [*x, y - 5.0 * y.signum()])));
        self.own_symbol("Pump drive", "drive_own", "T", &graphics, &points, [-37.0, 0.0]);
        self.run("place", json!({"symbol": "drive_own", "at": DRIVE, "tag": "T98"}));
        for phase in ["L1", "L2", "L3"] {
            self.arrow_over(page, phase, "T98", phase, 240.0);
        }
        let mut last = self.pin(page, "T98", "24");
        for (tag, at, point) in [("S100", ENABLE, "EN"), ("S101", BACKWARD, "DIR")] {
            self.run("place", json!({"symbol": "sel", "at": at, "tag": tag}));
            let (from, to) = (self.pin(page, tag, "14"), self.pin(page, "T98", point));
            self.wire(&[from, to]);
            let over = self.pin(page, tag, "13");
            self.wire(&[last, [last[0], 238.0], [over[0], 238.0], over]);
            last = [over[0], 238.0];
        }
        self.run("place", json!({"symbol": "motor3", "at": [110.0, 130.0], "tag": "M98"}));
        for (key, value) in [("rating.voltage", "400 V"), ("rating.current", "2.6 A")] {
            self.run("setprop", json!({"device": "-M98", "key": key, "value": value}));
        }
        for (phase, end) in [("U", "U1"), ("V", "V1"), ("W", "W1")] {
            let (from, to) = (self.pin(page, "T98", phase), self.pin(page, "M98", end));
            self.wire(&[from, to]);
        }
        page
    }

    /// A page where 24V_B comes in with a supply of its own, and a switch could lead 24V to it as well.
    pub(super) fn two_supplies_page(&mut self) -> PageId {
        let mut table = self.run("wiresettings", json!({}))["potentials"].as_array().unwrap().clone();
        table.push(json!({"name": "24V_B", "kind": "dc_plus", "supply": "24 V DC"}));
        let rows: Vec<Value> = table.iter().map(row_of).collect();
        self.run("wiresettings", json!({"potentials": rows}));
        let page = self.new_page("Two supplies");
        self.run("place", json!({"symbol": "sel", "at": [100.0, 210.0], "tag": "S102"}));
        self.run("place", json!({"symbol": "lamp", "at": [100.0, 150.0], "tag": "H102"}));
        self.arrow_over(page, "24V", "S102", "13", 240.0);
        let (from, to) = (self.pin(page, "S102", "14"), self.pin(page, "H102", "X1"));
        self.wire(&[from, to]);
        self.arrow_under(page, "0V", "H102", "X2", 125.0);
        self.run("place", json!({"symbol": "continuation", "at": [130.0, 180.0], "name": "24V_B"}));
        self.wire(&[[130.0, 180.0], [100.0, 180.0]]);
        page
    }

    /// Types `text` in the field called `field`.
    pub(super) fn enter_in(&mut self, field: &str, text: &str) {
        self.h.get_by_label(field).click();
        self.wait(1);
        self.h.get_by_label(field).type_text(text);
        self.wait(1);
    }

    /// Fills in the form of the drive: its enable, its direction, half its speed, and a contact that says it is ready.
    pub(super) fn say_the_drive(&mut self) {
        for (field, point) in [("Enabled at, 1", "24"), ("Enabled at, 2", "EN"), ("Backward at, 1", "24"), ("Backward at, 2", "DIR")] {
            self.pick(field, point);
        }
        self.h.get_by_label("a fixed value").click();
        self.wait(1);
        self.enter_in("Its speed", "50");
        self.enter_in("To full speed in", "500");
    }

    fn says_so(&self, words: &str) -> bool {
        self.h.query_all_by_label_contains(words).next().is_some()
    }
}

/// A row of the potentials table as it is written, of one that was read.
pub(super) fn row_of(read: &Value) -> Value {
    let keys = ["name", "prefix", "kind", "supply", "fed_by"];
    Value::Object(keys.iter().filter_map(|k| Some((k.to_string(), read.get(*k).filter(|v| !v.is_null())?.clone()))).collect())
}

#[test]
fn a_push_button_with_a_lamp_is_two_things_once_the_form_says_so() {
    let mut s = Stage::new(Theme::DARK);
    let page = s.functions_page();
    s.enter();
    s.show(page);
    s.press_ribbon(SimulationRun::Run);
    s.open_form(CONTACT);
    // The marks say the lamp too: it has a tab of its own beside the button.
    s.h.get_by_label("+ Function");
    s.h.get_all_by_label("Lamp").next().expect("its tab").click();
    s.wait(1);
    assert!(s.says_so("What else is it?") && s.says_so("Nothing of it moves."));
    s.h.get_by_role_and_label(Role::Button, "Use").click();
    s.wait(1);
    let d = doc(&mut s.h);
    let says = &d.definitions().values().find(|d| d.name.as_str() == "Push button with a lamp").unwrap().behaviour;
    let further: Vec<_> = says.further.values().map(|f| f.kind).collect();
    assert_eq!((says.main.kind, further), (Some(FunctionKind::Button), vec![Some(FunctionKind::Lamp)]));

    let at = |s: &mut Stage| [s.state("-S98"), s.state("-S98:X1/X2"), s.state("-K98")];
    assert_eq!(at(&mut s), [Some(State::Off); 3]);
    s.click(FEEDS_LAMP);
    s.wait(2);
    assert_eq!(at(&mut s), [Some(State::Off), Some(State::Lit), Some(State::Off)], "lit, and not pressed");
    s.click(FEEDS_LAMP);
    let press = s.screen(CONTACT);
    s.hover(press);
    s.button(press, PointerButton::Primary, true);
    s.wait(2);
    assert_eq!(at(&mut s), [Some(State::On), Some(State::Off), Some(State::PulledIn)], "pressed, and not lit");
    s.button(press, PointerButton::Primary, false);
    s.wait(2);

    // On the lamp a click presses the button, and Watch has each by its own name.
    let press = s.screen(LAMP);
    s.hover(press);
    s.button(press, PointerButton::Primary, true);
    s.wait(2);
    assert_eq!(s.state("-S98"), Some(State::On));
    s.button(press, PointerButton::Primary, false);
    s.wait(1);
    s.click_with(LAMP, PointerButton::Secondary);
    s.wait(1);
    s.tick("Watch");
    s.h.key_press(Key::Escape);
    s.wait(1);
    assert!(s.says_so("-S98:X1/X2"));
}

#[test]
fn a_drive_given_by_the_form_runs_its_motor_both_ways() {
    let mut s = Stage::new(Theme::DARK);
    let page = s.drive_page();
    s.enter();
    s.show(page);
    s.press_ribbon(SimulationRun::Run);
    s.open_form(DRIVE);
    s.h.get_by_label("a signal").click();
    s.wait(1);
    let use_it = |s: &Stage| {
        use egui_kittest::kittest::NodeT;
        !s.h.get_by_role_and_label(Role::Button, "Use").accesskit_node().is_disabled()
    };
    assert!(s.says_so("Pick both points.") && !use_it(&s), "a signal needs its points");
    s.say_the_drive();
    s.h.get_by_label("+ Contact").click();
    s.wait(1);
    s.pick("Contact 1, point 1", "13");
    s.pick("Contact 1, point 2", "14");
    s.h.get_by_label("Ready").click();
    s.wait(1);
    assert!(s.says_so("Joined: 13-14") && use_it(&s));
    s.h.get_by_role_and_label(Role::Button, "Use").click();
    s.wait(1);

    assert_eq!((s.state("-T98"), s.state("-M98")), (Some(State::Off), Some(State::Off)), "fed, and not enabled");
    s.click(ENABLE);
    s.wait(15);
    let half = |forward: bool| Some(State::Turning { forward, speed: 0.5 });
    assert_eq!((s.state("-T98"), s.state("-M98")), (half(true), half(true)));
    s.click(BACKWARD);
    s.wait(20);
    assert_eq!((s.state("-T98"), s.state("-M98")), (half(false), half(false)));
    s.trip("-T98");
    s.wait(1);
    assert_eq!(s.state("-T98"), Some(State::Tripped));
    // In Check, under the ribbon's.
    s.h.get_all_by_label("Reset").last().unwrap().click();
    s.wait(3);
    assert!(s.says_so("does not start again by itself"), "its enable stayed on");
    s.click(ENABLE);
    s.wait(1);
    s.click(ENABLE);
    s.wait(15);
    assert_eq!(s.state("-M98"), half(false));
}

#[test]
fn with_breakers_off_at_the_start_the_line_and_a_dead_device_say_so() {
    let mut s = Stage::new(Theme::DARK);
    s.page("Control");
    s.enter();
    s.tab(Tab::Manage);
    s.part("Settings");
    s.h.get_by_label("Breakers off").click();
    s.wait(1);
    let mut kept = None;
    s.keep(|v| kept = v.setup.breakers);
    assert_eq!(kept, Some(Breakers::Off));
    s.tab(Tab::Live);
    s.h.state_mut().fit_sheet();
    s.wait(1);
    s.press_ribbon(SimulationRun::Run);
    assert_eq!((s.state("-Q03"), s.state("-Q11")), (Some(State::Off), Some(State::Off)));
    assert!(s.says_so("Every breaker is off."));
    s.click_with(COIL, PointerButton::Secondary);
    s.wait(1);
    s.h.get_by_label("Why is it off?").click();
    s.wait(1);
    assert!(s.says_so("The first breaker that is off on the way:") || s.says_so("-Q"), "a breaker is named");
    s.h.key_press(Key::Escape);
    s.h.get_all_by_label("All on").last().unwrap().click();
    s.wait(1);
    assert_eq!((s.state("-Q03"), s.says_so("Every breaker is off.")), (Some(State::On), false));
    s.press_ribbon(SimulationRun::Reset);
    assert_eq!(s.state("-Q03"), Some(State::Off), "as it began");
}

#[test]
fn a_line_that_two_supplies_come_to_is_told_and_settled_by_what_feeds_it() {
    let mut s = Stage::new(Theme::DARK);
    let page = s.two_supplies_page();
    s.enter();
    s.show(page);
    s.press_ribbon(SimulationRun::Run);
    s.wait(1);
    assert!(s.says_so("24V_B is taken to have only what comes through -S102"));
    s.h.get_by_label("Fed by\u{2026}").click();
    s.wait(1);
    assert_eq!((s.h.state().shell.state.workspace, s.h.state().shell.state.tab()), (Workspace::Wiring, Tab::Potentials));
    // What feeds it is typed where that led to.
    s.h.event(Event::Text("-S102".into()));
    s.h.run_steps(1);
    s.h.key_press(Key::Enter);
    s.wait(1);
    let fed_by = |s: &mut Stage| {
        let of = s.run("wiresettings", json!({}))["potentials"].as_array().unwrap().iter().find(|r| r["name"] == "24V_B").cloned();
        of.unwrap()["fed_by"].clone()
    };
    assert_eq!(fed_by(&mut s), "-S102");
    s.enter();
    s.show(page);
    s.press_ribbon(SimulationRun::Run);
    s.wait(1);
    assert!(!s.says_so("24V_B is taken"), "it is settled");
}

/// Two breakers with no rated current, from L1 onto one name. Both faults stand in Check from the start, the ratings in one row for all, and the
/// line over the page says none of them.
#[test]
fn check_has_a_name_behind_two_breakers_and_those_with_no_rating() {
    let mut s = Stage::new(Theme::DARK);
    let page = s.new_page("Twice");
    for (x, tag) in [(80.0, "Q98"), (130.0, "Q99")] {
        s.run("place", json!({"symbol": "mcb1", "at": [x, 200.0], "tag": tag}));
        s.arrow_over(page, "L1", tag, "1", 240.0);
        s.arrow_under(page, "9L1", tag, "2", 160.0);
    }
    s.enter();
    s.show(page);
    s.press_ribbon(SimulationRun::Run);
    s.wait(1);
    for says in ["One name stands behind two breakers, at -Q98:2, -Q99:2", "so they never trip by themselves: -Q98, -Q99"] {
        assert_eq!(s.h.query_all_by_label_contains(says).count(), 1, "{says}: in Check, and not over the page");
    }
}

/// The demo says itself which side of each breaker is fed and what brings each current back, whatever supply it is tried with.
#[test]
fn the_demo_leaves_nothing_open_of_its_supplies() {
    let mut s = Stage::new(Theme::DARK);
    for setup in [json!({}), json!({"supply": "400/230 V 3~ 50 Hz"})] {
        let came = s.run("simulate", json!({"setup": setup}));
        assert_eq!((&came["supposed"], &came["doubts"]), (&json!([]), &json!([])), "{setup}");
    }
}

/// As "Lines on earth" in `docs/user/simulation.md` has it: the card Check names the line and where it meets the earth.
#[test]
fn a_line_that_meets_earth_with_no_bond_marked_is_told_in_check() {
    let mut s = Stage::new(Theme::DARK);
    let page = s.new_page("Earthed");
    s.run("place", json!({"symbol": "sel", "at": [100.0, 210.0], "tag": "S103"}));
    s.arrow_over(page, "24V", "S103", "13", 240.0);
    s.arrow_under(page, "PE", "S103", "14", 180.0);
    s.enter();
    s.show(page);
    s.press_ribbon(SimulationRun::Run);
    s.wait(1);
    assert!(s.says_so("24V meets earth at -S103:14"));
}

/// A frame takes what lies in it, the wires too, and only Watch has a use for those.
#[test]
fn a_frame_puts_the_wires_that_lie_in_it_on_watch() {
    let mut s = Stage::new(Theme::DARK);
    s.page("Control");
    s.enter();
    s.frame_the_buttons();
    s.tick("Watch");
    s.tick("Operate");
    let mut kept = (0, 0);
    let is_wire = |k: &&ecad_engine::simulation::things::Kept| matches!(k, ecad_engine::simulation::things::Kept::Wire(_));
    s.keep(|v| kept = (v.watch.iter().filter(is_wire).count(), v.operate.iter().filter(is_wire).count()));
    assert!(kept.0 > 0 && kept.1 == 0, "{kept:?}");
}

/// A switch with arrows of one name at both sides takes nothing away: Check has a note with both places, for a name that is no potential too.
#[test]
fn a_name_that_leads_past_a_switch_is_in_check() {
    let mut s = Stage::new(Theme::DARK);
    let page = s.new_page("Names");
    for (x, tag, name) in [(100.0, "S103", "24V"), (150.0, "S104", "GO_ON")] {
        s.run("place", json!({"symbol": "sel", "at": [x, 210.0], "tag": tag}));
        s.arrow_over(page, name, tag, "13", 240.0);
        s.arrow_under(page, name, tag, "14", 180.0);
    }
    s.enter();
    s.show(page);
    s.press_ribbon(SimulationRun::Run);
    s.wait(1);
    assert!(s.says_so("The name 24V joins -S103:13, -S103:14 past -S103"));
    assert!(s.says_so("The arrows at -S104:13, -S104:14 have one name"));
}
