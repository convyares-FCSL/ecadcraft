//! Where the references printed on a page go: what a click on them in the PDF opens.
//!
//! # Semantics
//! - A **continuation arrow** goes to its first other end; in the text beside it each place goes to its own end. The place
//!   printed under a **contact** goes to its coil, a row of a **contact table** to its contact, a connector's and a cable's
//!   reference to the other half or end. A report's cells go where the report says ([`Goes`]).
//! - A reference that cannot be located goes nowhere.
//!
//! What several pages need is worked out once for the whole print ([`References`]), so a print costs in proportion to
//! its references.

use std::collections::BTreeMap;

use ecad_canvas::doc::{Drawing, Entity, EntityKind};
use ecad_electrical::continuations;
use ecad_electrical::pages::generated::Goes;
use ecad_electrical::references::devices::classify::{self, Device};
use ecad_electrical::references::devices::{places::Places, table::Table};
use ecad_model::look::{Look as _, TextKind};
use ecad_model::{DeviceId, Document, ItemKind, Primitive, Pt, Representation, RepresentationId, Subject};

use crate::pages::frame::Part;
use crate::project::{HandleMap, Mapped};
use crate::styles::draw::LOOK;

/// How far past its text a reference can be clicked, in millimetres.
const ROOM_MM: f64 = 0.5;

/// An area that goes somewhere when it is clicked: its lower left and upper right corner in the drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub lo: Pt,
    pub hi: Pt,
    pub goes: Goes,
}

/// The ends of one continuation name.
#[derive(Default)]
struct Ends {
    /// The first two, in page order: an arrow goes to the first that is not itself.
    first: Vec<RepresentationId>,
    /// The first two at each place as printed.
    at: BTreeMap<String, Vec<RepresentationId>>,
}

/// A device as its references print.
struct Shown {
    device: Device,
    table: Option<Table>,
    /// A connector's: what each half and pin names.
    mates: BTreeMap<RepresentationId, Vec<RepresentationId>>,
}

/// The references of a document as its pages print them.
pub(crate) struct References<'a> {
    doc: &'a Document,
    places: Places<'a>,
    /// The other ends each cable reference names.
    cables: Option<BTreeMap<RepresentationId, Vec<RepresentationId>>>,
    arrows: BTreeMap<continuations::Joined, Ends>,
    devices: BTreeMap<DeviceId, Shown>,
}

impl<'a> References<'a> {
    pub(crate) fn new(doc: &'a Document) -> References<'a> {
        References { doc, places: Places::new(doc), cables: None, arrows: BTreeMap::new(), devices: BTreeMap::new() }
    }

    /// What is clickable on the page drawn as `d`, whose objects `map` names; `parts` are its frame and report parts.
    pub(crate) fn on_page(&mut self, d: &Drawing, map: &HandleMap, parts: &[Part]) -> Vec<Link> {
        let mut out = Vec::new();
        // A row of a contact table is one area: its texts together.
        let mut rows: BTreeMap<(RepresentationId, RepresentationId), (Pt, Pt)> = BTreeMap::new();
        for e in d.model.iter() {
            match map.get(e.handle) {
                Some(Mapped::Frame(i)) => {
                    let goes = usize::try_from(i).ok().and_then(|i| parts.get(i)).and_then(|p| p.goes.clone());
                    if let (Some(goes), EntityKind::Text(_)) = (goes, &e.kind) {
                        out.extend(self.link(area(d, e), goes));
                    }
                }
                Some(Mapped::RefText(r)) => {
                    let ends = self.cable_ends(r);
                    self.text(d, e, &ends, &mut out);
                }
                Some(Mapped::Fan(_)) => {
                    if let Some(r) = map.reference_of(e.handle) {
                        let ends = self.cable_ends(r);
                        self.text(d, e, &ends, &mut out);
                    }
                }
                Some(Mapped::Item(i)) => {
                    let arrow = self.doc.representation_of_item(i).and_then(|(r, _)| continuations::arrow(self.doc, r));
                    if let Some(a) = arrow
                        && let Some(to) = self.ends(&a).and_then(|x| x.first.iter().find(|r| **r != a.rep).copied())
                    {
                        out.extend(self.link(area(d, e), self.spot(to)));
                    }
                }
                Some(Mapped::DeviceReference(r)) => {
                    let part = map.device_reference_part(e.handle).map(|(_, part)| part);
                    match (self.doc.representations().get(&r).map(|x| x.subject), part) {
                        (Some(Subject::Aid(_)), Some(continuations::REF_INDEX)) => self.arrow_text(d, e, r, &mut out),
                        (Some(Subject::Device(c)), Some(part)) => {
                            let doc = self.doc;
                            let shown = self.device(c);
                            if shown.device.head == Some(r) {
                                if let Some(contact) = shown.table.as_ref().and_then(|t| t.contact_of_part(part))
                                    && matches!(e.kind, EntityKind::Text(_))
                                {
                                    let (lo, hi) = area(d, e);
                                    let row = rows.entry((r, contact)).or_insert((lo, hi));
                                    row.0 = Pt::new(row.0.x.min(lo.x), row.0.y.min(lo.y));
                                    row.1 = Pt::new(row.1.x.max(hi.x), row.1.y.max(hi.y));
                                }
                            } else {
                                let to =
                                    shown.device.shown_by(doc, r).map_or_else(|| shown.mates.get(&r).cloned().unwrap_or_default(), |to| vec![to]);
                                self.text(d, e, &to, &mut out);
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        for ((_, contact), at) in rows {
            out.extend(self.link(at, self.spot(contact)));
        }
        out
    }

    /// Where symbol or reference `r` is; the page alone when its place on it is not known.
    fn spot(&self, r: RepresentationId) -> Option<Goes> {
        let x = self.doc.representations().get(&r)?;
        Some(Goes::Page { page: x.page, sheet: 0, at: self.at(x) })
    }

    /// Where `r` is on its page: a cable's reference at its arrow, anything else at its anchor.
    fn at(&self, r: &Representation) -> Option<Pt> {
        let arrow = || {
            r.items.iter().find_map(|i| match &self.doc.items().get(i)?.kind {
                ItemKind::Primitive(Primitive::Point { at }) => at.is_finite().then_some(*at),
                _ => None,
            })
        };
        if matches!(r.subject, Subject::Cable(_)) { arrow() } else { classify::anchor(self.doc, r) }
    }

    /// The area `(lo, hi)` with a little room round it, going to `goes`.
    fn link(&self, (lo, hi): (Pt, Pt), goes: impl Into<Option<Goes>>) -> Option<Link> {
        let room = ROOM_MM * ecad_model::document::sheet::unit_scale(self.doc.settings().length_unit);
        let (lo, hi) = (Pt::new(lo.x - room, lo.y - room), Pt::new(hi.x + room, hi.y + room));
        (lo.is_finite() && hi.is_finite() && lo.x < hi.x && lo.y < hi.y).then_some(())?;
        Some(Link { lo, hi, goes: goes.into()? })
    }

    fn cable_ends(&mut self, r: RepresentationId) -> Vec<RepresentationId> {
        let doc = self.doc;
        let all = self
            .cables
            .get_or_insert_with(|| ecad_model::connectivity::derive::cable_references(doc).into_iter().map(|x| (x.reference, x.partners)).collect());
        all.get(&r).cloned().unwrap_or_default()
    }

    fn device(&mut self, c: DeviceId) -> &Shown {
        let (doc, places) = (self.doc, &mut self.places);
        self.devices.entry(c).or_insert_with(|| {
            let device = classify::device(doc, c);
            let table = crate::references::draw::devices::table(doc, places, &device);
            Shown { device, table, mates: ecad_electrical::connectors::mates(doc, c) }
        })
    }

    /// The ends arrow `a` is joined with, and itself.
    fn ends(&mut self, a: &continuations::Arrow) -> Option<&Ends> {
        let (doc, places) = (self.doc, &mut self.places);
        let key = continuations::joined(doc, a.aid)?;
        Some(self.arrows.entry(key).or_insert_with_key(|key| {
            let mut ends = Ends::default();
            for end in continuations::ends_joined(doc, places, key) {
                for list in [&mut ends.first, ends.at.entry(end.text).or_default()] {
                    if list.len() < 2 {
                        list.push(end.rep);
                    }
                }
            }
            ends
        }))
    }

    /// The text beside arrow `r`: each place it names goes to the end there.
    fn arrow_text(&mut self, d: &Drawing, e: &Entity, r: RepresentationId, out: &mut Vec<Link>) {
        let Some(a) = continuations::arrow(self.doc, r) else { return };
        let Some(ends) = self.ends(&a) else { return };
        let to: BTreeMap<String, RepresentationId> = match &e.kind {
            EntityKind::Text(t) => {
                named(&t.value).filter_map(|(_, said)| Some((said.to_string(), ends.at.get(said)?.iter().find(|x| **x != r).copied()?))).collect()
            }
            _ => return,
        };
        self.named_text(d, e, &to, out);
    }

    /// A text that names the places of `ends`: all of it goes to the one, or each place to its own.
    fn text(&mut self, d: &Drawing, e: &Entity, ends: &[RepresentationId], out: &mut Vec<Link>) {
        let EntityKind::Text(_) = &e.kind else { return };
        if let [one] = ends {
            out.extend(self.link(area(d, e), self.spot(*one)));
            return;
        }
        let mut to: BTreeMap<String, RepresentationId> = BTreeMap::new();
        for r in ends {
            if let Some(x) = self.doc.representations().get(r) {
                let at = self.at(x);
                to.entry(self.places.text(x.page, at)).or_insert(*r);
            }
        }
        self.named_text(d, e, &to, out);
    }

    /// The parts of text `e` that name a place in `to`.
    fn named_text(&self, d: &Drawing, e: &Entity, to: &BTreeMap<String, RepresentationId>, out: &mut Vec<Link>) {
        let EntityKind::Text(t) = &e.kind else { return };
        let width = |s: &str| LOOK.text_width(self.doc, TextKind::Reference, s);
        let whole = width(&t.value);
        for (at, said) in named(&t.value) {
            let Some(r) = to.get(said) else { continue };
            let share = |s: usize| if whole > 0.0 { width(t.value.get(..s).unwrap_or_default()) / whole } else { 0.0 };
            out.extend(self.link(ecad_model::geometry::geom::along(area(d, e), t.rotation, share(at), share(at + said.len())), self.spot(*r)));
        }
    }
}

/// The places a reference text names (`102/C2, 103/B5 +2`), each with where it starts.
fn named(value: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut at = 0;
    value.split(", ").map(move |said| {
        let start = at;
        at += said.len() + ", ".len();
        (start, said)
    })
}

/// The corners of what `e` draws.
fn area(d: &Drawing, e: &Entity) -> (Pt, Pt) {
    let b = ecad_canvas::doc::extent_bounds(d, e);
    (Pt::new(b.min.x, b.min.y), Pt::new(b.max.x, b.max.y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_names_its_places_one_by_one() {
        assert_eq!(named("102/C2, 103/B5, +2").collect::<Vec<_>>(), [(0, "102/C2"), (8, "103/B5"), (16, "+2")]);
    }
}
