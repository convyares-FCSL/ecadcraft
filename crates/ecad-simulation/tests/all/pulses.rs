//! Test pulses on drawings a technician would make: a safety relay with an emergency stop, and a safety slot of a PLC (docs/user/simulation.md,
//! "Test pulses").

use ecad_electrical::symbols::StarterKey as K;
use ecad_model::connectivity::wiring::PotentialKind;
use ecad_model::objects::plc::{DigitalSignal, Signal};
use ecad_model::objects::test_pulse::{PointPulse, PulseUse, TestPulse};
use ecad_model::{DeviceId, DeviceType};
use ecad_simulation::model::Thing;
use ecad_simulation::run::{About, Act, State};
use ecad_simulation::script::Script;

use super::given::kinds;
use super::grey::{RELAY, Tried};
use super::reader::{At, Board, plc::card};

/// Says that point `at` gives a pulse or expects one, that of device `from` when it is not its own.
fn says(b: &mut Board, at: At, pulse_use: PulseUse, name: &'static str, from: Option<DeviceId>) {
    let t = b.point(at);
    b.edit(move |p| p.connection_points.get_mut(&t).unwrap().test_pulse = Some(PointPulse { pulse_use, name: name.parse().unwrap(), from }));
}

fn channel_says(b: &mut Board, slot: DeviceId, channel: u32, name: &'static str, from: Option<DeviceId>) {
    b.set(slot, move |t| {
        let DeviceType::PlcSlot(m) = t else { panic!("a slot") };
        let expects = PointPulse { pulse_use: PulseUse::Expects, name: name.parse().unwrap(), from };
        assert!(m.edit_channel(channel, |ch| ch.test_pulse = Some(expects)));
    });
}

/// A safety relay on 24 V with its reset button, both its channels saying their pulses when `said`.
fn relay(b: &mut Board, said: bool) -> [DeviceId; 2] {
    let relay = b.own(1, "safety_relay_31", &RELAY);
    b.arrow_to(1, "24V", (relay, "A1"));
    b.arrow_to(1, "0V", (relay, "A2"));
    let reset = b.place(1, K::Pbno);
    b.wire(1, &[(relay, "S12"), (reset, "13")]);
    b.wire(1, &[(reset, "14"), (relay, "S34")]);
    if said {
        for (point, pulse_use, name) in
            [("S11", PulseUse::Gives, "T1"), ("S12", PulseUse::Expects, "T1"), ("S21", PulseUse::Gives, "T2"), ("S22", PulseUse::Expects, "T2")]
        {
            says(b, (relay, point), pulse_use, name, None);
        }
    }
    [relay, reset]
}

struct Safe {
    t: Tried,
    relay: DeviceId,
    reset: DeviceId,
    stop: DeviceId,
    /// Joins the two inputs while it is held, and the second one to 24 V.
    cross: DeviceId,
    short: DeviceId,
}

/// The relay with an emergency stop, whose contacts come back at these two points of it.
fn safe(said: bool, back: [&'static str; 2]) -> Safe {
    let mut b = Board::new();
    b.dc_24v();
    let [relay, reset] = relay(&mut b, said);
    let stop = b.own(1, "estop_2nc", &["11", "12", "21", "22"]);
    b.wire(1, &[(relay, "S11"), (stop, "11")]);
    b.wire(1, &[(relay, "S21"), (stop, "21")]);
    b.wire(1, &[(stop, "12"), (relay, back[0])]);
    b.wire(1, &[(stop, "22"), (relay, back[1])]);
    let [cross, short] = [K::Pbno; 2].map(|key| b.place(1, key));
    b.wire(1, &[(relay, "S12"), (cross, "13")]);
    b.wire(1, &[(cross, "14"), (relay, "S22")]);
    b.arrow_to(1, "24V", (short, "13"));
    b.wire(1, &[(short, "14"), (relay, "S22")]);
    Safe { t: Tried::of(&b.finish(), &kinds().to_string()), relay, reset, stop, cross, short }
}

/// What is told of device `c`, in words.
fn told(t: &Tried, c: DeviceId) -> Vec<String> {
    let part = t.part(c);
    t.run.notices().iter().filter(|n| n.about == About::Device(part)).map(|n| n.what.to_string()).collect()
}

fn cut(t: &mut Tried, a: At, z: At) -> ecad_model::WireId {
    let ends = [a, z].map(|at| t.point(at));
    let wire = t.read.circuit.wires.iter().find(|w| ends.iter().all(|p| w.ends.contains(p))).unwrap().id;
    t.run.act(Act::Cut(wire)).unwrap();
    t.run.advance(100);
    wire
}

#[test]
fn a_relay_with_each_channel_on_its_own_pulse_works_as_without_any() {
    for said in [false, true] {
        let mut s = safe(said, ["S12", "S22"]);
        assert_eq!((s.t.state(s.relay), told(&s.t, s.relay)), (State::WaitsForReset, vec![]), "{said}");
        s.t.push(s.reset);
        assert_eq!(s.t.state(s.relay), State::On, "{said}");
        s.t.push(s.stop);
        assert_eq!((s.t.state(s.relay), told(&s.t, s.relay)), (State::Off, vec![]), "{said}");
        s.t.push(s.stop);
        s.t.push(s.reset);
        assert_eq!(s.t.state(s.relay), State::On, "{said}");
        assert_eq!(s.t.is_live((s.relay, "S12")), said, "what gives a pulse gives its voltage");
    }
}

#[test]
fn a_crossed_pair_faults_the_relay_and_says_which_pulse_came() {
    let mut s = safe(true, ["S22", "S12"]);
    assert_eq!(s.t.state(s.relay), State::InFault);
    assert_eq!(told(&s.t, s.relay), ["channel 1 expects T1 and gets T2", "channel 2 expects T2 and gets T1"]);
    s.t.push(s.reset);
    assert_eq!(s.t.state(s.relay), State::InFault, "a reset does not help while it is crossed");
    // Nobody said a pulse: as it always was.
    let s = safe(false, ["S22", "S12"]);
    assert_eq!((s.t.state(s.relay), told(&s.t, s.relay)), (State::Off, vec!["its two channels are joined to each other".to_string()]));
}

/// Two channels that touch, and one on 24 V: it drops, and stays in fault when that is gone, until its reset is pressed.
#[test]
fn a_cross_and_a_short_drop_a_running_relay_until_its_reset() {
    for is_cross in [true, false] {
        let mut s = safe(true, ["S12", "S22"]);
        s.t.push(s.reset);
        let fault = if is_cross { s.cross } else { s.short };
        s.t.act(Act::Press, fault);
        let why = if is_cross { "its two channels are joined to each other" } else { "channel 2 expects T2 and has a supply with no test pulse" };
        assert_eq!((s.t.state(s.relay), told(&s.t, s.relay)), (State::InFault, vec![why.to_string()]));
        s.t.act(Act::LetGo, fault);
        let stays = "in fault since a wrong test pulse came to it: press its reset, or switch its supply off and on again";
        assert_eq!((s.t.state(s.relay), told(&s.t, s.relay)), (State::InFault, vec![stays.to_string()]));
        s.t.push(s.stop);
        s.t.push(s.stop);
        assert_eq!(s.t.state(s.relay), State::InFault, "opening both channels does not clear it");
        s.t.push(s.reset);
        assert_eq!((s.t.state(s.relay), told(&s.t, s.relay)), (State::On, vec![]));
    }
}

#[test]
fn a_cut_wire_is_an_open_channel_and_no_fault() {
    let mut s = safe(true, ["S12", "S22"]);
    s.t.push(s.reset);
    let wire = cut(&mut s.t, (s.stop, "22"), (s.relay, "S22"));
    assert_eq!((s.t.state(s.relay), told(&s.t, s.relay)), (State::WaitsForChannel, vec!["only one channel opened: channel 1 did not".to_string()]));
    // Put on 24 V while it is off its terminal.
    s.t.act(Act::Press, s.short);
    assert_eq!(s.t.state(s.relay), State::InFault);
    s.t.act(Act::LetGo, s.short);
    s.t.run.act(Act::MendWire(wire)).unwrap();
    s.t.run.advance(100);
    s.t.push(s.reset);
    assert_eq!(s.t.state(s.relay), State::On);
}

/// T1 of another relay is no T1 of this one.
#[test]
fn a_pulse_of_another_device_with_the_same_name_is_another() {
    let mut b = Board::new();
    b.dc_24v();
    let [one, _] = relay(&mut b, true);
    let [two, _] = relay(&mut b, true);
    for (from, to) in [((one, "S11"), (two, "S12")), ((two, "S11"), (one, "S12")), ((one, "S21"), (one, "S22")), ((two, "S21"), (two, "S22"))] {
        b.wire(1, &[from, to]);
    }
    let t = Tried::of(&b.finish(), &kinds().to_string());
    assert_eq!([one, two].map(|c| t.state(c)), [State::InFault; 2]);
    let other = t.name(two);
    assert_eq!(told(&t, one), [format!("channel 1 expects T1 and gets T1 of {other}")]);
}

/// The input expects a pulse that nothing on the drawing says it gives.
#[test]
fn a_pulse_that_nobody_gives_is_told() {
    let mut b = Board::new();
    b.dc_24v();
    let [k, _] = relay(&mut b, false);
    says(&mut b, (k, "S12"), PulseUse::Expects, "T1", None);
    b.wire(1, &[(k, "S11"), (k, "S12")]);
    b.wire(1, &[(k, "S21"), (k, "S22")]);
    let t = Tried::of(&b.finish(), &kinds().to_string());
    assert_eq!(t.state(k), State::WaitsForChannel);
    assert_eq!(
        told(&t, k),
        ["channel 1 expects T1, and nothing on the drawing says that it gives it: say so under Test pulse of the point it comes from"]
    );
}

// ---- A safety slot.

/// A slot with two inputs, each with a supply out of its own that gives its pulse, and what is wired to them.
fn slot(b: &mut Board) -> DeviceId {
    let signal = Signal::DigitalIn(DigitalSignal::Dc24v);
    let rows = "1;signal;0\n2;supply out;0\n3;signal;1\n4;supply out;1\n9;common;0-1\nL+;supply in;0-1;A";
    let a = b.slot("-A1", card(&[(signal, 2)]), rows);
    b.channels(1, a);
    b.arrow_to(1, "24V", (a, "L+"));
    b.arrow_to(1, "0V", (a, "9"));
    a
}

fn reads(t: &Tried, c: DeviceId) -> [bool; 2] {
    let part = t.part(c);
    [0, 1].map(|channel| t.run.input(part, channel).unwrap())
}

#[test]
fn a_safety_input_reads_1_with_its_own_pulse_alone() {
    // What comes to channel 0 and 1, whether the pulses are said, what they read, and what is told.
    let own = "2";
    let cases: [([&'static str; 2], bool, [bool; 2], &[&str]); 5] = [
        (["2", "4"], true, [true, true], &[]),
        (["4", "2"], true, [false, false], &["input 0 expects T1 and gets T2", "input 1 expects T2 and gets T1"]),
        (["4", "2"], false, [true, true], &[]),
        (["L+", "4"], true, [false, true], &["input 0 expects T1 and has a supply with no test pulse"]),
        ([own, own], true, [true, false], &["input 1 expects T2 and gets T1"]),
    ];
    for (from, said, reads_as, tells) in cases {
        let mut b = Board::new();
        b.dc_24v();
        let a = slot(&mut b);
        for (from, to) in from.into_iter().zip(["1", "3"]) {
            b.wire(1, &[(a, from), (a, to)]);
        }
        if said {
            says(&mut b, (a, "2"), PulseUse::Gives, "T1", None);
            says(&mut b, (a, "4"), PulseUse::Gives, "T2", None);
            channel_says(&mut b, a, 0, "T1", None);
            channel_says(&mut b, a, 1, "T2", None);
        }
        let t = Tried::of(&b.finish(), "{}");
        assert_eq!((reads(&t, a), told(&t, a)), (reads_as, tells.iter().map(ToString::to_string).collect()), "{from:?}, said {said}");
        let part = t.part(a);
        let why: Vec<String> = t.run.wrong_pulses(Thing::Input(part, 0)).iter().map(ToString::to_string).collect();
        assert_eq!(why, tells.iter().filter(|w| w.starts_with("input 0")).map(ToString::to_string).collect::<Vec<_>>());
    }
}

/// Both pulses at one input: its own, and that of the other channel.
#[test]
fn two_pulses_at_once_are_not_its_own() {
    let mut b = Board::new();
    b.dc_24v();
    let a = slot(&mut b);
    b.wire(1, &[(a, "2"), (a, "1")]);
    b.wire(1, &[(a, "4"), (a, "1")]);
    says(&mut b, (a, "2"), PulseUse::Gives, "T1", None);
    says(&mut b, (a, "4"), PulseUse::Gives, "T2", None);
    channel_says(&mut b, a, 0, "T1", None);
    let t = Tried::of(&b.finish(), "{}");
    assert_eq!((reads(&t, a), told(&t, a)), ([false, false], vec!["input 0 expects T1 and gets T2 as well".to_string()]));
}

/// An output of a slot of its own gives the pulse while the program has it on.
#[test]
fn a_pulse_of_an_output_comes_and_goes_with_it() {
    let mut b = Board::new();
    b.dc_24v();
    let a = slot(&mut b);
    let q = b.slot("-A2", card(&[(Signal::DigitalOut(DigitalSignal::Dc24v), 1)]), "1;signal;0\nM;common;0\nL+;supply in;0;A");
    b.channels(1, q);
    b.arrow_to(1, "24V", (q, "L+"));
    b.arrow_to(1, "0V", (q, "M"));
    b.wire(1, &[(q, "1"), (a, "1")]);
    b.set(q, |t| {
        let DeviceType::PlcSlot(m) = t else { panic!("a slot") };
        let gives = PointPulse { pulse_use: PulseUse::Gives, name: "T5".parse().unwrap(), from: None };
        assert!(m.edit_channel(0, |ch| ch.test_pulse = Some(gives)));
    });
    channel_says(&mut b, a, 0, "T5", Some(q));
    let mut t = Tried::of(&b.finish(), "{}");
    assert!(!reads(&t, a)[0] && told(&t, a).is_empty());
    for on in [true, false] {
        t.act(|device| Act::Output { device, channel: 0, on }, q);
        assert_eq!((reads(&t, a)[0], told(&t, a)), (on, vec![]));
    }
}

/// A safety potential that names the pulse, for an output that is not drawn: with its supply typed it comes in, and carries the name.
#[test]
fn a_safety_potential_that_names_a_pulse_gives_it() {
    for (named, on) in [("T1", true), ("T2", false)] {
        let mut b = Board::new();
        b.dc_24v();
        let a = slot(&mut b);
        b.potential("SAFE1", move |p| {
            p.kind = Some(PotentialKind::Safety);
            p.supply = Some(ecad_model::connectivity::supply::Supply::Dc { nominal: ecad_model::geometry::units::Volts(24.0) });
            p.test_pulse = Some(TestPulse { name: named.parse().unwrap(), from: Some(a) });
        });
        let button = b.place(1, K::Pbno);
        b.arrow_to(1, "SAFE1", (button, "13"));
        b.wire(1, &[(button, "14"), (a, "1")]);
        channel_says(&mut b, a, 0, "T1", None);
        let mut t = Tried::of(&b.finish(), "{}");
        assert!(t.unfed().is_empty() && t.is_live((button, "13")), "{named}: {:?}", t.unfed());
        assert!(t.read.supposed.is_empty() && t.read.doubts.is_empty(), "{:?} {:?}", t.read.supposed, t.read.doubts);
        assert!(!reads(&t, a)[0]);
        t.act(Act::Press, button);
        let tells = if on { vec![] } else { vec!["input 0 expects T1 and gets T2".to_string()] };
        assert_eq!((reads(&t, a)[0], told(&t, a)), (on, tells), "{named}");
    }
}

/// A test that expects the relay on says why it is not.
#[test]
fn a_test_that_fails_says_which_pulse_came() {
    let s = safe(true, ["S22", "S12"]);
    let relay = s.t.name(s.relay);
    let steps = format!(r#"[ {{ "wait_ms": 100 }}, {{ "check": "{relay}", "is": "on" }} ]"#);
    let script = Script::from_json(&format!(r#"{{ "format": "ecad-test/1", "test": "it comes in", "steps": {steps} }}"#)).unwrap();
    let outcome = s.t.runs(script);
    assert!(!outcome.passed);
    let found = outcome.steps[1].found.as_deref().unwrap();
    assert!(found.contains("off, and in fault; channel 1 expects T1 and gets T2; channel 2 expects T2 and gets T1"), "{found}");
}
