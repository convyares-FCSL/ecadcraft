// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! What TRIM takes off one shape, and what EXTEND adds to it.
//!
//! # Semantics
//! - A trim takes the piece picked, from the cut before it to the cut after it.
//! - An extend takes the end nearer the pick, straight on or round its circle, to the first edge ahead.
//! - A cut within [`ON_CUT`] of the pick is passed over: which side was meant can't be told.
//! - A polyline that is one of the edges also cuts itself: at its corners and where it crosses itself.

use std::collections::HashSet;

use super::path::{Path, along, shape};
use crate::own::doc::{Drawing, Entity, EntityKind, Handle, LwPolyline};
use crate::own::geom::{Arc, Bounds2, EPS, Line, PolyVertex, Segment, TAU, Vec2, arc_to_bulge, intersect_segments, norm_angle};
use crate::own::session::EngineError;
use crate::own::snap::{MAX_BLOCK_LEAVES, outlines};

/// How near a cut a pick is on it, along the shape.
pub(super) const ON_CUT: f64 = 5e-7;
/// Two lines of a polyline this near to parallel run on as one: the corner between them does not cut it.
const STRAIGHT: f64 = 1e-8;
/// Most pairs of segments looked at for where a polyline crosses itself.
const MAX_PAIRS: usize = 1 << 24;
/// How far an edge that runs on goes.
const FAR: f64 = 1e8;

/// Why a shape is not trimmed or extended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Refusal {
    Locked,
    Gone,
    CannotTrim,
    CannotExtend,
    /// No edge crosses it: Quick mode erases it.
    NoCut,
    NothingAhead,
    OnCut,
    CutOnce,
    TooLong,
}

impl From<Refusal> for EngineError {
    fn from(r: Refusal) -> Self {
        EngineError::Other(
            match r {
                Refusal::Locked => "The object is on a locked layer.",
                Refusal::Gone => "no such object",
                Refusal::CannotTrim => "Cannot trim that object.",
                Refusal::CannotExtend => "Cannot extend that object.",
                Refusal::NoCut => "Object does not intersect a cutting edge.",
                Refusal::NothingAhead => "Object does not intersect an edge.",
                Refusal::OnCut => "The pick is on the cut: nothing to trim.",
                Refusal::CutOnce => "Curve must intersect cutting edges at least twice.",
                Refusal::TooLong => "Too many segments to trim the polyline where it crosses itself.",
            }
            .into(),
        )
    }
}

/// What shapes are trimmed or extended to.
pub(super) struct Edges<'a> {
    /// `None`: every shape that shows.
    pub(super) only: Option<&'a [Handle]>,
    /// Shapes that are no edge, as they only mark others.
    pub(super) marks: HashSet<Handle>,
    /// Lines and open polylines run on past their ends, and arcs all round.
    pub(super) run_on: bool,
}

impl Edges<'_> {
    pub(super) fn has(&self, h: Handle) -> bool {
        self.only.is_none_or(|o| o.contains(&h))
    }

    /// The lines and arcs of all but the shape `except`. A placed block counts by what it draws.
    pub(super) fn segments(&self, d: &Drawing, except: Handle) -> Vec<Segment> {
        let mut out = Vec::new();
        // One count for all the blocks together: this is asked for every place of the cursor.
        let mut budget = MAX_BLOCK_LEAVES;
        let mut add = |e: &Entity| {
            if e.handle != except && d.is_visible(e) {
                outlines(d, &e.kind, &mut budget, &mut |kind, mut segments| {
                    if self.run_on {
                        run_on(kind, &mut segments);
                    }
                    out.append(&mut segments);
                });
            }
        };
        match self.only {
            Some(only) => only.iter().filter_map(|h| d.entity(*h)).for_each(|e| add(e)),
            None => d.model.iter().filter(|e| !self.marks.contains(&e.handle)).for_each(|e| add(e)),
        }
        out
    }
}

fn run_on(kind: &EntityKind, segments: &mut [Segment]) {
    let on = |s: &Segment| match s {
        Segment::Line(l) => Segment::Line(Line::new(l.a, l.b + l.dir() * FAR)),
        Segment::Arc { arc, ccw } => Segment::Arc { arc: round(arc), ccw: *ccw },
    };
    let open = match kind {
        EntityKind::Line(_) => true,
        // An arc in a block scaled unevenly comes as short lines, which don't run on.
        EntityKind::Arc(_) => segments.len() == 1,
        EntityKind::LwPolyline(p) => !p.closed,
        _ => false,
    };
    if open {
        segments.first_mut().into_iter().for_each(|s| *s = on(&s.reversed()).reversed());
        segments.last_mut().into_iter().for_each(|s| *s = on(s));
    }
}

/// The circle of `arc`.
fn round(arc: &Arc) -> Arc {
    Arc { start: 0.0, end: TAU - 1e-12, ..*arc }
}

pub(super) struct Trimmed {
    pub(super) gone: Option<EntityKind>,
    /// What stays, from the shape's start on.
    pub(super) left: Vec<EntityKind>,
}

/// Trims `k` at `pick`; `itself`: it is one of the edges too.
pub(super) fn trim(k: &EntityKind, pick: Vec2, itself: bool, edges: &[Segment]) -> Result<Trimmed, Refusal> {
    let path = Path::of(k).ok_or(Refusal::CannotTrim)?;
    let whole = path.len();
    let at = path.nearest(pick).length;
    let apart = |a: f64, b: f64| if path.closed { (a - b).abs().min(whole - (a - b).abs()) } else { (a - b).abs() };
    let inside = |t: &f64| path.closed || (*t > 1e-9 && *t < whole - 1e-9);
    let mut cuts: Vec<f64> = path.crossings(edges).into_iter().filter(inside).collect();
    let mut own = if itself && matches!(k, EntityKind::LwPolyline(_)) { own_cuts(&path, at)? } else { Vec::new() };
    own.retain(inside);
    if own.iter().any(|t| apart(*t, at) <= ON_CUT) {
        return Err(Refusal::OnCut);
    }
    let found = cuts.len();
    cuts.retain(|t| apart(*t, at) > ON_CUT);
    let passed = cuts.len() < found;
    cuts.extend(own);
    let Some(first) = cuts.first() else { return Err(if passed { Refusal::OnCut } else { Refusal::NoCut }) };
    if path.closed && cuts.iter().all(|t| apart(*first, *t) <= ON_CUT) {
        return Err(Refusal::CutOnce);
    }
    let (from, to) = around(&cuts, at, path.closed.then_some(whole));
    if path.closed {
        let (from, to) = (from.unwrap_or(0.0), to.unwrap_or(whole));
        let part = |a: f64, b: f64| {
            let a0 = a.rem_euclid(whole);
            path.part(k, a0, a0 + b - a)
        };
        return Ok(Trimmed { gone: part(from, to), left: part(to, from + whole).into_iter().collect() });
    }
    let left = [from.and_then(|from| path.part(k, 0.0, from)), to.and_then(|to| path.part(k, to, whole))];
    Ok(Trimmed { gone: path.part(k, from.unwrap_or(0.0), to.unwrap_or(whole)), left: left.into_iter().flatten().map(closing).collect() })
}

/// The cuts before and after `at`; on a closed path, `round` long, there is always one, maybe past the start.
fn around(cuts: &[f64], at: f64, round: Option<f64>) -> (Option<f64>, Option<f64>) {
    let more = |by: f64| round.into_iter().flat_map(move |round| cuts.iter().map(move |t| t + by * round));
    let before = cuts.iter().copied().chain(more(-1.0)).filter(|t| *t < at).max_by(f64::total_cmp);
    let after = cuts.iter().copied().chain(more(1.0)).filter(|t| *t > at).min_by(f64::total_cmp);
    (before, after)
}

/// Where a polyline cuts itself on either side of `at`: at its corners, but those it runs straight on through, and where it
/// crosses or touches itself between them.
fn own_cuts(path: &Path, at: f64) -> Result<Vec<f64>, Refusal> {
    let runs_on = |a: &Segment, b: &Segment| match (a, b) {
        (Segment::Line(a), Segment::Line(b)) => (a.b - a.a).cross(b.b - b.a).abs() < STRAIGHT * a.len() * b.len(),
        _ => false,
    };
    let before = path.segments.last().filter(|_| path.closed).into_iter().map(Some).chain((!path.closed).then_some(None));
    let before = before.chain(path.segments.iter().map(Some));
    let corners = path.measured().zip(before);
    let mut cuts: Vec<f64> = corners.filter_map(|((start, s), before)| before.is_some_and(|b| !runs_on(b, s)).then_some(start)).collect();
    let whole = path.len();
    let (from, to) = around(&cuts, at, path.closed.then_some(whole));
    let (from, to) = (from.unwrap_or(0.0), to.unwrap_or(whole));
    // The segments of the piece picked; on a closed polyline it may go on past the start.
    let picked = |start: f64, end: f64| [-whole, 0.0, whole].iter().any(|by| start + by < to - EPS && end + by > from + EPS);
    let piece: Vec<(usize, f64, &Segment, Bounds2)> = path
        .measured()
        .enumerate()
        .filter(|(_, (start, s))| picked(*start, start + s.len()))
        .map(|(i, (start, s))| (i, start, s, s.bounds()))
        .collect();
    let reach = piece.iter().fold(Bounds2::EMPTY, |all, (.., b)| all.union(b));
    let near: Vec<(usize, &Segment, Bounds2)> =
        path.segments.iter().enumerate().map(|(j, s)| (j, s, s.bounds())).filter(|(.., b)| b.intersects(&reach)).collect();
    if piece.len().saturating_mul(near.len()) > MAX_PAIRS {
        return Err(Refusal::TooLong);
    }
    for (i, start, s, around) in &piece {
        for (_, other, _) in near.iter().filter(|(j, other, b)| i != j && b.intersects(around) && !runs_on(s, other)) {
            cuts.extend(intersect_segments(s, other).into_iter().map(|x| start + along(s, x) * s.len()));
        }
    }
    Ok(cuts)
}

/// A piece of a polyline that ends where it starts is closed.
fn closing(k: EntityKind) -> EntityKind {
    let EntityKind::LwPolyline(mut p) = k else { return k };
    // Two lines there and back have no inside.
    let area = p.vertices.len() >= 4 || (p.vertices.len() == 3 && p.vertices.iter().take(2).any(|v| v.bulge.abs() > 1e-12));
    let rounding = |a: Vec2, b: Vec2| 64.0 * f64::EPSILON * (1.0 + a.len().max(b.len()));
    if area && p.vertices.first().zip(p.vertices.last()).is_some_and(|(a, b)| a.p.near(b.p, rounding(a.p, b.p))) {
        p.vertices.pop();
        p.closed = true;
    }
    EntityKind::LwPolyline(p)
}

pub(super) struct Extended {
    pub(super) shape: EntityKind,
    pub(super) added: EntityKind,
}

/// Extends the end of `k` on the side of `pick`: of a polyline, the side of its middle segment or corner.
pub(super) fn extend(k: &EntityKind, pick: Vec2, edges: &[Segment]) -> Result<Extended, Refusal> {
    let path = Path::of(k).filter(|p| !p.closed).ok_or(Refusal::CannotExtend)?;
    let place = path.nearest(pick);
    let at_end = 2.0 * (place.segment as f64 + place.along) >= path.segments.len() as f64;
    let last = if at_end { path.segments.last().copied() } else { path.segments.first().map(Segment::reversed) };
    let last = last.ok_or(Refusal::CannotExtend)?;
    let more = ahead(&last, edges).ok_or(Refusal::NothingAhead)?;
    let (shape, added) = longer(k, &last, more, at_end).ok_or(Refusal::CannotExtend)?;
    Ok(Extended { shape, added })
}

/// How far on from the end of `last` the first edge is.
fn ahead(last: &Segment, edges: &[Segment]) -> Option<f64> {
    match last {
        Segment::Line(l) => {
            let ray = Segment::Line(Line::new(l.b, l.b + l.dir() * FAR));
            let far = edges.iter().flat_map(|e| intersect_segments(&ray, e)).map(|x| (x - l.b).dot(l.dir()));
            far.filter(|t| *t > EPS).min_by(f64::total_cmp)
        }
        Segment::Arc { arc, ccw } => {
            let circle = Segment::Arc { arc: round(arc), ccw: true };
            let end = arc.center.angle_to(last.end());
            let turns = edges.iter().flat_map(|e| intersect_segments(&circle, e)).map(|x| {
                let to = arc.center.angle_to(x) - end;
                norm_angle(if *ccw { to } else { -to })
            });
            turns.filter(|t| *t > EPS && t + arc.sweep() < TAU - EPS).min_by(f64::total_cmp).map(|t| t * arc.radius)
        }
    }
}

/// `k` with `more` added to its end, or to its start; `last` is the segment there, running out. With it, what was added.
pub(super) fn longer(k: &EntityKind, last: &Segment, more: f64, at_end: bool) -> Option<(EntityKind, EntityKind)> {
    let (end, bulge, added) = match last {
        Segment::Line(l) => {
            let end = l.b + l.dir() * more;
            (end, 0.0, Segment::Line(Line::new(l.b, end)))
        }
        Segment::Arc { arc, ccw } => {
            let turn = more / arc.radius;
            let (start, stop) = if *ccw { (arc.end, arc.end + turn) } else { (arc.start - turn, arc.start) };
            let added = Segment::Arc { arc: Arc { start: norm_angle(start), end: norm_angle(stop), ..*arc }, ccw: *ccw };
            let sweep = arc.sweep() + turn;
            (added.end(), arc_to_bulge(if *ccw { sweep } else { -sweep }), added)
        }
    };
    let mut k = k.clone();
    match (&mut k, &added) {
        (EntityKind::Line(l), _) => {
            let to = if at_end { &mut l.b } else { &mut l.a };
            (to.x, to.y) = (end.x, end.y);
        }
        (EntityKind::Arc(a), Segment::Arc { arc, .. }) => {
            if at_end {
                a.end = arc.end
            } else {
                a.start = arc.start
            }
        }
        (EntityKind::LwPolyline(p), _) => move_end(p, end, bulge, at_end)?,
        _ => return None,
    }
    Some((k, shape(&added)))
}

/// Puts the end of an open polyline at `to`; `bulge` is its last segment's, running out.
fn move_end(p: &mut LwPolyline, to: Vec2, bulge: f64, at_end: bool) -> Option<()> {
    // Corners in one place would leave the end behind.
    p.vertices.dedup_by(|b, a| {
        let same = a.p.near(b.p, EPS);
        if same {
            *a = PolyVertex { p: a.p, ..*b };
        }
        same
    });
    let n = p.vertices.len();
    let (end, starts) = if at_end { (n.checked_sub(1)?, n.checked_sub(2)?) } else { (0, 0) };
    p.vertices.get_mut(end)?.p = to;
    p.vertices.get_mut(starts)?.bulge = if at_end { bulge } else { -bulge };
    Some(())
}

/// Puts `pieces` in the place of `h`: the first keeps its handle, its place in the drawing order and its groups, the others
/// are new shapes with its look. With none it is erased. Gives their handles.
pub(super) fn replace(d: &mut Drawing, h: Handle, pieces: Vec<EntityKind>) -> Result<Vec<Handle>, Refusal> {
    let common = d.entity(h).ok_or(Refusal::Gone)?.common.clone();
    let mut pieces = pieces.into_iter();
    let Some(first) = pieces.next() else {
        d.remove_entity(h);
        return Ok(Vec::new());
    };
    d.modify_entity(h, |e| e.kind = first).map_err(|_| Refusal::Gone)?;
    Ok(std::iter::once(h).chain(pieces.map(|kind| d.add(common.clone(), kind)).collect::<Vec<_>>()).collect())
}
