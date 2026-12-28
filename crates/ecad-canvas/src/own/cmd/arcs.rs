// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! Arcs from what is known of them: a centre, an end, an angle, a chord, a radius or a direction.
//!
//! # Semantics
//! - An angle is counter-clockwise when positive.
//! - `None`: no arc fits the values.

use crate::own::doc::{Entity, EntityKind};
use crate::own::geom::{Arc, EPS, Polyline, TAU, Vec2};
use crate::own::session::Session;

pub(super) fn finite(a: Arc) -> Option<Arc> {
    (a.center.is_finite() && a.radius.is_finite() && a.radius > EPS && a.start.is_finite() && a.end.is_finite()).then_some(a)
}

/// From the start, center and a signed included angle (counter-clockwise positive).
pub(super) fn by_center_angle(st: Vec2, c: Vec2, angle: f64) -> Option<Arc> {
    let r = st.dist(c);
    if !angle.is_finite() || angle.abs() < 1e-12 {
        return None;
    }
    let a0 = c.angle_to(st);
    let a = angle.clamp(-TAU, TAU);
    finite(if a > 0.0 { Arc::new(c, r, a0, a0 + a) } else { Arc::new(c, r, a0 + a, a0) })
}

/// From the start, center and chord length (positive: counter-clockwise minor arc, negative: counter-clockwise major arc).
pub(super) fn by_center_chord(st: Vec2, c: Vec2, chord: f64) -> Option<Arc> {
    let r = st.dist(c);
    if r <= EPS || !chord.is_finite() || chord.abs() < 1e-12 || chord.abs() > 2.0 * r + 1e-9 {
        return None;
    }
    let theta = 2.0 * (chord.abs() / (2.0 * r)).clamp(-1.0, 1.0).asin();
    let sweep = if chord > 0.0 { theta } else { TAU - theta };
    by_center_angle(st, c, sweep)
}

/// From the start and end points with a signed included angle (counter-clockwise positive).
pub(super) fn by_ends_angle(st: Vec2, en: Vec2, angle: f64) -> Option<Arc> {
    if !angle.is_finite() || angle.abs() < 1e-9 || angle.abs() >= TAU - 1e-9 || st.near(en, EPS) {
        return None;
    }
    let (a, b, th) = if angle > 0.0 { (st, en, angle) } else { (en, st, -angle) };
    let chord = a.dist(b);
    let r = chord / (2.0 * (th / 2.0).sin());
    let h = (chord / 2.0) / (th / 2.0).tan();
    let c = a.mid(b) + (b - a).normalized().perp() * h;
    finite(Arc::new(c, r.abs(), c.angle_to(a), c.angle_to(b)))
}

/// From the start and end points with the tangent direction at the start.
pub(super) fn by_ends_direction(st: Vec2, en: Vec2, dir: Vec2) -> Option<Arc> {
    let d = dir.normalized();
    if d == Vec2::ZERO || st.near(en, EPS) {
        return None;
    }
    let n = d.perp();
    let v = en - st;
    let den = 2.0 * n.dot(v);
    if den.abs() < 1e-12 * v.len().max(1.0) {
        return None;
    }
    let t = v.len2() / den;
    let c = st + n * t;
    let r = c.dist(st);
    finite(if t > 0.0 { Arc::new(c, r, c.angle_to(st), c.angle_to(en)) } else { Arc::new(c, r, c.angle_to(en), c.angle_to(st)) })
}

/// From the start and end points with a radius (counter-clockwise; negative radius gives the major arc).
pub(super) fn by_ends_radius(st: Vec2, en: Vec2, radius: f64) -> Option<Arc> {
    let r = radius.abs();
    let chord = st.dist(en);
    if !radius.is_finite() || chord < EPS || r < chord / 2.0 - 1e-9 {
        return None;
    }
    let h = (r * r - chord * chord / 4.0).max(0.0).sqrt();
    let left = (en - st).normalized().perp();
    let c = if radius > 0.0 { st.mid(en) + left * h } else { st.mid(en) - left * h };
    finite(Arc::new(c, r, c.angle_to(st), c.angle_to(en)))
}

/// Where the last line, arc or open polyline of the page ends, and which way it goes there: an arc that continues starts so.
pub(super) fn last_end(s: &Session) -> Option<(Vec2, Vec2)> {
    s.doc().ok()?.model.iter_rev().find_map(|e| end_of(e, s.last_point))
}

fn end_of(e: &Entity, last_point: Vec2) -> Option<(Vec2, Vec2)> {
    match &e.kind {
        EntityKind::Line(l) => Some((l.b.xy(), (l.b.xy() - l.a.xy()).normalized())).filter(|(_, way)| *way != Vec2::ZERO),
        EntityKind::Arc(a) => {
            let arc = Arc::new(a.center.xy(), a.radius, a.start, a.end);
            // Arcs are kept counter-clockwise: one drawn clockwise ended on its start point.
            let near = |p: Vec2| p.near(last_point, 1e-9 * arc.radius.max(1.0));
            Some(if near(arc.start_point()) && !near(arc.end_point()) {
                (arc.start_point(), -Vec2::from_angle(arc.start).perp())
            } else {
                (arc.end_point(), Vec2::from_angle(arc.end).perp())
            })
        }
        EntityKind::LwPolyline(p) if !p.closed => {
            let pieces = Polyline { vertices: p.vertices.clone(), closed: false }.segments();
            pieces.last().map(|piece| (piece.end(), piece.tangent(1.0)))
        }
        _ => None,
    }
}
