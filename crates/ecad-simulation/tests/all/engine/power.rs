//! Breakers, short circuits, too much voltage, and motors.

use ecad_simulation::run::Trip;

use super::*;

/// 230 V through a breaker of 10 A, curve B, into a lamp.
fn one_breaker(amps: f64) -> (Bench, Part) {
    let mut d = Drawing::default();
    d.one_phase();
    let breaker = d.breaker(10.0, Some(3.0), &[("L", "a")]);
    d.lamp("a", "N", 230.0, Some(amps));
    (d.tried(), breaker)
}

#[test]
fn a_breaker_holds_trips_after_its_time_or_at_once() {
    let (mut b, breaker) = one_breaker(11.0);
    b.run.advance(20_000);
    assert_eq!(b.state(breaker), State::On);

    let (mut b, breaker) = one_breaker(12.0);
    b.run.advance(4_990);
    assert_eq!(b.state(breaker), State::On);
    b.run.advance(10);
    assert_eq!(b.state(breaker), State::Tripped);
    assert!(matches!(b.of(breaker)[..], [What::Tripped(Trip::AfterItsTime { rated: 10.0, .. })]));

    let (mut b, breaker) = one_breaker(31.0);
    assert_eq!(b.state(breaker), State::Tripped);
    assert!(matches!(b.of(breaker)[..], [What::Tripped(Trip::AtOnce { .. })]));
    b.act(Act::Reset(breaker));
    assert_eq!(b.state(breaker), State::Off, "it does not come back by itself");
}

#[test]
fn a_pause_begins_the_time_again() {
    let (mut b, breaker) = one_breaker(12.0);
    b.run.advance(4_000);
    b.act(Act::Switch { device: breaker, on: false });
    b.run.advance(5);
    b.act(Act::Switch { device: breaker, on: true });
    b.run.advance(4_000);
    assert_eq!(b.state(breaker), State::On);
}

#[test]
fn of_two_breakers_in_a_row_the_one_most_over_its_rating_trips() {
    let mut d = Drawing::default();
    d.one_phase();
    let main = d.breaker(16.0, Some(10.0), &[("L", "a")]);
    let branch = d.breaker(10.0, Some(10.0), &[("a", "b")]);
    d.lamp("b", "N", 230.0, Some(20.0));
    let mut b = d.tried();
    b.run.advance(10_000);
    assert_eq!((b.state(main), b.state(branch)), (State::On, State::Tripped));
}

/// A 3-pole breaker with two poles side by side on one phase, as drawn for a lamp of 16 A.
#[test]
fn two_poles_side_by_side_have_half_the_current_each() {
    let mut d = Drawing::default();
    d.one_phase();
    let [to_1, to_3] = ["1", "3"].map(|p| d.wire("L", p));
    let breaker = d.breaker(10.0, Some(5.0), &[("1", "2"), ("3", "4")]);
    let [from_2, from_4] = ["2", "4"].map(|p| d.wire(p, "a"));
    d.lamp("a", "N", 230.0, Some(16.0));
    let mut b = d.tried();
    b.run.advance(20_000);
    assert_eq!((b.state(breaker), b.notices().len()), (State::On, 0));
    for way in [0, 1] {
        near(b.run.way(breaker, way).unwrap().amps(), 8.0);
    }
    [to_1, to_3, from_2, from_4].into_iter().for_each(|wire| near(b.amps(wire), 8.0));
    // With a wire of one of them cut the other has it all.
    b.act(Act::Cut(to_3));
    near(b.run.way(breaker, 0).unwrap().amps(), 16.0);
    b.run.advance(5_100);
    assert_eq!(b.state(breaker), State::Tripped);
}

/// Two breakers in a row beside one alone: that one has two thirds. A wire past a pole has it all.
#[test]
fn what_lies_side_by_side_shares_by_how_many_ways_there_are_in_a_row() {
    let mut d = Drawing::default();
    d.one_phase();
    let [first, second] = [d.breaker(10.0, None, &[("L", "x")]), d.breaker(10.0, None, &[("x", "a")])];
    let alone = d.breaker(10.0, None, &[("L", "a")]);
    let bridged = d.breaker(10.0, None, &[("a", "b")]);
    let wire = d.wire("a", "b");
    d.lamp("b", "N", 230.0, Some(9.0));
    let b = d.tried();
    for (breaker, amps) in [(first, 3.0), (second, 3.0), (alone, 6.0), (bridged, 0.0)] {
        near(b.run.way(breaker, 0).unwrap().amps(), amps);
    }
    near(b.amps(wire), 9.0);
}

/// Of a short circuit each of three poles side by side has a third: they are in its way all the same.
#[test]
fn a_short_through_poles_side_by_side_trips_their_breaker() {
    let mut d = Drawing::default();
    d.one_phase();
    let breaker = d.breaker(10.0, None, &[("L", "a"), ("L", "a"), ("L", "a")]);
    let short = d.hand(Hand::Stays, "a", "N", NO);
    let mut b = d.tried();
    b.act(Act::Press(short));
    assert!(b.run.has_mains(0) && matches!(b.of(breaker)[..], [What::Tripped(Trip::Short { .. })]), "{:?}", b.notices());
}

/// Two circuits on one supply, both with too much, the second 2 s later.
#[test]
fn a_trip_in_one_circuit_leaves_the_time_of_another_as_it_was() {
    let mut d = Drawing::default();
    d.one_phase();
    let breakers = [d.breaker(10.0, None, &[("L", "a")]), d.breaker(10.0, None, &[("L", "b")])];
    d.lamp("a", "N", 230.0, Some(15.0));
    let switch = d.hand(Hand::Stays, "b", "c", NO);
    d.lamp("c", "N", 230.0, Some(12.0));
    let mut b = d.tried();
    b.run.advance(2_000);
    b.act(Act::Press(switch));
    b.run.advance(3_000);
    assert_eq!(breakers.map(|x| b.state(x)), [State::Tripped, State::On]);
    b.run.advance(1_900);
    assert_eq!(b.state(breakers[1]), State::On);
    b.run.advance(100);
    assert_eq!(b.state(breakers[1]), State::Tripped, "5 s after its own current began");
}

/// The main breaker ahead of two circuits has another current once one of them is off: its time begins again.
#[test]
fn a_trip_behind_a_breaker_begins_the_time_of_that_one_again() {
    let mut d = Drawing::default();
    d.one_phase();
    let main = d.breaker(16.0, None, &[("L", "x")]);
    let branch = d.breaker(10.0, None, &[("x", "a")]);
    d.lamp("a", "N", 230.0, Some(20.0));
    d.lamp("x", "N", 230.0, Some(19.0));
    let mut b = d.tried();
    b.run.advance(5_000);
    assert_eq!([main, branch].map(|x| b.state(x)), [State::Tripped, State::On], "the one that is most over its rating");

    let mut d = Drawing::default();
    d.one_phase();
    let main = d.breaker(30.0, None, &[("L", "x")]);
    let branch = d.breaker(10.0, None, &[("x", "a")]);
    d.lamp("a", "N", 230.0, Some(20.0));
    d.lamp("x", "N", 230.0, Some(35.0));
    let mut b = d.tried();
    b.run.advance(9_900);
    assert_eq!([main, branch].map(|x| b.state(x)), [State::On, State::Tripped]);
    b.run.advance(200);
    assert_eq!(b.state(main), State::Tripped);
}

#[test]
fn a_short_circuit_trips_the_smallest_breaker_in_the_way() {
    let mut d = Drawing::default();
    d.one_phase();
    let main = d.breaker(63.0, Some(10.0), &[("L", "a")]);
    let shorted = d.breaker(16.0, Some(5.0), &[("a", "b")]);
    let other = d.breaker(6.0, Some(5.0), &[("a", "c")]);
    let lamp = d.lamp("c", "N", 230.0, Some(1.0));
    let short = d.hand(Hand::Stays, "b", "N", NO);
    let mut b = d.tried();
    b.act(Act::Press(short));
    assert_eq!([main, shorted, other].map(|x| b.state(x)), [State::On, State::Tripped, State::On]);
    assert!(matches!(b.of(shorted)[..], [What::Tripped(Trip::Short { amps, .. })] if amps > 10_000.0));
    assert_eq!(b.state(lamp), State::Lit);
    b.act(Act::Switch { device: shorted, on: true });
    assert_eq!(b.state(shorted), State::Tripped, "the short is still there");
    b.act(Act::Press(short));
    b.act(Act::Switch { device: shorted, on: true });
    assert_eq!(b.state(shorted), State::On);
    assert!(b.notices().is_empty());
}

#[test]
fn a_short_with_no_breaker_in_the_way_shuts_the_mains_down() {
    let mut d = Drawing::default();
    let mains = d.one_phase();
    let wire = d.wire("L", "N");
    let mut b = d.tried();
    b.run.advance(1_000);
    assert!(!b.run.has_mains(0));
    let [notice] = b.notices() else { panic!("{:?}", b.notices()) };
    assert_eq!((notice.at_ms, notice.about), (0, About::Mains(0)));
    assert!(matches!(notice.what, What::Shorted { .. }));
    b.act(Act::Cut(wire));
    b.act(Act::GiveBack(mains));
    assert!(b.is_live("L") && b.notices().is_empty());
}

#[test]
fn a_shorted_supply_shuts_down_and_leaves_the_breaker_before_it() {
    let mut d = Drawing::default();
    d.one_phase();
    let breaker = d.breaker(6.0, Some(5.0), &[("L", "a")]);
    let supply = d.supply_24v(["a", "N"], ["+", "-"], Some(5.0));
    let wire = d.wire("+", "-");
    let mut b = d.tried();
    assert_eq!((b.state(breaker), b.state(supply)), (State::On, State::Tripped));
    assert!(matches!(b.of(supply)[..], [What::Shorted { .. }]));
    b.act(Act::Cut(wire));
    b.act(Act::GiveBack(Source::Supply(supply)));
    assert_eq!(b.state(supply), State::On);
}

#[test]
fn a_supply_over_its_amps_shuts_down_after_its_time() {
    let mut d = Drawing::default();
    d.one_phase();
    let supply = d.supply_24v(["L", "N"], ["+", "-"], Some(5.0));
    d.lamp("+", "-", 24.0, Some(6.0));
    let mut b = d.tried();
    b.run.advance(4_900);
    assert_eq!(b.state(supply), State::On);
    b.run.advance(5_000);
    assert_eq!(b.state(supply), State::Tripped);
    assert!(matches!(b.of(supply)[..], [What::Overloaded { rated: 5.0, .. }]));
}

#[test]
fn too_much_voltage_is_said_and_far_too_much_breaks_the_motor() {
    let mut d = Drawing::default();
    d.three_phases();
    let broken = d.load(Shows::Turns, &["L1", "L2", "L3"], rated(230.0, Some(5.0)));
    let high = d.load(Shows::Turns, &["L1", "L2", "L3"], rated(350.0, Some(5.0)));
    let mut b = d.tried();
    b.run.advance(2_000);
    assert_eq!(b.state(broken), State::Broken);
    assert!(matches!(b.of(broken)[..], [What::Broken { rated: 230.0, .. }]));
    near(b.run.drawn(broken).unwrap().amps, 0.0);
    assert!(matches!(b.of(high)[..], [What::TooHigh { .. }]));
    assert!(matches!(b.state(high), State::Turning { .. }));
}

/// A motor behind a breaker and two contactors, the second with two phases changed over; each is worked by a switch.
pub(super) fn reversing() -> (Bench, [Part; 4]) {
    let mut d = Drawing::default();
    d.three_phases();
    let breaker = d.breaker(10.0, Some(10.0), &[("L1", "Q 2"), ("L2", "Q 4"), ("L3", "Q 6")]);
    let switches = [d.hand(Hand::Stays, "L1", "K1 A1", NO), d.hand(Hand::Stays, "L1", "K2 A1", NO)];
    d.coil("K1 A1", "N", rated(230.0, None), &[("Q 2", "U", POLE), ("Q 4", "V", POLE), ("Q 6", "W", POLE)]);
    d.coil("K2 A1", "N", rated(230.0, None), &[("Q 2", "W", POLE), ("Q 4", "V", POLE), ("Q 6", "U", POLE)]);
    let motor = d.load(Shows::Turns, &["U", "V", "W"], rated(400.0, Some(3.5)));
    (d.tried(), [breaker, switches[0], switches[1], motor])
}

#[test]
fn a_motor_turns_the_other_way_with_two_phases_changed_over() {
    let (mut b, [_, forward, backward, motor]) = reversing();
    b.act(Act::Press(forward));
    b.run.advance(1_500);
    assert_eq!(b.state(motor), State::Turning { forward: true, speed: 1.0 });
    b.act(Act::Press(forward));
    b.run.advance(100);
    b.act(Act::Press(backward));
    b.run.advance(500);
    assert!(matches!(b.state(motor), State::Turning { forward: true, .. }), "it comes to a stand first");
    b.run.advance(2_000);
    assert_eq!(b.state(motor), State::Turning { forward: false, speed: 1.0 });
}

#[test]
fn both_contactors_in_are_a_short_circuit() {
    let (mut b, [breaker, forward, backward, _]) = reversing();
    b.act(Act::Press(forward));
    b.run.advance(1_500);
    b.act(Act::Press(backward));
    b.run.advance(20);
    assert_eq!(b.state(breaker), State::Tripped);
    assert!(matches!(b.of(breaker)[..], [What::Tripped(Trip::Short { .. })]));
}

#[test]
fn a_motor_with_a_phase_missing_does_not_start() {
    let mut d = Drawing::default();
    d.three_phases();
    d.wire("L1", "U");
    d.wire("L2", "V");
    let third = d.wire("L3", "W");
    let motor = d.load(Shows::Turns, &["U", "V", "W"], rated(400.0, Some(3.5)));
    let mut b = d.tried();
    b.act(Act::Cut(third));
    b.run.advance(2_000);
    assert_eq!((b.state(motor), b.of(motor)), (State::Off, vec![What::PhaseMissing]));
    b.act(Act::MendWire(third));
    b.run.advance(2_000);
    assert_eq!(b.state(motor), State::Turning { forward: true, speed: 1.0 });
    assert!(b.notices().is_empty());
}

#[test]
fn two_mains_share_one_return() {
    let mut d = Drawing::default();
    d.mains(&[("L", ac(230.0, 0.0)), ("N", Volts::default())]);
    let dc = d.mains(&[("+", Volts { ac: [0.0; 2], dc: 24.0 }), ("N", Volts::default())]);
    let (high, low) = (d.lamp("L", "N", 230.0, Some(1.0)), d.lamp("+", "N", 24.0, Some(2.0)));
    let mut b = d.tried();
    b.run.advance(100);
    near(b.volts("L", "N"), 230.0);
    near(b.volts("+", "N"), 24.0);
    assert!(b.notices().is_empty(), "{:?}", b.notices());
    b.act(Act::Lose(dc));
    assert_eq!((b.state(high), b.state(low)), (State::Lit, State::Off));
}

#[test]
fn of_two_parts_of_one_device_only_the_one_with_too_much_trips() {
    let mut d = Drawing::default();
    d.one_phase();
    let parts = [d.breaker(2.0, Some(5.0), &[("L", "a")]), d.breaker(2.0, Some(5.0), &[("L", "b")])];
    d.circuit.devices[parts[1].0].id = d.circuit.devices[parts[0].0].id;
    d.lamp("a", "N", 230.0, Some(1.0));
    d.lamp("b", "N", 230.0, Some(3.0));
    let mut b = d.tried();
    b.run.advance(5_100);
    assert_eq!(parts.map(|p| b.state(p)), [State::On, State::Tripped]);
    assert_eq!((b.of(parts[0]).len(), b.of(parts[1]).len()), (0, 1));
    b.act(Act::Switch { device: parts[0], on: false });
    assert!(!b.is_live("a"));
}

#[test]
fn what_has_no_kind_lets_nothing_through_whatever_its_ways_say() {
    let mut d = Drawing::default();
    d.one_phase();
    let unknown = d.device(None, &[("L", "a", NC), ("L", "a", NO)]);
    let lamp = d.load(Shows::Lights, &["L", "N"], Rated { volts: None, dc: None, amps: Some(2.0) });
    let b = d.tried();
    assert_eq!((b.state(unknown), b.closed(unknown), b.is_live("a")), (State::Unknown, vec![false, false], false));
    assert_eq!(b.state(lamp), State::Lit, "one that says its amps and not its volts works at any");
    assert!(!b.run.drawn(lamp).unwrap().complete);
}
