// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.

//! Points, boxes, transforms, lines, arcs, circles and polylines, and where they cross.
//!
//! # Semantics
//! Drawing units, double precision. Angles are radians, counter-clockwise from +X. Nothing here panics on a number
//! that is not finite: a shape made of one measures as empty or as a point.

mod bounds;
mod curve;
mod intersect;
mod mat;
mod vec;

pub use bounds::Bounds2;
pub use curve::{
    Arc, Circle, Line, MAX_TESSELLATED_POINTS, PolyVertex, Polyline, Segment, arc_to_bulge, bulge_to_arc, point_in_polygon, polygon_centroid,
    shoelace,
};
pub use intersect::{circle_circle, intersect_segments, intersect_segments_ext, line_circle, line_line, line_line_infinite};
pub use mat::Mat3;
pub use vec::{Vec2, Vec3};

/// How near two points are the same point, in drawing units.
pub const EPS: f64 = 1e-9;
/// A full turn.
pub const TAU: f64 = std::f64::consts::TAU;
/// Half a turn.
pub const PI: f64 = std::f64::consts::PI;

/// Normalize an angle to `[0, 2π)`.
pub fn norm_angle(a: f64) -> f64 {
    if !a.is_finite() {
        return 0.0;
    }
    let r = a.rem_euclid(TAU);
    if r >= TAU { 0.0 } else { r }
}

/// Counter-clockwise sweep from `start` to `end`, in `(0, 2π]`.
/// Only (numerically) equal angles give a full turn; tiny genuine sweeps are kept.
pub fn ccw_sweep(start: f64, end: f64) -> f64 {
    let s = norm_angle(end - start);
    if s <= 1e-14 { TAU } else { s }
}

/// True when angle `a` lies on the CCW sweep from `start` to `end` (inclusive, with tolerance).
pub fn angle_in_sweep(a: f64, start: f64, end: f64) -> bool {
    let sweep = ccw_sweep(start, end);
    let d = norm_angle(a - start);
    d <= sweep + 1e-12 || (TAU - d) < 1e-12
}

/// How many segments follow an arc of `radius` and `sweep` within `tol`.
pub fn arc_segments(radius: f64, sweep: f64, tol: f64) -> usize {
    let r = radius.abs();
    if !(r.is_finite() && sweep.is_finite()) || r <= EPS {
        return 1;
    }
    let tol = tol.max(r * 1e-6).min(r);
    // chord error e = r(1 - cos(θ/2)) → θ = 2 acos(1 - e/r)
    let step = 2.0 * (1.0 - tol / r).clamp(-1.0, 1.0).acos();
    let n = if step > 1e-6 { (sweep.abs() / step).ceil() } else { 4096.0 };
    (n as usize).clamp(1, 4096)
}

#[cfg(test)]
mod property_tests;
#[cfg(test)]
mod tests;
