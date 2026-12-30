//! Relays, buttons and what they do with time.

use ecad_electrical::circuits::simulation::run::{Fault, Refused};

use super::*;

/// A motor with its breaker, contactor, overload relay, emergency stop, stop and start buttons.
pub(in super::super) struct Starter {
    pub(in super::super) bench: Bench,
    pub(in super::super) mains: Source,
    pub(in super::super) breaker: Part,
    pub(in super::super) contactor: Part,
    pub(in super::super) overload: Part,
    pub(in super::super) motor: Part,
    pub(in super::super) emergency: Part,
    pub(in super::super) stop: Part,
    pub(in super::super) start: Part,
    pub(in super::super) control: Vec<WireId>,
}

pub(in super::super) fn starter() -> Starter {
    let mut d = Drawing::default();
    let mains = d.three_phases();
    let breaker = d.breaker(10.0, Some(10.0), &[("L1", "Q 2"), ("L2", "Q 4"), ("L3", "Q 6")]);
    d.breaker(2.0, Some(5.0), &[("L1", "F 2")]);
    let hold = ("K 13", "K 14", NO);
    let poles = [("K 1", "K 2", POLE), ("K 3", "K 4", POLE), ("K 5", "K 6", POLE), hold];
    let contactor = d.coil("K A1", "K A2", rated(230.0, Some(0.05)), &poles);
    let through = (true, Moves::Never, true);
    let overload = d.device(
        Some(Kind::Breaker(Breaker { rated: Some(4.0), at_once: None, residual: false, by_hand: false })),
        &[
            ("K 2", "U", through),
            ("K 4", "V", through),
            ("K 6", "W", through),
            ("O 95", "O 96", (true, Moves::OnTrip, false)),
            ("O 97", "O 98", (false, Moves::OnTrip, false)),
        ],
    );
    let motor = d.load(Shows::Turns, &["U", "V", "W"], rated(400.0, Some(3.5)));
    let emergency = d.hand(Hand::Stays, "S0 1", "S0 2", NC);
    let stop = d.hand(Hand::SpringsBack, "S1 1", "S1 2", NC);
    let start = d.hand(Hand::SpringsBack, "S2 3", "S2 4", NO);
    for (a, b) in [("Q 2", "K 1"), ("Q 4", "K 3"), ("Q 6", "K 5")] {
        d.wire(a, b);
    }
    let chain =
        [("F 2", "O 95"), ("O 96", "S0 1"), ("S0 2", "S1 1"), ("S1 2", "S2 3"), ("S2 4", "K A1"), ("K A2", "N"), ("S2 3", "K 13"), ("S2 4", "K 14")];
    let control = chain.iter().map(|(a, b)| d.wire(a, b)).collect();
    Starter { bench: d.tried(), mains, breaker, contactor, overload, motor, emergency, stop, start, control }
}

impl Starter {
    fn turns(&self) -> bool {
        matches!(self.bench.state(self.motor), State::Turning { .. })
    }

    /// Starts it and lets it run up.
    fn running(mut self) -> Starter {
        self.bench.push(self.start);
        self.bench.run.advance(1_500);
        assert_eq!(self.bench.state(self.motor), State::Turning { forward: true, speed: 1.0 });
        assert!(self.bench.notices().is_empty());
        self
    }
}

#[test]
fn start_holds_itself_and_stop_drops_it() {
    let mut s = starter();
    s.bench.run.advance(500);
    assert!(!s.turns());
    let mut s = s.running();
    assert_eq!(s.bench.state(s.contactor), State::PulledIn);
    s.bench.push(s.stop);
    assert_eq!(s.bench.state(s.contactor), State::Off);
    s.bench.run.advance(500);
    assert!(matches!(s.bench.state(s.motor), State::Turning { speed, .. } if speed < 0.5), "it runs down");
    s.bench.run.advance(1_000);
    assert_eq!(s.bench.state(s.motor), State::Off);
}

#[test]
fn a_contactor_takes_its_time() {
    let mut s = starter();
    s.bench.act(Act::Press(s.start));
    s.bench.run.advance(15);
    assert_eq!(s.bench.state(s.contactor), State::Off);
    s.bench.run.advance(5);
    assert_eq!(s.bench.state(s.contactor), State::PulledIn);
}

#[test]
fn an_emergency_stop_a_trip_and_a_lost_supply_drop_it_and_none_starts_it_again() {
    for case in 0..3 {
        let mut s = starter().running();
        let (off, on) = match case {
            0 => (Act::Press(s.emergency), Act::Press(s.emergency)),
            1 => (Act::Trip(s.overload), Act::Reset(s.overload)),
            _ => (Act::Lose(s.mains), Act::GiveBack(s.mains)),
        };
        s.bench.act(off);
        s.bench.run.advance(2_000);
        assert!(!s.turns(), "case {case}");
        s.bench.act(on);
        s.bench.run.advance(2_000);
        assert!(!s.turns(), "case {case} starts by itself");
        s.running();
    }
}

#[test]
fn each_control_wire_cut_stops_it_or_keeps_it_from_holding() {
    for i in 0..starter().control.len() {
        let mut s = starter().running();
        s.bench.act(Act::Cut(s.control[i]));
        s.bench.run.advance(2_000);
        assert!(!s.turns(), "wire {i}");
    }
}

#[test]
fn a_jammed_motor_trips_the_overload_relay_and_its_poles_stay_joined() {
    let mut s = starter().running();
    s.bench.act(Act::Fail { thing: Thing::Part(s.motor), fault: Fault::Jammed });
    assert_eq!(s.bench.state(s.motor), State::Jammed);
    s.bench.run.advance(4_900);
    assert_eq!(s.bench.state(s.contactor), State::PulledIn);
    s.bench.run.advance(200);
    assert_eq!(s.bench.state(s.overload), State::Tripped);
    assert_eq!((0..5).map(|w| s.bench.run.is_closed(s.overload, w).unwrap()).collect::<Vec<_>>(), [true, true, true, false, true]);
    assert_eq!(s.bench.state(s.contactor), State::Off);
    assert_eq!(s.bench.state(s.breaker), State::On, "only the relay trips");
    s.bench.act(Act::Mend(Thing::Part(s.motor)));
    s.bench.run.advance(1_000);
    assert!(!s.turns());
    assert_eq!(s.bench.of(s.overload).len(), 1, "it stays tripped");
    s.bench.act(Act::Reset(s.overload));
    assert!(s.bench.notices().is_empty());
    s.running();
}

#[test]
fn a_welded_contactor_keeps_the_motor_running_after_stop() {
    let mut s = starter().running();
    s.bench.act(Act::Fail { thing: Thing::Part(s.contactor), fault: Fault::Welded });
    s.bench.push(s.stop);
    s.bench.run.advance(2_000);
    assert!(s.turns());
    s.bench.act(Act::Mend(Thing::Part(s.contactor)));
    s.bench.push(s.stop);
    s.bench.run.advance(2_000);
    assert!(!s.turns());
}

#[test]
fn a_stuck_coil_does_not_pull_in() {
    let mut s = starter();
    s.bench.act(Act::Fail { thing: Thing::Part(s.contactor), fault: Fault::CoilStuck });
    s.bench.push(s.start);
    assert_eq!(s.bench.state(s.contactor), State::Off);
}

#[test]
fn a_relay_that_switches_itself_off_chatters_until_it_is_cut() {
    let mut d = Drawing::default();
    d.one_phase();
    let wire = d.wire("L", "a");
    let relay = d.coil("b", "N", rated(230.0, None), &[("a", "b", NC)]);
    let mut b = d.tried();
    b.run.advance(3_000);
    assert_eq!(b.of(relay), [What::Chatters]);
    assert!(b.notices()[0].at_ms < 1_000, "said once, when it began");
    b.act(Act::Cut(wire));
    b.run.advance(1_100);
    assert!(b.notices().is_empty());
}

/// Pressed as fast as a test can: that is the button, and not the relay's own contacts.
#[test]
fn a_contactor_that_is_switched_many_times_in_a_second_does_not_chatter() {
    let mut s = starter();
    let mut moves = 0;
    for _ in 0..12 {
        for (button, state) in [(s.start, State::PulledIn), (s.stop, State::Off)] {
            s.bench.act(Act::Press(button));
            s.bench.run.advance(25);
            moves += usize::from(s.bench.state(s.contactor) == state);
            s.bench.act(Act::LetGo(button));
            assert_eq!(s.bench.of(s.contactor), []);
        }
    }
    assert_eq!(moves, 24, "it moved each time, all in {} ms", s.bench.run.now_ms());
}

#[test]
fn a_relay_that_an_act_starts_to_chatter_is_said_also_while_more_is_done() {
    let mut d = Drawing::default();
    d.one_phase();
    let switch = d.hand(Hand::Stays, "L", "a", NO);
    let other = d.hand(Hand::Stays, "L", "x", NO);
    let relay = d.coil("b", "N", rated(230.0, None), &[("a", "b", NC)]);
    let mut b = d.tried();
    b.run.advance(1_000);
    assert_eq!(b.of(relay), []);
    b.act(Act::Press(switch));
    b.run.advance(1_000);
    assert_eq!(b.of(relay), [What::Chatters]);
    for _ in 0..10 {
        b.act(Act::Press(other));
        b.run.advance(200);
        assert_eq!(b.of(relay), [What::Chatters]);
    }
}

#[test]
fn a_dc_coil_on_ac_does_not_pull_in_and_says_so() {
    let mut d = Drawing::default();
    d.one_phase();
    let relay = d.coil("L", "N", Rated { volts: Some(230.0), dc: Some(true), amps: None }, &[]);
    let any = d.coil("L", "N", Rated::default(), &[]);
    let mut b = d.tried();
    b.run.advance(100);
    assert_eq!((b.state(relay), b.of(relay)), (State::Off, vec![What::WrongSort { needs_dc: true }]));
    assert_eq!(b.state(any), State::PulledIn, "one that does not say its voltage pulls in at any");
}

#[test]
fn a_sensor_and_a_selector_stay_as_they_are_put() {
    let mut d = Drawing::default();
    d.one_phase();
    let sensor = d.device(Some(Kind::Sensor), &[("L", "a", NO)]);
    let selector = d.hand(Hand::Stays, "a", "b", NO);
    let disconnect = d.device(Some(Kind::Disconnect), &[("b", "c", POLE)]);
    let lamp = d.lamp("c", "N", 230.0, None);
    let mut b = d.tried();
    b.act(Act::Sense { device: sensor, on: true });
    b.push(selector);
    assert_eq!(b.state(lamp), State::Lit);
    b.act(Act::Switch { device: disconnect, on: false });
    assert_eq!(b.state(lamp), State::Off);
    assert_eq!(b.run.act(Act::Press(sensor)), Err(Refused::NotThisKind));
    assert_eq!(b.run.act(Act::Cut(WireId(99))), Err(Refused::NoSuchWire));
}

#[test]
fn a_supply_that_takes_away_its_own_input_comes_to_rest() {
    let mut d = Drawing::default();
    d.one_phase();
    // Its input is in series with a lamp: with a load on it, it gets too little.
    d.lamp("L", "a", 230.0, Some(0.05));
    let supply = d.supply_24v(["a", "N"], ["+", "-"], None);
    d.lamp("+", "-", 24.0, Some(5.0));
    let mut b = d.tried();
    b.run.advance(100);
    assert_eq!(b.state(supply), State::Off);
}

#[test]
fn a_reset_puts_everything_back() {
    let mut s = starter().running();
    s.bench.act(Act::Cut(s.control[0]));
    s.bench.act(Act::Switch { device: s.breaker, on: false });
    s.bench.run.reset();
    assert_eq!((s.bench.run.now_ms(), s.turns()), (0, false));
    s.running();
}
