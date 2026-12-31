//! Test pulses in circuits made by hand: how a fault of a safety relay is cleared by each sort of reset, what switches a drive, and circuits made
//! by chance held against a plain way of saying what comes to what.

use std::collections::BTreeSet;

use ecad_simulation::model::{Drive, DriveSpeed, ResetAt, SafetyRelay, SafetyReset};
use ecad_simulation::pulses::{Expected, Given, Pulse, PulseAt, WrongPulse};

use super::random::Dice;
use super::*;

/// The device all pulses are of.
const SENDER: DeviceId = DeviceId(1000);

fn pulse(name: &str) -> Pulse {
    Pulse { name: name.into(), from: Some((SENDER, "-A1".into())) }
}

fn expects(d: &mut Drawing, at: &str, name: &str) {
    let point = d.point(at);
    d.circuit.pulses.expects.insert(point, Expected { pulse: pulse(name), own: SENDER });
}

/// `at` gives `name` out of the electronics of `device`, whose current goes back at "-".
fn gives(d: &mut Drawing, at: &str, name: &str, device: Part) {
    let (at, back) = (d.point(at), d.point("-"));
    d.circuit.pulses.gives.push(Given { pulse: pulse(name), at, by: Vec::new(), out_of: Some((device, back)) });
}

/// `at` gives `name` from "+", as a supply out of a slot does.
fn gives_out(d: &mut Drawing, at: &str, name: &str) {
    let by = [d.point("+"), d.point(at)];
    d.circuit.joins.push(by);
    d.circuit.pulses.gives.push(Given { pulse: pulse(name), at: by[1], by: vec![by], out_of: None });
}

/// Safety relay `i` of a plant, fed between `fed`: a switch in its channel, which expects a pulse, and another from `near` to what expects it.
pub(super) fn loose_relay(d: &mut Drawing, i: usize, fed: [&str; 2], near: &str) {
    let [out, back] = ["S11", "S12"].map(|name| format!("{name} {i}"));
    d.hand(Hand::Stays, &out, &back, NC);
    d.hand(Hand::Stays, near, &back, NO);
    let made = SafetyRelay {
        feed: d.feed(fed[0], fed[1], 0.1),
        channel: [d.point(&out), d.point(&back)],
        second: None,
        feedback: None,
        reset: SafetyReset::ByItself,
        delay_ms: None,
    };
    let relay = d.device(Some(Kind::SafetyRelay(made)), &[]);
    let (at, minus) = (d.point(&out), d.point(fed[1]));
    d.circuit.pulses.gives.push(Given { pulse: pulse(&out), at, by: Vec::new(), out_of: Some((relay, minus)) });
    expects(d, &back, &out);
}

struct Faulted {
    b: Bench,
    relay: Part,
    supply: Part,
    button: Part,
    short: Part,
}

/// A relay with two channels, each with its own pulse, a button that shorts the second to "+", and its reset: a button, or a bridge.
fn relay(reset: impl Fn([Point; 2]) -> SafetyReset, bridged: bool) -> Faulted {
    let mut d = Drawing::default();
    d.dc_24v();
    let supply = d.hand(Hand::Stays, "+", "A1", NC);
    for (from, to) in [("S11", "S12"), ("S21", "S22")] {
        d.wire(from, to);
    }
    let button = d.hand(Hand::SpringsBack, "S33", "S34", NO);
    if bridged {
        d.wire("S33", "S34");
    }
    let short = d.hand(Hand::SpringsBack, "+", "S22", NO);
    let ends = [d.point("S33"), d.point("S34")];
    let made = SafetyRelay {
        feed: d.feed("A1", "-", 0.1),
        channel: [d.point("S11"), d.point("S12")],
        second: Some([d.point("S21"), d.point("S22")]),
        feedback: None,
        reset: reset(ends),
        delay_ms: None,
    };
    let relay = d.device(Some(Kind::SafetyRelay(made)), &[("13", "14", NO)]);
    for (from, to, name) in [("S11", "S12", "T1"), ("S21", "S22", "T2")] {
        gives(&mut d, from, name, relay);
        expects(&mut d, to, name);
    }
    let mut b = d.tried();
    b.run.advance(20);
    Faulted { b, relay, supply, button, short }
}

/// A press of the reset clears the fault where there is one to press. By itself, or with its reset bridged, a relay has to lose its supply.
#[test]
fn a_fault_is_cleared_by_a_press_of_the_reset_or_by_the_supply() {
    type How = fn([Point; 2]) -> SafetyReset;
    let sorts: [(How, bool, bool); 4] = [
        (|ends| SafetyReset::ByHand(ResetAt::Joined(ends)), false, true),
        (|ends| SafetyReset::ByHandLetGo(ResetAt::Joined(ends)), false, true),
        (|ends| SafetyReset::ByHand(ResetAt::Joined(ends)), true, false),
        (|_| SafetyReset::ByItself, false, false),
    ];
    for (how, bridged, clears) in sorts {
        for by_supply in [false, true] {
            let mut r = relay(how, bridged);
            let case = format!("{:?}, bridged {bridged}, by its supply {by_supply}", how([0, 1]));
            r.b.push(r.button);
            assert_eq!(r.b.state(r.relay), State::On, "{case}");
            r.b.act(Act::Press(r.short));
            r.b.run.advance(5);
            assert_eq!((r.b.state(r.relay), r.b.is_closed(r.relay, 0)), (State::InFault, false), "{case}: at the next step");
            r.b.push(r.button);
            assert_eq!(r.b.state(r.relay), State::InFault, "{case}: the short is there still");
            r.b.act(Act::LetGo(r.short));
            r.b.run.advance(1_000);
            assert_eq!(r.b.state(r.relay), State::InFault, "{case}: it stays");
            if by_supply {
                r.b.act(Act::Press(r.supply));
                r.b.run.advance(20);
                assert_eq!((r.b.state(r.relay), r.b.of(r.relay)), (State::Off, vec![]), "{case}");
                r.b.act(Act::Press(r.supply));
                r.b.run.advance(20);
            }
            r.b.push(r.button);
            assert_eq!(r.b.state(r.relay), if clears || by_supply { State::On } else { State::InFault }, "{case}");
        }
    }
}

/// The safe stop of a drive that expects a pulse: a plain 24 V does not close it.
#[test]
fn a_safe_stop_with_a_pulse_is_closed_by_that_alone() {
    for from in ["T1", "T2", "+"] {
        let mut d = Drawing::default();
        d.dc_24v();
        d.three_phases();
        gives_out(&mut d, "T1", "T1");
        gives_out(&mut d, "T2", "T2");
        d.wire(from, "STO");
        expects(&mut d, "STO", "T1");
        let drive = Drive {
            input: ["L1", "L2", "L3"].map(|p| d.point(p)).to_vec(),
            rated: rated(400.0, Some(5.0)),
            output: ["U", "V", "W"].map(|p| d.point(p)),
            output_volts: None,
            enable: None,
            direction: None,
            safe_stop: vec![["STO", "-"].map(|p| d.point(p))],
            speed: DriveSpeed::Fixed(1.0),
            up_ms: Some(20),
            down_ms: Some(20),
        };
        let drive = d.device(Some(Kind::Drive(drive)), &[]);
        let mut b = d.tried();
        b.run.advance(100);
        assert_eq!(matches!(b.state(drive), State::Turning { .. }), from == "T1", "{from}");
        let wrong = b.of(drive).iter().any(|what| matches!(what, What::WrongPulse { at: PulseAt::SafeStop, .. }));
        assert_eq!(wrong, from != "T1", "{from}: {:?}", b.of(drive));
    }
}

/// Inputs, outputs with a pulse and a plain supply, joined by wires and switches by chance. What an input reads and what is told of it are held
/// against going along the lines again and again.
#[test]
fn what_an_input_reads_and_tells_is_what_comes_to_it() {
    let (mut own, mut told, mut nothing) = (0, 0, 0);
    for seed in 0..300 {
        let mut dice = Dice(seed);
        let mut d = Drawing::default();
        d.dc_24v();
        let pulses = ["T1", "T2", "T3"];
        for name in pulses {
            gives_out(&mut d, name, name);
        }
        let ends = ["I1", "I2", "I3"];
        let inputs = ends.iter().zip(0..).map(|(end, n)| d.input(n, end, "-")).collect();
        let feed = d.feed("+", "-", 0.1);
        let card = d.card(Some(feed), inputs, &[]);
        for (end, name) in ends.iter().zip(pulses) {
            expects(&mut d, end, name);
        }
        let places = ["T1", "T2", "T3", "T1", "T2", "T3", "I1", "I2", "I3", "x", "y", "24V"];
        d.hand(Hand::Stays, "+", "24V", NC);
        let mut wires = Vec::new();
        let mut switches = Vec::new();
        for _ in 0..2 + dice.throw(6) {
            let [a, z] = [places[dice.throw(places.len())], places[dice.throw(places.len())]];
            if a == z {
                continue;
            }
            if dice.throw(2) == 0 {
                d.wire(a, z);
                wires.push([a, z]);
            } else {
                switches.push((d.hand(Hand::Stays, a, z, NO), [a, z]));
            }
        }
        let mut b = d.tried();
        let mut closed: BTreeSet<usize> = BTreeSet::new();
        for _ in 0..4 {
            if !switches.is_empty() {
                let i = dice.throw(switches.len());
                b.act(Act::Press(switches[i].0));
                if !closed.remove(&i) {
                    closed.insert(i);
                }
            }
            b.run.advance(20);
            let links: Vec<[&str; 2]> = wires.iter().copied().chain(closed.iter().map(|i| switches[*i].1)).collect();
            for (n, end) in (0..).zip(ends) {
                let mut on = BTreeSet::from([end]);
                loop {
                    let before = on.len();
                    links
                        .iter()
                        .filter(|link| link.iter().any(|x| on.contains(x)))
                        .copied()
                        .collect::<Vec<_>>()
                        .iter()
                        .for_each(|link| on.extend(link));
                    if on.len() == before {
                        break;
                    }
                }
                let is_own = on.contains(pulses[n as usize]);
                let has_other = pulses.iter().enumerate().any(|(i, name)| i != n as usize && on.contains(name));
                let case = format!("seed {seed}, {end} of {links:?}");
                assert_eq!(b.run.input(card, n), Some(is_own && !has_other && !on.contains("24V")), "{case}");
                let says: Vec<WrongPulse> = b
                    .run
                    .wrong_pulses(Thing::Input(card, n))
                    .into_iter()
                    .map(|what| if let What::WrongPulse { is, .. } = what { is } else { panic!("{what}") })
                    .collect();
                match says.as_slice() {
                    [] => assert!(!has_other && !on.contains("24V"), "{case}: not told"),
                    [WrongPulse::Other(_)] => assert!(has_other && !is_own, "{case}"),
                    [WrongPulse::OtherToo(_)] => assert!(has_other && is_own, "{case}"),
                    [WrongPulse::Supply] => assert!(!has_other && on.contains("24V"), "{case}"),
                    other => panic!("{case}: {other:?}"),
                }
                let count = if !says.is_empty() {
                    &mut told
                } else if is_own {
                    &mut own
                } else {
                    &mut nothing
                };
                *count += 1;
            }
        }
    }
    println!("{own} had their own, {told} were told, {nothing} had nothing");
    assert!(own > 100 && told > 100 && nothing > 100);
}
