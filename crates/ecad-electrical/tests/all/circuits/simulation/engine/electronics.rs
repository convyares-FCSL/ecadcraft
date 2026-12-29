//! Sensors with a switched output, and PLC cards.

use ecad_electrical::circuits::simulation::run::Refused;

use super::*;

#[test]
fn a_pnp_sensor_gives_its_plus_only_with_its_supply() {
    let mut d = Drawing::default();
    d.dc_24v();
    let minus = d.wire("-", "B 3");
    let plus = d.wire("+", "B 1");
    let feed = d.feed("B 1", "B 3", 0.02);
    let sensor = d.device(Some(Kind::FedSensor(feed)), &[("B 1", "B 4", NO), ("B 1", "B 2", NC)]);
    let lamp = d.lamp("B 4", "-", 24.0, Some(0.1));
    let mut b = d.tried();
    b.run.advance(5);
    near(b.amps(plus), 0.02);
    assert_eq!((b.state(sensor), b.closed(sensor)), (State::Off, vec![false, true]));
    b.act(Act::Sense { device: sensor, on: true });
    assert_eq!((b.state(sensor), b.closed(sensor), b.state(lamp)), (State::On, vec![true, false], State::Lit));
    near(b.amps(plus), 0.12);
    b.act(Act::Cut(minus));
    b.run.advance(5);
    assert_eq!((b.state(sensor), b.closed(sensor), b.state(lamp)), (State::Off, vec![false, false], State::Off));
    b.act(Act::MendWire(minus));
    b.run.advance(5);
    assert_eq!((b.state(sensor), b.state(lamp)), (State::On, State::Lit));
}

#[test]
fn an_npn_sensor_gives_its_minus() {
    let mut d = Drawing::default();
    d.dc_24v();
    let feed = d.feed("+", "-", 0.02);
    let sensor = d.device(Some(Kind::FedSensor(feed)), &[("-", "out", NO)]);
    let inputs = vec![d.input(1, "+", "out")];
    let card = d.card(None, inputs, &[]);
    let mut b = d.tried();
    b.run.advance(10);
    assert_eq!(b.run.input(card, 1), Some(false));
    b.act(Act::Sense { device: sensor, on: true });
    b.run.advance(5);
    assert_eq!(b.run.input(card, 1), Some(true));
}

#[test]
fn a_sensor_says_too_little_and_breaks_at_far_too_much() {
    for (volts, state) in [(12.0, State::Off), (230.0, State::Broken)] {
        let mut d = Drawing::default();
        d.mains(&[("+", Volts { ac: [0.0; 2], dc: volts }), ("-", Volts::default())]);
        let feed = d.feed("+", "-", 0.02);
        let sensor = d.device(Some(Kind::FedSensor(feed)), &[("+", "out", NO)]);
        let mut b = d.tried();
        b.act(Act::Sense { device: sensor, on: true });
        b.run.advance(100);
        assert_eq!((b.state(sensor), b.is_live("out")), (state, false));
        let said = b.of(sensor);
        assert!(matches!(said[..], [What::TooLow { .. } | What::Broken { .. }]), "{said:?}");
    }
}

#[test]
fn what_is_marked_does_not_work_on_dc_the_wrong_way_round() {
    for marked in [true, false] {
        let mut d = Drawing::default();
        d.dc_24v();
        let supply = d.supply_24v(["-", "+"], ["out +", "out -"], None);
        if let Some(Kind::Supply(made)) = &mut d.circuit.devices[supply.0].kind {
            made.input_volts = Some(24.0);
        }
        if marked {
            d.mark("-", "+");
        }
        let feed = d.feed("-", "+", 0.02);
        let sensor = d.device(Some(Kind::FedSensor(feed)), &[("-", "out", NO)]);
        let card = d.card(Some(feed), Vec::new(), &[]);
        let coil = d.coil("-", "+", rated(24.0, None), &[]);
        let lamp = d.lamp("-", "+", 24.0, None);
        let motor = d.load(Shows::Turns, &["-", "+"], rated(24.0, None));
        let mut b = d.tried();
        b.act(Act::Sense { device: sensor, on: true });
        b.run.advance(2_000);
        for (device, works) in [(sensor, State::On), (card, State::On), (supply, State::On), (coil, State::PulledIn), (lamp, State::Lit)] {
            let (state, said) = if marked { (State::Off, vec![What::Reversed]) } else { (works, Vec::new()) };
            assert_eq!((b.state(device), b.of(device)), (state, said), "marked: {marked}");
        }
        assert_eq!((b.state(motor), b.of(motor)), (State::Turning { forward: false, speed: 1.0 }, Vec::new()), "a motor turns the other way");
    }
}

#[test]
fn what_is_marked_works_the_right_way_round_and_on_ac() {
    let mut d = Drawing::default();
    d.dc_24v();
    d.mark("+", "-");
    let feed = d.feed("+", "-", 0.02);
    let sensor = d.device(Some(Kind::FedSensor(feed)), &[("+", "out", NO)]);
    let mut b = d.tried();
    b.act(Act::Sense { device: sensor, on: true });
    b.run.advance(5);
    assert_eq!((b.state(sensor), b.of(sensor)), (State::On, Vec::new()));

    let mut d = Drawing::default();
    d.one_phase();
    d.mark("L", "N");
    let lamp = d.lamp("L", "N", 230.0, None);
    let b = d.tried();
    assert_eq!((b.state(lamp), b.of(lamp)), (State::Lit, Vec::new()));
}

#[test]
fn an_output_closes_at_1_while_its_card_is_fed() {
    let mut d = Drawing::default();
    d.dc_24v();
    let supply = d.wire("+", "A 1");
    let feed = d.feed("A 1", "-", 0.05);
    // One gives the supply of its group, one is a relay contact with its own common.
    let card = d.card(Some(feed), Vec::new(), &[("+", "Q 0", 0), ("com", "Q 1", 1)]);
    let mut b = d.tried();
    b.run.advance(10);
    assert_eq!((b.state(card), b.closed(card)), (State::On, vec![false, false]));
    b.output(card, 0, true);
    b.output(card, 1, true);
    assert_eq!((b.closed(card), b.is_live("Q 0"), b.is_live("Q 1")), (vec![true, true], true, false));
    b.act(Act::Cut(supply));
    b.run.advance(5);
    assert_eq!((b.state(card), b.closed(card)), (State::Off, vec![false, false]));
    assert_eq!(b.run.output(card, 0), Some(true), "the program's value stays");
    b.act(Act::MendWire(supply));
    b.run.advance(5);
    b.output(card, 0, false);
    assert_eq!(b.closed(card), [false, true]);
    assert_eq!(b.run.act(Act::Output { device: card, channel: 7, on: true }), Err(Refused::NoSuchChannel));
    assert_eq!((b.run.output(card, 7), b.run.input(card, 0)), (None, None));
}

/// An input behind a switch, fed from a voltage that can be chosen by which mains is there.
fn input_at(volts: &[Volts]) -> (Bench, Part, Vec<Source>) {
    let mut d = Drawing::default();
    let sources = volts.iter().map(|v| d.mains(&[("in", *v), ("0", Volts::default())])).collect();
    let inputs = vec![d.input(3, "in", "0")];
    let card = d.card(None, inputs, &[]);
    (d.tried(), card, sources)
}

fn dc(volts: f64) -> Volts {
    Volts { ac: [0.0; 2], dc: volts }
}

#[test]
fn an_input_reads_1_from_15_volts_and_0_under_5_and_stays_between() {
    let (mut b, card, sources) = input_at(&[dc(24.0), dc(10.0), dc(4.0)]);
    for source in &sources {
        b.act(Act::Lose(*source));
    }
    for (source, reads, unclear) in [(1, false, true), (0, true, false), (1, true, true), (2, false, false), (1, false, true)] {
        b.act(Act::GiveBack(sources[source]));
        b.run.advance(10);
        assert_eq!(b.run.input(card, 3), Some(reads));
        assert_eq!(b.of(card).len(), usize::from(unclear), "{:?}", b.of(card));
        assert!(b.of(card).iter().all(|w| matches!(w, What::InputUnclear { channel: 3, rated: 24.0, .. })));
        b.act(Act::Lose(sources[source]));
    }
    b.run.advance(10);
    assert_eq!(b.run.input(card, 3), Some(false));
}

#[test]
fn an_input_does_not_read_minus_or_ac_and_too_much_breaks_its_card() {
    for (volts, state, said) in [
        (dc(-24.0), State::On, vec![]),
        (ac(24.0, 0.0), State::On, vec![What::WrongSort { needs_dc: true }]),
        (dc(230.0), State::Broken, vec![What::Broken { volts: 230.0, rated: 24.0 }]),
    ] {
        let (mut b, card, _) = input_at(&[volts]);
        b.run.advance(10);
        let is: Vec<_> = b.of(card).iter().map(ToString::to_string).collect();
        assert_eq!((b.run.input(card, 3), b.state(card)), (Some(false), state));
        assert_eq!(is, said.iter().map(ToString::to_string).collect::<Vec<_>>());
    }
}

#[test]
fn an_input_draws_three_milliamperes_and_can_be_forced() {
    let mut d = Drawing::default();
    d.dc_24v();
    let wire = d.wire("+", "in");
    let feed = d.feed("+", "-", 0.05);
    let supply = d.hand(Hand::Stays, "-", "M", NC);
    let feed = Feed { ends: [feed.ends[0], d.point("M")], ..feed };
    let inputs = vec![d.input(0, "in", "-"), d.input(1, "x", "-")];
    let card = d.card(Some(feed), inputs, &[]);
    let mut b = d.tried();
    b.run.advance(10);
    near(b.amps(wire), 0.003);
    assert_eq!([0, 1].map(|c| b.run.input(card, c).unwrap()), [true, false]);
    b.act(Act::Force { device: card, channel: 1, value: Some(true) });
    b.act(Act::Force { device: card, channel: 0, value: Some(false) });
    assert_eq!([0, 1].map(|c| b.run.input(card, c).unwrap()), [false, true]);
    assert_eq!([0, 1].map(|c| b.run.forced(card, c)), [Some(false), Some(true)]);
    for channel in [0, 1] {
        b.act(Act::Force { device: card, channel, value: None });
    }
    assert_eq!([0, 1].map(|c| b.run.input(card, c).unwrap()), [true, false]);
    assert_eq!(b.run.forced(card, 0), None);
    b.act(Act::Press(supply));
    b.run.advance(5);
    assert_eq!(b.run.input(card, 0), Some(false), "without its supply a card reads nothing");
    assert_eq!(b.run.act(Act::Force { device: card, channel: 9, value: None }), Err(Refused::NoSuchChannel));
}
