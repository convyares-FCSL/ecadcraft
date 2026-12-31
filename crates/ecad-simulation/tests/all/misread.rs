//! What a drawing says and a person would not notice: a name typed twice, a feeder that looks like the way in, and what must be typed for three
//! phases. And what is drawn right and looks like it, of which nothing is told.

use ecad_electrical::symbols::StarterKey as K;
use ecad_model::connectivity::supply::Supply;
use ecad_model::connectivity::wiring::PotentialKind as P;
use ecad_model::geometry::units::{Amps, Volts};
use ecad_model::objects::devices::{self, MotorKind};
use ecad_model::{DeviceId, DeviceType};
use ecad_simulation::read::{Doubt, TakenFor};
use ecad_simulation::run::{Act, State};

use super::fed_side::{note, protects};
use super::grey::{Tried, line};
use super::reader::{At, Board};

const ONE_PHASE: Supply = Supply::Ac1 { line_to_neutral: Volts(230.0), line_to_line: None, frequency: None };
const DC: Supply = Supply::Dc { nominal: Volts(24.0) };

/// All that is told of the drawing, in words.
fn told(t: &Tried) -> Vec<String> {
    let of_lines =
        t.read.supposed.iter().map(|s| format!("{} {:?} {}", t.potential_name(s.line), s.taken, t.name(t.read.circuit.devices[s.by.0].id)));
    of_lines.chain(t.read.doubts.iter().map(|d| d.sentence(|is| t.called(is)).english())).collect()
}

fn lamp(b: &mut Board, page: u128, from: &str, to: &str) -> DeviceId {
    let lamp = b.place(page, K::Lamp);
    b.arrow_to(page, from, (lamp, "X1"));
    b.arrow_to(page, to, (lamp, "X2"));
    lamp
}

fn terminal(b: &mut Board, at: At, name: Option<&'static str>) -> DeviceId {
    let x = b.terminal(1, K::TerminalBlock2, None, "1");
    b.wire(1, &[(x, "1"), at]);
    name.into_iter().for_each(|name| b.carries(at, name));
    x
}

fn no_supply(b: &mut Board, name: &'static str, kind: P) {
    b.potential(name, move |p| (p.kind, p.supply, p.follows_incoming) = (Some(kind), None, false));
}

fn switch(t: &mut Tried, device: DeviceId, on: bool) {
    t.act(|device| Act::Switch { device, on }, device);
}

// ---- One name behind two breakers.

/// L1 through F1 and through F2, both to 1L1, with a lamp on page 2.
#[test]
fn one_name_typed_behind_two_breakers_is_told_with_both_places() {
    for is_potential in [true, false] {
        let mut b = Board::new();
        b.incoming();
        if is_potential {
            no_supply(&mut b, "1L1", P::Phase);
        }
        let breakers = [K::Mcb1; 2].map(|key| protects(&mut b, key));
        for breaker in breakers {
            b.arrow_to(1, "L1", (breaker, "1"));
            b.arrow_to(1, "1L1", (breaker, "2"));
        }
        let lamp = lamp(&mut b, 2, "1L1", "N");
        let mut t = Tried::of(&b.finish(), "{}");
        for breaker in breakers {
            switch(&mut t, breaker, false);
            assert_eq!(t.state(lamp), State::Lit, "the other one feeds it");
            switch(&mut t, breaker, true);
        }
        let told = told(&t);
        let places = breakers.map(|breaker| format!("{}:2", t.name(breaker))).join(", ");
        assert!(matches!(told.as_slice(), [one] if one.contains(&places) && one.contains("a name of its own")), "{told:?}, {places}");
        assert_eq!(matches!(t.read.doubts[0], Doubt::BehindTwo { line: Some(_), .. }), is_potential);
    }
}

/// One of them comes from a breaker ahead of it, and each has three poles: they are told once.
#[test]
fn two_breakers_at_another_depth_are_told_once_for_all_their_poles() {
    let mut b = Board::new();
    b.incoming();
    let [first, second, ahead] = [K::Mcb3; 3].map(|key| b.place(1, key));
    for (name, out, [fed, load]) in [("L1", "1L1", ["1", "2"]), ("L2", "1L2", ["3", "4"]), ("L3", "1L3", ["5", "6"])] {
        no_supply(&mut b, out, P::Phase);
        b.arrow_to(1, name, (ahead, fed));
        b.wire(1, &[(ahead, load), (first, fed)]);
        b.arrow_to(1, name, (second, fed));
        b.arrow_to(1, out, (first, load));
        b.arrow_to(1, out, (second, load));
    }
    let t = Tried::of(&b.finish(), "{}");
    assert!(matches!(told(&t).as_slice(), [one] if one.contains(&format!("{}:2", t.name(second)))), "{:?}", told(&t));
}

/// A line drawn past a fuse joins L1 to 1L1: both names are on one conductor, and L1 is live on all of it.
#[test]
fn a_line_with_a_supply_drawn_onto_one_with_none_keeps_its_voltage() {
    for bridged in [false, true] {
        let mut b = Board::new();
        b.incoming();
        no_supply(&mut b, "1L1", P::Phase);
        let fuse = protects(&mut b, K::Fuse);
        b.arrow_to(1, "L1", (fuse, "1"));
        b.arrow_to(1, "1L1", (fuse, "2"));
        if bridged {
            b.wire(1, &[(fuse, "1"), (fuse, "2")]);
        }
        let lamps = ["L1", "1L1"].map(|name| lamp(&mut b, 2, name, "N"));
        let mut t = Tried::of(&b.finish(), "{}");
        assert_eq!(lamps.map(|h| t.state(h)), [State::Lit; 2], "bridged {bridged}");
        t.act(Act::Trip, fuse);
        assert_eq!(lamps.map(|h| t.state(h)), [State::Lit, if bridged { State::Lit } else { State::Off }], "bridged {bridged}");
    }
}

/// What is right and looks alike.
#[test]
fn what_is_meant_to_be_fed_from_two_sides_is_not_told() {
    type Draw = fn(&mut Board);
    let cases: [(&str, Draw); 7] = [
        ("a line drawn between the two: a real parallel feed", |b| {
            let [f1, f2] = [K::Mcb1; 2].map(|key| protects(b, key));
            [f1, f2].into_iter().for_each(|f| b.arrow_to(1, "L1", (f, "1")));
            b.wire(1, &[(f1, "2"), (f2, "2")]);
            b.arrow_to(1, "1L1", (f1, "2"));
        }),
        ("a disconnect past a breaker: a bypass", |b| {
            let (breaker, bypass) = (protects(b, K::Mcb1), b.place(1, K::Isolator3));
            for device in [breaker, bypass] {
                b.arrow_to(1, "L1", (device, "1"));
                b.arrow_to(1, "1L1", (device, "2"));
            }
        }),
        ("one supply to several breakers, each with a name of its own", |b| {
            for name in ["1L1", "2L1", "3L1"] {
                no_supply(b, name, P::Phase);
                let breaker = protects(b, K::Mcb1);
                b.arrow_to(1, "L1", (breaker, "1"));
                b.arrow_to(1, name, (breaker, "2"));
                lamp(b, 2, name, "N");
            }
        }),
        ("a contact behind each breaker: one of them is chosen", |b| {
            for _ in 0..2 {
                let (breaker, button) = (protects(b, K::Mcb1), b.place(1, K::Pbno));
                b.arrow_to(1, "L1", (breaker, "1"));
                b.wire(1, &[(breaker, "2"), (button, "13")]);
                b.arrow_to(1, "1L1", (button, "14"));
            }
        }),
        ("two power supplies onto one line", |b| {
            for name in ["24V_A", "24V_B"] {
                no_supply(b, name, P::DcPlus);
                let (psu, fuse) = (b.place(1, K::Psu), protects(b, K::Fuse));
                b.arrow_to(1, "L1", (psu, "L"));
                b.arrow_to(1, "N", (psu, "N"));
                b.arrow_to(1, "0V", (psu, "-"));
                b.wire(1, &[(psu, "+"), (fuse, "1")]);
                b.arrow_to(1, "24V", (fuse, "2"));
            }
        }),
        ("the neutral behind two breakers that open it too", |b| {
            no_supply(b, "1N", P::Neutral);
            for name in ["2L1", "3L1"] {
                no_supply(b, name, P::Phase);
                let both = b.place(1, K::Mcb2);
                b.arrow_to(1, "L1", (both, "1"));
                b.arrow_to(1, "N", (both, "3"));
                b.arrow_to(1, name, (both, "2"));
                b.arrow_to(1, "1N", (both, "4"));
            }
        }),
        ("a ring over terminals, from two breakers", |b| {
            let ring = [K::Mcb1; 2].map(|key| protects(b, key));
            ring.into_iter().for_each(|f| b.arrow_to(1, "L1", (f, "1")));
            let x = b.terminal(1, K::TerminalBlock2, None, "1");
            ring.into_iter().for_each(|f| b.wire(1, &[(f, "2"), (x, "1")]));
        }),
    ];
    for (case, draw) in cases {
        let mut b = Board::new();
        b.incoming();
        no_supply(&mut b, "1L1", P::Phase);
        no_supply(&mut b, "24V", P::DcPlus);
        no_supply(&mut b, "0V", P::Dc0V);
        draw(&mut b);
        assert_eq!(told(&Tried::of(&b.finish(), "{}")), Vec::<String>::new(), "{case}");
    }
}

// ---- A feeder that looks like the way in.

/// L1 by an arrow at the lower side of a breaker and terminals at the upper: as an intake is drawn. With nothing on L1 it is told, whichever is
/// drawn first; when L1 goes to something it is a main switch.
#[test]
fn a_feeder_to_terminals_with_no_intake_drawn_is_told() {
    for (key, named, arrow_first, is_used) in
        [K::Mcb1, K::Fuse, K::Isolator3, K::Rcd2].into_iter().flat_map(|key| (0..8).map(move |n| (key, n & 1 > 0, n & 2 > 0, n & 4 > 0)))
    {
        let mut b = Board::new();
        b.incoming();
        let device = if matches!(key, K::Mcb1 | K::Fuse) { protects(&mut b, key) } else { b.place(1, key) };
        if arrow_first {
            b.arrow_to(1, "L1", (device, "2"));
        }
        terminal(&mut b, (device, "1"), named.then_some("L1"));
        if !arrow_first {
            b.arrow_to(1, "L1", (device, "2"));
        }
        if is_used {
            lamp(&mut b, 2, "L1", "N");
        }
        let t = Tried::of(&b.finish(), "{}");
        assert_eq!(note(&t), if is_used { vec![] } else { vec![TakenFor::FedHere] }, "{key:?}, {named}, {arrow_first}, L1 used {is_used}");
    }
}

/// L1 comes in at a terminal and goes through a breaker to 1L1, of which nothing is drawn yet: there is nothing to mix up.
#[test]
fn a_new_name_behind_a_breaker_with_nothing_on_it_yet_is_not_told() {
    for supply in [None, Some(ONE_PHASE)] {
        let mut b = Board::new();
        b.incoming();
        b.potential("1L1", move |p| (p.kind, p.supply, p.follows_incoming) = (Some(P::Phase), supply, false));
        let breaker = protects(&mut b, K::Mcb1);
        terminal(&mut b, (breaker, "1"), Some("L1"));
        b.arrow_to(1, "1L1", (breaker, "2"));
        assert_eq!(told(&Tried::of(&b.finish(), "{}")), Vec::<String>::new());
    }
}

/// Three poles, a disconnect and a breaker in a row: one row. Where one of its lines goes on, it is a main switch.
#[test]
fn a_feeder_of_three_phases_is_told_once() {
    for is_used in [false, true] {
        let mut b = Board::new();
        b.incoming();
        let (main, next) = (b.place(1, K::Isolator3), b.place(1, K::Mcb3));
        for (name, [up, down]) in [("L1", ["1", "2"]), ("L2", ["3", "4"]), ("L3", ["5", "6"])] {
            terminal(&mut b, (main, up), None);
            b.wire(1, &[(main, down), (next, up)]);
            b.arrow_to(1, name, (next, down));
        }
        if is_used {
            lamp(&mut b, 2, "L2", "N");
        }
        let t = Tried::of(&b.finish(), "{}");
        assert_eq!(note(&t).len(), usize::from(!is_used), "{:?}", told(&t));
    }
}

/// What the note says settles it: with a name of its own behind the breaker, fed by that, the terminals are where it goes out.
#[test]
fn a_feeder_with_a_name_of_its_own_is_fed_from_its_arrow() {
    let mut b = Board::new();
    b.incoming();
    no_supply(&mut b, "1L1", P::Phase);
    let breaker = protects(&mut b, K::Mcb1);
    b.arrow_to(1, "L1", (breaker, "2"));
    let x = terminal(&mut b, (breaker, "1"), Some("1L1"));
    b.potential("1L1", move |p| p.fed_by = Some(breaker));
    let mut t = Tried::of(&b.finish(), "{}");
    assert_eq!((told(&t), t.is_live((x, "1"))), (vec![], true));
    switch(&mut t, breaker, false);
    assert_eq!((t.is_live((x, "1")), t.is_live((breaker, "2"))), (false, true));
}

// ---- A change-over between two intakes.

/// How the two are chosen between.
#[derive(Debug, Clone, Copy, PartialEq)]
enum By {
    Switch,
    TwoContactors,
    OneContactor,
}

#[test]
fn a_change_over_between_two_intakes_is_not_told() {
    for (by, at_terminals, out) in [By::Switch, By::TwoContactors, By::OneContactor]
        .into_iter()
        .flat_map(|by| [false, true].map(|at| (by, at)))
        .flat_map(|(by, at)| [None, Some(None), Some(Some(ONE_PHASE))].map(|out| (by, at, out)))
    {
        let case = format!("{by:?}, at terminals {at_terminals}, behind it {out:?}");
        let mut b = Board::new();
        b.incoming();
        line(&mut b, "G1", Some(ONE_PHASE));
        let load = lamp_to_n(&mut b);
        // From L1, from G1, and how each is chosen.
        let mut chosen = Vec::new();
        let mut ways = Vec::new();
        match by {
            By::Switch => {
                let over = b.place(1, K::Swco);
                b.wire(1, &[(over, "11"), (load, "X1")]);
                ways.extend([(over, "12"), (over, "14")].map(|at| b.point(at)));
                chosen.push(over);
            }
            By::TwoContactors | By::OneContactor => {
                let coils = [K::Coil; 2].map(|key| b.place(3, key));
                let poles = match by {
                    By::OneContactor => [b.add(1, K::Nc, coils[0]), b.add(1, K::No, coils[0])],
                    By::Switch | By::TwoContactors => [b.add(1, K::Power1, coils[0]), b.add(1, K::Power1, coils[1])],
                };
                for pole in poles {
                    let to = b.point((load, "X1"));
                    b.line(1, pole[1], to);
                    ways.push(pole[0]);
                }
            }
        }
        for (name, to) in ["L1", "G1"].into_iter().zip(ways) {
            // A lamp shows that each is there.
            let there = lamp_to_n(&mut b);
            let from = b.point((there, "X1"));
            b.line(1, from, to);
            if at_terminals { _ = terminal(&mut b, (there, "X1"), Some(name)) } else { b.arrow_to(1, name, (there, "X1")) }
        }
        if let Some(supply) = out {
            b.potential("L1B", move |p| (p.kind, p.supply, p.follows_incoming) = (Some(P::Phase), supply, false));
            b.arrow_to(1, "L1B", (load, "X1"));
        }
        let mut t = Tried::of(&b.finish(), "{}");
        assert_eq!((told(&t), t.read.circuit.mains.len()), (vec![], 2), "{case}");
        // Either brings the load its voltage.
        for over in chosen {
            for lit in [State::Lit, State::Lit] {
                assert_eq!(t.state(load), lit, "{case}");
                t.act(Act::Press, over);
            }
        }
    }
}

fn lamp_to_n(b: &mut Board) -> DeviceId {
    let lamp = b.place(1, K::Lamp);
    b.arrow_to(1, "N", (lamp, "X2"));
    lamp
}

/// Two main switches instead of contacts: with what each line is fed by typed, either brings the load its voltage.
#[test]
fn two_main_switches_change_over_once_it_is_typed_where_each_intake_comes_in() {
    let mut b = Board::new();
    b.incoming();
    line(&mut b, "G1", Some(ONE_PHASE));
    let load = lamp_to_n(&mut b);
    let switches = ["L1", "G1"].map(|name| {
        let main = b.place(1, K::Isolator3);
        let x = terminal(&mut b, (main, "1"), Some(name));
        b.wire(1, &[(main, "2"), (load, "X1")]);
        b.potential(name, move |p| p.fed_by = Some(x));
        main
    });
    let mut t = Tried::of(&b.finish(), "{}");
    assert_eq!((told(&t), t.read.circuit.mains.len()), (vec![], 2));
    for off in switches {
        switch(&mut t, off, false);
        assert_eq!(t.state(load), State::Lit);
        switch(&mut t, off, true);
    }
}

/// A generator with a neutral of its own, and all of it changed over.
#[test]
fn a_change_over_of_line_and_neutral_is_not_told() {
    let mut b = Board::new();
    b.incoming();
    line(&mut b, "G1", Some(ONE_PHASE));
    no_supply(&mut b, "NG", P::Neutral);
    no_supply(&mut b, "L1B", P::Phase);
    no_supply(&mut b, "NB", P::Neutral);
    for (line, back) in [("L1", "N"), ("G1", "NG")] {
        let coil = b.place(3, K::Coil);
        for (from, to) in [(line, "L1B"), (back, "NB")] {
            let pole = b.add(1, K::Power1, coil);
            let [a, z] = [from, to].map(|name| b.arrow(1, name));
            b.line(1, a, pole[0]);
            b.line(1, pole[1], z);
        }
    }
    lamp(&mut b, 2, "L1B", "NB");
    assert_eq!(told(&Tried::of(&b.finish(), "{}")), Vec::<String>::new());
}

/// G1 goes back by N, and the two supplies never meet: that is told as before.
#[test]
fn a_supply_that_goes_back_by_another_and_never_meets_it_is_told() {
    let mut b = Board::new();
    b.incoming();
    line(&mut b, "G1", Some(ONE_PHASE));
    ["L1", "G1"].into_iter().for_each(|name| _ = lamp(&mut b, 1, name, "N"));
    let t = Tried::of(&b.finish(), "{}");
    assert!(matches!(t.read.doubts.as_slice(), [Doubt::AnothersReturn { .. }]), "{:?}", told(&t));
}

/// 24V_SAFE behind two contacts in a row, the second drawn from its load side: that could be, so it is told.
#[test]
fn two_contacts_in_a_row_are_no_change_over() {
    let mut b = Board::new();
    b.dc_24v();
    line(&mut b, "24V_SAFE", Some(DC));
    let [first, second] = [K::Pbno; 2].map(|key| b.place(1, key));
    b.arrow_to(1, "24V", (first, "13"));
    b.wire(1, &[(first, "14"), (second, "14")]);
    b.arrow_to(1, "24V_SAFE", (second, "13"));
    lamp(&mut b, 2, "24V_SAFE", "0V");
    let note = note(&Tried::of(&b.finish(), "{}"));
    assert!(!note.is_empty() && note.iter().all(|taken| *taken == TakenFor::ItsOwn), "{note:?}");
}

// ---- A control transformer.

/// 230 V out of a transformer on two phases, one side of it on earth, a breaker of 6 A in the other, a lamp, and a button that puts the line on
/// earth.
#[test]
fn a_control_transformer_with_one_side_on_earth_is_not_told_and_trips() {
    for (hot, cold) in [("2U1", "2U2"), ("2U2", "2U1")] {
        for named in [false, true] {
            let case = format!("{cold} on earth, named {named}");
            let mut b = Board::new();
            b.incoming();
            b.potential("PE", |p| p.kind = Some(P::Earth));
            let transformer = b.place(1, K::Trafo);
            b.set(transformer, |t| {
                let volts = |v| super::reader::volts(v, ecad_model::geometry::units::Current::Ac);
                *t = DeviceType::PowerSupply(devices::PowerSupply::Transformer(devices::Transformer {
                    input: volts(400.0),
                    output: volts(230.0),
                    ..Default::default()
                }));
            });
            b.arrow_to(1, "L1", (transformer, "1U1"));
            b.arrow_to(1, "L2", (transformer, "1U2"));
            let breaker = protects(&mut b, K::Mcb1);
            b.wire(1, &[(transformer, hot), (breaker, "1")]);
            let (lamp, button) = (b.place(1, K::Lamp), b.place(1, K::Pbno));
            b.wire(1, &[(breaker, "2"), (lamp, "X1"), (button, "13")]);
            b.wire(1, &[(lamp, "X2"), (transformer, cold)]);
            b.arrow_to(1, "PE", (button, "14"));
            b.arrow_to(1, "PE", (transformer, cold));
            if named {
                no_supply(&mut b, "L10", P::Phase);
                no_supply(&mut b, "N10", P::Neutral);
                b.carries((breaker, "1"), "L10");
                b.arrow_to(1, "N10", (lamp, "X2"));
            }
            let mut t = Tried::of(&b.finish(), "{}");
            assert_eq!((told(&t), t.state(lamp), t.state(breaker)), (vec![], State::Lit, State::On), "{case}");
            t.act(Act::Press, button);
            assert_eq!((t.state(lamp), t.state(breaker)), (State::Off, State::Tripped), "{case}");
        }
    }
}

// ---- Three phases, each typed by itself.

/// L1, L2 and L3, each typed as 230 V, with a breaker and a motor of 400 V. `motor`: it is there; `three`: the three phases are typed.
fn phases(motor: bool, three: bool) -> (Tried, DeviceId) {
    let supply = if three { Supply::Ac3 { line_to_line: Volts(400.0), line_to_neutral: Some(Volts(230.0)), frequency: None } } else { ONE_PHASE };
    let mut b = Board::new();
    b.potential("N", |p| p.kind = Some(P::Neutral));
    let (breaker, pump) = (b.place(1, K::Mcb3), b.place(1, K::Motor3));
    b.set(pump, |t| {
        let rating =
            devices::Motor { rated_voltage: Some(Volts(400.0)), rated_current: Some(Amps(4.0)), ..devices::Motor::empty(MotorKind::ThreePhase) };
        *t = DeviceType::Motor(rating);
    });
    for (name, [fed, load], end) in [("L1", ["1", "2"], "U1"), ("L2", ["3", "4"], "V1"), ("L3", ["5", "6"], "W1")] {
        line(&mut b, name, Some(supply));
        lamp(&mut b, 2, name, "N");
        b.arrow_to(1, name, (breaker, fed));
        if motor {
            b.wire(1, &[(breaker, load), (pump, end)]);
        }
    }
    (Tried::of(&b.finish(), "{}"), pump)
}

#[test]
fn a_motor_on_three_lines_of_one_phase_each_is_told_why_it_stands() {
    let (t, pump) = phases(true, false);
    let says_why = told(&t);
    assert_eq!(t.state(pump), State::Off);
    let says = ["L1, L2, L3".to_string(), format!("{}:U1, {}:V1", t.name(pump), t.name(pump)), "400/230 V 3~".to_string()];
    assert!(matches!(says_why.as_slice(), [one] if says.iter().all(|word| one.contains(word))), "{says_why:?}, {says:?}");

    let (mut t, pump) = phases(true, true);
    t.run.advance(2_000);
    assert_eq!((told(&t), t.state(pump)), (vec![], State::Turning { forward: true, speed: 1.0 }));
}

/// Three lines of one phase that each go to loads of their own are right.
#[test]
fn lines_of_one_phase_each_with_nothing_between_them_are_not_told() {
    assert_eq!(told(&phases(false, false).0), Vec::<String>::new());
}
