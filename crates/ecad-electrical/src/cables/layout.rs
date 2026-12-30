//! How a cable looks on a page, computed over the document: the
//! restyled fan (label box, thick trunk and spines, curved bends, thin tails with core labels and
//! wire numbers), the marker drawn at a cable's reference end, core labels at the slash crossings
//! in traditional view, and whether a cable is offered fan view.
//!
//! # Semantics
//! - Everything here is computed from the document every time a page is projected and is never
//!   stored. It reads the members' `core`, the cable's `tag`
//!   and `type`, the conductors' `tag`, the routes, the slashes and the cable's `reference`
//!   representations (one Point item each).
//! - Sizes are drawing units, laid out from the `CableText` text style's height ([`label_height`],
//!   the cable look has no text size of its own); a reference end's flag from the height its reference is drawn at.
//!   Text widths are measured by the `measure` function passed in (per
//!   unit of height): the engine passes the drafting font the canvas draws text with.
//! - Hostile values never panic: any value that is not finite makes the fan fall back to the
//!   traditional drawing on that page, and text is shortened before it is measured.
//!
//! This module excludes measuring text with fonts and drawing: the engine's `draw` turns
//! [`Part`]s into entities.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

use crate::cables::slash::ShownSlash;
use crate::cables::words::{FlagShape, FlagSide, MAX_CORE_CHARS, flag_shape, label_height, shorten};
use ecad_model::connectivity::derive::{CableReference, MAX_REFERENCES_PER_CABLE, cable_references_of};
use ecad_model::look::TextKind;
use ecad_model::{CableId, CorePosition, Document, ItemId, ItemKind, PageId, Primitive, Pt, RepresentationId, RouteEnd, RouteId, Subject, WireId};

// ---------------------------------------------------------------- vectors

pub fn add(a: Pt, b: Pt) -> Pt {
    Pt::new(a.x + b.x, a.y + b.y)
}
pub fn sub(a: Pt, b: Pt) -> Pt {
    Pt::new(a.x - b.x, a.y - b.y)
}
pub fn mul(a: Pt, s: f64) -> Pt {
    Pt::new(a.x * s, a.y * s)
}
pub fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
pub fn cross(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
pub(crate) fn rot90(a: Pt) -> Pt {
    Pt::new(-a.y, a.x)
}
pub fn angle(a: Pt) -> f64 {
    a.y.atan2(a.x)
}
pub(crate) fn centroid(points: &[Pt]) -> Option<Pt> {
    if points.is_empty() {
        return None;
    }
    let n = points.len() as f64;
    let s = points.iter().fold(Pt::new(0.0, 0.0), |acc, p| add(acc, *p));
    let c = mul(s, 1.0 / n);
    c.is_finite().then_some(c)
}
/// `o + a·u + t·v`.
pub fn at(o: Pt, u: Pt, v: Pt, a: f64, t: f64) -> Pt {
    add(o, add(mul(u, a), mul(v, t)))
}

/// The open path of a route.
pub fn path_of(prim: &Primitive) -> Option<Vec<Pt>> {
    match prim {
        Primitive::Line { a, b } => Some(vec![*a, *b]),
        Primitive::Polyline { vertices, closed: false, .. } if vertices.len() >= 2 => Some(vertices.clone()),
        _ => None,
    }
}

/// The direction in which `path` leaves its first point, snapped to the nearest axis (a tie goes
/// to the x axis); `None` when the path has no length.
pub fn leaving(path: impl Iterator<Item = Pt>, tol: f64) -> Option<Pt> {
    let mut it = path;
    let o = it.next()?;
    for p in it {
        let d = sub(p, o);
        if !d.is_finite() {
            return None;
        }
        if d.x.hypot(d.y) > tol {
            return Some(if d.x.abs() >= d.y.abs() { Pt::new(d.x.signum(), 0.0) } else { Pt::new(0.0, d.y.signum()) });
        }
    }
    None
}

/// Remove repeated and collinear points of an orthogonal or straight path.
pub(crate) fn tidy(points: Vec<Pt>, tol: f64) -> Vec<Pt> {
    let mut out: Vec<Pt> = Vec::with_capacity(points.len());
    for p in points {
        if out.last().is_some_and(|q| q.near(p, tol)) {
            continue;
        }
        if out.len() >= 2
            && let (Some(a), Some(b)) = (out.get(out.len() - 2).copied(), out.last().copied())
        {
            let (d0, d1) = (sub(b, a), sub(p, b));
            if cross(d0, d1).abs() <= tol * d0.x.hypot(d0.y).max(1.0) && dot(d0, d1) >= 0.0 {
                out.pop();
            }
        }
        out.push(p);
    }
    out
}

/// The parts of `path` outside the rectangle `lo`..`hi` (each two or more points).
pub fn clip_outside(path: &[Pt], lo: Pt, hi: Pt, tol: f64) -> Vec<Vec<Pt>> {
    let mut pieces: Vec<Vec<Pt>> = Vec::new();
    let mut current: Vec<Pt> = Vec::new();
    for w in path.windows(2) {
        let (Some(a), Some(b)) = (w.first().copied(), w.get(1).copied()) else { continue };
        if current.is_empty() {
            current.push(a);
        }
        match inside_interval(a, b, lo, hi) {
            Some((t0, t1)) if t1 > t0 => {
                let (p0, p1) = (add(a, mul(sub(b, a), t0)), add(a, mul(sub(b, a), t1)));
                current.push(p0);
                pieces.push(std::mem::take(&mut current));
                current.push(p1);
                current.push(b);
            }
            _ => current.push(b),
        }
    }
    pieces.push(current);
    pieces
        .into_iter()
        .map(|p| tidy(p, tol))
        .filter(|p| p.len() >= 2 && p.windows(2).any(|w| w.first().zip(w.get(1)).is_some_and(|(a, b)| !a.near(*b, tol))))
        .collect()
}

/// Liang–Barsky: the parameter interval of `a`→`b` inside the rectangle.
pub(crate) fn inside_interval(a: Pt, b: Pt, lo: Pt, hi: Pt) -> Option<(f64, f64)> {
    let d = sub(b, a);
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    for (p, q) in [(-d.x, a.x - lo.x), (d.x, hi.x - a.x), (-d.y, a.y - lo.y), (d.y, hi.y - a.y)] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                t0 = t0.max(r);
            } else {
                t1 = t1.min(r);
            }
        }
    }
    (t0 <= t1).then_some((t0, t1))
}

/// One member with a route on the page.
pub struct Member {
    /// Where the core sits: its wire, or its line while that has no wire yet.
    pub position: CorePosition,
    /// The line drawing it on the page.
    pub route: Option<RouteId>,
    pub core: Option<String>,
    pub path: Vec<Pt>,
}

/// The cable's two sides on the page: the reference member's index
/// and, per member in order, its (r₀-side, r₁-side) ends.
pub fn sides(members: &[Member]) -> Option<(usize, Vec<(Pt, Pt)>)> {
    let reference = members.len().checked_sub(1)? / 2;
    let r = &members.get(reference)?.path;
    let (r0, r1) = (*r.first()?, *r.last()?);
    if !(r0.is_finite() && r1.is_finite()) {
        return None;
    }
    let mut out = Vec::with_capacity(members.len());
    for (i, m) in members.iter().enumerate() {
        let (p, q) = (*m.path.first()?, *m.path.last()?);
        if !(p.is_finite() && q.is_finite()) {
            return None;
        }
        if i == reference {
            out.push((r0, r1));
        } else if p.dist(r0) + q.dist(r1) <= q.dist(r0) + p.dist(r1) {
            out.push((p, q));
        } else {
            out.push((q, p));
        }
    }
    Some((reference, out))
}

/// A core position as an index key: a loose line by its route alone (where its free end landed
/// does not change which line it is).
pub fn key(p: CorePosition) -> CorePosition {
    match p {
        CorePosition::Route { route, .. } => CorePosition::Route { route, landed: None },
        CorePosition::Wire(_) | CorePosition::Unplaced => p,
    }
}

// ---------------------------------------------------------------- tokens

/// `ecad.label-gap`: between the bend and the first label, between labels, after the last.
pub const LABEL_GAP: f64 = 1.0;
/// Between a core label and the wire number after it: one text height `h`, so the two never read
/// as one (`W4 4` not `W44`).
pub fn label_spacing(h: f64) -> f64 {
    h
}
/// `ecad.tail-min`: the shortest tail in fan view, where the cable's two ends leave room for it.
pub const TAIL_MIN: f64 = 20.0;
/// The trunk shown on each side of the label box at least, where the cable's two ends leave room for it.
const TRUNK_SHOWN: f64 = 2.5;
/// The gap in a tail round its core's label, past each end of the label.
const CORE_LABEL_ROOM: f64 = 0.5;
/// `ecad.bend-radius`, capped at half the core pitch.
pub(crate) const BEND_RADIUS: f64 = 2.5;
/// `ecad.box-line-pitch`: line spacing in the label box, 1.5 text heights `h`.
pub(crate) fn box_line_pitch(h: f64) -> f64 {
    1.5 * h
}
/// `ecad.box-pad`: padding in the label box and the reference flag, half a text height `h`.
pub(crate) fn box_pad(h: f64) -> f64 {
    0.5 * h
}
/// Wire numbers and label box lines longer than this are drawn shortened.
pub(crate) const MAX_SHOWN_CHARS: usize = 24;
/// The text a reference end shows when it cannot derive one (a hostile file): an orphan.
pub const REFERENCE_PLACEHOLDER: &str = "/?";
/// `ecad.orphan`: a reference end with no other end shows its text in red.
pub const ORPHAN_ACI: u8 = crate::references::cables::ORPHAN_ACI;

/// The text a reference end shows: the live reference (`/2.3`), or
/// `/?` for an orphan.
pub fn reference_text(doc: &Document, reference: RepresentationId) -> String {
    crate::references::cables::marker_text(doc, reference).map_or_else(|| REFERENCE_PLACEHOLDER.to_string(), |(text, _)| text)
}

// ---------------------------------------------------------------- what is drawn

/// One computed shape.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// Two or more points; `closed` for the label box and the reference flag.
    Path { points: Vec<Pt>, closed: bool },
    /// Radians, counter-clockwise from `start` to `end`.
    Arc { center: Pt, radius: f64, start: f64, end: f64 },
    /// Left-baseline text in the `CableText` (or, for a reference end, `Reference`) text style.
    Text { at: Pt, rotation: f64, value: String },
}

/// Line weight of a part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    /// [`crate::defaults::wires::CABLE_WEIGHT`]: trunk and spine.
    Cable,
    /// [`crate::cables::words::WIRE_WEIGHT`]: bends, tails, box frame, flag.
    Wire,
    /// Text (the layer's weight).
    Text,
}

/// What a part is (for hover, picks and tests).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Trunk,
    Spine,
    Bend,
    Tail,
    /// A core label on its tail, in a gap of it (fan view).
    CoreLabel,
    /// A wire number at the start of a tail (fan view).
    WireNumber,
    LabelBox,
    BoxText,
    /// The flag around a reference end's text, as wide as the cores that go on through it.
    Flag,
    /// A core carried on from where its line stops to its reference end's flag (traditional view).
    ToFlag,
    ReferenceText,
    /// What a reference end is for (`TO PSU`), past its flag's point.
    ReferenceDescription,
    /// A core label just past a slash crossing (traditional view).
    CoreAtSlash,
    /// A slash drawn on past its own line to a core it shows (traditional view).
    SlashReach,
    /// The cable's tag, with its type, its length and where its shield is earthed under it, at a slash's end (traditional view).
    TagAtSlash,
    /// A dash of a screen's oval round a slash's crossings (traditional view).
    Shield,
    /// The drain's dashed line from the screen to its core, and its dot (traditional view).
    Drain,
    /// A line tying a cable's screen marks together (the join between ovals, the drain), drawn in either view.
    ScreenLink,
    /// A cable drawn as text: its length (`LEN = 1m`) beside its first core's line.
    LengthBeside,
}

/// One computed part of a cable's drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub role: Role,
    pub shape: Shape,
    pub weight: Weight,
    /// The member the part belongs to (bends, tails, their labels, core labels).
    pub core: Option<WireId>,
    /// The reference end the part belongs to (flag, reference text).
    pub reference: Option<RepresentationId>,
    /// A colour of its own (ACI), else the layer's: an orphan reference's text is red.
    pub color: Option<u8>,
}

impl Part {
    pub(crate) fn new(role: Role, shape: Shape, weight: Weight) -> Part {
        Part { role, shape, weight, core: None, reference: None, color: None }
    }
    /// The part belongs to a core; only a core on a wire is named (a loose line's core is drawn
    /// but has no wire to point to).
    pub(crate) fn of_core(mut self, c: CorePosition) -> Part {
        self.core = c.wire();
        self
    }
    fn of_reference(mut self, r: RepresentationId) -> Part {
        self.reference = Some(r);
        self
    }
}

/// How a cable in fan view came out on a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FanState {
    /// Traditional view (or no fan asked for).
    #[default]
    NotAsked,
    /// Drawn as a fan.
    Drawn,
    /// Fewer than two of its wires on this page: drawn traditional here.
    TooFew,
    /// A route of no length, or a value that is not finite: drawn traditional here.
    Failed,
}

/// Which end of the cable on a page a reference end stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerEnd {
    /// The side of the reference member's first point (r₀), shown as "A side".
    A,
    /// The side of its last point (r₁), "B side".
    B,
    /// A third or later reference on the page: it stops no end.
    Extra,
}

/// A cable's computed drawing on one page.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CableDrawing {
    pub state: FanState,
    /// Items not drawn: the member routes and slashes a fan replaces.
    pub hidden: Vec<ItemId>,
    /// Route items drawn along another path: a twisted pair's two lines, each bent across the
    /// other's line and back after a slash, so the two wires themselves cross.
    pub bent: BTreeMap<ItemId, Vec<Pt>>,
    pub parts: Vec<Part>,
    /// Loose wire ends at an end that stops at a reference: no loose-end square there.
    pub quiet: Vec<Pt>,
    /// Members attached to a connection point at an end that stops at a reference.
    pub at_reference: Vec<WireId>,
    /// Each reference end on the page and the end it stops.
    pub markers: BTreeMap<RepresentationId, MarkerEnd>,
    /// The spine of each of its two ends when it is drawn as a fan; none at an end that stops at a reference.
    pub spines: [Option<Spine>; 2],
}

impl CableDrawing {
    /// Whether it is drawn as a fan.
    pub fn is_fan(&self) -> bool {
        self.state == FanState::Drawn
    }
    /// Every path drawn (trunk pieces, spines, tails, box frame, flags).
    pub fn paths(&self) -> impl Iterator<Item = &Vec<Pt>> {
        self.parts.iter().filter_map(|p| match &p.shape {
            Shape::Path { points, .. } => Some(points),
            _ => None,
        })
    }
}

// ---------------------------------------------------------------- the cable on a page

/// A reference end on the page.
struct Marker {
    id: RepresentationId,
    at: Pt,
    text: String,
    width: f64,
    orphan: bool,
    side: FlagSide,
    /// Where the cores it stands for stop.
    cores: Vec<(CorePosition, Pt)>,
    /// The height of its text, as references are drawn.
    h: f64,
}

impl Marker {
    /// The flag, pointing away from the wires.
    fn shape(&self) -> FlagShape {
        let ends: Vec<Pt> = self.cores.iter().map(|(_, e)| *e).collect();
        flag_shape(self.at, self.width, self.side, self.h).taking(&ends, self.side, self.h)
    }
    /// The centre of the rectangle round its text alone, as `lo + (hi - lo) / 2`, which stays finite for a point near
    /// ±f64::MAX: which end of the cable it stops goes by where its point was put.
    fn centre(&self) -> Pt {
        let f = flag_shape(self.at, self.width, self.side, self.h);
        add(f.lo, mul(sub(f.hi, f.lo), 0.5))
    }
}

/// The reference ends of `cable` on `page`, in ID order: each with the point of its first Point
/// (or Text) item. Ends whose point is not finite are left out.
fn markers_of(doc: &Document, idx: &PageIndex<'_>, cable: CableId, look: &dyn ecad_model::look::Look) -> Vec<Marker> {
    let place = |r: &ecad_model::Representation| {
        r.items.iter().find_map(|i| match doc.items().get(i).map(|x| &x.kind) {
            Some(ItemKind::Primitive(Primitive::Point { at } | Primitive::Text { at, .. })) => Some(*at),
            _ => None,
        })
    };
    let references: Vec<(RepresentationId, &ecad_model::Representation, Pt)> = idx
        .cable_reps(cable)
        .iter()
        .filter(|(_, r)| r.role == ecad_model::Role::Reference)
        .filter_map(|(id, r)| Some((*id, *r, place(r)?)))
        .collect();
    // Where the references no core goes on through yet are: a loose end belongs to the nearest.
    let open: Vec<Pt> = references.iter().filter(|(_, r, _)| r.connection_points.is_empty()).map(|(_, _, at)| *at).collect();
    references
        .iter()
        .filter_map(|(id, r, at)| {
            let at = *at;
            let (text, orphan, side) = match idx.reference(doc, *id) {
                Some(r) => (r.text.as_str(), r.orphan, FlagSide::away(r.text_dir)),
                None => (REFERENCE_PLACEHOLDER, true, FlagSide::Right),
            };
            let text = shorten(text, 64);
            let h = look.text_style(doc, TextKind::Reference).height;
            let width = look.text_width(doc, TextKind::Reference, &text);
            let through = cores_through(doc, idx, cable, at, (references.len() > 1).then_some((*r, open.as_slice())));
            // Away from the way the cores arrive, whatever bends their lines take on the page.
            let back = through.iter().fold(Pt::new(0.0, 0.0), |a, (_, _, d)| add(a, *d));
            let side = if back.x.hypot(back.y) > 1e-6 { FlagSide::away(mul(back, -1.0)) } else { side };
            let cores = through.into_iter().map(|(c, e, _)| (c, e)).collect();
            (at.is_finite() && width.is_finite()).then_some(Marker { id: *id, at, text, width, orphan, side, cores, h })
        })
        .collect()
}

/// The cores of `cable` that go on through its reference end at `at`: where each one's line on this page stops, and the
/// unit direction the line leaves that end in. A core goes on when its line stops there at nothing, at the point that
/// names the core across the pages, or leaves for another page; one wired on this page between two devices does not.
/// Where the cable has more references on this page, `among` is this one and where those no core goes on through yet are:
/// a core goes on through its own one, and a loose end through the nearest open one.
fn cores_through(
    doc: &Document, idx: &PageIndex<'_>, cable: CableId, at: Pt, among: Option<(&ecad_model::Representation, &[Pt])>,
) -> Vec<(CorePosition, Pt, Pt)> {
    let Some(c) = doc.cables().get(&cable) else { return Vec::new() };
    let path_on = |r: RouteId| -> Option<Vec<Pt>> {
        let item = idx.route_reps(r).first()?.items.first()?;
        match doc.items().get(item).map(|i| &i.kind) {
            Some(ItemKind::Primitive(p)) => path_of(p),
            _ => None,
        }
    };
    let mut out: Vec<(CorePosition, Pt, Pt)> = Vec::new();
    for m in &c.cores {
        let named = m.through.iter().flat_map(|t| doc.routes_at(*t)).find(|r| !idx.route_reps(*r).is_empty());
        let Some(id) = named.or_else(|| idx.route_id(m.position)) else { continue };
        let (Some(route), Some(mut path)) = (doc.routes().get(&id), path_on(id)) else { continue };
        let is_name = |e: &RouteEnd| e.point().is_some_and(|p| m.through.contains(&p));
        let mut last = path.len() - 1;
        let Some((a, b)) = path.first().copied().zip(path.get(last).copied()) else { continue };
        let named_end = |named: &dyn Fn(&RouteEnd) -> bool| match (named(&route.ends[0]), named(&route.ends[1])) {
            (true, false) => Some(0),
            (false, true) => Some(1),
            _ => None,
        };
        let near = usize::from(a.dist(at) > b.dist(at));
        let which = match among {
            None => named_end(&is_name).unwrap_or(near),
            Some((r, _)) if !r.connection_points.is_empty() => {
                let own = |e: &RouteEnd| e.point().is_some_and(|p| r.connection_points.contains_key(&p));
                let Some(end) = named_end(&own) else { continue };
                end
            }
            Some((_, open)) => {
                // The end another reference does not have, where the line stops at nothing.
                let end = named_end(&is_name).map_or(near, |other| 1 - other);
                let stop = if end == 0 { a } else { b };
                if route.ends[end] != RouteEnd::Free || open.iter().any(|o| o.dist(stop) < at.dist(stop)) {
                    continue;
                }
                end
            }
        };
        let goes_on = is_name(&route.ends[which])
            || route.ends[which] == RouteEnd::Free
            || m.position.wire().is_some_and(|w| crate::references::cables::route_pages(doc, w).len() > 1);
        if !goes_on {
            continue;
        }
        if which == 1 {
            path.reverse();
        }
        path.dedup_by(|x, y| x.near(*y, 1e-9));
        last = path.len();
        let (Some(e), Some(next)) = (path.first().copied(), path.get(1).copied().filter(|_| last > 1)) else { continue };
        let d = sub(next, e);
        let len = d.x.hypot(d.y);
        if e.is_finite() && len.is_finite() && len > 0.0 {
            out.push((m.position, e, mul(d, 1.0 / len)));
        }
    }
    out
}

/// The box each reference end's flag covers on `page`, its point included: what a pick of the marker hits.
pub fn flag_boxes(doc: &Document, page: PageId, cables: &BTreeSet<CableId>, look: &dyn ecad_model::look::Look) -> Vec<(RepresentationId, (Pt, Pt))> {
    if cables.is_empty() {
        return Vec::new();
    }
    let idx = PageIndex::new(doc, page);
    cables.iter().flat_map(|c| markers_of(doc, &idx, *c, look)).map(|m| (m.id, m.shape().covers())).collect()
}

/// Where the mark of each reference end's flag on `page` stands ([`FlagShape::mark_at`]).
pub fn flag_marks(doc: &Document, page: PageId, cables: &BTreeSet<CableId>, look: &dyn ecad_model::look::Look) -> BTreeMap<RepresentationId, Pt> {
    if cables.is_empty() {
        return BTreeMap::new();
    }
    let idx = PageIndex::new(doc, page);
    cables.iter().flat_map(|c| markers_of(doc, &idx, *c, look)).map(|m| (m.id, m.shape().mark_at(m.side, m.h))).collect()
}

/// One fanned end's spine (with a movable join): origin O (the reference
/// member's end), `u` towards the spine (snapped to an axis), `v` along it, the spine on the line
/// a = `c`, and the cores' range `tmin..=tmax` along `v`. The trunk joins the spine somewhere in
/// that range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spine {
    pub o: Pt,
    pub u: Pt,
    pub v: Pt,
    pub c: f64,
    pub tmin: f64,
    pub tmax: f64,
}

impl Spine {
    /// The point of the spine's line at `t`.
    pub fn point(&self, t: f64) -> Pt {
        at(self.o, self.u, self.v, self.c, t)
    }
    /// Where the trunk joins for a requested point `p`: `p` projected onto the spine and kept
    /// within the cores' range; `None` for a point that is not finite.
    pub fn join_for(&self, p: Pt) -> Option<Pt> {
        let t = dot(sub(p, self.o), self.v);
        t.is_finite().then(|| self.point(t.clamp(self.tmin, self.tmax)))
    }
    /// The default join: the middle of the cores' range.
    pub fn middle(&self) -> Pt {
        self.point(self.tmin + 0.5 * (self.tmax - self.tmin))
    }
    /// Distance from `p` to the spine segment.
    fn distance(&self, p: Pt) -> f64 {
        let (a, t) = (dot(sub(p, self.o), self.u), dot(sub(p, self.o), self.v));
        let dt = if t < self.tmin {
            self.tmin - t
        } else if t > self.tmax {
            t - self.tmax
        } else {
            0.0
        };
        (a - self.c).hypot(dt)
    }
}

/// A fanned end: its junction J, the trunk's outward direction (`u`: away from the tails), its
/// spine and its parts.
struct FannedEnd {
    junction: Pt,
    outward: Pt,
    parts: Vec<Part>,
}

/// Labels of one core at its tail start.
struct Labels {
    core: Option<String>,
    wire: Option<String>,
    core_w: f64,
    wire_w: f64,
}

/// Everything one fanned end needs before its join is known.
struct Frame {
    spine: Spine,
    t: Vec<f64>,
    rho: f64,
    labels: Vec<Labels>,
    /// The text height the labels are laid out for ([`label_height`]).
    h: f64,
    /// Whether the core labels read across their cores: upright cores with room between them for the widest.
    across: bool,
    /// How much of the tails the core labels take.
    core_room: f64,
    /// The length of the tails, and the shortest that holds their labels.
    tail: f64,
    least_tail: f64,
}

impl Frame {
    /// Tails shorter by `by`, the spine that much nearer the ends.
    fn shorten(&mut self, by: f64) {
        self.tail -= by;
        self.spine.c -= by;
    }
    /// How far the tails can be shortened.
    fn spare(&self) -> f64 {
        (self.tail - self.least_tail).max(0.0)
    }
}

/// The frame of one fanned end. `ends`: each member's end on this side.
#[allow(clippy::too_many_arguments)]
fn frame(
    doc: &Document, members: &[Member], reference: usize, side: usize, ends: &[Pt], tol: f64, measure: &dyn Fn(&str) -> f64,
    look: &dyn ecad_model::look::Look,
) -> Option<Frame> {
    let g = LABEL_GAP;
    let h = label_height(doc, look);
    let o = *ends.get(reference)?;
    let rpath = &members.get(reference)?.path;
    let u = if side == 0 { leaving(rpath.iter().copied(), tol)? } else { leaving(rpath.iter().rev().copied(), tol)? };
    let v = rot90(u);
    let a: Vec<f64> = ends.iter().map(|e| dot(sub(*e, o), u)).collect();
    let t: Vec<f64> = ends.iter().map(|e| dot(sub(*e, o), v)).collect();
    if a.iter().chain(t.iter()).any(|x| !x.is_finite()) {
        return None;
    }
    // Pitch and bend radius.
    let mut sorted = t.clone();
    sorted.sort_by(f64::total_cmp);
    let pitch = sorted.windows(2).filter_map(|w| w.first().zip(w.get(1)).map(|(x, y)| y - x)).filter(|d| *d > tol).fold(f64::INFINITY, f64::min);
    let rho = BEND_RADIUS.min(pitch / 2.0);
    // Labels and tail length.
    let labels: Vec<Labels> = members
        .iter()
        .map(|m| {
            let core = m.core.as_deref().filter(|c| !c.trim().is_empty()).map(|c| shorten(c, MAX_CORE_CHARS));
            // A wire's name in the fan: its number when a person fixed it (a name given by hand).
            let wire = m
                .position
                .wire()
                .filter(|w| doc.wires().get(w).is_some_and(|x| x.number_fixed()))
                .and_then(|w| ecad_model::connectivity::wiring::own_number(doc, w))
                .map(|t| shorten(t, MAX_SHOWN_CHARS));
            let core_w = core.as_deref().map_or(0.0, measure) * h;
            let wire_w = wire.as_deref().map_or(0.0, measure) * h;
            Labels { core, wire, core_w, wire_w }
        })
        .collect();
    let wc = labels.iter().map(|l| l.core_w).fold(0.0, f64::max);
    let ww = labels.iter().map(|l| l.wire_w).fold(0.0, f64::max);
    let across = u.y.abs() > 0.5 && wc + 2.0 * CORE_LABEL_ROOM <= pitch;
    let core_room = if across && wc > 0.0 { h } else { wc };
    let between = if ww > 0.0 { label_spacing(h) + ww } else { 0.0 };
    let least_tail = g + core_room + between + g;
    let tail = TAIL_MIN.max(least_tail);
    let amax = a.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let c = amax + tail + rho;
    let (tmin, tmax) = (sorted.first().copied()?, sorted.last().copied()?);
    let spine = Spine { o, u, v, c, tmin, tmax };
    (c.is_finite() && spine.middle().is_finite()).then_some(Frame { spine, t, rho, labels, h, across, core_room, tail, least_tail })
}

/// Shortens the tails of the `frames` until there is room between their spines for the label box, `size` wide and high,
/// with the trunk on each side of it: a cable whose ends are near each other. `attach`: where the trunk meets the
/// reference end that stops the other end. False when the two spines still meet: the fan has no room at all.
fn make_room(frames: &mut [Option<Frame>; 2], attach: [Option<Pt>; 2], size: (f64, f64)) -> bool {
    let along = |u: Pt| if u.x.abs() > 0.5 { size.0 } else { size.1 };
    match (frames, attach) {
        ([Some(a), Some(b)], _) => {
            let u = a.spine.u;
            if !u.near(mul(b.spine.u, -1.0), 1e-9) {
                return true;
            }
            let between = |a: &Frame, b: &Frame| dot(sub(b.spine.middle(), a.spine.middle()), u);
            let short = along(u) + 2.0 * TRUNK_SHOWN - between(a, b);
            if short > 0.0 {
                let (x, y) = (a.spare(), b.spare());
                let of_a = (short / 2.0).max(short - y).min(x);
                a.shorten(of_a);
                b.shorten((short - of_a).min(y));
            }
            between(a, b) > 0.0
        }
        ([Some(f), None], [_, Some(m)]) | ([None, Some(f)], [Some(m), _]) => {
            let short = along(f.spine.u) + 2.0 * TRUNK_SHOWN - dot(sub(m, f.spine.middle()), f.spine.u);
            f.shorten(short.clamp(0.0, f.spare()));
            true
        }
        _ => true,
    }
}

/// One fanned end joined at `join` (a point on its spine; with the
/// owner's movable join). Each core bends from the spine towards its tail, away from the join;
/// a core level with the join leaves the spine straight.
fn fan_end(f: &Frame, members: &[Member], ends: &[Pt], join: Pt, tol: f64) -> Option<FannedEnd> {
    let g = LABEL_GAP;
    let h = f.h;
    let Spine { o, u, v, c, .. } = f.spine;
    let tj = dot(sub(join, o), v);
    if !tj.is_finite() {
        return None;
    }
    let mut parts = Vec::new();
    let (mut lo, mut hi) = (tj, tj);
    let r = mul(u, -1.0);
    for (i, m) in members.iter().enumerate() {
        let (Some(e), Some(ti), Some(l)) = (ends.get(i), f.t.get(i), f.labels.get(i)) else { continue };
        // Towards the join along the spine (+1 above the core, -1 below), and the bend radius.
        let s = if tj >= *ti { 1.0 } else { -1.0 };
        let rad = f.rho.min((tj - ti).abs());
        let bend = rad > tol;
        let start = if bend { at(o, u, v, c - rad, *ti) } else { at(o, u, v, c, *ti) };
        let on_spine = if bend { *ti + s * rad } else { *ti };
        lo = lo.min(on_spine);
        hi = hi.max(on_spine);
        if bend {
            let centre = at(o, u, v, c - rad, *ti + s * rad);
            let (a1, a2) = (angle(u), angle(mul(v, -s)));
            let (s0, s1) = if cross(u, mul(v, -s)) > 0.0 { (a1, a2) } else { (a2, a1) };
            parts.push(Part::new(Role::Bend, Shape::Arc { center: centre, radius: rad, start: s0, end: s1 }, Weight::Wire).of_core(m.position));
        }
        // The labels of all the cores stand in one line, past the longest bend, wherever each core's own bend starts.
        let level = |a: f64| at(o, u, v, c - f.rho - a, *ti);
        let on_core = level(g + f.core_room / 2.0);
        let flat = r.x.abs() > 0.5 || f.across;
        let (lift, half) = (0.3 * h, l.core_w / 2.0);
        // The gap in the tail round the core's label, which stands on it.
        let gap = l.core.is_some().then(|| {
            let (x, y) = if flat { (half, h / 2.0) } else { (h / 2.0, half) };
            let room = Pt::new(x + CORE_LABEL_ROOM, y + CORE_LABEL_ROOM);
            (sub(on_core, room), add(on_core, room))
        });
        if !start.near(*e, tol) {
            let tail = vec![start, *e];
            let pieces = match gap {
                Some((lo, hi)) => clip_outside(&tail, lo, hi, tol),
                None => vec![tail],
            };
            parts.extend(
                pieces.into_iter().map(|points| Part::new(Role::Tail, Shape::Path { points, closed: false }, Weight::Wire).of_core(m.position)),
            );
        }
        // Read left to right or bottom to top.
        let core_at = if flat { add(on_core, Pt::new(-half, -h / 2.0)) } else { add(on_core, Pt::new(h / 2.0, -half)) };
        let wire_from = level(if f.core_room > 0.0 { g + f.core_room + label_spacing(h) } else { g });
        let (wire_at, rotation) = if r.x > 0.5 {
            (add(wire_from, Pt::new(0.0, lift)), 0.0)
        } else if r.x < -0.5 {
            (add(wire_from, Pt::new(-l.wire_w, lift)), 0.0)
        } else if r.y > 0.5 {
            (add(wire_from, Pt::new(-lift, 0.0)), std::f64::consts::FRAC_PI_2)
        } else {
            (add(wire_from, Pt::new(-lift, -l.wire_w)), std::f64::consts::FRAC_PI_2)
        };
        if let Some(text) = &l.core {
            let rotation = if flat { 0.0 } else { std::f64::consts::FRAC_PI_2 };
            parts.push(Part::new(Role::CoreLabel, Shape::Text { at: core_at, rotation, value: text.clone() }, Weight::Text).of_core(m.position));
        }
        if let Some(text) = &l.wire {
            parts.push(Part::new(Role::WireNumber, Shape::Text { at: wire_at, rotation, value: text.clone() }, Weight::Text).of_core(m.position));
        }
    }
    let junction = at(o, u, v, c, tj);
    if hi - lo > tol {
        parts.insert(0, Part::new(Role::Spine, Shape::Path { points: vec![at(o, u, v, c, lo), at(o, u, v, c, hi)], closed: false }, Weight::Cable));
    }
    if !junction.is_finite() || parts.iter().any(|p| !shape_finite(&p.shape)) {
        return None;
    }
    Some(FannedEnd { junction, outward: u, parts })
}

fn shape_finite(s: &Shape) -> bool {
    match s {
        Shape::Path { points, .. } => points.iter().all(|p| p.is_finite()),
        Shape::Arc { center, radius, start, end } => center.is_finite() && radius.is_finite() && start.is_finite() && end.is_finite(),
        Shape::Text { at, rotation, .. } => at.is_finite() && rotation.is_finite(),
    }
}

/// The trunk between two fanned ends.
fn trunk_between(a: &FannedEnd, b: &FannedEnd, tol: f64) -> Vec<Pt> {
    let (j0, d0, j1, d1) = (a.junction, a.outward, b.junction, b.outward);
    let same = |p: Pt, q: Pt| p.near(q, 1e-9);
    if same(d0, d1) {
        let (w0, w1) = (dot(j0, d0), dot(j1, d0));
        let w = w0.max(w1);
        vec![j0, add(j0, mul(d0, w - w0)), add(j1, mul(d0, w - w1)), j1]
    } else if same(d0, mul(d1, -1.0)) {
        if dot(sub(j1, j0), d0) > tol {
            let mid = 0.5 * (dot(j0, d0) + dot(j1, d0));
            vec![j0, add(j0, mul(d0, mid - dot(j0, d0))), add(j1, mul(d0, mid - dot(j1, d0))), j1]
        } else {
            vec![j0, j1]
        }
    } else {
        let corner = if d0.x.abs() > 0.5 { Pt::new(j1.x, j0.y) } else { Pt::new(j0.x, j1.y) };
        if dot(sub(corner, j0), d0) > tol && dot(sub(corner, j1), d1) > tol { vec![j0, corner, j1] } else { vec![j0, j1] }
    }
}

/// The trunk from a fanned end to a reference end's attach point `m`: out from the junction
/// half-way, across to the attach point's row (or column), then on to it.
fn trunk_to_marker(a: &FannedEnd, m: Pt, tol: f64) -> Vec<Pt> {
    let w = dot(sub(m, a.junction), a.outward);
    if w > tol {
        let p1 = add(a.junction, mul(a.outward, 0.5 * w));
        let p2 = add(p1, mul(sub(m, add(a.junction, mul(a.outward, w))), 1.0));
        vec![a.junction, p1, p2, m]
    } else {
        vec![a.junction, m]
    }
}

/// What the label box on a cable's trunk says, and its size.
struct BoxText {
    /// Each line with its width.
    lines: Vec<(String, f64)>,
    width: f64,
    height: f64,
    h: f64,
}

impl BoxText {
    fn new(doc: &Document, cable: CableId, measure: &dyn Fn(&str) -> f64, look: &dyn ecad_model::look::Look) -> BoxText {
        let tag = doc.cables().get(&cable).and_then(|c| c.tag()).map(|t| shorten(t, MAX_SHOWN_CHARS));
        let kind = crate::cables::kind_words(doc, cable).map(|w| shorten(&w, MAX_SHOWN_CHARS));
        let h = label_height(doc, look);
        let lines: Vec<(String, f64)> =
            std::iter::once(tag.unwrap_or_else(|| "?".to_string())).chain(kind).map(|l| (measure(&l) * h, l)).map(|(w, l)| (l, w)).collect();
        let width = lines.iter().map(|(_, w)| *w).fold(0.0, f64::max) + 2.0 * box_pad(h);
        let height = (lines.len().saturating_sub(1)) as f64 * box_line_pitch(h) + h + 2.0 * box_pad(h);
        BoxText { lines, width, height, h }
    }
}

/// The centre of a label box `size` wide and high where the spines of the cable's two ends leave no room for it between
/// them: beside the trunk, past the ends of both spines (right of an upright cable, above a level one). None where the box
/// has room on the trunk.
fn box_beside(a: &Spine, b: &Spine, size: (f64, f64)) -> Option<Pt> {
    let level = a.u.x.abs() > 0.5;
    let (from, to) = (a.middle(), b.middle());
    let (between, long) = if level { ((to.x - from.x).abs(), size.0) } else { ((to.y - from.y).abs(), size.1) };
    if !a.u.near(mul(b.u, -1.0), 1e-9) || between > long + 2.0 * LABEL_GAP {
        return None;
    }
    let tips = [a.point(a.tmin), a.point(a.tmax), b.point(b.tmin), b.point(b.tmax)];
    let furthest = |of: fn(&Pt) -> f64| tips.iter().map(of).fold(f64::NEG_INFINITY, f64::max) + 2.0 * LABEL_GAP;
    let middle = mul(add(from, to), 0.5);
    Some(if level { Pt::new(middle.x, furthest(|p| p.y) + size.1 / 2.0) } else { Pt::new(furthest(|p| p.x) + size.0 / 2.0, middle.y) })
}

/// The label box, centred on the longest straight of the trunk or `beside` it, and the trunk clipped by it.
fn label_box(text: BoxText, trunk: &[Pt], beside: Option<Pt>, tol: f64) -> Vec<Part> {
    let BoxText { lines, width, height, h } = text;
    // Centred on the midpoint of the trunk's longest segment (the first on a tie).
    let mut best: Option<(f64, Pt)> = None;
    for w in trunk.windows(2) {
        let (Some(a), Some(b)) = (w.first(), w.get(1)) else { continue };
        let len = a.dist(*b);
        if best.is_none_or(|(l, _)| len > l) {
            best = Some((len, mul(add(*a, *b), 0.5)));
        }
    }
    let Some(centre) = beside.or(best.map(|(_, c)| c)).or_else(|| trunk.first().copied()) else { return Vec::new() };
    let lo = Pt::new(centre.x - width / 2.0, centre.y - height / 2.0);
    let hi = Pt::new(centre.x + width / 2.0, centre.y + height / 2.0);
    let mut parts: Vec<Part> = clip_outside(trunk, lo, hi, tol)
        .into_iter()
        .map(|p| Part::new(Role::Trunk, Shape::Path { points: p, closed: false }, Weight::Cable))
        .collect();
    parts.push(Part::new(Role::LabelBox, Shape::Path { points: vec![lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)], closed: true }, Weight::Wire));
    for (i, (line, w)) in lines.into_iter().enumerate() {
        let baseline = hi.y - box_pad(h) - h - i as f64 * box_line_pitch(h);
        parts.push(Part::new(Role::BoxText, Shape::Text { at: Pt::new(centre.x - w / 2.0, baseline), rotation: 0.0, value: line }, Weight::Text));
    }
    parts
}

/// Core labels just past where each of `slashes` meets the cores it shows.
fn slash_labels(doc: &Document, slashes: &[ShownSlash], cable: CableId, look: &dyn ecad_model::look::Look) -> Vec<Part> {
    let Some(c) = doc.cables().get(&cable) else { return Vec::new() };
    // A drain core shows the drain label where its core label goes.
    let drain = crate::defaults::wires::drain_label(doc);
    let core_of: BTreeMap<CorePosition, String> = c
        .cores
        .iter()
        .filter_map(|m| {
            let text = if m.is_drain() { Some(drain.as_str()) } else { m.label_str().filter(|x| !x.trim().is_empty()) };
            text.map(|x| (key(m.position), shorten(x, MAX_CORE_CHARS)))
        })
        .collect();
    labels_at(slashes, &core_of, label_height(doc, look))
}

/// The labels `core_of`, `h` high, just past where each of `slashes` meets their cores.
fn labels_at(slashes: &[ShownSlash], core_of: &BTreeMap<CorePosition, String>, h: f64) -> Vec<Part> {
    let mut out = Vec::new();
    if core_of.is_empty() {
        return out;
    }
    for (w, p, dir) in slashes.iter().flat_map(|s| s.crossings.iter().copied()) {
        let Some(text) = core_of.get(&key(w)) else { continue };
        let len = dir.x.hypot(dir.y);
        if !(len.is_finite() && len > 0.0 && p.is_finite()) {
            continue;
        }
        let mut d = mul(dir, 1.0 / len);
        if d.x < -1e-12 || (d.x.abs() <= 1e-12 && d.y < 0.0) {
            d = mul(d, -1.0);
        }
        let n = rot90(d);
        let at = add(p, add(mul(d, 0.5 * h), mul(n, 0.3 * h)));
        out.push(Part::new(Role::CoreAtSlash, Shape::Text { at, rotation: angle(d), value: text.clone() }, Weight::Text).of_core(w));
    }
    out
}

/// The longest type drawn under a slash's tag.
const MAX_SLASH_TYPE_CHARS: usize = 64;

/// The cable's tag, with what it is under it ([`crate::cables::kind_words`]), its length and where its shield is
/// earthed, beside each slash's right-hand
/// end, upright, at the label height, moved past the cores it would be drawn over ([`clear_of_cores`]).
fn slash_tag(
    doc: &Document, slashes: &[ShownSlash], cable: CableId, labels: &[Part], measure: &dyn Fn(&str) -> f64, look: &dyn ecad_model::look::Look,
) -> Vec<Part> {
    let Some(c) = doc.cables().get(&cable) else { return Vec::new() };
    let Some(tag) = c.tag_shown() else { return Vec::new() };
    let kind = crate::cables::kind_words(doc, cable).filter(|_| crate::defaults::wires::slash_type(doc));
    let length = || crate::cables::read(doc, cable, crate::cables::CableField::Length).as_deref().and_then(crate::cables::length_of);
    let mut lines = tag_lines(doc, tag, kind, &length);
    lines.extend(crate::cables::shields::earthed_lines(doc, cable));
    lines_at(slashes, &lines, labels, measure, label_height(doc, look))
}

/// The tag of a cable, what it is and its length, as they stand under each other at its slash.
fn tag_lines(doc: &Document, tag: String, kind: Option<String>, length: &dyn Fn() -> Option<f64>) -> Vec<String> {
    let length = (crate::defaults::wires::slash_length(doc) == crate::defaults::wires::SlashLength::Show)
        .then(length)
        .flatten()
        .map(|m| format!("LEN = {}m", crate::cables::marks::metres(m)));
    [Some(tag), kind.map(|k| shorten(&k, MAX_SLASH_TYPE_CHARS)), length].into_iter().flatten().collect()
}

/// `lines`, `h` high, beside each slash's right-hand end, past the cores and their `labels`.
fn lines_at(slashes: &[ShownSlash], lines: &[String], labels: &[Part], measure: &dyn Fn(&str) -> f64, h: f64) -> Vec<Part> {
    let mut out = Vec::new();
    let below = lines.len().saturating_sub(1) as f64 * box_line_pitch(h);
    for slash in slashes {
        let (a, b) = (slash.from, slash.to);
        let (end, other) = if (b.x, b.y) >= (a.x, a.y) { (b, a) } else { (a, b) };
        if !end.is_finite() {
            continue;
        }
        let at = Pt::new(end.x + 0.5 * h, end.y + 0.2 * h);
        let lift = clear_of_cores(slash, labels, (at.x, at.y - below, at.y + h), end.y >= other.y, measure, h);
        for (i, line) in lines.iter().enumerate() {
            let at = Pt::new(at.x, at.y + lift - i as f64 * box_line_pitch(h));
            out.push(Part::new(Role::TagAtSlash, Shape::Text { at, rotation: 0.0, value: line.clone() }, Weight::Text));
        }
    }
    out
}

/// The texts at the slash of a cable that is not made yet, as they are drawn once it is: `tag`, what it is and its length
/// at the end of `slash`, and `cores`, each crossed core's label.
pub(crate) fn before_it_is_made(
    doc: &Document, slash: &ShownSlash, cores: &BTreeMap<CorePosition, String>, tag: String, kind: Option<String>, length: Option<f64>,
    measure: &dyn Fn(&str) -> f64, look: &dyn ecad_model::look::Look,
) -> Vec<Part> {
    let (slashes, h) = (std::slice::from_ref(slash), label_height(doc, look));
    let cores = cores.iter().map(|(at, l)| (key(*at), shorten(l, MAX_CORE_CHARS))).collect();
    let mut parts = labels_at(slashes, &cores, h);
    let kind = kind.filter(|_| crate::defaults::wires::slash_type(doc));
    let texts = lines_at(slashes, &tag_lines(doc, tag, kind, &|| length), &parts, measure, h);
    parts.extend(texts);
    parts.retain(|p| shape_finite(&p.shape));
    parts
}

/// How far up (`up`: the slash ends above its cores), else down, the texts at a slash's end move so that they are not
/// drawn over a core running past them or its label: 0 where they are clear. `block` is their left edge, bottom and top.
fn clear_of_cores(slash: &ShownSlash, labels: &[Part], block: (f64, f64, f64), up: bool, measure: &dyn Fn(&str) -> f64, h: f64) -> f64 {
    let (left, bottom, top) = block;
    let gap = 0.3 * h;
    // Each core that runs past them, and each label that reaches as far as them, from its bottom to its top.
    let mut taken: Vec<(f64, f64)> = slash.crossings.iter().filter(|(_, _, d)| d.x.abs() > d.y.abs()).map(|(_, p, _)| (p.y, p.y)).collect();
    taken.extend(labels.iter().filter_map(|l| match &l.shape {
        Shape::Text { at, rotation, value } if rotation.abs() < 0.1 && at.x + measure(value) * h > left => Some((at.y, at.y + h)),
        _ => None,
    }));
    taken.retain(|(lo, hi)| lo.is_finite() && hi.is_finite());
    taken.sort_by(|a, b| if up { a.0.total_cmp(&b.0) } else { b.1.total_cmp(&a.1) });
    taken.into_iter().fold(0.0, |lift, (lo, hi)| {
        if hi + gap <= bottom + lift || lo - gap >= top + lift {
            lift
        } else if up {
            hi + gap - bottom
        } else {
            lo - gap - top
        }
    })
}

/// A cable drawn as text shows its length (`LEN = 1m`, from its typed length) once a page, beside the line of its first
/// core drawn there: on the other side of the wire from the core line, at the middle of its longest segment, reading the
/// same way, or at the place a person gave it on any of its cores ([`ecad_model::Route::length_at`]). None while it has no length of its own, while the project's Cable length is hidden, or while the cable's
/// own length text is hidden (`showtext` kind `cable_length` at the cable).
fn length_beside(
    doc: &Document, cable: CableId, members: &[Member], measure: &dyn Fn(&str) -> f64, look: &dyn ecad_model::look::Look,
) -> Option<Part> {
    if crate::defaults::wires::cable_form(doc, cable) != ecad_model::CableForm::Text
        || crate::defaults::wires::slash_length(doc) != crate::defaults::wires::SlashLength::Show
        || look.shown(doc, ecad_model::look::TextTarget::cable(cable), TextKind::CableLength) == ecad_model::look::Shown::Off
    {
        return None;
    }
    let m = crate::cables::read(doc, cable, crate::cables::CableField::Length).as_deref().and_then(crate::cables::length_of)?;
    let (on, a, b, mid) = length_line(doc, members)?;
    let theta = crate::wires::labels::reading_angle(a, b);
    let (d, n) = (Pt::new(theta.cos(), theta.sin()), Pt::new(-theta.sin(), theta.cos()));
    let value = format!("LEN = {}m", crate::cables::marks::metres(m));
    let h = look.text_style(doc, TextKind::CableLength).height;
    let w = measure(&value) * h;
    // The core line sits above the wire (its gap); this text's baseline is a gap and a text height below it.
    let off = -(crate::wires::gap(h) + h);
    let at = Pt::new(mid.x - d.x * w / 2.0 + n.x * off, mid.y - d.y * w / 2.0 + n.y * off);
    Some(Part::new(Role::LengthBeside, Shape::Text { at, rotation: theta, value }, Weight::Text).of_core(on.position))
}

/// The core line a cable's length stands beside, the segment of it and the point there: where a person placed it, else
/// the middle of the longest segment of the first core.
fn length_line<'m>(doc: &Document, members: &'m [Member]) -> Option<(&'m Member, Pt, Pt, Pt)> {
    let placed = members.iter().find_map(|m| {
        let route = doc.routes().get(&m.route?)?;
        route.point_at(route.length_at?).map(|(a, b, p)| (m, a, b, p))
    });
    placed.or_else(|| {
        let first = members.first()?;
        let (a, b) = crate::wires::labels::longest_segment(&first.path)?;
        Some((first, a, b, Pt::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)))
    })
}

/// Where the length of `cable`, drawn as text, stands along its core lines on `page`, and those lines. None while it
/// shows no length there.
pub fn length_place(doc: &Document, page: PageId, cable: CableId, look: &dyn ecad_model::look::Look) -> Option<(Pt, Vec<RouteId>)> {
    let members = members_of(doc, &PageIndex::new(doc, page), cable);
    length_beside(doc, cable, &members, &|_| 0.0, look)?;
    let (_, _, _, at) = length_line(doc, &members)?;
    Some((at, members.iter().filter_map(|m| m.route).collect()))
}

/// The cores of `cable` with a line on the page, in core order, each once.
fn members_of(doc: &Document, idx: &PageIndex<'_>, cable: CableId) -> Vec<Member> {
    let mut seen = BTreeSet::new();
    let cores = doc.cables().get(&cable).into_iter().flat_map(|c| &c.cores).filter(|m| seen.insert(key(m.position)));
    cores
        .filter_map(|m| {
            let path = idx.route(m.position).and_then(path_of)?;
            Some(Member { position: m.position, route: idx.route_id(m.position), core: m.label_str().map(str::to_string), path })
        })
        .collect()
}

/// `cable` on `page`: its fan when `fan` is asked for and can be drawn, else its traditional
/// computed parts (core labels at the slashes), with its reference ends in both views.
pub fn cable_on_page(
    doc: &Document, page: PageId, cable: CableId, fan: bool, tol: f64, measure: &dyn Fn(&str) -> f64, look: &dyn ecad_model::look::Look,
) -> CableDrawing {
    cable_in(doc, &PageIndex::new(doc, page), cable, fan, tol, measure, look)
}

/// [`cable_on_page`] with the page's [`PageIndex`] built once by the caller. Any part that is not
/// finite (a point near ±f64::MAX) is left out, in both views.
fn cable_in(
    doc: &Document, idx: &PageIndex<'_>, cable: CableId, fan: bool, tol: f64, measure: &dyn Fn(&str) -> f64, look: &dyn ecad_model::look::Look,
) -> CableDrawing {
    let mut out = cable_unfiltered(doc, idx, cable, fan, tol, measure, look);
    out.parts.retain(|p| shape_finite(&p.shape));
    out.quiet.retain(|p| p.is_finite());
    out
}

fn cable_unfiltered(
    doc: &Document, idx: &PageIndex<'_>, cable: CableId, fan: bool, tol: f64, measure: &dyn Fn(&str) -> f64, look: &dyn ecad_model::look::Look,
) -> CableDrawing {
    let tol = if tol.is_finite() && tol >= 0.0 { tol } else { 0.0 };
    if !doc.cables().contains_key(&cable) {
        return CableDrawing::default();
    }
    let members = members_of(doc, idx, cable);
    let markers = markers_of(doc, idx, cable, look);
    let sides = sides(&members);
    // Ends of each side and their centroids.
    let side_ends: [Vec<Pt>; 2] = match &sides {
        Some((_, s)) => [s.iter().map(|x| x.0).collect(), s.iter().map(|x| x.1).collect()],
        None => [Vec::new(), Vec::new()],
    };
    let cents = [centroid(&side_ends[0]), centroid(&side_ends[1])];
    // Which end each reference stops.
    let mut ends_of: BTreeMap<RepresentationId, MarkerEnd> = markers.iter().map(|m| (m.id, MarkerEnd::Extra)).collect();
    let mut stopped: [Option<usize>; 2] = [None, None];
    if let (Some(c0), Some(c1)) = (cents[0], cents[1]) {
        let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
        for (i, m) in markers.iter().enumerate() {
            pairs.push((m.centre().dist(c0), i, 0));
            pairs.push((m.centre().dist(c1), i, 1));
        }
        pairs.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)));
        if let Some((_, i, s)) = pairs.first().copied() {
            stopped[s] = Some(i);
            let other = 1 - s;
            let second = pairs.iter().find(|(_, j, t)| *j != i && *t == other).map(|(_, j, _)| *j);
            stopped[other] = second;
        }
        for (s, slot) in stopped.iter().enumerate() {
            if let Some(m) = slot.and_then(|i| markers.get(i)) {
                ends_of.insert(m.id, if s == 0 { MarkerEnd::A } else { MarkerEnd::B });
            }
        }
    }
    // Each marker's flag and attach point: pointing away from the wires that leave its point, the
    // flat side facing them (the same rule on every side).
    let flags: Vec<FlagShape> = markers.iter().map(Marker::shape).collect();
    let mut out = CableDrawing { markers: ends_of, ..CableDrawing::default() };
    let mut fanned: Option<(Vec<Part>, Vec<ItemId>, [Option<Spine>; 2])> = None;
    if fan {
        out.state = if members.len() < 2 { FanState::TooFew } else { FanState::Failed };
        if let Some((reference, _)) = &sides
            && members.len() >= 2
        {
            fanned = fan_parts(doc, idx, cable, &members, *reference, &side_ends, &stopped, &flags, tol, measure, look);
        }
    }
    match fanned {
        Some((parts, hidden, spines)) => {
            out.state = FanState::Drawn;
            out.spines = spines;
            out.parts = parts;
            out.hidden = hidden;
            // The members' ends at an end that stops at a reference.
            for (s, slot) in stopped.iter().enumerate() {
                if slot.is_none() {
                    continue;
                }
                for (m, e) in members.iter().zip(side_ends.get(s).into_iter().flatten()) {
                    let attached = m.route.and_then(|r| doc.routes().get(&r)).is_some_and(|x| {
                        let (a, b) = (m.path.first().copied(), m.path.last().copied());
                        let which = if a.is_some_and(|a| a.near(*e, tol)) {
                            0
                        } else if b.is_some_and(|b| b.near(*e, tol)) {
                            1
                        } else {
                            return false;
                        };
                        x.ends.get(which).is_some_and(|e| e.point().is_some())
                    });
                    if attached {
                        out.at_reference.extend(m.position.wire());
                    } else {
                        out.quiet.push(*e);
                    }
                }
            }
        }
        None => {
            let c = doc.cables().get(&cable);
            let slashes: Vec<ShownSlash> = c
                .into_iter()
                .flat_map(|c| {
                    idx.cable_reps(cable).iter().flat_map(|(_, r)| crate::cables::slash::shown_slashes(doc, c, r, |m| idx.core_prims(doc, m), tol))
                })
                .collect();
            out.parts = slash_labels(doc, &slashes, cable, look);
            let tags = slash_tag(doc, &slashes, cable, &out.parts, measure, look);
            out.parts.extend(tags);
            let reach = slashes.iter().flat_map(|s| &s.reach);
            out.parts.extend(reach.map(|(a, b)| Part::new(Role::SlashReach, Shape::Path { points: vec![*a, *b], closed: false }, Weight::Wire)));
            out.parts.extend(length_beside(doc, cable, &members, measure, look));
            let marks = crate::cables::marks::at_slashes(doc, idx, &slashes, cable, tol);
            out.parts.extend(marks.parts);
            out.bent = marks.bent;
        }
    }
    out.parts.extend(crate::cables::cable_marks::screen_joins(doc, idx, cable, crate::cables::marks::scale(doc)));
    // Stored fan joins are not drawn: the trunk shows where the cable joins.
    out.hidden.extend(idx.cable_reps(cable).iter().filter(|(_, r)| r.role == ecad_model::Role::FanAnchor).flat_map(|(_, r)| r.items.iter().copied()));
    let fanned = out.is_fan();
    for (m, flag) in markers.iter().zip(&flags) {
        // A core whose line stops short of the flag is carried on to it.
        for (core, end) in m.cores.iter().filter(|_| !fanned) {
            let to = flag.meets(*end, m.side);
            if !to.near(*end, tol) {
                out.parts.push(Part::new(Role::ToFlag, Shape::Path { points: vec![*end, to], closed: false }, Weight::Wire).of_core(*core));
            }
        }
        out.parts.push(Part::new(Role::Flag, Shape::Path { points: flag.outline.clone(), closed: true }, Weight::Wire).of_reference(m.id));
        let mut text =
            Part::new(Role::ReferenceText, Shape::Text { at: flag.text_at, rotation: 0.0, value: m.text.clone() }, Weight::Text).of_reference(m.id);
        text.color = m.orphan.then_some(ORPHAN_ACI);
        out.parts.push(text);
        if let Some(words) = crate::continuations::description_of(doc, m.id) {
            let kind = TextKind::ContinuationCaption;
            let (w, h) = (look.text_width(doc, kind, words), look.text_style(doc, kind).height);
            let at = flag.before(m.side, w, h, crate::continuations::text_gap(doc));
            let shape = Shape::Text { at, rotation: 0.0, value: words.to_string() };
            out.parts.push(Part::new(Role::ReferenceDescription, shape, Weight::Text).of_reference(m.id));
        }
    }
    // At each reference end (at most two per cable), the end of each
    // member route here that leaves for another page (the end nearer the reference point) shows
    // no loose-end square, in either view.
    for m in markers.iter().take(MAX_REFERENCES_PER_CABLE) {
        for mem in &members {
            // A loose line is on one page only.
            if mem.position.wire().is_none_or(|w| crate::references::cables::route_pages(doc, w).len() < 2) {
                continue;
            }
            let (Some(a), Some(b)) = (mem.path.first().copied(), mem.path.last().copied()) else { continue };
            let near = if a.dist(m.at) <= b.dist(m.at) { a } else { b };
            if near.is_finite() && !out.quiet.iter().any(|q| q.near(near, tol)) {
                out.quiet.push(near);
            }
        }
    }
    out
}

/// The fan's parts and hidden items, or `None` when it cannot be drawn.
#[allow(clippy::too_many_arguments)]
fn fan_parts(
    doc: &Document, idx: &PageIndex<'_>, cable: CableId, members: &[Member], reference: usize, side_ends: &[Vec<Pt>; 2],
    stopped: &[Option<usize>; 2], flags: &[FlagShape], tol: f64, measure: &dyn Fn(&str) -> f64, look: &dyn ecad_model::look::Look,
) -> Option<(Vec<Part>, Vec<ItemId>, [Option<Spine>; 2])> {
    let attach = |s: usize| stopped.get(s).copied().flatten().and_then(|i| flags.get(i)).map(|f| f.attach);
    let m = [attach(0), attach(1)];
    // Each fanned end's frame, then its stored join (if any), then its parts.
    let mut frames: [Option<Frame>; 2] = [None, None];
    for (s, slot) in frames.iter_mut().enumerate() {
        if m.get(s).copied().flatten().is_none() {
            *slot = Some(frame(doc, members, reference, s, side_ends.get(s)?, tol, measure, look)?);
        }
    }
    let text = BoxText::new(doc, cable, measure, look);
    if !make_room(&mut frames, m, (text.width, text.height)) {
        return None;
    }
    let spines = [frames[0].as_ref().map(|f| f.spine), frames[1].as_ref().map(|f| f.spine)];
    let beside = if let [Some(a), Some(b)] = &spines { box_beside(a, b, (text.width, text.height)) } else { None };
    let joins = anchors_by_side(doc, idx, cable, &spines);
    let mut fanned: [Option<FannedEnd>; 2] = [None, None];
    for (s, slot) in fanned.iter_mut().enumerate() {
        let Some(f) = frames.get(s).and_then(Option::as_ref) else { continue };
        let join = joins.get(s).copied().flatten().and_then(|(_, _, p)| f.spine.join_for(p)).unwrap_or(f.spine.middle());
        *slot = Some(fan_end(f, members, side_ends.get(s)?, join, tol)?);
    }
    let trunk = match (&fanned[0], &fanned[1], m[0], m[1]) {
        (Some(a), Some(b), _, _) => trunk_between(a, b, tol),
        (Some(a), None, _, Some(mb)) => trunk_to_marker(a, mb, tol),
        (None, Some(b), Some(ma), _) => trunk_to_marker(b, ma, tol),
        (None, None, Some(ma), Some(mb)) => vec![ma, mb],
        _ => return None,
    };
    let trunk = tidy(trunk, tol);
    if trunk.iter().any(|p| !p.is_finite()) {
        return None;
    }
    let mut parts = label_box(text, &trunk, beside, tol);
    for f in fanned.iter_mut().flatten() {
        parts.append(&mut f.parts);
    }
    if parts.iter().any(|p| !shape_finite(&p.shape)) {
        return None;
    }
    // What the fan replaces: the members' routes here and the cable's slashes (not its reference
    // ends, which stay drawn).
    let mut hidden: Vec<ItemId> = Vec::new();
    for m in members {
        hidden.extend(m.route.into_iter().flat_map(|r| idx.route_reps(r)).flat_map(|r| r.items.iter().copied()));
    }
    hidden.extend(
        idx.cable_reps(cable)
            .iter()
            .filter(|(_, r)| r.role != ecad_model::Role::Reference && r.role != ecad_model::Role::FanAnchor)
            .flat_map(|(_, r)| r.items.iter().copied()),
    );
    Some((parts, hidden, spines))
}

/// The stored fan join of each fanned end: each `fan-anchor`
/// representation of `cable` on the page, with the point of its first Point item, goes to the
/// fanned end whose spine is nearest (one per end; the nearest pair first, then the other end).
/// Each entry: representation, item, point.
fn anchors_by_side(doc: &Document, idx: &PageIndex<'_>, cable: CableId, spines: &[Option<Spine>; 2]) -> [Option<(RepresentationId, ItemId, Pt)>; 2] {
    let found: Vec<(RepresentationId, ItemId, Pt)> = idx
        .cable_reps(cable)
        .iter()
        .filter(|(_, r)| r.role == ecad_model::Role::FanAnchor)
        .filter_map(|(id, r)| {
            r.items.iter().find_map(|i| match doc.items().get(i).map(|x| &x.kind) {
                Some(ItemKind::Primitive(Primitive::Point { at })) if at.is_finite() => Some((*id, *i, *at)),
                _ => None,
            })
        })
        .collect();
    let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
    for (i, (_, _, p)) in found.iter().enumerate() {
        for (s, spine) in spines.iter().enumerate() {
            if let Some(d) = spine.map(|sp| sp.distance(*p)).filter(|d| d.is_finite()) {
                pairs.push((d, i, s));
            }
        }
    }
    pairs.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)));
    let mut out: [Option<(RepresentationId, ItemId, Pt)>; 2] = [None, None];
    let mut used = BTreeSet::new();
    for (_, i, s) in pairs {
        if used.contains(&i) || out.get(s).is_some_and(Option::is_some) {
            continue;
        }
        if let (Some(slot), Some(a)) = (out.get_mut(s), found.get(i)) {
            *slot = Some(*a);
            used.insert(i);
        }
    }
    out
}

/// A fanned cable end on a page, for moving where the trunk joins it (`cablefan`).
#[derive(Debug, Clone, PartialEq)]
pub struct FanEnd {
    /// `A` (the reference member's first point) or `B`.
    pub end: MarkerEnd,
    pub spine: Spine,
    /// The stored join, when there is one: representation, item and stored point.
    pub anchor: Option<(RepresentationId, ItemId, Pt)>,
}

/// The fanned ends of `cable` on `page` as its fan would draw them (whatever its view): none when
/// the fan cannot be drawn there; an end that stops at a reference end has no spine.
pub fn fan_ends(
    doc: &Document, page: PageId, cable: CableId, tol: f64, measure: &dyn Fn(&str) -> f64, look: &dyn ecad_model::look::Look,
) -> Vec<FanEnd> {
    let tol = if tol.is_finite() && tol >= 0.0 { tol } else { 0.0 };
    let idx = PageIndex::new(doc, page);
    let drawing = cable_in(doc, &idx, cable, true, tol, measure, look);
    if drawing.state != FanState::Drawn {
        return Vec::new();
    }
    let spines = drawing.spines;
    let anchors = anchors_by_side(doc, &idx, cable, &spines);
    spines
        .iter()
        .enumerate()
        .filter_map(|(side, sp)| {
            sp.map(|spine| FanEnd { end: if side == 0 { MarkerEnd::A } else { MarkerEnd::B }, spine, anchor: anchors.get(side).copied().flatten() })
        })
        .collect()
}

/// Each cable's drawing on `page` as the page shows it ([`cables_on_page`]), and the items it is drawn instead of. A cable
/// drawn as text has no fan and no slash, with the slash's own texts and marks: its cores read their core lines instead
/// (`wires::labels`). `lines`: the wires the page's lines stand for, read once for the page.
pub fn cables_drawn(
    doc: &Document, lines: &crate::wires::routes::LineWires<'_>, page: PageId, fan: &BTreeSet<CableId>, tol: f64, measure: &dyn Fn(&str) -> f64,
    look: &dyn ecad_model::look::Look,
) -> (BTreeMap<CableId, CableDrawing>, BTreeSet<ItemId>) {
    let idx = PageIndex::with(doc, lines, page);
    let shown = idx.shown(doc);
    let as_text: BTreeSet<CableId> =
        shown.iter().copied().filter(|k| crate::defaults::wires::cable_form(doc, *k) == ecad_model::CableForm::Text).collect();
    let fan: BTreeSet<CableId> = fan.difference(&as_text).copied().collect();
    let mut drawn = cables_in(doc, &idx, shown, &fan, tol, measure, look);
    for (_, d) in drawn.iter_mut().filter(|(k, _)| as_text.contains(k)) {
        d.parts.retain(|part| !matches!(part.role, Role::CoreAtSlash | Role::TagAtSlash | Role::Shield | Role::Drain | Role::SlashReach));
    }
    let mut hidden: BTreeSet<ItemId> = drawn.values().flat_map(|d| d.hidden.iter().copied()).collect();
    hidden.extend(as_text.iter().flat_map(|k| crate::cables::slash::slashes_of(doc, page, *k)).map(|(i, _, _)| i));
    (drawn, hidden)
}

/// Every cable's computed drawing on `page` (cables in `fan` drawn as fans where they can be),
/// leaving out cables with nothing computed there.
pub fn cables_on_page(
    doc: &Document, lines: &crate::wires::routes::LineWires<'_>, page: PageId, fan: &BTreeSet<CableId>, tol: f64, measure: &dyn Fn(&str) -> f64,
    look: &dyn ecad_model::look::Look,
) -> BTreeMap<CableId, CableDrawing> {
    let idx = PageIndex::with(doc, lines, page);
    let shown = idx.shown(doc);
    cables_in(doc, &idx, shown, fan, tol, measure, look)
}

/// [`cables_on_page`] of the page `idx` is of, for the cables `shown` on it.
fn cables_in(
    doc: &Document, idx: &PageIndex<'_>, shown: BTreeSet<CableId>, fan: &BTreeSet<CableId>, tol: f64, measure: &dyn Fn(&str) -> f64,
    look: &dyn ecad_model::look::Look,
) -> BTreeMap<CableId, CableDrawing> {
    shown
        .into_iter()
        .map(|k| (k, cable_in(doc, idx, k, fan.contains(&k), tol, measure, look)))
        .filter(|(_, d)| !d.parts.is_empty() || !d.hidden.is_empty())
        .collect()
}

/// What one page shows, indexed once per projection: each cable core's line on the
/// page (the route running straight between its two points, else the first route carrying it, as
/// [`crate::wires::routes::route_of_wire_on`] picks it), the lines carrying it and their representations,
/// and each cable's representations. Every cable is then drawn without scanning the whole
/// document again.
pub(crate) struct PageIndex<'a> {
    routes: BTreeMap<CorePosition, (RouteId, &'a Primitive)>,
    prims: BTreeMap<CorePosition, Vec<&'a Primitive>>,
    items: BTreeMap<CorePosition, Vec<(ItemId, &'a Primitive)>>,
    lines: BTreeMap<RouteId, Vec<&'a ecad_model::Representation>>,
    cables: BTreeMap<CableId, Vec<(RepresentationId, &'a ecad_model::Representation)>>,
    references: OnceCell<BTreeMap<RepresentationId, CableReference>>,
}

impl<'a> PageIndex<'a> {
    /// One pass over the representations on `page` (through the page index).
    pub(crate) fn new(doc: &'a Document, page: PageId) -> PageIndex<'a> {
        PageIndex::with(doc, &crate::wires::routes::LineWires::new(doc), page)
    }

    /// [`PageIndex::new`] with the wires of the page's lines read by the caller.
    fn with(doc: &'a Document, lines: &crate::wires::routes::LineWires<'_>, page: PageId) -> PageIndex<'a> {
        let mut idx = PageIndex {
            routes: BTreeMap::new(),
            prims: BTreeMap::new(),
            items: BTreeMap::new(),
            lines: BTreeMap::new(),
            cables: BTreeMap::new(),
            references: OnceCell::new(),
        };
        for (id, r) in doc.representations_on(page) {
            match r.subject {
                Subject::Route(x) => {
                    let prim = |i: &ItemId| match doc.items().get(i).map(|x| &x.kind) {
                        Some(ItemKind::Primitive(p)) => Some(p),
                        _ => None,
                    };
                    let route = doc.routes().get(&x);
                    idx.lines.entry(x).or_default().push(r);
                    for w in lines.cores(x) {
                        let at = CorePosition::Wire(w);
                        idx.prims.entry(at).or_default().extend(r.items.iter().filter_map(prim));
                        idx.items.entry(at).or_default().extend(r.items.iter().filter_map(|i| Some((*i, prim(i)?))));
                        let Some(p) = r.items.first().and_then(prim).filter(|p| p.path_ends().is_some()) else { continue };
                        // The core's own line wins, then one running straight between the wire's two points.
                        let own = |r: RouteId| doc.cores_along(r).any(|(_, _, o)| o == w);
                        if idx.routes.get(&at).is_some_and(|(r, _)| own(*r)) {
                            continue;
                        }
                        let direct =
                            route.zip(doc.wires().get(&w)).is_some_and(|(x, c)| c.ends.iter().all(|t| x.ends.contains(&RouteEnd::Point(*t))));
                        if own(x) || direct || !idx.routes.contains_key(&at) {
                            idx.routes.insert(at, (x, p));
                        }
                    }
                    // A loose line (no wire yet) carries its cores itself.
                    let at = key(CorePosition::Route { route: x, landed: None });
                    if !doc.cables_on_route(x).is_empty() && ecad_model::connectivity::wire_order::core_position(doc, x).route().is_some() {
                        idx.prims.entry(at).or_default().extend(r.items.iter().filter_map(prim));
                        idx.items.entry(at).or_default().extend(r.items.iter().filter_map(|i| Some((*i, prim(i)?))));
                        if let Some(p) = r.items.first().and_then(prim).filter(|p| p.path_ends().is_some()) {
                            idx.routes.entry(at).or_insert((x, p));
                        }
                    }
                }
                Subject::Wire(_) | Subject::Device(_) | Subject::Aid(_) => {}
                Subject::Cable(k) => idx.cables.entry(k).or_default().push((id, r)),
            }
        }
        idx
    }
    /// The cables shown on the page: those with a representation there, or a core routed there.
    fn shown(&self, doc: &Document) -> BTreeSet<CableId> {
        let mut shown: BTreeSet<CableId> = self.cables.keys().copied().collect();
        for at in self.routes.keys() {
            match *at {
                CorePosition::Wire(w) => shown.extend(doc.cables_of(w)),
                CorePosition::Route { route, .. } => shown.extend(doc.cables_on_route(route)),
                CorePosition::Unplaced => {}
            }
        }
        shown
    }
    /// What reference end `id` of a cable on the page says. The page's references are worked out together, when the first
    /// is asked for.
    fn reference(&self, doc: &Document, id: RepresentationId) -> Option<&CableReference> {
        let of_page = || {
            let on_page = self.cables.iter().filter(|(_, reps)| reps.iter().any(|(_, r)| crate::references::cables::is_reference(r)));
            let cables: BTreeSet<CableId> = on_page.map(|(k, _)| *k).collect();
            cable_references_of(doc, &cables).into_iter().map(|r| (r.reference, r)).collect()
        };
        self.references.get_or_init(of_page).get(&id)
    }
    fn route(&self, w: CorePosition) -> Option<&'a Primitive> {
        self.routes.get(&key(w)).map(|(_, p)| *p)
    }
    pub(crate) fn route_id(&self, w: CorePosition) -> Option<RouteId> {
        self.routes.get(&key(w)).map(|(r, _)| *r)
    }
    pub(crate) fn route_prims(&self, w: CorePosition) -> &[&'a Primitive] {
        self.prims.get(&key(w)).map(Vec::as_slice).unwrap_or_default()
    }
    /// The lines on the page that carry core `m`: its position's, else those landing on a named point it goes on through.
    pub(crate) fn core_prims(&self, doc: &'a Document, m: &ecad_model::Core) -> Vec<&'a Primitive> {
        let own = self.route_prims(m.position);
        if !own.is_empty() {
            return own.to_vec();
        }
        let items = m.through.iter().flat_map(|t| doc.routes_at(*t)).flat_map(|r| self.route_reps(r)).flat_map(|r| &r.items);
        let line = |i: &ItemId| match &doc.items().get(i)?.kind {
            ItemKind::Primitive(p) => Some(p),
            ItemKind::Symbol(_) => None,
        };
        items.filter_map(line).collect()
    }
    /// The items drawing the route of `w` on the page, with their primitives.
    pub(crate) fn route_items(&self, w: CorePosition) -> &[(ItemId, &'a Primitive)] {
        self.items.get(&key(w)).map(Vec::as_slice).unwrap_or_default()
    }
    fn route_reps(&self, r: RouteId) -> &[&'a ecad_model::Representation] {
        self.lines.get(&r).map(Vec::as_slice).unwrap_or_default()
    }
    /// Each cable with a representation on the page.
    pub(crate) fn cables(&self) -> impl Iterator<Item = (CableId, &[(RepresentationId, &'a ecad_model::Representation)])> {
        self.cables.iter().map(|(k, reps)| (*k, reps.as_slice()))
    }
    pub(crate) fn cable_reps(&self, k: CableId) -> &[(RepresentationId, &'a ecad_model::Representation)] {
        self.cables.get(&k).map(Vec::as_slice).unwrap_or_default()
    }
}

// ---------------------------------------------------------------- the cable view

/// `Cable C1 now shown in fan view.`, for the view named `view_name`.
pub fn switched(doc: &Document, cable: CableId, view_name: &str) -> String {
    format!("Cable {} now shown in {view_name} view.", crate::cables::cable_title(doc, cable))
}

/// Whether `cable` may be switched to fan view: it has two or more members.
pub fn offers_fan(doc: &Document, cable: CableId) -> bool {
    doc.cables().get(&cable).is_some_and(|c| c.cores.len() >= 2)
}
