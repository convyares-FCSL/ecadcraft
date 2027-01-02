//! Relays, contactors and timers: a coil, and the contacts it moves.
//!
//! # Semantics
//! - The contacts move when the voltage has asked for it without a pause for the time of the figures. A coil that latches or changes
//!   over at each pulse needs its voltage that long, and then keeps its contacts where they are.
//! - The time of a timer begins when its contacts that move at once have moved.
//! - **It chatters** when it moves often in a second by itself. Its first move after something was switched is that of whoever switched it, and is
//!   not counted ([`CoilPart::led`]), so that a button pressed many times makes no relay chatter.
//! - Contacts that are welded stay once they have moved, the delayed ones of a timer too.
//! - A **release** has no contacts. It trips the breaker it is in, when its voltage has come or gone for as long as a coil takes to move.

use std::collections::{BTreeSet, VecDeque};

use super::super::model::{Coil, Figures, Latching, Point, Release, Releases, Timer};
use super::super::solve::Solution;
use super::felt::{Felt, Over, Taker};
use super::{Fault, Timing};
use ecad_model::objects::behaviour::TimerFunction;

/// A coil chatters when it moves more often than this in [`CHATTER_MS`].
const CHATTER_MOVES: usize = 10;
const CHATTER_MS: u64 = 1_000;

#[derive(Debug, Clone)]
pub(super) struct CoilPart {
    /// The only coil, or the one that sets.
    made: Taker,
    works: Works,
    /// Its contacts have moved.
    pub(super) pulled: bool,
    /// How long its voltage has asked for the other position, without a pause.
    asked_ms: u32,
    pub(super) fault: Option<Fault>,
    pub(super) broken: Option<Over>,
    /// When it moved by itself, in the last second.
    moved_at: VecDeque<u64>,
    /// Something was switched and it has not moved since.
    is_led: bool,
}

/// How the coil moves the contacts.
#[derive(Debug, Clone, Copy)]
enum Works {
    /// They move while it is pulled in.
    Holds,
    Latches {
        reset: Taker,
    },
    /// They change over each time it pulls in.
    Pulses {
        pulled_in: bool,
    },
    Times(TimerPart),
}

#[derive(Debug, Clone, Copy)]
struct TimerPart {
    function: TimerFunction,
    time_ms: Option<u32>,
    /// Since the coil last came on or went off.
    ran_ms: u32,
    /// Its delayed contacts have moved.
    moved: bool,
}

/// A coil that trips the breaker it is in.
#[derive(Debug, Clone)]
pub(super) struct ReleasePart {
    pub(super) made: Taker,
    trips: Releases,
    /// How long its voltage has been so that it trips, without a pause.
    asked_ms: u32,
    /// It has its voltage.
    pub(super) is_on: bool,
    pub(super) is_due: bool,
    pub(super) broken: Option<Over>,
}

impl ReleasePart {
    pub(super) fn new(made: Release, marked: &BTreeSet<[Point; 2]>) -> ReleasePart {
        let coil = Taker::new(made.coil.ends, made.coil.rated, marked);
        ReleasePart { made: coil, trips: made.trips, asked_ms: 0, is_on: false, is_due: false, broken: None }
    }

    /// Lets the time pass. Whether it trips its breaker now and did not before.
    pub(super) fn pass(&mut self, now: &Solution, figures: &Figures, ms: u32) -> bool {
        let part = if self.is_on { figures.let_go } else { figures.pull_in };
        self.is_on = self.broken.is_none() && self.made.feeds(now, part);
        let (asks, needs) = match self.trips {
            Releases::WithVoltage => (self.is_on, figures.pull_in_ms),
            Releases::WithoutVoltage => (!self.is_on, figures.let_go_ms),
        };
        self.asked_ms = if asks { self.asked_ms.saturating_add(ms) } else { 0 };
        let was = self.is_due;
        self.is_due = asks && self.asked_ms >= needs;
        self.is_due != was
    }
}

impl CoilPart {
    fn new(made: Coil, works: Works, marked: &BTreeSet<[Point; 2]>) -> CoilPart {
        let made = Taker::new(made.ends, made.rated, marked);
        CoilPart { made, works, pulled: false, asked_ms: 0, fault: None, broken: None, moved_at: VecDeque::new(), is_led: false }
    }

    pub(super) fn holds(made: Coil, marked: &BTreeSet<[Point; 2]>) -> CoilPart {
        CoilPart::new(made, Works::Holds, marked)
    }

    pub(super) fn pulses(made: Coil, marked: &BTreeSet<[Point; 2]>) -> CoilPart {
        CoilPart::new(made, Works::Pulses { pulled_in: false }, marked)
    }

    pub(super) fn latches(made: Latching, marked: &BTreeSet<[Point; 2]>) -> CoilPart {
        CoilPart::new(made.set, Works::Latches { reset: Taker::new(made.reset.ends, made.reset.rated, marked) }, marked)
    }

    pub(super) fn times(made: Timer, marked: &BTreeSet<[Point; 2]>) -> CoilPart {
        let timer = TimerPart { function: made.function, time_ms: made.time_ms, ran_ms: 0, moved: false };
        CoilPart::new(made.coil, Works::Times(timer), marked)
    }

    /// Whether its contacts stay moved with no voltage at any coil.
    pub(super) fn is_latched(&self) -> bool {
        self.pulled && matches!(self.works, Works::Latches { .. })
    }

    /// The volts of each of its coils, and what that is made for.
    pub(super) fn voltages(&self, now: &Solution) -> Vec<Felt> {
        let reset = match self.works {
            Works::Latches { reset } => Some(reset),
            Works::Holds | Works::Pulses { .. } | Works::Times(_) => None,
        };
        [Some(self.made), reset].into_iter().flatten().map(|c| c.felt(now)).collect()
    }

    /// Whether its delayed contacts have moved. Only a timer has any.
    pub(super) fn is_timed(&self) -> bool {
        matches!(self.works, Works::Times(t) if t.moved)
    }

    pub(super) fn timing(&self, figures: &Figures) -> Option<Timing> {
        let Works::Times(timer) = self.works else { return None };
        timer.timing(self.pulled, figures)
    }

    /// Something was switched, by a person or a test: its next move follows from that.
    pub(super) fn led(&mut self) {
        self.is_led = true;
    }

    /// Whether the two coils of a latching relay work against each other.
    pub(super) fn has_both(&self, now: &Solution, figures: &Figures) -> bool {
        let Works::Latches { reset } = self.works else { return false };
        self.broken.is_none() && [self.made, reset].iter().all(|coil| coil.feeds(now, figures.pull_in))
    }

    pub(super) fn chatters(&self) -> bool {
        self.moved_at.len() > CHATTER_MOVES
    }

    /// Lets the time pass. Whether a contact moved.
    pub(super) fn pass(&mut self, now: &Solution, figures: &Figures, ms: u32, at_ms: u64) -> bool {
        while self.moved_at.front().is_some_and(|t| t + CHATTER_MS <= at_ms) {
            self.moved_at.pop_front();
        }
        let was = self.pulled;
        self.move_contacts(now, figures, ms);
        let mut moved = was != self.pulled;
        if moved && !std::mem::take(&mut self.is_led) {
            self.moved_at.push_back(at_ms);
        }
        if let Works::Times(timer) = &mut self.works {
            moved |= timer.pass(moved, self.pulled, self.fault, figures, ms);
        }
        moved
    }

    fn move_contacts(&mut self, now: &Solution, figures: &Figures, ms: u32) {
        let has = |coil: &Taker, part: f64| self.broken.is_none() && coil.feeds(now, part);
        // Where the coil is, where its voltage wants it, and the time that takes.
        let holds = |is: bool| {
            let (part, needs) = if is { (figures.let_go, figures.let_go_ms) } else { (figures.pull_in, figures.pull_in_ms) };
            (is, has(&self.made, part), needs)
        };
        let (is, wants, needs) = match self.works {
            Works::Holds | Works::Times(_) => holds(self.pulled),
            Works::Pulses { pulled_in } => holds(pulled_in),
            Works::Latches { reset } => {
                let to = !has(&reset, figures.pull_in) && (self.pulled || has(&self.made, figures.pull_in));
                (self.pulled, to, figures.pull_in_ms)
            }
        };
        if is == wants {
            self.asked_ms = 0;
            return;
        }
        self.asked_ms = self.asked_ms.saturating_add(ms);
        if self.asked_ms < needs {
            return;
        }
        self.asked_ms = 0;
        let to = match &mut self.works {
            Works::Holds | Works::Times(_) | Works::Latches { .. } => wants,
            Works::Pulses { pulled_in } => {
                *pulled_in = wants;
                self.pulled != wants
            }
        };
        self.pulled = match self.fault {
            Some(Fault::CoilStuck) => self.pulled,
            Some(Fault::Welded) => self.pulled || to,
            Some(Fault::Jammed | Fault::BurntOut | Fault::Under | Fault::Over) | None => to,
        };
    }
}

impl TimerPart {
    /// At least 1, so that there is always something to count to.
    fn time(&self, figures: &Figures) -> u32 {
        self.time_ms.unwrap_or(figures.timer_ms).max(1)
    }

    /// Whether its delayed contacts moved. `turned`: its coil came `on` or went off just now.
    fn pass(&mut self, turned: bool, on: bool, fault: Option<Fault>, figures: &Figures, ms: u32) -> bool {
        self.ran_ms = if turned { 0 } else { self.ran_ms.saturating_add(ms) };
        let (time, was) = (self.time(figures), self.moved);
        let to = match self.function {
            TimerFunction::OnDelay => on && self.ran_ms >= time,
            TimerFunction::OffDelay => on || (was && self.ran_ms < time),
            TimerFunction::Pulse => on && self.ran_ms < time,
            TimerFunction::Flashing => on && self.ran_ms % time < time.div_ceil(2),
        };
        self.moved = match fault {
            Some(Fault::CoilStuck) => was,
            Some(Fault::Welded) => was || to,
            Some(Fault::Jammed | Fault::BurntOut | Fault::Under | Fault::Over) | None => to,
        };
        self.moved != was
    }

    fn timing(&self, on: bool, figures: &Figures) -> Option<Timing> {
        let of_ms = self.time(figures);
        let runs = match self.function {
            TimerFunction::OnDelay | TimerFunction::Pulse => on && self.ran_ms < of_ms,
            TimerFunction::OffDelay => !on && self.moved && self.ran_ms < of_ms,
            TimerFunction::Flashing => on,
        };
        runs.then_some(Timing { ran_ms: self.ran_ms % of_ms, of_ms })
    }
}
