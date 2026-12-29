//! Safety relays.

use ecad_electrical::circuits::simulation::model::{SafetyRelay, SafetyReset};
use ecad_electrical::circuits::simulation::run::Timing;

use super::*;

/// A safety relay with a switch in each channel, in its feedback loop and in its supply, a button to reset it, and a wire that joins
/// its channels once it is mended. Its ways: an output, a delayed one, and a contact that says it is off.
struct Relay {
    b: Bench,
    relay: Part,
    channels: [Part; 2],
    feedback: Part,
    supply: Part,
    button: Part,
    cross: WireId,
}

#[derive(Clone, Copy)]
enum How {
    ByItself,
    ByHand,
    LetGo,
}

fn relay(how: How, two: bool) -> Relay {
    let mut d = Drawing::default();
    d.dc_24v();
    let supply = d.hand(Hand::Stays, "+", "A1", NC);
    let channels = [d.hand(Hand::Stays, "S11", "S12", NC), d.hand(Hand::Stays, "S21", "S22", NC)];
    let feedback = d.hand(Hand::Stays, "Y1", "Y2", NC);
    let button = d.hand(Hand::SpringsBack, "S33", "S34", NO);
    let cross = d.wire("S12", "S22");
    let reset = [d.point("S33"), d.point("S34")];
    let made = SafetyRelay {
        feed: d.feed("A1", "-", 0.1),
        channel: [d.point("S11"), d.point("S12")],
        second: two.then(|| [d.point("S21"), d.point("S22")]),
        feedback: Some([d.point("Y1"), d.point("Y2")]),
        reset: match how {
            How::ByItself => SafetyReset::ByItself,
            How::ByHand => SafetyReset::ByHand(reset),
            How::LetGo => SafetyReset::ByHandLetGo(reset),
        },
        delay_ms: Some(500),
    };
    let ways = [("13", "14", NO), ("37", "38", (false, Moves::AfterItsTime, false)), ("41", "42", NC)];
    let relay = d.device(Some(Kind::SafetyRelay(made)), &ways);
    let mut b = d.tried();
    b.act(Act::Cut(cross));
    b.run.advance(20);
    Relay { b, relay, channels, feedback, supply, button, cross }
}

impl Relay {
    /// Works a switch and lets the relay see it.
    fn turn(&mut self, switch: Part) -> State {
        self.b.act(Act::Press(switch));
        self.b.run.advance(20);
        self.b.state(self.relay)
    }

    fn reset(&mut self) -> State {
        self.b.push(self.button);
        self.b.state(self.relay)
    }
}

#[test]
fn it_waits_for_its_reset_and_drops_with_either_channel() {
    for how in [How::ByHand, How::LetGo] {
        let mut r = relay(how, true);
        assert_eq!((r.b.state(r.relay), r.b.closed(r.relay)), (State::WaitsForReset, vec![false, false, true]));
        r.b.act(Act::Press(r.button));
        r.b.run.advance(100);
        let pressed = if matches!(how, How::LetGo) { State::WaitsForReset } else { State::On };
        assert_eq!(r.b.state(r.relay), pressed);
        r.b.act(Act::LetGo(r.button));
        r.b.run.advance(100);
        assert_eq!((r.b.state(r.relay), r.b.closed(r.relay)), (State::On, vec![true, true, false]));
        let [first, second] = r.channels;
        r.turn(first);
        assert!(!r.b.is_closed(r.relay, 0));
        assert_eq!(r.turn(second), State::Off);
        assert!(r.b.notices().is_empty(), "both are open now");
        assert_eq!(r.turn(first), State::WaitsForChannel);
        assert_eq!(r.turn(second), State::WaitsForReset);
        assert_eq!(r.reset(), State::On);
    }
}

#[test]
fn one_channel_alone_keeps_it_off_until_both_have_been_open() {
    let mut r = relay(How::LetGo, true);
    r.reset();
    let [first, second] = r.channels;
    assert_eq!(r.turn(second), State::WaitsForChannel);
    assert_eq!(r.b.of(r.relay), [What::ChannelStayed { channel: 1 }]);
    assert_eq!(r.turn(second), State::WaitsForChannel);
    assert_eq!(r.reset(), State::WaitsForChannel, "a reset does not help");
    assert_eq!(r.b.of(r.relay).len(), 1);
    r.turn(first);
    assert_eq!(r.b.of(r.relay), [What::ChannelStayed { channel: 2 }]);
    r.turn(second);
    assert!(r.b.notices().is_empty());
    r.turn(first);
    r.turn(second);
    assert_eq!(r.reset(), State::On);
}

#[test]
fn an_automatic_one_comes_back_by_itself_and_one_channel_is_enough_for_one() {
    let mut r = relay(How::ByItself, true);
    assert_eq!(r.b.state(r.relay), State::On);
    for channel in r.channels {
        r.turn(channel);
    }
    r.turn(r.channels[0]);
    assert_eq!(r.turn(r.channels[1]), State::On);

    let mut r = relay(How::ByItself, false);
    assert_eq!(r.turn(r.channels[1]), State::On, "it does not have that channel");
    assert_eq!(r.turn(r.channels[0]), State::Off);
    assert!(r.b.notices().is_empty());
    assert_eq!(r.turn(r.channels[0]), State::On);
}

#[test]
fn an_open_feedback_loop_stops_the_reset_and_not_the_outputs() {
    let mut r = relay(How::LetGo, true);
    assert_eq!(r.turn(r.feedback), State::WaitsForReset, "nobody has reset it yet");
    assert!(r.b.notices().is_empty());
    assert_eq!(r.reset(), State::WaitsForFeedback);
    assert_eq!(r.b.of(r.relay), [What::FeedbackOpen]);
    r.turn(r.feedback);
    assert_eq!(r.b.state(r.relay), State::WaitsForReset, "the reset has to come again");
    assert!(r.b.notices().is_empty());
    assert_eq!(r.reset(), State::On);
    assert_eq!(r.turn(r.feedback), State::On);
}

#[test]
fn an_open_feedback_loop_is_said_for_every_sort_of_reset_and_forgotten_with_a_channel() {
    let mut r = relay(How::ByItself, true);
    r.turn(r.feedback);
    assert_eq!(r.turn(r.channels[0]), State::WaitsForChannel);
    r.turn(r.channels[1]);
    r.turn(r.channels[0]);
    assert_eq!(r.turn(r.channels[1]), State::WaitsForFeedback);
    assert_eq!(r.b.of(r.relay), [What::FeedbackOpen]);
    assert_eq!(r.turn(r.feedback), State::On, "this one needs no other reset");

    let mut r = relay(How::ByHand, true);
    r.turn(r.feedback);
    assert_eq!(r.reset(), State::WaitsForFeedback);
    for channel in r.channels {
        r.turn(channel);
    }
    assert_eq!(r.b.state(r.relay), State::Off);
    assert!(r.b.notices().is_empty());
}

#[test]
fn channels_joined_to_each_other_open_the_outputs() {
    let mut r = relay(How::LetGo, true);
    r.reset();
    r.b.act(Act::MendWire(r.cross));
    r.b.run.advance(5);
    assert_eq!((r.b.state(r.relay), r.b.is_closed(r.relay, 0)), (State::Off, false));
    assert_eq!(r.b.of(r.relay), [What::ChannelsJoined]);
    assert_eq!(r.reset(), State::Off);
    r.b.act(Act::Cut(r.cross));
    r.b.run.advance(5);
    assert!(r.b.notices().is_empty());
    assert_eq!(r.reset(), State::On);
}

#[test]
fn a_delayed_output_opens_after_its_time_and_at_once_without_the_supply() {
    let mut r = relay(How::LetGo, true);
    r.reset();
    for channel in r.channels {
        r.b.act(Act::Press(channel));
    }
    r.b.run.advance(5);
    assert_eq!(r.b.closed(r.relay), [false, true, true]);
    r.b.run.advance(200);
    assert_eq!(r.b.run.timing(r.relay), Some(Timing { ran_ms: 200, of_ms: 500 }));
    r.b.run.advance(295);
    assert!(r.b.is_closed(r.relay, 1));
    r.b.run.advance(5);
    assert_eq!((r.b.closed(r.relay), r.b.run.timing(r.relay)), (vec![false, false, true], None));

    for channel in r.channels {
        r.turn(channel);
    }
    assert_eq!(r.reset(), State::On);
    assert_eq!(r.turn(r.supply), State::Off);
    assert_eq!(r.b.closed(r.relay), [false, false, true]);
    assert_eq!(r.turn(r.supply), State::WaitsForReset, "it does not start again by itself");
}
