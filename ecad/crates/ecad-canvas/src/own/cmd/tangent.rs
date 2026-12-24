// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! Circles that touch shapes: two and a radius, or three.

use crate::own::doc::EntityKind;
use crate::own::geom::{Circle, EPS, Line, Polyline, Segment, Vec2, circle_circle, line_circle, line_line_infinite};

/// A tangency target: an infinite line or a full circle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Touched {
    Line(Line),
    Circle(Circle),
}

impl Touched {
    /// From an entity and the pick point (polylines use the picked segment).
    pub(super) fn from_kind(k: &EntityKind, pick: Vec2) -> Option<Touched> {
        match k {
            EntityKind::Line(l) => {
                let ln = Line::new(l.a.xy(), l.b.xy());
                (ln.len() > EPS).then_some(Touched::Line(ln))
            }
            EntityKind::Circle(c) => Some(Touched::Circle(Circle::new(c.center.xy(), c.radius))),
            EntityKind::Arc(a) => Some(Touched::Circle(Circle::new(a.center.xy(), a.radius))),
            EntityKind::LwPolyline(p) => {
                let segs = Polyline { vertices: p.vertices.clone(), closed: p.closed }.segments();
                let sg = segs.iter().min_by(|a, b| a.closest(pick).dist(pick).total_cmp(&b.closest(pick).dist(pick)))?;
                Some(match sg {
                    Segment::Line(l) => Touched::Line(*l),
                    Segment::Arc { arc, .. } => Touched::Circle(Circle::new(arc.center, arc.radius)),
                })
            }
            _ => None,
        }
    }
    /// The point where a circle `c` tangent to this object touches it.
    pub(super) fn touch(&self, c: &Circle) -> Vec2 {
        match self {
            Touched::Line(l) => l.project(c.center),
            Touched::Circle(k) => {
                let d = (c.center - k.center).normalized();
                let d = if d == Vec2::ZERO { Vec2::X } else { d };
                let p1 = k.center + d * k.radius;
                let p2 = k.center - d * k.radius;
                if (p1.dist(c.center) - c.radius).abs() <= (p2.dist(c.center) - c.radius).abs() { p1 } else { p2 }
            }
        }
    }
    /// Tangency residual of circle `(c, r)`: zero when tangent.
    fn residual(&self, c: Vec2, r: f64) -> f64 {
        match self {
            Touched::Line(l) => l.dist_inf(c) - r,
            Touched::Circle(k) => {
                let d = c.dist(k.center);
                (d - (k.radius + r)).abs().min((d - (k.radius - r).abs()).abs())
            }
        }
    }
    fn offsets(&self, r: f64) -> Vec<Touched> {
        match self {
            Touched::Line(l) => vec![Touched::Line(l.offset(r)), Touched::Line(l.offset(-r))],
            Touched::Circle(k) => {
                let mut v = vec![Touched::Circle(Circle::new(k.center, k.radius + r))];
                if (k.radius - r).abs() > EPS {
                    v.push(Touched::Circle(Circle::new(k.center, (k.radius - r).abs())));
                }
                v
            }
        }
    }
}

trait InfDist {
    fn dist_inf(&self, p: Vec2) -> f64;
}
impl InfDist for Line {
    fn dist_inf(&self, p: Vec2) -> f64 {
        self.project(p).dist(p)
    }
}

fn intersect_tan(a: &Touched, b: &Touched) -> Vec<Vec2> {
    match (a, b) {
        (Touched::Line(x), Touched::Line(y)) => line_line_infinite(x.a, x.b, y.a, y.b).map(|r| vec![r.0]).unwrap_or_default(),
        (Touched::Line(l), Touched::Circle(c)) | (Touched::Circle(c), Touched::Line(l)) => line_circle(l, c).into_iter().map(|x| x.0).collect(),
        (Touched::Circle(x), Touched::Circle(y)) => circle_circle(x, y),
    }
}

/// Score a candidate: how far its tangent points are from the picks.
fn score(c: &Circle, objs: &[(Touched, Vec2)]) -> f64 {
    objs.iter().map(|(o, p)| o.touch(c).dist(*p)).sum()
}

/// Circle of radius `r` tangent to two objects, nearest the pick points.
pub(super) fn touching_two(o1: Touched, p1: Vec2, o2: Touched, p2: Vec2, r: f64) -> Option<Circle> {
    if !(r.is_finite() && r > EPS) {
        return None;
    }
    let objs = [(o1, p1), (o2, p2)];
    let mut best: Option<(f64, Circle)> = None;
    for a in o1.offsets(r) {
        for b in o2.offsets(r) {
            for c in intersect_tan(&a, &b) {
                let ci = Circle::new(c, r);
                if !c.is_finite() || o1.residual(c, r).abs() > 1e-6 * r.max(1.0) || o2.residual(c, r).abs() > 1e-6 * r.max(1.0) {
                    continue;
                }
                let sc = score(&ci, &objs);
                if best.is_none_or(|(b, _)| sc < b) {
                    best = Some((sc, ci));
                }
            }
        }
    }
    best.map(|(_, c)| c)
}

/// Solve a 3×3 linear system (Cramer's rule).
fn solve3(m: [[f64; 3]; 3], b: [f64; 3]) -> Option<[f64; 3]> {
    let det = |m: &[[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let d = det(&m);
    if !d.is_finite() || d.abs() < 1e-14 {
        return None;
    }
    let mut out = [0.0; 3];
    for (k, o) in out.iter_mut().enumerate() {
        let mut mk = m;
        for (row, bv) in mk.iter_mut().zip(b.iter()) {
            row[k] = *bv;
        }
        *o = det(&mk) / d;
    }
    Some(out)
}

/// A signed tangency equation f(x, y, r) = 0 with its gradient.
#[derive(Clone, Copy)]
enum Eq3 {
    /// n·p + c = s r (unit normal n).
    Line { n: Vec2, c: f64, s: f64 },
    /// |p − k| = R + s r (s = ±1), or r − R when `enclose`.
    Circle { k: Vec2, rr: f64, s: f64, enclose: bool },
}

impl Eq3 {
    fn eval(&self, x: [f64; 3]) -> (f64, [f64; 3]) {
        let p = Vec2::new(x[0], x[1]);
        let r = x[2];
        match *self {
            Eq3::Line { n, c, s } => (n.dot(p) + c - s * r, [n.x, n.y, -s]),
            Eq3::Circle { k, rr, s, enclose } => {
                let d = p - k;
                let l = d.len().max(1e-12);
                let g = [d.x / l, d.y / l];
                if enclose { (l - (r - rr), [g[0], g[1], -1.0]) } else { (l - (rr + s * r), [g[0], g[1], -s]) }
            }
        }
    }
}

fn eq_variants(o: &Touched) -> Vec<Eq3> {
    match o {
        Touched::Line(l) => {
            let n = (l.b - l.a).normalized().perp();
            let c = -n.dot(l.a);
            vec![Eq3::Line { n, c, s: 1.0 }, Eq3::Line { n, c, s: -1.0 }]
        }
        Touched::Circle(k) => vec![
            Eq3::Circle { k: k.center, rr: k.radius, s: 1.0, enclose: false },
            Eq3::Circle { k: k.center, rr: k.radius, s: -1.0, enclose: false },
            Eq3::Circle { k: k.center, rr: k.radius, s: 0.0, enclose: true },
        ],
    }
}

/// The circle that touches three shapes nearest where they were picked, among those `ok` accepts (Newton on all sign
/// combinations).
pub(super) fn touching_three(objs: [(Touched, Vec2); 3], ok: impl Fn(&Circle) -> bool) -> Option<Circle> {
    let [(o1, p1), (o2, p2), (o3, p3)] = objs;
    let mut starts: Vec<[f64; 3]> = Vec::new();
    let cen = (p1 + p2 + p3) / 3.0;
    let rad = (cen.dist(p1) + cen.dist(p2) + cen.dist(p3)) / 3.0;
    starts.push([cen.x, cen.y, rad.max(1e-3)]);
    if let Some(c) = Circle::from_3_points(p1, p2, p3) {
        starts.push([c.center.x, c.center.y, c.radius]);
    } else {
        // The picks lie in one line. When the circles picked are centred on it too, every Newton
        // step from a start on that line stays on it: start off it as well, on both sides, from
        // the circle through the two picks farthest apart and a point beside them.
        let (a, b) = [(p1, p2), (p1, p3), (p2, p3)].into_iter().max_by(|x, y| x.0.dist(x.1).total_cmp(&y.0.dist(y.1))).unwrap_or((p1, p3));
        let span = a.dist(b);
        let n = (b - a).normalized().perp();
        if span.is_finite() && span > 0.0 && n.is_finite() {
            for side in [1.0, -1.0] {
                if let Some(c) = Circle::from_3_points(a, b, (a + b) / 2.0 + n * (span * side)) {
                    starts.push([c.center.x, c.center.y, c.radius]);
                }
            }
        }
    }
    let mut best: Option<(f64, Circle)> = None;
    let scale = rad.max(p1.dist(p2)).max(1e-6);
    for e1 in eq_variants(&o1) {
        for e2 in eq_variants(&o2) {
            for e3 in eq_variants(&o3) {
                for st in &starts {
                    let mut x = *st;
                    let mut converged = false;
                    for _ in 0..60 {
                        let (f1, g1) = e1.eval(x);
                        let (f2, g2) = e2.eval(x);
                        let (f3, g3) = e3.eval(x);
                        if f1.abs().max(f2.abs()).max(f3.abs()) < 1e-11 * scale {
                            converged = true;
                            break;
                        }
                        let Some(dx) = solve3([g1, g2, g3], [-f1, -f2, -f3]) else { break };
                        for (xi, di) in x.iter_mut().zip(dx) {
                            *xi += di;
                        }
                        if !x.iter().all(|v| v.is_finite()) {
                            break;
                        }
                    }
                    if !converged || x[2] <= 1e-9 * scale || x[2] > 1e6 * scale {
                        continue;
                    }
                    let c = Circle::new(Vec2::new(x[0], x[1]), x[2]);
                    if !ok(&c) {
                        continue;
                    }
                    let sc = score(&c, &objs);
                    if best.is_none_or(|(b, _)| sc < b - 1e-12) {
                        best = Some((sc, c));
                    }
                }
            }
        }
    }
    best.map(|(_, c)| c)
}
