//! A part's outline: what it covers, traced from SolidCraft's silhouette of it and put on the lines of its view.
//!
//! # Semantics
//! - The silhouette is a picture of filled rows. Its edge is traced and thinned to the corners that matter. A side along a drawn
//!   line is that line, of several the outermost, as nothing is drawn outside the outline. Any other corner is moved to the end of
//!   a drawn line, or else onto one, when one is within [`REACH_PX`] pixels. So a straight side is exact, and what follows no line
//!   is right to about a pixel.
//! - A ring round a drawn circle is that circle; a stretch between two corners on one drawn arc is that arc, also a rounding smaller
//!   than a pixel between two sides.
//! - A ring of fewer than [`MIN_PIXELS`] pixels is left out.
//!
//! Excludes: the lines themselves (`picture`) and the one order they are written in (`part_view`).

use std::collections::BTreeMap;
use std::f64::consts::TAU;

use crate::part_view::{Line, Mm, Region};
use crate::picture::{Curve, Nearby, distance, in_span, length, off_line, on_circle, thin};

/// How far a corner is moved to a drawn line, in pixels.
const REACH_PX: f64 = 1.6;
/// How far the thinned ring may lie from the traced one, in pixels.
const THIN_PX: f64 = 0.8;
/// The shortest side laid on a line, in pixels, how much of it the line has to run along, and how far from the side's end, in pixels,
/// the line's own may be to end it.
const SIDE_PX: f64 = 4.0;
const ALONG: f64 = 0.6;
const END_PX: f64 = 3.0;
/// The smallest ring kept, in pixels.
const MIN_PIXELS: f64 = 4.0;
/// The longest way round that one arc of an outline takes, so that its middle point tells which way it goes.
const LONGEST_ARC: f64 = 0.9 * TAU;

/// A corner of the traced edge: column and row, from the picture's top-left corner.
type Pixel = (i64, i64);

/// The filled parts of each row, as pairs of columns, from the top row down.
pub type Rows = Vec<Vec<[i64; 2]>>;

/// The closed edges of the filled pixels, each with the filling on one side. An outer edge and the edge of a hole run opposite ways.
fn traced(rows: &Rows) -> Vec<Vec<Pixel>> {
    let mut next: BTreeMap<Pixel, Vec<Pixel>> = BTreeMap::new();
    let mut edge = |a: Pixel, b: Pixel| next.entry(a).or_default().push(b);
    let none: &[[i64; 2]] = &[];
    for y in 0..=rows.len() {
        let above = y.checked_sub(1).and_then(|i| rows.get(i)).map_or(none, Vec::as_slice);
        let here = rows.get(y).map_or(none, Vec::as_slice);
        let row = y as i64;
        for [a, b] in here {
            edge((*a, row + 1), (*a, row));
            edge((*b, row), (*b, row + 1));
        }
        // Where only one of the two rows is filled there is an edge between them.
        let mut ends: Vec<i64> = above.iter().chain(here).flatten().copied().collect();
        ends.sort_unstable();
        ends.dedup();
        let filled = |spans: &[[i64; 2]], x: i64| spans.iter().any(|[a, b]| *a <= x && x < *b);
        for pair in ends.windows(2) {
            let [a, b] = pair else { continue };
            match (filled(above, *a), filled(here, *a)) {
                (false, true) => edge((*a, row), (*b, row)),
                (true, false) => edge((*b, row), (*a, row)),
                _ => {}
            }
        }
    }
    let mut rings = Vec::new();
    while let Some(start) = next.keys().next().copied() {
        let mut ring = vec![start];
        let mut at = start;
        while let Some(to) = next.get_mut(&at).and_then(Vec::pop) {
            if next.get(&at).is_some_and(Vec::is_empty) {
                next.remove(&at);
            }
            if to == start {
                break;
            }
            ring.push(to);
            at = to;
        }
        if ring.len() > 3 {
            rings.push(ring);
        }
    }
    rings
}

/// Twice the area of `ring`, more than 0 when it runs anticlockwise.
fn area(ring: &[Mm]) -> f64 {
    let after = ring.iter().skip(1).chain(ring.first());
    ring.iter().zip(after).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum()
}

fn is_inside(p: Mm, ring: &[Mm]) -> bool {
    let after = ring.iter().skip(1).chain(ring.first());
    let crossed = |(a, b): (&Mm, &Mm)| (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
    ring.iter().zip(after).filter(|(a, b)| crossed((a, b))).count() % 2 == 1
}

/// What the picture `rows` covers. `place` gives a corner of a pixel (column, row from the top) its place on the part, without
/// mirroring it; `pixel` is a pixel's side in millimetres and `curves` the lines drawn of the part.
pub fn regions(rows: &Rows, place: &dyn Fn(Mm) -> Mm, pixel: f64, curves: &[Curve]) -> Vec<Region> {
    let snap = Snap::of(curves, REACH_PX * pixel);
    let mut outer: Vec<(Vec<Mm>, Region)> = Vec::new();
    let mut holes: Vec<(Vec<Mm>, Line)> = Vec::new();
    let rings: Vec<Vec<Mm>> = traced(rows).into_iter().map(|r| r.into_iter().map(|(x, y)| place([x as f64, y as f64])).collect()).collect();
    for ring in rings {
        let twice = area(&ring);
        if twice.abs() < 2.0 * MIN_PIXELS * pixel * pixel {
            continue;
        }
        let line = snap.ring(&ring, pixel);
        // The filling is on the right of an edge, so an outer one runs clockwise.
        if twice < 0.0 { outer.push((ring, Region { outer: line, holes: Vec::new() })) } else { holes.push((ring, line)) }
    }
    for (ring, line) in holes {
        // The middle of an edge is on no other ring's corner.
        let Some(p) = ring.first().zip(ring.get(1)).map(|(a, b)| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]) else { continue };
        let holder = outer.iter_mut().filter(|(o, _)| is_inside(p, o)).min_by(|a, b| area(&a.0).abs().total_cmp(&area(&b.0).abs()));
        if let Some((_, r)) = holder {
            r.holes.push(line);
        }
    }
    outer.into_iter().map(|(_, r)| r).collect()
}

/// The drawn line a side of a ring lies on, in the ring's direction.
#[derive(Debug, Clone, Copy)]
struct Side {
    from: Mm,
    to: Mm,
}

impl Side {
    fn way(&self) -> Mm {
        [self.to[0] - self.from[0], self.to[1] - self.from[1]]
    }

    /// The place on the line, or on it made longer, nearest to `p`.
    fn beside(&self, p: Mm) -> Mm {
        let ([x, y], [dx, dy]) = (self.from, self.way());
        let t = ((p[0] - x) * dx + (p[1] - y) * dy) / (dx * dx + dy * dy);
        [x + t * dx, y + t * dy]
    }

    /// Where the two lines cross, made longer as need be.
    fn crosses(&self, other: &Side) -> Option<Mm> {
        let ([ax, ay], [bx, by]) = (self.way(), other.way());
        let across = ax * by - ay * bx;
        if across.abs() < 0.05 * length([ax, ay]) * length([bx, by]) {
            return None;
        }
        let t = ((other.from[0] - self.from[0]) * by - (other.from[1] - self.from[1]) * bx) / across;
        Some([self.from[0] + t * ax, self.from[1] + t * ay])
    }
}

/// The drawn lines, ready to move corners to.
struct Snap<'a> {
    curves: &'a [Curve],
    nearby: Nearby,
    /// The ends of the lines and arcs, by x.
    ends: Vec<Mm>,
    reach: f64,
}

impl<'a> Snap<'a> {
    fn of(curves: &'a [Curve], reach: f64) -> Snap<'a> {
        let mut ends: Vec<Mm> = curves
            .iter()
            .flat_map(|c| match *c {
                Curve::Line { a, b } => [a, b],
                Curve::Arc { centre, radius, from, to } => [on_circle(centre, radius, from), on_circle(centre, radius, to)],
            })
            .collect();
        ends.sort_by(|a, b| a[0].total_cmp(&b[0]));
        Snap { curves, nearby: Nearby::of(curves, reach), ends, reach }
    }

    /// The traced `ring` as a boundary on the drawn lines.
    fn ring(&self, ring: &[Mm], pixel: f64) -> Line {
        if let Some(c) = self.whole_circle(ring) {
            return c;
        }
        // Thinned in two halves, from a corner to the one farthest from it, as a closed ring has no ends.
        let Some(first) = ring.first().copied() else { return Line::Path(Vec::new()) };
        let far = ring.iter().enumerate().max_by(|a, b| distance(*a.1, first).total_cmp(&distance(*b.1, first))).map_or(0, |(i, _)| i);
        let mut closed = ring.to_vec();
        closed.push(first);
        let mut kept: Vec<usize> = thin(closed.get(..=far).unwrap_or_default(), THIN_PX * pixel);
        kept.extend(thin(closed.get(far..).unwrap_or_default(), THIN_PX * pixel).into_iter().skip(1).map(|i| i + far));
        // Each side with the line it lies on, then each corner as where the side before it ends and the one after it starts.
        let sides: Vec<(&[Mm], Option<Side>)> = (kept.windows(2))
            .map(|w| w.first().zip(w.get(1)).and_then(|(a, b)| closed.get(*a..=*b)).unwrap_or_default())
            .map(|traced| (traced, self.side(traced, pixel)))
            .collect();
        let corners: Vec<[Mm; 2]> = (sides.iter())
            .zip(sides.iter().cycle().skip(sides.len().saturating_sub(1)))
            .filter_map(|((traced, after), (_, before))| Some(self.meeting(*traced.first()?, before.as_ref(), after.as_ref(), END_PX * pixel)))
            .collect();
        let mut path: Vec<(Mm, Option<(usize, Mm)>)> = Vec::new();
        for (i, ([ends, starts], (traced, _))) in corners.iter().zip(&sides).enumerate() {
            if distance(*ends, *starts) > 1e-3 {
                path.push((*ends, self.rounding(*ends, *starts)));
            }
            let to = corners.get(i + 1).or(corners.first()).map_or(*starts, |c| c[0]);
            path.push((*starts, self.arc(*starts, to, traced)));
        }
        self.joined(&path)
    }

    /// The drawn line the `traced` side lies on, the outermost of several.
    fn side(&self, traced: &[Mm], pixel: f64) -> Option<Side> {
        let (a, b) = (*traced.first()?, *traced.last()?);
        let length = distance(a, b);
        if length < SIDE_PX * pixel {
            return None;
        }
        let u = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
        // How far along the side and, to its left, which is outside, how far off it.
        let along = |p: Mm| (p[0] - a[0]) * u[0] + (p[1] - a[1]) * u[1];
        let off = |p: Mm| (p[1] - a[1]) * u[0] - (p[0] - a[0]) * u[1];
        let mut found: Vec<(f64, Side)> = Vec::new();
        for i in [0.5, 0.25, 0.75].into_iter().flat_map(|f| self.nearby.at([a[0] + f * (b[0] - a[0]), a[1] + f * (b[1] - a[1])])) {
            let Some(Curve::Line { a: p, b: q }) = self.curves.get(i) else { continue };
            let (p, q) = if along(*p) <= along(*q) { (*p, *q) } else { (*q, *p) };
            let run = along(q) - along(p);
            // Where the line passes the side's two ends.
            let slope = (off(q) - off(p)) / run.max(1e-9);
            let passes = [0.0, length].map(|s| off(p) + slope * (s - along(p)));
            if run >= pixel && passes.iter().all(|d| d.abs() < self.reach) {
                found.push(((passes[0] + passes[1]) / 2.0, Side { from: p, to: q }));
            }
        }
        found.sort_by(|x, y| y.0.total_cmp(&x.0));
        found.iter().enumerate().find_map(|(i, (at, first))| {
            // A line in pieces is one.
            let pieces = found.iter().skip(i).take_while(|(o, _)| (at - o).abs() < 0.02).map(|(_, s)| *s);
            let (mut covered, mut whole) = (0.0, *first);
            let mut pieces: Vec<Side> = pieces.collect();
            pieces.sort_by(|x, y| along(x.from).total_cmp(&along(y.from)));
            let mut reached = 0.0;
            for s in pieces {
                covered += (along(s.to).min(length) - along(s.from).max(reached)).max(0.0);
                reached = along(s.to).max(reached);
                if along(s.from) < along(whole.from) {
                    whole.from = s.from;
                }
                if along(s.to) > along(whole.to) {
                    whole.to = s.to;
                }
            }
            (covered >= ALONG * length).then_some(whole)
        })
    }

    /// Where the side `before` ends and the side `after` starts that meet at the traced corner `p`: at the lines' own ends when those are
    /// within `near`, else where the lines cross, else beside `p`.
    fn meeting(&self, p: Mm, before: Option<&Side>, after: Option<&Side>, near: f64) -> [Mm; 2] {
        let end = |e: Mm| Some(e).filter(|e| distance(*e, p) < near);
        match (before, after) {
            (None, None) => [self.corner(p); 2],
            (Some(b), None) => [end(b.to).unwrap_or_else(|| b.beside(p)); 2],
            (None, Some(a)) => [end(a.from).unwrap_or_else(|| a.beside(p)); 2],
            (Some(b), Some(a)) => match (end(b.to), end(a.from), b.crosses(a).and_then(end)) {
                (Some(x), Some(y), _) => [x, y],
                (_, _, Some(x)) => [x; 2],
                (x, y, None) => [x.unwrap_or_else(|| b.beside(p)), y.unwrap_or_else(|| a.beside(p))],
            },
        }
    }

    /// The drawn circle the whole ring runs round.
    fn whole_circle(&self, ring: &[Mm]) -> Option<Line> {
        let low = ring.iter().fold([f64::INFINITY; 2], |m, p| [m[0].min(p[0]), m[1].min(p[1])]);
        let high = ring.iter().fold([f64::NEG_INFINITY; 2], |m, p| [m[0].max(p[0]), m[1].max(p[1])]);
        // One round it passes by its first corner.
        self.nearby.at(*ring.first()?).find_map(|i| {
            let Curve::Arc { centre, radius, .. } = *self.curves.get(i)? else { return None };
            let fits = (0..2).all(|k| (centre[k] - radius - low[k]).abs() < self.reach && (centre[k] + radius - high[k]).abs() < self.reach);
            (fits && ring.iter().all(|p| (distance(*p, centre) - radius).abs() < self.reach)).then_some(Line::Circle { centre, radius })
        })
    }

    /// Where the traced corner `p` really is: the nearest end of a line, or else the nearest place on one.
    fn corner(&self, p: Mm) -> Mm {
        let from = self.ends.partition_point(|e| e[0] < p[0] - self.reach);
        let near = self.ends.iter().skip(from).take_while(|e| e[0] <= p[0] + self.reach);
        let nearest = near.map(|e| (*e, distance(*e, p))).min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((e, _)) = nearest.filter(|(_, d)| *d < self.reach) {
            return e;
        }
        let on = |c: &Curve| match *c {
            Curve::Line { a, b } => {
                let d = [b[0] - a[0], b[1] - a[1]];
                let t = (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1])).clamp(0.0, 1.0);
                Some([a[0] + t * d[0], a[1] + t * d[1]])
            }
            Curve::Arc { centre, radius, from, to } => {
                let t = (p[1] - centre[1]).atan2(p[0] - centre[0]);
                in_span(t, from, to, 0.0).then(|| on_circle(centre, radius, t))
            }
        };
        let nearest =
            self.nearby.at(p).filter_map(|i| self.curves.get(i)).filter_map(on).map(|q| (q, distance(q, p))).min_by(|a, b| a.1.total_cmp(&b.1));
        nearest.filter(|(_, d)| *d < self.reach).map_or(p, |(q, _)| q)
    }

    /// The drawn arc, at most half round, whose two ends are `a` and `b`, and its middle.
    fn rounding(&self, a: Mm, b: Mm) -> Option<(usize, Mm)> {
        self.nearby.at(a).find_map(|i| {
            let Curve::Arc { centre, radius, from, to } = *self.curves.get(i)? else { return None };
            let ends = [from, to].map(|t| on_circle(centre, radius, t));
            let meets = |p: Mm, q: Mm| distance(p, ends[0]) < 0.02 && distance(q, ends[1]) < 0.02;
            (to - from <= TAU / 2.0 && (meets(a, b) || meets(b, a))).then(|| (i, on_circle(centre, radius, (from + to) / 2.0)))
        })
    }

    /// The drawn arc that runs from `a` to `b` along the traced edge between them, and its middle.
    fn arc(&self, a: Mm, b: Mm, traced: &[Mm]) -> Option<(usize, Mm)> {
        if traced.len() < 3 {
            return None;
        }
        let off = |p: Mm| traced.windows(2).filter_map(|w| Some(off_line(p, *w.first()?, *w.get(1)?))).fold(f64::INFINITY, f64::min);
        let straight = off([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]);
        let middles = self.nearby.at(a).filter_map(|i| {
            let Curve::Arc { centre, radius, from, to } = *self.curves.get(i)? else { return None };
            if [a, b].iter().any(|p| (distance(*p, centre) - radius).abs() > 0.02) {
                return None;
            }
            let angle = |p: Mm| (p[1] - centre[1]).atan2(p[0] - centre[0]);
            let half = (angle(b) - angle(a)).rem_euclid(TAU) / 2.0;
            // One way round or the other.
            let ways = [angle(a) + half, angle(a) + half + TAU / 2.0];
            let there = ways.into_iter().filter(|t| in_span(*t, from, to, 0.05)).map(|t| on_circle(centre, radius, t));
            there.map(|m| (i, m, off(m))).min_by(|x, y| x.2.total_cmp(&y.2))
        });
        middles.min_by(|x, y| x.2.total_cmp(&y.2)).filter(|(_, _, d)| *d < self.reach && *d <= straight + 1e-9).map(|(i, m, _)| (i, m))
    }

    /// The closed path with the stretches on one arc made one, and corners on a straight line left out.
    fn joined(&self, path: &[(Mm, Option<(usize, Mm)>)]) -> Line {
        let mut out: Vec<(Mm, Option<(usize, Mm)>)> = Vec::new();
        for (at, via) in path {
            let end = *at;
            let joins = match (out.last(), via) {
                (Some((from, Some((i, _)))), Some((j, m))) if i == j => self.one_arc(*i, *from, end, *m),
                _ => None,
            };
            if let (Some(way), Some((_, Some((_, m))))) = (joins, out.last_mut()) {
                *m = way;
                continue;
            }
            if via.is_none() {
                // A corner between two straight pieces of one line is none.
                while let [.., (a, None), (b, None)] = out.as_slice() {
                    if off_line(*b, *a, end) > 0.005 {
                        break;
                    }
                    out.pop();
                }
            }
            out.push((*at, *via));
        }
        // An arc made longer needs the middle of all of it.
        let ends: Vec<Mm> = out.iter().skip(1).chain(out.first()).map(|(p, _)| *p).collect();
        let points = out.into_iter().zip(ends).map(|((a, via), b)| (a, via.map(|(i, m)| self.middle(i, a, b, m).unwrap_or(m))));
        Line::Path(points.collect())
    }

    /// Whether the arc `i` from `from` past `at` and `beyond` is short enough to be one: a point on it that tells its way.
    fn one_arc(&self, i: usize, from: Mm, at: Mm, beyond: Mm) -> Option<Mm> {
        let Some(Curve::Arc { centre, .. }) = self.curves.get(i) else { return None };
        let angle = |p: Mm| (p[1] - centre[1]).atan2(p[0] - centre[0]);
        let first = (angle(at) - angle(from) + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0;
        let then = (angle(beyond) - angle(at) + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0;
        (first.signum() == then.signum() && (first + 2.0 * then).abs() < LONGEST_ARC).then_some(at)
    }

    /// The middle of the arc `i` from `a` to `b` by way of `via`.
    fn middle(&self, i: usize, a: Mm, b: Mm, via: Mm) -> Option<Mm> {
        let Some(Curve::Arc { centre, radius, .. }) = self.curves.get(i) else { return None };
        let angle = |p: Mm| (p[1] - centre[1]).atan2(p[0] - centre[0]);
        let round = |p: Mm| (angle(p) - angle(a)).rem_euclid(TAU);
        let (way, all) = (round(via), round(b));
        let half = if way < all { all / 2.0 } else { (all - TAU) / 2.0 };
        Some(on_circle(*centre, *radius, angle(a) + half))
    }
}
