// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.

//! Tangent and perpendicular snaps taken before the other end of the line is known, and the line once it is.

use super::mode;
use crate::own::geom::{Arc, Circle, EPS, Line, Vec2};

/// The curve a deferred snap refers to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SnapCurve {
    /// A circle, or the circle an arc lies on; an arc's sweep is carried by [`SnapCurve::Arc`].
    Circle { center: Vec2, radius: f64 },
    /// An arc: the points of `Circle { center, radius }` swept CCW from `start` to `end` (radians).
    Arc { center: Vec2, radius: f64, start: f64, end: f64 },
    /// The infinite line through `a` and `b`.
    Line { a: Vec2, b: Vec2 },
}

impl SnapCurve {
    /// Whether `p` lies on the drawn curve: always on a circle or a line, and only within the
    /// sweep on an arc. Tangent and perpendicular solutions on an arc's circle that fall off the
    /// arc are filtered out with this, so they never snap into the gap.
    pub fn contains(&self, p: Vec2) -> bool {
        match self {
            // A zero sweep is how a full circle is stored (see `fix_circle`): the whole circle.
            SnapCurve::Arc { center, radius, start, end } => {
                (*start - *end).abs() < 1e-12 || Arc::new(*center, *radius, *start, *end).contains_angle(center.angle_to(p))
            }
            _ => true,
        }
    }
    /// Points on the curve whose tangent passes through `p` (a circle's or an arc's).
    pub(super) fn tangents(&self, p: Vec2) -> Vec<Vec2> {
        match self {
            SnapCurve::Circle { center, radius } | SnapCurve::Arc { center, radius, .. } => {
                Circle::new(*center, *radius).tangent_points(p).into_iter().filter(|t| self.contains(*t)).collect()
            }
            SnapCurve::Line { .. } => Vec::new(),
        }
    }
    /// Points on the curve whose perpendicular passes through `p`; `picked` is where the curve
    /// was picked, kept when `p` is the center of a circle or arc (every radius is perpendicular).
    pub(in crate::own) fn perpendiculars(&self, p: Vec2, picked: Vec2) -> Vec<Vec2> {
        match self {
            SnapCurve::Circle { center, radius } | SnapCurve::Arc { center, radius, .. } => {
                let u = (p - *center).normalized();
                if u == Vec2::ZERO {
                    // On an arc, the point within its sweep.
                    vec![match *self {
                        SnapCurve::Arc { center, radius, start, end } => Arc::new(center, radius, start, end).closest(picked),
                        _ => Circle::new(*center, *radius).closest(picked),
                    }]
                } else {
                    [*center + u * *radius, *center - u * *radius].into_iter().filter(|q| self.contains(*q)).collect()
                }
            }
            SnapCurve::Line { a, b } => line_dir(*a, *b).map(|_| vec![Line::new(*a, *b).project(p)]).unwrap_or_default(),
        }
    }
}

/// A deferred tangent ([`mode::TAN`]) or perpendicular ([`mode::PER`]) snap, picked while there
/// is no base point yet (the first point of a line). The real point depends on the other end of
/// the line, so it is resolved later with [`resolve_deferred`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Deferred {
    pub mode: u32,
    pub curve: SnapCurve,
    /// Where the curve was picked (the nearest point on it); chooses between solutions.
    pub at: Vec2,
}

/// The point on `curve` whose tangent has direction `dir`, picking the solution
/// nearest `hint`. Used to resolve a deferred TAN first point when the next point
/// is typed as `@distance<angle`.
pub fn tangent_point_in_direction(curve: &SnapCurve, dir: f64, hint: Vec2) -> Option<Vec2> {
    match curve {
        SnapCurve::Circle { center, radius } => {
            let n = dir + std::f64::consts::FRAC_PI_2;
            let c1 = *center + Vec2::new(n.cos(), n.sin()) * *radius;
            let c2 = *center - Vec2::new(n.cos(), n.sin()) * *radius;
            Some(if c1.dist(hint) < c2.dist(hint) { c1 } else { c2 })
        }
        SnapCurve::Arc { center, radius, start, end } => {
            let n = dir + std::f64::consts::FRAC_PI_2;
            let c1 = *center + Vec2::new(n.cos(), n.sin()) * *radius;
            let c2 = *center - Vec2::new(n.cos(), n.sin()) * *radius;
            let on = Arc::new(*center, *radius, *start, *end);
            let ok = |c: Vec2| on.contains_angle(center.angle_to(c));
            let (c1, c2) = (ok(c1).then_some(c1), ok(c2).then_some(c2));
            match (c1, c2) {
                (Some(a), Some(b)) => Some(if a.dist(hint) < b.dist(hint) { a } else { b }),
                (a, b) => a.or(b),
            }
        }
        _ => None,
    }
}

/// One end of a line being solved: a known point or a deferred snap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineEnd {
    Point(Vec2),
    Deferred(Deferred),
}

/// Solve a line whose ends may be deferred tangent/perpendicular snaps: returns its two
/// endpoints (in the order given), or `None` when there is no such line (a point inside the
/// circle it should be tangent to, concentric circles, non-parallel lines both perpendicular to
/// it, degenerate or non-finite geometry). Among several solutions, the one whose deferred
/// points lie closest to where the curves were picked wins.
pub fn resolve_deferred(a: LineEnd, b: LineEnd) -> Option<(Vec2, Vec2)> {
    match (a, b) {
        (LineEnd::Point(p), LineEnd::Point(q)) => (p.is_finite() && q.is_finite()).then_some((p, q)),
        (LineEnd::Point(_), LineEnd::Deferred(_)) => resolve_deferred(b, a).map(|(q, p)| (p, q)),
        (LineEnd::Deferred(d), LineEnd::Point(p)) => {
            if !p.is_finite() {
                return None;
            }
            let cands: Vec<Vec2> = match d.mode {
                mode::TAN => d.curve.tangents(p),
                mode::PER => d.curve.perpendiculars(p, d.at),
                _ => Vec::new(),
            };
            pick_best(cands.into_iter().map(|t| (t, p)), d.at, None)
        }
        (LineEnd::Deferred(d1), LineEnd::Deferred(d2)) => {
            let pairs = deferred_pairs(&d1, &d2).or_else(|| deferred_pairs(&d2, &d1).map(|v| v.into_iter().map(|(q, p)| (p, q)).collect()))?;
            pick_best(pairs.into_iter(), d1.at, Some(d2.at))
        }
    }
}

/// Candidate lines between two deferred snaps (`None` when this order isn't handled; the
/// caller retries swapped).
fn deferred_pairs(d1: &Deferred, d2: &Deferred) -> Option<Vec<(Vec2, Vec2)>> {
    use SnapCurve::{Circle as C, Line as L};
    // The math below is on the circle an arc lies on; the sweep is checked afterwards.
    let circle_of = |c: SnapCurve| match c {
        SnapCurve::Circle { center, radius } | SnapCurve::Arc { center, radius, .. } => C { center, radius },
        other => other,
    };
    let pairs = match ((d1.mode, circle_of(d1.curve)), (d2.mode, circle_of(d2.curve))) {
        ((mode::TAN, C { center: c1, radius: r1 }), (mode::TAN, C { center: c2, radius: r2 })) => {
            Circle::new(c1, r1).common_tangents(&Circle::new(c2, r2))
        }
        // Perpendicular to a circle = through its center.
        ((mode::TAN, C { center, radius }), (mode::PER, C { center: k, radius: rk })) => Circle::new(center, radius)
            .tangent_points(k)
            .into_iter()
            .flat_map(|t| {
                let u = (t - k).normalized();
                [(t, k + u * rk), (t, k - u * rk)]
            })
            .collect(),
        // Perpendicular to a line: the tangent runs along the line's normal.
        ((mode::TAN, C { center, radius }), (mode::PER, L { a, b })) => {
            let Some(v) = line_dir(a, b) else { return Some(Vec::new()) };
            let l = Line::new(a, b);
            [center + v * radius, center - v * radius].into_iter().map(|t| (t, l.project(t))).collect()
        }
        ((mode::PER, C { center: k1, radius: r1 }), (mode::PER, C { center: k2, radius: r2 })) => {
            let u = (k2 - k1).normalized();
            if u == Vec2::ZERO {
                return Some(Vec::new());
            }
            let mut v = Vec::new();
            for s1 in [1.0, -1.0] {
                for s2 in [1.0, -1.0] {
                    v.push((k1 + u * (r1 * s1), k2 + u * (r2 * s2)));
                }
            }
            v
        }
        ((mode::PER, C { center: k, radius: rk }), (mode::PER, L { a, b })) => {
            let Some(v) = line_dir(a, b) else { return Some(Vec::new()) };
            let f = Line::new(a, b).project(k);
            let u = if f.dist(k) > EPS { (f - k).normalized() } else { v.perp() };
            vec![(k + u * rk, f), (k - u * rk, f)]
        }
        ((mode::PER, L { a: a1, b: b1 }), (mode::PER, L { a: a2, b: b2 })) => {
            // Only parallel lines share a perpendicular; it passes through the first pick.
            let (Some(v1), Some(v2)) = (line_dir(a1, b1), line_dir(a2, b2)) else { return Some(Vec::new()) };
            if v1.cross(v2).abs() > 1e-9 {
                return Some(Vec::new());
            }
            let p = Line::new(a1, b1).project(d1.at);
            vec![(p, Line::new(a2, b2).project(p))]
        }
        _ => return None,
    };
    // A solution on an arc's circle that falls off the arc is no solution: the line would touch
    // the circle, not the arc that was picked.
    Some(pairs.into_iter().filter(|(p, q)| d1.curve.contains(*p) && d2.curve.contains(*q)).collect())
}

/// Unit direction of the line through `a` and `b`, if it has one.
fn line_dir(a: Vec2, b: Vec2) -> Option<Vec2> {
    let v = (b - a).normalized();
    (v != Vec2::ZERO && v.is_finite()).then_some(v)
}

/// The finite, non-degenerate candidate closest to the picks.
fn pick_best(cands: impl Iterator<Item = (Vec2, Vec2)>, at1: Vec2, at2: Option<Vec2>) -> Option<(Vec2, Vec2)> {
    cands
        .filter(|(p, q)| p.is_finite() && q.is_finite() && p.dist(*q) > EPS)
        .map(|(p, q)| (p.dist(at1) + at2.map_or(0.0, |a| q.dist(a)), (p, q)))
        .filter(|(cost, _)| cost.is_finite())
        .min_by(|x, y| x.0.total_cmp(&y.0))
        .map(|(_, l)| l)
}
