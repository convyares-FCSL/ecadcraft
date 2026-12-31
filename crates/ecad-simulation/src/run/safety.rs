//! Safety relays.
//!
//! # Semantics
//! - It looks at its channels, its feedback loop and its reset at each step of time.
//! - When one channel opens and the other does not, it stays off until both are open at the same moment. That is forgotten when it
//!   loses its supply.
//! - Its reset is two points that a button joins, or one that a voltage comes to.
//! - A reset that comes while the feedback loop is open does nothing. That is said until the loop is closed or a channel opens, and
//!   then the reset has to come again.
//! - **With test pulses said** a channel is made while just its own pulse comes back ([`Solution::comes_back`]). Another pulse there, a plain supply, or
//!   its two channels on each other are a fault: it goes off, and stays so when that is gone. It is forgotten with its supply, or when its
//!   reset is pressed with both channels as they should be; that press starts it as well. One that resets itself, or whose reset is
//!   bridged, has to lose its supply.
//! - Its delayed outputs open after their time when a channel opens or the channels are joined, and at once when it loses its supply.

use std::collections::BTreeSet;

use super::super::model::{Figures, Point, ResetAt, SafetyRelay, SafetyReset};
use super::super::pulses::{Got, PulseAt, WrongPulse};
use super::super::solve::Solution;
use super::fed::FeedPart;
use super::felt::{across, is_enough};
use super::notices::What;
use super::{State, Timing};

#[derive(Debug, Clone)]
pub(super) struct SafetyPart {
    made: SafetyRelay,
    pub(super) feed: FeedPart,
    stands: Stands,
}

/// How it stands while it has its supply.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Stands {
    /// Of each channel, whether it is made. A relay with one has that one twice.
    channels: [bool; 2],
    joined: bool,
    /// A wrong pulse came.
    in_fault: bool,
    /// The channel, 1 or 2, that did not open with the other.
    stayed: Option<u32>,
    reset: bool,
    /// The reset came, and the feedback loop has been open since.
    no_feedback: bool,
    on: bool,
    /// Its delayed outputs are closed.
    delayed: bool,
    /// Since its outputs opened, while the delayed ones are still closed.
    ran_ms: u32,
}

impl SafetyPart {
    pub(super) fn new(made: SafetyRelay, marked: &BTreeSet<[Point; 2]>) -> SafetyPart {
        SafetyPart { made, feed: FeedPart::new(Some(made.feed), marked), stands: Stands::default() }
    }

    pub(super) fn is_on(&self) -> bool {
        self.feed.is_fed() && self.stands.on
    }

    pub(super) fn is_delayed_on(&self) -> bool {
        self.feed.is_fed() && self.stands.delayed
    }

    /// Lets the time pass. Whether anything of it changed that a way or a notice shows.
    pub(super) fn pass(&mut self, now: &Solution, figures: &Figures, ms: u32) -> bool {
        let fed_changed = self.feed.pass(now, figures);
        let was = self.stands;
        self.stands = if self.feed.is_fed() { self.next(now, figures, ms) } else { Stands::default() };
        let seen = |s: Stands| (s.on, s.delayed, s.joined, s.in_fault, s.stayed, s.no_feedback);
        fed_changed || seen(was) != seen(self.stands)
    }

    fn next(&self, now: &Solution, figures: &Figures, ms: u32) -> Stands {
        let was = self.stands;
        let second = self.made.second.unwrap_or(self.made.channel);
        let channels = [now.comes_back(self.made.channel), now.comes_back(second)];
        let joined = self.made.second.is_some_and(|second| are_joined(now, self.made.channel, second));
        // The points of its channels that a reset is wired to say nothing of the reset.
        let is_made = |ends: [Point; 2]| if self.shares_a_channel(ends) { now.touch(ends) } else { now.comes_back(ends) };
        let is_there = |at: ResetAt| match at {
            ResetAt::Joined(ends) => is_made(ends),
            ResetAt::Fed(at) => is_enough(across(now, [at, self.made.feed.ends[1]]), self.made.feed.rated.volts, figures.pull_in),
        };
        let (reset, comes) = match self.made.reset {
            SafetyReset::ByItself => (false, true),
            SafetyReset::ByHand(at) => (is_there(at), is_there(at)),
            SafetyReset::ByHandLetGo(at) => (is_there(at), was.reset && !is_there(at)),
        };
        let is_wrong = self.wrong_channels(now).next().is_some() || joined && self.expects_pulses(now);
        let is_cleared = match self.made.reset {
            SafetyReset::ByItself => false,
            SafetyReset::ByHand(_) => reset && !was.reset,
            SafetyReset::ByHandLetGo(_) => comes,
        };
        let in_fault = is_wrong || (was.in_fault && !(is_cleared && channels == [true, true] && !joined));
        let stayed = match (was.channels, channels) {
            _ if in_fault => None,
            (_, [false, false]) => None,
            ([true, _], [false, true]) => Some(2),
            ([_, true], [true, false]) => Some(1),
            _ => was.stayed,
        };
        let safe = channels == [true, true] && !joined && stayed.is_none() && !in_fault;
        let feedback = self.made.feedback.is_none_or(is_made);
        let on = safe && (was.on || (comes && feedback));
        let no_feedback = safe && !on && !feedback && (comes || was.no_feedback);
        let ran_ms = if on || was.on { 0 } else { was.ran_ms.saturating_add(ms) };
        let delayed = on || (was.delayed && ran_ms < self.delay(figures));
        Stands { channels, joined, in_fault, stayed, reset, no_feedback, on, delayed, ran_ms }
    }

    fn delay(&self, figures: &Figures) -> u32 {
        self.made.delay_ms.unwrap_or(figures.timer_ms)
    }

    pub(super) fn timing(&self, figures: &Figures) -> Option<Timing> {
        (self.is_delayed_on() && !self.stands.on).then(|| Timing { ran_ms: self.stands.ran_ms, of_ms: self.delay(figures) })
    }

    pub(super) fn state(&self) -> State {
        let Stands { channels, joined, in_fault, stayed, no_feedback, on, .. } = self.stands;
        if on {
            State::On
        } else if self.feed.is_fed() && in_fault {
            State::InFault
        } else if !self.feed.is_fed() || joined || channels == [false, false] {
            State::Off
        } else if stayed.is_some() || channels != [true, true] {
            State::WaitsForChannel
        } else if no_feedback {
            State::WaitsForFeedback
        } else {
            State::WaitsForReset
        }
    }

    /// Whether one of these points is of a channel.
    fn shares_a_channel(&self, ends: [Point; 2]) -> bool {
        ends.iter().any(|p| self.made.channel.contains(p) || self.made.second.is_some_and(|second| second.contains(p)))
    }

    /// Whether a channel of it expects a pulse.
    fn expects_pulses(&self, now: &Solution) -> bool {
        [Some(self.made.channel), self.made.second].into_iter().flatten().flatten().any(|at| now.sees(at).is_some())
    }

    /// What is wrong with the pulses that come to its channels.
    fn wrong_channels<'n>(&self, now: &'n Solution) -> impl Iterator<Item = What> + 'n {
        let channels = [Some(self.made.channel), self.made.second].into_iter().flatten().zip(1..);
        let wrong = channels.filter_map(|(ends, n)| wrong_pulse(now, ends, PulseAt::Channel(n)));
        wrong.filter(|what| !matches!(what, What::WrongPulse { is: WrongPulse::NotGiven, .. }))
    }

    /// What is wrong with the test pulses that come to it at this moment.
    fn wrong_pulses(&self, now: &Solution) -> Vec<What> {
        if !self.feed.is_fed() {
            return Vec::new();
        }
        let of = |ends: Option<[Point; 2]>, at: PulseAt| {
            let ends = ends.filter(|ends| matches!(at, PulseAt::Channel(_)) || !self.shares_a_channel(*ends));
            ends.and_then(|ends| wrong_pulse(now, ends, at))
        };
        let reset = match self.made.reset {
            SafetyReset::ByItself => None,
            SafetyReset::ByHand(at) | SafetyReset::ByHandLetGo(at) => at.joined(),
        };
        let channels = [of(Some(self.made.channel), PulseAt::Channel(1)), of(self.made.second, PulseAt::Channel(2))];
        let has_both = |what: &Option<What>| matches!(what, Some(What::WrongPulse { is: WrongPulse::OtherToo(_), .. }));
        let is_joined = self.stands.joined && self.expects_pulses(now);
        // With both pulses at both, that its channels are joined says it for the two.
        let are_one = is_joined && (channels.iter().all(has_both) || channels.iter().all(Option::is_none));
        let channels = channels.into_iter().flatten().filter(|_| !are_one);
        are_one
            .then_some(What::ChannelsJoined)
            .into_iter()
            .chain(channels)
            .chain(of(self.made.feedback, PulseAt::Feedback))
            .chain(of(reset, PulseAt::Reset))
            .collect()
    }

    /// What its pulses have to do with it being off: what is wrong with them now, else that it is in fault still.
    pub(super) fn told_of_pulses(&self, now: &Solution) -> Vec<What> {
        let resets = self.made.reset != SafetyReset::ByItself;
        let is_past = self.stands.in_fault && !self.stands.joined && self.wrong_channels(now).next().is_none();
        self.wrong_pulses(now).into_iter().chain(is_past.then_some(What::InFault { resets })).collect()
    }

    pub(super) fn wrongs(&self, now: &Solution) -> Vec<What> {
        let told = self.told_of_pulses(now);
        let joined = (self.stands.joined && !self.expects_pulses(now)).then_some(What::ChannelsJoined);
        let stayed = self.stands.stayed.map(|channel| What::ChannelStayed { channel });
        let no_feedback = self.stands.no_feedback.then_some(What::FeedbackOpen);
        told.into_iter().chain(joined).chain(stayed).chain(no_feedback).collect()
    }
}

/// Whether two channels are joined to each other. Two that share a point cannot be told apart.
fn are_joined(now: &Solution, a: [Point; 2], b: [Point; 2]) -> bool {
    let pairs = || a.into_iter().flat_map(|x| b.into_iter().map(move |y| [x, y]));
    pairs().all(|[x, y]| x != y) && pairs().any(|ends| now.touch(ends))
}

/// What is wrong with the test pulse that one of these points expects. `None`: neither expects one, it has its own, or nothing comes.
pub(super) fn wrong_pulse(now: &Solution, ends: [Point; 2], at: PulseAt) -> Option<What> {
    let sees = ends.iter().find_map(|p| now.sees(*p))?;
    match &sees.got {
        Got::Wrong(is) => Some(What::WrongPulse { at, expects: sees.expects.clone(), is: is.clone() }),
        Got::Nothing | Got::ItsOwn => None,
    }
}
