//! Where tests are run: a circuit with the names of its things.
//!
//! # Semantics
//! - A drawing is read again when a test has another supply come in or other kinds given, and otherwise once.

use ecad_model::Document;
use ecad_model::connectivity::supply::Supply;

use super::super::model::{Circuit, Names};
use super::super::names::Named;
use super::super::read::{Assumed, Read, read_given, wrong_kinds};
use super::super::setup::kinds::{GivenKind, held_kinds};
use super::Wrong;

/// A circuit that tests are run on.
pub trait Ground {
    /// The circuit with this supply coming in, and devices of these kinds. `None`: as the drawing says.
    fn with(&mut self, supply: Option<Supply>, kinds: &[GivenKind]) -> (&Circuit, &dyn Names);

    /// All that does not fit the drawing in `kinds`, each with the place of its kind among them.
    fn wrong_kinds(&self, kinds: &[GivenKind]) -> Vec<(usize, Wrong)>;

    /// `kinds` with the id and the name each device has now. What is not found stays as it is.
    fn held_kinds(&self, kinds: &[GivenKind]) -> Vec<GivenKind>;
}

/// A circuit that is what it is, whatever supply is to come in. There is no drawing to give kinds for.
pub struct Fixed<'c> {
    pub circuit: &'c Circuit,
    pub names: &'c dyn Names,
}

impl Ground for Fixed<'_> {
    fn with(&mut self, _: Option<Supply>, _: &[GivenKind]) -> (&Circuit, &dyn Names) {
        (self.circuit, self.names)
    }

    fn wrong_kinds(&self, kinds: &[GivenKind]) -> Vec<(usize, Wrong)> {
        kinds.iter().enumerate().map(|(i, kind)| (i, Wrong::Name(kind.of.name().to_string()))).collect()
    }

    fn held_kinds(&self, kinds: &[GivenKind]) -> Vec<GivenKind> {
        kinds.to_vec()
    }
}

/// A drawing, read once for each supply that is assumed and the kinds that are given, one after the other.
pub struct Drawing<'d> {
    doc: &'d Document,
    supply: Option<Supply>,
    kinds: Vec<GivenKind>,
    read: Read,
    names: Named,
}

impl<'d> Drawing<'d> {
    /// `doc` with this supply coming in.
    pub fn new(doc: &'d Document, supply: Option<Supply>) -> Drawing<'d> {
        Drawing::given(doc, supply, &[])
    }

    /// `doc` with this supply coming in, and devices of these kinds.
    pub fn given(doc: &'d Document, supply: Option<Supply>, kinds: &[GivenKind]) -> Drawing<'d> {
        let read = read_given(doc, &Assumed { incoming: supply }, kinds);
        Drawing { names: Named::of(doc, &read), doc, supply, kinds: kinds.to_vec(), read }
    }

    /// The drawing as it was read last.
    pub fn read(&self) -> &Read {
        &self.read
    }

    pub fn names(&self) -> &Named {
        &self.names
    }

    /// Reads it with `supply` and `kinds`, if it was not.
    pub fn assume(&mut self, supply: Option<Supply>, kinds: &[GivenKind]) {
        if supply != self.supply || kinds != self.kinds {
            *self = Drawing::given(self.doc, supply, kinds);
        }
    }
}

impl Ground for Drawing<'_> {
    fn with(&mut self, supply: Option<Supply>, kinds: &[GivenKind]) -> (&Circuit, &dyn Names) {
        self.assume(supply, kinds);
        (&self.read.circuit, &self.names)
    }

    fn wrong_kinds(&self, kinds: &[GivenKind]) -> Vec<(usize, Wrong)> {
        wrong_kinds(self.doc, kinds)
    }

    fn held_kinds(&self, kinds: &[GivenKind]) -> Vec<GivenKind> {
        held_kinds(self.doc, kinds)
    }
}
