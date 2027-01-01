//! What can have **Custom**, the values typed for it alone ([`super::custom`]): a cable, a wire or a cable's end, the type it names and
//! whether that is values of its own.

use ecad_model::registry::styles::{Catalogue, is_custom};
use ecad_model::{CableId, Document, StyleCatalogue, StyleLayer, StyleRef, WireId};

use crate::cables::Side;

/// What takes a type from a list that offers **Custom**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum On {
    /// A cable's cable type.
    Cable(CableId),
    /// The gland type at a cable's end.
    Gland(CableId, Side),
    /// A wire's wire type.
    Wire(WireId),
}

impl On {
    /// The catalogue its type is of.
    pub fn catalogue(self) -> &'static Catalogue {
        match self {
            On::Cable(_) => &super::cable::CATALOGUE,
            On::Gland(..) => &super::gland::CATALOGUE,
            On::Wire(_) => &super::wire::CATALOGUE,
        }
    }

    /// The type it names itself.
    pub fn type_of(self, doc: &Document) -> Option<StyleRef> {
        match self {
            On::Cable(k) => doc.cables().get(&k)?.cable_type.clone(),
            On::Gland(k, side) => side.plan(&doc.cables().get(&k)?.ends).gland.picked().cloned(),
            On::Wire(w) => doc.wires().get(&w)?.wire_type.clone(),
        }
    }

    /// The values typed for it, when it has its own.
    pub fn values(self, doc: &Document) -> Option<StyleRef> {
        self.type_of(doc).filter(|id| is_custom(doc, self.catalogue(), id))
    }
}

/// Whether cable `k` has values of its own (**Custom**) and its shield is typed neither there nor on the cable.
pub(crate) fn shield_unsaid(doc: &Document, k: CableId) -> bool {
    let Some(id) = On::Cable(k).values(doc) else { return false };
    let record = ecad_model::objects::styles::record(doc, StyleLayer::Project, StyleCatalogue::Cable, &id);
    doc.cables().get(&k).is_some_and(|c| c.shield.is_none())
        && record.is_some_and(|r| ecad_model::registry::styles::record_text(r, super::cable::TYPE_SHIELD).is_none())
}
