//! Why a load or a coil has no voltage.

use ecad_electrical::circuits::simulation::run::{Fault, Open, Why};

use super::control::{Starter, starter};
use super::whole::star_delta;
use super::*;

fn way(device: Part, way: usize) -> Open {
    Open::Way { device, way }
}

fn feed(open: &[Open]) -> Option<Why> {
    Some(Why::FeedOpen { open: open.to_vec() })
}

fn back(open: &[Open]) -> Option<Why> {
    Some(Why::ReturnOpen { open: open.to_vec() })
}

/// The auxiliary contact with which the contactor of the starter holds itself.
const HOLDS: usize = 3;
/// The contact of its overload relay that is closed at rest.
const TRIPS: usize = 3;

fn why(s: &Starter) -> Option<Why> {
    s.bench.run.why_off(s.contactor)
}

#[test]
fn a_button_that_is_not_pressed_and_the_contact_beside_it() {
    let mut s = starter();
    assert_eq!(why(&s), feed(&[way(s.contactor, HOLDS), way(s.start, 0)]));
    s.bench.push(s.start);
    assert_eq!(why(&s), None, "it is in");
}

#[test]
fn everything_open_one_after_the_other_the_nearest_to_the_supply_first() {
    let mut s = starter();
    s.bench.act(Act::Trip(s.overload));
    s.bench.act(Act::Press(s.stop));
    let both = [way(s.overload, TRIPS), way(s.stop, 0), way(s.contactor, HOLDS), way(s.start, 0)];
    assert_eq!(why(&s), feed(&both));
    s.bench.act(Act::Press(s.start));
    assert_eq!(why(&s), feed(&both[..2]), "the start button is held");
    s.bench.act(Act::Reset(s.overload));
    assert_eq!(why(&s), feed(&both[1..2]));
    s.bench.act(Act::LetGo(s.stop));
    assert_eq!(why(&s), None);
}

#[test]
fn a_wire_cut_in_the_feed_and_one_in_the_return() {
    let mut s = starter();
    s.bench.act(Act::Press(s.start));
    let (first, last) = (s.control[0], s.control[5]);
    s.bench.act(Act::Cut(first));
    assert_eq!(why(&s), feed(&[Open::Wire(first)]));
    s.bench.act(Act::MendWire(first));
    s.bench.act(Act::Cut(last));
    assert_eq!(why(&s), back(&[Open::Wire(last)]));
    assert!(s.bench.of(s.contactor).is_empty(), "that is no notice");
    s.bench.act(Act::Cut(first));
    assert_eq!(why(&s), feed(&[Open::Wire(first), Open::Wire(last)]));
}

#[test]
fn a_supply_that_is_lost() {
    let mut s = starter();
    s.bench.act(Act::Press(s.start));
    s.bench.act(Act::Lose(s.mains));
    assert_eq!(why(&s), Some(Why::NoSupply));
    assert_eq!(s.bench.run.why_off(s.motor), Some(Why::NoSupply));
}

#[test]
fn a_motor_behind_its_contactor_and_a_tripped_breaker() {
    let mut s = starter();
    let poles = |device| [way(device, 0), way(device, 1), way(device, 2)];
    assert_eq!(s.bench.run.why_off(s.motor), feed(&poles(s.contactor)));
    s.bench.push(s.start);
    assert_eq!(s.bench.run.why_off(s.motor), None);
    s.bench.act(Act::Trip(s.breaker));
    assert_eq!(s.bench.run.why_off(s.motor), feed(&poles(s.breaker)));
    assert_eq!(s.bench.run.why_off(s.breaker), None, "a breaker draws nothing");
}

#[test]
fn a_breaker_tripped_before_a_lamp_and_before_a_supply() {
    let mut d = Drawing::default();
    d.one_phase();
    let breaker = d.breaker(6.0, None, &[("L", "a"), ("N", "n")]);
    let lamp = d.lamp("a", "n", 230.0, Some(1.0));
    let supply = d.supply_24v(["a", "n"], ["+", "-"], None);
    let coil = d.coil("+", "-", rated(24.0, None), &[]);
    let mut b = d.tried();
    assert_eq!([lamp, supply, coil].map(|p| b.run.why_off(p)), [None, None, None]);
    b.act(Act::Trip(breaker));
    let both = feed(&[way(breaker, 0), way(breaker, 1)]);
    assert_eq!([lamp, supply].map(|p| b.run.why_off(p)), [both.clone(), both]);
    assert_eq!(b.run.why_off(coil), Some(Why::NoSupply), "the supply before it is the one to ask");
}

#[test]
fn a_side_that_was_never_joined() {
    let mut d = Drawing::default();
    d.one_phase();
    let no_return = d.lamp("L", "x", 230.0, None);
    let no_feed = d.lamp("y", "N", 230.0, None);
    let nothing = d.lamp("p", "q", 230.0, None);
    let same = d.lamp("L", "L", 230.0, None);
    let button = d.hand(Hand::SpringsBack, "L", "z", NO);
    let both = d.lamp("z", "nowhere", 230.0, None);
    let mut b = d.tried();
    let asked = [no_return, no_feed, nothing, same].map(|p| b.run.why_off(p));
    assert_eq!(asked, [back(&[]), Some(Why::NoSupply), Some(Why::NoSupply), back(&[])]);
    assert_eq!(b.run.why_off(both), feed(&[way(button, 0)]), "first what is open");
    b.act(Act::Press(button));
    assert_eq!(b.run.why_off(both), back(&[]));
}

#[test]
fn a_longer_way_round_and_a_way_through_another_load_are_no_answer() {
    let mut d = Drawing::default();
    d.one_phase();
    let button = d.hand(Hand::SpringsBack, "L", "a", NO);
    let lamp = d.lamp("a", "N", 230.0, None);
    // Beside it, by two contacts, and a lamp on the same point that is fed through a third.
    d.hand(Hand::Stays, "L", "b", NO);
    d.hand(Hand::Stays, "b", "a", NO);
    d.lamp("a", "c", 230.0, None);
    d.hand(Hand::Stays, "c", "L", NO);
    let b = d.tried();
    assert_eq!(b.run.why_off(lamp), feed(&[way(button, 0)]));
}

#[test]
fn no_more_than_five_things() {
    let mut d = Drawing::default();
    d.one_phase();
    let contacts: Vec<Part> = (0..7).map(|_| d.hand(Hand::Stays, "L", "a", NO)).collect();
    let lamp = d.lamp("a", "N", 230.0, None);
    let b = d.tried();
    let first: Vec<Open> = contacts[..5].iter().map(|c| way(*c, 0)).collect();
    assert_eq!(b.run.why_off(lamp), feed(&first));
}

#[test]
fn an_electronic_supply_and_a_return_that_is_switched() {
    let mut d = Drawing::default();
    d.dc_24v();
    let open = d.hand(Hand::Stays, "-", "M", NO);
    let made = d.feed("+", "M", 0.02);
    let sensor = d.device(Some(Kind::FedSensor(made)), &[]);
    let b = d.tried();
    assert_eq!(b.run.why_off(sensor), back(&[way(open, 0)]));
}

#[test]
fn a_motor_with_its_far_ends_open_waits_for_star_or_delta() {
    let (mut b, [_, switch, star, delta, motor]) = star_delta(true);
    b.act(Act::Fail { thing: Thing::Part(star), fault: Fault::CoilStuck });
    b.act(Act::Press(switch));
    b.run.advance(100);
    let Some(Why::ReturnOpen { open }) = b.run.why_off(motor) else { panic!("{:?}", b.run.why_off(motor)) };
    let has = |device: Part| open.iter().any(|o| matches!(o, Open::Way { device: d, .. } if *d == device));
    assert!(has(star) && has(delta), "{open:?}");
}
