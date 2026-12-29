//! Analogue signals read from their drawing: transmitters, thermometers and the channels of a PLC they are wired to.

use ecad_electrical::circuits::simulation::model::{Feed, Figures, Names, Part, Rated, ReadsAt, Thing, Transmitter, Wired};
use ecad_electrical::circuits::simulation::names::Named;
use ecad_electrical::circuits::simulation::page::{Index, Laid};
use ecad_electrical::circuits::simulation::run::{About, Act, Run, State};
use ecad_electrical::circuits::simulation::signals::Span;
use ecad_model::objects::devices::{Output, Sensor};
use ecad_model::objects::plc::{AnalogSignal as S, DigitalSignal, Signal};
use ecad_model::objects::signal_range::SignalRange;
use ecad_model::{ChannelRole, Polarity};

use super::plc::card;
use super::*;

/// The point `role` of channel `i` of slot `c`.
pub(crate) fn channel(b: &Board, c: DeviceId, i: u16, role: ChannelRole) -> ConnectionPointId {
    let mut points = b.doc().connection_points_of(c);
    points.find(|(_, x)| x.key.as_ref().and_then(|k| k.channel()) == Some((i, role))).unwrap_or_else(|| panic!("no {role:?} of {i}")).0
}

fn give(b: &mut Board, sensor: DeviceId, signal: Option<Signal>, range: &str) {
    let range = Some(SignalRange::parse(range).unwrap()).filter(|r| !r.is_empty());
    b.set(sensor, |t| {
        let DeviceType::Sensor(s) = t else { panic!("a sensor") };
        **s = Sensor { signal, range, supply: volts(24.0, Current::Dc).filter(|_| s.output == Output::Signal), ..(**s).clone() };
    });
}

/// Symbol `key` that gives `signal` over `range`.
fn sensor(b: &mut Board, key: K, signal: S, range: &str) -> DeviceId {
    let c = b.place(1, key);
    give(b, c, Some(Signal::AnalogIn(signal)), range);
    c
}

const ROWS: &str = "M;common;0-1\nL+;supply in;0-1;A";

/// A slot of two channels for `signal`, fed with 24 V.
pub(crate) fn slot(b: &mut Board, tag: &str, signal: Signal) -> DeviceId {
    let c = b.slot(tag, card(&[(signal, 2)]), ROWS);
    b.channels(1, c);
    b.arrow_to(1, "24V", (c, "L+"));
    b.arrow_to(1, "0V", (c, "M"));
    c
}

/// A drawing tried, its things by their names.
struct Tried {
    t: Tested,
    names: Named,
    run: Run,
}

impl Tried {
    fn of(mut b: Board) -> Tried {
        b.dc_24v();
        let t = Tested::of(b);
        let mut run = Run::new(t.read.circuit.clone(), Figures::default());
        run.advance(20);
        Tried { names: Named::of(&t.doc, &t.read), run, t }
    }

    fn part(&self, c: DeviceId) -> Part {
        Part(self.t.read.devices_of(c)[0])
    }

    fn set(&mut self, thing: Thing, to: f64) {
        self.run.act(Act::Set { thing, to }).unwrap();
        self.run.advance(20);
    }

    fn input(&self, c: DeviceId, channel: u32) -> String {
        self.run.value(Thing::Input(self.part(c), channel)).unwrap().to_string()
    }

    fn says(&self, c: DeviceId) -> Vec<String> {
        let part = self.part(c);
        self.run.notices().iter().filter(|n| n.about == About::Device(part)).map(|n| n.what.to_string()).collect()
    }

    #[track_caller]
    fn is_quiet(&self) {
        assert!(self.run.notices().is_empty(), "{:?}", self.run.notices());
    }
}

/// A transmitter with two wires from 24V, or from the supply the channel gives, into an input for `signal`.
fn two_wires(signal: S, at: ChannelRole, [first, last]: [&'static str; 2], by_channel: bool) -> (Tried, DeviceId, DeviceId) {
    let mut b = Board::new();
    let tx = sensor(&mut b, K::Pressuretx, S::Current4To20, "0..10 bar");
    let ai = slot(&mut b, "-A1", Signal::AnalogIn(signal));
    if by_channel {
        let (from, to) = (channel(&b, ai, 0, ChannelRole::SensorSupply), b.point((tx, first)));
        b.line(1, from, to);
    } else {
        b.arrow_to(1, "24V", (tx, first));
    }
    let (from, to) = (b.point((tx, last)), channel(&b, ai, 0, at));
    b.line(1, from, to);
    (Tried::of(b), tx, ai)
}

#[test]
fn a_transmitter_with_two_wires_on_an_input() {
    for by_channel in [false, true] {
        let (mut x, tx, ai) = two_wires(S::Current4To20, ChannelRole::CurrentPlus, ["+", "-"], by_channel);
        let ends = ["+", "-"].map(|l| x.t.at((tx, l)));
        let feed = Feed { ends, rated: Rated { volts: Some(24.0), dc: Some(true), amps: None } };
        let takes = Span { low: 0.0, high: 10.0, unit: Some(ecad_model::objects::signal_range::EngineeringUnit::Bar) };
        assert_eq!(x.t.one(tx).kind, Some(Kind::Transmitter(Transmitter { signal: S::Current4To20, takes, wired: Wired::Loop(feed) })));
        assert!(x.t.one(ai).unknown.is_empty(), "{:?}", x.t.one(ai).unknown);
        x.is_quiet();
        x.set(Thing::Part(x.part(tx)), 2.5);
        assert_eq!(x.input(ai, 0), "8 mA", "from the channel: {by_channel}");
        assert_eq!(x.names.find("-A1:AI0"), Some(Thing::Input(x.part(ai), 0)));
        assert_eq!(x.names.name(Thing::Input(x.part(ai), 0)), "-A1:AI0");
        x.is_quiet();

        // The value stands beside the channel and the sensor on the page.
        let laid = Laid::of(&x.t.doc, &x.t.read, &Index::of(&x.t.doc, &x.t.read), PageId(1), &[]);
        let symbols = laid.symbols(&x.run);
        let of_tx = symbols.iter().find(|s| s.part == x.part(tx)).unwrap();
        assert_eq!((of_tx.text.as_deref(), of_tx.grey), (Some("2.5 bar"), false));
        let channels: Vec<_> = symbols.iter().filter(|s| s.part == x.part(ai)).flat_map(|s| &s.channels).collect();
        assert_eq!(
            channels.iter().map(|c| (c.number, c.output, c.text.as_deref())).collect::<Vec<_>>(),
            [(0, false, Some("8 mA")), (1, false, Some("0 mA"))]
        );
    }
}

#[test]
fn a_transmitter_the_wrong_way_round_is_told_there_and_at_the_input() {
    for (ends, swapped) in [(["+", "-"], false), (["-", "+"], true)] {
        let (x, tx, ai) = two_wires(S::Current4To20, ChannelRole::CurrentPlus, ends, false);
        assert_eq!(x.says(tx).iter().any(|s| s == "plus and minus are the wrong way round"), swapped, "{:?}", x.says(tx));
        assert_eq!(x.says(ai).len(), usize::from(swapped), "{:?}", x.says(ai));
    }
}

#[test]
fn a_transmitter_on_an_input_for_a_voltage() {
    let (x, _, ai) = two_wires(S::Voltage0To10, ChannelRole::VoltagePlus, ["+", "-"], false);
    assert!(x.says(ai)[0].contains("is for 0..10 V, and what it is wired to gives 4..20 mA"), "{:?}", x.says(ai));
    // At the point for a current, which that channel does not read.
    let (x, _, ai) = two_wires(S::Voltage0To10, ChannelRole::CurrentPlus, ["+", "-"], false);
    assert_eq!(x.says(ai), ["input 0 is for 0..10 V, and is wired at its point for another signal"]);
}

#[test]
fn a_transmitter_with_a_supply_of_its_own_and_an_output_of_a_plc() {
    let mut b = Board::new();
    let gas = sensor(&mut b, K::Gastx, S::Voltage0To10, "0..100 %");
    let ai = slot(&mut b, "-A1", Signal::AnalogIn(S::Voltage0To10));
    let ao = slot(&mut b, "-A2", Signal::AnalogOut(S::Voltage0To10));
    b.arrow_to(1, "24V", (gas, "+"));
    b.arrow_to(1, "0V", (gas, "-"));
    let (from, to) = (b.point((gas, "S")), channel(&b, ai, 0, ChannelRole::VoltagePlus));
    b.line(1, from, to);
    for (out, into) in [(ChannelRole::Plus, ChannelRole::VoltagePlus), (ChannelRole::Minus, ChannelRole::VoltageMinus)] {
        let (from, to) = (channel(&b, ao, 1, out), channel(&b, ai, 1, into));
        b.line(1, from, to);
    }
    let mut x = Tried::of(b);
    x.is_quiet();
    let Some(Kind::Transmitter(made)) = &x.t.one(gas).kind else { panic!("{:?}", x.t.one(gas)) };
    let ends = ["S", "-"].map(|l| x.t.at((gas, l)));
    assert!(matches!(made.wired, Wired::Fed { ends: is, .. } if is == ends), "{made:?}");
    x.set(Thing::Part(x.part(gas)), 40.0);
    x.set(Thing::Output(x.part(ao), 1), 6.5);
    assert_eq!((x.input(ai, 0).as_str(), x.input(ai, 1).as_str()), ("4 V", "6.5 V"));
    assert_eq!(x.names.find("-A2:AO1"), Some(Thing::Output(x.part(ao), 1)));
    x.is_quiet();
}

#[test]
fn a_thermocouple_and_a_resistance_thermometer() {
    let mut b = Board::new();
    let couple = b.place(1, K::Tc);
    give(&mut b, couple, Some(Signal::AnalogIn(S::ThermocoupleK)), "0..600 °C");
    let resistance = sensor(&mut b, K::Rtd3, S::Pt100, "");
    let [tc, rtd] = [("-A1", S::ThermocoupleK), ("-A2", S::Pt100)].map(|(tag, s)| slot(&mut b, tag, Signal::AnalogIn(s)));
    for (label, role) in [("+", ChannelRole::Plus), ("-", ChannelRole::Minus)] {
        let (from, to) = (b.point((couple, label)), channel(&b, tc, 0, role));
        b.line(1, from, to);
    }
    for (label, role) in [("1", ChannelRole::CurrentPlus), ("2", ChannelRole::SenseMinus), ("3", ChannelRole::CurrentMinus)] {
        let (from, to) = (b.point((resistance, label)), channel(&b, rtd, 0, role));
        b.line(1, from, to);
    }
    let mut x = Tried::of(b);
    x.is_quiet();
    x.set(Thing::Part(x.part(couple)), 350.0);
    x.set(Thing::Part(x.part(resistance)), 21.5);
    assert_eq!((x.input(tc, 0).as_str(), x.input(rtd, 0).as_str()), ("350 °C", "21.5 °C"));
    let (at, input) = (x.t.at((resistance, "2")), x.part(rtd));
    let wire = x.t.read.circuit.wires.iter().find(|w| w.ends.contains(&at)).unwrap().id;
    x.run.act(Act::Cut(wire)).unwrap();
    assert_eq!((x.input(rtd, 0).as_str(), x.says(rtd).len()), ("no value", 1));
    let Some(Kind::Card(made)) = &x.t.read.circuit.devices[input.0].kind else { panic!("a card") };
    assert!(matches!(&made.value_inputs[0].at, ReadsAt::Thermometer(p) if p.points.len() == 4));
}

#[test]
fn what_cannot_be_told_of_a_signal_is_not_known() {
    let mut b = Board::new();
    let analogue = |s: S| Some(Signal::AnalogIn(s));
    let cases = [
        // No signal is typed on either, or one of the person's own.
        (K::Pressuretx, None, Unknown::Signal),
        (K::Tc, None, Unknown::Signal),
        (K::Pressuretx, analogue(S::Custom("0..50 mV".parse().unwrap())), Unknown::Signal),
        // A voltage from two points that are its supply already.
        (K::Pressuretx, analogue(S::Voltage0To10), Unknown::Points),
        (K::Pressuretx, Some(Signal::IoLink), Unknown::NotTried),
    ];
    let cases = cases.map(|(key, signal, unknown)| {
        let c = b.place(1, key);
        give(&mut b, c, signal, "");
        (c, unknown)
    });
    // Nothing marks which points are its supply.
    let plain = sensor(&mut b, K::Gastx, S::Current4To20, "");
    b.edit(move |p| p.connection_points.values_mut().filter(|x| x.device() == Some(plain)).for_each(|x| x.polarity = None));
    let ports = b.slot("-A8", card(&[(Signal::IoLink, 2)]), "");
    let mixed = b.slot("-A9", card(&[(Signal::DigitalIn(DigitalSignal::Dc24v), 1), (Signal::IoLink, 1)]), "M;common;0\nL+;supply in;0;A");
    for c in [ports, mixed] {
        b.channels(1, c);
    }
    let t = Tested::of(b);
    for (c, unknown) in cases.into_iter().chain([(plain, Unknown::Points), (ports, Unknown::NotTried)]) {
        assert_eq!((t.one(c).kind.clone(), t.one(c).unknown.as_slice()), (None, [unknown].as_slice()));
    }
    assert!(matches!(t.one(mixed).kind, Some(Kind::Card(_))) && t.one(mixed).unknown == [Unknown::NotTried], "{:?}", t.one(mixed));
    let said = Unknown::NotTried.to_string();
    assert!(said.contains("IO-Link") && said.contains("needs no change") && !said.contains("symbol"), "{said}");
}

/// A signal of four points: a supply marked + and -, and two outputs marked so too.
#[test]
fn a_signal_with_two_points_of_its_own() {
    let mut b = Board::new();
    let tx = sensor(&mut b, K::Gastx, S::Current4To20, "");
    let extra = b.add(1, K::Lamp, tx);
    let (first, second) = (extra[0], extra[1]);
    let s = b.point((tx, "S"));
    b.edit(move |p| {
        for (t, polarity) in [(first, Polarity::Plus), (second, Polarity::Minus)] {
            let x = p.connection_points.get_mut(&t).unwrap();
            (x.polarity, x.role) = (Some(polarity), Some(ecad_model::PointRole::Output));
        }
        p.connection_points.get_mut(&s).unwrap().protective_earth = true;
    });
    let t = Tested::of(b);
    let Some(Kind::Transmitter(made)) = &t.one(tx).kind else { panic!("{:?}", t.one(tx)) };
    let ends = [first, second].map(|x| t.read.point_of(x).unwrap());
    assert!(matches!(made.wired, Wired::Fed { feed, ends: is } if is == ends && feed.ends == ["+", "-"].map(|l| t.at((tx, l)))), "{made:?}");
}

#[test]
fn a_signal_to_a_device_nobody_knows_is_no_fault() {
    let mut b = Board::new();
    let ao = slot(&mut b, "-A1", Signal::AnalogOut(S::Voltage0To10));
    let drive = b.place(1, K::Lamp);
    b.set(drive, |t| *t = DeviceType::General);
    for (role, label) in [(ChannelRole::Plus, "X1"), (ChannelRole::Minus, "X2")] {
        let (from, to) = (channel(&b, ao, 0, role), b.point((drive, label)));
        b.line(1, from, to);
    }
    let mut x = Tried::of(b);
    x.set(Thing::Output(x.part(ao), 0), 5.0);
    x.is_quiet();
    assert_eq!(x.run.state(x.part(ao)), Some(State::On));
    let wire = x.t.read.circuit.wires.iter().find(|w| w.ends.contains(&x.t.at((drive, "X1")))).unwrap().id;
    x.run.act(Act::Cut(wire)).unwrap();
    assert_eq!(x.says(ao), ["the signal of channel 0 goes nowhere: nothing leads from its one point back to the other"]);
}
