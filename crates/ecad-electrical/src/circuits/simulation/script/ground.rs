//! Where tests are run: a circuit with the names of its things.
//!
//! # Semantics
//! - A drawing is read again when a test has another supply come in, and otherwise once.

use ecad_model::Document;
use ecad_model::connectivity::supply::Supply;

use super::super::model::{Circuit, Names};
use super::super::names::Named;
use super::super::read::{Assumed, Read, read_with};

/// A circuit that tests are run on.
pub trait Ground {
    /// The circuit with this supply coming in. `None`: as the drawing says.
    fn with(&mut self, supply: Option<Supply>) -> (&Circuit, &dyn Names);
}

/// A circuit that is what it is, whatever supply is to come in.
pub struct Fixed<'c> {
    pub circuit: &'c Circuit,
    pub names: &'c dyn Names,
}

impl Ground for Fixed<'_> {
    fn with(&mut self, _: Option<Supply>) -> (&Circuit, &dyn Names) {
        (self.circuit, self.names)
    }
}

/// A drawing, read once for each supply that is assumed one after the other.
pub struct Drawing<'d> {
    doc: &'d Document,
    supply: Option<Supply>,
    read: Read,
    names: Named,
}

impl<'d> Drawing<'d> {
    /// `doc` with this supply coming in.
    pub fn new(doc: &'d Document, supply: Option<Supply>) -> Drawing<'d> {
        let read = read_with(doc, &Assumed { incoming: supply });
        Drawing { names: Named::of(doc, &read), doc, supply, read }
    }

    /// The drawing as it was read last.
    pub fn read(&self) -> &Read {
        &self.read
    }

    pub fn names(&self) -> &Named {
        &self.names
    }

    /// Reads it with `supply`, if it was not.
    pub fn assume(&mut self, supply: Option<Supply>) {
        if supply != self.supply {
            *self = Drawing::new(self.doc, supply);
        }
    }
}

impl Ground for Drawing<'_> {
    fn with(&mut self, supply: Option<Supply>) -> (&Circuit, &dyn Names) {
        self.assume(supply);
        (&self.read.circuit, &self.names)
    }
}
