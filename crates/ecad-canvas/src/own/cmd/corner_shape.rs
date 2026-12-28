// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! Corners rounded or cut off: where the two sides end, and what goes between them.

use super::path::{Path, shape};
use super::tangent::{Touched, touching_two};
use super::then::line;
use crate::own::doc::{self, EntityKind, LwPolyline};
use crate::own::geom::{
    Arc, Line, PI, PolyVertex, Segment, TAU, Vec2, arc_to_bulge, bulge_to_arc, ccw_sweep, circle_circle, line_circle, line_line_infinite,
};

/// What is done to a corner.
#[derive(Clone, Copy)]
pub(super) enum Cut {
    /// An arc of this radius; 0 makes the sides meet.
    Round(f64),
    /// A straight cut, this far back from the corner on each side.
    Straight(f64, f64),
    /// A straight cut this far back on the first side, at this angle to it.
    Angled(f64, f64),
}

impl Cut {
    /// The same cut with its lengths `n` times as long.
    pub(super) fn times(self, n: f64) -> Self {
        match self {
            Cut::Round(r) => Cut::Round(r * n),
            Cut::Straight(a, b) => Cut::Straight(a * n, b * n),
            Cut::Angled(a, angle) => Cut::Angled(a * n, angle),
        }
    }
}

/// Why a corner can't be made, in words.
type Refused = &'static str;

const PARALLEL: Refused = "Lines are parallel.";
const STRAIGHT_ONLY: Refused = "Fillet and chamfer work on straight polyline segments.";

impl Cut {
    fn is_round(self) -> bool {
        matches!(self, Cut::Round(_))
    }
    fn too_large(self) -> Refused {
        if self.is_round() { "Radius is too large." } else { "The chamfer distances are too large." }
    }
    /// How far back from the corner it starts on each side; the sides leave the corner along `u1` and `u2`.
    fn back(self, u1: Vec2, u2: Vec2) -> Result<[f64; 2], Refused> {
        let between = u1.dot(u2).clamp(-1.0, 1.0).acos();
        match self {
            Cut::Round(r) if r <= 1e-12 => Ok([0.0; 2]),
            Cut::Round(_) if between < 1e-9 || PI - between < 1e-9 => Err("The segments are parallel or in line."),
            Cut::Round(r) => Ok([r / (between / 2.0).tan(); 2]),
            Cut::Straight(a, b) => Ok([a, b]),
            Cut::Angled(a, angle) => {
                let b = a * angle.sin() / (between + angle).sin();
                let fits = between + angle < PI - 1e-9 && b.is_finite() && b >= 0.0;
                if fits { Ok([a, b]) } else { Err("The chamfer angle does not fit this corner.") }
            }
        }
    }
}

/// Where the first side ends and the second begins, and the bulge between.
struct Corner {
    ends: [Vec2; 2],
    bulge: f64,
}

impl Corner {
    /// The corner at `x` between two straight sides that are kept as far as `kept`.
    fn new(x: Vec2, kept: [Vec2; 2], cut: Cut) -> Result<Corner, Refused> {
        let [u1, u2] = kept.map(|k| (k - x).normalized());
        if u1 == Vec2::ZERO || u2 == Vec2::ZERO {
            return Err("The segments meet at a kept end; nothing to cut.");
        }
        let [d1, d2] = cut.back(u1, u2)?;
        if d1 > kept[0].dist(x) + 1e-9 || d2 > kept[1].dist(x) + 1e-9 {
            return Err(cut.too_large());
        }
        let bulge = if cut.is_round() && d1 > 0.0 { arc_to_bulge((-u1).cross(u2).atan2((-u1).dot(u2))) } else { 0.0 };
        Ok(Corner { ends: [x + u1 * d1, x + u2 * d2], bulge })
    }
    /// What goes between the sides as a shape of its own; `None`: they meet.
    fn between(&self) -> Option<EntityKind> {
        let [a, b] = self.ends;
        match bulge_to_arc(a, b, self.bulge) {
            Some((arc, ccw)) => Some(shape(&Segment::Arc { arc, ccw })),
            None => (!a.near(b, 1e-12)).then(|| line(a, b)),
        }
    }
}

/// A shape and where it was picked: that side of the corner is kept.
pub(super) type Picked<'a> = (&'a EntityKind, Vec2);

/// What becomes of two shapes at their corner.
pub(super) struct Made {
    pub(super) first: EntityKind,
    /// `None`: it is part of the first now, or the same shape.
    pub(super) second: Option<EntityKind>,
    pub(super) between: Option<EntityKind>,
}

/// The end of `l` on the side of `x` where it was picked.
fn kept(l: &Line, pick: Vec2, x: Vec2) -> Vec2 {
    if (l.a - x).dot(pick - x) >= (l.b - x).dot(pick - x) { l.a } else { l.b }
}

/// Where the straight line through `a` meets the one through `b`.
fn meeting(a: &Line, b: &Line) -> Result<Vec2, Refused> {
    line_line_infinite(a.a, a.b, b.a, b.b).map(|(x, ..)| x).ok_or(PARALLEL)
}

/// `a` and `b` with their corner made. When a polyline is one of them, it takes the other in: the first polyline does.
pub(super) fn join_at_corner(a: Picked, b: Picked, cut: Cut) -> Result<Made, Refused> {
    match (a.0, b.0) {
        (EntityKind::Line(l), EntityKind::Line(m)) => {
            let (l, m) = (Line::new(l.a.xy(), l.b.xy()), Line::new(m.a.xy(), m.b.xy()));
            let x = meeting(&l, &m)?;
            let keep = [kept(&l, a.1, x), kept(&m, b.1, x)];
            let corner = Corner::new(x, keep, cut)?;
            let [first, second] = [(l, 0), (m, 1)].map(|(whole, i)| {
                let (end, to) = (keep[i], corner.ends[i]);
                if end == whole.a { line(end, to) } else { line(to, end) }
            });
            Ok(Made { first, second: Some(second), between: corner.between() })
        }
        (EntityKind::LwPolyline(p), other) => polyline_and(p, a.1, other, b.1, cut, true),
        (EntityKind::Line(_), EntityKind::LwPolyline(p)) => polyline_and(p, b.1, a.0, a.1, cut, false),
        _ if !cut.is_round() => Err("CHAMFER works on lines and polylines; it cannot chamfer arcs or circles."),
        _ => curved(a, b, cut),
    }
}

/// The corners a side keeps, its end at the corner last.
struct Side {
    corners: Vec<PolyVertex>,
    /// They run against their polyline.
    turned: bool,
}

impl Side {
    fn end(&self) -> Vec2 {
        self.corners.last().map(|v| v.p).unwrap_or_default()
    }
}

/// The corners in the other order, each piece with its bulge and widths.
pub(super) fn turned(corners: &[PolyVertex]) -> Vec<PolyVertex> {
    let before = corners.iter().rev().skip(1).map(Some).chain([None]);
    corners.iter().rev().zip(before).map(|(v, b)| b.map_or(PolyVertex::new(v.p), |b| back(v.p, b))).collect()
}

fn back(p: Vec2, piece: &PolyVertex) -> PolyVertex {
    PolyVertex { p, bulge: -piece.bulge, start_width: piece.end_width, end_width: piece.start_width }
}

/// The polyline's corners without repeated ones, a closed one opened at its first.
fn opened(p: &LwPolyline) -> Vec<PolyVertex> {
    let first = p.vertices.first().filter(|_| p.closed).map(|v| PolyVertex { bulge: 0.0, ..*v });
    let mut corners: Vec<PolyVertex> = Vec::with_capacity(p.vertices.len() + 1);
    p.vertices.iter().copied().chain(first).for_each(|v| add(&mut corners, v));
    corners
}

/// Adds a corner; in the place of the last one, it only takes over what follows.
fn add(corners: &mut Vec<PolyVertex>, v: PolyVertex) {
    match corners.last_mut() {
        Some(last) if last.p.near(v.p, 1e-12) => *last = PolyVertex { p: last.p, ..v },
        _ => corners.push(v),
    }
}

/// The piece between two corners nearest `pick`.
fn piece_at(corners: &[PolyVertex], pick: Vec2) -> Option<(usize, Segment)> {
    let pieces = corners.iter().zip(corners.iter().skip(1)).map(|(v, w)| match bulge_to_arc(v.p, w.p, v.bulge) {
        Some((arc, ccw)) => Segment::Arc { arc, ccw },
        None => Segment::Line(Line::new(v.p, w.p)),
    });
    pieces.enumerate().min_by(|(_, a), (_, b)| a.closest(pick).dist(pick).total_cmp(&b.closest(pick).dist(pick)))
}

/// What a polyline keeps of the side of `x` where its piece `i` was picked.
fn side(corners: &[PolyVertex], i: usize, piece: &Line, pick: Vec2, x: Vec2) -> Side {
    if kept(piece, pick, x) == piece.a {
        Side { corners: corners.get(..=i).unwrap_or_default().to_vec(), turned: false }
    } else {
        Side { corners: turned(corners.get(i + 1..).unwrap_or_default()), turned: true }
    }
}

fn polyline_and(p: &LwPolyline, pick: Vec2, other: &EntityKind, other_pick: Vec2, cut: Cut, first: bool) -> Result<Made, Refused> {
    let mine = opened(p);
    let theirs = match other {
        EntityKind::Line(l) => vec![PolyVertex::new(l.a.xy()), PolyVertex::new(l.b.xy())],
        EntityKind::LwPolyline(o) => opened(o),
        _ => return Err("A polyline fillets or chamfers with a line, or with another segment of itself."),
    };
    let (i, piece) = piece_at(&mine, pick).ok_or("Select a polyline segment.")?;
    let (j, Segment::Line(their_piece)) = piece_at(&theirs, other_pick).ok_or("Select a polyline segment.")? else { return Err(STRAIGHT_ONLY) };
    let round =
        |corners: Vec<PolyVertex>| EntityKind::LwPolyline(LwPolyline { vertices: corners, closed: false, const_width: p.const_width, fill: None });
    let piece = match piece {
        Segment::Line(l) => l,
        Segment::Arc { .. } if matches!(cut, Cut::Round(r) if r <= 1e-12) => {
            let end = |x| side(&theirs, j, &their_piece, other_pick, x);
            let corners = cross_arc(&mine, (i, &piece, pick), (&their_piece, other_pick), end)?;
            return Ok(Made { first: round(corners), second: None, between: None });
        }
        Segment::Arc { .. } => return Err("A polyline's arc segment fillets with radius 0 only."),
    };
    let x = meeting(&piece, &their_piece)?;
    let (mine, theirs) = (side(&mine, i, &piece, pick, x), side(&theirs, j, &their_piece, other_pick, x));
    // The cut's first distance goes on the side picked first.
    let mut corner = Corner::new(x, if first { [mine.end(), theirs.end()] } else { [theirs.end(), mine.end()] }, cut)?;
    let between = corner.between();
    if !first {
        corner = Corner { ends: [corner.ends[1], corner.ends[0]], bulge: -corner.bulge };
    }
    let mut corners = mine.corners;
    if let Some(last) = corners.last_mut() {
        last.bulge = 0.0;
    }
    add(&mut corners, PolyVertex::with_bulge(corner.ends[0], corner.bulge));
    add(&mut corners, PolyVertex::new(corner.ends[1]));
    turned(&theirs.corners).into_iter().for_each(|v| add(&mut corners, v));
    Ok(Made { first: round(if mine.turned { turned(&corners) } else { corners }), second: None, between })
}

/// A polyline's arc `piece` cut where the line `other` crosses it, which goes on from there. Neither is made longer.
fn cross_arc(
    mine: &[PolyVertex], (i, piece, pick): (usize, &Segment, Vec2), (other, other_pick): (&Line, Vec2), theirs: impl Fn(Vec2) -> Side,
) -> Result<Vec<PolyVertex>, Refused> {
    let Segment::Arc { arc, .. } = piece else { return Err(STRAIGHT_ONLY) };
    let path = Path { segments: vec![*piece], closed: false };
    let circle = crate::own::geom::Circle::new(arc.center, arc.radius);
    let on = |x: &Vec2| path.nearest(*x).distance < 1e-9 * (1.0 + arc.radius);
    let far = |x: &Vec2| x.dist(pick) + x.dist(other_pick);
    let crossed = line_circle(other, &circle).into_iter().map(|(x, _)| x).filter(on).min_by(|a, b| far(a).total_cmp(&far(b)));
    let x = crossed.ok_or("The line does not cross the polyline's arc segment.")?;
    let (at, whole) = (path.nearest(x).length, path.len());
    let bulge = |length: f64| {
        let turn = length / arc.radius;
        arc_to_bulge(if mine.get(i).is_some_and(|v| v.bulge < 0.0) { -turn } else { turn })
    };
    let theirs = theirs(x);
    let mut out = Vec::new();
    if path.nearest(pick).length <= at {
        out.extend(mine.get(..=i).unwrap_or_default());
        out.last_mut().into_iter().for_each(|v: &mut PolyVertex| v.bulge = bulge(at));
        add(&mut out, PolyVertex::new(x));
        turned(&theirs.corners).into_iter().for_each(|v| add(&mut out, v));
    } else {
        theirs.corners.into_iter().for_each(|v| add(&mut out, v));
        out.last_mut().into_iter().for_each(|v| v.bulge = 0.0);
        add(&mut out, PolyVertex::with_bulge(x, bulge(whole - at)));
        out.extend(mine.get(i + 1..).unwrap_or_default());
    }
    Ok(out)
}

/// The corner between two pieces of one polyline, next to each other or with one between them, which goes.
pub(super) fn corner_within(p: &LwPolyline, picks: [Vec2; 2], cut: Cut) -> Result<Made, Refused> {
    let mut corners = opened(p);
    let [a, b] = picks.map(|pick| piece_at(&corners, pick).map(|(i, _)| i));
    let (a, b) = a.zip(b).filter(|(a, b)| a != b).ok_or("Select two different segments of the polyline.")?;
    let n = corners.len() - 1;
    // How many pieces lie from one to the other.
    let on = |from: usize, to: usize| if p.closed { Some((to + n - from) % n) } else { to.checked_sub(from) };
    let near = |steps: Option<usize>| steps.filter(|s| *s <= 2);
    let (i, steps, in_order) = match (near(on(a, b)), near(on(b, a))) {
        (Some(s), other) if other.is_none_or(|o| s <= o) => (a, s, true),
        (_, Some(s)) => (b, s, false),
        _ => return Err("The segments must be adjacent or separated by one segment."),
    };
    // Turned so that nothing of a closed one goes past its first corner.
    let i = if p.closed {
        corners.pop();
        corners.rotate_left(i);
        corners.extend(corners.first().copied());
        0
    } else {
        i
    };
    let straight = |i: usize| match (corners.get(i), corners.get(i + 1)) {
        (Some(v), Some(w)) if v.bulge.abs() <= 1e-12 => Ok(Line::new(v.p, w.p)),
        _ => Err(STRAIGHT_ONLY),
    };
    let (l, m) = (straight(i)?, straight(i + steps)?);
    let x = if steps == 1 { l.b } else { meeting(&l, &m).map_err(|_| "The segments are parallel.")? };
    let mut corner = Corner::new(x, if in_order { [l.a, m.b] } else { [m.b, l.a] }, cut)?;
    let between = corner.between();
    if !in_order {
        corner = Corner { ends: [corner.ends[1], corner.ends[0]], bulge: -corner.bulge };
    }
    let mut out: Vec<PolyVertex> = corners.get(..=i).unwrap_or_default().to_vec();
    add(&mut out, PolyVertex::with_bulge(corner.ends[0], corner.bulge));
    add(&mut out, PolyVertex::new(corner.ends[1]));
    corners.iter().skip(i + steps + 1).for_each(|v| add(&mut out, *v));
    if p.closed {
        out.pop();
    }
    Ok(Made { first: EntityKind::LwPolyline(LwPolyline { vertices: out, ..p.clone() }), second: None, between })
}

/// Every corner between two straight pieces of `p` made, but those that don't fit beside their neighbours; with how many.
pub(super) fn every_corner(p: &LwPolyline, cut: Cut) -> (EntityKind, usize) {
    let n = p.vertices.len();
    let at = |i: usize| p.vertices.get(i % n.max(1)).copied().unwrap_or_default();
    let inner = |i: &usize| n > 2 && (p.closed || (*i > 0 && i + 1 < n));
    let mut backs: Vec<Option<([f64; 2], [Vec2; 2])>> = (0..n)
        .map(|i| {
            let (before, v, after) = (at(i + n - 1), at(i), at(i + 1));
            let straight = before.bulge.abs() <= 1e-12 && v.bulge.abs() <= 1e-12;
            let away = [(before.p - v.p).normalized(), (after.p - v.p).normalized()];
            let turns = straight && !away.contains(&Vec2::ZERO) && away[0].dot(away[1]).abs() < 1.0 - 1e-9;
            Some(i).filter(inner).filter(|_| turns).and_then(|_| cut.back(away[0], away[1]).ok()).filter(|d| d[0] + d[1] > 1e-12).map(|d| (d, away))
        })
        .collect();
    for i in 0..n {
        let j = (i + 1) % n;
        let taken = |i: usize, side: usize| backs.get(i).copied().flatten().map_or(0.0, |(d, _)| d[side]);
        if taken(i, 1) + taken(j, 0) > at(i).p.dist(at(j).p) + 1e-9 {
            backs.iter_mut().enumerate().filter(|(k, _)| *k == i || *k == j).for_each(|(_, b)| *b = None);
        }
    }
    let mut vertices = Vec::with_capacity(2 * n);
    for (v, back) in p.vertices.iter().zip(&backs) {
        let Some((d, away)) = back else {
            vertices.push(*v);
            continue;
        };
        let bulge = if cut.is_round() { arc_to_bulge((-away[0]).cross(away[1]).atan2((-away[0]).dot(away[1]))) } else { 0.0 };
        vertices.push(PolyVertex { p: v.p + away[0] * d[0], bulge, ..*v });
        vertices.push(PolyVertex { p: v.p + away[1] * d[1], ..*v });
    }
    (EntityKind::LwPolyline(LwPolyline { vertices, ..p.clone() }), backs.iter().flatten().count())
}

/// Lines, arcs and circles, one of them curved. A circle stays whole.
fn curved(a: Picked, b: Picked, cut: Cut) -> Result<Made, Refused> {
    const UNKNOWN: Refused = "Fillet works on lines, arcs, circles and polylines.";
    let r = if let Cut::Round(r) = cut { r } else { 0.0 };
    let touched = |(k, pick): Picked| match k {
        EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Circle(_) => Touched::from_kind(k, pick).ok_or(UNKNOWN),
        _ => Err(UNKNOWN),
    };
    let (on_a, on_b) = (touched(a)?, touched(b)?);
    let (circle, ends) = if r <= 1e-12 {
        let crossed: Vec<Vec2> = match (&on_a, &on_b) {
            (Touched::Line(l), Touched::Circle(c)) | (Touched::Circle(c), Touched::Line(l)) => {
                line_circle(l, c).into_iter().map(|(x, _)| x).collect()
            }
            (Touched::Circle(c), Touched::Circle(d)) => circle_circle(c, d),
            (Touched::Line(l), Touched::Line(m)) => vec![meeting(l, m)?],
        };
        let far = |x: &Vec2| x.dist(a.1) + x.dist(b.1);
        let x = crossed.into_iter().min_by(|x, y| far(x).total_cmp(&far(y))).ok_or("The objects do not intersect.")?;
        (None, [x, x])
    } else {
        let c = touching_two(on_a, a.1, on_b, b.1, r).ok_or("Radius is too large.")?;
        (Some(c), [on_a.touch(&c), on_b.touch(&c)])
    };
    let ((first, came), (second, came_too)) = (kept_to(a, ends[0]), kept_to(b, ends[1]));
    let between = circle.map(|c| {
        let round = |t: Vec2| (t - c.center).perp();
        let [from, to] = ends.map(|t| c.center.angle_to(t));
        // It goes on the way the first side arrives, and out as the second came.
        let ccw = match (came, came_too) {
            (Some(way), _) => round(ends[0]).dot(way) > 0.0,
            (None, Some(way)) => round(ends[1]).dot(-way) > 0.0,
            _ => ccw_sweep(from, to) <= PI,
        };
        let (start, end) = if ccw { (from, to) } else { (to, from) };
        shape(&Segment::Arc { arc: Arc::new(c.center, c.radius, start, end), ccw: true })
    });
    Ok(Made { first, second: Some(second), between })
}

/// The shape as far as `t`, from the side it was picked on, and the way it arrives there; a circle as it is.
fn kept_to((k, pick): Picked, t: Vec2) -> (EntityKind, Option<Vec2>) {
    match k {
        EntityKind::Line(l) => {
            let l = Line::new(l.a.xy(), l.b.xy());
            let keep = kept(&l, pick, t);
            let way = (t - keep).normalized();
            if way == Vec2::ZERO {
                return (k.clone(), None);
            }
            (if keep == l.a { line(keep, t) } else { line(t, keep) }, Some(way))
        }
        EntityKind::Arc(a) => {
            let arc = Arc::new(a.center.xy(), a.radius, a.start, a.end);
            let at = arc.center.angle_to(t);
            let ccw = (t - arc.center).perp().normalized();
            let from_start = if arc.contains_angle(at) {
                (arc.center.angle_to(pick) - arc.start).rem_euclid(TAU) <= (at - arc.start).rem_euclid(TAU)
            } else {
                ccw_sweep(arc.end, at) <= ccw_sweep(at, arc.start)
            };
            let (start, end) = if from_start { (arc.start, at) } else { (at, arc.end) };
            let kind = EntityKind::Arc(doc::Arc { start, end, ..a.clone() });
            (kind, Some(if from_start { ccw } else { -ccw }))
        }
        _ => (k.clone(), None),
    }
}
