// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! Filled areas as triangles: closed outlines, and lines with a width.

use lyon_tessellation::geometry_builder::{BuffersBuilder, VertexBuffers};
use lyon_tessellation::math::point;
use lyon_tessellation::path::Path;
use lyon_tessellation::{FillOptions, FillTessellator, FillVertex};

pub(super) use lyon_tessellation::FillRule;

use super::Room;
use super::dashes::{Dashes, Layout};
use crate::own::doc::LwPolyline;
use crate::own::geom::{Bounds2, EPS, MAX_TESSELLATED_POINTS, Polyline, Vec2, line_line_infinite};

/// How far out two edges of a wide line may meet, in half widths; past it the corner is cut off.
const MITER_LIMIT: f64 = 10.0;

/// The most points of one area's outlines, and of the triangles of one wide line.
const MAX_POINTS: usize = 6_000_000;

/// The area inside closed `outlines` as triangles; `None` when it cannot be filled: too many points, or one that is not a
/// number. Outlines of less than three points have no area.
pub(super) fn filled(outlines: &[Vec<Vec2>], rule: FillRule) -> Option<Vec<Vec2>> {
    let all = || outlines.iter().flatten();
    if all().count() > MAX_POINTS || all().any(|p| !p.is_finite()) {
        return None;
    }
    // Worked out near the origin at one size, so it is as exact far out on the page and in a small area.
    let area = Bounds2::from_points(all().copied());
    let (middle, size) = (area.center(), area.width().max(area.height()));
    if !(size.is_finite() && size > 0.0) {
        return Some(Vec::new());
    }
    let scale = 1000.0 / size;
    let near = |p: Vec2| point(((p.x - middle.x) * scale) as f32, ((p.y - middle.y) * scale) as f32);
    let mut path = Path::builder();
    for outline in outlines.iter().filter(|o| o.len() > 2) {
        let mut pts = outline.iter().map(|p| near(*p));
        path.begin(pts.next()?);
        pts.for_each(|p| {
            path.line_to(p);
        });
        path.end(true);
    }
    let mut found: VertexBuffers<Vec2, u32> = VertexBuffers::new();
    let corner = |v: FillVertex<'_>| middle + Vec2::new(f64::from(v.position().x), f64::from(v.position().y)) * (1.0 / scale);
    let options = FillOptions::default().with_fill_rule(rule).with_tolerance(0.01);
    FillTessellator::new().tessellate_path(&path.build(), &options, &mut BuffersBuilder::new(&mut found, corner)).ok()?;
    Some(found.indices.iter().filter_map(|i| found.vertices.get(*i as usize).copied()).collect())
}

/// A point on the middle of a wide line: where it is, which way the line runs there, half its width and how far along.
#[derive(Clone, Copy)]
struct Sample {
    p: Vec2,
    dir: Vec2,
    half: f64,
    along: f64,
}

impl Sample {
    /// The two edges of the line here: left, right.
    fn edges(&self) -> (Vec2, Vec2) {
        let out = self.dir.perp() * self.half;
        (self.p + out, self.p - out)
    }
}

/// Points along the middle of each piece of `p`, its width running evenly from one end to the other. Curves are followed
/// until [`MAX_TESSELLATED_POINTS`] points are spent, then drawn straight.
fn pieces(p: &LwPolyline, tolerance: f64) -> Vec<Vec<Sample>> {
    let mut left = MAX_TESSELLATED_POINTS;
    let outline = Polyline { vertices: p.vertices.clone(), closed: p.closed };
    let mut out = Vec::new();
    for (i, piece) in outline.segments().iter().enumerate() {
        let v = p.vertices.get(i % p.vertices.len().max(1)).copied().unwrap_or_default();
        let (from, to) = if p.const_width > 0.0 { (p.const_width, p.const_width) } else { (v.start_width, v.end_width) };
        let mut pts = Vec::new();
        if left > 0 {
            piece.tessellate(tolerance, &mut pts)
        } else {
            pts.extend([piece.start(), piece.end()])
        }
        left = left.saturating_sub(pts.len());
        if pts.len() < 2 {
            continue;
        }
        let last = (pts.len() - 1) as f64;
        let ways: Vec<Vec2> = pts.iter().zip(pts.iter().skip(1)).map(|(a, b)| *b - *a).collect();
        let mut along = 0.0;
        let sample = |(k, q): (usize, &Vec2)| {
            let way = ways.get(k).or(ways.last()).copied().unwrap_or(Vec2::X);
            let s = Sample { p: *q, dir: way.normalized(), half: (from + (to - from) * (k as f64 / last)) / 2.0, along };
            along += ways.get(k).map_or(0.0, |w| w.len());
            s
        };
        out.push(pts.iter().enumerate().map(sample).collect());
    }
    out
}

/// The area between the edges of a stretch of a wide line.
fn band(out: &mut Vec<Vec2>, stretch: &[Sample]) {
    for (a, b) in stretch.iter().zip(stretch.iter().skip(1)) {
        let ((a0, a1), (b0, b1)) = (a.edges(), b.edges());
        out.extend_from_slice(&[a0, a1, b1, a0, b1, b0]);
    }
}

/// A line with a width as triangles, its corners filled.
pub(super) fn wide(p: &LwPolyline, tolerance: f64) -> Vec<Vec2> {
    let pieces = pieces(p, tolerance);
    let mut out = Vec::new();
    // A piece without length has no direction to join along: the ones on either side of it join each other.
    let mut ends: Vec<([Sample; 2], [Sample; 2])> = Vec::new();
    for piece in &pieces {
        band(&mut out, piece);
        if let ([a, b, ..], [.., c, d]) = (piece.as_slice(), piece.as_slice())
            && a.p.dist(b.p) > EPS
            && c.p.dist(d.p) > EPS
        {
            ends.push(([*a, *b], [*c, *d]));
        }
    }
    for ((_, arriving), (leaving, _)) in ends.iter().zip(ends.iter().skip(1)) {
        corner(&mut out, *arriving, *leaving);
    }
    if p.closed
        && ends.len() > 1
        && let (Some((_, arriving)), Some((leaving, _))) = (ends.last(), ends.first())
    {
        corner(&mut out, *arriving, *leaving);
    }
    out
}

/// Fill the corner between the piece whose last two points are `[before, end]` and the one that goes on with
/// `[start, after]`: their outer edges run on until they meet, or are joined straight across when that is too far out.
fn corner(out: &mut Vec<Vec2>, [before, end]: [Sample; 2], [start, after]: [Sample; 2]) {
    let widest = end.half.max(start.half);
    let turn = (end.p - before.p).normalized().cross((after.p - start.p).normalized());
    if widest <= 0.0 || turn.abs() <= 1e-12 {
        return;
    }
    let outer = |s: Sample| if turn > 0.0 { s.edges().1 } else { s.edges().0 };
    let (a0, a1, b0, b1) = (outer(before), outer(end), outer(start), outer(after));
    let c = end.p;
    let meet = line_line_infinite(a0, a1, b1, b0).filter(|(tip, t, u)| *t >= 1.0 - 1e-9 && *u >= 1.0 - 1e-9 && tip.dist(c) <= MITER_LIMIT * widest);
    match meet {
        Some((tip, ..)) => out.extend_from_slice(&[c, a1, tip, c, tip, b0]),
        None => out.extend_from_slice(&[c, a1, b0]),
    }
}

/// What a line with a width draws.
#[derive(Default)]
pub(super) struct WideLine {
    pub triangles: Vec<Vec2>,
    /// For each dot a line across the band, or one point where it has no width.
    pub dots: Vec<Vec<Vec2>>,
    /// Its middle; of a dashed one, of each dash.
    pub middles: Vec<Vec<Vec2>>,
}

/// A dashed line with a width; the pattern starts again at every corner.
pub(super) fn wide_dashed(p: &LwPolyline, tolerance: f64, dashes: &Dashes<'_>, room: &mut Room) -> WideLine {
    let mut out = WideLine::default();
    for piece in pieces(p, tolerance) {
        let len = piece.last().map_or(0.0, |s| s.along);
        for (from, to) in dashes.along(len, Layout::Open, room).unwrap_or_else(|| vec![(0.0, len)]) {
            let (Some(a), Some(b)) = (at(&piece, from), at(&piece, to)) else { continue };
            if to - from <= 1e-12 {
                let (left, right) = a.edges();
                out.dots.push(if a.half > 0.0 { vec![left, right] } else { vec![a.p] });
                continue;
            }
            let within = piece.iter().filter(|s| s.along > from && s.along < to).copied();
            let dash: Vec<Sample> = std::iter::once(a).chain(within).chain(std::iter::once(b)).collect();
            band(&mut out.triangles, &dash);
            out.middles.push(dash.iter().map(|s| s.p).collect());
            if out.triangles.len() > MAX_POINTS {
                return out;
            }
        }
    }
    out
}

/// The place `along` a piece.
fn at(piece: &[Sample], along: f64) -> Option<Sample> {
    let i = piece.partition_point(|s| s.along <= along).saturating_sub(1);
    let a = *piece.get(i)?;
    let Some(b) = piece.get(i + 1).filter(|b| b.along - a.along > 1e-15) else { return Some(a) };
    let t = ((along - a.along) / (b.along - a.along)).clamp(0.0, 1.0);
    Some(Sample { p: a.p + (b.p - a.p) * t, dir: (b.p - a.p).normalized(), half: a.half + (b.half - a.half) * t, along })
}
