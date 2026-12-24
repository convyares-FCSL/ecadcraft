// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! Object snap tracking: dotted paths from points the cursor has rested on, for lining up with what is drawn.
//!
//! # Semantics
//! - Resting the cursor on a snap for [`DWELL`] seconds takes the point; resting on it again lets it go. At most
//!   [`MAX_TAKEN`] are kept, the oldest let go first.
//! - A taken point sends paths left, right, up and down. The last point given sends one at every step of polar. With the
//!   Extension snap on, the end of a line or arc also sends the line or circle on; with Parallel, a line rested on gives
//!   its direction from the last point; with Apparent Intersection, a shape rested on is as long as it needs to be.
//! - Near the cursor counts, in this order: a snap, the crossing of two paths, a path crossing a shape, the nearest point
//!   of one path, ortho.
//!
//! Excluded: drawing the paths, and when the cursor means a point (`session`).

use super::{Found, Look, Near, SnapCurve, SnapHit, grid_snap, mode, ortho, osnap_and_near};
use crate::own::doc::Drawing;
use crate::own::geom::{Arc, Circle, EPS, Line, PI, Segment, TAU, Vec2, intersect_segments_ext};

/// The most points kept.
pub const MAX_TAKEN: usize = 7;
/// Seconds the cursor rests on a point before it is taken, or let go.
pub const DWELL: f64 = 0.4;
/// The most directions of polar: a tiny step would send paths everywhere.
const MAX_DIRECTIONS: u32 = 360;
/// The most paths near the cursor that are tried for crossings.
const MAX_NEAR_PATHS: usize = 64;
/// The most shapes near the cursor that are tried for crossings.
const MAX_CROSSED: usize = 200;

/// Where a path runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathShape {
    /// From `origin` along `dir`, which is one long.
    Ray { origin: Vec2, dir: Vec2 },
    /// Both ways.
    Line { origin: Vec2, dir: Vec2 },
    /// Round a circle; `gap` is the arc that is drawn already, from its start angle to its end.
    Circle { center: Vec2, radius: f64, gap: Option<(f64, f64)> },
}

impl PathShape {
    /// The nearest point of the path, when that is where `p` is nearest to its line or circle.
    fn foot(&self, p: Vec2) -> Option<Vec2> {
        let foot = match *self {
            PathShape::Ray { origin, dir } | PathShape::Line { origin, dir } => origin + dir * (p - origin).dot(dir),
            PathShape::Circle { center, .. } if p.near(center, EPS) => return None,
            PathShape::Circle { center, radius, .. } => Circle::new(center, radius).closest(p),
        };
        (foot.is_finite() && self.contains(foot)).then_some(foot)
    }

    /// Whether `p`, a point of its line or circle, is on the path.
    fn contains(&self, p: Vec2) -> bool {
        match *self {
            PathShape::Ray { origin, dir } => (p - origin).dot(dir) >= -EPS,
            PathShape::Line { .. } => true,
            PathShape::Circle { center, radius, gap } => {
                gap.is_none_or(|(start, end)| !Arc::new(center, radius, start, end).contains_angle(center.angle_to(p)))
            }
        }
    }

    /// Its line or circle, to look for crossings with.
    fn segment(&self) -> Segment {
        match *self {
            PathShape::Ray { origin, dir } | PathShape::Line { origin, dir } => Segment::Line(Line::new(origin, origin + dir)),
            PathShape::Circle { center, radius, .. } => Segment::Arc { arc: Arc::new(center, radius, 0.0, PI), ccw: true },
        }
    }

    fn is_sound(&self) -> bool {
        match *self {
            PathShape::Ray { origin, dir } | PathShape::Line { origin, dir } => origin.is_finite() && dir.is_finite() && dir != Vec2::ZERO,
            PathShape::Circle { center, radius, .. } => center.is_finite() && radius.is_finite() && radius > EPS,
        }
    }

    /// Whether both run on the same line or circle.
    fn same(&self, o: &PathShape) -> bool {
        match (*self, *o) {
            (PathShape::Line { origin: p, dir: a }, PathShape::Line { origin: q, dir: b }) => same_line((p, a), (q, b)),
            (PathShape::Circle { center: p, radius: a, .. }, PathShape::Circle { center: q, radius: b, .. }) => {
                p.near(q, slack(p)) && (a - b).abs() <= 1e-9 * (1.0 + a)
            }
            _ => false,
        }
    }
}

/// How far apart two points near `p` may be and still be the same.
fn slack(p: Vec2) -> f64 {
    1e-9 * (1.0 + p.len())
}

fn same_line((p, a): (Vec2, Vec2), (q, b): (Vec2, Vec2)) -> bool {
    a.cross(b).abs() < 1e-9 && (q - p).cross(a).abs() <= slack(p)
}

/// Why a path is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathKind {
    /// Polar, from the last point.
    Polar,
    /// In line with a taken point.
    Alignment,
    /// A line or arc sent on from its end.
    Extension,
    /// Along a taken line, from the last point.
    Parallel,
    /// A taken shape made longer: only where it crosses something counts.
    Apparent,
}

/// A path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Path {
    pub shape: PathShape,
    pub kind: PathKind,
    /// Where it is measured from: the taken point, or the last point.
    pub from: Vec2,
    /// What the window calls it: the snap that was taken ("Endpoint"), or its kind.
    pub name: &'static str,
}

/// What the cursor rested on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Taken {
    /// A snap; `on` is how its line or arc goes on, when it is an end.
    Point { at: Vec2, name: &'static str, on: Option<PathShape> },
    /// A line, for its direction.
    Parallel { at: Vec2, dir: Vec2 },
    /// A shape, to be as long as it needs to be.
    Apparent { at: Vec2, shape: PathShape },
}

impl Taken {
    /// Where the window marks it.
    pub fn at(&self) -> Vec2 {
        match *self {
            Taken::Point { at, .. } | Taken::Parallel { at, .. } | Taken::Apparent { at, .. } => at,
        }
    }

    fn same(&self, o: &Taken) -> bool {
        match (*self, *o) {
            (Taken::Point { at: a, .. }, Taken::Point { at: b, .. }) => a.near(b, slack(a)),
            (Taken::Parallel { at: p, dir: a }, Taken::Parallel { at: q, dir: b }) => same_line((p, a), (q, b)),
            (Taken::Apparent { shape: a, .. }, Taken::Apparent { shape: b, .. }) => a.same(&b),
            _ => false,
        }
    }
}

/// The point the paths give.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub point: Vec2,
    /// The paths it lies on: one, or two that cross.
    pub paths: Vec<Path>,
    /// Set where a path crosses a shape: "Intersection", or "Apparent Intersection" where one of them had to be longer.
    pub crossing: Option<&'static str>,
}

impl Track {
    /// Where a typed distance is measured from, and which way: along the one straight path the cursor is on.
    pub fn along(&self) -> Option<(Vec2, Vec2)> {
        let [path] = self.paths.as_slice() else { return None };
        if self.crossing.is_some() || matches!(path.shape, PathShape::Circle { .. }) {
            return None;
        }
        let dir = (self.point - path.from).normalized();
        (dir.is_finite() && dir != Vec2::ZERO).then_some((path.from, dir))
    }
}

/// The steps the cursor keeps to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub unit: Vec2,
    pub origin: Vec2,
    /// In radians.
    pub angle: f64,
}

/// What a place of the cursor is worked out from.
#[derive(Clone, Copy, Debug)]
pub struct Aim {
    pub look: Look,
    /// How near the cursor comes to a path before it keeps to it, in drawing units.
    pub reach: f64,
    /// Taken points send paths.
    pub tracking: bool,
    /// The step of polar, in radians; `None` when it is off.
    pub polar: Option<f64>,
    /// Straight across or up from the last point.
    pub ortho: bool,
    pub grid: Option<Grid>,
    /// Seconds, on any clock that only goes forward.
    pub now: f64,
}

impl Aim {
    fn running(&self, bits: u32) -> bool {
        !self.look.wants(mode::OFF) && self.look.wants(bits)
    }
}

/// Where the cursor is, and why there.
#[derive(Clone, Debug, PartialEq)]
pub struct CursorSnap {
    pub point: Vec2,
    pub snap: Option<SnapHit>,
    pub track: Option<Track>,
    /// Ask again soon, even if the cursor stays: it is resting on something that is about to be taken.
    pub wait: bool,
}

/// The points taken so far.
#[derive(Clone, Debug, Default)]
pub struct Tracker {
    pub taken: Vec<Taken>,
    /// What the cursor rests on, and since when.
    resting: Option<(Taken, f64)>,
    /// What was taken or let go last: the cursor has to leave it before that happens again.
    toggled: Option<Taken>,
    /// What the last [`Tracker::cursor`] gave.
    pub last: Option<Track>,
}

impl Tracker {
    /// The place of the cursor.
    pub fn cursor(&mut self, d: &Drawing, aim: &Aim) -> CursorSnap {
        let raw = aim.look.cursor;
        let (snap, near) = osnap_and_near(d, &aim.look);
        let wait = self.rest(under_cursor(aim, snap.as_ref(), &near), aim.now);
        self.last = None;
        if let Some(h) = snap {
            return CursorSnap { point: h.point, snap, track: None, wait };
        }
        let p = aim.grid.map_or(raw, |g| grid_snap(raw, g.unit, g.origin, g.angle));
        self.last = if p == raw {
            self.track(aim, p, &near)
        } else {
            let look = Look { cursor: p, ..aim.look };
            self.track(aim, p, &Found::near(d, &look).near)
        };
        let point = match (&self.last, aim.look.base) {
            (Some(t), _) => t.point,
            (None, Some(base)) if aim.ortho => ortho(base, p),
            _ => p,
        };
        CursorSnap { point, snap: None, track: self.last.clone(), wait }
    }

    /// The cursor is on `on` at `now`: takes it, or lets it go, once it has been there long enough. Whether that is still
    /// to come.
    fn rest(&mut self, on: Option<Taken>, now: f64) -> bool {
        let Some(on) = on else {
            (self.resting, self.toggled) = (None, None);
            return false;
        };
        if self.toggled.is_some_and(|t| t.same(&on)) {
            return false;
        }
        self.toggled = None;
        match self.resting {
            Some((t, since)) if t.same(&on) => {
                let done = now - since >= DWELL;
                if done {
                    (self.resting, self.toggled) = (None, Some(on));
                    self.toggle(on);
                }
                !done
            }
            _ => {
                self.resting = Some((on, now));
                true
            }
        }
    }

    fn toggle(&mut self, on: Taken) {
        let before = self.taken.len();
        self.taken.retain(|t| !t.same(&on));
        if self.taken.len() == before {
            self.taken.push(on);
            if before >= MAX_TAKEN {
                self.taken.remove(0);
            }
        }
    }

    /// The paths there are.
    fn paths(&self, aim: &Aim) -> Vec<Path> {
        let base = aim.look.base;
        let mut out: Vec<Path> = Vec::new();
        let ray = |origin: Vec2, angle: f64| PathShape::Ray { origin, dir: Vec2::from_angle(angle) };
        if let (Some(from), Some(step)) = (base, aim.polar) {
            out.extend(directions(step).map(|a| Path { shape: ray(from, a), kind: PathKind::Polar, from, name: "Polar" }));
        }
        for taken in &self.taken {
            match *taken {
                Taken::Point { at: from, name, on } => {
                    if aim.tracking {
                        out.extend(directions(PI / 2.0).map(|a| Path { shape: ray(from, a), kind: PathKind::Alignment, from, name }));
                    }
                    if let Some(shape) = on.filter(|_| aim.running(mode::EXT)) {
                        out.push(Path { shape, kind: PathKind::Extension, from, name: "Extension" });
                    }
                }
                Taken::Parallel { dir, .. } => {
                    if let Some(from) = base.filter(|_| aim.running(mode::PAR)) {
                        let ways = [dir, -dir].map(|dir| PathShape::Ray { origin: from, dir });
                        out.extend(ways.map(|shape| Path { shape, kind: PathKind::Parallel, from, name: "Parallel" }));
                    }
                }
                Taken::Apparent { at: from, shape } => {
                    if aim.running(mode::APP) {
                        out.push(Path { shape, kind: PathKind::Apparent, from, name: "Apparent Intersection" });
                    }
                }
            }
        }
        out.retain(|p| p.shape.is_sound() && p.from.is_finite());
        out
    }

    /// The point the paths give near `p`; `near` is what is drawn there.
    fn track(&self, aim: &Aim, p: Vec2, near: &[Near]) -> Option<Track> {
        let (aperture, reach) = (aim.look.aperture, aim.reach);
        if !(p.is_finite() && aperture > 0.0 && reach > 0.0) {
            return None;
        }
        let paths = self.paths(aim).into_iter().filter_map(|path| {
            let foot = path.shape.foot(p)?;
            let dist = foot.dist(p);
            // Not where the path starts: all of a point's paths go through there.
            (dist <= aperture.max(reach) && foot.dist(path.from) > reach).then_some((path, foot, dist))
        });
        let paths: Vec<(Path, Vec2, f64)> = paths.take(MAX_NEAR_PATHS).collect();
        let nearest = |found: Vec<Track>| found.into_iter().min_by(|a, b| a.point.dist(p).total_cmp(&b.point.dist(p)));
        let slides = |(path, _, dist): &&(Path, Vec2, f64)| path.kind != PathKind::Apparent && *dist <= reach;
        nearest(paths_crossing(&paths, p, aperture)).or_else(|| nearest(crossing_shapes(&paths, near, aim, p))).or_else(|| {
            let (path, foot, _) = paths.iter().filter(slides).min_by(|a, b| a.2.total_cmp(&b.2))?;
            Some(Track { point: *foot, paths: vec![*path], crossing: None })
        })
    }
}

/// Every multiple of `step` once round, in radians.
fn directions(step: f64) -> impl Iterator<Item = f64> {
    let step = if step.is_finite() && step > 1e-6 { step } else { TAU };
    let count = (TAU / step - 1e-9).ceil().clamp(1.0, f64::from(MAX_DIRECTIONS));
    (0..MAX_DIRECTIONS).map(f64::from).take_while(move |k| *k < count).map(move |k| k * step)
}

/// Where two of `paths` cross within `aperture` of `p`.
fn paths_crossing(paths: &[(Path, Vec2, f64)], p: Vec2, aperture: f64) -> Vec<Track> {
    let mut out = Vec::new();
    for (i, (a, ..)) in paths.iter().enumerate() {
        for (b, ..) in paths.iter().skip(i + 1).filter(|(b, ..)| !a.from.near(b.from, EPS)) {
            let both_longer = a.kind == PathKind::Apparent && b.kind == PathKind::Apparent;
            for x in intersect_segments_ext(&a.shape.segment(), &b.shape.segment(), true) {
                if x.is_finite() && x.dist(p) <= aperture && a.shape.contains(x) && b.shape.contains(x) {
                    out.push(Track { point: x, paths: vec![*a, *b], crossing: both_longer.then_some("Apparent Intersection") });
                }
            }
        }
    }
    out
}

/// Where one of `paths` crosses a shape near the cursor.
fn crossing_shapes(paths: &[(Path, Vec2, f64)], near: &[Near], aim: &Aim, p: Vec2) -> Vec<Track> {
    let mut out = Vec::new();
    if paths.is_empty() || !aim.running(mode::INT | mode::APP) {
        return out;
    }
    for piece in near.iter().take(MAX_CROSSED) {
        let longer = aim.running(mode::APP) && piece.curve().is_some();
        for segment in piece.segments() {
            for (path, ..) in paths {
                for x in intersect_segments_ext(&path.shape.segment(), &segment, true) {
                    let on_shape = segment.closest(x).near(x, slack(x));
                    let apparent = !on_shape || path.kind == PathKind::Apparent;
                    let wanted = aim.running(if apparent { mode::APP } else { mode::INT }) && (on_shape || longer);
                    if wanted && x.is_finite() && x.dist(p) <= aim.look.aperture && path.shape.contains(x) && x.dist(path.from) > aim.reach {
                        let crossing = Some(if apparent { "Apparent Intersection" } else { "Intersection" });
                        out.push(Track { point: x, paths: vec![*path], crossing });
                    }
                }
            }
        }
    }
    out
}

/// What resting here would take: the snap, an end that can be sent on, a line for its direction, or a shape to make longer.
fn under_cursor(aim: &Aim, snap: Option<&SnapHit>, near: &[Near]) -> Option<Taken> {
    let (cursor, aperture) = (aim.look.cursor, aim.look.aperture);
    if !(aim.tracking || aim.running(mode::EXT | mode::PAR | mode::APP)) {
        return None;
    }
    let snap = snap.filter(|h| h.deferred.is_none() && h.mode != mode::NEA);
    let end = if aim.running(mode::EXT) { end_near(near, snap.map_or(cursor, |h| h.point), aperture) } else { None };
    if let Some((at, on)) = end
        && snap.is_none_or(|h| h.point.near(at, EPS * (1.0 + at.len())))
    {
        return Some(Taken::Point { at, name: snap.map_or("Endpoint", |h| h.name), on: Some(on) });
    }
    if let Some(h) = snap {
        return aim.tracking.then_some(Taken::Point { at: h.point, name: h.name, on: None });
    }
    let on_curve = near.iter().filter_map(|n| Some((n.curve()?, n.nearest(cursor)?))).filter(|(_, at)| at.dist(cursor) <= aperture);
    let (curve, at) = on_curve.min_by(|a, b| a.1.dist(cursor).total_cmp(&b.1.dist(cursor)))?;
    let shape = match curve {
        SnapCurve::Line { a, b } => PathShape::Line { origin: at, dir: (b - a).normalized() },
        SnapCurve::Circle { center, radius } | SnapCurve::Arc { center, radius, .. } => PathShape::Circle { center, radius, gap: None },
    };
    match shape {
        _ if !shape.is_sound() => None,
        PathShape::Line { dir, .. } if aim.running(mode::PAR) && aim.look.base.is_some() => Some(Taken::Parallel { at, dir }),
        _ => aim.running(mode::APP).then_some(Taken::Apparent { at, shape }),
    }
}

/// The end of a line or arc nearest `p`, and how it goes on from there.
fn end_near(near: &[Near], p: Vec2, aperture: f64) -> Option<(Vec2, PathShape)> {
    let ends = near.iter().flat_map(|n| {
        let Near::Seg(s) = n else { return Vec::new() };
        let on = |end: Vec2, other: Vec2| match s {
            Segment::Line(_) => PathShape::Ray { origin: end, dir: (end - other).normalized() },
            Segment::Arc { arc, .. } => PathShape::Circle { center: arc.center, radius: arc.radius, gap: Some((arc.start, arc.end)) },
        };
        vec![(s.start(), on(s.start(), s.end())), (s.end(), on(s.end(), s.start()))]
    });
    let sound = ends.filter(|(end, shape)| end.is_finite() && end.dist(p) <= aperture && shape.is_sound());
    sound.min_by(|a, b| a.0.dist(p).total_cmp(&b.0.dist(p)))
}
