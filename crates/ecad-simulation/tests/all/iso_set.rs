//! The built-in symbols that draw themselves do with more contacts and poles what they do with one, and the others of the set do what they stand for.

use ecad_electrical::symbols::StarterKey as K;
use ecad_model::DeviceId;
use ecad_simulation::run::{Act, State};

use super::grey::Tried;
use super::reader::{At, Board};

/// 24 V to `from`, and from `to` through a lamp to 0 V.
fn lamp_behind(b: &mut Board, from: At, to: At) -> DeviceId {
    b.arrow_to(1, "24V", from);
    let lamp = b.place(1, K::Lamp);
    b.wire(1, &[to, (lamp, "X1")]);
    b.arrow_to(1, "0V", (lamp, "X2"));
    lamp
}

fn is_lit(t: &Tried, lamp: DeviceId) -> bool {
    t.state(lamp) == State::Lit
}

/// The contact that was added last opens or closes with the first.
#[test]
fn every_contact_of_a_switch_with_more_moves_with_it() {
    for (key, n, last, closed) in [
        (K::Estop, 3, ["31", "32"], true),
        (K::Estop, 1, ["11", "12"], true),
        (K::Pbno, 4, ["43", "44"], false),
        (K::Pbnc, 2, ["21", "22"], true),
        (K::Sel, 2, ["23", "24"], false),
        (K::Latchno, 3, ["33", "34"], false),
        (K::Latchnc, 2, ["21", "22"], true),
        (K::Selnc, 2, ["21", "22"], true),
        (K::Keyno, 2, ["23", "24"], false),
    ] {
        let mut b = Board::new();
        b.dc_24v();
        let switch = b.place(1, key);
        if b.doc().connection_points_of(switch).count() != 2 * n {
            b.draws(switch, n);
        }
        let lamp = lamp_behind(&mut b, (switch, last[0]), (switch, last[1]));
        let mut t = Tried::of(&b.finish(), "{}");
        assert_eq!(is_lit(&t, lamp), closed, "{key:?} at rest");
        t.act(Act::Press, switch);
        assert_eq!(is_lit(&t, lamp), !closed, "{key:?} worked");
    }
}

#[test]
fn every_contact_of_a_sensor_with_more_moves_with_it() {
    for (key, last, closed) in
        [(K::Tempno, ["23", "24"], false), (K::Tempnc, ["21", "22"], true), (K::Floatno, ["23", "24"], false), (K::Interlocknc, ["21", "22"], true)]
    {
        let mut b = Board::new();
        b.dc_24v();
        let sensor = b.place(1, key);
        b.draws(sensor, 2);
        let lamp = lamp_behind(&mut b, (sensor, last[0]), (sensor, last[1]));
        let mut t = Tried::of(&b.finish(), "{}");
        assert_eq!(is_lit(&t, lamp), closed, "{key:?} at rest");
        t.act(|device| Act::Sense { device, on: true }, sensor);
        assert_eq!(is_lit(&t, lamp), !closed, "{key:?} sensed");
    }
}

#[test]
fn every_pole_of_a_breaker_with_more_switches_with_it() {
    for (key, n, last) in
        [(K::Mcb1, 4, ["7", "8"]), (K::Mccb, 4, ["7", "8"]), (K::Isolator, 4, ["7", "8"]), (K::Isolatorfuse, 1, ["1", "2"]), (K::Rcd, 3, ["5", "6"])]
    {
        let mut b = Board::new();
        b.dc_24v();
        let switch = b.place(1, key);
        b.draws(switch, n);
        let lamp = lamp_behind(&mut b, (switch, last[0]), (switch, last[1]));
        let mut t = Tried::of(&b.finish(), "{}");
        t.act(|device| Act::Switch { device, on: true }, switch);
        assert!(is_lit(&t, lamp), "{key:?} on");
        t.act(|device| Act::Switch { device, on: false }, switch);
        assert!(!is_lit(&t, lamp), "{key:?} off");
    }
}

/// The selector goes back to 0 from where its symbol says, when it is let go.
#[test]
fn a_selector_springs_back_from_where_its_symbol_says() {
    for (key, stays_in_1) in [(K::Sel3back, false), (K::Sel3back2, true)] {
        let mut b = Board::new();
        b.dc_24v();
        let selector = b.place(1, key);
        let lamps = [["13", "14"], ["23", "24"]].map(|[a, z]| lamp_behind(&mut b, (selector, a), (selector, z)));
        let mut t = Tried::of(&b.finish(), "{}");
        let lit = |t: &Tried| lamps.map(|lamp| is_lit(t, lamp));
        assert_eq!(lit(&t), [false, false], "{key:?}");
        for (position, held, after) in [(0, [true, false], [stays_in_1, false]), (2, [false, true], [false, false])] {
            t.act(|device| Act::Turn { device, position }, selector);
            assert_eq!(lit(&t), held, "{key:?} in {position}");
            t.act(Act::LetGo, selector);
            assert_eq!(lit(&t), after, "{key:?} let go in {position}");
        }
    }
}

/// The contacts of a trip stand on another page than their relay, and move when it trips.
#[test]
fn a_trip_contact_moves_when_its_overload_relay_trips() {
    let mut b = Board::new();
    b.dc_24v();
    let relay = b.place(1, K::Overload3);
    b.add(1, K::Otripnc, relay);
    b.add(1, K::Otripno, relay);
    let (runs, fault) = (lamp_behind(&mut b, (relay, "95"), (relay, "96")), lamp_behind(&mut b, (relay, "97"), (relay, "98")));
    let mut t = Tried::of(&b.finish(), "{}");
    assert_eq!((is_lit(&t, runs), is_lit(&t, fault)), (true, false));
    t.act(Act::Trip, relay);
    assert_eq!((is_lit(&t, runs), is_lit(&t, fault)), (false, true));
}

/// A converter and a supply with a battery give their voltage when they are fed.
#[test]
fn a_converter_and_a_ups_feed_what_is_behind_them() {
    for (key, [plus, minus], [out, back]) in [(K::Dcdc, ["+IN", "-IN"], ["+", "-"]), (K::Ups, ["+", "-"], ["OUT+", "OUT-"])] {
        let mut b = Board::new();
        b.dc_24v();
        let supply = b.place(1, key);
        b.arrow_to(1, "24V", (supply, plus));
        b.arrow_to(1, "0V", (supply, minus));
        let lamp = b.place(1, K::Lamp);
        b.wire(1, &[(supply, out), (lamp, "X1")]);
        b.wire(1, &[(lamp, "X2"), (supply, back)]);
        b.set(supply, |t| {
            let ecad_model::DeviceType::PowerSupply(ecad_model::objects::devices::PowerSupply::Psu(p)) = t else { panic!("a power supply") };
            p.output = super::reader::volts(24.0, ecad_model::geometry::units::Current::Dc);
        });
        let t = Tried::of(&b.finish(), "{}");
        assert_eq!((t.state(supply), t.state(lamp)), (State::On, State::Lit), "{key:?}");
    }
}
