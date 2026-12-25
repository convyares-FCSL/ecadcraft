//! **Custom**: the values typed for one cable, one wire or the gland at one cable end, instead of a type from the list.
//!
//! # Semantics
//! - The values are a style record of the project like any type's, so whatever reads a type reads them too. The record
//!   says it is [`RecordKind::Custom`]: it has no name, is on no list, is never chosen by a rule and is no potential's
//!   default.
//! - It belongs to the one object that uses it. A copied object names the same record until either is edited: the edit
//!   gives it a record of its own first ([`crate::styles::commands::custom`]).
//! - It goes when nothing uses it ([`follow`], a pass of every edit and merge).
//! - What is blank gives no result where it would be used, and no check says so.

use ecad_model::objects::styles::{RecordKind, StyleBody, StyleRecord};
use ecad_model::registry::styles::{Catalogue, is_custom};
use ecad_model::{CableId, Document, IdAllocator, ObjectRef, Op, StyleCatalogue, StyleLayer, StyleRef, WireId};

use crate::cables::Side;

/// The word that picks it where a type's name is typed (any case).
pub const WORD: &str = "custom";

/// Whether `text` picks **Custom**.
pub fn is_word(text: &str) -> bool {
    text.trim().eq_ignore_ascii_case(WORD)
}

/// The catalogues whose lists offer **Custom**.
static CATALOGUES: [&Catalogue; 3] = [&super::cable::CATALOGUE, &super::wire::CATALOGUE, &super::gland::CATALOGUE];

/// Whether the lists of `cat` offer **Custom**.
pub fn offered(cat: &Catalogue) -> bool {
    CATALOGUES.iter().any(|c| c.catalogue == cat.catalogue)
}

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

/// The op making a custom record holding `body`, pushed on `ops`; its reference.
pub(crate) fn make(ids: &mut IdAllocator, body: StyleBody, ops: &mut Vec<Op>) -> StyleRef {
    let id = StyleRef::Own(ids.fresh::<u128>());
    let catalogue = body.catalogue();
    ops.push(Op::SetStyle { layer: StyleLayer::Project, catalogue, id: id.clone(), before: None, after: Some(StyleRecord::custom(body)) });
    id
}

/// How many cables, wires or cable ends use `id` of `cat`.
pub(crate) fn uses(doc: &Document, cat: &Catalogue, id: &StyleRef) -> usize {
    let users = super::explicit_users(doc, cat, id);
    if cat.catalogue != StyleCatalogue::Gland {
        return users.len();
    }
    // The index names a cable once, whichever of its ends has it.
    let ends = |o: &ObjectRef| match o {
        ObjectRef::Cable(k) => Side::BOTH.into_iter().filter(|s| On::Gland(*k, *s).type_of(doc).as_ref() == Some(id)).count(),
        _ => 0,
    };
    users.iter().map(|(_, o)| ends(o)).sum()
}

/// The ops deleting the custom records nothing uses any more, on the document after an edit's ops.
pub fn follow(doc: &Document) -> Vec<Op> {
    let mut out = Vec::new();
    for cat in CATALOGUES {
        let Some(records) = ecad_model::objects::styles::layer_of(doc, StyleLayer::Project).and_then(|l| l.get(&cat.catalogue)) else { continue };
        for (id, r) in records.iter().filter(|(_, r)| r.kind == RecordKind::Custom) {
            if super::explicit_users(doc, cat, id).is_empty() {
                out.push(Op::SetStyle { layer: StyleLayer::Project, catalogue: cat.catalogue, id: id.clone(), before: Some(r.clone()), after: None });
            }
        }
    }
    out
}
