//! Drawn circuits tried from end to end: a motor started and stopped by buttons, and one that turns both ways.

use std::collections::BTreeSet;

use ecad_electrical::circuits::load::NetLoads;
use ecad_electrical::circuits::load_tree;
use ecad_electrical::circuits::simulation::model::{Figures, Part, Thing};
use ecad_electrical::circuits::simulation::read::{Read, read};
use ecad_electrical::circuits::simulation::run::{About, Act, Fault, Run, Source, State, Trip, What};
use ecad_electrical::symbols::StarterKey as K;
use ecad_model::geometry::units::{Amps, Current, Volts, Watts};
use ecad_model::objects::devices::{self, Control, MotorKind, Operator, Protection, Switching, TripCurve};
use ecad_model::objects::plc::{DigitalSignal, Signal};
use ecad_model::{DeviceId, DeviceType, Document, WireId};

use super::reader::{Board, MotorCircuit, motor, plc::card as plc_card, volts};

/// A drawing being tried.
struct Tried {
    doc: Document,
    read: Read,
    run: Run,
}

impl Tried {
    fn of(doc: &Document) -> Tried {
        let read = read(doc);
        let run = Run::new(read.circuit.clone(), Figures::default());
        Tried { doc: doc.clone(), read, run }
    }

    /// The one part device `c` is.
    fn part(&self, c: DeviceId) -> Part {
        let [one] = self.read.devices_of(c) else { panic!("{:?}", self.read.devices_of(c)) };
        Part(*one)
    }

    fn act(&mut self, act: Act) {
        self.run.act(act).unwrap();
    }

    fn press(&mut self, switch: DeviceId) {
        let switch = self.part(switch);
        self.act(Act::Press(switch));
    }

    /// Presses a button for a fifth of a second, and waits until a motor has run up or down.
    fn push(&mut self, button: DeviceId) {
        let button = self.part(button);
        self.act(Act::Press(button));
        self.run.advance(200);
        self.act(Act::LetGo(button));
        self.run.advance(1_500);
    }

    fn turns(&self, motor: DeviceId) -> bool {
        matches!(self.run.state(self.part(motor)), Some(State::Turning { speed, .. }) if speed > 0.0)
    }

    fn state(&self, c: DeviceId) -> State {
        self.run.state(self.part(c)).unwrap()
    }

    /// The wire between point `a` of one device and point `b` of another.
    fn wire(&self, a: (DeviceId, &str), b: (DeviceId, &str)) -> WireId {
        let is = |t, (c, label): (DeviceId, &str)| {
            let p = &self.doc.connection_points()[&t];
            p.device() == Some(c) && p.label.as_deref() == Some(label)
        };
        let joins = |[x, y]: [_; 2]| (is(x, a) && is(y, b)) || (is(x, b) && is(y, a));
        *self.doc.wires().iter().find(|(_, w)| joins(w.ends)).expect("a wire between them").0
    }

    fn what(&self, c: DeviceId) -> Vec<What> {
        self.run.notices().iter().filter(|n| n.about == About::Device(self.part(c))).map(|n| n.what).collect()
    }
}

fn running(m: &MotorCircuit) -> Tried {
    let mut t = Tried::of(&m.doc);
    t.push(m.start);
    assert!(t.turns(m.motor), "{:?}", t.run.notices());
    t
}

#[test]
fn it_starts_holds_itself_and_turns() {
    let m = motor();
    let mut t = Tried::of(&m.doc);
    t.run.advance(1_000);
    assert_eq!((t.state(m.contactor), t.turns(m.motor)), (State::Off, false), "nothing moves by itself");
    t.push(m.start);
    assert_eq!(t.state(m.contactor), State::PulledIn);
    assert_eq!(t.state(m.motor), State::Turning { forward: true, speed: 1.0 });
    assert_eq!(t.state(m.lamp), State::Lit);
    assert!(t.run.notices().is_empty(), "{:?}", t.run.notices());
}

#[test]
fn each_thing_that_stops_it_stops_it_and_none_starts_it_again() {
    let m = motor();
    let read = read(&m.doc);
    let p = |c: DeviceId| Part(read.devices_of(c)[0]);
    let stops: [(&str, [Act; 2]); 7] = [
        ("stop", [Act::Press(p(m.stop)), Act::LetGo(p(m.stop))]),
        ("emergency stop", [Act::Press(p(m.emergency_stop)), Act::LetGo(p(m.emergency_stop))]),
        ("overload relay", [Act::Trip(p(m.overload)), Act::Reset(p(m.overload))]),
        ("control breaker", [Act::Switch { device: p(m.control), on: false }, Act::Switch { device: p(m.control), on: true }]),
        ("control breaker tripped", [Act::Trip(p(m.control)), Act::Switch { device: p(m.control), on: true }]),
        ("mains", [Act::Lose(Source::Mains(0)), Act::GiveBack(Source::Mains(0))]),
        ("coil", [Act::Fail { thing: Thing::Part(p(m.contactor)), fault: Fault::CoilStuck }, Act::Mend(Thing::Part(p(m.contactor)))]),
    ];
    for (name, [off, back]) in stops {
        let mut t = running(&m);
        t.act(off);
        t.run.advance(1_500);
        if name == "coil" {
            assert!(t.turns(m.motor), "a stuck coil keeps it running");
            t.push(m.stop);
            assert!(t.turns(m.motor), "and stop does nothing");
            continue;
        }
        assert_eq!((t.state(m.contactor), t.turns(m.motor)), (State::Off, false), "{name}");
        t.act(back);
        t.run.advance(1_500);
        assert_eq!((t.state(m.contactor), t.turns(m.motor)), (State::Off, false), "{name}: it must not start again by itself");
        t.push(m.start);
        assert!(t.turns(m.motor), "{name}: it starts again by its button");
    }
}

#[test]
fn every_wire_that_can_be_cut_without_a_word_is_known() {
    let m = motor();
    let quiet: BTreeSet<WireId> = {
        let t = Tried::of(&m.doc);
        // The lamp's own wires: the motor does not need it.
        [t.wire((m.contactor, "A1"), (m.lamp, "X1")), t.wire((m.contactor, "A2"), (m.lamp, "X2"))].into()
    };
    let mut goes_on = BTreeSet::new();
    let wires: Vec<WireId> = m.doc.wires().keys().copied().collect();
    for w in &wires {
        let mut t = running(&m);
        t.act(Act::Cut(*w));
        t.run.advance(1_500);
        if t.turns(m.motor) {
            // It runs on: is it still safe to stop, and does it start again?
            t.push(m.stop);
            assert!(!t.turns(m.motor), "a cut wire must not keep it running");
            t.push(m.start);
            if t.turns(m.motor) {
                goes_on.insert(*w);
            }
        }
    }
    assert!(wires.len() > 15, "every wire is tried: {}", wires.len());
    assert_eq!(goes_on, quiet);
}

#[test]
fn its_amps_are_those_of_calculations() {
    let m = motor();
    let t = running(&m);
    let loads = NetLoads::of(&m.doc, &load_tree::tree(&m.doc));
    // Nothing drawn says at which of the two breakers the mains comes in, so Calculations has this wire carry all of L1.
    let either_way = t.wire((m.breaker, "1"), (m.control, "1"));
    let mut same = 0;
    for w in m.doc.wires().keys() {
        let Some(load) = loads.wire(&m.doc, *w).filter(|l| l.amps > 0.0) else { continue };
        let is = t.run.wire(*w).unwrap();
        assert!(is.complete);
        let (is, near) = (is.amps(), 0.01 * load.amps.max(0.1));
        if *w != either_way {
            assert!((is - load.amps).abs() < near, "wire {w:?}: {is} A, Calculations {} A", load.amps);
            same += 1;
        } else {
            assert!(is < load.amps + near, "wire {w:?}: {is} A, Calculations at most {} A", load.amps);
        }
    }
    assert!(same >= 17, "{same} wires the same");
}

#[test]
fn a_welded_contactor_keeps_it_running() {
    let m = motor();
    let mut t = running(&m);
    let part = t.part(m.contactor);
    t.act(Act::Fail { thing: Thing::Part(part), fault: Fault::Welded });
    t.push(m.stop);
    assert!(t.turns(m.motor));
    let part = t.part(m.breaker);
    t.act(Act::Switch { device: part, on: false });
    t.run.advance(1_500);
    assert!(!t.turns(m.motor), "the breaker still stops it");
}

#[test]
fn a_jammed_motor_trips_the_overload_relay_and_the_wrong_motor_breaks() {
    let mut m = motor();
    let mut t = running(&m);
    let part = t.part(m.motor);
    t.act(Act::Fail { thing: Thing::Part(part), fault: Fault::Jammed });
    t.run.advance(6_000);
    assert_eq!((t.state(m.overload), t.state(m.contactor)), (State::Tripped, State::Off));
    assert!(matches!(t.what(m.overload)[..], [What::Tripped(Trip::AfterItsTime { .. })]), "{:?}", t.run.notices());
    assert_eq!(t.state(m.breaker), State::On, "the breaker does not trip as well");

    m.doc.edit_parts(|p| {
        let DeviceType::Motor(x) = &mut p.devices.get_mut(&m.motor).unwrap().device_type else { panic!("a motor") };
        x.rated_voltage = Some(Volts(230.0));
    });
    let mut t = Tried::of(&m.doc);
    t.push(m.start);
    assert_eq!(t.state(m.motor), State::Broken);
    assert!(matches!(t.what(m.motor)[..], [What::Broken { rated: 230.0, .. }]), "{:?}", t.run.notices());
}

/// A motor that turns both ways: two contactors, each worked by a switch of its own, and nothing that keeps one out while the
/// other is in. The second one changes L1 and L3 over.
#[test]
fn it_turns_both_ways_and_both_contactors_at_once_are_a_short() {
    let mut b = Board::new();
    b.incoming();
    let breaker = b.place(1, K::Mcb3);
    let motor = b.place(1, K::Motor3);
    b.set(breaker, |t| {
        let rating = devices::Breaker { rated_current: Some(Amps(6.0)), curve: Some(TripCurve::C), ..Default::default() };
        *t = DeviceType::Protection(Protection::Mcb(rating));
    });
    b.set(motor, |t| {
        let rating =
            devices::Motor { rated_voltage: Some(Volts(400.0)), rated_current: Some(Amps(4.0)), ..devices::Motor::empty(MotorKind::ThreePhase) };
        *t = DeviceType::Motor(rating);
    });
    for (name, line) in [("L1", "1"), ("L2", "3"), ("L3", "5")] {
        let (arrow, at) = (b.arrow(1, name), b.point((breaker, line)));
        b.line(1, arrow, at);
    }
    let mut switches = Vec::new();
    for windings in [["U1", "V1", "W1"], ["W1", "V1", "U1"]] {
        let contactor = b.place(2, K::Coil);
        b.set(contactor, |t| {
            let control = Control { voltage: volts(230.0, Current::Ac), power: Some(Watts(11.5)) };
            *t = DeviceType::Switching(Switching { operator: Operator::Coil(control), ..Default::default() });
        });
        b.add(1, K::Power3, contactor);
        for ((from, to), (load, winding)) in [("2", "1"), ("4", "3"), ("6", "5")].into_iter().zip(["2", "4", "6"].into_iter().zip(windings)) {
            b.wire(1, &[(breaker, from), (contactor, to)]);
            b.wire(1, &[(contactor, load), (motor, winding)]);
        }
        let switch = b.place(2, K::Sel);
        let (arrow, at) = (b.arrow(2, "L1"), b.point((switch, "13")));
        b.line(2, arrow, at);
        b.wire(2, &[(switch, "14"), (contactor, "A1")]);
        let (arrow, at) = (b.arrow(2, "N"), b.point((contactor, "A2")));
        b.line(2, arrow, at);
        switches.push(switch);
    }
    let mut t = Tried::of(&b.finish());
    t.press(switches[0]);
    t.run.advance(1_500);
    assert_eq!(t.state(motor), State::Turning { forward: true, speed: 1.0 });
    t.press(switches[0]);
    t.run.advance(1_500);
    assert!(!t.turns(motor));
    t.press(switches[1]);
    t.run.advance(1_500);
    assert_eq!(t.state(motor), State::Turning { forward: false, speed: 1.0 });
    t.press(switches[0]);
    t.run.advance(100);
    assert_eq!(t.state(breaker), State::Tripped);
    assert!(matches!(t.what(breaker)[..], [What::Tripped(Trip::Short { rated: 6.0, .. })]), "{:?}", t.run.notices());
}

/// An output of a PLC pulls a contactor in, whose contact comes back to an input; a PNP sensor is on the next one.
#[test]
fn a_plc_output_pulls_a_contactor_in_and_its_inputs_read_the_contact_and_a_sensor() {
    let mut b = Board::new();
    b.dc_24v();
    let rows = "1;signal;0\n2;signal;1\nM;common;0-1\nL+;supply in;0-1;A";
    let outputs = b.slot("-A1", plc_card(&[(Signal::DigitalOut(DigitalSignal::Dc24v), 2)]), rows);
    let inputs = b.slot("-A2", plc_card(&[(Signal::DigitalIn(DigitalSignal::Dc24v), 2)]), rows);
    b.channels(1, outputs);
    b.channels(2, inputs);
    for (page, slot) in [(1, outputs), (2, inputs)] {
        b.arrow_to(page, "24V", (slot, "L+"));
        b.arrow_to(page, "0V", (slot, "M"));
    }
    let contactor = b.place(1, K::Coil);
    b.set(contactor, |t| {
        let control = Control { voltage: volts(24.0, Current::Dc), power: Some(Watts(2.4)) };
        *t = DeviceType::Switching(Switching { operator: Operator::Coil(control), ..Default::default() });
    });
    b.wire(1, &[(outputs, "1"), (contactor, "A1")]);
    b.arrow_to(1, "0V", (contactor, "A2"));
    let contact = b.add(2, K::No, contactor);
    let (arrow, input) = (b.arrow(2, "24V"), b.point((inputs, "1")));
    b.line(2, arrow, contact[0]);
    b.line(2, contact[1], input);
    let sensor = b.place(2, K::Prox3);
    b.arrow_to(2, "24V", (sensor, "1"));
    b.arrow_to(2, "0V", (sensor, "3"));
    b.wire(2, &[(sensor, "4"), (inputs, "2")]);

    let mut t = Tried::of(&b.finish());
    let (outputs, inputs, sensor) = (t.part(outputs), t.part(inputs), t.part(sensor));
    let reads = |t: &Tried| [0, 1].map(|n| t.run.input(inputs, n));
    t.run.advance(100);
    assert_eq!((t.state(contactor), reads(&t)), (State::Off, [Some(false); 2]));
    t.act(Act::Output { device: outputs, channel: 0, on: true });
    t.run.advance(100);
    assert_eq!((t.state(contactor), reads(&t)), (State::PulledIn, [Some(true), Some(false)]));
    t.act(Act::Sense { device: sensor, on: true });
    t.run.advance(100);
    assert_eq!(reads(&t), [Some(true); 2]);
    assert!(t.run.notices().is_empty(), "{:?}", t.run.notices());
    t.act(Act::Lose(Source::Mains(0)));
    t.run.advance(100);
    assert_eq!((t.state(contactor), reads(&t)), (State::Off, [Some(false); 2]));
}

#[test]
fn a_relay_output_switches_what_its_common_is_fed_with() {
    let mut b = Board::new();
    b.incoming();
    let slot = b.slot("-A1", plc_card(&[(Signal::DigitalOut(DigitalSignal::Relay), 1)]), "1;signal;0\nC;common;0");
    b.channels(1, slot);
    let lamp = b.place(1, K::Lamp);
    b.arrow_to(1, "L1", (slot, "C"));
    b.wire(1, &[(slot, "1"), (lamp, "X1")]);
    b.arrow_to(1, "N", (lamp, "X2"));
    let mut t = Tried::of(&b.finish());
    let device = t.part(slot);
    assert_eq!(t.state(lamp), State::Off);
    t.act(Act::Output { device, channel: 0, on: true });
    t.run.advance(100);
    assert_eq!(t.state(lamp), State::Lit);
}

/// The common of an input on 24V: an NPN sensor works it by the minus.
#[test]
fn an_input_with_its_common_on_the_plus_reads_an_npn_sensor() {
    let mut b = Board::new();
    b.dc_24v();
    let slot = b.slot("-A1", plc_card(&[(Signal::DigitalIn(DigitalSignal::Dc24v), 1)]), "1;signal;0\nC;common;0");
    b.channels(1, slot);
    b.arrow_to(1, "24V", (slot, "C"));
    let sensor = b.place(1, K::Prox3);
    b.set(sensor, |t| {
        let DeviceType::Sensor(s) = t else { panic!("a sensor") };
        s.output = devices::Output::Npn;
    });
    b.arrow_to(1, "24V", (sensor, "1"));
    b.arrow_to(1, "0V", (sensor, "3"));
    b.wire(1, &[(sensor, "4"), (slot, "1")]);
    let mut t = Tried::of(&b.finish());
    let (slot, device) = (t.part(slot), t.part(sensor));
    t.run.advance(100);
    assert_eq!(t.run.input(slot, 0), Some(false));
    t.act(Act::Sense { device, on: true });
    t.run.advance(100);
    assert_eq!(t.run.input(slot, 0), Some(true));
}
