//! Whether a trial goes as fast as it was set to.
//!
//! # Semantics
//! - It is looked at over [`LOOKS_MS`] of real time at once, so that a single slow frame says nothing.
//! - It lags from under [`BEHIND`] of its speed, and until it is over [`BACK`] of it again: between the two what is said stays.
//! - A frame that comes after more than [`LONGEST_MS`] was held up by something else, as a window that was not shown, and does not count.

/// The real time looked at, in milliseconds.
const LOOKS_MS: f64 = 1500.0;
const LONGEST_MS: f64 = 1000.0;
const BEHIND: f64 = 0.9;
const BACK: f64 = 0.95;

/// What was asked of a trial since the last look, and what of it was dropped.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Lag {
    real_ms: f64,
    asked_ms: f64,
    dropped_ms: f64,
    /// How many times real time it goes, while it lags.
    goes: Option<f64>,
}

impl Lag {
    /// How many times real time it goes. `None`: as many as it was set to.
    pub(super) fn goes(&self) -> Option<f64> {
        self.goes
    }

    /// Takes a frame of `real_ms`, in which `asked_ms` of the circuit were to pass and `dropped_ms` of these did not.
    pub(super) fn take(&mut self, real_ms: f64, asked_ms: f64, dropped_ms: f64) {
        if real_ms > LONGEST_MS {
            *self = Lag { goes: self.goes, ..Lag::default() };
            return;
        }
        self.real_ms += real_ms;
        self.asked_ms += asked_ms;
        self.dropped_ms += dropped_ms;
        if self.real_ms < LOOKS_MS {
            return;
        }
        let passed = (self.asked_ms - self.dropped_ms).max(0.0);
        let enough = if self.goes.is_some() { BACK } else { BEHIND };
        *self = Lag { goes: (passed < enough * self.asked_ms).then_some(passed / self.real_ms), ..Lag::default() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is said after so many frames of 100 ms at ten times real time, each with this part of it done.
    fn after(lag: &mut Lag, frames: usize, part: f64) -> Option<f64> {
        (0..frames).for_each(|_| lag.take(100.0, 1_000.0, 1_000.0 * (1.0 - part)));
        lag.goes().map(|goes| (goes * 100.0).round() / 100.0)
    }

    #[test]
    fn it_is_said_after_a_while_and_stays_until_it_is_well_back() {
        let mut lag = Lag::default();
        assert_eq!(after(&mut lag, 14, 0.4), None, "not yet");
        assert_eq!(after(&mut lag, 1, 0.4), Some(4.0));
        assert_eq!(after(&mut lag, 14, 0.93), Some(4.0), "it stays between two looks");
        assert_eq!(after(&mut lag, 1, 0.93), Some(9.3), "nearly back is not back");
        assert_eq!(after(&mut lag, 15, 1.0), None);
        assert_eq!(after(&mut lag, 30, 0.93), None, "a little slower is not said");
    }

    #[test]
    fn one_slow_frame_and_a_window_that_was_not_shown_say_nothing() {
        let mut lag = Lag::default();
        assert_eq!(after(&mut lag, 7, 1.0), None);
        lag.take(100.0, 1_000.0, 900.0);
        assert_eq!(after(&mut lag, 7, 1.0), None);
        lag.take(60_000.0, 600_000.0, 599_500.0);
        assert_eq!(after(&mut lag, 15, 1.0), None);
    }
}
