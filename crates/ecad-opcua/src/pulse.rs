//! Whether the program runs, by a variable that it keeps changing.
//!
//! # Semantics
//! What is known of it outlives a connection: a program that stands still is found so at once when it is connected to again, and does not seem to run for
//! a moment each time.

use std::time::{Duration, Instant};

use crate::names::Node;

/// How long the variable has to stand still until the program is taken as stopped.
pub const STANDS_STILL: Duration = Duration::from_secs(3);

#[derive(Default)]
pub(crate) struct Pulse {
    /// The variable, once the names were read.
    pub(crate) node: Option<Node>,
    /// The value it had last, as bytes, and since when.
    last: Option<(Vec<u8>, Instant)>,
}

impl Pulse {
    /// Takes the value the variable has at `now`. Whether the program runs.
    pub(crate) fn beats(&mut self, value: Vec<u8>, now: Instant) -> bool {
        match &self.last {
            Some((was, since)) if *was == value => now.saturating_duration_since(*since) < STANDS_STILL,
            _ => {
                self.last = Some((value, now));
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_variable_that_stands_still_is_a_program_that_does_not_run() {
        let (mut pulse, begun) = (Pulse::default(), Instant::now());
        let at = |s: u64| begun + Duration::from_secs(s);
        let mut run = Vec::new();
        for (second, value) in [(0, 1), (1, 2), (2, 2), (3, 2), (4, 2), (9, 2), (10, 3), (12, 3), (13, 3)] {
            run.push(pulse.beats(vec![value], at(second)));
        }
        assert_eq!(run, [true, true, true, true, false, false, true, true, false]);
    }
}
