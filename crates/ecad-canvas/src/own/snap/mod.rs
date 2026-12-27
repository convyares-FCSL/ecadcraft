// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.

//! Object snaps: the point a click means when it falls near a shape. And straight lines: ortho, polar and the grid.
//!
//! # Semantics
//! - [`osnap_all`] gives every snap within the aperture, best first; [`osnap`] the best one. In order:
//!   1. points: ends, middles, centres, crossings, and a perpendicular or tangent point that is itself in reach. The
//!      nearest, with ends and crossings favoured by a little;
//!   2. a perpendicular or tangent on the shape under the cursor, wherever its point lies, and the centre of a curve
//!      under the cursor: by how near the shape is;
//!   3. a tangent or perpendicular from a point not given yet ([`Deferred`]);
//!   4. the nearest point of a shape.
//! - A placed block snaps to the shapes in it, where they stand. A shape that does not show has no snaps.
//! - A circle or arc in a block placed with an uneven scale is followed as short lines: it has nearest points and
//!   crossings and no centre or quadrants. ECAD places every symbol evenly.

mod deferred;
pub mod tracking;

pub use deferred::{Deferred, LineEnd, SnapCurve, resolve_deferred, tangent_point_in_direction};

use super::doc::{BlockBoundsCache, Drawing, EntityKind, Insert, MAX_BLOCK_DEPTH, Paragraph, Prim, entity_bounds_cached};
use super::geom::{Arc, Bounds2, Circle, EPS, Line, Mat3, PI, Polyline, Segment, TAU, Vec2, intersect_segments_ext, norm_angle};

/// The kinds of snap, as bits of the `osmode` setting.
pub mod mode {
    /// An end of a line, arc or polyline piece, or a corner of a filled shape.
    pub const END: u32 = 1;
    /// The middle of a line, arc or polyline piece.
    pub const MID: u32 = 2;
    /// The centre of a circle or arc.
    pub const CEN: u32 = 4;
    /// A point.
    pub const NOD: u32 = 8;
    /// The rightmost, top, leftmost or bottom point of a circle or arc.
    pub const QUA: u32 = 16;
    /// Where two shapes cross.
    pub const INT: u32 = 32;
    /// Where a text or a placed block stands.
    pub const INS: u32 = 64;
    /// Square to a shape, from the last point.
    pub const PER: u32 = 128;
    /// Touching a circle or arc, from the last point.
    pub const TAN: u32 = 256;
    /// The nearest point of a shape.
    pub const NEA: u32 = 512;
    /// The middle of a closed polyline's area.
    pub const GCEN: u32 = 1024;
    /// Where two shapes would cross if they were longer.
    pub const APP: u32 = 2048;
    /// Along a line past its end.
    pub const EXT: u32 = 4096;
    /// In line with another line.
    pub const PAR: u32 = 8192;
    /// Snaps are off for now; the kinds stay chosen.
    pub const OFF: u32 = 16384;
    /// Every kind, with its name.
    pub const ALL: [(u32, &str); 14] = [
        (END, "Endpoint"),
        (MID, "Midpoint"),
        (CEN, "Center"),
        (GCEN, "Geometric Center"),
        (NOD, "Node"),
        (QUA, "Quadrant"),
        (INT, "Intersection"),
        (EXT, "Extension"),
        (INS, "Insertion"),
        (PER, "Perpendicular"),
        (TAN, "Tangent"),
        (NEA, "Nearest"),
        (APP, "Apparent Intersection"),
        (PAR, "Parallel"),
    ];
}

/// Most shapes one look goes through.
const MAX_SHAPES: usize = 2000;
/// Most pieces near the cursor that are tried for crossings.
const MAX_CROSSED: usize = 200;
/// Most shapes inside placed blocks one look goes through: a damaged file may nest blocks without end.
pub(in crate::own) const MAX_BLOCK_LEAVES: usize = 20_000;
/// Most snaps [`osnap_all`] offers.
const MAX_OFFERED: usize = 256;

/// A snap: the point, and what it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapHit {
    pub point: Vec2,
    /// One bit of [`mode`].
    pub mode: u32,
    pub name: &'static str,
    /// Set while the point is only where the curve was picked: the real one follows from the line's other end
    /// ([`resolve_deferred`]).
    pub deferred: Option<Deferred>,
}

impl SnapHit {
    fn plain(mode: u32, point: Vec2) -> SnapHit {
        let name = mode::ALL.iter().find(|(b, _)| *b == mode).map_or("Snap", |(_, n)| *n);
        SnapHit { point, mode, name, deferred: None }
    }

    /// Whether `o` is the same snap: the same kind at the same point, on the same curve when deferred.
    fn same(&self, o: &SnapHit, aperture: f64) -> bool {
        self.mode == o.mode && self.deferred.map(|d| d.curve) == o.deferred.map(|d| d.curve) && self.point.near(o.point, aperture * 1e-6)
    }
}

/// What a look for snaps goes by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub cursor: Vec2,
    /// How far from the cursor a snap may be, in drawing units.
    pub aperture: f64,
    /// The kinds wanted ([`mode`]).
    pub osmode: u32,
    /// The line's other end, when it is known.
    pub base: Option<Vec2>,
    /// Whether whoever asks can work with a [`Deferred`] snap.
    pub deferred: bool,
}

impl Look {
    fn wants(&self, mode: u32) -> bool {
        self.osmode & mode != 0
    }

    /// Whether any snap is wanted.
    fn is_on(&self) -> bool {
        self.osmode != 0 && !self.wants(mode::OFF)
    }

    fn is_sound(&self) -> bool {
        self.cursor.is_finite() && self.aperture.is_finite() && self.aperture > 0.0 && self.base.is_none_or(Vec2::is_finite)
    }

    fn reaches(&self, p: Vec2) -> bool {
        p.is_finite() && p.dist(self.cursor) <= self.aperture
    }
}

/// How a snap ranks: its place in the order of the module's description, then its distance there.
type Rank = (u8, f64);

/// The best snap, if any is in reach.
pub fn osnap(d: &Drawing, look: &Look) -> Option<SnapHit> {
    ranked(d, look).into_iter().next().map(|(h, _)| h)
}

/// Every snap in reach, best first and none twice: Tab goes through them.
pub fn osnap_all(d: &Drawing, look: &Look) -> Vec<SnapHit> {
    let mut out: Vec<SnapHit> = Vec::new();
    for (h, _) in ranked(d, look) {
        if out.len() >= MAX_OFFERED {
            break;
        }
        if !out.iter().any(|o| o.same(&h, look.aperture)) {
            out.push(h);
        }
    }
    out
}

fn ranked(d: &Drawing, look: &Look) -> Vec<(SnapHit, Rank)> {
    if !look.is_on() || !look.is_sound() {
        return Vec::new();
    }
    let Found { points, near, .. } = Found::near(d, look);
    rank(points, &near, look)
}

/// The best snap, as [`osnap`], and the pieces of the shapes near the cursor.
fn osnap_and_near(d: &Drawing, look: &Look) -> (Option<SnapHit>, Vec<Near>) {
    if !look.is_sound() {
        return (None, Vec::new());
    }
    let Found { points, near, .. } = Found::near(d, look);
    let best = if look.is_on() { rank(points, &near, look).into_iter().next().map(|(h, _)| h) } else { None };
    (best, near)
}

fn rank(mut points: Vec<(u32, Vec2)>, near: &[Near], look: &Look) -> Vec<(SnapHit, Rank)> {
    crossings(near, look, &mut points);
    let from_base = from_base(near, look);
    points.extend(from_base.iter().map(|f| (f.mode, f.point)));

    let score = |mode: u32, p: Vec2| p.dist(look.cursor) - if mode == mode::INT || mode == mode::END { look.aperture * 0.15 } else { 0.0 };
    let mut out: Vec<(SnapHit, Rank)> =
        points.iter().filter(|(_, p)| look.reaches(*p)).map(|(m, p)| (SnapHit::plain(*m, *p), (0, score(*m, *p)))).collect();
    // Of several points on one shape (a circle's two tangents), the one nearer the cursor first: the sort at the end
    // keeps this order.
    let mut on_shape = on_shape_under_cursor(&from_base, near, look);
    on_shape.sort_by(|a, b| a.1.1.total_cmp(&b.1.1).then(a.0.point.dist(look.cursor).total_cmp(&b.0.point.dist(look.cursor))));
    out.extend(on_shape);
    if look.wants(mode::CEN) {
        let centers = near.iter().filter_map(|n| n.center_from(look.cursor));
        let in_reach = centers.filter(|(center, dist)| center.is_finite() && *dist <= look.aperture);
        out.extend(in_reach.map(|(center, dist)| (SnapHit::plain(mode::CEN, center), (1, dist))));
    }
    if look.deferred {
        out.extend(deferred_snaps(near, look));
    }
    if look.wants(mode::NEA) {
        out.extend(near.iter().filter_map(|n| n.nearest(look.cursor)).filter(|p| look.reaches(*p)).map(|p| {
            // The nearest point of the shape, by its distance.
            (SnapHit::plain(mode::NEA, p), (3, p.dist(look.cursor)))
        }));
    }
    out.sort_by(|a, b| a.1.0.cmp(&b.1.0).then(a.1.1.total_cmp(&b.1.1)));
    out
}

/// A piece of a shape near the cursor, where it stands on the page.
#[derive(Clone, Debug)]
enum Near {
    Seg(Segment),
    Circle(Circle),
    /// Lines from point to point: a filled shape's edge, or a curve in an unevenly scaled block.
    Path(Vec<Vec2>),
}

impl Near {
    /// `p` as it stands on the page; a point is no piece, having nothing to cross or to be near to.
    fn of(p: Prim) -> Option<Near> {
        Some(match p {
            Prim::Seg(s) => Near::Seg(s),
            Prim::Circle(c) => Near::Circle(c),
            Prim::Point(_) => return None,
            Prim::Fill(mut points) => {
                points.extend(points.first().copied());
                Near::Path(points)
            }
        })
    }

    /// `p` where `m` puts it.
    fn placed(p: Prim, m: &Mat3) -> Option<Near> {
        let path = |points: Vec<Vec2>| Near::Path(points.into_iter().map(|q| m.apply(q)).collect());
        Some(match (p, m.similarity_scale()) {
            (Prim::Seg(Segment::Line(l)), _) => Near::Seg(Segment::Line(Line::new(m.apply(l.a), m.apply(l.b)))),
            (Prim::Seg(Segment::Arc { arc, ccw }), Some(s)) => {
                let c = m.apply(arc.center);
                let (a0, a1) = (c.angle_to(m.apply(arc.start_point())), c.angle_to(m.apply(arc.end_point())));
                let mirror = m.is_mirroring();
                let (start, end) = if mirror { (a1, a0) } else { (a0, a1) };
                Near::Seg(Segment::Arc { arc: Arc::new(c, arc.radius * s, start, end), ccw: ccw != mirror })
            }
            (Prim::Circle(c), Some(s)) => Near::Circle(Circle::new(m.apply(c.center), c.radius * s)),
            (Prim::Seg(arc), None) => {
                let mut points = Vec::new();
                arc.tessellate(arc.len() * 1e-3, &mut points);
                path(points)
            }
            (Prim::Circle(c), None) => {
                let mut points = Vec::new();
                c.tessellate(c.radius * 1e-3, &mut points);
                path(points)
            }
            (Prim::Point(_), _) => return None,
            (Prim::Fill(mut points), _) => {
                points.extend(points.first().copied());
                path(points)
            }
        })
    }

    fn bounds(&self) -> Bounds2 {
        match self {
            Near::Seg(s) => s.bounds(),
            Near::Circle(c) => c.bounds(),
            Near::Path(p) => Bounds2::from_points(p.iter().copied()),
        }
    }

    fn segments(&self) -> Vec<Segment> {
        match self {
            Near::Seg(s) => vec![whole(*s)],
            Near::Circle(c) => vec![whole(Segment::Arc { arc: Arc::new(c.center, c.radius, 0.0, 0.0), ccw: true })],
            Near::Path(p) => p.iter().zip(p.iter().skip(1)).map(|(a, b)| Segment::Line(Line::new(*a, *b))).collect(),
        }
    }

    /// Its curve, for tangents and perpendiculars.
    fn curve(&self) -> Option<SnapCurve> {
        match self {
            Near::Seg(Segment::Line(l)) => Some(SnapCurve::Line { a: l.a, b: l.b }),
            Near::Seg(Segment::Arc { arc, .. }) => Some(SnapCurve::Arc { center: arc.center, radius: arc.radius, start: arc.start, end: arc.end }),
            Near::Circle(c) => Some(SnapCurve::Circle { center: c.center, radius: c.radius }),
            Near::Path(_) => None,
        }
    }

    fn center(&self) -> Option<Vec2> {
        match self {
            Near::Seg(Segment::Arc { arc, .. }) => Some(arc.center),
            Near::Circle(c) => Some(c.center),
            _ => None,
        }
    }

    fn nearest(&self, p: Vec2) -> Option<Vec2> {
        let on = self.segments().into_iter().map(|s| s.closest(p));
        // Also as the circle it is: the arc of a whole circle has a tiny gap at its seam.
        let circle = if let Near::Circle(c) = self { Some(c.closest(p)) } else { None };
        on.chain(circle).filter(|q| q.is_finite()).min_by(|a, b| a.dist(p).total_cmp(&b.dist(p)))
    }

    fn distance(&self, p: Vec2) -> f64 {
        self.segments().into_iter().map(|s| s.closest(p).dist(p)).fold(f64::INFINITY, f64::min)
    }

    /// Its centre, and how far `p` is from the curve round it.
    fn center_from(&self, p: Vec2) -> Option<(Vec2, f64)> {
        let on = match self {
            Near::Circle(c) => c.closest(p),
            Near::Seg(s) => whole(*s).closest(p),
            Near::Path(_) => return None,
        };
        Some((self.center()?, on.dist(p)))
    }
}

/// An arc that ends where it starts is a whole circle.
fn whole(s: Segment) -> Segment {
    match s {
        Segment::Arc { arc, ccw } if (arc.start - arc.end).abs() < 1e-15 => Segment::Arc { arc: Arc { start: 0.0, end: TAU - 1e-12, ..arc }, ccw },
        other => other,
    }
}

/// The snap points and the pieces of the shapes near the cursor.
struct Found<'a> {
    look: &'a Look,
    probe: Bounds2,
    points: Vec<(u32, Vec2)>,
    near: Vec<Near>,
}

impl<'a> Found<'a> {
    fn near(d: &Drawing, look: &'a Look) -> Self {
        let probe = Bounds2::new(look.cursor, look.cursor).expand(look.aperture);
        let mut found = Found { look, probe, points: Vec::new(), near: Vec::new() };
        let mut boxes = BlockBoundsCache::default();
        let mut budget = MAX_BLOCK_LEAVES;
        let in_reach =
            d.model.iter().filter(|e| d.is_visible(e) && entity_bounds_cached(d, e, 0, &mut boxes).expand(look.aperture).intersects(&probe));
        for e in in_reach.take(MAX_SHAPES) {
            found.shape(&e.kind, None);
            if let EntityKind::Insert(ins) = &e.kind {
                block_leaves(d, ins, &Mat3::IDENTITY, 0, &mut budget, &mut |kind, m| found.shape(kind, Some(m)));
            }
        }
        found
    }

    /// Takes in one shape; `m` places it when it is in a block, whose far pieces are left out.
    fn shape(&mut self, kind: &EntityKind, m: Option<&Mat3>) {
        // Wires and lines are drawn over a picture, not to it.
        if matches!(kind, EntityKind::Picture(_)) {
            return;
        }
        let at = |p: Vec2| m.map_or(p, |m| m.apply(p));
        match kind {
            // Only a block or text of the page itself is a place to snap to, not one inside a block.
            EntityKind::Text(t) | EntityKind::Paragraph(Paragraph { text: t, .. }) if m.is_none() && self.look.wants(mode::INS) => {
                self.points.push((mode::INS, t.justify_point()))
            }
            EntityKind::Insert(i) if m.is_none() && self.look.wants(mode::INS) => self.points.push((mode::INS, i.insert.xy())),
            EntityKind::Solid(s) if self.look.wants(mode::END) => self.points.extend(s.corners.iter().map(|c| (mode::END, at(c.xy())))),
            EntityKind::Point(p) if self.look.wants(mode::NOD) => self.points.push((mode::NOD, at(p.p.xy()))),
            _ => {}
        }
        for p in kind.prims() {
            let Some(near) = (match m {
                Some(m) => Near::placed(p, m),
                None => Near::of(p),
            }) else {
                continue;
            };
            if m.is_none() || near.bounds().expand(self.look.aperture).intersects(&self.probe) {
                self.piece(near);
            }
        }
        // Last: a midpoint or corner as near as the middle of its shape goes first.
        if let EntityKind::LwPolyline(p) = kind
            && p.closed
            && self.look.wants(mode::GCEN)
        {
            let outline = Polyline { vertices: p.vertices.clone(), closed: true }.tessellate(self.look.aperture / 10.0);
            self.points.extend(centroid(&outline).map(|c| (mode::GCEN, at(c))));
        }
    }

    fn piece(&mut self, near: Near) {
        let (look, points) = (self.look, &mut self.points);
        let quadrants = |center: Vec2, radius: f64| (0..4).map(move |k| f64::from(k) * PI / 2.0).map(move |a| (a, Vec2::polar(center, radius, a)));
        match &near {
            Near::Seg(s) => {
                if look.wants(mode::END) {
                    points.extend([(mode::END, s.start()), (mode::END, s.end())]);
                }
                if look.wants(mode::MID) {
                    points.push((mode::MID, s.mid()));
                }
                if let Segment::Arc { arc, .. } = s
                    && look.wants(mode::QUA)
                {
                    points.extend(quadrants(arc.center, arc.radius).filter(|(a, _)| arc.contains_angle(*a)).map(|(_, p)| (mode::QUA, p)));
                }
            }
            Near::Circle(c) if look.wants(mode::QUA) => points.extend(quadrants(c.center, c.radius).map(|(_, p)| (mode::QUA, p))),
            _ => {}
        }
        if look.wants(mode::CEN) {
            points.extend(near.center().map(|c| (mode::CEN, c)));
        }
        self.near.push(near);
    }
}

/// Calls `f` with `kind` and the lines and arcs it is drawn by; for a placed block also with each shape in it, where it stands
/// on the page. `budget` is how many more of those may be gone through.
pub(in crate::own) fn outlines(d: &Drawing, kind: &EntityKind, budget: &mut usize, f: &mut dyn FnMut(&EntityKind, Vec<Segment>)) {
    let segments = |near: Vec<Near>| near.iter().flat_map(Near::segments).collect();
    f(kind, segments(kind.prims().into_iter().filter_map(Near::of).collect()));
    if let EntityKind::Insert(ins) = kind {
        block_leaves(d, ins, &Mat3::IDENTITY, 0, budget, &mut |kind, m| {
            f(kind, segments(kind.prims().into_iter().filter_map(|p| Near::placed(p, m)).collect()));
        });
    }
}

/// Calls `f` with every shape a placed block draws and what puts it on the page, blocks inside it taken apart. `budget`
/// is how many more shapes may be gone through.
fn block_leaves(d: &Drawing, ins: &Insert, m: &Mat3, depth: usize, budget: &mut usize, f: &mut dyn FnMut(&EntityKind, &Mat3)) {
    let Some(block) = d.block(&ins.block).filter(|_| depth < MAX_BLOCK_DEPTH) else { return };
    let m = m.then_before(ins.transform(block.base.xy()));
    for e in block.entities.iter() {
        if *budget == 0 {
            return;
        }
        *budget -= 1;
        // Layer 0 in a block is the layer the block stands on, which shows.
        if !(e.common.visible && (e.common.layer == "0" || d.is_visible(e))) {
            continue;
        }
        match &e.kind {
            EntityKind::Insert(inner) => block_leaves(d, inner, &m, depth + 1, budget, f),
            kind => f(kind, &m),
        }
    }
}

/// Adds where the pieces near the cursor cross; with [`mode::APP`] also where they would if they were longer.
fn crossings(near: &[Near], look: &Look, points: &mut Vec<(u32, Vec2)>) {
    if !look.wants(mode::INT | mode::APP) {
        return;
    }
    let apparent = look.wants(mode::APP);
    let real = if look.wants(mode::INT) { mode::INT } else { mode::APP };
    // A little wider than the look, for the slack a crossing at a line's very end is found with.
    let slack = EPS * look.cursor.x.abs().max(look.cursor.y.abs()).max(look.aperture).max(1.0);
    let reach = Bounds2::new(look.cursor, look.cursor).expand(look.aperture + slack);
    let may_cross = |s: &Segment| {
        let b = s.bounds();
        let size = [b.min.x, b.min.y, b.max.x, b.max.y, b.width(), b.height()].into_iter().fold(1.0, |a: f64, v| a.max(v.abs()));
        !size.is_finite() || b.expand(EPS * size).intersects(&reach)
    };
    // A path's short lines have no longer line to speak of.
    let pieces: Vec<(bool, Vec<Segment>)> = near
        .iter()
        .take(MAX_CROSSED)
        .map(|n| {
            let extends = apparent && n.curve().is_some();
            (extends, n.segments().into_iter().filter(|s| extends || may_cross(s)).collect())
        })
        .collect();
    for (i, (extends, a)) in pieces.iter().enumerate() {
        for (also, b) in pieces.iter().skip(i + 1) {
            for (s, t) in a.iter().flat_map(|s| b.iter().map(move |t| (s, t))) {
                points.extend(intersect_segments_ext(s, t, false).into_iter().filter(|p| look.reaches(*p)).map(|p| (real, p)));
                if *extends && *also {
                    points.extend(intersect_segments_ext(s, t, true).into_iter().filter(|p| look.reaches(*p)).map(|p| (mode::APP, p)));
                }
            }
        }
    }
}

/// A perpendicular or tangent point from the last point, and the piece (its number) it lies on.
struct FromBase {
    mode: u32,
    point: Vec2,
    piece: usize,
}

/// The perpendicular and tangent points from the last point. Whoever works with [`Deferred`] snaps finds the tangents
/// itself.
fn from_base(near: &[Near], look: &Look) -> Vec<FromBase> {
    let mut out = Vec::new();
    let Some(base) = look.base else { return out };
    for (piece, curve) in near.iter().enumerate().filter_map(|(i, n)| Some((i, n.curve()?))) {
        let mut add = |mode: u32, points: Vec<Vec2>| out.extend(points.into_iter().map(|point| FromBase { mode, point, piece }));
        if look.wants(mode::PER) {
            add(
                mode::PER,
                match curve {
                    // A line of no length has one point, and that is the foot.
                    SnapCurve::Line { a, b } => vec![Line::new(a, b).project(base)],
                    // From the centre every point is square to the circle: the one under the cursor.
                    round => round.perpendiculars(base, look.cursor),
                },
            );
        }
        if look.wants(mode::TAN) && !look.deferred {
            add(mode::TAN, curve.tangents(base));
        }
    }
    out
}

/// The points of [`from_base`] on the shapes under the cursor, wherever the points lie: nobody knows beforehand where
/// the foot of a perpendicular will be, so pointing at the line is enough.
fn on_shape_under_cursor(found: &[FromBase], near: &[Near], look: &Look) -> Vec<(SnapHit, Rank)> {
    let distance = |f: &FromBase| near.get(f.piece).map_or(f64::INFINITY, |n| n.distance(look.cursor));
    let finite = found.iter().filter(|f| f.point.is_finite()).map(|f| (f, distance(f)));
    finite.filter(|(_, dist)| *dist <= look.aperture).map(|(f, dist)| (SnapHit::plain(f.mode, f.point), (1, dist))).collect()
}

/// The tangents and perpendiculars that wait for the line's other end. With that end known only tangents wait.
fn deferred_snaps(near: &[Near], look: &Look) -> Vec<(SnapHit, Rank)> {
    let mut out = Vec::new();
    for curve in near.iter().filter_map(Near::curve) {
        let at = match curve {
            SnapCurve::Circle { center, radius } => Circle::new(center, radius).closest(look.cursor),
            SnapCurve::Arc { center, radius, start, end } => Arc::new(center, radius, start, end).closest(look.cursor),
            SnapCurve::Line { a, b } => Line::new(a, b).closest(look.cursor),
        };
        let tangent = look.wants(mode::TAN) && !matches!(curve, SnapCurve::Line { .. });
        let perpendicular = look.wants(mode::PER) && look.base.is_none();
        for (wanted, mode, name) in [(tangent, mode::TAN, "Deferred Tangent"), (perpendicular, mode::PER, "Deferred Perpendicular")] {
            if wanted && look.reaches(at) {
                out.push((SnapHit { point: at, mode, name, deferred: Some(Deferred { mode, curve, at }) }, (2, at.dist(look.cursor))));
            }
        }
    }
    out
}

/// The middle of the area inside `points`.
fn centroid(pts: &[Vec2]) -> Option<Vec2> {
    let n = pts.len();
    if n < 3 {
        return None;
    }
    let mut a = 0.0;
    let mut c = Vec2::ZERO;
    for i in 0..n {
        let (p, q) = (pts.get(i)?, pts.get((i + 1) % n)?);
        let cr = p.cross(*q);
        a += cr;
        c += (*p + *q) * cr;
    }
    if a.abs() < 1e-12 { None } else { Some(c / (3.0 * a)) }
}
/// Constrain `p` relative to `base` to the nearest multiple of 90° (ortho).
pub fn ortho(base: Vec2, p: Vec2) -> Vec2 {
    let d = p - base;
    if d.x.abs() >= d.y.abs() { Vec2::new(p.x, base.y) } else { Vec2::new(base.x, p.y) }
}

/// [`ortho`] along axes turned by `angle` radians.
pub fn ortho_at(base: Vec2, p: Vec2, angle: f64) -> Vec2 {
    if !angle.is_finite() || angle == 0.0 {
        return ortho(base, p);
    }
    let d = (p - base).rotate(-angle);
    let along = if d.x.abs() >= d.y.abs() { Vec2::new(d.x, 0.0) } else { Vec2::new(0.0, d.y) };
    let r = base + along.rotate(angle);
    if r.is_finite() { r } else { p }
}

/// Polar tracking: if the direction base→p is within `tol` radians of a multiple of `inc`,
/// return the point projected onto that ray and the angle.
pub fn polar(base: Vec2, p: Vec2, inc: f64, tol: f64) -> Option<(Vec2, f64)> {
    if inc <= 1e-9 {
        return None;
    }
    let d = p - base;
    let len = d.len();
    if len < 1e-12 {
        return None;
    }
    let a = d.angle();
    let k = (a / inc).round();
    let snapped = k * inc;
    if (a - snapped).abs() <= tol {
        let dir = Vec2::from_angle(snapped);
        Some((base + dir * d.dot(dir), norm_angle(snapped)))
    } else {
        None
    }
}

/// Grid snap: the nearest point of the grid of `unit` spacing through `origin`, turned by
/// `angle` (radians) about it.
pub fn grid_snap(p: Vec2, unit: Vec2, origin: Vec2, angle: f64) -> Vec2 {
    let angle = if angle.is_finite() { angle } else { 0.0 };
    let q = (p - origin).rotate(-angle);
    let sx = if unit.x > 1e-12 { (q.x / unit.x).round() * unit.x } else { q.x };
    let sy = if unit.y > 1e-12 { (q.y / unit.y).round() * unit.y } else { q.y };
    let s = origin + Vec2::new(sx, sy).rotate(angle);
    if s.is_finite() { s } else { p }
}

#[cfg(test)]
mod tests;
