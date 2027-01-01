//! The demo and a PLC in memory, worked by the window, as "Your own PLC program" in `docs/user/simulation.md` has it: connected, its names matched, live,
//! and what is said and what stays when it is not, when the PLC stops, is lost or is slow, and at the end.

use std::sync::Arc;
use std::time::Duration;

use ecad_app::commands::ribbon::{PlcLinkRun, SimulationRun};
use ecad_app::plc_link::way::{PlcWay, Runtime, ThisComputer};
use ecad_app::shell::Tab;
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
use eframe::egui::{self, PointerButton, Role};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use super::stage::{OnControl, START, STOP, Stage};
use crate::common::{ById, doc, head, shots};

const NET_ID: &str = "10.0.0.7.1.1";
const NET_ID_FIELD: &str = "ecad.simulation.plc.setup.net_id";
const ALLOW: &str = "ecad.simulation.plc.setup.allow";
const CONNECT: &str = "ecad.simulation.plc.setup.connect";
const GO_LIVE: &str = "ecad.simulation.plc.setup.live";

/// A way to the PLC in memory, by the time of a test.
struct InMemory {
    pub(super) plc: FakePlc,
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

pub(super) struct Rig {
    pub(super) s: Stage,
    pub(super) plc: FakePlc,
    time: FakeTime,
    looks: FakeTime,
}

impl Rig {
    /// The demo in Simulation, and a PLC with a program for its pump: two of its names are those of no channel's text.
    pub(super) fn new(theme: Theme) -> Rig {
        let mut s = Stage::new(theme);
        let (time, looks) = (FakeTime::new(), FakeTime::new());
        let plc = FakePlc::new(&time);
        for name in
            ["diPumpRuns", "diMotorBreakerOn", "diAutoSelected", "diSumpLevelHigh", "diStartPressed", "diStopNotPressed", "doPumpOn", "doAlarmLamp"]
        {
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

    pub(super) fn run(&mut self, run: PlcLinkRun) {
        self.s.press_ribbon(SimulationRun::Plc(run));
        self.s.wait(1);
    }

    pub(super) fn press(&mut self, label: &str) {
        self.s.h.get_by_role_and_label(Role::Button, label).click();
        self.s.wait(1);
    }

    pub(super) fn close(&mut self) {
        self.id("ecad.simulation.plc.setup.close").click();
        self.s.wait(1);
    }

    /// Whether the window shows these words. What a screen reader was told last does not count.
    pub(super) fn says(&self, words: &str) -> bool {
        self.s.h.query_all_by_label_contains(words).any(|n| n.accesskit_node().live() == eframe::egui::accesskit::Live::Off)
    }

    #[track_caller]
    pub(super) fn id(&self, id: &str) -> egui_kittest::Node<'_> {
        self.s.h.get_by_id(id)
    }

    pub(super) fn is_allowed(&self) -> bool {
        self.id(ALLOW).accesskit_node().toggled() == Some(eframe::egui::accesskit::Toggled::True)
    }

    /// Setup with the address typed.
    pub(super) fn address(&mut self) {
        self.run(PlcLinkRun::Setup);
        self.type_address();
    }

    /// The address typed in Setup, which is open.
    pub(super) fn type_address(&mut self) {
        self.id(NET_ID_FIELD).click();
        self.s.wait(1);
        self.id(NET_ID_FIELD).type_text(NET_ID);
        self.s.wait(1);
    }

    /// Setup filled in as a person does, and connected.
    pub(super) fn set_up(&mut self) {
        self.address();
        self.id(CONNECT).click();
        self.s.wait(1);
        assert!(self.looks.at_rest());
        self.s.wait(4);
    }

    pub(super) fn allow(&mut self) {
        self.id(ALLOW).click();
        self.s.wait(1);
    }

    /// Set up as the guide has it, and live. Two channels of eleven are not joined.
    pub(super) fn live(theme: Theme) -> Rig {
        let mut rig = Rig::new(theme);
        rig.set_up();
        rig.allow();
        rig.id(GO_LIVE).click();
        rig.s.wait(1);
        rig.turns(3);
        assert!(rig.s.h.state().is_plc_live() && rig.says("9 of 11 channels"), "it works");
        rig
    }

    /// The same with the other two matched by hand.
    pub(super) fn whole(theme: Theme) -> Rig {
        let mut rig = Rig::new(theme);
        rig.set_up();
        rig.allow();
        rig.name("IW4", "GVL_IO.aiSpeedFeedback");
        rig.name("Q0.1", "GVL_IO.doAlarmLamp");
        rig.id(GO_LIVE).click();
        rig.s.wait(1);
        rig.turns(3);
        rig
    }

    /// Rounds of the link, or of the connection while it is not live, with frames after each.
    pub(super) fn turns(&mut self, count: usize) {
        for _ in 0..count {
            let time = if self.s.h.state().is_plc_live() { &self.time } else { &self.looks };
            assert!(time.step());
            self.s.wait(1);
        }
    }

    /// The slot and the channel of an address.
    pub(super) fn channel(&mut self, name: &str) -> Kept {
        let project = self.s.h.state().project().unwrap().clone();
        let session = &mut self.s.h.state_mut().cad.session;
        let of = |p: &ecad_engine::project::Project| {
            let drawn = ecad_engine::simulation::drawn::Drawn::new(p.ledger.shared(), None, &[]);
            drawn.plc_channels().into_iter().find(|c| c.address.as_deref() == Some(name)).unwrap().id
        };
        project.read(session, |p, _| of(p)).unwrap()
    }

    /// Gives a channel a variable, as the table does when one is picked.
    pub(super) fn name(&mut self, channel: &str, variable: &str) {
        let (Kept::Input { device, channel } | Kept::Output { device, channel }) = self.channel(channel) else { panic!("a channel") };
        self.s.run("plcchannel", json!({"slot": device.hex(), "index": channel, "plc_variable": variable}));
        self.s.wait(1);
    }

    /// Forces an input, or lets go of it.
    pub(super) fn force(&mut self, name: &str, value: Option<bool>) {
        let (_, device, channel) = self.input(name);
        self.act(Act::Force { device, channel, value });
    }

    /// Manage ▸ PLC.
    pub(super) fn names_page(&mut self) {
        self.s.tab(Tab::Manage);
        if !self.says("PLC inputs") {
            self.s.h.get_by_label("PLC").click();
            self.s.wait(2);
        }
    }

    pub(super) fn row_of(&self, channel: &str) -> egui_kittest::Node<'_> {
        let is_it = |n: &egui_kittest::Node<'_>| n.accesskit_node().label().is_some_and(|l| l.split(", ").any(|part| part == channel));
        self.s.h.query_all_by_role(Role::Row).find(is_it).unwrap_or_else(|| panic!("no row {channel}"))
    }

    pub(super) fn row(&self, channel: &str) -> egui::Rect {
        self.row_of(channel).rect()
    }

    pub(super) fn row_says(&self, channel: &str) -> String {
        self.row_of(channel).accesskit_node().label().unwrap()
    }

    /// The middle of the field for the variable of a channel.
    pub(super) fn field(&self, channel: &str) -> egui::Pos2 {
        let heading = self.s.h.get_by_label("Variable in the PLC").rect();
        egui::pos2(heading.center().x, self.row(channel).center().y)
    }

    /// A click of the mouse, and the frames until the next can come.
    /// Types `variable` in the field of `channel`.
    pub(super) fn name_by_field(&mut self, channel: &str, variable: &str) {
        let at = self.field(channel);
        self.click_at(at);
        self.s.wait(2);
        self.s.h.event(egui::Event::Text(variable.into()));
        self.s.wait(1);
        self.s.h.key_press(egui::Key::Enter);
        self.s.wait(8);
    }

    pub(super) fn click_at(&mut self, at: egui::Pos2) {
        self.s.hover(at);
        self.s.button(at, PointerButton::Primary, true);
        self.s.button(at, PointerButton::Primary, false);
    }

    /// What the open list offers, from the top. Empty: none is open.
    pub(super) fn list(&self) -> Vec<String> {
        self.s.h.query_all_by_role(Role::ListBoxOption).filter_map(|n| n.accesskit_node().label()).collect()
    }

    /// Clicks what the open list offers.
    pub(super) fn pick(&mut self, what: &str) {
        let at = self.s.h.query_all_by_role(Role::ListBoxOption).find(|n| n.accesskit_node().label().is_some_and(|l| l.starts_with(what)));
        let at = at.unwrap_or_else(|| panic!("no {what}")).rect().center();
        self.click_at(at);
        self.s.wait(5);
    }

    /// The switch in the row of a channel.
    pub(super) fn switch(&mut self, channel: &str) {
        self.names_page();
        let row = self.row(channel);
        let toggles: Vec<_> = self.s.h.query_all_by_role(Role::CheckBox).collect();
        toggles.iter().find(|n| (n.rect().center().y - row.center().y).abs() < 6.0).unwrap_or_else(|| panic!("a switch for {channel}")).click();
        drop(toggles);
        self.s.wait(2);
    }

    /// Waits for what the thread of a paused link does by itself.
    pub(super) fn settles(&mut self, name: &str, value: Value) {
        for _ in 0..2000 {
            if self.plc.value(name) == Some(value) {
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("{name} is {:?}", self.plc.value(name));
    }

    /// Whether the output with that text is on in the drawing, and what it is there.
    pub(super) fn output(&mut self, name: &str) -> (bool, Part, u32) {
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

    pub(super) fn act(&mut self, act: Act) {
        let project = self.s.h.state().project().unwrap().clone();
        let session = &mut self.s.h.state_mut().cad.session;
        project.configure(session, |p| p.trial_mut().unwrap().act(act)).unwrap().unwrap();
        self.s.wait(1);
    }

    /// The variables that the channels of the drawing have.
    pub(super) fn variables(&mut self) -> Vec<String> {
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
    pub(super) fn cycles(&mut self, rounds: u32, speed: f64) {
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
    assert!(rig.says("Connected") && rig.says("The program runs, 13 variables found") && rig.says("No value was read or written"));
    assert!(!rig.s.h.state().is_simulating() && !rig.s.h.state().is_plc_live());
    assert_eq!((rig.plc.read_count(), rig.plc.written(), rig.plc.connected_to()), (0, Vec::new(), Vec::new()));
    let now = rig.variables();
    for name in
        ["GVL_IO.diPumpRuns", "GVL_IO.diMotorBreakerOn", "GVL_IO.diAutoSelected", "GVL_IO.diSumpLevelHigh", "GVL_IO.doPumpOn", "GVL_IO.aiPressure"]
            .into_iter()
            .chain(["GVL_IO.diStartPressed", "GVL_IO.diStopNotPressed"])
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
    assert!(rig.says("9 of 11 channels") && rig.says("2 channels have no variable") && rig.says("IW4") && rig.says("Q0.1"));
    assert!(rig.says("9 names matched to the program"));
    assert!(rig.says("Turn PLC live off to match them.") && rig.s.h.query_by_role_and_label(Role::Button, "Match names").is_none());
    rig.names_page();
    assert!(rig.says("9 of 11 matched") && rig.s.h.query_by_role_and_label(Role::Button, "Undo").is_none());

    // With live off all of them can be taken back at once, and what was joined to them is 0 again. The circuit goes on.
    rig.run(PlcLinkRun::Live);
    let _ = rig.time.let_go();
    rig.press("Undo");
    assert_eq!(rig.variables(), was);
    rig.settles("GVL_IO.diMotorBreakerOn", Value::Bool(false));
    assert!(rig.s.h.state().is_simulating() && !rig.says("9 names matched"));
    rig.run(PlcLinkRun::Live);
    rig.turns(3);
    assert!(rig.says("Nothing goes to the program") && rig.says("Turn PLC live off to match them."));
    assert!(rig.s.h.query_by_label_contains("Use the 9").is_none());
    rig.run(PlcLinkRun::Live);
    rig.s.h.get_by_label_contains("Use the 9").click();
    rig.s.wait(1);
    rig.run(PlcLinkRun::Live);
    rig.turns(4);
    assert!(rig.says("9 of 11 channels") && rig.output("Q0.0").0);
}

/// "Its PLC": each button has a second contact, which tells the program.
#[test]
fn the_buttons_of_the_demo_reach_the_program() {
    let mut rig = Rig::live(Theme::DARK);
    let inputs = |rig: &Rig| ["diStartPressed", "diStopNotPressed"].map(|name| rig.plc.value(&format!("GVL_IO.{name}")));
    let bools = |values: [bool; 2]| values.map(|on| Some(Value::Bool(on)));
    assert_eq!(inputs(&rig), bools([false, true]), "nothing pressed");
    rig.s.page("Control");
    for (button, held) in [(START, [true, true]), (STOP, [false, false])] {
        let at = rig.s.screen(button);
        rig.s.button(at, PointerButton::Primary, true);
        rig.s.wait(2);
        rig.turns(3);
        assert_eq!(inputs(&rig), bools(held));
        rig.s.button(at, PointerButton::Primary, false);
        rig.s.wait(2);
        rig.turns(3);
        assert_eq!(inputs(&rig), bools([false, true]), "let go");
    }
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
    assert!(rig.says("Not live, so no values go over") && rig.says("13 names \u{b7} 9 of 11 matched"));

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
    rig.until("Its inputs are 0 again");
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
    let address: Address = format!("{NET_ID}:851").parse().unwrap();
    let cases = [
        (Trouble::NotInstalled { looked_for: "the entry".into() }, "TwinCAT 3 was not found on this computer."),
        (Trouble::NotStarted, "Start its system service"),
        (Trouble::NoRoute(address.clone()), "Start the runtime, and check its NetId."),
        (Trouble::GoneAway, "The PLC does not answer."),
    ];
    for (trouble, says) in cases {
        rig.plc.fail_connecting(Some(trouble));
        rig.connect_anew();
        assert!(rig.says(says), "{says}");
    }
    rig.s.h.get_by_label("On another PLC or computer").click();
    rig.s.wait(1);
    rig.plc.fail_connecting(Some(Trouble::NoRoute(address.clone())));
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
    assert!(rig.says("The program runs, 13 variables found"));
}

impl Rig {
    pub(super) fn connect_anew(&mut self) {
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
fn a_channel_is_switched_while_it_is_live_and_its_name_stays() {
    let mut rig = Rig::whole(Theme::DARK);
    rig.plc.add("GVL_IO.doPumpOn", Value::Bool(true));
    rig.force("I0.0", Some(true));
    rig.turns(6);
    assert!(rig.says("LIVE") && rig.says("All 11 channels") && !rig.says("no variable"));
    assert!(rig.output("Q0.0").0 && rig.plc.value("GVL_IO.diPumpRuns") == Some(Value::Bool(true)));

    // Its field is plain text, and neither a command nor an undo gets past that.
    rig.names_page();
    let (at, was) = (rig.field("I0.0"), rig.variables());
    rig.click_at(at);
    rig.s.wait(8);
    assert!(rig.list().is_empty() && rig.says("Turn PLC live off to change names") && !rig.says("Turn PLC live off to match them."));
    assert!(rig.s.h.query_by_role_and_label(Role::Button, "\u{25be}").is_none());
    let (Kept::Input { device, channel } | Kept::Output { device, channel }) = rig.channel("I0.0") else { panic!("a channel") };
    for (command, params) in [("plcchannel", json!({"slot": device.hex(), "index": channel, "plc_variable": "GVL_IO.diSpare"})), ("u", json!({}))] {
        let refused = rig.s.h.state_mut().cad.run(command, params).unwrap_err().to_string();
        assert!(refused.contains("Turn PLC live off to change names"), "{command}: {refused}");
    }
    assert_eq!(rig.variables(), was);

    // Off: 0 in the PLC and left alone; an output is off and the person's.
    let before = head(&mut rig.s.h);
    rig.switch("I0.1");
    rig.switch("Q0.0");
    rig.turns(3);
    assert!(rig.says("All 9 channels") && !rig.output("Q0.0").0);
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
    assert!(rig.says("Nothing goes to the program"));
    assert!(["diPumpRuns", "diMotorBreakerOn", "diAutoSelected"].iter().all(|n| rig.plc.value(&format!("GVL_IO.{n}")) == Some(Value::Bool(false))));
    rig.press("All channels on");
    rig.turns(3);
    assert!(rig.says("All 11 channels"));
}

#[test]
fn live_off_keeps_the_last_values_and_disconnecting_puts_them_back() {
    let mut rig = Rig::whole(Theme::DARK);
    rig.plc.add("GVL_IO.doPumpOn", Value::Bool(true));
    rig.force("I0.0", Some(true));
    rig.turns(6);
    rig.run(PlcLinkRun::Live);
    assert!(rig.s.h.state().is_simulating() && rig.s.h.state().is_plc_connected() && !rig.s.h.state().is_plc_live());
    assert!(rig.says("Not live, so no values go over") && rig.says("The last values stay"));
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
    assert!(!rig.output("Q0.0").0 && rig.says("All 11 channels"));
    assert_eq!([rig.plc.value("GVL_IO.diPumpRuns"), rig.plc.value("GVL_IO.diMotorBreakerOn")], [Some(Value::Bool(false)), Some(Value::Bool(true))]);

    // The end of the trial is the end of live too.
    rig.s.press_ribbon(SimulationRun::Stop);
    assert!(!rig.s.h.state().is_plc_live() && rig.s.h.state().is_plc_connected());
    assert_eq!(rig.plc.value("GVL_IO.diMotorBreakerOn"), Some(Value::Bool(true)));
    rig.run(PlcLinkRun::Disconnect);
    rig.settles("GVL_IO.diMotorBreakerOn", Value::Bool(false));
    rig.s.tab(Tab::Live);
    rig.until("Its inputs are 0 again");
}

#[test]
fn a_connection_notices_another_program_and_that_the_plc_is_gone() {
    let mut rig = Rig::new(Theme::DARK);
    rig.set_up();
    rig.close();
    assert!(rig.says("9 of 11 matched"));
    rig.plc.remove("GVL_IO.diPumpRuns");
    rig.turns(1);
    rig.s.wait(2);
    assert!(rig.says("12 names \u{b7} 8 of 11 matched"));
    rig.plc.go_away_after(0);
    rig.turns(2);
    assert!(rig.says("trying again"));
    rig.run(PlcLinkRun::Live);
    assert!(!rig.s.h.state().is_simulating(), "nothing goes live with a PLC that is not there");
    rig.plc.come_back();
    rig.turns(2);
    assert!(rig.says("Not live, so no values go over"));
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
    assert!(rig.says("Its outputs are off") && !rig.output("Q0.0").0);
    rig.plc.set_state(PlcState::Running);
    rig.turns(3);
    assert!(rig.says("All 11 channels") && rig.output("Q0.0").0);

    rig.s.press_ribbon(SimulationRun::Pause);
    rig.s.wait(1);
    assert!(rig.says("Nothing goes over") && !rig.says("All 11 channels"));
    rig.s.press_ribbon(SimulationRun::Run);
    rig.s.wait(1);

    rig.plc.go_away_after(0);
    rig.turns(3);
    assert!(rig.says("Lost") && rig.says("trying again") && rig.output("Q0.0").0, "it stays as it was");
    rig.plc.come_back();
    rig.turns(3);
    assert!(rig.says("All 11 channels"));

    rig.run(PlcLinkRun::Disconnect);
    rig.until("Its inputs are 0 again");
    assert!(rig.s.h.state().is_simulating() && !rig.output("Q0.0").0);
    for name in ["GVL_IO.diPumpRuns", "GVL_IO.diMotorBreakerOn"] {
        assert_eq!(rig.plc.value(name), Some(Value::Bool(false)), "{name}");
    }
    // It is the person's again.
    rig.s.hover(egui::pos2(1.0, 1.0));
    rig.act(Act::Output { device, channel, on: true });
    assert!(rig.output("Q0.0").0);
}

impl Rig {
    /// Where a channel is drawn on the page shown.
    pub(super) fn dot(&mut self, thing: Thing) -> [f64; 2] {
        let project = self.s.h.state().project().unwrap().clone();
        let session = &mut self.s.h.state_mut().cad.session;
        let of = |p: &mut ecad_engine::project::Project| {
            let page = p.active_page().unwrap();
            let picture = p.trial_picture(page).unwrap();
            let channels = picture.symbols.iter().flat_map(|s| s.channels.iter().map(move |c| (s.part, c)));
            let is_it = |part: Part, c: &ecad_simulation::page::Channel| match thing {
                Thing::Output(of, n) => c.output && (of, n) == (part, c.number),
                Thing::Input(of, n) => !c.output && (of, n) == (part, c.number),
                _ => false,
            };
            channels.filter(|(part, c)| is_it(*part, c)).map(|(_, c)| [c.at.x, c.at.y]).next()
        };
        project.configure(session, of).unwrap().unwrap_or_else(|| panic!("{thing:?} is not drawn here"))
    }

    /// Frames until this is said: the last round is beside the window.
    pub(super) fn until(&mut self, words: &str) {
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
    pub(super) fn input(&mut self, name: &str) -> (bool, Part, u32) {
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
    assert!(rig.says("The PLC runs slowly"));
    let buttons = rig.s.h.query_all_by_role_and_label(Role::Button, "Match PLC speed").count();
    assert_eq!(buttons, 2, "in the ribbon and under the line");
    rig.run(PlcLinkRun::MatchSpeed);
    assert!(!rig.says("The PLC runs slowly") && rig.says("×0.1"));
    // A speed that is picked is the trial's own.
    rig.s.h.state_mut().set_simulation_speed(1.0);
    rig.cycles(2, 0.1);
    assert!(rig.says("The PLC runs slowly"));
}

#[test]
fn a_program_that_runs_ahead_of_a_circuit_that_lags_is_told() {
    let mut rig = Rig::whole(Theme::DARK);
    rig.cycles(20, 1.0);
    rig.s.lag(Duration::ZERO);
    assert!(rig.says("Can't keep up") && rig.says("The program runs ahead of the circuit"));
    // One that is slower still is not ahead.
    rig.cycles(60, 0.0);
    rig.s.lag(Duration::ZERO);
    assert!(rig.says("Can't keep up") && !rig.says("The program runs ahead"));
}

#[test]
fn a_trial_that_begins_anew_goes_on_live_and_one_that_is_stopped_does_not() {
    let mut rig = Rig::whole(Theme::DARK);
    rig.s.h.state_mut().simulate_with("230 V 1~ 50 Hz");
    rig.turns(3);
    assert!(rig.s.h.state().is_plc_live() && rig.says("All 11 channels"));
    assert_eq!(rig.plc.connected_to().len(), 1);
    rig.s.press_ribbon(SimulationRun::Stop);
    assert!(!rig.s.h.state().is_plc_live() && rig.s.h.state().is_plc_connected());
    rig.s.press_ribbon(SimulationRun::Run);
    rig.s.wait(2);
    assert!(rig.s.h.state().is_simulating() && !rig.s.h.state().is_plc_live());
}

/// "The tests of a project" beside "Go live" of the guide.
#[test]
fn a_test_and_the_settings_are_added_to_the_project_while_it_is_live_and_it_stays_live() {
    let mut rig = Rig::whole(Theme::DARK);
    rig.plc.add("GVL_IO.doPumpOn", Value::Bool(true));
    rig.turns(3);
    rig.s.h.state_mut().load_test(super::script::PUMP);
    rig.s.open_tests();
    let kept = |rig: &mut Rig| doc(&mut rig.s.h).attachments().len();
    let (before, names) = (head(&mut rig.s.h), rig.variables());
    for (run, count) in [(SimulationRun::AddToProject, 1), (SimulationRun::TakeOut, 0), (SimulationRun::AddToProject, 1)] {
        rig.s.press_ribbon(run);
        rig.turns(3);
        assert_eq!(kept(&mut rig), count);
        assert!(rig.s.h.state().is_simulating() && rig.s.h.state().is_plc_live(), "{run:?}");
        assert!(rig.output("Q0.0").0, "the program works the new trial");
    }
    assert_eq!((head(&mut rig.s.h), rig.variables()), (before + 3, names), "a step each, and the names stay");
    assert_eq!(rig.plc.connected_to().len(), 1, "on the connection there was");
    // One that is not live does not become so by it.
    rig.run(PlcLinkRun::Live);
    rig.s.press_ribbon(SimulationRun::TakeOut);
    rig.s.wait(2);
    assert!(rig.s.h.state().is_simulating() && rig.s.h.state().is_plc_connected() && !rig.s.h.state().is_plc_live());
}

/// Nothing of the link but the names is in the project, also beside a test that is.
#[test]
fn a_stored_test_that_works_the_outputs_runs_while_a_plc_is_connected() {
    let mut rig = Rig::new(Theme::DARK);
    rig.s.h.state_mut().load_test(super::script::PUMP);
    rig.s.open_tests();
    rig.s.press_ribbon(SimulationRun::AddToProject);
    rig.set_up();
    rig.close();
    rig.names_page();
    assert!(rig.says("9 of 11 matched"));
    rig.s.press_ribbon(SimulationRun::RunAll);
    rig.s.wait(20);
    assert!(rig.s.h.state().is_plc_connected());
    assert_eq!((rig.plc.read_count(), rig.plc.written().len()), (0, 0), "a test writes nothing to the PLC");
    // Undo takes the names back first, then the test.
    let kept = |rig: &mut Rig| doc(&mut rig.s.h).attachments().len();
    assert_eq!(kept(&mut rig), 1);
    rig.s.run("u", json!({}));
    assert_eq!(kept(&mut rig), 1);
    rig.s.run("u", json!({}));
    assert_eq!(kept(&mut rig), 0);
}

/// "Names and switches" of the guide: its columns stand as those of every list, and the mark of a channel is that of the checks.
#[test]
fn the_table_of_the_names_has_the_order_and_the_checks_of_every_list() {
    let mut rig = Rig::new(Theme::DARK);
    rig.set_up();
    rig.close();
    // A range of nothing is a check of the drawing.
    let (Kept::Input { device, channel } | Kept::Output { device, channel }) = rig.channel("IW2") else { panic!("a channel") };
    rig.s.run("plcchannel", json!({"slot": device.hex(), "index": channel, "min": 5, "max": 5, "unit": "bar"}));
    rig.names_page();
    rig.s.wait(8);
    let at = |rig: &Rig, heading: &str| {
        let top = rig.row("I0.0").top();
        let all: Vec<_> = rig.s.h.query_all_by_label(heading).map(|n| n.rect()).filter(|r| r.bottom() <= top).collect();
        all.last().unwrap_or_else(|| panic!("no {heading}")).left()
    };
    let lefts = ["On", "I/O channel", "In the drawing", "Variable in the PLC", "Type", "Checks"].map(|heading| at(&rig, heading));
    assert!(lefts.is_sorted(), "{lefts:?}");

    // Each row has the mark that its channel has in the checks.
    let d = doc(&mut rig.s.h);
    let project = rig.s.h.state().project().unwrap().clone();
    let read = |p: &ecad_engine::Project| p.kept_checks().expect("the checks are read").rows().cloned().collect::<Vec<_>>();
    let checks = project.read(&mut rig.s.h.state_mut().cad.session, |p, _| read(p)).unwrap();
    let mut marked = None;
    for name in ["I0.0", "I0.1", "IW2", "IW4", "Q0.0", "Q0.1", "QW2"] {
        let (Kept::Input { device, channel } | Kept::Output { device, channel }) = rig.channel(name) else { panic!("a channel") };
        let shown = ecad_electrical::checks::shown::Shown::new(&d, ecad_electrical::plc::iolist::row_of(&d, device, channel));
        let word = match checks.iter().filter(|c| shown.has(&d, c)).map(|c| c.severity()).min() {
            Some(ecad_electrical::checks::Severity::Error) => "Error",
            Some(ecad_electrical::checks::Severity::Warning) => "Warning",
            Some(ecad_electrical::checks::Severity::Note) => "Note",
            None => "\u{2713}",
        };
        let says = rig.row_says(name);
        assert!(says.split(", ").any(|part| part == word), "{name} has {word}: {says}");
        if word != "\u{2713}" {
            marked = Some(name);
        }
    }
    // A click on a mark lists its checks.
    let name = marked.expect("a channel of the demo has a check");
    let mark = egui::pos2(at(&rig, "Checks") + 20.0, rig.row(name).center().y);
    rig.click_at(mark);
    rig.s.wait(2);
    assert_eq!(rig.s.h.state().shell.state.tab(), Tab::Checks);
    assert!(rig.s.h.state().is_plc_connected(), "the connection stays");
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
        rig.run(PlcLinkRun::Live);
        rig.s.tab(Tab::Live);
        rig.press("Match names");
        take(&mut rig, "3-names-list-input");
        rig.pick("GVL_IO.aiSpeedFeedback");
        take(&mut rig, "3-names-next");
        let at = rig.field("Q0.1");
        rig.click_at(at);
        take(&mut rig, "3-names-list-output");
        rig.pick("GVL_IO.doAlarmLamp");
        rig.s.tab(Tab::Live);
        rig.run(PlcLinkRun::Live);
        rig.turns(3);
        take(&mut rig, "4-live-whole");
        rig.plc.add("GVL_IO.doPumpOn", Value::Bool(true));
        rig.plc.add("GVL_IO.aoSpeedSetpoint", Value::Int(16384));
        rig.cycles(20, 1.0);
        rig.s.lag(Duration::ZERO);
        take(&mut rig, "6-live-lags");
        rig.s.lag(super::stage::WHOLE);
        rig.cycles(60, 0.1);
        take(&mut rig, "6-live-slow");
        let (_, device, channel) = rig.output("Q0.0");
        let at = rig.dot(Thing::Output(device, channel));
        rig.s.click(at);
        take(&mut rig, "6-live-slow-refused");
        rig.s.h.get_by_label("Dismiss").click();
        rig.s.click_with(at, PointerButton::Secondary);
        take(&mut rig, "9-menu-worked");
        rig.s.h.key_press(egui::Key::Escape);
        rig.s.near([at[0] - 60.0, at[1] - 60.0], [at[0] + 90.0, at[1] + 60.0]);
        let at = rig.s.screen(at);
        rig.s.hover(at);
        rig.s.wait(5);
        rig.s.take(&to, &format!("6-live-near-{word}"));
        rig.run(PlcLinkRun::MatchSpeed);
        rig.s.page("PLC analogue");
        rig.cycles(2, 0.1);
        take(&mut rig, "6-live-matched-analogue");
        for name in ["Q0.0", "QW2"] {
            if name == "Q0.0" {
                rig.s.page("PLC digital");
            } else {
                rig.s.page("PLC analogue");
            }
            let thing = rig.thing(name);
            let at = rig.dot(thing);
            rig.s.click_with(at, PointerButton::Secondary);
            rig.s.wait(1);
            rig.s.tick("Operate");
            rig.s.tick("Watch");
        }
        take(&mut rig, "9-menu-worked-analogue");
        rig.tick("PLC control: QW2");
        rig.turns(1);
        take(&mut rig, "9-menu-analogue-off");
        rig.tick("PLC control: QW2");
        rig.turns(2);
        rig.s.h.key_press(egui::Key::Escape);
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
        rig.until("Its inputs are 0 again");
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
    let at = s.screen(OnControl::Symbol("-S11"));
    s.hover(at);
    s.wait(8);
    assert!(s.h.query_by_label("At Hand").is_some() && s.h.query_by_label("Click: turn to Auto").is_some());
    for pressed in [true, false] {
        s.button(at, PointerButton::Primary, pressed);
    }
    s.wait(8);
    assert!(s.h.query_by_label("At Auto").is_some() && s.h.query_by_label("Click: turn to Hand").is_some());
}

impl Rig {
    /// The thing called `name`, of a trial.
    pub(super) fn thing(&mut self, name: &str) -> Thing {
        let project = self.s.h.state().project().unwrap().clone();
        let session = &mut self.s.h.state_mut().cad.session;
        let of = |t: &Trial| t.things().into_iter().find(|thing| t.name(*thing) == name).unwrap_or_else(|| panic!("no {name}"));
        project.read(session, |p, _| of(p.trial().unwrap())).unwrap()
    }

    /// The tick of that name in the open right-click.
    pub(super) fn tick(&mut self, name: &str) {
        self.s.h.get_by_role_and_label(Role::CheckBox, name).click();
        self.s.wait(1);
    }

    /// Whether the open right-click has it, and whether it can be done.
    pub(super) fn offers(&self, what: &str) -> Option<bool> {
        self.s.h.query_all_by_label(what).next().map(|n| !n.accesskit_node().is_disabled())
    }
}

/// Ctrl+C in Setup is for what stands there: no Copy begins on the page behind it.
#[test]
fn copying_in_setup_begins_nothing_on_the_page_behind() {
    let mut rig = Rig::new(Theme::DARK);
    rig.set_up();
    for event in [egui::Event::Copy, egui::Event::Cut] {
        rig.s.h.event(event);
        rig.s.wait(3);
        assert_eq!(rig.s.h.state().cad.session.running.as_ref().map(|r| r.id.to_string()), None);
    }
    rig.close();
    assert!(rig.says("9 of 11 matched"));
}

/// A command that waits for a click on the page, which may be out of sight, neither loses what Connect matches nor stands in the way of
/// the names a person gives.
#[test]
fn names_are_matched_though_a_command_waits_on_the_page() {
    let mut rig = Rig::new(Theme::DARK);
    rig.address();
    let begin = |rig: &mut Rig| {
        rig.s.h.state_mut().cad.session.start("wire").unwrap();
        rig.s.wait(1);
        assert!(rig.s.h.state().cad.session.running.is_some());
    };
    begin(&mut rig);
    rig.id(CONNECT).click();
    rig.s.wait(1);
    assert!(rig.looks.at_rest());
    rig.s.wait(4);
    assert!(rig.s.h.state().cad.session.running.is_some(), "connecting does not end what a person draws");
    rig.s.h.state_mut().cad.session.cancel();
    rig.s.wait(4);
    rig.close();
    assert!(rig.says("9 of 11 matched"), "matched once the command has ended");

    // On the page of the names a person gives one, and the command ends for it.
    rig.names_page();
    begin(&mut rig);
    rig.name_by_field("IW4", "GVL_IO.aiSpeedFeedback");
    assert!(rig.says("10 of 11 matched") && rig.s.h.state().cad.session.running.is_none());
    // And so with all that are suggested.
    for (channel, name) in [("I0.0", "GVL_IO.bNotThere"), ("I0.1", "GVL_IO.bNorThis")] {
        rig.name(channel, name);
    }
    rig.s.wait(4);
    begin(&mut rig);
    rig.press("Use the 2 suggestions");
    rig.s.wait(4);
    assert!(rig.says("10 of 11 matched") && rig.s.h.state().cad.session.running.is_none());
}

/// "Names and switches" of the guide, by the mouse alone.
#[test]
fn a_person_matches_the_names_that_are_left_by_the_mouse() {
    let mut rig = Rig::new(Theme::DARK);
    rig.plc.add("Global_Version.nBuild", Value::Int(1));
    rig.plc.add("MAIN.nCount", Value::Int(0));
    rig.plc.add("MAIN.bStep", Value::Bool(false));
    rig.plc.add_constant("GVL_IO.cLimit", Value::Int(5));
    rig.set_up();
    rig.close();
    assert!(rig.says("9 of 11 matched") && rig.says("2 channels have no variable"));
    // The line leads there and opens the first list.
    rig.press("Match names");
    rig.s.wait(4);
    assert!(rig.says("PLC inputs") && rig.s.h.query_by_role_and_label(Role::Button, "Match names").is_none());
    let list = rig.list();
    assert_eq!(list[0], "GVL_IO.aiSpeedFeedback", "{list:?}");
    let at = |what: &str| list.iter().position(|l| l.starts_with(what)).unwrap_or_else(|| panic!("no {what} in {list:?}"));
    assert!(at("MAIN.nCount") < at("GVL_IO.aiPressure") && list[at("GVL_IO.aiPressure")].ends_with("IW2"));
    assert!(!list.iter().any(|l| l.contains("nBuild") || l.contains("cLimit") || l.contains("\u{2026}\u{2026}")), "{list:?}");
    // What another channel has can't be picked.
    let before = head(&mut rig.s.h);
    rig.pick("GVL_IO.aiPressure");
    assert_eq!((head(&mut rig.s.h), rig.list().len()), (before, list.len()));
    rig.pick("GVL_IO.aiSpeedFeedback");
    assert_eq!(head(&mut rig.s.h), before + 1);
    assert!(rig.says("10 of 11 matched") && rig.list().is_empty(), "the next is shown, and its list is not open");

    // A click, a double-click and the arrow each open the list, and it stays open.
    let field = rig.field("Q0.1");
    let arrow = {
        let y = field.y;
        let arrows: Vec<_> = rig.s.h.query_all_by_role_and_label(Role::Button, "\u{25be}").map(|n| n.rect().center()).collect();
        assert!(arrows.len() > 5, "each field has its arrow");
        *arrows.iter().find(|at| (at.y - y).abs() < 6.0).unwrap()
    };
    for (at, clicks) in [(field, 1), (field, 2), (arrow, 1), (arrow, 2)] {
        for _ in 0..clicks {
            rig.click_at(at);
        }
        rig.s.wait(8);
        assert_eq!(rig.list().first().map(String::as_str), Some("GVL_IO.doAlarmLamp"), "{clicks} clicks at {at:?}: {:?}", rig.list());
        rig.s.h.key_press(egui::Key::Escape);
        rig.s.wait(8);
        assert!(rig.list().is_empty());
    }
    // A name that is not in the list is typed.
    rig.click_at(field);
    rig.s.wait(2);
    rig.s.h.event(egui::Event::Text("GVL_IO.doNew".into()));
    rig.s.wait(1);
    rig.s.h.key_press(egui::Key::Enter);
    rig.s.wait(8);
    assert!(rig.variables().iter().any(|v| v == "GVL_IO.doNew") && rig.says("10 of 11 matched"));
    rig.click_at(field);
    rig.s.wait(8);
    rig.pick("GVL_IO.doAlarmLamp");
    assert!(rig.says("11 of 11 matched") && !rig.says("no variable"));

    // Those read last can be picked from with no PLC there.
    rig.run(PlcLinkRun::Disconnect);
    rig.click_at(field);
    rig.s.wait(8);
    assert!(rig.list().iter().any(|l| l == "GVL_IO.doAlarmLamp"));
}

#[test]
fn names_are_changed_beside_a_trial_that_runs_while_it_is_not_live() {
    let mut rig = Rig::live(Theme::DARK);
    rig.run(PlcLinkRun::Live);
    rig.press("Match names");
    rig.s.wait(4);
    rig.pick("GVL_IO.aiSpeedFeedback");
    assert!(rig.s.h.state().is_simulating() && rig.says("10 of 11 matched"));
    // The title bar takes it back.
    let before = rig.variables();
    rig.s.h.query_all_by_role(Role::Button).find(|n| n.accesskit_node().label().is_some_and(|l| l.starts_with("Undo ("))).expect("Undo").click();
    rig.s.wait(3);
    assert_ne!(rig.variables(), before);
    assert!(rig.says("9 of 11 matched") && rig.s.h.state().is_simulating());
}

#[test]
fn what_the_plc_works_is_only_looked_at_until_it_is_switched_off() {
    let mut rig = Rig::whole(Theme::DARK);
    rig.plc.add("GVL_IO.doPumpOn", Value::Bool(true));
    rig.plc.add("GVL_IO.aoSpeedSetpoint", Value::Int(16384));
    rig.turns(4);
    // A digital one: nothing says that it can be clicked.
    let (_, device, channel) = rig.output("Q0.0");
    let pump = rig.dot(Thing::Output(device, channel));
    let at = rig.s.screen(pump);
    rig.s.hover(at);
    rig.s.wait(8);
    assert!(rig.says("turn PLC live off, or PLC control off") && !rig.says("Click: "));

    rig.s.page("PLC analogue");
    rig.turns(2);
    let sliders = |rig: &Rig| -> Vec<String> {
        let all = rig.s.h.query_all_by(|n| n.author_id() == Some("ecad.simulation.slider"));
        all.filter_map(|n| n.accesskit_node().label()).collect()
    };
    let of = |rig: &Rig, name: &str| sliders(rig).iter().any(|l| l.starts_with(name));
    assert!(of(&rig, "-B11") && !of(&rig, "QW2"), "{:?}", sliders(&rig));
    let thing = rig.thing("QW2");
    let setpoint = rig.dot(thing);
    rig.s.click_with(setpoint, PointerButton::Secondary);
    rig.s.wait(1);
    assert_eq!([rig.offers("Set to 0 V"), rig.offers("Over range"), rig.offers("Match\u{2026}")], [Some(false), Some(false), None]);
    // On Operate it can't be worked either.
    rig.s.tick("Operate");
    let fields =
        |rig: &Rig| rig.s.h.query_all_by_role(Role::TextInput).filter(|n| n.accesskit_node().label().is_some_and(|l| l.contains("QW2"))).count();
    assert_eq!(fields(&rig), 0);
    let before = head(&mut rig.s.h);
    rig.tick("PLC control: QW2");
    rig.turns(2);
    assert_eq!(fields(&rig), 1);
    assert!(rig.offers("Set to 10 V") == Some(true) && of(&rig, "QW2"), "it is the person's");
    rig.s.keep(|view| assert_eq!(view.plc.off.len(), 1));
    rig.tick("PLC control: QW2");
    rig.turns(3);
    assert!(rig.offers("Set to 10 V") == Some(false) && !of(&rig, "QW2"));
    assert_eq!(head(&mut rig.s.h), before);

    // Not live they are the person's, and one that has no name is matched from here.
    rig.run(PlcLinkRun::Live);
    rig.s.wait(2);
    assert!(of(&rig, "QW2"));
    rig.name("QW2", "");
    rig.s.click_with([setpoint[0] - 60.0, setpoint[1]], PointerButton::Primary);
    rig.s.click_with(setpoint, PointerButton::Secondary);
    rig.s.wait(1);
    assert_eq!(rig.offers("PLC control: QW2"), Some(true));
    rig.s.h.get_by_label("Match\u{2026}").click();
    rig.s.wait(5);
    assert_eq!(rig.list().first().map(String::as_str), Some("GVL_IO.aoSpeedSetpoint"));
}

#[test]
fn a_refusal_and_the_word_of_a_slow_plc_stand_apart() {
    let mut rig = Rig::whole(Theme::DARK);
    rig.cycles(60, 0.1);
    let (_, device, channel) = rig.output("Q0.0");
    let at = rig.dot(Thing::Output(device, channel));
    rig.s.click(at);
    rig.s.wait(3);
    let refused = rig.s.h.get_by_label("Dismiss").rect();
    let slow = rig.s.h.query_all_by_label_contains("The PLC runs slowly").next().unwrap().rect();
    assert!(refused.bottom() < slow.top() || slow.bottom() < refused.top(), "{refused:?} on {slow:?}");
}

#[test]
fn simulation_opens_on_its_page_each_time_and_manage_where_it_was() {
    let mut rig = Rig::new(Theme::DARK);
    rig.names_page();
    rig.s.h.state_mut().choose_workspace(ecad_app::shell::Workspace::Draw);
    rig.s.wait(1);
    rig.s.enter();
    assert_eq!(rig.s.h.state().shell.state.tab(), Tab::Live);
    rig.s.tab(Tab::Manage);
    assert!(rig.says("PLC inputs"));
}
