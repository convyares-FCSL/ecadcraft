//! How many steps reading a drawing took: what a test counts, to see that it grows no faster than the drawing.
//!
//! # Semantics
//! - A step is one thing looked at in a loop whose length goes with the drawing: a lead that is followed, a net that a pole is asked of. They are
//!   counted by what they are for ([`Step`]), so that a small one that grows too fast does not hide behind a large one.
//! - The count is that of the thread, and only grows. It changes nothing that is read.

use std::cell::Cell;

use ecad_model::Word;

ecad_model::word_enum! {
    /// What a step of the reading is for.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Step {
        /// Following what opens from net to net.
        Leads,
        /// Telling the lines that something leads to from those that are a supply.
        Lines,
        /// Finding the nets of a potential that no other leads to.
        Heads,
        /// Finding which side of a pole is fed.
        Sides,
        /// Finding where a mains comes in ahead of its switch.
        Front,
        /// Joining what is fed by a name.
        Names,
        /// Looking a potential up.
        Table,
        /// Finding the lines that meet earth.
        Earth,
        /// Finding what is dead behind a device that nothing is known of.
        Behind,
        /// Finding what a name leads past.
        Past,
        /// Finding what lies between two lines of one phase.
        Phases,
        /// Finding the number that each wire shows.
        Numbers,
    }
}

thread_local! {
    static TAKEN: [Cell<u64>; Step::ALL.len()] = const { [const { Cell::new(0) }; Step::ALL.len()] };
}

pub(crate) fn count(step: Step, steps: usize) {
    TAKEN.with(|taken| {
        if let Some(own) = taken.get(step as usize) {
            own.set(own.get().saturating_add(steps as u64));
        }
    });
}

/// The steps that this thread has taken.
pub fn taken() -> Vec<(Step, u64)> {
    TAKEN.with(|taken| Step::ALL.iter().map(|step| (*step, taken.get(*step as usize).map_or(0, Cell::get))).collect())
}
