//! The demo and a PLC in memory, worked by the window, as "Your own PLC program" in `docs/user/simulation.md` has it: connected, its names matched, live,
//! and what is said and what stays when it is not, when the PLC stops, is lost or is slow, and at the end.

use std::sync::Arc;
use std::time::Duration;

use ecad_app::commands::ribbon::{PlcLinkRun, SimulationRun};
use ecad_app::shell::Tab;
use ecad_app::simulation::plc_link::way::{PlcWay, Runtime, ThisComputer};
use ecad_engine::simulation::Trial;
use ecad_engine::simulation::plc::Join;
use ecad_engine::simulation::things::Kept;
use ecad_model::objects::plc::Signal;
use ecad_plc_link::address::{Address, Approved};
use ecad_plc_link::fake::{FakePlc, FakeTime};
use ecad_plc_link::plan::Timing;
use ecad_plc_link::plc::{CycleNames, PlcDriver, PlcState, Trouble};
use ecad_plc_link::session::NoThread;
use ecad_plc_link::value::Value;
use ecad_plc_link::watch::Watch;
use ecad_simulation::model::{Part, Thing};
use ecad_simulation::run::Act;
use ecad_widgets::Theme;
use eframe::egui::{PointerButton, Role};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use super::stage::Stage;
use crate::pages::project_panel::{doc, head, shots};

const NET_ID: &str = "10.0.0.7.1.1";
const NET_ID_FIELD: &str = "ecad.simulation.plc.setup.net_id";
const ALLOW: &str = "ecad.simulation.plc.setup.allow";
const CONNECT: &str = "ecad.simulation.plc.setup.connect";
const GO_LIVE: &str = "ecad.simulation.plc.setup.live";

/// A way to the PLC in memory, by the time of a test.
struct InMemory {
    plc: FakePlc,
    time: FakeTime,
    /// That of the connection, which rests by itself.
    looks: FakeTime,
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

    fn watch(&self, at: Address) -> Result<Watch, NoThread> {
        let each = Duration::from_millis(100);
        Watch::start(self.driver(), at, Timing { round: each, state: each, again: each }, Box::new(self.looks.clone()))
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
    looks: FakeTime,
}

impl Rig {
    /// The demo in Simulation, and a PLC with a program for its pump: two of its names are those of no channel's text.
    fn new(theme: Theme) -> Rig {
        let mut s = Stage::new(theme);
        let (time, looks) = (FakeTime::new(), FakeTime::new());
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
        s.h.state_mut().set_plc_way(Arc::new(InMemory { plc: plc.clone(), time: time.clone(), looks: looks.clone() }));
        s.page("PLC digital");
        s.enter();
        Rig { s, plc, time, looks }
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

    /// Setup with the address typed.
    fn address(&mut self) {
        self.run(PlcLinkRun::Setup);
        self.id(NET_ID_FIELD).click();
        self.s.wait(1);
        self.id(NET_ID_FIELD).type_text(NET_ID);
        self.s.wait(1);
    }

    /// Setup filled in as a person does, and connected.
    fn set_up(&mut self) {
        self.address();
        self.id(CONNECT).click();
        self.s.wait(1);
        assert!(self.looks.at_rest());
        self.s.wait(4);
    }

    fn allow(&mut self) {
        self.id(ALLOW).click();
        self.s.wait(1);
    }

    /// Set up as the guide has it, and live. Two channels of nine are not joined.
    fn live(theme: Theme) -> Rig {
        let mut rig = Rig::new(theme);
        rig.set_up();
        rig.allow();
        rig.id(GO_LIVE).click();
        rig.s.wait(1);
        rig.turns(3);
        assert!(rig.s.h.state().is_plc_live() && rig.says("7 of 9 channels"), "it works");
        rig
    }

    /// The same with the other two matched by hand.
    fn whole(theme: Theme) -> Rig {
        let mut rig = Rig::live(theme);
        rig.name("IW4", "GVL_IO.aiSpeedFeedback");
        rig.name("Q0.1", "GVL_IO.doAlarmLamp");
        rig.turns(3);
        rig
    }

    /// Rounds of the link, or of the connection while it is not live, with frames after each.
    fn turns(&mut self, count: usize) {
        for _ in 0..count {
            let time = if self.s.h.state().is_plc_live() { &self.time } else { &self.looks };
            assert!(time.step());
            self.s.wait(1);
        }
    }

    /// The slot and the channel of an address.
    fn channel(&mut self, name: &str) -> Kept {
        let project = self.s.h.state().project().unwrap().clone();
        let session = &mut self.s.h.state_mut().cad.session;
        let of = |p: &ecad_engine::project::Project| {
            let drawn = ecad_engine::simulation::drawn::Drawn::new(p.ledger.shared(), None, &[]);
            drawn.plc_channels().into_iter().find(|c| c.address.as_deref() == Some(name)).unwrap().id
        };
        project.read(session, |p, _| of(p)).unwrap()
    }

    /// Gives a channel a variable, as the table does when one is picked.
    fn name(&mut self, channel: &str, variable: &str) {
        let (Kept::Input { device, channel } | Kept::Output { device, channel }) = self.channel(channel) else { panic!("a channel") };
        self.s.run("plcchannel", json!({"slot": device.hex(), "index": channel, "plc_variable": variable}));
        self.s.wait(1);
    }

    /// Forces an input, or lets go of it.
    fn force(&mut self, name: &str, value: Option<bool>) {
        let (_, device, channel) = self.input(name);
        self.act(Act::Force { device, channel, value });
    }

    /// The switch in the row of a channel.
    fn switch(&mut self, channel: &str) {
        self.s.tab(Tab::Manage);
        if !self.says("PLC inputs") {
            self.s.h.get_by_label("PLC").click();
            self.s.wait(2);
        }
        let row = self.s.h.query_all_by(|n| n.role() == Role::Row && n.label().is_some_and(|l| l.contains(channel))).next().unwrap().rect();
        let toggles: Vec<_> = self.s.h.query_all_by_role(Role::CheckBox).collect();
        toggles.iter().find(|n| (n.rect().center().y - row.center().y).abs() < 6.0).unwrap_or_else(|| panic!("a switch for {channel}")).click();
        drop(toggles);
        self.s.wait(2);
    }

    /// Waits for what the thread of a paused link does by itself.
    fn settles(&mut self, name: &str, value: Value) {
        for _ in 0..2000 {
            if self.plc.value(name) == Some(value) {
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("{name} is {:?}", self.plc.value(name));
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
fn a_person_sets_up_connects_ticks_and_goes_live_and_the_program_works() {
    let mut rig = Rig::new(Theme::DARK);
    let (was, before) = (rig.variables(), head(&mut rig.s.h));
    rig.set_up();
    // Connected: the names, and no value either way. What is clearly alike is matched, before anything runs.
    assert!(rig.says("Connected") && rig.says("The program runs, 11 variables found") && rig.says("No value was read or written"));
    assert!(!rig.s.h.state().is_simulating() && !rig.s.h.state().is_plc_live());
    assert_eq!((rig.plc.read_count(), rig.plc.written(), rig.plc.connected_to()), (0, Vec::new(), Vec::new()));
    let now = rig.variables();
    for name in
        ["GVL_IO.diPumpRuns", "GVL_IO.diMotorBreakerOn", "GVL_IO.diAutoSelected", "GVL_IO.diSumpLevelHigh", "GVL_IO.doPumpOn", "GVL_IO.aiPressure"]
    {
        assert!(now.iter().any(|variable| variable == name), "{name} of {now:?}");
    }
    assert_eq!(head(&mut rig.s.h), before + 1, "one step");

    rig.allow();
    rig.id(GO_LIVE).click();
    rig.s.wait(1);
    rig.plc.add("GVL_IO.doPumpOn", Value::Bool(true));
    rig.turns(6);
    assert!(rig.s.h.state().is_simulating() && rig.s.h.state().is_plc_live());
    assert!(rig.output("Q0.0").0);
    assert_eq!(rig.plc.value("GVL_IO.diMotorBreakerOn"), Some(Value::Bool(true)));
    // Two have no variable that is clearly theirs, and that is said, with what to do.
    assert!(rig.says("7 of 9 channels") && rig.says("Not joined: ") && rig.says("IW4") && rig.says("Q0.1"));
    assert!(rig.says("7 names matched to the program"));
    rig.press("Match names");
    assert!(rig.says("PLC inputs") && rig.says("7 of 9 matched"));

    // While it is live a name can be given, and all of them taken back at once.
    rig.press("Undo");
    assert_eq!(rig.variables(), was);
    rig.turns(3);
    assert!(rig.says("nothing is joined") && !rig.output("Q0.0").0 && rig.s.h.state().is_simulating());
    assert_eq!(rig.plc.value("GVL_IO.diMotorBreakerOn"), Some(Value::Bool(false)));
    assert!(!rig.says("7 names matched"));
    rig.s.h.get_by_label_contains("Use the 7").click();
    rig.s.wait(1);
    rig.turns(4);
    assert!(rig.says("7 of 9 channels") && rig.output("Q0.0").0);
}

#[test]
fn only_the_tick_allows_writing_to_that_one_address_and_live_waits_for_it() {
    let mut rig = Rig::new(Theme::DARK);
    let before = head(&mut rig.s.h);
    // Neither does anything without an address, and Connect leads to Setup.
    rig.run(PlcLinkRun::Live);
    assert!(!rig.says("Set up the PLC link") && !rig.s.h.state().is_simulating());
    rig.run(PlcLinkRun::Connect);
    assert!(rig.says("Set up the PLC link") && !rig.s.h.state().is_plc_connected());
    rig.close();
    rig.set_up();
    assert!(!rig.is_allowed());
    rig.id(GO_LIVE).click();
    rig.s.wait(1);
    assert!(!rig.s.h.state().is_plc_live() && !rig.s.h.state().is_simulating());
    rig.close();
    assert!(rig.says("PLC connected, not live") && rig.says("11 names, 7 of 9 matched"));

    // Live leads to the tick, and goes on from there.
    rig.run(PlcLinkRun::Live);
    assert!(rig.says("Tick this to go live."));
    assert!(rig.plc.connected_to().is_empty());
    rig.allow();
    rig.turns(3);
    assert!(rig.s.h.state().is_plc_live() && rig.plc.connected_to().len() == 1 && !rig.says("Set up the PLC link"));

    // Taking it off ends all of it.
    rig.run(PlcLinkRun::Setup);
    rig.allow();
    assert!(!rig.s.h.state().is_plc_connected() && !rig.is_allowed());
    rig.close();
    rig.until("Its inputs are 0 again.");
    // Another port is another address.
    rig.run(PlcLinkRun::Setup);
    rig.allow();
    rig.id("ecad.simulation.plc.setup.port").click();
    rig.s.wait(1);
    rig.id("ecad.simulation.plc.setup.port").type_text("2");
    rig.s.wait(1);
    rig.s.keep(|view| assert_eq!((view.plc.port.as_str(), view.plc.approved().is_none()), ("8512", true)));
    // A runtime of this computer can be picked.
    rig.s.h.get_by_label_contains("UmRT_Pump").click();
    rig.s.wait(1);
    rig.close();
    rig.s.keep(|view| assert!(view.plc.approved().is_none()));
    assert_eq!(head(&mut rig.s.h), before + 1, "only the names are in the project");
}

#[test]
fn setup_says_what_to_do_where_the_plc_does_not_answer() {
    let mut rig = Rig::new(Theme::DARK);
    rig.address();
    let address = format!("{NET_ID}:851").parse().unwrap();
    let cases = [
        (Trouble::NotInstalled { looked_for: "the entry".into() }, "TwinCAT 3 was not found on this computer."),
        (Trouble::NotStarted, "Start its system service"),
        (Trouble::NoRoute(address), "Start the runtime, and check its NetId."),
        (Trouble::GoneAway, "The PLC does not answer."),
    ];
    for (trouble, says) in cases {
        rig.plc.fail_connecting(Some(trouble));
        rig.connect_anew();
        assert!(rig.says(says), "{says}");
    }
    rig.s.h.get_by_label("On another PLC or computer").click();
    rig.s.wait(1);
    rig.plc.fail_connecting(Some(Trouble::NoRoute(address)));
    rig.connect_anew();
    assert!(rig.says("there is a route on both sides") && rig.says("Add a route in the PLC"));
    rig.plc.fail_connecting(None);
    for (state, says) in [(PlcState::Stopped, "Start it in TwinCAT."), (PlcState::NoProgram, "its licence has not run out")] {
        rig.plc.set_state(state);
        rig.connect_anew();
        assert!(rig.says(says), "{says}");
    }
    // It goes on by itself.
    rig.plc.set_state(PlcState::Running);
    rig.turns(1);
    assert!(rig.says("The program runs, 11 variables found"));
}

impl Rig {
    fn connect_anew(&mut self) {
        if self.s.h.state().is_plc_connected() {
            self.id("ecad.simulation.plc.setup.disconnect").click();
            self.s.wait(1);
        }
        self.id(CONNECT).click();
        self.s.wait(1);
        for _ in 0..200 {
            std::thread::sleep(Duration::from_millis(1));
            self.s.h.run_steps(1);
            if !self.says("Asking the PLC") {
                return;
            }
        }
        panic!("no answer");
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
fn a_name_and_a_switch_are_changed_while_it_is_live() {
    let mut rig = Rig::whole(Theme::DARK);
    rig.plc.add("GVL_IO.doPumpOn", Value::Bool(true));
    rig.force("I0.0", Some(true));
    rig.turns(6);
    assert!(rig.says("LIVE") && rig.says("9 of 9 channels") && !rig.says("Not joined"));
    assert!(rig.output("Q0.0").0 && rig.plc.value("GVL_IO.diPumpRuns") == Some(Value::Bool(true)));

    // Another variable: the one before is 0 again, and nothing else is disturbed.
    rig.plc.add("GVL_IO.diSpare", Value::Bool(false));
    rig.name("I0.0", "GVL_IO.diSpare");
    rig.turns(5);
    assert_eq!([rig.plc.value("GVL_IO.diPumpRuns"), rig.plc.value("GVL_IO.diSpare")], [Some(Value::Bool(false)), Some(Value::Bool(true))]);
    assert!(rig.output("Q0.0").0 && rig.s.h.state().is_simulating() && rig.plc.connected_to().len() == 1);

    // Off: 0 in the PLC and left alone; an output is off and the person's.
    let before = head(&mut rig.s.h);
    rig.switch("I0.1");
    rig.switch("Q0.0");
    rig.turns(3);
    assert!(rig.says("7 of 7 channels") && !rig.output("Q0.0").0);
    assert_eq!(rig.plc.value("GVL_IO.diMotorBreakerOn"), Some(Value::Bool(false)));
    let (_, device, channel) = rig.output("Q0.0");
    rig.act(Act::Output { device, channel, on: true });
    rig.turns(2);
    assert!(rig.output("Q0.0").0);
    assert_eq!(head(&mut rig.s.h), before, "a switch is no part of the project");
    rig.s.keep(|view| assert_eq!(view.plc.off.len(), 2));
    rig.switch("I0.1");
    rig.turns(3);
    assert_eq!(rig.plc.value("GVL_IO.diMotorBreakerOn"), Some(Value::Bool(true)));
    rig.press("All channels off");
    rig.turns(3);
    assert!(rig.says("nothing is joined"));
    assert!(["diSpare", "diMotorBreakerOn", "diAutoSelected"].iter().all(|n| rig.plc.value(&format!("GVL_IO.{n}")) == Some(Value::Bool(false))));
    rig.press("All channels on");
    rig.turns(3);
    assert!(rig.says("9 of 9 channels"));
}

#[test]
fn live_off_keeps_the_last_values_and_disconnecting_puts_them_back() {
    let mut rig = Rig::whole(Theme::DARK);
    rig.plc.add("GVL_IO.doPumpOn", Value::Bool(true));
    rig.force("I0.0", Some(true));
    rig.turns(6);
    rig.run(PlcLinkRun::Live);
    assert!(rig.s.h.state().is_simulating() && rig.s.h.state().is_plc_connected() && !rig.s.h.state().is_plc_live());
    assert!(rig.says("PLC connected, not live") && rig.says("The last values stay."));
    let _ = rig.time.let_go();
    rig.plc.add("GVL_IO.doPumpOn", Value::Bool(false));
    rig.s.wait(3);
    assert!(rig.output("Q0.0").0);
    assert_eq!(rig.plc.value("GVL_IO.diPumpRuns"), Some(Value::Bool(true)));
    // One that is switched off meanwhile is at 0 on both sides.
    rig.switch("I0.1");
    rig.settles("GVL_IO.diMotorBreakerOn", Value::Bool(false));
    rig.switch("I0.1");

    // Live again: what is so now goes over.
    rig.force("I0.0", None);
    rig.run(PlcLinkRun::Live);
    rig.turns(6);
    assert!(!rig.output("Q0.0").0 && rig.says("9 of 9 channels"));
    assert_eq!([rig.plc.value("GVL_IO.diPumpRuns"), rig.plc.value("GVL_IO.diMotorBreakerOn")], [Some(Value::Bool(false)), Some(Value::Bool(true))]);

    // The end of the trial is the end of live too.
    rig.s.press_ribbon(SimulationRun::Stop);
    assert!(!rig.s.h.state().is_plc_live() && rig.s.h.state().is_plc_connected());
    assert_eq!(rig.plc.value("GVL_IO.diMotorBreakerOn"), Some(Value::Bool(true)));
    rig.run(PlcLinkRun::Disconnect);
    rig.settles("GVL_IO.diMotorBreakerOn", Value::Bool(false));
    rig.s.tab(Tab::Live);
    rig.until("Its inputs are 0 again.");
}

#[test]
fn a_connection_notices_another_program_and_that_the_plc_is_gone() {
    let mut rig = Rig::new(Theme::DARK);
    rig.set_up();
    rig.close();
    assert!(rig.says("7 of 9 matched"));
    rig.plc.remove("GVL_IO.diPumpRuns");
    rig.turns(1);
    rig.s.wait(2);
    assert!(rig.says("10 names, 6 of 9 matched"));
    rig.plc.go_away_after(0);
    rig.turns(2);
    assert!(rig.says("PLC lost for"));
    rig.run(PlcLinkRun::Live);
    assert!(!rig.s.h.state().is_simulating(), "nothing goes live with a PLC that is not there");
    rig.plc.come_back();
    rig.turns(2);
    assert!(rig.says("PLC connected, not live"));
    assert_eq!((rig.plc.read_count(), rig.plc.written().len()), (0, 0));
    // It is that of this project.
    rig.s.h.state_mut().close_project();
    rig.s.h.run_steps(2);
    assert!(!rig.s.h.state().is_plc_connected());
}

#[test]
fn the_program_works_the_drawing_and_the_line_says_how_the_link_stands() {
    let mut rig = Rig::whole(Theme::DARK);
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
    assert!(rig.says("9 of 9 channels") && rig.output("Q0.0").0);

    rig.s.press_ribbon(SimulationRun::Pause);
    rig.s.wait(1);
    assert!(rig.says("PLC paused: nothing goes over") && !rig.says("9 of 9 channels"));
    rig.s.press_ribbon(SimulationRun::Run);
    rig.s.wait(1);

    rig.plc.go_away_after(0);
    rig.turns(3);
    assert!(rig.says("PLC lost for") && rig.says("trying again") && rig.output("Q0.0").0, "it stays as it was");
    rig.plc.come_back();
    rig.turns(3);
    assert!(rig.says("9 of 9 channels"));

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
    rig.turns(1);
    rig.id(GO_LIVE).click();
    rig.s.wait(1);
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
    let mut rig = Rig::whole(Theme::DARK);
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
fn a_trial_that_begins_anew_goes_on_live_and_one_that_is_stopped_does_not() {
    let mut rig = Rig::whole(Theme::DARK);
    rig.s.h.state_mut().simulate_with("230 V 1~ 50 Hz");
    rig.turns(3);
    assert!(rig.s.h.state().is_plc_live() && rig.says("9 of 9 channels"));
    assert_eq!(rig.plc.connected_to().len(), 1);
    rig.s.press_ribbon(SimulationRun::Stop);
    assert!(!rig.s.h.state().is_plc_live() && rig.s.h.state().is_plc_connected());
    rig.s.press_ribbon(SimulationRun::Run);
    rig.s.wait(2);
    assert!(rig.s.h.state().is_simulating() && !rig.s.h.state().is_plc_live());
}

#[test]
fn a_window_that_closes_waits_until_the_inputs_of_the_plc_are_0_and_says_so() {
    let mut rig = Rig::whole(Theme::DARK);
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
        take(&mut rig, "1-setup-connected");
        rig.allow();
        take(&mut rig, "1-setup-ready");
        rig.s.h.get_by_label("On another PLC or computer").click();
        rig.s.wait(1);
        take(&mut rig, "1-setup-elsewhere");
        rig.s.h.get_by_label("On this computer").click();
        rig.s.wait(1);
        rig.close();
        take(&mut rig, "2-line-connected");
        rig.s.tab(Tab::Manage);
        rig.s.h.get_by_label("PLC").click();
        take(&mut rig, "3-names-connected");
        rig.s.tab(Tab::Live);
        rig.s.page("PLC digital");
        rig.run(PlcLinkRun::Live);
        rig.turns(3);
        take(&mut rig, "4-live-partly");
        rig.press("Match names");
        rig.switch("I0.3");
        rig.turns(3);
        take(&mut rig, "5-names-live-partly-one-off");
        rig.switch("I0.3");
        rig.press("All channels off");
        rig.turns(3);
        rig.s.tab(Tab::Live);
        take(&mut rig, "4-live-nothing-joined");
        rig.s.tab(Tab::Manage);
        rig.press("All channels on");
        rig.name("IW4", "GVL_IO.aiSpeedFeedback");
        rig.name("Q0.1", "GVL_IO.doAlarmLamp");
        rig.s.tab(Tab::Live);
        rig.turns(3);
        take(&mut rig, "4-live-whole");
        rig.plc.add("GVL_IO.doPumpOn", Value::Bool(true));
        rig.plc.add("GVL_IO.aoSpeedSetpoint", Value::Int(16384));
        rig.cycles(60, 0.1);
        take(&mut rig, "6-live-slow");
        let (_, device, channel) = rig.output("Q0.0");
        let at = rig.dot(Thing::Output(device, channel));
        rig.s.near([at[0] - 60.0, at[1] - 60.0], [at[0] + 90.0, at[1] + 60.0]);
        let at = rig.s.screen(at);
        rig.s.hover(at);
        rig.s.wait(5);
        rig.s.take(&to, &format!("6-live-near-{word}"));
        rig.run(PlcLinkRun::MatchSpeed);
        rig.s.page("PLC analogue");
        rig.cycles(2, 0.1);
        take(&mut rig, "6-live-matched-analogue");
        rig.s.tab(Tab::Manage);
        take(&mut rig, "5-names-live-whole");
        rig.s.tab(Tab::Live);
        rig.s.press_ribbon(SimulationRun::Pause);
        rig.s.wait(1);
        take(&mut rig, "7-line-paused");
        rig.s.press_ribbon(SimulationRun::Run);
        rig.s.wait(1);
        rig.plc.set_state(PlcState::Stopped);
        rig.turns(3);
        take(&mut rig, "7-line-stopped");
        rig.plc.set_state(PlcState::Running);
        rig.turns(3);
        rig.plc.go_away_after(0);
        rig.turns(3);
        take(&mut rig, "7-line-lost");
        rig.plc.come_back();
        rig.turns(3);
        rig.run(PlcLinkRun::Live);
        take(&mut rig, "8-line-live-off");
        rig.s.tab(Tab::Manage);
        take(&mut rig, "8-names-live-off");
        rig.s.tab(Tab::Live);
        rig.run(PlcLinkRun::Disconnect);
        rig.until("Its inputs are 0 again.");
        take(&mut rig, "8-line-disconnected");
    }
}

/// "The demo" of the guide: the selector stands at Hand and is turned to Auto, as the drawing calls them.
#[test]
fn pointing_at_a_selector_says_its_position_and_what_a_click_does() {
    let mut s = Stage::new(Theme::DARK);
    s.page("Control");
    s.enter();
    s.run_fed();
    let at = s.screen([125.0, 215.0]);
    s.hover(at);
    s.wait(8);
    assert!(s.h.query_by_label("At Hand").is_some() && s.h.query_by_label("Click: turn to Auto").is_some());
    for pressed in [true, false] {
        s.button(at, PointerButton::Primary, pressed);
    }
    s.wait(8);
    assert!(s.h.query_by_label("At Auto").is_some() && s.h.query_by_label("Click: turn to Hand").is_some());
}
