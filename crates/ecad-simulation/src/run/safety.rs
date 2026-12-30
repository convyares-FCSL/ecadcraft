//! Safety relays.
//!
//! # Semantics
//! - It looks at its channels, its feedback loop and its reset at each step of time.
//! - When one channel opens and the other does not, it stays off until both are open at the same moment. That is forgotten when it
//!   loses its supply.
//! - A reset that comes while the feedback loop is open does nothing. That is said until the loop is closed or a channel opens, and
//!   then the reset has to come again.
//! - Its delayed outputs open after their time when a channel opens or the channels are joined, and at once when it loses its supply.

use std::collections::BTreeSet;

use super::super::model::{Figures, Point, SafetyRelay, SafetyReset};
use super::super::solve::Solution;
use super::fed::FeedPart;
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
        let seen = |s: Stands| (s.on, s.delayed, s.joined, s.stayed, s.no_feedback);
        fed_changed || seen(was) != seen(self.stands)
    }

    fn next(&self, now: &Solution, figures: &Figures, ms: u32) -> Stands {
        let was = self.stands;
        let second = self.made.second.unwrap_or(self.made.channel);
        let channels = [now.is_made(self.made.channel), now.is_made(second)];
        let joined = self.made.second.is_some_and(|second| are_joined(now, self.made.channel, second));
        let stayed = match (was.channels, channels) {
            (_, [false, false]) => None,
            ([true, _], [false, true]) => Some(2),
            ([_, true], [true, false]) => Some(1),
            _ => was.stayed,
        };
        let (reset, comes) = match self.made.reset {
            SafetyReset::ByItself => (false, true),
            SafetyReset::ByHand(ends) => (now.is_made(ends), now.is_made(ends)),
            SafetyReset::ByHandLetGo(ends) => (now.is_made(ends), was.reset && !now.is_made(ends)),
        };
        let safe = channels == [true, true] && !joined && stayed.is_none();
        let feedback = self.made.feedback.is_none_or(|ends| now.is_made(ends));
        let on = safe && (was.on || (comes && feedback));
        let no_feedback = safe && !on && !feedback && (comes || was.no_feedback);
        let ran_ms = if on || was.on { 0 } else { was.ran_ms.saturating_add(ms) };
        let delayed = on || (was.delayed && ran_ms < self.delay(figures));
        Stands { channels, joined, stayed, reset, no_feedback, on, delayed, ran_ms }
    }

    fn delay(&self, figures: &Figures) -> u32 {
        self.made.delay_ms.unwrap_or(figures.timer_ms)
    }

    pub(super) fn timing(&self, figures: &Figures) -> Option<Timing> {
        (self.is_delayed_on() && !self.stands.on).then(|| Timing { ran_ms: self.stands.ran_ms, of_ms: self.delay(figures) })
    }

    pub(super) fn state(&self) -> State {
        let Stands { channels, joined, stayed, no_feedback, on, .. } = self.stands;
        if on {
            State::On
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

    pub(super) fn wrongs(&self) -> Vec<What> {
        let joined = self.stands.joined.then_some(What::ChannelsJoined);
        let stayed = self.stands.stayed.map(|channel| What::ChannelStayed { channel });
        let no_feedback = self.stands.no_feedback.then_some(What::FeedbackOpen);
        joined.into_iter().chain(stayed).chain(no_feedback).collect()
    }
}

/// Whether two channels are joined to each other. Two that share a point cannot be told apart.
fn are_joined(now: &Solution, a: [Point; 2], b: [Point; 2]) -> bool {
    let pairs = || a.into_iter().flat_map(|x| b.into_iter().map(move |y| [x, y]));
    pairs().all(|[x, y]| x != y) && pairs().any(|ends| now.is_made(ends))
}
