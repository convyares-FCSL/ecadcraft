//! Which way round a device works: only one with a polarity minds, by the rule Checks has for a reversed one.

use ecad_electrical::circuits::simulation::model::{Figures, Part};
use ecad_electrical::circuits::simulation::run::{About, Run, State, What};
use ecad_electrical::devices::polarity::has_polarity;
use ecad_model::objects::plc::{DigitalSignal, Signal};

use super::plc::card;
use super::*;

/// What a device does that is fed with 24 V DC, and whether it is said to be the wrong way round.
#[derive(Debug, PartialEq)]
struct Fed {
    works: bool,
    said: bool,
    minds: bool,
}

/// Device `make` makes, with its two points on 24V and 0V, in that order.
fn fed(make: impl FnOnce(&mut Board) -> DeviceId, [on_24v, on_0v]: [&'static str; 2]) -> Fed {
    let mut b = Board::new();
    let device = make(&mut b);
    b.dc_24v();
    b.arrow_to(1, "24V", (device, on_24v));
    b.arrow_to(1, "0V", (device, on_0v));
    let t = Tested::of(b);
    let [part] = t.read.devices_of(device) else { panic!("one part") };
    let part = Part(*part);
    let mut run = Run::new(t.read.circuit.clone(), Figures::default());
    run.advance(100);
    let works = matches!(run.state(part), Some(State::On | State::PulledIn | State::Working | State::Lit));
    let said = run.notices().iter().any(|n| n.about == About::Device(part) && n.what == What::Reversed);
    // A sensor senses nothing, so what tells is whether its electronics have their supply.
    let works = works || matches!(t.one(device).kind, Some(Kind::FedSensor(_))) && !said && run.why_off(part).is_none();
    Fed { works, said, minds: has_polarity(&t.doc, device) }
}

fn own_polarity(b: &mut Board, c: DeviceId, minds: bool) {
    b.edit(move |p| p.devices.get_mut(&c).unwrap().has_polarity = Some(minds));
}

const RIGHT: Fed = Fed { works: true, said: false, minds: true };
const REVERSED: Fed = Fed { works: false, said: true, minds: true };
const EITHER_WAY: Fed = Fed { works: true, said: false, minds: false };

#[test]
fn a_sensor_works_one_way_round_unless_it_says_otherwise() {
    let sensor = |b: &mut Board| b.place(1, K::Prox3);
    let said = |ends| {
        let f = fed(sensor, ends);
        (f.said, f.minds)
    };
    assert_eq!((said(["1", "3"]), said(["3", "1"])), ((false, true), (true, true)));
    let free = |b: &mut Board| {
        let c = b.place(1, K::Prox3);
        own_polarity(b, c, false);
        c
    };
    let free = fed(free, ["3", "1"]);
    assert_eq!((free.said, free.minds), (false, false));
}

#[test]
fn a_card_works_one_way_round() {
    let make = |b: &mut Board| {
        let c = b.place(1, K::Plcdi);
        b.set(c, |t| *t = DeviceType::PlcSlot(card(&[(Signal::DigitalIn(DigitalSignal::Dc24v), 1)])));
        c
    };
    assert_eq!(fed(make, ["L+", "M"]), RIGHT);
    assert_eq!(fed(make, ["M", "L+"]), REVERSED);
}

#[test]
fn a_plain_coil_and_valve_work_either_way_and_electronic_ones_do_not() {
    for (key, ends) in [(K::Coil, ["A1", "A2"]), (K::Valve, ["A1", "A2"]), (K::Lamp, ["X1", "X2"])] {
        let [plus, minus] = ends;
        let plain = |b: &mut Board| b.place(1, key);
        assert_eq!(fed(plain, ends), EITHER_WAY, "{key:?}");
        assert_eq!(fed(plain, [minus, plus]), EITHER_WAY, "{key:?}");
        // One with a diode or electronics in it is said to have a polarity.
        let electronic = |b: &mut Board| {
            let c = b.place(1, key);
            own_polarity(b, c, true);
            c
        };
        assert_eq!(fed(electronic, ends), RIGHT, "{key:?}");
        assert_eq!(fed(electronic, [minus, plus]), REVERSED, "{key:?}");
    }
}

/// What it gives is by its marks, not by what is wired to them: with its outputs swapped, what it feeds has its supply reversed.
#[test]
fn a_supply_with_its_outputs_swapped_feeds_the_wrong_way_round() {
    for swapped in [false, true] {
        let mut b = Board::new();
        b.incoming();
        let (psu, sensor) = (b.place(1, K::Psu), b.place(1, K::Prox3));
        b.set(psu, |t| {
            let rating = Psu { input: volts(230.0, Current::Ac), output: volts(24.0, Current::Dc), ..Psu::default() };
            *t = DeviceType::PowerSupply(PowerSupply::Psu(rating));
        });
        b.arrow_to(1, "L1", (psu, "L"));
        b.arrow_to(1, "N", (psu, "N"));
        let [to_24v, to_0v] = if swapped { ["-", "+"] } else { ["+", "-"] };
        b.wire(1, &[(psu, to_24v), (sensor, "1")]);
        b.wire(1, &[(psu, to_0v), (sensor, "3")]);
        b.carries((sensor, "1"), "24V");
        b.carries((sensor, "3"), "0V");
        b.dc_24v();
        let t = Tested::of(b);
        let mut run = Run::new(t.read.circuit.clone(), Figures::default());
        run.advance(100);
        let [plus, minus] = ["1", "3"].map(|l| t.at((sensor, l)));
        let volts = run.between(plus, minus).unwrap_or_default().dc;
        assert_eq!(volts.round(), if swapped { -24.0 } else { 24.0 });
        assert_eq!(run.notices().iter().any(|n| n.what == What::Reversed), swapped, "{:?}", run.notices());
        // It is told at the supply too.
        let at_supply = run.notices().iter().any(|n| n.about == About::Device(Part(t.read.devices_of(psu)[0])) && n.what == What::OutputSwapped);
        assert_eq!(at_supply, swapped, "{:?}", run.notices());
    }
}
