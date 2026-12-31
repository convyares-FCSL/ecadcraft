//! Analogue signals: loops, voltages and thermometers, and what a faulty drawing does to them.

use ecad_model::objects::plc::AnalogSignal as S;
use ecad_model::objects::signal_range::SignalRange;
use ecad_simulation::model::{Probe, ReadsAt, Transmitter, ValueInput, ValueOutput, Wired};
use ecad_simulation::run::Refused;
use ecad_simulation::signals::Span;

use super::*;

impl Drawing {
    fn sensor(&mut self, signal: S, range: &str, wired: Wired) -> Part {
        let takes = Span::of_sensor(&signal, Some(&SignalRange::parse(range).unwrap())).unwrap();
        self.device(Some(Kind::Transmitter(Transmitter { signal, takes, wired })), &[])
    }

    fn two(&mut self, [a, b]: [&str; 2]) -> [Point; 2] {
        [self.point(a), self.point(b)]
    }

    fn probe(&mut self, points: &[&str], marked: bool) -> Probe {
        Probe { points: points.iter().map(|p| self.point(p)).collect(), marked }
    }

    /// A fed card with one analogue input, number 1.
    fn reads(&mut self, signal: S, at: ReadsAt) -> Part {
        let feed = self.feed("+", "-", 0.05);
        let input = ValueInput { channel: 1, signal, at, at_other_point: false };
        self.device(Some(Kind::Card(Card { feed: Some(feed), value_inputs: vec![input], ..Card::default() })), &[])
    }

    /// A fed card with one analogue output, number 0.
    pub(super) fn gives(&mut self, signal: S, ends: [&str; 2]) -> Part {
        let (feed, ends) = (self.feed("+", "-", 0.05), self.two(ends));
        let output = ValueOutput { channel: 0, signal, ends };
        self.device(Some(Kind::Card(Card { feed: Some(feed), value_outputs: vec![output], ..Card::default() })), &[])
    }
}

impl Bench {
    fn set(&mut self, thing: Thing, to: f64) {
        self.act(Act::Set { thing, to });
        self.run.advance(20);
    }

    fn value(&self, thing: Thing) -> Option<f64> {
        self.run.value(thing).unwrap().is
    }

    fn read(&self, card: Part) -> String {
        self.run.value(Thing::Input(card, 1)).unwrap().to_string()
    }

    /// What is said of a device, in words.
    fn says(&self, device: Part) -> Vec<String> {
        self.of(device).iter().map(ToString::to_string).collect()
    }
}

/// 24 V, a pressure transmitter with two wires (0..10 bar) and an input for 4 to 20 mA.
pub(in super::super) struct Loop {
    pub(in super::super) bench: Bench,
    pub(in super::super) sensor: Part,
    pub(in super::super) card: Part,
    /// From + to the transmitter, and from there to the input.
    pub(in super::super) wires: [WireId; 2],
}

fn a_loop_into(signal: S, is_reversed: bool) -> Loop {
    let mut d = Drawing::default();
    d.dc_24v();
    d.mark("B +", "B -");
    let feed = d.feed("B +", "B -", 0.0);
    let sensor = d.sensor(S::Current4To20, "0..10 bar", Wired::Loop(feed));
    let (first, last) = if is_reversed { ("B -", "B +") } else { ("B +", "B -") };
    let wires = [d.wire("+", first), d.wire(last, "I")];
    let ends = d.two(["I", "-"]);
    let card = d.reads(signal, ReadsAt::Ends(ends));
    let mut bench = d.tried();
    bench.run.advance(20);
    Loop { bench, sensor, card, wires }
}

pub(in super::super) fn a_loop() -> Loop {
    a_loop_into(S::Current4To20, false)
}

#[test]
fn a_transmitter_with_two_wires_is_fed_by_its_loop() {
    let Loop { bench: mut b, sensor, card, wires } = a_loop();
    let thing = Thing::Part(sensor);
    assert_eq!((b.value(thing), b.read(card).as_str(), b.state(sensor)), (Some(0.0), "4 mA", State::On));
    for (bar, reads) in [(2.5, "8 mA"), (10.0, "20 mA"), (0.0, "4 mA"), (5.0, "12 mA")] {
        b.set(thing, bar);
        assert_eq!((b.run.value(thing).unwrap().to_string(), b.read(card).as_str()), (format!("{bar} bar"), reads));
    }
    near(b.amps(wires[0]), 0.012);
    near(b.volts("I", "-"), 3.0);
    assert!(b.notices().is_empty(), "{:?}", b.notices());
}

/// 4 mA in the 250 ohms of an input is 1 V: how that is rounded, which other loops change, is not to be seen in the colour of the wire.
#[test]
fn the_wire_of_a_loop_at_its_low_end_is_live() {
    let mut dead = Vec::new();
    for loops in 1..=12_u8 {
        let mut d = Drawing::default();
        d.one_phase();
        d.supply_24v(["L", "N"], ["+", "-"], Some(5.0));
        d.lamp("+", "-", 24.0, Some(f64::from(loops) * 0.7));
        let sensors: Vec<(Part, String)> = (0..loops)
            .map(|n| {
                let input = format!("I{n}");
                let feed = d.feed("+", &input, 0.0);
                let sensor = d.sensor(S::Current4To20, "0..10 bar", Wired::Loop(feed));
                let ends = d.two([&input, "-"]);
                d.reads(S::Current4To20, ReadsAt::Ends(ends));
                (sensor, input)
            })
            .collect();
        let mut b = d.tried();
        b.run.advance(20);
        for bar in [0.0, 3.0, 7.0] {
            b.set(Thing::Part(sensors[0].0), bar);
            b.set(Thing::Part(sensors[0].0), 0.0);
            dead.extend(
                sensors
                    .iter()
                    .filter(|(_, input)| !b.is_live(input))
                    .map(|(_, input)| format!("{loops} loops, after {bar} bar: {input} at {:?} V", b.volts(input, "-"))),
            );
        }
        assert!(!b.is_live("-"), "what goes back has no voltage");
    }
    assert_eq!(dead, Vec::<String>::new());
}

#[test]
fn a_cut_wire_breaks_a_loop_and_mending_it_makes_it_whole() {
    for wire in [0, 1] {
        let Loop { bench: mut b, sensor, card, wires } = a_loop();
        b.set(Thing::Part(sensor), 5.0);
        b.act(Act::Cut(wires[wire]));
        b.run.advance(20);
        assert_eq!((b.state(sensor), b.read(card).as_str(), b.value(Thing::Part(sensor))), (State::Off, "0 mA", None));
        assert_eq!(b.run.set_to(Thing::Part(sensor)), Some(5.0), "what a person set stays");
        let says = b.says(card);
        // With the supply cut the sensor is still at the input; with the other wire nothing is.
        let why = ["does not have its supply", "a wire of its loop is broken"][wire];
        assert!(matches!(&says[..], [one] if one.contains(why)), "{says:?}");
        b.act(Act::MendWire(wires[wire]));
        b.run.advance(20);
        assert_eq!((b.read(card).as_str(), b.notices().len()), ("12 mA", 0), "{:?}", b.notices());
    }
}

#[test]
fn a_loop_with_plus_and_minus_swapped_reads_nothing() {
    let Loop { bench: b, sensor, card, .. } = a_loop_into(S::Current4To20, true);
    assert_eq!((b.state(sensor), b.of(sensor), b.of(card)), (State::Off, vec![What::Reversed], vec![What::NoSignal { channel: 1 }]));
}

#[test]
fn a_current_into_an_input_for_a_voltage_is_told() {
    let Loop { bench: b, sensor, card, .. } = a_loop_into(S::Voltage0To10, false);
    let says = b.says(card);
    assert!(
        says[0].contains("is for 0..10 V, and what it is wired to gives 4..20 mA") && says[1].contains("over its range of 0 to 10 V"),
        "{says:?}"
    );
    // It cannot get its 4 mA through a megohm.
    assert!(matches!(b.of(sensor)[..], [What::NotDriven { channel: None, .. }]), "{:?}", b.of(sensor));
    assert_eq!(b.state(card), State::On, "24 V do not break it");
    // Many steps change nothing: the loop stands still.
    let mut later = b.run.clone();
    later.advance(500);
    assert_eq!((later.solved(), later.notices()), (b.run.solved(), b.run.notices()));
}

#[test]
fn too_much_in_a_loop_leaves_less_than_its_current() {
    let mut d = Drawing::default();
    d.dc_24v();
    let feed = d.feed("+", "a", 0.0);
    let sensor = d.sensor(S::Current4To20, "0..10 bar", Wired::Loop(feed));
    // 1000 ohms in the loop: 14 V are left for them.
    d.load(Shows::Works, &["a", "I"], Rated { volts: Some(24.0), dc: None, amps: Some(0.024) });
    d.wire("I", "J");
    let ends = d.two(["J", "-"]);
    let card = d.reads(S::Current4To20, ReadsAt::Ends(ends));
    let mut b = d.tried();
    b.run.advance(20);
    assert_eq!((b.read(card).as_str(), b.of(sensor)), ("4 mA", Vec::new()));
    b.set(Thing::Part(sensor), 10.0);
    assert_eq!(b.read(card), "11.2 mA");
    assert!(matches!(b.of(sensor)[..], [What::NotDriven { milliamps, .. }] if (milliamps - 11.2).abs() < 0.01), "{:?}", b.of(sensor));
}

/// A transmitter with a supply of its own on an input for `signal`: its signal comes out at S.
pub(super) fn fed(signal: S) -> (Bench, [Part; 2], [WireId; 3]) {
    let mut d = Drawing::default();
    d.dc_24v();
    let wires = [d.wire("+", "B +"), d.wire("-", "B -"), d.wire("S", "I")];
    let feed = d.feed("B +", "B -", 0.03);
    let ends = d.two(["S", "B -"]);
    let sensor = d.sensor(signal.clone(), "0..100 %", Wired::Fed { feed, ends });
    let ends = d.two(["I", "-"]);
    let card = d.reads(signal, ReadsAt::Ends(ends));
    let mut b = d.tried();
    b.run.advance(20);
    (b, [sensor, card], wires)
}

#[test]
fn a_transmitter_with_a_supply_of_its_own_gives_a_current_or_a_voltage() {
    for (signal, low, half) in [(S::Current4To20, "4 mA", "12 mA"), (S::Voltage0To10, "0 V", "5 V"), (S::VoltagePlusMinus10, "-10 V", "0 V")] {
        let (mut b, [sensor, card], [plus, _, out]) = fed(signal.clone());
        assert_eq!(b.read(card), low);
        b.set(Thing::Part(sensor), 50.0);
        assert_eq!((b.read(card).as_str(), b.notices().len()), (half, 0), "{:?}", b.notices());
        b.act(Act::Cut(plus));
        b.run.advance(20);
        assert_eq!(b.of(card), [What::NoSignal { channel: 1 }], "{signal:?}");
        b.act(Act::MendWire(plus));
        b.act(Act::Cut(out));
        b.run.advance(20);
        assert_eq!(b.of(sensor), [What::GoesNowhere { channel: None }], "{signal:?}");
        let is_told = matches!(b.of(card)[..], [What::LoopBroken { channel: 1, .. }]);
        assert_eq!(is_told, signal == S::Current4To20, "0 V may be right: {:?}", b.of(card));
    }
}

/// An output of a PLC wired to an input of another card.
pub(super) fn output_to_input(signal: S, back: [&str; 2]) -> (Bench, [Part; 2], [WireId; 2]) {
    let mut d = Drawing::default();
    d.dc_24v();
    let from = d.gives(signal.clone(), ["Q", "Q -"]);
    let [plus, minus] = back;
    let wires = [d.wire("Q", plus), d.wire("Q -", minus)];
    let ends = d.two(["I", "I -"]);
    let to = d.reads(signal, ReadsAt::Ends(ends));
    let mut b = d.tried();
    b.run.advance(20);
    (b, [from, to], wires)
}

#[test]
fn an_output_gives_its_value_to_an_input() {
    for (signal, value, reads) in [(S::Voltage0To10, 7.5, "7.5 V"), (S::Current4To20, 15.0, "15 mA"), (S::Current0To20, 20.0, "20 mA")] {
        let (mut b, [from, to], wires) = output_to_input(signal.clone(), ["I", "I -"]);
        let output = Thing::Output(from, 0);
        assert_eq!(b.run.set_to(output), Some(Span::of_signal(&signal).unwrap().low));
        b.set(output, value);
        assert_eq!((b.value(output), b.read(to).as_str(), b.notices().len()), (Some(value), reads, 0), "{:?}", b.notices());
        b.act(Act::Cut(wires[1]));
        b.run.advance(20);
        assert_eq!(b.of(from), [What::GoesNowhere { channel: Some(0) }]);
        assert_eq!(b.read(to), if signal == S::Voltage0To10 { "0 V" } else { "0 mA" });
    }
}

#[test]
fn a_signal_the_wrong_way_round_reads_nothing() {
    let (mut b, [from, to], _) = output_to_input(S::Voltage0To10, ["I -", "I"]);
    assert!(b.notices().is_empty(), "0 V are the same either way");
    b.set(Thing::Output(from, 0), 5.0);
    assert_eq!((b.read(to).as_str(), b.of(to)), ("no value", vec![What::InputReversed { channel: 1 }]));
}

#[test]
fn a_signal_joined_to_its_own_return_is_told() {
    let mut d = Drawing::default();
    d.dc_24v();
    let card = d.gives(S::Voltage0To10, ["Q", "Q -"]);
    d.wire("Q", "Q -");
    let mut b = d.tried();
    b.set(Thing::Output(card, 0), 10.0);
    assert_eq!(b.of(card), [What::SignalShorted { channel: Some(0) }]);
}

#[test]
fn nothing_is_told_of_a_spare_channel_or_of_what_is_not_known() {
    let mut d = Drawing::default();
    d.dc_24v();
    let ends = d.two(["I", "I -"]);
    let spare = [d.gives(S::Current4To20, ["Q", "Q -"]), d.reads(S::Current4To20, ReadsAt::Ends(ends))];
    // To a drive that is drawn as something nobody knows.
    let drives = d.gives(S::Voltage0To10, ["P", "P -"]);
    d.wire("P", "X 1");
    d.wire("P -", "X 2");
    let unknown = d.two(["X 1", "X 2"]);
    d.circuit.not_known.extend(unknown.map(|p| (p, drives)));
    let mut b = d.tried();
    b.set(Thing::Output(drives, 0), 5.0);
    assert!(b.notices().is_empty(), "{:?}", b.notices());
    assert_eq!(b.value(Thing::Output(spare[0], 0)), Some(4.0));
}

#[test]
fn an_input_over_its_end_says_so() {
    let mut d = Drawing::default();
    d.dc_24v();
    d.wire("+", "I");
    let ends = d.two(["I", "-"]);
    let card = d.reads(S::Current4To20, ReadsAt::Ends(ends));
    let mut b = d.tried();
    b.run.advance(20);
    near(b.value(Thing::Input(card, 1)).unwrap(), 96.0);
    assert_eq!(b.says(card), ["input 1 has 96.0 mA, over its range of 4 to 20 mA"]);
}

/// A Pt100 with three wires on an input for `signal`.
pub(super) fn thermometer(signal: S, range: &str) -> (Bench, [Part; 2], [WireId; 3]) {
    let mut d = Drawing::default();
    d.dc_24v();
    let probe = d.probe(&["1", "2", "3"], false);
    let sensor = d.sensor(S::Pt100, range, Wired::Thermometer(probe));
    let wires = [("1", "I+"), ("2", "S-"), ("3", "I-")].map(|(a, b)| d.wire(a, b));
    d.wire("I+", "S+");
    let probe = d.probe(&["I+", "S+", "S-", "I-"], false);
    let card = d.reads(signal, ReadsAt::Thermometer(probe));
    let mut b = d.tried();
    b.run.advance(20);
    (b, [sensor, card], wires)
}

#[test]
fn a_thermometer_is_read_over_whole_wires_only() {
    let (mut b, [sensor, card], wires) = thermometer(S::Pt100, "-50..150 °C");
    assert_eq!(b.read(card), "-50 °C");
    b.set(Thing::Part(sensor), 80.0);
    assert_eq!((b.read(card).as_str(), b.notices().len()), ("80 °C", 0));
    for wire in wires {
        b.act(Act::Cut(wire));
        assert_eq!((b.read(card).as_str(), b.of(card)), ("no value", vec![What::LoopBroken { channel: 1, milliamps: None }]));
        b.act(Act::MendWire(wire));
        assert_eq!((b.read(card).as_str(), b.notices().len()), ("80 °C", 0));
    }
    // One that is given in another unit is read in °C all the same.
    let (mut b, [sensor, card], _) = thermometer(S::Pt100, "32..212 °F");
    b.set(Thing::Part(sensor), 212.0);
    assert_eq!(b.read(card), "100 °C");
}

#[test]
fn a_thermometer_on_an_input_for_another_is_told() {
    let (b, [_, card], _) = thermometer(S::Pt1000, "0..100 °C");
    assert_eq!((b.read(card).as_str(), b.of(card)), ("no value", vec![What::OtherSignal { channel: 1, gives: "Pt100", reads: "Pt1000" }]));
}

#[test]
fn a_marked_thermocouple_reads_one_way_round() {
    for swapped in [false, true] {
        let mut d = Drawing::default();
        d.dc_24v();
        let probe = d.probe(&["B +", "B -"], true);
        d.sensor(S::ThermocoupleK, "0..400 °C", Wired::Thermometer(probe));
        let [a, b] = if swapped { ["T -", "T +"] } else { ["T +", "T -"] };
        d.wire("B +", a);
        d.wire("B -", b);
        let probe = d.probe(&["T +", "T -"], true);
        let card = d.reads(S::ThermocoupleK, ReadsAt::Thermometer(probe));
        let mut b = d.tried();
        b.run.advance(20);
        let said = if swapped { vec![What::InputReversed { channel: 1 }] } else { Vec::new() };
        assert_eq!((b.read(card).as_str(), b.of(card)), (if swapped { "no value" } else { "0 °C" }, said));
    }
}

#[test]
fn a_value_outside_is_refused_with_the_range() {
    let Loop { bench: mut b, sensor, card, .. } = a_loop();
    let set = |b: &mut Bench, thing, to| b.run.act(Act::Set { thing, to });
    for to in [10.1, -1.0, f64::NAN, f64::INFINITY] {
        let refused = set(&mut b, Thing::Part(sensor), to).unwrap_err();
        assert!(matches!(refused, Refused::Outside { .. }) && refused.to_string().ends_with("it takes 0..10 bar"), "{refused}");
    }
    let force = |b: &mut Bench, channel, to| b.run.act(Act::ForceValue { device: card, channel, to });
    assert!(force(&mut b, 1, 21.0).unwrap_err().to_string().ends_with("it takes 4..20 mA"));
    assert_eq!(force(&mut b, 7, 5.0), Err(Refused::NoSuchChannel));
    assert_eq!(set(&mut b, Thing::Input(card, 1), 5.0), Err(Refused::NotThisKind));
    assert_eq!(set(&mut b, Thing::Output(card, 1), 5.0), Err(Refused::NoSuchChannel));
    assert_eq!(b.run.act(Act::Force { device: card, channel: 1, value: Some(true) }), Err(Refused::NotThisKind));
    assert_eq!((b.read(card).as_str(), b.run.forced_to(card, 1)), ("4 mA", None), "nothing changed");
}

#[test]
fn an_analogue_input_can_be_forced() {
    let Loop { bench: mut b, card, wires, .. } = a_loop();
    b.act(Act::ForceValue { device: card, channel: 1, to: 9.5 });
    b.act(Act::Cut(wires[0]));
    b.run.advance(20);
    assert_eq!((b.read(card).as_str(), b.run.forced_to(card, 1)), ("9.5 mA", Some(9.5)));
    b.act(Act::Force { device: card, channel: 1, value: None });
    assert_eq!((b.read(card).as_str(), b.run.forced_to(card, 1)), ("0 mA", None));
}

#[test]
fn a_reset_begins_at_the_low_end_again() {
    let Loop { bench: mut b, sensor, card, .. } = a_loop();
    b.set(Thing::Part(sensor), 10.0);
    b.act(Act::ForceValue { device: card, channel: 1, to: 9.5 });
    b.run.reset();
    b.run.advance(20);
    assert_eq!((b.run.set_to(Thing::Part(sensor)), b.read(card).as_str()), (Some(0.0), "4 mA"));
}

#[test]
fn what_each_thing_takes() {
    let of = |signal: S, range: &str| {
        let range = SignalRange::parse(range).unwrap();
        Span::of_sensor(&signal, Some(&range)).map(|s| s.to_string())
    };
    let takes = |s: &str| Some(s.to_string());
    assert_eq!(of(S::Current4To20, "0..10 bar"), takes("0..10 bar"));
    assert_eq!(of(S::Current4To20, "100..0 %"), takes("100..0 %"));
    for no_ends in ["bar", "0.. bar", "5..5 bar"] {
        assert_eq!(of(S::Current4To20, no_ends), takes("4..20 mA"), "{no_ends}");
    }
    assert_eq!(of(S::Pt100, ""), takes("-200..850 °C"));
    assert_eq!(of(S::Pt100, "0..10 bar"), takes("-200..850 °C"), "a thermometer gives a temperature");
    assert_eq!(of(S::Custom("0..50 mV".parse().unwrap()), "0..10 bar"), None);

    // One that runs downwards gives its high end first.
    let mut d = Drawing::default();
    d.dc_24v();
    let feed = d.feed("+", "I", 0.0);
    let sensor = d.sensor(S::Current4To20, "100..0 %", Wired::Loop(feed));
    let ends = d.two(["I", "-"]);
    let card = d.reads(S::Current4To20, ReadsAt::Ends(ends));
    let mut b = d.tried();
    b.set(Thing::Part(sensor), 25.0);
    assert_eq!(b.read(card), "16 mA");
}

/// What is told at the moment a supply goes, and gone at the next step, would be no fault of the drawing.
#[test]
fn a_supply_that_goes_and_comes_back_is_no_broken_loop() {
    let mut d = Drawing::default();
    let source = d.dc_24v();
    let feed = d.feed("+", "I", 0.0);
    d.sensor(S::Current4To20, "0..10 bar", Wired::Loop(feed));
    d.wire("I", "J");
    let ends = d.two(["J", "-"]);
    let card = d.reads(S::Current4To20, ReadsAt::Ends(ends));
    let mut b = d.tried();
    b.run.advance(20);
    for act in [Act::Lose(source), Act::GiveBack(source)] {
        b.act(act);
        assert!(b.notices().is_empty(), "{:?}", b.notices());
        for _ in 0..4 {
            b.run.advance(5);
            assert!(b.notices().is_empty(), "{:?}", b.notices());
        }
    }
    assert_eq!(b.read(card), "4 mA");
}

#[test]
fn many_loops_on_one_supply_each_have_their_own_current() {
    let mut d = Drawing::default();
    d.one_phase();
    let main = d.wire("L", "G L");
    d.supply_24v(["G L", "N"], ["G +", "-"], Some(1.0));
    let feed = d.wire("G +", "+");
    let loops: Vec<(Part, Part)> = (0..8)
        .map(|i| {
            let (plus, minus) = (format!("B{i} +"), format!("B{i} -"));
            d.wire("+", &plus);
            let feed = d.feed(&plus, &minus, 0.0);
            let sensor = d.sensor(S::Current4To20, "0..16 bar", Wired::Loop(feed));
            let ends = [d.point(&minus), d.point("-")];
            (sensor, d.reads(S::Current4To20, ReadsAt::Ends(ends)))
        })
        .collect();
    let mut b = d.tried();
    b.run.advance(20);
    for (i, (sensor, _)) in loops.iter().enumerate() {
        b.act(Act::Set { thing: Thing::Part(*sensor), to: i as f64 });
    }
    b.run.advance(20);
    for (i, (_, card)) in loops.iter().enumerate() {
        near(b.value(Thing::Input(*card, 1)).unwrap(), 4.0 + i as f64);
    }
    // Eight cards at 50 mA, and 4 to 11 mA in the loops.
    near(b.amps(feed), 0.46);
    near(b.amps(main), 0.46 * 24.0 / 230.0);
    assert!(b.notices().is_empty(), "{:?}", b.notices());
}
