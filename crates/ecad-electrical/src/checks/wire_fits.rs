//! A wire of a size that a terminal it lands on, or the ferrule for it, does not take.
//!
//! # Semantics
//! - The size is the wire's as it is drawn: its own, else that of its potential, else of the one that feeds it.
//! - The terminal's sizes are those of its part ([`crate::terminal_strips::parts`]): its own, else its type's on the strip, else
//!   the project's. The ferrule's are those of the ferrule its wire type gives that size.
//! - A size in mm² is held against a range in mm² and one in AWG against a range in AWG
//!   ([`ecad_model::objects::wire_range::WireRange::takes`]). With no such range, no size or no part there is no row.
//! - A cable's core has the size its cable gives it, or its own ([`crate::styles::cable::core_size`]); it has no ferrule of a wire type.
//! - A busbar's run is not looked at.
//!
//! This module reads the document; it changes nothing.

use super::places::{NetNames, conductor_place, conductor_sentence};
use super::*;
use crate::styles::wire::WireDraws;
use crate::terminal_strips::parts::{Slot, resolved};
use ecad_model::objects::wire_range::WireRange;
use ecad_model::{Device, StyleRef};

/// The rows of wire `w`: one for each end on a terminal that does not take it, and one for its ferrule.
pub(crate) fn rows(doc: &Document, draws: &WireDraws, names: &NetNames, w: WireId) -> Vec<Check> {
    let Some(wire) = doc.wires().get(&w).filter(|x| x.busbar.is_none()) else { return Vec::new() };
    let is_core = ecad_model::connectivity::wiring::is_core(doc, w);
    let draw = draws.draw(doc, w);
    let of_cable = || crate::styles::cable::size_of_core_on(doc, w);
    let Some(size) = draw.cross_section.map(|(s, _)| s).or_else(of_cable) else { return Vec::new() };
    let refused = |r: &WireRange| r.takes(size) == Some(false);
    let row = |said: Sentence, end| {
        let (page, at) = conductor_place(doc, w, end);
        let said = said.with("wire", Fill::own(conductor_sentence(doc, names, w))).with("size", size.shown());
        Check { kind: Kind::WireSizeNotTaken, page, at, object: Object::Wire(w), said, fix: None }
    };
    let mut out = Vec::new();
    for (t, end) in wire.ends.into_iter().zip(End::BOTH) {
        if let Some(r) = terminal_takes(doc, t).filter(refused) {
            let said = Sentence::new("{wire} is {size}; terminal {terminal} takes {range}");
            out.push(row(said.with("terminal", Fill::own(wires::words::point_words(doc, t))).with("range", r.to_string()), Some(end)));
        }
    }
    let line = draw.wire_type.filter(|_| !is_core).and_then(|id| crate::styles::wire::size_line(doc, &id, size));
    if let Some(r) = line.and_then(|l| l.ferrule?.wire_sizes).filter(refused) {
        out.push(row(Sentence::new("{wire} is {size}; its ferrule takes {range}").with("range", r.to_string()), None));
    }
    out
}

/// The sizes the terminal at connection point `t` takes; `None` when it is no strip's terminal, or its part does not say.
fn terminal_takes(doc: &Document, t: ConnectionPointId) -> Option<WireRange> {
    let point = doc.connection_points().get(&t)?;
    let strip = point.device()?;
    crate::terminal_strips::strip_of(doc, strip)?;
    resolved(doc, strip, &Slot::Terminal(point.label.as_ref()?.as_str())).wire_sizes
}

/// Whether the parts of the terminals of a strip differ between `before` and `after`, two states of one device.
pub(super) fn terminals_differ(before: &Device, after: &Device) -> bool {
    let (Some(b), Some(a)) = (before.device_type.as_strip(), after.device_type.as_strip()) else { return false };
    before.main != after.main
        || b.terminal_parts != a.terminal_parts
        || !b.blocks().map(|(_, b)| (&b.label, b.terminal_type, &b.part)).eq(a.blocks().map(|(_, b)| (&b.label, b.terminal_type, &b.part)))
}

/// The wires on every terminal strip.
pub(super) fn on_strips(doc: &Document) -> impl Iterator<Item = WireId> + '_ {
    let strips = doc.devices().iter().filter(|(_, d)| d.device_type.as_strip().is_some());
    strips.flat_map(|(c, _)| super::between_enclosures::wires_at(doc, *c))
}

/// The cores of the cables of cable type `id`.
pub(super) fn of_cable_type(doc: &Document, id: &StyleRef) -> Vec<WireId> {
    let cables = crate::styles::cable::users(doc, id);
    cables.iter().filter_map(|k| doc.cables().get(k)).flat_map(|c| c.cores.iter().filter_map(|m| m.wire())).collect()
}

/// The wires of wire type `id`.
pub(super) fn of_type(doc: &Document, id: &StyleRef) -> Vec<WireId> {
    let draws = WireDraws::new(doc);
    doc.wires().keys().copied().filter(|w| draws.wire_type(doc, *w).0.as_ref() == Some(id)).collect()
}
