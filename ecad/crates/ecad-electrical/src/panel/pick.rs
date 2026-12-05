//! What the panel layout forms find under the cursor, in face millimetres: the footprint or panel item at a
//! point, the dimension anchor nearest it, the rail under it, where a rail device butts against its neighbours,
//! and what would be wrong with a footprint placed there.
//!
//! # Semantics
//! - A footprint is found before a panel item; among items the smallest rectangle wins, so a cut-out on a
//!   trunking run is found before the run. A dimension is found near its dimension line.
//! - Anchors are a face's corners, edge midpoints and centre, a run's ends and its rectangle's points, a
//!   cut-out's points and a footprint's points; the nearest within the tolerance wins, footprints and items
//!   before the face.
//! - A rail device over a rail sits on its centre line and butts against the footprints already on it: no gap,
//!   no overlap. Problems are words for the intent line, never refusals.

use ecad_model::objects::panel::{Anchor, Axis, Face, FacePt, ItemPoint, PanelItemKind, PanelPlacement, Size2};
use ecad_model::{DeviceId, Document, EnclosureId, PanelItemId, Word};

use crate::panel::geometry::{Rect, footprint_rect, item_rect};
use crate::panel::{Footprint, footprint_area, footprints};

/// What is under a point of a face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PanelHit {
    Footprint(Footprint),
    Item(PanelItemId),
}

fn grown(r: &Rect, by: f64) -> Rect {
    Rect { x0: r.x0 - by, y0: r.y0 - by, x1: r.x1 + by, y1: r.y1 + by }
}

fn contains(r: &Rect, p: FacePt) -> bool {
    p.x.0 >= r.x0 && p.x.0 <= r.x1 && p.y.0 >= r.y0 && p.y.0 <= r.y1
}

fn dist(a: FacePt, b: FacePt) -> f64 {
    (a.x.0 - b.x.0).hypot(a.y.0 - b.y.0)
}

/// The dimension line of a dimension on enclosure `e`, as a thin rectangle; `None` while an anchor is lost.
fn dimension_line(doc: &Document, e: EnclosureId, kind: &PanelItemKind) -> Option<Rect> {
    let PanelItemKind::Dimension { a, b, axis, offset } = kind else { return None };
    let enc = doc.enclosures().get(&e)?;
    let (_, pa) = crate::panel::anchor_point(doc, enc, a)?;
    let (_, pb) = crate::panel::anchor_point(doc, enc, b)?;
    Some(match axis {
        Axis::Horizontal => {
            let y = pa.y.0 + offset.0;
            Rect { x0: pa.x.0.min(pb.x.0), y0: y, x1: pa.x.0.max(pb.x.0), y1: y }
        }
        Axis::Vertical => {
            let x = pa.x.0 + offset.0;
            Rect { x0: x, y0: pa.y.0.min(pb.y.0), x1: x, y1: pa.y.0.max(pb.y.0) }
        }
    })
}

/// The footprint or panel item of enclosure `e` on `face` under `at`, within `tol` millimetres.
pub fn object_at(doc: &Document, e: EnclosureId, face: Face, at: FacePt, tol: f64) -> Option<PanelHit> {
    let fp = footprints(doc, e).into_iter().filter(|f| f.place.face == face).find(|f| contains(&grown(&footprint_area(doc, f), tol), at));
    if let Some(f) = fp {
        return Some(PanelHit::Footprint(f));
    }
    doc.panel_items()
        .iter()
        .filter(|(_, it)| it.enclosure == e && it.face == face)
        .filter_map(|(id, it)| {
            let r = item_rect(&it.kind).or_else(|| dimension_line(doc, e, &it.kind))?;
            contains(&grown(&r, tol), at).then_some((*id, r.width() * r.height()))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| PanelHit::Item(id))
}

/// The dimension anchor of enclosure `e` on `face` nearest `at` within `tol`, with where it is now.
pub fn anchor_near(doc: &Document, e: EnclosureId, face: Face, at: FacePt, tol: f64) -> Option<(Anchor, FacePt)> {
    let enc = doc.enclosures().get(&e)?;
    let points = <ItemPoint as Word>::ALL;
    let mut found: Vec<(Anchor, FacePt)> = Vec::new();
    for f in footprints(doc, e).into_iter().filter(|f| f.place.face == face) {
        let r = footprint_area(doc, &f);
        found.extend(points.iter().map(|p| (Anchor::Footprint { rep: f.rep, point: *p }, r.point(*p))));
    }
    for (id, it) in doc.panel_items().iter().filter(|(_, it)| it.enclosure == e && it.face == face) {
        found.extend(points.iter().filter_map(|p| Some((Anchor::Item { item: *id, point: *p }, crate::panel::geometry::item_point(&it.kind, *p)?))));
    }
    let nearest =
        |v: &[(Anchor, FacePt)]| v.iter().copied().filter(|(_, p)| dist(*p, at) <= tol).min_by(|a, b| dist(a.1, at).total_cmp(&dist(b.1, at)));
    if let Some(hit) = nearest(&found) {
        return Some(hit);
    }
    let s = enc.face(face)?;
    let r = Rect { x0: 0.0, y0: 0.0, x1: s.width.0, y1: s.height.0 };
    let faces: Vec<(Anchor, FacePt)> = points.iter().map(|p| (Anchor::Face { face, point: *p }, r.point(*p))).collect();
    nearest(&faces)
}

/// The rail of enclosure `e` on `face` whose rectangle holds `at`.
pub fn rail_under(doc: &Document, e: EnclosureId, face: Face, at: FacePt) -> Option<PanelItemId> {
    doc.panel_items()
        .iter()
        .find(|(_, it)| it.enclosure == e && it.face == face && it.is_rail() && item_rect(&it.kind).is_some_and(|r| contains(&r, at)))
        .map(|(id, _)| *id)
}

/// Where a footprint of `size` (as turned) centred near `at` sits on rail `rail`: on its centre line, moved
/// along it to butt against the footprints already on it (`device`'s own left out). Over a neighbour it moves
/// clear to the side its centre is on; a gap to the nearest neighbour narrower than the footprint itself closes
/// (a wider one is left, as spare room on the rail).
pub fn on_rail(doc: &Document, rail: PanelItemId, device: Option<DeviceId>, size: Size2, at: FacePt) -> FacePt {
    let Some(it) = doc.panel_items().get(&rail) else { return at };
    let PanelItemKind::Rail { from, axis, .. } = it.kind else { return at };
    let (half, mut c) = match axis {
        Axis::Horizontal => (size.width.0 / 2.0, at.x.0),
        Axis::Vertical => (size.height.0 / 2.0, at.y.0),
    };
    let others: Vec<(f64, f64)> = footprints(doc, it.enclosure)
        .iter()
        .filter(|f| f.place.rail == Some(rail) && Some(f.device) != device)
        .map(|f| footprint_area(doc, f).along(axis))
        .collect();
    // Each pass moves it clear of the first neighbour it overlaps, to the side its centre is on.
    for _ in 0..=others.len() {
        let Some((a, b)) = others.iter().copied().find(|(a, b)| c + half > a + 1e-6 && c - half < b - 1e-6) else { break };
        c = if c < (a + b) / 2.0 { a - half } else { b + half };
    }
    let overlaps = |c: f64| others.iter().any(|(a, b)| c + half > a + 1e-6 && c - half < b - 1e-6);
    // The nearest neighbour on either side, by the gap to it; closed when narrower than the footprint.
    let left = others.iter().map(|(_, b)| (c - half - b, b + half)).filter(|(g, _)| *g >= 0.0);
    let right = others.iter().map(|(a, _)| (a - (c + half), a - half)).filter(|(g, _)| *g >= 0.0);
    if let Some((gap, to)) = left.chain(right).min_by(|x, y| x.0.total_cmp(&y.0))
        && gap > 1e-6
        && gap < 2.0 * half
        && !overlaps(to)
    {
        c = to;
    }
    match axis {
        Axis::Horizontal => FacePt::new(c, from.y.0),
        Axis::Vertical => FacePt::new(from.x.0, c),
    }
}

/// `p` to the nearest multiple of `step` millimetres (unchanged for a step of 0).
pub fn snapped(p: FacePt, step: f64) -> FacePt {
    if step <= 0.0 {
        return p;
    }
    FacePt::new((p.x.0 / step).round() * step, (p.y.0 / step).round() * step)
}

/// The axis a run from `a` towards `b` follows (the one nearer the cursor), and its length along it.
pub fn run_towards(a: FacePt, b: FacePt) -> (Axis, f64) {
    let (dx, dy) = (b.x.0 - a.x.0, b.y.0 - a.y.0);
    if dx.abs() >= dy.abs() { (Axis::Horizontal, dx) } else { (Axis::Vertical, dy) }
}

/// The run from `a` towards `b` along [`run_towards`]'s axis: its start (the left or bottom end), length and axis.
pub fn run_span(a: FacePt, b: FacePt) -> (FacePt, f64, Axis) {
    let (axis, d) = run_towards(a, b);
    let start = match (axis, d < 0.0) {
        (_, false) => a,
        (Axis::Horizontal, true) => FacePt::new(a.x.0 + d, a.y.0),
        (Axis::Vertical, true) => FacePt::new(a.x.0, a.y.0 + d),
    };
    (start, d.abs(), axis)
}

/// What would be wrong with device `device`'s footprint at `place` on enclosure `e`, in words for the intent
/// line (`Past the end of the rail by 12 mm.`); `None` when nothing would.
pub fn problem(doc: &Document, e: EnclosureId, device: DeviceId, size: Size2, place: &PanelPlacement) -> Option<String> {
    let enc = doc.enclosures().get(&e)?;
    let r = footprint_rect(size, place);
    let face_size = enc.face(place.face)?;
    let off = r.past(face_size);
    if off > 0.5 {
        let face = match place.face {
            Face::Plate => "plate",
            Face::Door => "door",
        };
        return Some(format!("Off the {face} by {} mm.", off.round()));
    }
    if let Some(rail) = place.rail.and_then(|id| doc.panel_items().get(&id))
        && let PanelItemKind::Rail { axis, .. } = rail.kind
        && let Some(rr) = item_rect(&rail.kind)
    {
        let ((s, t), (a, b)) = (rr.along(axis), r.along(axis));
        let past = (s - a).max(b - t);
        if past > 0.5 {
            return Some(format!("Past the end of the rail by {} mm.", past.round()));
        }
    }
    let overlaps = footprints(doc, e)
        .into_iter()
        .filter(|f| f.device != device && f.place.face == place.face)
        .find(|f| footprint_area(doc, f).overlaps(&r))
        .map(|f| crate::devices::tags::tag_words(doc, f.device));
    overlaps.map(|t| format!("Overlaps {t}."))
}
