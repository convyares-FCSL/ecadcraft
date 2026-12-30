//! Which side of a breaker, a fuse or a switch is fed: that is where the supply comes in, whatever its terminals are called.

use ecad_electrical::symbols::StarterKey as K;
use ecad_model::geometry::units::Amps;
use ecad_model::objects::devices::{self, Fuse, Protection, SingleFuse};
use ecad_model::{DeviceId, DeviceType};
use ecad_simulation::read::TakenFor;
use ecad_simulation::run::{Act, Source, State};

use super::grey::Tried;
use super::reader::{At, Board};

const FROM_ABOVE: [&str; 2] = ["1", "2"];
const FROM_BELOW: [&str; 2] = ["2", "1"];

/// Breaker, fuse or motor breaker `key` of 6 A.
pub(super) fn protects(b: &mut Board, key: K) -> DeviceId {
    let device = b.place(1, key);
    let rated_current = Some(Amps(6.0));
    b.set(device, |t| {
        *t = DeviceType::Protection(match key {
            K::Fuse => Protection::Fuse(SingleFuse { rating: Fuse { rated_current, ..Default::default() }, ..Default::default() }),
            K::Mpcb3 => {
                let range = Some(devices::CurrentRange { low: Amps(4.0), high: Amps(6.0) });
                Protection::MotorBreaker(devices::MotorBreaker { current_range: range, ..Default::default() })
            }
            K::Mcb1 => Protection::Mcb(devices::Breaker { rated_current, ..Default::default() }),
            other => panic!("{other:?} protects nothing"),
        });
    });
    device
}

/// How L1 comes in.
#[derive(Debug, Clone, Copy, PartialEq)]
enum By {
    Arrow,
    Terminal,
}

fn comes_in(b: &mut Board, by: By, at: At) {
    match by {
        By::Arrow => b.arrow_to(1, "L1", at),
        By::Terminal => {
            let x = b.terminal(1, K::TerminalBlock2, None, "1");
            b.wire(1, &[(x, "1"), at]);
            b.carries(at, "L1");
        }
    }
}

/// A lamp at `at` with everything there on L1, and a button that shorts it.
fn lamp_with_short(b: &mut Board, at: At) -> [DeviceId; 2] {
    let (lamp, short) = (b.place(1, K::Lamp), b.place(1, K::Pbno));
    b.wire(1, &[at, (lamp, "X1"), (short, "13")]);
    b.carries((lamp, "X1"), "L1");
    b.arrow_to(1, "N", (lamp, "X2"));
    b.arrow_to(1, "N", (short, "14"));
    [lamp, short]
}

fn has_l1(t: &Tried) -> bool {
    t.run.has_mains(0)
}

pub(super) fn note(t: &Tried) -> Vec<TakenFor> {
    t.read.supposed.iter().map(|s| s.taken).collect()
}

/// What a breaker, a fuse and a motor breaker do for what is behind them, from whichever side they are fed.
#[test]
fn what_is_behind_a_breaker_goes_dead_with_it_whichever_side_is_fed() {
    for (key, sides, by) in [K::Mcb1, K::Fuse, K::Mpcb3]
        .into_iter()
        .flat_map(|key| [FROM_ABOVE, FROM_BELOW].map(|sides| (key, sides)))
        .flat_map(|(key, sides)| [By::Arrow, By::Terminal].map(|by| (key, sides, by)))
    {
        for is_drawn_last in [false, true] {
            let case = format!("{key:?}, fed at {}, {by:?}, supply drawn last {is_drawn_last}", sides[0]);
            let mut b = Board::new();
            b.incoming();
            let breaker = protects(&mut b, key);
            if !is_drawn_last {
                comes_in(&mut b, by, (breaker, sides[0]));
            }
            let [lamp, short] = lamp_with_short(&mut b, (breaker, sides[1]));
            if is_drawn_last {
                comes_in(&mut b, by, (breaker, sides[0]));
            }
            let mut t = Tried::of(&b.finish(), "{}");
            assert_eq!((t.state(breaker), t.state(lamp), note(&t)), (State::On, State::Lit, vec![]), "{case}");
            if key != K::Fuse {
                t.act(|device| Act::Switch { device, on: false }, breaker);
                assert_eq!(t.state(lamp), State::Off, "{case}: switched off");
                t.act(|device| Act::Switch { device, on: true }, breaker);
                assert_eq!(t.state(lamp), State::Lit, "{case}: on again");
            }
            t.act(Act::Trip, breaker);
            assert_eq!((t.state(breaker), t.state(lamp)), (State::Tripped, State::Off), "{case}: tripped by hand");
            t.act(Act::Reset, breaker);
            t.act(|device| Act::Switch { device, on: true }, breaker);
            assert_eq!(t.state(lamp), State::Lit, "{case}: reset");
            t.act(Act::Press, short);
            assert_eq!((t.state(breaker), t.state(lamp), has_l1(&t)), (State::Tripped, State::Off, true), "{case}: shorted");
        }
    }
}

/// Two breakers in a row, each fed as it is said: either takes the lamp away.
#[test]
fn two_breakers_in_a_row_each_take_away_what_is_behind_them() {
    for (first, second) in [FROM_ABOVE, FROM_BELOW].into_iter().flat_map(|a| [FROM_ABOVE, FROM_BELOW].map(|b| (a, b))) {
        let mut b = Board::new();
        b.incoming();
        let two = [K::Mcb1; 2].map(|key| protects(&mut b, key));
        comes_in(&mut b, By::Arrow, (two[0], first[0]));
        b.wire(1, &[(two[0], first[1]), (two[1], second[0])]);
        b.carries((two[1], second[0]), "L1");
        let [lamp, _] = lamp_with_short(&mut b, (two[1], second[1]));
        let mut t = Tried::of(&b.finish(), "{}");
        let case = format!("{first:?}, {second:?}");
        assert_eq!((t.state(lamp), note(&t)), (State::Lit, vec![]), "{case}");
        for breaker in two {
            t.act(|device| Act::Switch { device, on: false }, breaker);
            assert_eq!(t.state(lamp), State::Off, "{case}");
            t.act(|device| Act::Switch { device, on: true }, breaker);
            assert_eq!(t.state(lamp), State::Lit, "{case}");
        }
    }
}

/// What has no supply side stored, an RCD and a disconnect, is no different.
#[test]
fn a_switch_with_no_supply_side_is_fed_from_where_the_supply_comes_in() {
    for (key, sides, is_drawn_last) in
        [K::Rcd2, K::Isolator3].into_iter().flat_map(|k| [FROM_ABOVE, FROM_BELOW].map(|s| (k, s))).flat_map(|(k, s)| [(k, s, false), (k, s, true)])
    {
        let mut b = Board::new();
        b.incoming();
        let switch = b.place(1, key);
        if !is_drawn_last {
            comes_in(&mut b, By::Arrow, (switch, sides[0]));
        }
        let [lamp, _] = lamp_with_short(&mut b, (switch, sides[1]));
        if is_drawn_last {
            comes_in(&mut b, By::Arrow, (switch, sides[0]));
        }
        let mut t = Tried::of(&b.finish(), "{}");
        assert_eq!((t.state(lamp), note(&t)), (State::Lit, vec![]), "{key:?} {sides:?}");
        t.act(|device| Act::Switch { device, on: false }, switch);
        assert_eq!(t.state(lamp), State::Off, "{key:?} {sides:?}, drawn last {is_drawn_last}");
    }
}

/// 1L1 is what a breaker fed from below makes of L1, and goes on to another page.
#[test]
fn a_line_behind_a_breaker_fed_from_below_is_fed_through_it() {
    for sides in [FROM_ABOVE, FROM_BELOW] {
        let mut b = Board::new();
        b.incoming();
        super::grey::line(&mut b, "1L1", None);
        let breaker = protects(&mut b, K::Mcb1);
        b.arrow_to(1, "L1", (breaker, sides[0]));
        b.arrow_to(1, "1L1", (breaker, sides[1]));
        let lamp = b.place(2, K::Lamp);
        b.arrow_to(2, "1L1", (lamp, "X1"));
        b.arrow_to(2, "N", (lamp, "X2"));
        let mut t = Tried::of(&b.finish(), "{}");
        assert_eq!((t.unfed(), t.state(lamp), note(&t)), (vec![], State::Lit, vec![]), "{sides:?}");
        t.act(|device| Act::Switch { device, on: false }, breaker);
        assert_eq!(t.state(lamp), State::Off, "{sides:?}");
    }
}

/// L1 comes in from below by an arrow, and what is above the breaker goes out at a terminal with no name on it.
#[test]
fn what_goes_out_past_a_breaker_is_not_taken_for_the_way_in_without_a_word() {
    let mut b = Board::new();
    b.incoming();
    let breaker = protects(&mut b, K::Mcb1);
    b.arrow_to(1, "L1", (breaker, "2"));
    let lamp = b.place(1, K::Lamp);
    let x = b.terminal(1, K::TerminalBlock2, None, "1");
    b.wire(1, &[(breaker, "1"), (lamp, "X1"), (x, "1")]);
    b.arrow_to(1, "N", (lamp, "X2"));
    let mut t = Tried::of(&b.finish(), "{}");
    t.act(|device| Act::Switch { device, on: false }, breaker);
    assert!(t.state(lamp) == State::Off || !note(&t).is_empty());
}

/// The incoming supply as it is drawn as a rule: terminals with no name, the main breaker, and arrows with the name. It comes in at the
/// terminals, and nothing is told. With a terminal on L1 behind the breaker too it could come in at either.
#[test]
fn an_incoming_supply_named_behind_its_main_breaker_comes_in_ahead_of_it() {
    for has_another in [false, true] {
        let mut b = Board::new();
        b.incoming();
        let breaker = protects(&mut b, K::Mcb1);
        let x = b.terminal(1, K::TerminalBlock2, None, "1");
        b.wire(1, &[(x, "1"), (breaker, "1")]);
        b.arrow_to(1, "L1", (breaker, "2"));
        let lamp = b.place(2, K::Lamp);
        b.arrow_to(2, "L1", (lamp, "X1"));
        b.arrow_to(2, "N", (lamp, "X2"));
        if has_another {
            let y = b.terminal(2, K::TerminalBlock2, None, "1");
            b.wire(2, &[(lamp, "X1"), (y, "1")]);
        }
        let mut t = Tried::of(&b.finish(), "{}");
        assert_eq!((t.state(lamp), note(&t)), (State::Lit, if has_another { vec![TakenFor::FedHere] } else { vec![] }));
        t.act(|device| Act::Switch { device, on: false }, breaker);
        assert_eq!(t.state(lamp), State::Off);
    }
}

/// Terminals with L1, a main switch, and a feeder from the arrows of L1 out to terminals, all on L1: as a drawing has them as a rule, so nothing
/// is told, and each takes away what is behind it.
#[test]
fn a_main_switch_and_a_feeder_with_one_name_are_not_told() {
    for key in [K::Isolator3, K::Mcb1] {
        let mut b = Board::new();
        b.incoming();
        let x = b.terminal(1, K::TerminalBlock2, None, "1");
        let main = b.place(1, key);
        b.wire(1, &[(x, "1"), (main, "1")]);
        b.arrow_to(1, "L1", (main, "2"));
        b.carries((main, "1"), "L1");
        let feeder = protects(&mut b, K::Mcb1);
        b.arrow_to(1, "L1", (feeder, "1"));
        let [lamp, _] = lamp_with_short(&mut b, (feeder, "2"));
        let y = b.terminal(1, K::TerminalBlock2, None, "1");
        b.wire(1, &[(lamp, "X1"), (y, "1")]);
        let mut t = Tried::of(&b.finish(), "{}");
        assert_eq!((t.state(lamp), note(&t)), (State::Lit, vec![]), "{key:?}");
        for breaker in [main, feeder] {
            t.act(|device| Act::Switch { device, on: false }, breaker);
            assert_eq!(t.state(lamp), State::Off, "{key:?}");
            t.act(|device| Act::Switch { device, on: true }, breaker);
        }
    }
}

/// L1 with an arrow at terminal `arrow` of a breaker and at a terminal strip at the other, and a lamp at each: that at the arrow first.
fn at_both_sides(arrow: usize, is_typed: bool) -> (Tried, DeviceId, [DeviceId; 2]) {
    let mut b = Board::new();
    b.incoming();
    let breaker = protects(&mut b, K::Mcb1);
    let lamps = [arrow, 1 - arrow].map(|side| {
        let lamp = b.place(1, K::Lamp);
        b.wire(1, &[(breaker, FROM_ABOVE[side]), (lamp, "X1")]);
        b.arrow_to(1, "N", (lamp, "X2"));
        lamp
    });
    b.arrow_to(1, "L1", (lamps[0], "X1"));
    let x = b.terminal(1, K::TerminalBlock2, None, "1");
    b.wire(1, &[(x, "1"), (lamps[1], "X1")]);
    b.carries((lamps[1], "X1"), "L1");
    if is_typed {
        b.potential("L1", move |p| p.fed_by = Some(x));
    }
    (Tried::of(&b.finish(), "{}"), breaker, lamps)
}

/// Nothing says which side is fed: the stored supply side is taken, and it is told. What the line is fed by settles it.
#[test]
fn a_breaker_with_one_line_coming_in_at_both_sides_is_told() {
    for (arrow, is_typed) in [(0, false), (1, false), (0, true), (1, true)] {
        let case = format!("arrow at {}, typed {is_typed}", FROM_ABOVE[arrow]);
        let (mut t, breaker, lamps) = at_both_sides(arrow, is_typed);
        assert_eq!(lamps.map(|h| t.state(h)), [State::Lit; 2], "{case}");
        assert_eq!(note(&t), if is_typed { vec![] } else { vec![TakenFor::FedHere] }, "{case}");
        t.act(|device| Act::Switch { device, on: false }, breaker);
        // The terminals when they are typed, else what is at the supply side.
        let fed = if is_typed { 1 } else { arrow };
        assert_eq!((t.state(lamps[fed]), t.state(lamps[1 - fed])), (State::Lit, State::Off), "{case}");
    }
}

/// Two arrows of one name are one conductor, so the breaker between them takes nothing away: it stays so, and is told.
#[test]
fn a_breaker_between_two_arrows_of_one_name_is_told() {
    let mut b = Board::new();
    b.incoming();
    let breaker = protects(&mut b, K::Mcb1);
    let lamps = FROM_ABOVE.map(|side| {
        let lamp = b.place(1, K::Lamp);
        b.arrow_to(1, "L1", (breaker, side));
        b.wire(1, &[(breaker, side), (lamp, "X1")]);
        b.arrow_to(1, "N", (lamp, "X2"));
        lamp
    });
    let mut t = Tried::of(&b.finish(), "{}");
    for on in [true, false] {
        t.act(|device| Act::Switch { device, on }, breaker);
        assert_eq!(lamps.map(|h| t.state(h)), [State::Lit; 2], "{on}");
    }
    assert_eq!(note(&t), [TakenFor::PastIt]);
}

/// A breaker fed from below by a wire: with that wire cut nothing is live at either side.
#[test]
fn the_wire_that_feeds_a_breaker_from_below_can_be_cut() {
    let mut b = Board::new();
    b.incoming();
    let breaker = protects(&mut b, K::Mcb1);
    comes_in(&mut b, By::Terminal, (breaker, "2"));
    let [lamp, _] = lamp_with_short(&mut b, (breaker, "1"));
    let mut t = Tried::of(&b.finish(), "{}");
    let at = t.point((breaker, "2"));
    let wire = t.read.circuit.wires.iter().find(|w| w.ends.contains(&at)).unwrap().id;
    t.run.act(Act::Cut(wire)).unwrap();
    t.run.advance(100);
    assert_eq!((t.state(lamp), t.is_live((breaker, "2"))), (State::Off, false));
    t.run.act(Act::MendWire(wire)).unwrap();
    t.run.act(Act::Lose(Source::Mains(0))).unwrap();
    t.run.advance(100);
    assert_eq!(t.state(lamp), State::Off);
}
