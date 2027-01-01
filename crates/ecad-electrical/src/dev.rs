//! Test counters, built only with the `test-counts` feature (the engine's tests turn it on through
//! their dev-dependencies; no release or app build has it).
//!
//! [`text_passes`] counts how often a page's derived texts were worked out on the calling thread:
//! the update-map tests run a command and check which pages it worked out again. Projection works
//! a page's texts out on the thread that runs the command, so the test thread sees every pass of
//! the commands it runs, and tests running at the same time (which may reuse page ids) never add
//! to each other's counts. Passes on other threads, such as the background checks, are not
//! projection and are not counted.
//!
//! [`boxes_compared`] counts how often a box was looked at beside another box or a line while a panel layout page was drawn
//! ([`crate::panel::labels::apart`]), or while the tags, references, wire labels and wires of any page were given their places, so
//! a test can tell a page whose work grows with what is on it from one that compares each with every other.
//!
//! [`counted`] counts the readings of [`Counted`], so a test can tell an edit or a page that reads only what it reaches from one
//! that goes through the project.
//!
//! [`worked_out`] counts how often what a device draws, or what a source gives, was worked out: an edit works out the
//! circuits it reaches, whatever the size of the project.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use ecad_model::PageId;

thread_local! {
    static TEXT_PASSES: RefCell<BTreeMap<PageId, u64>> = const { RefCell::new(BTreeMap::new()) };
    static BOXES: Cell<u64> = const { Cell::new(0) };
    static COUNTED: RefCell<BTreeMap<Counted, u64>> = const { RefCell::new(BTreeMap::new()) };
    static WORKED_OUT: Cell<u64> = const { Cell::new(0) };
}

/// What is counted each time it is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Counted {
    /// All that a page shows, for the frames of the PLC slots on it.
    PageForSlots,
    /// What is drawn on a page, for the way of a new wire.
    PageForRuns,
    /// A device, for the index of the connectors.
    DeviceForConnectors,
    /// How a cable is drawn.
    CableForm,
    /// A source of the load tree, a net, a device and a wire, in a pass through all of them for the power and the currents.
    Source,
    Net,
    Device,
    Wire,
    /// A point of a net, to follow what it leads to.
    Point,
    /// A net on the way back to a supply.
    Return,
    /// A device of an enclosure, for the temperature inside.
    Enclosed,
    /// A device or an enclosure whose Power and Heat rows are made.
    PowerRows,
    /// A device of the project, to find those of each enclosure.
    Housed,
    /// An enclosure whose panel rows are made.
    PanelRows,
    /// A wire, for the wire colours on the cover.
    CoverWire,
    /// A device on a panel layout: listed with the others of its enclosure, or its area worked out.
    Footprint,
}

/// One more reading of `what` on this thread.
pub(crate) fn count(what: Counted) {
    COUNTED.with(|c| *c.borrow_mut().entry(what).or_default() += 1);
}

/// How many times this thread has read `what`.
pub fn counted(what: Counted) -> u64 {
    COUNTED.with(|c| c.borrow().get(&what).copied().unwrap_or(0))
}

/// One more pass over `page`'s derived texts on this thread.
pub(crate) fn count_text_pass(page: PageId) {
    TEXT_PASSES.with(|c| *c.borrow_mut().entry(page).or_default() += 1);
}

/// How many times this thread has worked out `page`'s derived texts.
pub fn text_passes(page: PageId) -> u64 {
    TEXT_PASSES.with(|c| c.borrow().get(&page).copied().unwrap_or(0))
}

/// One more box looked at beside another box or a line on this thread.
pub(crate) fn count_box() {
    BOXES.with(|c| c.set(c.get() + 1));
}

/// How many times this thread has looked at a box beside another box or a line.
pub fn boxes_compared() -> u64 {
    BOXES.with(Cell::get)
}

/// One more device whose current drawn, or source whose sums, are worked out on this thread.
pub(crate) fn count_worked_out() {
    WORKED_OUT.with(|c| c.set(c.get() + 1));
}

/// How many times this thread has worked out what a device draws or a source gives.
pub fn worked_out() -> u64 {
    WORKED_OUT.with(Cell::get)
}
