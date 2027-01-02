//! Small geometry value types owned by the model (no canvas types), and geometry
//! over primitives: the nearest point on one, their extents, and moving or scaling one.

use crate::Primitive;
use crate::geometry::units::Radians;
use serde::{Deserialize, Serialize};

/// A point on a page, in drawing units.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Pt {
    pub x: f64,
    pub y: f64,
}

impl Pt {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// Distance to `o`.
    pub fn dist(self, o: Pt) -> f64 {
        (self.x - o.x).hypot(self.y - o.y)
    }

    /// Whether `o` is within `tol` of this point.
    pub fn near(self, o: Pt, tol: f64) -> bool {
        self.dist(o) <= tol
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

/// Where a symbol instance sits on its page.
///
/// # Semantics
/// `page = origin + R(rotation) · M(mirror) · scale · local`, where `M` negates x when mirrored.
/// `rotation` is in radians, counter-clockwise; `scale` is uniform and positive.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Placement {
    pub origin: Pt,
    pub rotation: Radians,
    pub mirror: bool,
    pub scale: f64,
}

impl Default for Placement {
    fn default() -> Self {
        Self { origin: Pt::default(), rotation: Radians(0.0), mirror: false, scale: 1.0 }
    }
}

impl Placement {
    /// Map a point in the symbol's local frame onto the page.
    pub fn apply(&self, local: Pt) -> Pt {
        let x = if self.mirror { -local.x } else { local.x } * self.scale;
        let y = local.y * self.scale;
        let (s, c) = self.rotation.sin_cos();
        Pt::new(self.origin.x + c * x - s * y, self.origin.y + s * x + c * y)
    }

    /// The point of the symbol's local frame that is at `page`: [`Self::apply`] back.
    pub fn local(&self, page: Pt) -> Pt {
        let (dx, dy) = (page.x - self.origin.x, page.y - self.origin.y);
        let (s, c) = self.rotation.sin_cos();
        let (x, y) = ((c * dx + s * dy) / self.scale, (c * dy - s * dx) / self.scale);
        Pt::new(if self.mirror { -x } else { x }, y)
    }

    /// Whether every value is usable (finite, positive scale).
    pub fn is_valid(&self) -> bool {
        self.origin.is_finite() && self.rotation.is_finite() && self.scale.is_finite() && self.scale > 0.0
    }
}

/// The point on the segment `a`–`b` nearest to `p` (`a` when the segment has no length).
pub fn nearest_on_segment(p: Pt, a: Pt, b: Pt) -> Pt {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    if !(len2.is_finite() && len2 > 0.0) {
        return a;
    }
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0);
    Pt::new(a.x + t * dx, a.y + t * dy)
}

/// How far past its edge, in millimetres, a line is in a box: an edge worked out twice differs by less.
const PAST_THE_EDGE: f64 = 1e-6;

/// The part of the line `a`–`b` in the box `lo`–`hi`, from where to where along it (0 at `a`, 1 at `b`); `None` when they have no
/// point in common. The edge belongs to the box, so a line that only **touches** it has a part, which may be no longer than a
/// point. Nothing is in a box with `lo` past `hi`, and a line
/// with an end that is not finite is in none.
///
/// # Example
/// ```
/// use ecad_model::Pt;
/// use ecad_model::geometry::geom::{crosses_box, part_in_box};
/// let (lo, hi) = (Pt::new(0.0, 0.0), Pt::new(10.0, 4.0));
/// assert_eq!(part_in_box(Pt::new(-10.0, 2.0), Pt::new(10.0, 2.0), lo, hi), Some((0.5, 1.0)));
/// // Along its edge: it touches the box and does not cross it.
/// let edge = (Pt::new(0.0, 4.0), Pt::new(10.0, 4.0));
/// assert_eq!(part_in_box(edge.0, edge.1, lo, hi), Some((0.0, 1.0)));
/// assert!(!crosses_box(edge.0, edge.1, lo, hi));
/// ```
pub fn part_in_box(a: Pt, b: Pt, lo: Pt, hi: Pt) -> Option<(f64, f64)> {
    // Most lines asked about lie wholly to one side.
    if (a.x < lo.x && b.x < lo.x) || (a.x > hi.x && b.x > hi.x) || (a.y < lo.y && b.y < lo.y) || (a.y > hi.y && b.y > hi.y) {
        return None;
    }
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    if !(dx.is_finite() && dy.is_finite()) {
        return None;
    }
    // Liang–Barsky: each side of the box leaves the line a shorter part.
    let (mut from, mut to) = (0.0_f64, 1.0_f64);
    for (p, q) in [(-dx, a.x - lo.x), (dx, hi.x - a.x), (-dy, a.y - lo.y), (dy, hi.y - a.y)] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else if p < 0.0 {
            from = from.max(q / p);
        } else {
            to = to.min(q / p);
        }
    }
    (from <= to).then_some((from, to))
}

/// Whether the line `a`–`b` **crosses** the box `lo`–`hi`: some of it is inside. One that ends on the edge, runs along it or meets a
/// corner only touches it ([`part_in_box`]). A line counts from its first point to its last, so one that ends inside crosses too.
///
/// Room round the box, or an edge that may be run over, is for who asks: a box grown or shrunk by it.
pub fn crosses_box(a: Pt, b: Pt, lo: Pt, hi: Pt) -> bool {
    let (lo, hi) = (Pt::new(lo.x + PAST_THE_EDGE, lo.y + PAST_THE_EDGE), Pt::new(hi.x - PAST_THE_EDGE, hi.y - PAST_THE_EDGE));
    part_in_box(a, b, lo, hi).is_some()
}

/// The point on `prim` nearest to `p` (its outline), or `None` for kinds without one.
pub fn nearest_on(prim: &Primitive, p: Pt) -> Option<Pt> {
    let seg = |a: Pt, b: Pt| nearest_on_segment(p, a, b);
    let best = |cands: Vec<Pt>| cands.into_iter().filter(|q| q.is_finite()).min_by(|a, b| a.dist(p).total_cmp(&b.dist(p)));
    match prim {
        Primitive::Line { a, b } => best(vec![seg(*a, *b)]),
        Primitive::Polyline { vertices, closed, bulges } => {
            let mut cands: Vec<Pt> = segments(vertices, *closed)
                .filter_map(|(i, a, b)| match bulge_arc(a, b, bulges.at(i)) {
                    Some(arc) => nearest_on(&arc, p),
                    None => Some(seg(a, b)),
                })
                .collect();
            if vertices.len() == 1 {
                cands.extend(vertices.first().copied());
            }
            best(cands)
        }
        Primitive::Circle { center, radius } => on_circle(*center, *radius, p),
        Primitive::Arc { center, radius, start, end } => {
            let on = on_circle(*center, *radius, p)?;
            let angle = (on.y - center.y).atan2(on.x - center.x);
            let tau = std::f64::consts::TAU;
            let sweep = (end - start).rem_euclid(tau);
            if (angle - start).rem_euclid(tau) <= sweep {
                return Some(on);
            }
            let at = |a: f64| Pt::new(center.x + radius * a.cos(), center.y + radius * a.sin());
            best(vec![at(*start), at(*end)])
        }
        Primitive::Text { .. } | Primitive::Point { .. } => None,
    }
}

fn on_circle(center: Pt, radius: f64, p: Pt) -> Option<Pt> {
    let d = p.dist(center);
    if !(d.is_finite() && d > 0.0 && radius.is_finite()) {
        return None;
    }
    Some(Pt::new(center.x + (p.x - center.x) * radius / d, center.y + (p.y - center.y) * radius / d))
}

/// The extents of `prims` (min, max), when they have any finite points.
pub fn extents<'a>(prims: impl IntoIterator<Item = &'a Primitive>) -> Option<(Pt, Pt)> {
    let mut lo = Pt::new(f64::INFINITY, f64::INFINITY);
    let mut hi = Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    let mut add = |p: Pt| {
        if p.x.is_finite() && p.y.is_finite() {
            lo = Pt::new(lo.x.min(p.x), lo.y.min(p.y));
            hi = Pt::new(hi.x.max(p.x), hi.y.max(p.y));
        }
    };
    for p in prims {
        match p {
            Primitive::Line { a, b } => {
                add(*a);
                add(*b);
            }
            Primitive::Polyline { vertices, closed, bulges } => {
                vertices.iter().copied().for_each(&mut add);
                for (i, a, b) in segments(vertices, *closed) {
                    if let Some(Primitive::Arc { center, radius, start, end }) = bulge_arc(a, b, bulges.at(i)) {
                        arc_extremes(center, radius, start, end).into_iter().for_each(&mut add);
                    }
                }
            }
            Primitive::Arc { center, radius, .. } | Primitive::Circle { center, radius } => {
                add(Pt::new(center.x - radius, center.y - radius));
                add(Pt::new(center.x + radius, center.y + radius));
            }
            Primitive::Text { at, height, value, .. } => {
                add(*at);
                add(Pt::new(at.x + height * 0.8 * value.chars().count() as f64, at.y + height));
            }
            Primitive::Point { at } => add(*at),
        }
    }
    (lo.x <= hi.x && lo.y <= hi.y).then_some((lo, hi))
}

/// `p` scaled by `s` about `from` and moved to `to`, in drawing units `k`.
pub fn place(p: &Primitive, from: Pt, s: f64, to: Pt, k: f64) -> Primitive {
    let t = |q: Pt| Pt::new((to.x + (q.x - from.x) * s) * k, (to.y + (q.y - from.y) * s) * k);
    match p {
        Primitive::Line { a, b } => Primitive::Line { a: t(*a), b: t(*b) },
        Primitive::Polyline { vertices, closed, bulges } => {
            Primitive::Polyline { vertices: vertices.iter().map(|v| t(*v)).collect(), closed: *closed, bulges: bulges.clone() }
        }
        Primitive::Arc { center, radius, start, end } => Primitive::Arc { center: t(*center), radius: radius * s * k, start: *start, end: *end },
        Primitive::Circle { center, radius } => Primitive::Circle { center: t(*center), radius: radius * s * k },
        Primitive::Text { at, height, rotation, value, halign, valign, width } => Primitive::Text {
            at: t(*at),
            height: height * s * k,
            rotation: *rotation,
            value: value.clone(),
            halign: *halign,
            valign: *valign,
            width: width.map(|w| w * s * k),
        },
        Primitive::Point { at } => Primitive::Point { at: t(*at) },
    }
}

/// A primitive moved by a placement (the shapes the coil and its kind use).
pub fn placed(prim: &Primitive, pl: &Placement) -> Option<Primitive> {
    Some(match prim {
        Primitive::Line { a, b } => Primitive::Line { a: pl.apply(*a), b: pl.apply(*b) },
        Primitive::Polyline { vertices, closed, bulges } => Primitive::Polyline {
            vertices: vertices.iter().map(|v| pl.apply(*v)).collect(),
            closed: *closed,
            bulges: if pl.mirror { bulges.mirrored() } else { bulges.clone() },
        },
        Primitive::Circle { center, radius } => Primitive::Circle { center: pl.apply(*center), radius: *radius },
        Primitive::Point { at } => Primitive::Point { at: pl.apply(*at) },
        _ => return None,
    })
}

/// The segments of a polyline: the index of the vertex each starts at, and its two ends.
pub fn segments(vertices: &[Pt], closed: bool) -> impl Iterator<Item = (usize, Pt, Pt)> + '_ {
    let n = vertices.len();
    let count = if closed && n >= 2 { n } else { n.saturating_sub(1) };
    (0..count).filter_map(move |i| Some((i, *vertices.get(i)?, *vertices.get((i + 1) % n)?)))
}

/// The arc from `a` to `b` with `bulge` (see [`crate::Bulge`]), or `None` when the segment is straight.
pub fn bulge_arc(a: Pt, b: Pt, bulge: f64) -> Option<Primitive> {
    let chord = a.dist(b);
    if bulge == 0.0 || !bulge.is_finite() || !(chord.is_finite() && chord > 0.0) {
        return None;
    }
    // The sweep is 4·atan(bulge); the centre lies on the chord's perpendicular bisector.
    let sweep = 4.0 * bulge.atan();
    let radius = chord / (2.0 * (sweep / 2.0).sin()).abs();
    let (mx, my) = ((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    let (ux, uy) = ((b.x - a.x) / chord, (b.y - a.y) / chord);
    // Distance from the midpoint to the centre, to the left of travel for an anticlockwise arc under a half turn.
    let off = radius * (sweep / 2.0).cos() * sweep.signum();
    let center = Pt::new(mx - uy * off, my + ux * off);
    let angle = |p: Pt| (p.y - center.y).atan2(p.x - center.x);
    let (start, end) = if bulge > 0.0 { (angle(a), angle(b)) } else { (angle(b), angle(a)) };
    Some(Primitive::Arc { center, radius, start, end })
}

/// The arc's ends and the points where it reaches furthest along each axis.
fn arc_extremes(center: Pt, radius: f64, start: f64, end: f64) -> Vec<Pt> {
    let tau = std::f64::consts::TAU;
    let sweep = (end - start).rem_euclid(tau);
    let at = |a: f64| Pt::new(center.x + radius * a.cos(), center.y + radius * a.sin());
    let mut out = vec![at(start), at(end)];
    out.extend((0..4).map(|k| f64::from(k) * tau / 4.0).filter(|a| (a - start).rem_euclid(tau) <= sweep).map(at));
    out
}
/// The part of a text's area from share `a` to share `b` of its length, for a text turned by `rotation`.
pub fn along((lo, hi): (Pt, Pt), rotation: f64, a: f64, b: f64) -> (Pt, Pt) {
    let (sin, cos) = rotation.sin_cos();
    let level = cos.abs() >= sin.abs();
    let (a, b) = if (if level { cos } else { sin }) < 0.0 { (1.0 - b, 1.0 - a) } else { (a, b) };
    if level {
        let w = hi.x - lo.x;
        (Pt::new(lo.x + a * w, lo.y), Pt::new(lo.x + b * w, hi.y))
    } else {
        let h = hi.y - lo.y;
        (Pt::new(lo.x, lo.y + a * h), Pt::new(hi.x, lo.y + b * h))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lines put to a box of 10 by 4 mm, with what each has in it and whether it crosses.
    #[test]
    fn a_line_crosses_a_box_when_some_of_it_is_inside_and_only_touches_it_on_the_edge() {
        let p = |[x, y]: [f64; 2]| Pt::new(x, y);
        let (lo, hi) = (p([0.0, 0.0]), p([10.0, 4.0]));
        // (what, from, to, whether it touches or crosses, whether it crosses)
        let lines = [
            ("straight through", [-5.0, 2.0], [15.0, 2.0], true, true),
            ("past it", [-5.0, 6.0], [15.0, 6.0], false, false),
            ("slanting past a corner", [-3.0, 2.0], [2.0, 7.0], false, false),
            ("short of it", [-5.0, 2.0], [-1.0, 2.0], false, false),
            ("along an edge", [-5.0, 4.0], [15.0, 4.0], true, false),
            ("along an edge, a rounding inside", [-5.0, 4.0 - 1e-12], [15.0, 4.0 - 1e-12], true, false),
            ("along an edge, a rounding inside and slanting", [-5.0, 4.0 - 1e-9], [15.0, 4.0 - 2e-9], true, false),
            ("straight onto an edge", [5.0, 10.0], [5.0, 4.0], true, false),
            ("straight onto an edge, a rounding past it", [5.0, 10.0], [5.0, 4.0 - 1e-9], true, false),
            ("over the edge, ending inside", [5.0, 10.0], [5.0, 3.0], true, true),
            ("wholly inside", [2.0, 2.0], [8.0, 2.0], true, true),
            ("meeting one corner", [-2.0, 2.0], [2.0, 6.0], true, false),
            ("cutting 0.3 mm off a corner", [-5.0, 8.8], [105.0, -101.2], true, true),
            ("400 mm long, 10 mm of it inside", [-200.0, -98.0], [200.0, 102.0], true, true),
            ("a point inside", [5.0, 2.0], [5.0, 2.0], true, true),
            ("a point outside", [5.0, 6.0], [5.0, 6.0], false, false),
            ("from nowhere", [f64::NAN, 2.0], [15.0, 2.0], false, false),
            ("without an end", [5.0, 2.0], [f64::INFINITY, 2.0], false, false),
        ];
        for (what, a, b, touches, crosses) in lines {
            for (a, b) in [(p(a), p(b)), (p(b), p(a))] {
                assert_eq!(part_in_box(a, b, lo, hi).is_some(), touches, "{what}: {a:?} {b:?} touches");
                assert_eq!(crosses_box(a, b, lo, hi), crosses, "{what}: {a:?} {b:?} crosses");
            }
        }
        // A box turned inside out, as one shrunk by more than its size is, holds nothing.
        assert_eq!(part_in_box(p([5.0, 10.0]), p([5.0, -10.0]), hi, lo), None);
        assert_eq!(part_in_box(p([5.0, 10.0]), p([5.0, -10.0]), lo, hi), Some((0.3, 0.5)));
    }

    #[test]
    fn a_text_is_shared_out_along_the_way_it_reads() {
        let whole = (Pt::new(0.0, 0.0), Pt::new(10.0, 2.0));
        assert_eq!(along(whole, 0.0, 0.0, 0.5), (Pt::new(0.0, 0.0), Pt::new(5.0, 2.0)));
        assert_eq!(along(whole, std::f64::consts::PI, 0.0, 0.5), (Pt::new(5.0, 0.0), Pt::new(10.0, 2.0)));
        let up = (Pt::new(0.0, 0.0), Pt::new(2.0, 10.0));
        assert_eq!(along(up, std::f64::consts::FRAC_PI_2, 0.5, 1.0), (Pt::new(0.0, 5.0), Pt::new(2.0, 10.0)));
    }
}
