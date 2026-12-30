//! What Add Reference makes next: two ends joined or one alone, which way one goes, what the end is for, and the first end
//! while its other one is chosen.
//!
//! The choice is a session default of the project, one end To elsewhere drawn with the project's arrow until it is changed: the tool reads it
//! at each step and the window's card changes it. The
//! first end is the running tool's. Showing another page ends a tool, so the window asks for it to be kept
//! ([`Choice::keep_first`]) and starts the tool again there; started any other way, it begins with none.
//! An agent's `addreference` names everything itself and never reads it.

use ecad_electrical::references::waiting::{self, EndOf, Waiting};
use ecad_model::objects::aid::ReferenceDirection;
use ecad_model::{CableId, Document, PageId, Pt, RepresentationId};

/// What the next reference is.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    /// One end alone; else two ends are joined.
    pub one: bool,
    /// Which way an end made alone goes.
    pub direction: ReferenceDirection,
    /// The symbol a wire's arrow is drawn with, by its word or key; `None`: the project's choice.
    pub symbol: Option<String>,
    /// What the end placed next is for (`TO PSU`); taken with it.
    pub description: String,
    /// The first end, while its other one is chosen.
    pub first: Option<First>,
    /// Something was selected when the tool started: Enter puts an end on it.
    pub selected: bool,
    /// The next start of the tool goes on with `first`.
    kept: bool,
}

/// The first of two ends.
#[derive(Debug, Clone, PartialEq)]
pub struct First {
    pub page: PageId,
    pub end: FirstEnd,
    /// The cable it is of; `None`: a wire.
    pub cable: Option<CableId>,
    pub direction: ReferenceDirection,
    /// The potential its wire carries.
    pub potential: Option<String>,
    /// The number, or else the potential, its wire carries, or its cable's tag.
    pub carries: Option<String>,
    pub description: String,
    /// Its place, as references give it.
    pub place: String,
}

/// Where the first end is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FirstEnd {
    /// Made with the other one, here.
    New(Pt),
    /// On its page already, waiting.
    Waits(RepresentationId),
}

impl Default for Choice {
    fn default() -> Self {
        Choice { one: true, direction: ReferenceDirection::To, symbol: None, description: String::new(), first: None, selected: false, kept: false }
    }
}

impl Choice {
    /// The word or key of the symbol an arrow placed now is drawn with. One chosen that is in the project no more leaves the project's choice.
    pub fn symbol_in(&self, doc: &Document) -> String {
        ecad_electrical::continuations::symbol_or_projects(doc, self.symbol.as_deref())
    }

    /// Keeps the first end over the next start of the tool. Whether there is one.
    pub fn keep_first(&mut self) -> bool {
        self.kept = self.first.is_some();
        self.kept
    }

    /// The tool is given up: its first end goes, unless it is kept for the next start.
    pub(crate) fn give_up(&mut self) {
        self.selected = false;
        if !self.kept {
            self.first = None;
        }
    }

    /// The first end the tool starts with.
    pub(crate) fn begin(&mut self) -> Option<First> {
        self.selected = false;
        if !std::mem::take(&mut self.kept) {
            self.first = None;
        }
        self.first.clone()
    }
}

impl First {
    /// The ends that wait and can be its other end: of a wire, any wire's; of a cable, the same cable's going the other way.
    pub fn others(&self, doc: &Document) -> Vec<Waiting> {
        let mut all = waiting::all(doc);
        all.retain(|w| match (w.of, self.cable) {
            (EndOf::Cable(c), Some(k)) => c == k && w.direction != Some(self.direction),
            (EndOf::Wire(_), None) => self.end != FirstEnd::Waits(w.reference),
            _ => false,
        });
        all
    }
}
