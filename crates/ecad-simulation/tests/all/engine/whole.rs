//! Whole circuits: a PLC with a contactor, a sensor on an input, star and delta, an emergency stop with two channels.

use ecad_model::objects::behaviour::{Springs, TimerFunction};
use ecad_simulation::model::{Positions, ResetAt, SafetyRelay, SafetyReset, Timer};
use ecad_simulation::run::{Fault, Trip};

use super::*;

#[test]
fn a_plc_pulls_a_contactor_in_and_reads_it_back() {
    let mut d = Drawing::default();
    d.one_phase();
    let power = d.supply_24v(["L", "N"], ["+", "-"], Some(5.0));
    let feed = d.feed("+", "-", 0.05);
    let inputs = vec![d.input(0, "I 0", "-")];
    let card = d.card(Some(feed), inputs, &[("+", "Q 0", 0)]);
    let out = d.wire("Q 0", "K A1");
    let contactor = d.coil("K A1", "-", rated(24.0, Some(0.2)), &[("+", "K 14", NO)]);
    let back = d.wire("K 14", "I 0");
    let mut b = d.tried();
    b.run.advance(100);
    assert_eq!((b.state(contactor), b.run.input(card, 0)), (State::Off, Some(false)));
    b.output(card, 0, true);
    assert_eq!((b.state(contactor), b.run.input(card, 0)), (State::PulledIn, Some(true)));
    near(b.amps(out), 0.2);
    near(b.amps(back), 0.003);
    b.act(Act::Cut(back));
    b.run.advance(100);
    assert_eq!((b.state(contactor), b.run.input(card, 0)), (State::PulledIn, Some(false)));
    b.act(Act::MendWire(back));
    b.act(Act::Lose(Source::Supply(power)));
    b.run.advance(100);
    assert_eq!((b.state(contactor), b.run.input(card, 0)), (State::Off, Some(false)));
    b.act(Act::GiveBack(Source::Supply(power)));
    b.output(card, 0, false);
    assert_eq!((b.state(contactor), b.run.input(card, 0)), (State::Off, Some(false)));
    assert!(b.notices().is_empty());
}

/// A breaker, a supply, a PLC card, a sensor on its input 0, a switch of three positions with a lamp on the last, a contactor on
/// output 0 whose contact comes back to input 1, and that lamp.
pub(in super::super) fn machine() -> (Bench, [Part; 7]) {
    let mut d = Drawing::default();
    d.one_phase();
    let breaker = d.breaker(6.0, Some(5.0), &[("L", "a")]);
    let supply = d.supply_24v(["a", "N"], ["+", "-"], Some(5.0));
    let feed = d.feed("+", "-", 0.05);
    let inputs = vec![d.input(0, "I 0", "-"), d.input(1, "I 1", "-")];
    let card = d.card(Some(feed), inputs, &[("+", "Q 0", 0)]);
    let sensor = d.device(Some(Kind::FedSensor(feed)), &[("+", "I 0", NO)]);
    let last = (false, Moves::InPositions(Positions::of(&[2])), false);
    let selector = d.device(Some(Kind::Hand(Hand::Turns { positions: 3, rest: 0, springs: Springs::AllStay })), &[("+", "h", last)]);
    let contactor = d.coil("Q 0", "-", rated(24.0, Some(0.2)), &[("+", "I 1", NO)]);
    let lamp = d.lamp("h", "-", 24.0, Some(0.05));
    (d.tried(), [breaker, supply, card, sensor, selector, contactor, lamp])
}

#[test]
fn a_pnp_sensor_with_its_minus_cut_never_reaches_its_input() {
    let mut d = Drawing::default();
    d.dc_24v();
    d.wire("+", "B 1");
    let minus = d.wire("B 3", "-");
    d.wire("B 4", "I 0");
    let feed = d.feed("B 1", "B 3", 0.02);
    let sensor = d.device(Some(Kind::FedSensor(feed)), &[("B 1", "B 4", NO)]);
    let feed = d.feed("+", "-", 0.05);
    let inputs = vec![d.input(0, "I 0", "-")];
    let card = d.card(Some(feed), inputs, &[]);
    let mut b = d.tried();
    b.act(Act::Sense { device: sensor, on: true });
    b.run.advance(20);
    assert_eq!(b.run.input(card, 0), Some(true));
    b.act(Act::Cut(minus));
    for _ in 0..20 {
        b.run.advance(10);
        assert_eq!((b.state(sensor), b.run.input(card, 0)), (State::Off, Some(false)));
    }
}

/// A star-delta starter: the breaker, the switch, the star and the delta contactor, and the motor. `right`: the star contactor is held by the
/// delayed contact of the timer, and each of the two is locked out by the other. Else both hang on their switch and timer alone.
pub(in super::super) fn star_delta(right: bool) -> (Bench, [Part; 5]) {
    let late = |closed| (closed, Moves::AfterItsTime, false);
    let mut d = Drawing::default();
    d.three_phases();
    let breaker = d.breaker(16.0, Some(10.0), &[("L1", "Q 2"), ("L2", "Q 4"), ("L3", "Q 6")]);
    let switch = d.hand(Hand::Stays, "L1", "on", NO);
    d.coil("on", "N", rated(230.0, None), &[("Q 2", "U1", POLE), ("Q 4", "V1", POLE), ("Q 6", "W1", POLE)]);
    let coil = Coil { ends: [d.point("on"), d.point("N")], rated: rated(230.0, None) };
    let timer = Timer { coil, function: TimerFunction::OnDelay, time_ms: Some(2_000) };
    d.device(Some(Kind::Timer(timer)), &[("on", "early", late(true)), ("on", "late", late(false))]);
    let (to_star, to_delta) = if right { ("star A1", "delta A1") } else { ("no", "none") };
    let star = d.coil("star A1", "N", rated(230.0, None), &[("U2", "V2", POLE), ("V2", "W2", POLE), ("late", to_delta, NC)]);
    let delta = d.coil("delta A1", "N", rated(230.0, None), &[("Q 2", "W2", POLE), ("Q 4", "U2", POLE), ("Q 6", "V2", POLE), ("early", to_star, NC)]);
    if !right {
        d.wire("on", "star A1");
        d.wire("late", "delta A1");
    }
    let motor = d.load(Shows::Turns, &["U1", "V1", "W1", "U2", "V2", "W2"], rated(230.0 * 3.0_f64.sqrt(), Some(6.0)));
    (d.tried(), [breaker, switch, star, delta, motor])
}

#[test]
fn star_and_delta_are_never_in_together() {
    let (mut b, [breaker, switch, star, delta, motor]) = star_delta(true);
    b.act(Act::Press(switch));
    b.run.advance(1_000);
    assert_eq!((b.state(star), b.state(delta)), (State::PulledIn, State::Off));
    near(b.volts("U1", "U2"), 230.0);
    near(b.run.drawn(motor).unwrap().amps, 2.0);
    near(b.run.way(breaker, 0).unwrap().amps(), 2.0);
    b.run.advance(500);
    assert_eq!(b.state(motor), State::Turning { forward: true, speed: 1.0 });
    for _ in 0..1_000 {
        b.run.advance(5);
        assert!((b.state(star), b.state(delta)) != (State::PulledIn, State::PulledIn));
        assert!(b.notices().is_empty(), "{:?}", b.notices());
    }
    assert_eq!((b.state(star), b.state(delta), b.state(breaker)), (State::Off, State::PulledIn, State::On));
    near(b.volts("U1", "U2"), 230.0 * 3.0_f64.sqrt());
    assert_eq!(b.state(motor), State::Turning { forward: true, speed: 1.0 });
    near(b.run.drawn(motor).unwrap().amps, 6.0);
    near(b.run.way(breaker, 0).unwrap().amps(), 6.0);
}

#[test]
fn star_and_delta_wired_wrong_trip_the_main_breaker() {
    let (mut b, [breaker, switch, star, _, _]) = star_delta(false);
    b.act(Act::Press(switch));
    b.run.advance(2_000);
    assert_eq!((b.state(star), b.state(breaker)), (State::PulledIn, State::On), "nothing is wrong yet");
    b.run.advance(100);
    assert_eq!(b.state(breaker), State::Tripped);
    assert!(matches!(b.of(breaker)[..], [What::Tripped(Trip::Short { .. })]));
}

/// An emergency stop with two channels on a safety relay, which gives two contactors in a row before a valve. Their contacts at rest
/// are its feedback loop. The stop, the reset button, the relay, the two contactors and the valve.
pub(in super::super) fn emergency_stop() -> (Bench, [Part; 6]) {
    let mut d = Drawing::default();
    d.dc_24v();
    let stop = d.device(Some(Kind::Hand(Hand::Stays)), &[("S11", "S12", NC), ("S21", "S22", NC)]);
    let button = d.hand(Hand::SpringsBack, "S33", "S34", NO);
    let made = SafetyRelay {
        feed: d.feed("+", "-", 0.1),
        channel: [d.point("S11"), d.point("S12")],
        second: Some([d.point("S21"), d.point("S22")]),
        feedback: Some([d.point("Y1"), d.point("Y2")]),
        reset: SafetyReset::ByHandLetGo(ResetAt::Joined([d.point("S33"), d.point("S34")])),
        delay_ms: None,
    };
    let relay = d.device(Some(Kind::SafetyRelay(made)), &[("+", "14", NO), ("+", "24", NO)]);
    let first = d.coil("14", "-", rated(24.0, Some(0.2)), &[("+", "a", POLE), ("Y1", "y", NC)]);
    let second = d.coil("24", "-", rated(24.0, Some(0.2)), &[("a", "b", POLE), ("y", "Y2", NC)]);
    let valve = d.load(Shows::Works, &["b", "-"], rated(24.0, Some(1.0)));
    (d.tried(), [stop, button, relay, first, second, valve])
}

#[test]
fn an_emergency_stop_drops_two_contactors_and_a_welded_one_keeps_it_off() {
    let (mut b, [stop, button, relay, first, second, valve]) = emergency_stop();
    let all = |b: &Bench| [relay, first, second, valve].map(|x| b.state(x));
    b.run.advance(100);
    assert_eq!(all(&b), [State::WaitsForReset, State::Off, State::Off, State::Off]);
    b.push(button);
    assert_eq!(all(&b), [State::On, State::PulledIn, State::PulledIn, State::Working]);
    b.push(stop);
    assert_eq!(all(&b), [State::Off; 4]);
    b.push(stop);
    assert_eq!(b.state(relay), State::WaitsForReset, "letting the stop go does not start it");
    b.push(button);
    assert_eq!(all(&b), [State::On, State::PulledIn, State::PulledIn, State::Working]);

    b.act(Act::Fail { thing: Thing::Part(first), fault: Fault::Welded });
    b.push(stop);
    assert_eq!(all(&b), [State::Off, State::PulledIn, State::Off, State::Off], "the other one still stops it");
    b.push(stop);
    for _ in 0..3 {
        b.push(button);
        assert_eq!(all(&b), [State::WaitsForFeedback, State::PulledIn, State::Off, State::Off]);
        assert_eq!(b.of(relay), [What::FeedbackOpen]);
    }
    b.act(Act::Mend(Thing::Part(first)));
    b.run.advance(100);
    b.push(button);
    assert_eq!(all(&b), [State::On, State::PulledIn, State::PulledIn, State::Working]);
}
