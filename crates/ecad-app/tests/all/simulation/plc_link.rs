//! The demo joined to a PLC in memory, by the window, as "Your own PLC program" in `docs/user/simulation.md` has it: set up, matched, run, and
//! what is said when the PLC stops, is lost, is slow, and at the end.

use std::sync::Arc;
use std::time::Duration;

use ecad_app::commands::ribbon::{PlcLinkRun, SimulationRun};
use ecad_app::shell::Tab;
use ecad_app::simulation::plc_link::way::{PlcWay, Runtime, ThisComputer};
use ecad_engine::simulation::Trial;
use ecad_engine::simulation::plc::Join;
use ecad_model::objects::plc::Signal;
use ecad_plc_link::address::Approved;
use ecad_plc_link::fake::{FakePlc, FakeTime};
use ecad_plc_link::plan::Timing;
use ecad_plc_link::plc::{CycleNames, PlcDriver, PlcState, Trouble};
use ecad_plc_link::value::Value;
use ecad_simulation::model::{Part, Thing};
use ecad_simulation::run::Act;
use ecad_widgets::Theme;
use eframe::egui::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use super::stage::Stage;
use crate::pages::project_panel::{doc, head, shots};

const NET_ID: &str = "10.0.0.7.1.1";
const NET_ID_FIELD: &str = "ecad.simulation.plc.setup.net_id";
const ALLOW: &str = "ecad.simulation.plc.setup.allow";

/// A way to the PLC in memory, by the time of a test.
struct InMemory {
    plc: FakePlc,
    time: FakeTime,
}

impl PlcWay for InMemory {
    fn driver(&self) -> Box<dyn PlcDriver> {
        Box::new(self.plc.clone())
    }

    fn here(&self) -> ThisComputer {
        ThisComputer {
            name: Some("WORKSHOP-PC".into()),
            ips: vec![[10, 0, 0, 25], [192, 168, 1, 4]],
            net_id: Ok([10, 0, 0, 25, 1, 1]),
            runtimes: vec![Runtime { name: "UmRT_Pump".into(), net_id: [10, 0, 0, 7, 1, 1] }],
        }
    }

    fn join(&self, to: Approved) -> Join {
        let each = Duration::from_millis(100);
        let timing = Timing { round: each, state: each, again: each };
        Join { timing, time: Box::new(self.time.clone()), ..Join::new(self.driver(), to) }
    }
}

struct Rig {
    s: Stage,
    plc: FakePlc,
    time: FakeTime,
}

impl Rig {
    /// The demo in Simulation, and a PLC with a program for its pump: two of its names are those of no channel's text.
    fn new(theme: Theme) -> Rig {
        let mut s = Stage::new(theme);
        let time = FakeTime::new();
        let plc = FakePlc::new(&time);
        for name in ["diPumpRuns", "diMotorBreakerOn", "diAutoSelected", "diSumpLevelHigh", "doPumpOn", "doAlarmLamp"] {
            plc.add(&format!("GVL_IO.{name}"), Value::Bool(false));
        }
        for name in ["aiPressure", "aiSpeedFeedback", "aoSpeedSetpoint"] {
            plc.add(&format!("GVL_IO.{name}"), Value::Int(0));
        }
        plc.tell_cycles(CycleNames { count: "SYS.count".into(), length: "SYS.length".into(), unit: Duration::from_millis(1) });
        plc.add("SYS.count", Value::Udint(0));
        plc.add("SYS.length", Value::Udint(10));
        s.h.state_mut().set_plc_way(Arc::new(InMemory { plc: plc.clone(), time: time.clone() }));
        s.page("PLC digital");
        s.enter();
        Rig { s, plc, time }
    }

    fn run(&mut self, run: PlcLinkRun) {
        self.s.press_ribbon(SimulationRun::Plc(run));
        self.s.wait(1);
    }

    fn press(&mut self, label: &str) {
        self.s.h.get_by_role_and_label(Role::Button, label).click();
        self.s.wait(1);
    }

    fn close(&mut self) {
        self.id("ecad.simulation.plc.setup.close").click();
        self.s.wait(1);
    }

    /// Whether the window shows these words. What a screen reader was told last does not count.
    fn says(&self, words: &str) -> bool {
        self.s.h.query_all_by_label_contains(words).any(|n| n.accesskit_node().live() == eframe::egui::accesskit::Live::Off)
    }

    fn id<'a>(&'a self, id: &'a str) -> egui_kittest::Node<'a> {
        self.s.h.query_all_by(|n| n.author_id() == Some(id)).next().unwrap_or_else(|| panic!("no {id}"))
    }

    fn is_allowed(&self) -> bool {
        self.id(ALLOW).accesskit_node().toggled() == Some(eframe::egui::accesskit::Toggled::True)
    }

    /// Setup filled in as a person does.
    fn set_up(&mut self) {
        self.run(PlcLinkRun::Setup);
        self.id(NET_ID_FIELD).click();
        self.s.wait(1);
        self.id(NET_ID_FIELD).type_text(NET_ID);
        self.s.wait(1);
        self.press("Test connection");
    }

    fn allow(&mut self) {
        self.id(ALLOW).click();
        self.s.wait(1);
    }

    /// Set up, matched and joined.
    fn joined(theme: Theme) -> Rig {
        let mut rig = Rig::new(theme);
        rig.set_up();
        rig.allow();
        rig.press("Match the names…");
        rig.run(PlcLinkRun::UseNames);
        rig.s.tab(Tab::Live);
        rig.s.page("PLC digital");
        rig.run(PlcLinkRun::Connect);
        rig.turns(3);
        assert!(rig.says("PLC connected"), "it works");
        rig
    }

    /// Rounds of the link, with frames after each.
    fn turns(&mut self, count: usize) {
        for _ in 0..count {
            assert!(self.time.step());
            self.s.wait(1);
        }
    }

    /// Whether the output with that text is on in the drawing, and what it is there.
    fn output(&mut self, name: &str) -> (bool, Part, u32) {
        let project = self.s.h.state().project().unwrap().clone();
        let session = &mut self.s.h.state_mut().cad.session;
        let of = |t: &Trial| {
            let run = t.run();
            let mut all = (0..run.circuit().devices.len()).map(Part).flat_map(|p| (0..16).map(move |n| (p, n)));
            let (part, n) = all.find(|(p, n)| t.name(Thing::Output(*p, *n)) == name && run.output(*p, *n).is_some()).unwrap();
            (run.output(part, n).unwrap(), part, n)
        };
        project.read(session, |p, _| of(p.trial().unwrap())).unwrap()
    }

    fn act(&mut self, act: Act) {
        let project = self.s.h.state().project().unwrap().clone();
        let session = &mut self.s.h.state_mut().cad.session;
        project.configure(session, |p| p.trial_mut().unwrap().act(act)).unwrap().unwrap();
        self.s.wait(1);
    }

    /// The variables that the channels of the drawing have.
    fn variables(&mut self) -> Vec<String> {
        let d = doc(&mut self.s.h);
        let slots = d.devices().keys().filter_map(|id| ecad_electrical::plc::edit::slot_of(&d, *id));
        let mut all: Vec<String> = Vec::new();
        for slot in slots {
            for i in 0..slot.channel_count() {
                let is_digital =
                    matches!(slot.signal_of(i), Some(Signal::DigitalIn(_) | Signal::DigitalOut(_) | Signal::AnalogIn(_) | Signal::AnalogOut(_)));
                all.extend(slot.channel(i).filter(|_| is_digital).and_then(|c| c.plc_variable.as_ref()).map(ToString::to_string));
            }
        }
        all.sort();
        all
    }

    /// The cycles the program did so far, for a PLC at `speed` over that many rounds of 100 ms.
    fn cycles(&mut self, rounds: u32, speed: f64) {
        let Some(Value::Udint(mut count)) = self.plc.value("SYS.count") else { panic!("it counts") };
        for _ in 0..rounds {
            count += (10.0 * speed).round() as u32;
            self.plc.add("SYS.count", Value::Udint(count));
            self.turns(1);
        }
    }
}

#[test]
fn the_test_of_setup_writes_nothing_and_only_the_tick_allows_writing_to_that_one_address() {
    let mut rig = Rig::new(Theme::DARK);
    let before = head(&mut rig.s.h);
    assert!(!rig.s.h.state().is_plc_joined());
    // With no approved address Connect leads to Setup.
    rig.run(PlcLinkRun::Connect);
    assert!(rig.says("Set up the PLC link") && !rig.s.h.state().is_simulating());
    rig.close();
    rig.set_up();
    assert!(rig.says("The connection works") && rig.says("The program runs, 11 variables found") && rig.says("Nothing was written"));
    assert!(!rig.is_allowed());
    assert_eq!((rig.plc.looked_at().len(), rig.plc.connected_to(), rig.plc.written()), (1, Vec::new(), Vec::new()));
    rig.allow();
    assert!(rig.is_allowed());
    // Another port is another address.
    rig.id("ecad.simulation.plc.setup.port").click();
    rig.s.wait(1);
    rig.id("ecad.simulation.plc.setup.port").type_text("2");
    rig.s.wait(1);
    rig.s.keep(|view| assert_eq!(view.plc.port, "8512"));
    assert!(!rig.is_allowed());
    assert!(!rig.says("The connection works"));
    // A runtime of this computer can be picked.
    rig.s.h.get_by_label_contains("UmRT_Pump").click();
    rig.s.wait(1);
    rig.close();
    assert_eq!(head(&mut rig.s.h), before, "nothing of it is in the project");

    // What was allowed is there after the window was closed, and only then.
    rig.s.keep(|view| assert!(view.plc.approved().is_none()));
    assert!(rig.plc.connected_to().is_empty());
}

#[test]
fn setup_says_what_to_do_where_the_plc_does_not_answer() {
    let mut rig = Rig::new(Theme::DARK);
    rig.set_up();
    let address = format!("{NET_ID}:851").parse().unwrap();
    let cases = [
        (Trouble::NotInstalled { looked_for: "the entry".into() }, "TwinCAT 3 was not found on this computer."),
        (Trouble::NotStarted, "Start its system service"),
        (Trouble::NoRoute(address), "Start the runtime, and check its NetId."),
        (Trouble::GoneAway, "The PLC does not answer."),
    ];
    for (trouble, says) in cases {
        rig.plc.fail_connecting(Some(trouble));
        rig.press("Test connection");
        assert!(rig.says(says), "{says}");
    }
    rig.s.h.get_by_label("On another PLC or computer").click();
    rig.s.wait(1);
    rig.plc.fail_connecting(Some(Trouble::NoRoute(address)));
    rig.press("Test connection");
    assert!(rig.says("there is a route on both sides") && rig.says("Add a route in the PLC"));
    rig.plc.fail_connecting(None);
    for (state, says) in [(PlcState::Stopped, "Start it in TwinCAT."), (PlcState::NoProgram, "its licence has not run out")] {
        rig.plc.set_state(state);
        rig.press("Test connection");
        assert!(rig.says(says), "{says}");
    }
}

#[test]
fn a_program_with_no_way_to_a_plc_says_what_is_missing() {
    let mut s = Stage::new(Theme::DARK);
    s.enter();
    s.press_ribbon(SimulationRun::Plc(PlcLinkRun::Setup));
    s.wait(1);
    assert!(s.h.query_all_by_label_contains("The link needs ECADCraft on Windows and TwinCAT 3").next().is_some());
}

#[test]
fn names_are_matched_before_anything_runs_and_the_suggestions_are_one_step_to_undo() {
    let mut rig = Rig::new(Theme::DARK);
    rig.set_up();
    rig.press("Match the names…");
    assert!(rig.says("Names read from 10.0.0.7.1.1:851") && !rig.s.h.state().is_simulating());
    let (was, before) = (rig.variables(), head(&mut rig.s.h));
    assert!(rig.says("Suggested: GVL_IO.diPumpRuns"));
    rig.s.h.get_by_label_contains("Use the ").click();
    rig.s.wait(1);
    let now = rig.variables();
    for name in
        ["GVL_IO.diPumpRuns", "GVL_IO.diMotorBreakerOn", "GVL_IO.diAutoSelected", "GVL_IO.diSumpLevelHigh", "GVL_IO.doPumpOn", "GVL_IO.aiPressure"]
    {
        assert!(now.iter().any(|variable| variable == name), "{name} of {now:?}");
    }
    assert_eq!(head(&mut rig.s.h), before + 1, "one step");
    rig.s.run("u", json!({}));
    assert_eq!(rig.variables(), was);
    assert!(rig.plc.written().is_empty());

    // While the trial runs the drawing stays as it is, and the way to go on is there.
    rig.s.press_ribbon(SimulationRun::Run);
    rig.run(PlcLinkRun::UseNames);
    assert_eq!(rig.variables(), was);
    rig.press("Stop to change names");
    assert!(!rig.s.h.state().is_simulating() && rig.says("Names read from"));
}

#[test]
fn the_program_works_the_drawing_and_the_line_says_how_the_link_stands() {
    let mut rig = Rig::joined(Theme::DARK);
    assert_eq!(rig.plc.connected_to().len(), 1);
    rig.plc.add("GVL_IO.doPumpOn", Value::Bool(true));
    rig.turns(4);
    let (is_on, device, channel) = rig.output("Q0.0");
    assert!(is_on && rig.s.state("-K11").is_some());
    // The relay it works starts the pump, whose contact comes back.
    rig.turns(3);

    // A click on it is refused, and says why.
    let at = rig.dot(Thing::Output(device, channel));
    rig.s.click(at);
    rig.s.wait(1);
    assert!(rig.output("Q0.0").0);
    assert!(rig.says("The PLC works this output."));

    rig.plc.set_state(PlcState::Stopped);
    rig.turns(3);
    assert!(rig.says("PLC stopped: its outputs are off.") && !rig.output("Q0.0").0);
    rig.plc.set_state(PlcState::Running);
    rig.turns(3);
    assert!(rig.says("PLC connected") && rig.output("Q0.0").0);

    rig.plc.go_away_after(0);
    rig.turns(3);
    assert!(rig.says("PLC lost for") && rig.says("trying again") && rig.output("Q0.0").0, "it stays as it was");
    rig.plc.come_back();
    rig.turns(3);
    assert!(rig.says("PLC connected"));

    rig.run(PlcLinkRun::Disconnect);
    rig.until("Its inputs are 0 again.");
    assert!(rig.s.h.state().is_simulating() && !rig.output("Q0.0").0);
    for name in ["GVL_IO.diPumpRuns", "GVL_IO.diMotorBreakerOn"] {
        assert_eq!(rig.plc.value(name), Some(Value::Bool(false)), "{name}");
    }
    // It is the person's again.
    rig.act(Act::Output { device, channel, on: true });
    assert!(rig.output("Q0.0").0);
}

impl Rig {
    /// Where a channel is drawn on the page shown.
    fn dot(&mut self, thing: Thing) -> [f64; 2] {
        let project = self.s.h.state().project().unwrap().clone();
        let session = &mut self.s.h.state_mut().cad.session;
        let place = project.read(session, |p, _| p.trial_place(p.trial().unwrap(), thing, p.active_page())).unwrap();
        place.map(|(_, at)| [at.x, at.y]).unwrap()
    }

    /// Frames until this is said: the last round is beside the window.
    fn until(&mut self, words: &str) {
        for _ in 0..2000 {
            if self.says(words) {
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
            self.s.h.run_steps(1);
        }
        panic!("{words:?} is not said");
    }
}

#[test]
fn an_input_with_no_variable_is_in_check_once_and_every_forced_input_is_released_at_once() {
    let mut rig = Rig::new(Theme::DARK);
    rig.set_up();
    rig.allow();
    rig.plc.remove("GVL_IO.diAutoSelected");
    rig.run(PlcLinkRun::Connect);
    rig.close();
    rig.turns(3);
    let rows = rig.s.h.query_all_by_label_contains("The program does not get it").count();
    assert!(rows > 0, "an input the program does not get is said");
    rig.turns(3);
    assert_eq!(rig.s.h.query_all_by_label_contains("The program does not get it").count(), rows);

    let (_, device, channel) = rig.input("I0.0");
    rig.act(Act::Force { device, channel, value: Some(true) });
    assert!(rig.input("I0.0").0);
    rig.s.h.get_by_label("Release all").click();
    rig.s.wait(1);
    assert!(!rig.input("I0.0").0);
}

impl Rig {
    fn input(&mut self, name: &str) -> (bool, Part, u32) {
        let project = self.s.h.state().project().unwrap().clone();
        let session = &mut self.s.h.state_mut().cad.session;
        let of = |t: &Trial| {
            let run = t.run();
            let mut all = (0..run.circuit().devices.len()).map(Part).flat_map(|p| (0..16).map(move |n| (p, n)));
            let (part, n) = all.find(|(p, n)| t.name(Thing::Input(*p, *n)) == name && run.input(*p, *n).is_some()).unwrap();
            (run.input(part, n).unwrap(), part, n)
        };
        project.read(session, |p, _| of(p.trial().unwrap())).unwrap()
    }
}

#[test]
fn a_slow_plc_is_told_and_the_trial_goes_with_it_when_a_person_says_so() {
    let mut rig = Rig::joined(Theme::DARK);
    rig.cycles(60, 0.1);
    assert!(rig.says("The PLC runs at 10 % of real time."));
    let buttons = rig.s.h.query_all_by_role_and_label(Role::Button, "Match PLC speed").count();
    assert_eq!(buttons, 2, "in the ribbon and under the line");
    rig.run(PlcLinkRun::MatchSpeed);
    assert!(!rig.says("The PLC runs at 10 % of real time.") && rig.says("×0.1"));
    // A speed that is picked is the trial's own.
    rig.s.h.state_mut().set_simulation_speed(1.0);
    rig.cycles(2, 0.1);
    assert!(rig.says("The PLC runs at 10 % of real time."));
}

#[test]
fn a_trial_that_begins_anew_is_joined_again_and_one_that_is_stopped_is_not() {
    let mut rig = Rig::joined(Theme::DARK);
    rig.s.h.state_mut().simulate_with("230 V 1~ 50 Hz");
    for _ in 0..2000 {
        if rig.plc.connected_to().len() == 2 {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
        rig.s.h.run_steps(1);
    }
    assert_eq!(rig.plc.connected_to().len(), 2);
    assert!(rig.s.h.state().is_plc_joined());
    rig.s.press_ribbon(SimulationRun::Stop);
    assert!(!rig.s.h.state().is_plc_joined());
    rig.until("Its inputs are 0 again.");
    rig.s.press_ribbon(SimulationRun::Run);
    rig.s.wait(2);
    assert!(rig.s.h.state().is_simulating() && !rig.s.h.state().is_plc_joined());
}

#[test]
fn a_window_that_closes_waits_until_the_inputs_of_the_plc_are_0_and_says_so() {
    let mut rig = Rig::joined(Theme::DARK);
    let (_, device, channel) = rig.input("I0.0");
    rig.act(Act::Force { device, channel, value: Some(true) });
    rig.turns(3);
    assert_eq!(rig.plc.value("GVL_IO.diPumpRuns"), Some(Value::Bool(true)));
    rig.plc.hold();
    assert!(rig.s.h.state_mut().plc_holds_the_close());
    rig.s.h.run_steps(2);
    assert!(rig.says("Putting the PLC's inputs back to 0"));
    rig.plc.release();
    for _ in 0..2000 {
        if !rig.s.h.state_mut().plc_holds_the_close() {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(!rig.s.h.state_mut().plc_holds_the_close());
    assert_eq!(rig.plc.value("GVL_IO.diPumpRuns"), Some(Value::Bool(false)));
}

#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_pictures_of_the_plc_link() {
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    for (theme, word) in [(Theme::DARK, "dark"), (Theme::LIGHT, "light")] {
        let mut rig = Rig::new(theme);
        let take = |rig: &mut Rig, name: &str| {
            rig.s.aside();
            rig.s.wait(2);
            rig.s.take(&to, &format!("{name}-{word}"));
        };
        rig.run(PlcLinkRun::Setup);
        take(&mut rig, "1-setup-empty");
        rig.close();
        rig.set_up();
        rig.allow();
        take(&mut rig, "1-setup-here");
        rig.s.h.get_by_label("On another PLC or computer").click();
        rig.s.wait(1);
        take(&mut rig, "1-setup-elsewhere");
        rig.plc.fail_connecting(Some(Trouble::NoRoute(format!("{NET_ID}:851").parse().unwrap())));
        rig.press("Test connection");
        take(&mut rig, "1-setup-no-route");
        rig.plc.fail_connecting(None);
        rig.press("Test connection");
        rig.press("Match the names…");
        take(&mut rig, "2-names-suggested");
        rig.run(PlcLinkRun::UseNames);
        take(&mut rig, "2-names-taken");
        rig.s.tab(Tab::Live);
        rig.s.page("PLC digital");
        rig.run(PlcLinkRun::Connect);
        take(&mut rig, "3-live-connecting");
        rig.plc.add("GVL_IO.doPumpOn", Value::Bool(true));
        rig.plc.add("GVL_IO.aoSpeedSetpoint", Value::Int(16384));
        rig.cycles(60, 0.1);
        take(&mut rig, "3-live-slow");
        let (_, device, channel) = rig.output("Q0.0");
        let at = rig.dot(Thing::Output(device, channel));
        rig.s.near([at[0] - 60.0, at[1] - 60.0], [at[0] + 90.0, at[1] + 60.0]);
        let at = rig.s.screen(at);
        rig.s.hover(at);
        rig.s.wait(5);
        rig.s.take(&to, &format!("3-live-near-{word}"));
        rig.run(PlcLinkRun::MatchSpeed);
        rig.s.page("PLC analogue");
        rig.cycles(2, 0.1);
        take(&mut rig, "3-live-matched-analogue");
        rig.s.tab(Tab::Manage);
        take(&mut rig, "2-names-joined");
        rig.s.tab(Tab::Live);
        rig.plc.set_state(PlcState::Stopped);
        rig.turns(3);
        take(&mut rig, "4-line-stopped");
        rig.plc.set_state(PlcState::Running);
        rig.turns(3);
        rig.plc.go_away_after(0);
        rig.turns(3);
        take(&mut rig, "4-line-lost");
        rig.plc.come_back();
        rig.turns(3);
        rig.run(PlcLinkRun::Disconnect);
        rig.until("Its inputs are 0 again.");
        take(&mut rig, "4-line-ended");
    }
}
