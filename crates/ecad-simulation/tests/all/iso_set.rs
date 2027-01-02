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

fn typed(b: &mut Board, supply: DeviceId, volts: f64) {
    b.set(supply, |t| {
        let ecad_model::DeviceType::PowerSupply(ecad_model::objects::devices::PowerSupply::Transformer(p)) = t else { panic!("a transformer") };
        p.output = super::reader::volts(volts, ecad_model::geometry::units::Current::Ac);
    });
}

fn across(t: &Tried, a: At, b: At) -> f64 {
    let point = |(device, label): At| t.point((device, label));
    t.run.between(point(a), point(b)).map_or(0.0, |v| v.size())
}

/// An ammeter and a choke stand in the line and carry it on.
#[test]
fn what_stands_in_the_line_carries_it_on() {
    for key in [K::Ammeter, K::Inductor] {
        let mut b = Board::new();
        b.dc_24v();
        let between = b.place(1, key);
        let lamp = lamp_behind(&mut b, (between, "1"), (between, "2"));
        let t = Tried::of(&b.finish(), "{}");
        assert!(is_lit(&t, lamp), "{key:?}");
    }
}

/// An LED lights as a lamp does.
#[test]
fn an_led_lights_while_it_is_fed() {
    for fed in [true, false] {
        let mut b = Board::new();
        b.dc_24v();
        let led = b.place(1, K::Led);
        if fed {
            b.arrow_to(1, "24V", (led, "A"));
        }
        b.arrow_to(1, "0V", (led, "K"));
        assert_eq!(is_lit(&Tried::of(&b.finish(), "{}"), led), fed);
    }
}

/// A battery is fed by nothing.
#[test]
fn a_battery_gives_its_voltage_by_itself() {
    let mut b = Board::new();
    b.dc_24v();
    let (battery, lamp) = (b.place(1, K::Battery), b.place(1, K::Lamp));
    b.wire(1, &[(battery, "+"), (lamp, "X1")]);
    b.wire(1, &[(lamp, "X2"), (battery, "-")]);
    b.carries((battery, "+"), "24V");
    let t = Tried::of(&b.finish(), "{}");
    assert_eq!((t.state(battery), t.state(lamp)), (State::On, State::Lit));
}

/// What the symbol starts with, wired to the mains with its points from `to`.
fn on_the_mains(b: &mut Board, device: DeviceId, to: &[(&str, &'static str)]) {
    b.incoming();
    for (line, point) in to {
        b.arrow_to(1, line, (device, *point));
    }
}

#[test]
fn a_three_phase_transformer_gives_its_voltage_between_every_two_lines() {
    for turning in [["1U", "1V", "1W"], ["1V", "1U", "1W"]] {
        let mut b = Board::new();
        let (trafo, motor) = (b.place(1, K::Trafo3), b.place(1, K::Motor3));
        on_the_mains(&mut b, trafo, &[("L1", turning[0]), ("L2", turning[1]), ("L3", turning[2])]);
        for (from, to) in [("2U", "U1"), ("2V", "V1"), ("2W", "W1")] {
            b.wire(1, &[(trafo, from), (motor, to)]);
        }
        typed(&mut b, trafo, 200.0);
        let mut t = Tried::of(&b.finish(), "{}");
        t.run.advance(20_000);
        for (x, y) in [("2U", "2V"), ("2V", "2W"), ("2W", "2U")] {
            let volts = across(&t, (trafo, x), (trafo, y));
            assert!((volts - 200.0).abs() < 0.5, "{x} to {y}: {volts}");
        }
        assert!(matches!(t.state(motor), State::Turning { .. }), "{:?}", t.state(motor));
    }
}

/// What is typed is the voltage over the whole winding; to the tap in its middle it is half.
#[test]
fn a_centre_tap_halves_the_voltage() {
    let mut b = Board::new();
    let trafo = b.place(1, K::Trafoct);
    on_the_mains(&mut b, trafo, &[("L1", "1U1"), ("N", "1U2")]);
    typed(&mut b, trafo, 110.0);
    let t = Tried::of(&b.finish(), "{}");
    for (x, y, volts) in [("2U1", "2U2", 110.0), ("2U1", "0", 55.0), ("0", "2U2", 55.0)] {
        let is = across(&t, (trafo, x), (trafo, y));
        assert!((is - volts).abs() < 0.1, "{x} to {y}: {is}");
    }
}

#[test]
fn a_transformer_works_from_whichever_tap_is_wired() {
    for to in [[("L1", "230"), ("N", "0")], [("L1", "400"), ("L2", "0")]] {
        let mut b = Board::new();
        let (trafo, lamp) = (b.place(1, K::Trafotap), b.place(1, K::Lamp));
        on_the_mains(&mut b, trafo, &to);
        b.wire(1, &[(trafo, "24V"), (lamp, "X1")]);
        b.wire(1, &[(trafo, "0V"), (lamp, "X2")]);
        typed(&mut b, trafo, 24.0);
        let t = Tried::of(&b.finish(), "{}");
        let volts = across(&t, (trafo, "24V"), (trafo, "0V"));
        assert!((volts - 24.0).abs() < 0.1, "{to:?}: {volts}");
        assert_eq!(t.state(lamp), State::Lit, "{to:?}");
    }
}

#[test]
fn a_filter_passes_each_line_on_and_joins_none() {
    for (key, lines) in
        [(K::Filter1, vec![("L1", "L", "L'"), ("N", "N", "N'")]), (K::Filter3, vec![("L1", "L1", "L1'"), ("L2", "L2", "L2'"), ("L3", "L3", "L3'")])]
    {
        let mut b = Board::new();
        let filter = b.place(1, key);
        on_the_mains(&mut b, filter, &lines.iter().map(|(line, to, _)| (*line, *to)).collect::<Vec<_>>());
        let t = Tried::of(&b.finish(), "{}");
        for (_, near, far) in &lines {
            assert!(across(&t, (filter, near), (filter, far)) < 0.1, "{key:?} {near}");
        }
        assert!(across(&t, (filter, lines[0].2), (filter, lines[1].2)) > 200.0, "{key:?}");
    }
}

/// Its six ends joined as in delta, which turns it.
#[test]
fn a_motor_with_six_terminals_turns_in_delta() {
    let mut b = Board::new();
    let motor = b.place(1, K::Motor6);
    on_the_mains(&mut b, motor, &[("L1", "U1"), ("L2", "V1"), ("L3", "W1"), ("L1", "W2"), ("L2", "U2"), ("L3", "V2")]);
    let mut t = Tried::of(&b.finish(), "{}");
    t.run.advance(20_000);
    assert!(matches!(t.state(motor), State::Turning { forward: true, .. }), "{:?}", t.state(motor));
}

#[test]
fn what_only_draws_a_current_works_while_it_is_fed() {
    for (key, dc, [a, z]) in [
        (K::Lightemitter, true, ["1", "3"]),
        (K::Netswitch, true, ["+", "-"]),
        (K::Resistor, true, ["1", "2"]),
        (K::Voltmeter, true, ["1", "2"]),
        (K::Hourmeter, true, ["1", "2"]),
        (K::Outlet, false, ["L", "N"]),
    ] {
        for fed in [true, false] {
            let mut b = Board::new();
            b.incoming();
            b.dc_24v();
            let device = b.place(1, key);
            let [from, back] = if dc { ["24V", "0V"] } else { ["L1", "N"] };
            if fed {
                b.arrow_to(1, from, (device, a));
            }
            b.arrow_to(1, back, (device, z));
            let t = Tried::of(&b.finish(), "{}");
            assert_eq!(t.state(device), if fed { State::Working } else { State::Off }, "{key:?} fed {fed}");
        }
    }
}
