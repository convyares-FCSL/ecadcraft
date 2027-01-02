//! Volts and amps at one moment.

use ecad_simulation::solve::Flow;

use super::*;

#[test]
fn two_lamps_in_series_get_half_each() {
    let mut d = Drawing::default();
    d.one_phase();
    let first = d.lamp("L", "middle", 230.0, Some(1.0));
    d.lamp("middle", "N", 230.0, Some(1.0));
    let b = d.tried();
    near(b.volts("L", "middle"), 115.0);
    near(b.volts("middle", "N"), 115.0);
    near(b.run.drawn(first).unwrap().amps, 0.5);
    assert_eq!(b.state(first), State::Off, "half its voltage does not light it");
    assert!(matches!(b.of(first)[..], [What::TooLow { rated: 230.0, .. }]), "and it is said why: {:?}", b.notices());
}

#[test]
fn a_cut_neutral_leaves_the_far_side_of_the_lamp_live() {
    let mut d = Drawing::default();
    d.one_phase();
    d.wire("L", "lamp 1");
    let neutral = d.wire("lamp 2", "N");
    let lamp = d.lamp("lamp 1", "lamp 2", 230.0, Some(1.0));
    let mut b = d.tried();
    assert_eq!(b.state(lamp), State::Lit);
    assert!(!b.is_live("lamp 2"));
    b.act(Act::Cut(neutral));
    assert_eq!(b.state(lamp), State::Off);
    assert!(b.is_live("lamp 2"));
    near(b.volts("lamp 2", "N"), 230.0);
    near(b.amps(neutral), 0.0);
    b.act(Act::MendWire(neutral));
    assert_eq!(b.state(lamp), State::Lit);
}

#[test]
fn phases_have_400_v_between_them_and_230_v_to_neutral() {
    let mut d = Drawing::default();
    let mains = d.three_phases();
    let mut b = d.tried();
    for (x, y) in [("L1", "L2"), ("L2", "L3"), ("L3", "L1")] {
        near(b.volts(x, y), 230.0 * 3.0_f64.sqrt());
        near(b.volts(x, "N"), 230.0);
    }
    b.act(Act::Lose(mains));
    assert!(!b.is_live("L1"));
    assert_eq!(b.run.between(b.names["L1"], b.names["N"]), None);
}

#[test]
fn amps_add_up_in_the_wire_that_feeds_and_go_out_and_back() {
    let mut d = Drawing::default();
    d.one_phase();
    let feed = d.wire("L", "a");
    let on = d.wire("b", "a");
    d.wire("c", "a");
    let back = d.wire("d", "N");
    d.lamp("b", "d", 230.0, Some(2.0));
    d.lamp("c", "d", 230.0, Some(3.0));
    let b = d.tried();
    near(b.amps(feed), 5.0);
    near(b.amps(on), 2.0);
    near(b.amps(back), 5.0);
    let flow = |w| b.run.wire(w).unwrap().flow;
    assert_eq!((flow(feed), flow(on), flow(back)), (Some(Flow::Ahead), Some(Flow::Back), Some(Flow::Ahead)));
}

#[test]
fn three_phase_motor_draws_its_current_in_each_line() {
    let mut d = Drawing::default();
    d.three_phases();
    let lines = [("L1", "U"), ("L2", "V"), ("L3", "W")].map(|(a, b)| d.wire(a, b));
    let motor = d.load(Shows::Turns, &["U", "V", "W"], rated(230.0 * 3.0_f64.sqrt(), Some(3.5)));
    let b = d.tried();
    for line in lines {
        near(b.amps(line), 3.5);
        assert_eq!(b.run.wire(line).unwrap().flow, Some(Flow::Ahead));
    }
    near(b.run.drawn(motor).unwrap().amps, 3.5);
}

#[test]
fn a_load_that_does_not_say_its_amps_leaves_what_feeds_it_incomplete() {
    let mut d = Drawing::default();
    d.one_phase();
    let feed = d.wire("L", "a");
    let known = d.wire("a", "b");
    let unknown = d.wire("a", "c");
    let supply_in = d.wire("a", "psu L");
    let supply_out = d.wire("+", "e");
    d.lamp("b", "N", 230.0, Some(2.0));
    let lamp = d.lamp("c", "N", 230.0, None);
    let supply = d.supply_24v(["psu L", "N"], ["+", "-"], None);
    d.lamp("e", "-", 24.0, None);
    let b = d.tried();
    assert_eq!(b.state(lamp), State::Lit, "it works all the same");
    let complete = |w| b.run.wire(w).unwrap().complete;
    assert_eq!([feed, known, unknown, supply_in, supply_out].map(complete), [false, true, false, false, false]);
    assert!(!b.run.drawn(supply).unwrap().complete);
}

#[test]
fn a_load_in_series_with_one_that_does_not_say_its_amps_is_incomplete_too() {
    let mut d = Drawing::default();
    d.one_phase();
    let feed = d.wire("L", "a");
    d.lamp("a", "middle", 230.0, Some(1.0));
    d.lamp("middle", "N", 230.0, None);
    let b = d.tried();
    assert!(!b.run.wire(feed).unwrap().complete);
}

#[test]
fn a_supply_draws_the_power_it_gives_and_dies_with_its_input() {
    let mut d = Drawing::default();
    d.one_phase();
    let feed = d.wire("L", "psu L");
    let supply = d.supply_24v(["psu L", "N"], ["+", "-"], Some(10.0));
    let lamp = d.lamp("+", "-", 24.0, Some(5.0));
    let mut b = d.tried();
    near(b.volts("+", "-"), 24.0);
    near(b.amps(feed), 120.0 / 230.0);
    assert_eq!((b.state(supply), b.state(lamp)), (State::On, State::Lit));
    assert_eq!(b.run.between(b.names["+"], b.names["N"]), None, "nothing joins the two sides");
    b.act(Act::Cut(feed));
    assert_eq!((b.state(supply), b.state(lamp)), (State::Off, State::Off));
    assert!(!b.is_live("+"));
    b.act(Act::MendWire(feed));
    assert_eq!((b.state(supply), b.state(lamp)), (State::On, State::Lit));
}

#[test]
fn a_transformer_feeds_a_supply() {
    let mut d = Drawing::default();
    d.one_phase();
    let (input, output) = (["L", "N"].map(|p| d.point(p)), ["T 1", "T 2"].map(|p| d.point(p)));
    let transformer =
        Supply { input: Some(input), input_volts: Some(230.0), output, output_volts: 48.0, output_dc: false, output_amps: None, is_swapped: false };
    let transformer = d.device(Some(Kind::Supply(transformer)), &[]);
    let (input, output) = (["T 1", "T 2"].map(|p| d.point(p)), ["+", "-"].map(|p| d.point(p)));
    let second =
        Supply { input: Some(input), input_volts: Some(48.0), output, output_volts: 24.0, output_dc: true, output_amps: None, is_swapped: false };
    d.device(Some(Kind::Supply(second)), &[]);
    d.lamp("+", "-", 24.0, Some(2.0));
    let b = d.tried();
    near(b.volts("T 1", "T 2"), 48.0);
    assert_eq!(b.run.volts(b.names["T 1"]).dc, 0.0);
    near(b.run.drawn(transformer).unwrap().amps, 1.0);
}

#[test]
fn a_ring_loses_nothing_when_it_is_cut_once() {
    let mut d = Drawing::default();
    d.one_phase();
    let ring = [d.wire("L", "a"), d.wire("a", "b"), d.wire("b", "L")];
    let lamp = d.lamp("b", "N", 230.0, Some(1.0));
    let mut b = d.tried();
    near(ring.map(|w| b.amps(w)).iter().sum::<f64>(), 1.0);
    b.act(Act::Cut(ring[2]));
    assert_eq!(b.state(lamp), State::Lit);
    near(b.amps(ring[0]), 1.0);
}

#[test]
fn ac_and_dc_on_one_point_are_said_once() {
    let mut d = Drawing::default();
    d.one_phase();
    d.supply_24v(["L", "N"], ["+", "-"], Some(5.0));
    let wrong = d.wire("L", "+");
    d.lamp("+", "-", 24.0, Some(1.0));
    d.wire("-", "far");
    let mut b = d.tried();
    b.run.advance(50);
    let mixed: Vec<_> = b.notices().iter().filter(|n| matches!(n.what, What::Mixed { .. })).collect();
    assert_eq!(mixed.len(), 1);
    b.act(Act::Cut(wrong));
    assert!(b.notices().is_empty());
}

#[test]
fn a_device_of_no_kind_lets_nothing_through() {
    let mut d = Drawing::default();
    d.one_phase();
    let grey = d.device(None, &[("L", "a", NC)]);
    let mut b = d.tried();
    assert_eq!((b.is_live("a"), b.state(grey)), (false, State::Unknown));
    assert!(b.run.act(Act::Press(grey)).is_err());
}
