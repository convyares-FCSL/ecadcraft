//! Copies of what is on a single-line page: of its symbols, busbars and lines, as a paste or a copied page makes them.
//!
//! A copied symbol stands for a new device, as a copied symbol of the schematic does: of the same kind, with the next free tag,
//! still to draw. Symbols copied together that stood for one device stand for one again. A copied line ends on the copies, and is
//! a feed with no cable: a cable runs once.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use ecad_canvas::doc::{Entity, Handle};
use ecad_model::{
    Aid, AidId, Device, DeviceId, ItemId, Op, PageId, Representation, RepresentationId, SingleLine, SingleLineEnd, SingleLineLine, SingleLineSymbol,
    Subject,
};

use super::{CopyFrom, Translation};
use crate::ProjectError;
use crate::convert::item_from;
use crate::project::HandleMap;

/// What is copied, and from where.
pub(super) struct Copied<'a> {
    pub doc: CopyFrom<'a>,
    pub map: &'a HandleMap,
    pub page: PageId,
    /// The copy of each source object.
    pub by_source: &'a HashMap<Handle, Handle>,
    pub after: &'a HashMap<Handle, &'a Arc<Entity>>,
}

/// What is said where a line lost its cable.
const NO_CABLE: &str = "A copied single-line feed has no cable: choose one in Properties.";

/// The copies of `of`'s whole single-line drawings, put into `t`. The objects they are made of.
pub(super) fn copy(
    doc: &ecad_model::Document, ids: &mut ecad_model::IdAllocator, tags: &mut ecad_electrical::devices::tags::TagHigh, page: PageId, of: &Copied<'_>,
    t: &mut Translation,
) -> Result<BTreeSet<Handle>, ProjectError> {
    let mut made: BTreeSet<Handle> = BTreeSet::new();
    let whole: Vec<(RepresentationId, &Representation, AidId, &SingleLine, ItemId, Handle)> = of
        .doc
        .representations_on(of.page)
        .into_iter()
        .filter_map(|(rid, r)| {
            let (Subject::Aid(a), [item]) = (r.subject, r.items.as_slice()) else { return None };
            let copy = *of.by_source.get(&of.map.item(*item)?)?;
            Some((*rid, r, a, of.doc.single_line(a)?, *item, copy))
        })
        .collect();
    let mut devices: BTreeMap<DeviceId, DeviceId> = BTreeMap::new();
    let mut aids: BTreeMap<AidId, AidId> = whole.iter().map(|w| (w.2, ids.fresh())).collect();
    // What lines end on goes first.
    let (lines, others): (Vec<_>, Vec<_>) = whole.into_iter().partition(|w| w.3.as_line().is_some());
    for (_, r, a, is, src_item, copy) in others.into_iter().chain(lines) {
        let e = of.after.get(&copy).ok_or(ProjectError::refused("copied entity missing"))?;
        let item = item_from(doc, page, e, of.doc.order(src_item))?;
        let what = match is {
            SingleLine::Busbar(b) => SingleLine::Busbar(b.clone()),
            SingleLine::Symbol(s) => {
                let device = match devices.get(&s.device) {
                    Some(d) => *d,
                    None => {
                        let from = of.doc.device(s.device).ok_or(ProjectError::refused("source component missing"))?;
                        let id: DeviceId = ids.fresh();
                        t.ops.push(Op::CreateDevice { id, device: device_like(doc, tags, from) });
                        devices.insert(s.device, id);
                        id
                    }
                };
                if let ecad_model::ItemKind::Symbol(s) = &item.kind
                    && !doc.definitions().contains_key(&s.definition)
                    && !t.ops.iter().any(|op| matches!(op, Op::EmbedDefinition { id, .. } if *id == s.definition))
                {
                    let definition = of.doc.definition(s.definition).cloned().ok_or(ProjectError::refused("source definition missing"))?;
                    t.ops.push(Op::EmbedDefinition { id: s.definition, definition });
                }
                SingleLine::Symbol(SingleLineSymbol { device })
            }
            SingleLine::Line(l) => {
                let copied = |end: &SingleLineEnd| {
                    let on = *aids.get(&end.on())?;
                    Some(match end {
                        SingleLineEnd::Symbol { point, .. } => SingleLineEnd::Symbol { symbol: on, point: point.clone() },
                        SingleLineEnd::Busbar { along, .. } => SingleLineEnd::Busbar { busbar: on, along: *along },
                    })
                };
                // A line copied without what it ends on is a plain line.
                let [Some(from), Some(to)] = l.ends.each_ref().map(copied) else {
                    aids.remove(&a);
                    continue;
                };
                if l.cable.is_some() && !t.notes.iter().any(|n| n == NO_CABLE) {
                    t.notes.push(NO_CABLE.to_string());
                }
                SingleLine::Line(SingleLineLine { ends: [from, to], cable: None, conductors: l.conductors })
            }
        };
        let Some(aid) = aids.get(&a).copied() else { continue };
        let (id, rep): (ItemId, RepresentationId) = (ids.fresh(), ids.fresh());
        t.ops.push(Op::CreateAid { id: aid, aid: Aid::SingleLine(what) });
        t.ops.push(Op::AddItem { id, item });
        t.ops.push(Op::LinkRepresentation {
            id: rep,
            rep: Representation { subject: Subject::Aid(aid), page, items: vec![id], locked: false, ..r.clone() },
        });
        t.new_items.push((id, copy));
        made.insert(copy);
    }
    Ok(made)
}

/// A new device of the kind of `from`, with the next free tag of its prefix, still to draw.
fn device_like(doc: &ecad_model::Document, tags: &mut ecad_electrical::devices::tags::TagHigh, from: &Device) -> Device {
    let mut device = Device { definition: None, ..from.clone() };
    ecad_electrical::devices::text_place::copy_symbol_keys(&mut device.properties, &[]);
    if device.tag.is_none() {
        return device;
    }
    match ecad_electrical::devices::merge::copy_tag(doc, tags, &device) {
        Some(g) => device.with_tag(Some(&g.text), g.state),
        None => device.with_tag(None, ecad_model::naming::tag::TagState::Automatic),
    }
}
