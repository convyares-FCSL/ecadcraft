//! How fast the program of a PLC goes, against real time.
//!
//! # Semantics
//! - The PLC says how many cycles it did and how long one is meant to take. That time against the time that went by is its speed: 1 is real
//!   time, 0 stands still.
//! - It is the mean over the last [`SPAN`], so that the time an answer takes does not make it jump. Before that long went by it is not known.
//! - A PLC is **slow** when it stayed under [`SLOW`] for [`SLOW_FOR`], until it reaches [`NOT_SLOW`].
//! - The count goes on from zero after its largest number. One that went back is a program that began anew, and so is the measuring.

use std::collections::VecDeque;
use std::time::Duration;

/// The time a speed is the mean of.
pub const SPAN: Duration = Duration::from_secs(2);
/// Under this speed for [`SLOW_FOR`] a PLC is slow.
pub const SLOW: f64 = 0.7;
/// How long it has to be under [`SLOW`].
pub const SLOW_FOR: Duration = Duration::from_secs(3);
/// From this speed on it is slow no more.
pub const NOT_SLOW: f64 = 0.8;

/// How fast a PLC goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pace {
    /// How many times real time.
    pub speed: f64,
    /// It has been well under real time for a while.
    pub is_slow: bool,
}

/// What a PLC said of its cycles.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Cycles {
    pub(crate) count: u32,
    pub(crate) length: Duration,
}

/// Measures one connection.
#[derive(Debug, Default)]
pub(crate) struct Meter {
    /// When something was heard, and the time of the program then, counted from the first of them. The oldest is just before the span.
    heard: VecDeque<(Duration, Duration)>,
    count: u32,
    slow_since: Option<Duration>,
    is_slow: bool,
}

impl Meter {
    /// Takes what the PLC said at `at`. `None`: its speed is not known.
    pub(crate) fn take(&mut self, at: Duration, cycles: Cycles) -> Option<Pace> {
        let done = cycles.count.wrapping_sub(self.count);
        self.count = cycles.count;
        let ran = self.heard.back().map(|(_, ran)| *ran);
        if cycles.length.is_zero() || done > u32::MAX / 2 {
            *self = Meter { count: cycles.count, ..Meter::default() };
        }
        let ran = ran.filter(|_| !self.heard.is_empty()).map_or(Duration::ZERO, |ran| ran.saturating_add(cycles.length.saturating_mul(done)));
        self.heard.push_back((at, ran));
        while self.heard.get(1).is_some_and(|(then, _)| at.saturating_sub(*then) >= SPAN) {
            self.heard.pop_front();
        }
        let (then, before) = *self.heard.front()?;
        let went = at.saturating_sub(then);
        if went < SPAN || cycles.length.is_zero() {
            return None;
        }
        let speed = ran.saturating_sub(before).as_secs_f64() / went.as_secs_f64();
        if speed >= SLOW {
            self.slow_since = None;
            self.is_slow &= speed < NOT_SLOW;
        } else {
            let since = *self.slow_since.get_or_insert(at);
            self.is_slow |= at.saturating_sub(since) >= SLOW_FOR;
        }
        Some(Pace { speed, is_slow: self.is_slow })
    }
}
