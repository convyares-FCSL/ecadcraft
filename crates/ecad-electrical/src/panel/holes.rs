//! The holes of a face, as whoever drills it needs them: where each is, how large, and for which device.
//!
//! # Semantics
//! - A hole is a cut-out drawn by hand, or the one a device in a door or a wall needs by its datasheet ([`super::hole`]).
//! - A door or a wall is drilled through, so its holes are those drawn from either side, each where it is on the side asked for.
//! - A cut-out belongs to the device that stands over its middle on the side it was drawn on. One drawn where that device has the same
//!   hole by its datasheet is that hole, and is drilled once.
//! - What is cut in a fitted plate, or for a device on one, is drilled in the plate and not in the door or wall: the face's own
//!   drawing leaves it out and names the plates. A plate has a drawing of its own ([`drilling_of_plate`]).
//!
//! This module excludes how a drilling drawing looks (the engine's `panel::holes`).

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::panel::{CutOutShape, Face, FacePt, PlateUse};
use ecad_model::{DeviceId, Document, EnclosureId, PanelItemId, PanelItemKind, Pt, RepresentationId};

use crate::panel::geometry::Rect;
use crate::panel::{Footprint, footprint_area, footprints, hole};
use crate::wires::label_grid::Grid;

/// A hole in a face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hole {
    /// The cut-out it is; `None` for one a device needs by its datasheet.
    pub item: Option<PanelItemId>,
    /// The device it is for, by its footprint.
    pub device: Option<(RepresentationId, DeviceId)>,
    /// Its middle.
    pub at: FacePt,
    pub shape: CutOutShape,
}

impl Hole {
    /// Its size as it is printed: `Ø22.5`, `92 × 92`.
    pub fn size_words(&self) -> String {
        match self.shape {
            CutOutShape::Round { diameter } => format!("\u{d8}{}", figure(diameter.0)),
            CutOutShape::Rect { width, height } => format!("{} \u{d7} {}", figure(width.0), figure(height.0)),
        }
    }
}

/// A place or size in millimetres as whoever drills sets it: to a hundredth.
pub fn figure(mm: f64) -> String {
    ecad_model::geometry::units::decimal_text(mm, 2)
}

/// Files a face's things by where they are, in hundreds of millimetres.
fn filed(r: &Rect) -> (Pt, Pt) {
    (Pt::new(r.x0 / 100.0, r.y0 / 100.0), Pt::new(r.x1 / 100.0, r.y1 / 100.0))
}

/// The holes of enclosure `e` drawn from `face`, where they are on it; `stood` are the devices of the enclosure with the room each takes.
pub fn drawn_from<'a>(doc: &Document, e: EnclosureId, face: Face, stood: impl Iterator<Item = (&'a Footprint, Rect)>) -> Vec<Hole> {
    let mut found = Vec::new();
    let mut on: Grid<(&Footprint, Rect)> = Grid::default();
    for (f, area) in stood.filter(|(f, _)| f.place.face == face) {
        found.extend(hole(doc, f).map(|shape| Hole { item: None, device: Some((f.rep, f.device)), at: area.centre(), shape }));
        on.insert(filed(&area), (f, area));
    }
    for (id, it) in doc.panel_items().iter().filter(|(_, it)| it.enclosure == e && it.face == face) {
        let PanelItemKind::CutOut { at, shape } = it.kind else { continue };
        let point = filed(&Rect { x0: at.x.0, y0: at.y.0, x1: at.x.0, y1: at.y.0 });
        let covers = |r: &Rect| at.x.0 >= r.x0 && at.x.0 <= r.x1 && at.y.0 >= r.y0 && at.y.0 <= r.y1;
        let device = on.near(&point).into_iter().find(|(_, r)| covers(r)).map(|(f, _)| (f.rep, f.device));
        found.push(Hole { item: Some(*id), device, at, shape });
    }
    found
}

/// Holes nearer each other than this, in millimetres, are one.
const SAME: f64 = 0.05;

/// What there is to drill in a face.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Drilling {
    pub holes: Vec<Hole>,
    /// The devices in the door or wall whose hole nobody gave.
    pub without: Vec<DeviceId>,
    /// The fitted plates on it with holes of their own, which are not among `holes`.
    pub plates: Vec<PanelItemId>,
}

/// What is drilled from one side of an enclosure, each thing with the fitted plate it is drilled in.
struct FromSide {
    /// Each hole once.
    holes: Vec<(Option<PanelItemId>, Hole)>,
    /// The devices whose hole nobody gave.
    without: Vec<(Option<PanelItemId>, DeviceId)>,
}

/// What is drilled from `side` of enclosure `e`; `all` are its footprints.
fn from_side(doc: &Document, e: EnclosureId, side: Face, all: &[Footprint]) -> FromSide {
    let holes = drawn_from(doc, e, side, all.iter().map(|f| (f, footprint_area(doc, f))));
    let own: BTreeMap<DeviceId, Hole> = holes.iter().filter(|h| h.item.is_none()).filter_map(|h| Some((h.device?.1, *h))).collect();
    let is_same = |a: &Hole, b: &Hole| a.shape == b.shape && (a.at.x.0 - b.at.x.0).abs() < SAME && (a.at.y.0 - b.at.y.0).abs() < SAME;
    let plate = |h: &Hole| match h.item {
        Some(i) => doc.panel_items().get(&i)?.plate,
        None => all.iter().find(|f| Some(f.device) == h.device.map(|d| d.1))?.place.plate,
    };
    let named: BTreeSet<DeviceId> = holes.iter().filter_map(|h| h.device.map(|d| d.1)).collect();
    // One on a rail, or screwed to what it stands on as its datasheet says, needs none.
    let on_it = |f: &&Footprint| f.place.face == side && side != Face::Plate && f.place.rail.is_none();
    let needs_none = |d: DeviceId| {
        use ecad_model::objects::panel::Mounting;
        matches!(doc.devices().get(&d).and_then(|x| x.datasheet.mounting), Some(Mounting::Rail | Mounting::Plate))
    };
    let without =
        all.iter().filter(on_it).filter(|f| !named.contains(&f.device) && !needs_none(f.device)).map(|f| (f.place.plate, f.device)).collect();
    let once = holes.into_iter().filter(|h| h.item.is_none() || !h.device.and_then(|d| own.get(&d.1)).is_some_and(|o| is_same(h, o)));
    FromSide { holes: once.map(|h| (plate(&h), h)).collect(), without }
}

/// What there is to drill in `face` of enclosure `e`, from either side of it, as seen on `face`.
pub fn drilling(doc: &Document, e: EnclosureId, face: Face) -> Drilling {
    let Some(size) = doc.enclosures().get(&e).and_then(|enc| enc.face(face)) else { return Drilling::default() };
    let all = footprints(doc, e);
    let mut out = Drilling::default();
    for side in [Some(face), face.other_side()].into_iter().flatten() {
        let found = from_side(doc, e, side, &all);
        out.without.extend(found.without.into_iter().filter(|(plate, _)| plate.is_none()).map(|(_, d)| d));
        // Drilled in the plate it is in, on the bench.
        let (in_plates, own): (Vec<_>, Vec<_>) = found.holes.into_iter().partition(|(p, _)| p.is_some());
        out.plates.extend(in_plates.into_iter().filter_map(|(p, _)| p));
        out.holes.extend(own.into_iter().map(|(_, h)| if side == face { h } else { Hole { at: side.mirrored(h.at, size), ..h } }));
    }
    out.plates.sort_unstable();
    out.plates.dedup();
    out
}

/// What there is to drill in fitted plate `plate`, as seen on the side it is on, each hole where it is on that side. What stands on a
/// side mounting plate is screwed to it, so none of its devices is missing a hole.
pub fn drilling_of_plate(doc: &Document, plate: PanelItemId) -> Drilling {
    let Some(it) = doc.panel_items().get(&plate) else { return Drilling::default() };
    let found = from_side(doc, it.enclosure, it.face, &footprints(doc, it.enclosure));
    let mounting = matches!(it.kind, PanelItemKind::FittedPlate { usage: PlateUse::Mounting, .. });
    let on_it = |p: Option<PanelItemId>| p == Some(plate);
    Drilling {
        holes: found.holes.into_iter().filter(|(p, _)| on_it(*p)).map(|(_, h)| h).collect(),
        without: found.without.into_iter().filter(|(p, _)| on_it(*p) && !mounting).map(|(_, d)| d).collect(),
        plates: Vec::new(),
    }
}

/// Places for texts `apart` from each other along a line, one for each of `values` (in order), each as near its own as the others
/// allow and none before `from`.
///
/// # Example
/// ```
/// use ecad_electrical::panel::holes::spread;
/// assert_eq!(spread(&[0.0, 10.0, 11.0, 30.0], 4.0, 0.0), [0.0, 8.5, 12.5, 30.0]);
/// assert_eq!(spread(&[0.0, 1.0, 2.0], 4.0, 0.0), [0.0, 4.0, 8.0]);
/// ```
pub fn spread(values: &[f64], apart: f64, from: f64) -> Vec<f64> {
    // Texts that would touch stand as one block round the middle of their own places: (sum of where its first would like to be, how many).
    let mut blocks: Vec<(f64, usize)> = Vec::new();
    let start = |(sum, n): (f64, usize)| (sum / n as f64).max(from);
    for v in values {
        let mut own = (*v, 1);
        while let Some(last) = blocks.pop_if(|b| start(*b) + b.1 as f64 * apart > start(own)) {
            own = (last.0 + own.0 - (own.1 * last.1) as f64 * apart, last.1 + own.1);
        }
        blocks.push(own);
    }
    blocks.into_iter().flat_map(|b| (0..b.1).map(move |i| start(b) + i as f64 * apart)).collect()
}
