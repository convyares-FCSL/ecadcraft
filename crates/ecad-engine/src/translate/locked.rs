//! What an edit of the drawing would do to symbols locked in place, which stay where they are.

use std::collections::BTreeSet;

use ecad_canvas::doc::{Entity, Handle};
use ecad_model::{ConnectionPointId, ItemKind, Primitive, RepresentationId};

use super::Ctx;
use crate::convert::item_from;
use crate::project::Mapped;

/// The locked symbols an edit would move, and which of its shapes stay as they were.
#[derive(Default)]
pub(super) struct Stay {
    pub shapes: BTreeSet<Handle>,
    pub symbols: BTreeSet<RepresentationId>,
    /// Their connection points: a wire taken along keeps its end there.
    pub points: BTreeSet<ConnectionPointId>,
}

/// Whether `new` is somewhere else, or of another shape, than `old`; a text only said differently is not.
fn elsewhere(old: &ItemKind, new: &ItemKind) -> bool {
    match (old, new) {
        (ItemKind::Primitive(Primitive::Text { at: a, rotation: r, .. }), ItemKind::Primitive(Primitive::Text { at: b, rotation: s, .. })) => {
            a != b || r != s
        }
        _ => old != new,
    }
}

/// What stays of `changed`, the shapes the edit changed in place.
pub(super) fn stay<'a>(cx: &Ctx<'_>, changed: impl Iterator<Item = (Handle, &'a Entity)>) -> Stay {
    let doc = cx.ledger.document();
    let mut out = Stay::default();
    for (h, new) in changed {
        let locked = match cx.map.get(h) {
            Some(Mapped::Item(i)) => doc.representation_of_item(i).filter(|(_, r)| r.locked).and_then(|(id, _)| {
                let old = doc.items().get(&i)?;
                let new = item_from(doc, cx.page, new, old.order).ok()?;
                elsewhere(&old.kind, &new.kind).then_some(id)
            }),
            Some(Mapped::Marker(id, _)) => Some(id).filter(|id| doc.representations().get(id).is_some_and(|r| r.locked)),
            _ => None,
        };
        if let Some(id) = locked {
            out.shapes.insert(h);
            out.symbols.insert(id);
        }
    }
    if !out.symbols.is_empty() {
        let shown = super::connection_point_positions(doc, cx.page);
        out.points = shown.into_iter().filter(|(_, r, _)| out.symbols.contains(r)).map(|(t, _, _)| t).collect();
    }
    out
}
