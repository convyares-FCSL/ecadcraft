//! A motor with six ends, joined rightly and wrongly.

use super::*;

/// 400 V in delta: what stands between two phases.
const DELTA: f64 = 398.371_685_740_842;

/// A motor of 6 A with a wire from each end to where `to` says: U1, V1, W1, U2, V2, W2.
pub(super) fn motor(volts: f64, to: [&str; 6]) -> (Bench, Part, Vec<WireId>) {
    let mut d = Drawing::default();
    d.three_phases();
    let ends = ["U1", "V1", "W1", "U2", "V2", "W2"];
    let wires = ends.iter().zip(to).map(|(end, to)| d.wire(to, end)).collect();
    let motor = d.load(Shows::Turns, &ends, rated(volts, Some(6.0)));
    let mut b = d.tried();
    b.run.advance(2_000);
    (b, motor, wires)
}

#[test]
fn in_star_it_draws_a_third_and_in_delta_its_current() {
    for (to, line, forward) in [
        (["L1", "L2", "L3", "star", "star", "star"], 2.0, true),
        (["L2", "L1", "L3", "star", "star", "star"], 2.0, false),
        (["L1", "L2", "L3", "L2", "L3", "L1"], 6.0, true),
        (["L1", "L2", "L3", "L3", "L1", "L2"], 6.0, true),
    ] {
        let (b, motor, _) = motor(DELTA, to);
        assert_eq!((b.state(motor), b.of(motor)), (State::Turning { forward, speed: 1.0 }, Vec::new()), "{to:?}");
        near(b.run.drawn(motor).unwrap().amps, line);
    }
}

#[test]
fn a_motor_for_star_only_breaks_in_delta() {
    let to = ["L1", "L2", "L3", "star", "star", "star"];
    let (b, star, _) = motor(230.0, to);
    assert_eq!((b.state(star), b.of(star)), (State::Turning { forward: true, speed: 1.0 }, Vec::new()));
    let (b, delta, _) = motor(230.0, ["L1", "L2", "L3", "L2", "L3", "L1"]);
    assert_eq!(b.state(delta), State::Broken);
}

#[test]
fn wrongly_joined_ends_are_what_they_are() {
    for (to, said) in [
        // V the wrong way round, in delta and in star.
        (["L1", "L3", "L3", "L2", "L2", "L1"], What::WindingsWrong),
        (["L1", "star", "L3", "star", "L2", "star"], What::WindingsWrong),
        // U and V on the same two phases.
        (["L1", "L1", "L3", "L2", "L2", "L1"], What::WindingsWrong),
        // Both ends of U on one phase.
        (["L1", "L2", "L3", "L1", "L3", "L1"], What::PhaseMissing),
        // W goes nowhere, in delta and in star.
        (["L1", "L2", "L3", "L2", "L3", "nowhere"], What::PhaseMissing),
        (["L1", "L2", "L3", "star", "star", "nowhere"], What::PhaseMissing),
    ] {
        let (b, motor, _) = motor(DELTA, to);
        assert_eq!((b.state(motor), b.of(motor)), (State::Off, vec![said]), "{to:?}");
    }
}

#[test]
fn a_phase_lost_is_said_in_star_and_in_delta() {
    for to in [["L1", "L2", "L3", "star", "star", "star"], ["L1", "L2", "L3", "far 1", "far 2", "far 3"]] {
        let mut d = Drawing::default();
        d.three_phases();
        let breaker = d.device(Some(Kind::Disconnect), &[("L3", "third", POLE)]);
        let to = to.map(|t| if t == "L3" { "third" } else { t });
        let ends = ["U1", "V1", "W1", "U2", "V2", "W2"];
        for (end, to) in ends.iter().zip(to) {
            d.wire(to, end);
        }
        for (far, phase) in [("far 1", "L2"), ("far 2", "third"), ("far 3", "L1")] {
            d.wire(far, phase);
        }
        let motor = d.load(Shows::Turns, &ends, rated(DELTA, Some(6.0)));
        let mut b = d.tried();
        b.run.advance(2_000);
        assert_eq!(b.state(motor), State::Turning { forward: true, speed: 1.0 });
        b.act(Act::Switch { device: breaker, on: false });
        assert_eq!(b.of(motor), [What::PhaseMissing], "{to:?}");
        b.run.advance(2_000);
        assert_eq!(b.state(motor), State::Off);
    }
}

#[test]
fn far_ends_that_go_nowhere_draw_nothing_and_say_nothing() {
    let (b, motor, _) = motor(DELTA, ["L1", "L2", "L3", "a", "b", "c"]);
    assert_eq!((b.state(motor), b.of(motor)), (State::Off, Vec::new()));
    near(b.run.drawn(motor).unwrap().amps, 0.0);
}
