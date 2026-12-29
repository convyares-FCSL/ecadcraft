//! Devices with more than one function, and drives.

use ecad_electrical::circuits::simulation::model::{Hand, Kind, Names, Part, Releases, Thing, Unknown};
use ecad_electrical::circuits::simulation::names::Named;
use ecad_electrical::circuits::simulation::run::{Act, State, Trip, What};
use ecad_electrical::circuits::simulation::script::{Drawing, Given};
use ecad_electrical::circuits::simulation::setup::kinds::{KindName, can_be, proposal};
use ecad_electrical::circuits::simulation::setup::{GivenSetup, Place, Setup};
use ecad_electrical::symbols::StarterKey as K;
use ecad_model::objects::plc::{AnalogSignal, Signal};
use ecad_model::{ChannelRole, DeviceId, Document};
use serde_json::{Value, json};

use super::grey::Tried;
use super::reader::{
    Board,
    values::{channel, slot},
};

/// The parts of a device by their names on the drawing.
fn named(t: &Tried, doc: &Document, name: &str) -> Part {
    let Some(Thing::Part(part)) = Named::of(doc, &t.read).find(name) else { panic!("nothing is called {name}") };
    part
}

fn state(t: &Tried, part: Part) -> State {
    t.run.state(part).unwrap()
}

fn says(t: &Tried, part: Part) -> Vec<What> {
    use ecad_electrical::circuits::simulation::run::About;
    t.run.notices().iter().filter(|n| n.about == About::Device(part)).map(|n| n.what).collect()
}

#[test]
fn a_push_button_with_a_lamp_in_it_is_both() {
    // Whichever is drawn first, and so whichever the device is stored as.
    for lamp_first in [false, true] {
        let mut b = Board::new();
        b.dc_24v();
        let button = if lamp_first {
            let c = b.place(1, K::Lamp);
            b.add(1, K::Pbno, c);
            c
        } else {
            let c = b.place(1, K::Pbno);
            b.add(1, K::Lamp, c);
            c
        };
        let coil = b.place(1, K::Coil);
        let holds = b.add(1, K::No, coil);
        b.arrow_to(1, "24V", (button, "13"));
        b.wire(1, &[(button, "14"), (coil, "A1")]);
        b.arrow_to(1, "0V", (coil, "A2"));
        let (x1, arrow) = (b.point((button, "X1")), b.arrow(1, "24V"));
        b.line(1, arrow, holds[0]);
        b.line(1, holds[1], x1);
        b.arrow_to(1, "0V", (button, "X2"));
        let doc = b.finish();
        let mut t = Tried::of(&doc, "{}");
        let parts: Vec<Option<&str>> = t.read.devices_of(button).iter().map(|i| t.read.part_of(*i)).collect();
        assert_eq!(parts, [None, Some("X1/X2")], "{lamp_first}");
        let tag = Named::of(&doc, &t.read).name(Thing::Part(Part(t.read.devices_of(button)[0])));
        let (push, lamp) = (named(&t, &doc, &tag), named(&t, &doc, &format!("{tag}:X1/X2")));
        assert_eq!(t.read.circuit.devices[push.0].kind, Some(Kind::Hand(Hand::SpringsBack)));
        assert!(t.read.circuit.not_known.is_empty() && t.behind().is_empty());
        assert_eq!((state(&t, push), state(&t, lamp)), (State::Off, State::Off));
        t.run.act(Act::Press(push)).unwrap();
        t.run.advance(100);
        assert_eq!((state(&t, push), t.state(coil), state(&t, lamp)), (State::On, State::PulledIn, State::Lit));
        assert!(t.run.act(Act::Press(lamp)).is_err(), "the lamp is not pressed");
        t.run.act(Act::LetGo(push)).unwrap();
        t.run.advance(100);
        assert_eq!(state(&t, lamp), State::Off);
    }
}

/// What is not said of the lamp of a contactor is not taken from its coil.
#[test]
fn a_further_function_has_no_figures_of_another() {
    use ecad_model::geometry::units::{Current, RatedVoltage, Volts};
    use ecad_model::objects::devices::Operator;
    let mut b = Board::new();
    let coil = b.place(1, K::Coil);
    b.add(1, K::Lamp, coil);
    b.set(coil, |t| {
        let ecad_model::DeviceType::Switching(s) = t else { panic!("a coil") };
        let Operator::Coil(k) = &mut s.operator else { panic!("a coil") };
        k.voltage = Some(RatedVoltage { volts: Volts(230.0), current: Current::Ac });
    });
    let t = Tried::of(&b.finish(), "{}");
    let [own, lamp] = t.read.devices_of(coil) else { panic!("two parts") };
    let devices = &t.read.circuit.devices;
    let (Some(Kind::Coil(own)), Some(Kind::Load(lamp_of))) = (&devices[*own].kind, &devices[*lamp].kind) else { panic!("{devices:?}") };
    assert_eq!((own.rated.volts, lamp_of.rated.volts), (Some(230.0), None));
    assert!(devices[*lamp].unknown.contains(&Unknown::Volts));
}

/// An emergency stop and a reset button of the project's own, each with a lamp: on a safety circuit of one contactor.
fn with_lamps() -> (Document, [DeviceId; 2], DeviceId) {
    let mut b = Board::new();
    b.dc_24v();
    let stop = b.own(1, "estop_lamp", &["11", "12", "21", "22", "X1", "X2"]);
    let reset = b.own(1, "reset_lamp", &["13", "14", "X1", "X2"]);
    let coil = b.place(1, K::Coil);
    let holds = b.add(1, K::No, coil);
    b.arrow_to(1, "24V", (stop, "11"));
    b.wire(1, &[(stop, "12"), (reset, "13")]);
    b.wire(1, &[(reset, "14"), (coil, "A1")]);
    let [s12, a1] = [(stop, "12"), (coil, "A1")].map(|at| b.point(at));
    b.line(1, s12, holds[0]);
    b.line(1, holds[1], a1);
    b.wire(1, &[(coil, "A1"), (reset, "X1")]);
    b.arrow_to(1, "24V", (stop, "X1"));
    for at in [(coil, "A2"), (reset, "X2"), (stop, "X2")] {
        b.arrow_to(1, "0V", at);
    }
    (b.finish(), [stop, reset], coil)
}

#[test]
fn a_kind_is_given_with_its_further_functions() {
    let (doc, [stop, reset], coil) = with_lamps();
    // What the marks say is proposed: the lamps too.
    let form = |c: DeviceId, is: KindName| proposal(&doc, c, is).unwrap().to_value();
    assert_eq!((can_be(&doc, stop)[0], can_be(&doc, reset)[0]), (KindName::Switch, KindName::Button));
    let lamp = json!([{"is": "lamp", "points": ["X1", "X2"]}]);
    let given = json!({"kinds": [form(stop, KindName::Switch), form(reset, KindName::Button)]});
    assert_eq!((&given["kinds"][0]["also"], &given["kinds"][1]["also"]), (&lamp, &lamp), "{given}");
    // A form that is read and written is the same form.
    let setup = Setup::from_json(&given.to_string()).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&setup.to_json().unwrap()).unwrap(), given);

    let mut t = Tried::of(&doc, &given.to_string());
    let names = Named::of(&doc, &t.read);
    let part = |t: &Tried, c: DeviceId, i: usize| Part(t.read.devices_of(c)[i]);
    assert!(names.name(Thing::Part(part(&t, stop, 1))).ends_with(":X1/X2"));
    let (stop, stop_lamp, reset, reset_lamp) = (part(&t, stop, 0), part(&t, stop, 1), part(&t, reset, 0), part(&t, reset, 1));
    assert_eq!((state(&t, stop_lamp), state(&t, reset_lamp)), (State::Lit, State::Off));
    for act in [Act::Press(reset), Act::LetGo(reset)] {
        t.run.act(act).unwrap();
        t.run.advance(100);
    }
    assert_eq!((t.state(coil), state(&t, reset_lamp)), (State::PulledIn, State::Lit));
    // The emergency stop stays when it is let go, and turning it brings nothing back by itself.
    for act in [Act::Press(stop), Act::LetGo(stop)] {
        t.run.act(act).unwrap();
        t.run.advance(100);
    }
    assert_eq!((state(&t, stop), t.state(coil), state(&t, reset_lamp)), (State::On, State::Off, State::Off));
    t.run.act(Act::Press(stop)).unwrap();
    t.run.advance(100);
    assert_eq!((state(&t, stop), t.state(coil)), (State::Off, State::Off));

    // The names are those of a test.
    let tag = names.name(Thing::Part(reset_lamp));
    let test = json!({"format": "ecad-test/1", "test": "the lamp", "steps": [
        {"do": "press", "what": tag.replace(":X1/X2", "")}, {"check": tag, "is": "on", "within_ms": 200}]});
    let test: Given = serde_json::from_value(test).unwrap();
    let setup: GivenSetup = serde_json::from_value(given).unwrap();
    assert!(test.begin(&mut Drawing::new(&doc, None), &setup).unwrap().run_to_end().passed);
}

#[test]
fn what_is_wrong_with_a_further_function_is_said_with_its_place() {
    let read = |also: Value| {
        let setup = json!({"kinds": [{"device": "-S1", "is": "button", "ways": [{"pole": "no", "points": ["13", "14"]}], "also": also}]});
        Setup::from_json(&setup.to_string()).unwrap_err().to_string()
    };
    assert_eq!(read(json!([{"is": "lamp"}])), "setup, kinds 1: \"also\" 1: \"points\" is missing: the points it lies between");
    assert!(read(json!([{"is": "lamp", "points": ["X1", "X2"], "device": "-S2"}])).contains("\"also\" 1: \"device\" does not belong here"));
    assert!(read(json!([{"is": "lamp", "points": ["X1", "X2"], "also": []}])).contains("\"also\" 1: \"also\" does not belong here"));
    assert!(read(json!([{"is": "sensor"}])).contains("\"also\" 1: \"ways\" is missing"));
    assert!(read(json!([{"is": "shunt_release", "coil": ["C1", "C2"]}])).contains("trips the breaker it is in"));
    assert!(read(json!("a lamp")).contains("\"also\" is to be a list of further functions"));
}

/// A motor breaker with a lamp behind it, and a coil in it on 24 V behind a button.
fn with_release(built_in: bool) -> (Document, DeviceId, DeviceId, DeviceId) {
    let mut b = Board::new();
    b.dc_24v();
    let breaker = if built_in {
        let c = b.place(1, K::Mcb1);
        b.add(1, K::Coil, c);
        c
    } else {
        b.own(1, "mpcb_release", &["1", "2", "A1", "A2"])
    };
    let (button, lamp) = (b.place(1, K::Pbno), b.place(1, K::Lamp));
    b.arrow_to(1, "24V", (breaker, "1"));
    b.wire(1, &[(breaker, "2"), (lamp, "X1")]);
    b.arrow_to(1, "24V", (button, "13"));
    b.wire(1, &[(button, "14"), (breaker, "A1")]);
    b.arrow_to(1, "0V", (breaker, "A2"));
    b.arrow_to(1, "0V", (lamp, "X2"));
    (b.finish(), breaker, button, lamp)
}

#[test]
fn a_release_trips_the_breaker_it_is_in() {
    let given = |symbol: Option<&str>, device: &str, is: &str| {
        let mut kind = json!({"is": "breaker", "ways": [{"pole": "no", "points": ["1", "2"], "power": true}], "rated_amps": 6,
            "also": [{"is": is, "coil": ["A1", "A2"], "voltage": "24 V DC", "watts": 5}]});
        match symbol {
            Some(symbol) => kind["symbol"] = symbol.into(),
            None => kind["device"] = device.into(),
        }
        json!({"kinds": [kind]}).to_string()
    };
    for built_in in [false, true] {
        let (doc, breaker, button, lamp) = with_release(built_in);
        let plain = Tried::of(&doc, "{}");
        let parts = plain.read.devices_of(breaker).to_vec();
        if built_in {
            // The drawing does not say which of the two it is.
            assert_eq!(parts.len(), 2);
            assert_eq!(plain.read.circuit.devices[parts[1]].unknown, [Unknown::Release]);
            assert_eq!(plain.state(lamp), State::Lit, "the breaker is one all the same");
        }
        let tag = Named::of(&doc, &plain.read).name(Thing::Part(Part(parts[0])));
        let symbol = (!built_in).then_some("mpcb_release");

        let mut t = Tried::of(&doc, &given(symbol, &tag, "shunt_release"));
        let [main, release] = [0, 1].map(|i| Part(t.read.devices_of(breaker)[i]));
        let Some(Kind::Release(made)) = &t.read.circuit.devices[release.0].kind else { panic!("a release") };
        assert_eq!(made.trips, Releases::WithVoltage);
        assert_eq!((state(&t, main), t.state(lamp)), (State::On, State::Lit));
        t.act(Act::Press, button);
        assert_eq!((state(&t, main), state(&t, release), t.state(lamp)), (State::Tripped, State::PulledIn, State::Off));
        assert_eq!(says(&t, main), [What::Tripped(Trip::ByRelease)]);
        // It cannot be switched on against its release.
        t.run.act(Act::Switch { device: main, on: true }).unwrap();
        t.run.advance(100);
        assert_eq!(state(&t, main), State::Tripped);
        t.act(Act::LetGo, button);
        t.run.act(Act::Switch { device: main, on: true }).unwrap();
        t.run.advance(100);
        assert_eq!((state(&t, main), t.state(lamp)), (State::On, State::Lit));

        let mut t = Tried::of(&doc, &given(symbol, &tag, "undervoltage_release"));
        assert_eq!(state(&t, main), State::Tripped, "nothing holds it");
        t.act(Act::Press, button);
        t.run.act(Act::Switch { device: main, on: true }).unwrap();
        t.run.advance(100);
        assert_eq!(state(&t, main), State::On);
        t.act(Act::LetGo, button);
        assert_eq!(state(&t, main), State::Tripped);
    }
}

/// A guard switch with a coil that locks it, by built-in symbols.
#[test]
fn a_guard_switch_with_a_lock_is_worked_and_answers() {
    let mut b = Board::new();
    b.dc_24v();
    let guard = b.place(1, K::Interlocknc);
    b.add(1, K::Coil, guard);
    let lamp = b.place(1, K::Lamp);
    b.arrow_to(1, "24V", (guard, "11"));
    b.wire(1, &[(guard, "12"), (lamp, "X1")]);
    b.arrow_to(1, "24V", (guard, "A1"));
    b.arrow_to(1, "0V", (guard, "A2"));
    b.arrow_to(1, "0V", (lamp, "X2"));
    let mut t = Tried::of(&b.finish(), "{}");
    let [switch, lock] = [0, 1].map(|i| Part(t.read.devices_of(guard)[i]));
    assert_eq!((state(&t, lock), t.state(lamp)), (State::PulledIn, State::Lit));
    t.run.act(Act::Sense { device: switch, on: true }).unwrap();
    t.run.advance(100);
    assert_eq!(t.state(lamp), State::Off);
}

/// A timer block on a contactor has its coil: both work, and the current is counted once.
#[test]
fn a_timer_block_on_a_contactor_draws_nothing_of_its_own() {
    let mut b = Board::new();
    b.dc_24v();
    let k = b.own(1, "contactor_timer", &["A1", "A2", "13", "14", "57", "58"]);
    let lamps = [K::Lamp; 2].map(|key| b.place(1, key));
    let button = b.place(1, K::Pbno);
    b.arrow_to(1, "24V", (button, "13"));
    b.wire(1, &[(button, "14"), (k, "A1")]);
    for (lamp, [from, to]) in lamps.into_iter().zip([["13", "14"], ["57", "58"]]) {
        b.arrow_to(1, "24V", (k, from));
        b.wire(1, &[(k, to), (lamp, "X1")]);
        b.arrow_to(1, "0V", (lamp, "X2"));
    }
    b.arrow_to(1, "0V", (k, "A2"));
    let kind = json!({"kinds": [{"symbol": "contactor_timer", "is": "relay", "coil": ["A1", "A2"], "voltage": "24 V DC", "amps": 0.1,
        "ways": [{"pole": "no", "points": ["13", "14"]}],
        "also": [{"is": "timer", "coil": ["A1", "A2"], "timing": "on_delay", "time_ms": 500, "voltage": "24 V DC", "amps": 0.1,
                  "ways": [{"pole": "no", "points": ["57", "58"], "moves": "after_its_time"}]}]}]});
    let mut t = Tried::of(&b.finish(), &kind.to_string());
    t.act(Act::Press, button);
    let now = |t: &Tried| lamps.map(|h| t.state(h));
    assert_eq!(now(&t), [State::Lit, State::Off]);
    let drawn = t.run.way(t.part(button), 0).unwrap().amps();
    assert!((drawn - 0.1).abs() < 1e-3, "{drawn} A");
    t.run.advance(600);
    assert_eq!(now(&t), [State::Lit, State::Lit]);
}

// ---- A drive.

/// A drive on L1 to L3 with its motor behind a contactor, its enable and direction by buttons that stay, a safe stop, its speed from an
/// analogue output, and a lamp at its ready and at its fault contact.
struct Driven {
    doc: Document,
    drive: DeviceId,
    motor: DeviceId,
    /// One in each phase of its feed.
    breakers: [DeviceId; 3],
    /// Enable, direction and safe stop.
    switches: [DeviceId; 3],
    /// At the ready and at the fault contact.
    lamps: [DeviceId; 2],
    card: DeviceId,
    tag: String,
}

const DRIVE: [&str; 19] = ["L1", "L2", "L3", "U", "V", "W", "24", "EN", "RV", "STO+", "STO", "AI", "GND", "11", "14", "21", "24B", "X", "Y"];

fn drive() -> Driven {
    let mut b = Board::new();
    b.incoming();
    b.dc_24v();
    let drive = b.own(1, "vfd_own", &DRIVE);
    let breakers = ["L1", "L2", "L3"].map(|name| {
        let breaker = b.place(1, K::Mcb1);
        b.arrow_to(1, name, (breaker, "1"));
        b.wire(1, &[(breaker, "2"), (drive, name)]);
        breaker
    });
    let motor = b.place(1, K::Motor3);
    for (from, to) in [("U", "U1"), ("V", "V1"), ("W", "W1")] {
        b.wire(1, &[(drive, from), (motor, to)]);
    }
    let switches = [K::Sel; 3].map(|k| b.place(1, k));
    // The enable and the direction by the voltage of the panel, the safe stop by a contact alone.
    for (switch, to) in [(switches[0], "EN"), (switches[1], "RV")] {
        b.arrow_to(1, "24V", (switch, "13"));
        b.wire(1, &[(switch, "14"), (drive, to)]);
    }
    for (label, end) in [("STO+", "13"), ("STO", "14")] {
        b.wire(1, &[(switches[2], end), (drive, label)]);
    }
    b.arrow_to(1, "0V", (drive, "GND"));
    let lamps = [K::Lamp; 2].map(|k| b.place(1, k));
    for (lamp, [from, to]) in lamps.into_iter().zip([["11", "14"], ["21", "24B"]]) {
        b.arrow_to(1, "24V", (drive, from));
        b.wire(1, &[(drive, to), (lamp, "X1")]);
        b.arrow_to(1, "0V", (lamp, "X2"));
    }
    let card = slot(&mut b, "-A9", Signal::AnalogOut(AnalogSignal::Voltage0To10));
    for (role, label) in [(ChannelRole::Plus, "AI"), (ChannelRole::Minus, "GND")] {
        let (from, to) = (channel(&b, card, 0, role), b.point((drive, label)));
        b.line(1, from, to);
    }
    let doc = b.finish();
    let plain = Tried::of(&doc, "{}");
    let tag = plain.name(drive);
    Driven { doc, drive, motor, breakers, switches, lamps, card, tag }
}

fn kind_of_drive(tag: &str, change: impl FnOnce(&mut Value)) -> Value {
    let mut kind = json!({"device": tag, "is": "drive", "input": ["L1", "L2", "L3"], "output": ["U", "V", "W"], "voltage": "400 V AC",
        "enable": ["EN", "GND"], "direction": ["RV", "GND"], "safe_stop": ["STO+", "STO"], "speed_signal": ["AI", "GND"], "signal": "0..10 V",
        "up_ms": 2000, "down_ms": 1000,
        "ways": [{"pole": "no", "points": ["11", "14"]}, {"pole": "no", "points": ["21", "24B"], "moves": "on_trip"}]});
    change(&mut kind);
    json!({"kinds": [kind]})
}

impl Driven {
    fn tried(&self, change: impl FnOnce(&mut Value)) -> Tried {
        Tried::of(&self.doc, &kind_of_drive(&self.tag, change).to_string())
    }

    fn turns(&self, t: &Tried) -> f64 {
        match t.state(self.motor) {
            State::Turning { forward, speed } => (if forward { speed } else { -speed } * 100.0).round(),
            State::Off => 0.0,
            other => panic!("{other:?}"),
        }
    }

    /// Its speed is set to so many volts, and so much time passes.
    fn volts(&self, t: &mut Tried, to: f64) {
        let output = Thing::Output(t.part(self.card), 0);
        t.run.act(Act::Set { thing: output, to }).unwrap();
        t.run.advance(4_000);
    }
}

#[test]
fn a_drive_runs_its_motor_at_the_speed_it_is_set_to() {
    let d = drive();
    let mut t = d.tried(|_| {});
    let [enable, direction, safe] = d.switches;
    assert_eq!((t.state(d.drive), d.turns(&t)), (State::Off, 0.0));
    t.act(Act::Press, safe);
    assert_eq!(d.lamps.map(|h| t.state(h)), [State::Lit, State::Off], "it is ready");
    d.volts(&mut t, 5.0);
    assert_eq!(d.turns(&t), 0.0, "not without its enable");
    t.act(Act::Press, enable);
    // 2 s to full speed, so 1 s to half.
    assert!(d.turns(&t) > 0.0 && d.turns(&t) < 20.0, "{}", d.turns(&t));
    t.run.advance(1_000);
    assert_eq!(d.turns(&t), 50.0);
    d.volts(&mut t, 10.0);
    assert_eq!(d.turns(&t), 100.0);
    // Its current is that of the motor, shared over its phases.
    let [in_motor, in_drive] = [d.motor, d.drive].map(|c| t.run.drawn(t.part(c)).unwrap().amps);
    assert!(in_motor > 0.0 && (in_motor - in_drive).abs() < 0.01 * in_motor, "{in_motor} A and {in_drive} A");
    for breaker in d.breakers {
        let comes_in = t.run.way(t.part(breaker), 0).unwrap().amps();
        assert!((comes_in - in_motor).abs() < 0.02 * in_motor, "{comes_in} A come in for {in_motor} A");
    }
    // The other way round, by a stand.
    t.act(Act::Press, direction);
    assert!(d.turns(&t) > 80.0);
    t.run.advance(4_000);
    assert_eq!(d.turns(&t), -100.0);
    // Without its enable it runs down in its time.
    t.act(Act::Press, enable);
    t.run.advance(400);
    assert_eq!(d.turns(&t), -50.0);
    t.run.advance(600);
    assert_eq!((d.turns(&t), t.state(d.drive)), (0.0, State::Off));
    assert!(t.run.notices().is_empty(), "{:?}", t.run.notices());
}

#[test]
fn a_drive_does_not_start_again_by_itself_after_its_safe_stop() {
    let d = drive();
    let mut t = d.tried(|_| {});
    let [enable, _, safe] = d.switches;
    t.act(Act::Press, safe);
    t.act(Act::Press, enable);
    d.volts(&mut t, 10.0);
    assert_eq!(d.turns(&t), 100.0);
    t.act(Act::Press, safe);
    assert_eq!((t.state(d.drive), t.state(d.lamps[0])), (State::Off, State::Off), "at once, and it is not ready");
    t.run.advance(2_000);
    assert_eq!(d.turns(&t), 0.0);
    t.act(Act::Press, safe);
    t.run.advance(2_000);
    let part = t.part(d.drive);
    assert_eq!((d.turns(&t), says(&t, part)), (0.0, vec![What::WaitsForEnable]));
    t.act(Act::Press, enable);
    assert!(says(&t, part).is_empty());
    t.act(Act::Press, enable);
    t.run.advance(4_000);
    assert_eq!(d.turns(&t), 100.0);
    // A trip in the same way, with its fault contact.
    t.act(Act::Trip, d.drive);
    assert_eq!((t.state(d.drive), d.lamps.map(|h| t.state(h))), (State::Tripped, [State::Off, State::Lit]));
    t.act(Act::Reset, d.drive);
    t.run.advance(2_000);
    assert_eq!((d.turns(&t), says(&t, part)), (0.0, vec![What::WaitsForEnable]));
}

#[test]
fn a_drive_says_what_it_lacks() {
    let d = drive();
    let [enable, _, safe] = d.switches;
    // With no speed and no enable given it is a soft starter that runs as soon as it is fed.
    let soft = |kind: &mut Value| {
        let kind = kind.as_object_mut().unwrap();
        ["enable", "direction", "safe_stop", "speed_signal", "signal", "up_ms", "down_ms"].iter().for_each(|word| _ = kind.remove(*word));
    };
    let mut t = d.tried(soft);
    t.run.advance(2_000);
    assert_eq!(d.turns(&t), 100.0);
    let unknown = &t.read.circuit.devices[t.part(d.drive).0].unknown;
    assert!(unknown.contains(&Unknown::Enable) && unknown.contains(&Unknown::Time), "{unknown:?}");

    // A loop of 4 to 20 mA with nothing in it, and a phase that is lost.
    let mut t = d.tried(|kind| kind["signal"] = "4..20 mA".into());
    t.act(Act::Press, safe);
    t.act(Act::Press, enable);
    t.run.advance(2_000);
    let part = t.part(d.drive);
    assert_eq!((d.turns(&t), says(&t, part)), (0.0, vec![What::SpeedLost]));
    t.act(|device| Act::Switch { device, on: false }, d.breakers[1]);
    assert_eq!((t.state(d.drive), says(&t, part)), (State::Off, vec![What::PhaseMissing]));

    // Fixed at 30 %.
    let mut t = d.tried(|kind| {
        let kind = kind.as_object_mut().unwrap();
        ["speed_signal", "signal"].iter().for_each(|word| _ = kind.remove(*word));
        kind.insert("speed_percent".into(), 30.into());
    });
    t.act(Act::Press, safe);
    t.act(Act::Press, enable);
    t.run.advance(2_000);
    assert_eq!(d.turns(&t), 30.0);
}

#[test]
fn a_drive_that_is_given_wrong_is_refused() {
    let d = drive();
    let wrong = |change: fn(&mut Value)| Setup::from_json(&kind_of_drive(&d.tag, change).to_string()).unwrap_err().to_string();
    assert!(wrong(|k| k["output"] = json!(["U", "V"])).contains("three phases"));
    assert!(wrong(|k| _ = k.as_object_mut().unwrap().remove("signal")).contains("\"signal\" is missing"));
    assert!(wrong(|k| k["speed_percent"] = 50.into()).contains("\"speed_signal\" or \"speed_percent\""));
    assert!(wrong(|k| k["speed_percent"] = 150.into()).contains("to 100"));
    assert!(wrong(|k| k["signal"] = "Pt100".into()).contains("a current or a voltage"));
    // A place in a setup is told as one, beside its text.
    let setup = Setup::from_json(&kind_of_drive("-Z99", |_| {}).to_string()).unwrap();
    let wrongs = setup.wrongs(&mut Drawing::new(&d.doc, None));
    assert_eq!(wrongs.iter().map(|(at, _)| *at).collect::<Vec<_>>(), [Place::Kind(0)]);
    assert_eq!(Place::Start(1).to_string(), "start 2");
}
