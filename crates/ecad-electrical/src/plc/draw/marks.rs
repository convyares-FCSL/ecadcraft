//! What a slot draws inside its frame for each channel: its mark or its relay contact in the middle of its terminals, and the
//! names of its points.
//!
//! # Semantics
//! - A channel's mark is its cell's ([`crate::symbols::cells::mark`]), moved to the middle of the channel's terminals.
//! - A relay output is a make contact. With a common of its own the contact lies between the two terminals, and the
//!   channel's address goes past it. Where outputs share a common, each output's contact stands under it on one line that
//!   goes to the common. With no common on the line, the contact stands alone. Every line of a contact
//!   goes right to the slot's edge at its terminal.

use std::collections::BTreeMap;

use ecad_model::{Document, PageId, Primitive, Pt, RepresentationId};

use super::{Channel, ONE_LINE, Run};
use crate::references::devices::table::{HAlign, Shape, VAlign};
use crate::symbols::cells::{CELL_TOP, HEADER_BAND, ROLE_DEPTH, ROLE_H};
use ecad_model::Word;
use ecad_model::look::TextKind;

/// A contact between two terminals: the line it lies on, and how far under it the address goes, mm.
const LYING: f64 = 15.0;
const ADDRESS_UNDER: f64 = 2.5;
/// Half the gap of a contact between two terminals, and its moving part (along and aside), mm.
const HALF_GAP: f64 = 5.0;
const BLADE: (f64, f64) = (8.5, 3.5);
/// A contact under its terminal: its hinge, its far stub and the line it stands on, mm under the edge.
const STANDING: [f64; 3] = [14.0, 17.5, 19.0];
/// How far aside its moving part stands, mm.
const STANDING_ASIDE: f64 = 2.0;
/// How far short of the line the contacts share a dividing line ends, mm.
const DIVIDER_SHORT: f64 = 2.5;

/// Where a channel's texts go against its cell's anchors: `right` to the middle of its terminals, `deeper` clear of its contact, mm.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Shift {
    pub right: f64,
    pub deeper: f64,
}

/// The texts of `page` that do not stand at their cell's own anchors.
pub(crate) fn shifts(doc: &Document, page: PageId) -> BTreeMap<RepresentationId, Shift> {
    let mut out = BTreeMap::new();
    let grouped = |r: &ecad_model::Representation| matches!(r.subject, ecad_model::Subject::Device(c) if has_groups(doc, c));
    if !doc.representations_on(page).any(|(_, r)| grouped(r)) {
        return out;
    }
    for run in super::runs(doc, page, |c| has_groups(doc, c)) {
        for c in &run.channels {
            // Past its contact: the lines from the terminals are kept clear.
            let past = match relay(doc, &run, c) {
                Relay::No => None,
                Relay::OwnCommon => Some(LYING),
                Relay::Shared(_) | Relay::Alone => Some(STANDING[2]),
            };
            let deeper = past.map_or(0.0, |p| p + ADDRESS_UNDER - (HEADER_BAND + 1.0));
            let s = Shift { right: c.middle() - c.cell_middle, deeper };
            if s != Shift::default() {
                out.insert(c.rep, s);
            }
        }
    }
    out
}

/// Whether slot `c` has terminals that can go with one of its channels.
fn has_groups(doc: &Document, c: ecad_model::DeviceId) -> bool {
    crate::plc::terminals::of(doc, c).is_some()
}

/// How a channel's contact is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Relay {
    /// Not a relay output.
    No,
    /// Between its terminal and its own common.
    OwnCommon,
    /// Under its terminal, on the line from the common at this place.
    Shared(f64),
    /// Under its terminal: no common of it is on the line.
    Alone,
}

fn relay(doc: &Document, run: &Run, c: &Channel) -> Relay {
    let is = u16::try_from(c.index).is_ok_and(|i| crate::plc::terminals::is_relay(doc, run.slot, i));
    if !is {
        return Relay::No;
    }
    if c.common.is_some() {
        return Relay::OwnCommon;
    }
    run.shared.iter().find(|s| s.channels.contains(&c.index)).map_or(Relay::Alone, |s| Relay::Shared(s.at))
}

/// The lines and texts of the channels of `run`.
pub(super) fn of_run(doc: &Document, run: &Run) -> Vec<Shape> {
    let mut out = Vec::new();
    // Under the edge, whichever way the slot stands.
    let at = |x: f64, depth: f64| Pt::new(x, run.top + run.dir * depth);
    let line = |a: (f64, f64), b: (f64, f64)| Shape::Line(at(a.0, a.1), at(b.0, b.1));
    // From each shared common to the farthest contact on its line.
    let mut lines: Vec<(f64, f64)> = Vec::new();
    for c in &run.channels {
        roles(doc, run, c, &mut out);
        let own = c.first;
        match (relay(doc, run, c), c.common) {
            (Relay::OwnCommon, Some(common)) => {
                let middle = (own + common) / 2.0;
                let (hinge, stub) = (middle - HALF_GAP, middle + HALF_GAP);
                out.push(line((own, 0.0), (own, LYING)));
                out.push(line((own, LYING), (hinge, LYING)));
                out.push(line((hinge, LYING), (hinge + BLADE.0, LYING - BLADE.1)));
                out.push(line((stub, LYING), (common, LYING)));
                out.push(line((common, LYING), (common, 0.0)));
            }
            (Relay::No, _) => out.extend(mark(doc, run, c)),
            (r, _) => {
                let [hinge, far, foot] = STANDING;
                out.push(line((own, 0.0), (own, hinge)));
                out.push(line((own, hinge), (own - STANDING_ASIDE, far)));
                out.push(line((own, far), (own, foot)));
                if let Relay::Shared(common) = r {
                    match lines.iter_mut().find(|(x, _)| (*x - common).abs() < ONE_LINE) {
                        Some((_, to)) => *to = if (own - common).abs() > (*to - common).abs() { own } else { *to },
                        None => lines.push((common, own)),
                    }
                }
            }
        }
    }
    for (common, to) in lines {
        let foot = STANDING[2];
        out.push(line((common, 0.0), (common, foot)));
        out.push(line((common, foot), (to, foot)));
    }
    out
}

/// How deep a dividing line at `x` of `run` goes: to the end of the marks, or short of the line its contacts share.
pub(super) fn divider_depth(doc: &Document, run: &Run, x: f64, whole: f64) -> f64 {
    let crossed = !run.shared.is_empty()
        && run.channels.iter().any(|c| match relay(doc, run, c) {
            Relay::Shared(common) => c.first.min(common) < x && x < c.first.max(common),
            _ => false,
        });
    if crossed { STANDING[2] - DIVIDER_SHORT } else { whole }
}

/// The names of the points of a cell with several, and where each point is from the cell's middle.
pub(super) fn roles_of(doc: &Document, cell: crate::symbols::StarterKey) -> impl Iterator<Item = (&'static str, f64)> {
    let points = crate::plc::points::cell_shape_in(doc, cell).map(|(_, p)| p).filter(|p| p.len() > 1).unwrap_or_default();
    points.into_iter().map(|(role, x)| (role.word(), x))
}

/// The names of the points of a cell with several, each in the middle under its point.
fn roles(doc: &Document, run: &Run, c: &Channel, out: &mut Vec<Shape>) {
    // The text's foot is its deeper end, or with the slot turned over its shallower one.
    let depth = if run.dir < 0.0 { ROLE_DEPTH } else { ROLE_DEPTH - ROLE_H };
    for (name, x) in roles_of(doc, c.cell) {
        let x = if c.reversed { -x } else { x };
        out.push(Shape::Text {
            kind: TextKind::PointLabel,
            at: Pt::new(c.cell_middle + x, run.top + run.dir * depth),
            value: name.to_string(),
            height: ROLE_H,
            halign: HAlign::Center,
            valign: VAlign::Bottom,
            rotation: 0.0,
        });
    }
}

/// The mark of channel `c`'s cell, in the middle of its terminals.
fn mark(doc: &Document, run: &Run, c: &Channel) -> Vec<Shape> {
    let Some((drawn, _)) = doc.representations().get(&c.rep).and_then(|r| crate::devices::tags::rep_definition(doc, r)) else { return Vec::new() };
    let to = |p: Pt| Pt::new(c.middle() + p.x, run.top - run.dir * (p.y - CELL_TOP));
    lines_of(&crate::symbols::cells::mark(c.cell, drawn), to)
}

/// The lines of `graphics`, each point where `to` puts it.
pub(super) fn lines_of(graphics: &[Primitive], to: impl Fn(Pt) -> Pt) -> Vec<Shape> {
    let mut out = Vec::new();
    for g in graphics {
        match g {
            Primitive::Line { a, b } => out.push(Shape::Line(to(*a), to(*b))),
            Primitive::Polyline { vertices, closed, .. } => {
                let back = closed.then(|| vertices.first()).flatten();
                let ends = vertices.iter().skip(1).chain(back);
                out.extend(vertices.iter().zip(ends).map(|(a, b)| Shape::Line(to(*a), to(*b))));
            }
            _ => {}
        }
    }
    out
}
