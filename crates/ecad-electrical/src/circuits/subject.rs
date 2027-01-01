//! The wire or cable that is rated, and what its rating reads of it.

use ecad_model::objects::wire::{CableInputs, WireInputs};
use ecad_model::{CableId, Document, ObjectRef, WireId};

/// A panel wire or a field cable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RatedSubject {
    Wire(WireId),
    Cable(CableId),
}

impl RatedSubject {
    pub fn object(self) -> ObjectRef {
        match self {
            RatedSubject::Wire(c) => ObjectRef::Wire(c),
            RatedSubject::Cable(k) => ObjectRef::Cable(k),
        }
    }

    /// The wire or cable itself, as a [`Circuit`].
    pub fn circuit(self, doc: &Document) -> Option<&dyn Circuit> {
        match self {
            RatedSubject::Wire(c) => doc.wires().get(&c).map(|x| x as &dyn Circuit),
            RatedSubject::Cable(k) => doc.cables().get(&k).map(|x| x as &dyn Circuit),
        }
    }

    /// Its words in a row: the wire number (or `wire`), the cable tag.
    pub fn words(self, doc: &Document) -> String {
        self.fill(doc).as_text().unwrap_or_default().to_string()
    }

    /// What a screen sentence puts for it: the wire number or cable tag as written, else the word `wire`, which the
    /// catalog translates.
    pub fn fill(self, doc: &Document) -> crate::checks::Fill {
        use crate::checks::Fill;
        match self {
            RatedSubject::Wire(c) => ecad_model::connectivity::wiring::own_number(doc, c)
                .map(str::to_string)
                .or_else(|| {
                    let conn = doc.connectivity();
                    conn.net_of_conductor(c).and_then(|n| conn.net(n)).and_then(|n| ecad_model::connectivity::wiring::number_seen(doc, n))
                })
                .map_or(Fill::own(Fill::Word("wire")), Fill::own),
            RatedSubject::Cable(k) => Fill::own(crate::cables::cable_title(doc, k)),
        }
    }
}

/// The rating inputs of a wire or of a cable.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Inputs {
    Wire(WireInputs),
    Cable(CableInputs),
}

impl Inputs {
    /// The basis and the Iz typed by hand, which both have.
    pub(super) fn basis(&self) -> (Option<ecad_model::objects::wire::Basis>, Option<f64>) {
        match self {
            Inputs::Wire(w) => (w.basis, w.manual.map(|a| a.0)),
            Inputs::Cable(c) => (c.basis, c.manual.map(|a| a.0)),
        }
    }
}

/// What the rating check reads from a panel wire or a field cable: its typed
/// rating inputs and load, and the few words still kept as properties.
///
/// # Semantics
/// [`evaluate`](crate::circuits::circuit::evaluate), the volt drop and the protection side read a subject only through this trait, so
/// a wire and a cable are rated by the same code.
pub trait Circuit {
    /// Its own rating inputs; each overrides the project's.
    fn inputs(&self) -> Inputs;
    /// Its typed design current Ib, in A.
    fn load(&self) -> Option<f64>;
    /// Its length in metres.
    fn length(&self) -> Option<f64>;
    /// The device it names as its protection, over the trace's.
    fn protected_by(&self) -> Option<ecad_model::objects::wire::ProtectedBy>;
}

impl Circuit for ecad_model::objects::wire::Wire {
    fn inputs(&self) -> Inputs {
        Inputs::Wire(self.rating)
    }
    fn load(&self) -> Option<f64> {
        self.current_drawn.map(|a| a.0)
    }
    fn length(&self) -> Option<f64> {
        self.length.map(|l| l.0 as f64 / 1000.0)
    }
    fn protected_by(&self) -> Option<ecad_model::objects::wire::ProtectedBy> {
        self.protected_by
    }
}

impl Circuit for ecad_model::Cable {
    fn inputs(&self) -> Inputs {
        Inputs::Cable(self.rating)
    }
    fn load(&self) -> Option<f64> {
        self.current_drawn.map(|a| a.0)
    }
    fn length(&self) -> Option<f64> {
        self.length.map(|l| l.0 as f64 / 1000.0)
    }
    fn protected_by(&self) -> Option<ecad_model::objects::wire::ProtectedBy> {
        self.protected_by
    }
}
