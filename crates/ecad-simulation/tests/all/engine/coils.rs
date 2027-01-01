//! Coils that latch, that change over at each pulse and that have a time, and switches that turn.

use ecad_model::objects::behaviour::{Spring, Springs, TimerFunction};
use ecad_simulation::model::{Latching, Positions, Timer};
use ecad_simulation::run::{Fault, Refused, Timing};

use super::*;

const LATE_NO: (bool, Moves, bool) = (false, Moves::AfterItsTime, false);
const LATE_NC: (bool, Moves, bool) = (true, Moves::AfterItsTime, false);

/// A latching relay with a button on each coil. A lamp hangs on its contact.
pub(super) fn latching() -> (Bench, Source, [Part; 4]) {
    let mut d = Drawing::default();
    let mains = d.one_phase();
    let [set, reset] = ["set", "reset"].map(|coil| d.hand(Hand::Stays, "L", coil, NO));
    let [first, second] = ["set", "reset"].map(|coil| Coil { ends: [d.point(coil), d.point("N")], rated: rated(230.0, Some(0.05)) });
    let relay = d.device(Some(Kind::Latching(Latching { set: first, reset: second })), &[("L", "a", NO)]);
    let lamp = d.lamp("a", "N", 230.0, None);
    (d.tried(), mains, [relay, set, reset, lamp])
}

#[test]
fn a_latched_relay_stays_with_its_supply_lost_and_reset_wins() {
    let (mut b, mains, [relay, set, reset, lamp]) = latching();
    b.push(set);
    assert_eq!(b.state(relay), State::PulledIn);
    b.push(set);
    assert_eq!((b.state(relay), b.state(lamp)), (State::PulledIn, State::Lit), "it needs its coil no more");
    b.act(Act::Lose(mains));
    b.run.advance(1_000);
    assert_eq!((b.state(relay), b.state(lamp)), (State::PulledIn, State::Off));
    b.act(Act::GiveBack(mains));
    b.run.advance(100);
    assert_eq!(b.state(lamp), State::Lit);
    b.push(set);
    b.push(reset);
    assert_eq!(b.state(relay), State::Off, "with both, reset wins");
    b.push(reset);
    assert_eq!(b.state(relay), State::PulledIn, "set still has its voltage");
    assert!(b.notices().is_empty());
}

#[test]
fn a_welded_latching_relay_cannot_be_reset() {
    let (mut b, _, [relay, set, reset, _]) = latching();
    b.push(set);
    b.push(set);
    b.act(Act::Fail { thing: Thing::Part(relay), fault: Fault::Welded });
    b.push(reset);
    assert_eq!(b.state(relay), State::PulledIn);
    b.act(Act::Mend(Thing::Part(relay)));
    b.run.advance(100);
    assert_eq!(b.state(relay), State::Off);
}

#[test]
fn an_impulse_relay_changes_over_at_each_pulse_and_not_when_let_go() {
    let mut d = Drawing::default();
    let mains = d.one_phase();
    let button = d.hand(Hand::SpringsBack, "L", "A1", NO);
    let coil = Coil { ends: [d.point("A1"), d.point("N")], rated: rated(230.0, None) };
    let relay = d.device(Some(Kind::Impulse(coil)), &[("L", "a", NO), ("L", "b", NC)]);
    let mut b = d.tried();
    for on in [true, false, true] {
        b.act(Act::Press(button));
        b.run.advance(2_000);
        assert_eq!(b.closed(relay), [on, !on], "once for each pulse, however long");
        b.act(Act::LetGo(button));
        b.run.advance(100);
        assert_eq!(b.closed(relay), [on, !on]);
    }
    b.act(Act::Lose(mains));
    b.run.advance(100);
    assert_eq!(b.state(relay), State::PulledIn, "it stays with its supply lost");
}

/// A timer worked by a switch, with a contact that moves at once and two that move by its time.
pub(super) fn timer(function: TimerFunction, time_ms: Option<u32>) -> (Bench, Source, Part, Part) {
    let mut d = Drawing::default();
    let mains = d.one_phase();
    let switch = d.hand(Hand::Stays, "L", "A1", NO);
    let coil = Coil { ends: [d.point("A1"), d.point("N")], rated: rated(230.0, None) };
    let timer = d.device(Some(Kind::Timer(Timer { coil, function, time_ms })), &[("L", "a", NO), ("L", "b", LATE_NO), ("L", "c", LATE_NC)]);
    (d.tried(), mains, timer, switch)
}

/// The three contacts of [`timer`]: the one that moves at once, and the delayed ones moved or not.
#[track_caller]
fn stands(b: &Bench, timer: Part, at_once: bool, delayed: bool) {
    assert_eq!(b.closed(timer), [at_once, delayed, !delayed], "at {} ms", b.run.now_ms());
}

#[test]
fn an_on_delay_moves_after_its_time_and_goes_back_at_once() {
    let (mut b, mains, timer, switch) = timer(TimerFunction::OnDelay, Some(3_000));
    b.act(Act::Press(switch));
    b.run.advance(20);
    stands(&b, timer, true, false);
    b.run.advance(1_500);
    assert_eq!(b.run.timing(timer), Some(Timing { ran_ms: 1_500, of_ms: 3_000 }));
    b.run.advance(1_490);
    stands(&b, timer, true, false);
    b.run.advance(10);
    stands(&b, timer, true, true);
    assert_eq!(b.run.timing(timer), None);
    b.act(Act::Lose(mains));
    b.run.advance(10);
    stands(&b, timer, false, false);
    b.act(Act::GiveBack(mains));
    b.run.advance(2_000);
    b.act(Act::Press(switch));
    b.run.advance(100);
    b.act(Act::Press(switch));
    b.run.advance(2_000);
    stands(&b, timer, true, false);
}

/// In longer steps everything moves at the first one at or after its time: later by less than a step, and never earlier.
#[test]
fn a_coil_and_a_timer_are_late_by_less_than_a_step() {
    for step in [5, 10, 20, 50] {
        let (mut b, _, timer, switch) = timer(TimerFunction::OnDelay, Some(730));
        b.act(Act::Press(switch));
        let mut until = |place: usize| {
            let from = b.run.now_ms();
            while !b.closed(timer)[place] {
                b.run.advance_by(step, step, |_| {});
                assert!(b.run.now_ms() < 2_000, "steps of {step} ms");
            }
            b.run.now_ms() - from
        };
        for (took, of) in [(until(0), 20), (until(1), 730)] {
            assert!((of..of + u64::from(step)).contains(&took), "{took} ms for {of} in steps of {step}");
        }
    }
}

#[test]
fn an_off_delay_moves_at_once_and_goes_back_after_its_time() {
    let (mut b, mains, timer, switch) = timer(TimerFunction::OffDelay, Some(3_000));
    b.run.advance(5_000);
    stands(&b, timer, false, false);
    b.act(Act::Press(switch));
    b.run.advance(20);
    stands(&b, timer, true, true);
    b.run.advance(5_000);
    assert_eq!(b.run.timing(timer), None);
    b.act(Act::Lose(mains));
    b.run.advance(10);
    stands(&b, timer, false, true);
    b.run.advance(2_990);
    stands(&b, timer, false, true);
    b.run.advance(10);
    stands(&b, timer, false, false);
}

#[test]
fn a_pulse_ends_after_its_time_or_with_its_coil() {
    let (mut b, _, timer, switch) = timer(TimerFunction::Pulse, Some(1_000));
    b.act(Act::Press(switch));
    b.run.advance(20);
    stands(&b, timer, true, true);
    b.run.advance(990);
    stands(&b, timer, true, true);
    b.run.advance(10);
    stands(&b, timer, true, false);
    b.run.advance(5_000);
    stands(&b, timer, true, false);
    b.push(switch);
    b.push(switch);
    stands(&b, timer, true, true);
    b.push(switch);
    stands(&b, timer, false, false);
}

#[test]
fn a_flashing_one_begins_on_and_is_no_chatter() {
    let (mut b, _, timer, switch) = timer(TimerFunction::Flashing, Some(100));
    b.act(Act::Press(switch));
    b.run.advance(20);
    for _ in 0..30 {
        stands(&b, timer, true, true);
        b.run.advance(50);
        stands(&b, timer, true, false);
        b.run.advance(50);
    }
    assert!(b.notices().is_empty());
    b.push(switch);
    stands(&b, timer, false, false);
}

#[test]
fn a_timer_that_does_not_say_its_time_has_a_second() {
    let (mut b, _, timer, switch) = timer(TimerFunction::OnDelay, None);
    b.act(Act::Press(switch));
    b.run.advance(1_015);
    stands(&b, timer, true, false);
    b.run.advance(5);
    stands(&b, timer, true, true);
}

#[test]
fn a_switch_that_turns_closes_what_its_position_says() {
    let at = |positions: &[u32]| (positions.contains(&0), Moves::InPositions(Positions::of(positions)), false);
    let mut d = Drawing::default();
    d.one_phase();
    let ways = [("L", "a", at(&[1])), ("L", "b", at(&[2])), ("L", "c", at(&[0, 2]))];
    let switch = d.device(Some(Kind::Hand(Hand::Turns { positions: 3, rest: 0, springs: Springs::AllStay })), &ways);
    let mut b = d.tried();
    for (position, closed) in [(0, [false, false, true]), (1, [true, false, false]), (2, [false, true, true])] {
        b.act(Act::Turn { device: switch, position });
        assert_eq!((b.state(switch), b.closed(switch)), (State::At { position }, closed.to_vec()));
        assert_eq!(["a", "b", "c"].map(|p| b.is_live(p)), closed);
    }
    assert_eq!(b.run.act(Act::Turn { device: switch, position: 3 }), Err(Refused::NoSuchPosition));
    assert_eq!(b.run.act(Act::Press(switch)), Err(Refused::NotThisKind));
    assert_eq!(b.run.act(Act::LetGo(switch)), Err(Refused::NotThisKind), "nothing of it goes back");
    assert!(!Positions::of(&[1, 64]).has(64));
}

/// `I - 0 - II`: it stands in the middle, goes back there from both sides, and only when it is let go.
#[test]
fn a_switch_with_a_spring_goes_back_when_it_is_let_go() {
    let at = |position: u32| (false, Moves::InPositions(Positions::of(&[position])), false);
    let mut d = Drawing::default();
    d.one_phase();
    let springs = |all: &[(u32, u32)]| Springs::Back(all.iter().map(|(from, to)| Spring { from: *from, to: *to }).collect());
    let both = d.device(
        Some(Kind::Hand(Hand::Turns { positions: 3, rest: 1, springs: springs(&[(0, 1), (2, 1)]) })),
        &[("L", "a", at(0)), ("L", "b", at(2))],
    );
    let one = d.device(Some(Kind::Hand(Hand::Turns { positions: 3, rest: 0, springs: springs(&[(2, 1)]) })), &[("L", "c", at(0))]);
    let mut b = d.tried();
    let stands = |b: &Bench| [both, one].map(|s| b.state(s));
    let positions = |of: [u32; 2]| of.map(|position| State::At { position });
    assert_eq!(stands(&b), positions([1, 0]), "each in the lowest position it stays in");
    for (position, live) in [(0, [true, false]), (2, [false, true])] {
        b.act(Act::Turn { device: both, position });
        b.run.advance(60_000);
        assert_eq!((b.state(both), ["a", "b"].map(|p| b.is_live(p))), (State::At { position }, live), "time does nothing to it");
        b.act(Act::LetGo(both));
        assert_eq!((b.state(both), ["a", "b"].map(|p| b.is_live(p))), (State::At { position: 1 }, [false; 2]));
    }
    // From one side only: in the others it stays, and letting go does nothing there.
    b.act(Act::LetGo(one));
    assert_eq!(b.state(one), State::At { position: 0 });
    // Turned on from where it is held.
    for position in [2, 0] {
        b.act(Act::Turn { device: one, position });
    }
    b.act(Act::LetGo(one));
    assert_eq!(b.state(one), State::At { position: 0 });
    b.act(Act::Turn { device: one, position: 2 });
    b.act(Act::LetGo(one));
    assert_eq!(b.state(one), State::At { position: 1 });

    let said = |b: &Bench| {
        let all = ecad_simulation::page::offers(&b.run, Thing::Part(both), &Default::default());
        all.iter().map(|o| (o.to_string(), o.on_click, o.let_go.is_some())).collect::<Vec<_>>()
    };
    let is = |all: &[(&str, bool, bool)]| all.iter().map(|(says, click, held)| (says.to_string(), *click, *held)).collect::<Vec<_>>();
    let two = [("Turn to position 2 and let go", true, true), ("Turn to position 2", false, false)];
    assert_eq!(said(&b), is(&[two[0], two[1], ("Turn to position 0 and let go", false, true), ("Turn to position 0", false, false)]));
    b.act(Act::Turn { device: both, position: 2 });
    assert_eq!(said(&b)[..2], is(&[("Let go", true, false), ("Turn to position 0 and let go", false, true)]));
}

#[test]
fn a_way_that_its_device_cannot_move_stays_as_at_rest() {
    let moves =
        [Moves::OnTrip, Moves::Never, Moves::AfterItsTime, Moves::Channel(1), Moves::InPositions(Positions::of(&[1]))].map(|m| (true, m, false));
    let mut d = Drawing::default();
    d.one_phase();
    let ways: Vec<_> = moves.iter().map(|way| ("L", "a", *way)).collect();
    let relay = d.coil("L", "N", rated(230.0, None), &ways);
    let mut b = d.tried();
    b.run.advance(100);
    assert_eq!((b.state(relay), b.closed(relay)), (State::PulledIn, vec![true; 5]));
}
