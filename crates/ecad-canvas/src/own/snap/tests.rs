// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.

use super::*;
use crate::own::doc::{self, Common, Line};
use crate::own::geom::{self, Vec3};

fn look(cursor: Vec2, aperture: f64, osmode: u32, base: Option<Vec2>, deferred: bool) -> Look {
    Look { cursor, aperture, osmode, base, deferred }
}

fn drawing() -> Drawing {
    let mut d = Drawing::new_metric();
    let l = |a: (f64, f64), b: (f64, f64)| EntityKind::Line(Line { a: Vec3::new(a.0, a.1, 0.0), b: Vec3::new(b.0, b.1, 0.0) });
    d.add(Common::default(), l((0.0, 0.0), (10.0, 0.0)));
    d.add(Common::default(), l((5.0, -5.0), (5.0, 5.0)));
    d.add(Common::default(), EntityKind::Circle(doc::Circle { center: Vec3::new(20.0, 0.0, 0.0), radius: 2.0, fill: None }));
    d
}

#[test]
fn intersection() {
    let d = drawing();
    let h = osnap(&d, &look(Vec2::new(5.2, 0.2), 0.5, mode::INT, None, false)).unwrap();
    assert!(h.point.near(Vec2::new(5.0, 0.0), 1e-9));
    assert_eq!(h.name, "Intersection");
}

/// Tab cycling sees every snap within the aperture: snap points nearest first (Intersection
/// favoured), then Nearest on each object, and no snap twice; the first is what `osnap` picks.
/// On a circle with no base point, its quadrant, then the deferred tangent and the deferred
/// perpendicular at the same spot.
#[test]
fn osnap_all_ranks_every_candidate() {
    let d = drawing();
    let (cursor, modes) = (Vec2::new(5.2, 0.2), mode::END | mode::MID | mode::INT | mode::NEA);
    let all = osnap_all(&d, &look(cursor, 0.5, modes, None, false));
    // Both lines' midpoints are the intersection point: one Midpoint. Each line has its Nearest.
    assert_eq!(all.iter().map(|h| h.mode).collect::<Vec<_>>(), [mode::INT, mode::MID, mode::NEA, mode::NEA], "{all:?}");
    assert_eq!(all.first().map(|h| h.point), osnap(&d, &look(cursor, 0.5, modes, None, false)).map(|h| h.point));
    let all = osnap_all(&d, &look(Vec2::new(22.1, 0.1), 0.5, mode::QUA | mode::TAN | mode::PER, None, true));
    let kinds: Vec<(u32, bool)> = all.iter().map(|h| (h.mode, h.deferred.is_some())).collect();
    assert_eq!(kinds, [(mode::QUA, false), (mode::TAN, true), (mode::PER, true)], "{all:?}");
    assert!(osnap_all(&d, &look(Vec2::new(50.0, 50.0), 0.5, mode::QUA | mode::TAN | mode::PER, None, true)).is_empty());
}

#[test]
fn center_quadrant_tangent() {
    let d = drawing();
    assert_eq!(osnap(&d, &look(Vec2::new(20.1, 0.1), 0.5, mode::CEN, None, false)).unwrap().point, Vec2::new(20.0, 0.0));
    assert!(osnap(&d, &look(Vec2::new(20.0, 2.1), 0.5, mode::QUA, None, false)).unwrap().point.near(Vec2::new(20.0, 2.0), 1e-9));
    let t = osnap(&d, &look(Vec2::new(19.9, 1.9), 1.0, mode::TAN, Some(Vec2::new(10.0, 0.0)), false));
    assert!(t.is_some());
}

#[test]
fn perpendicular_from_base() {
    let d = drawing();
    let h = osnap(&d, &look(Vec2::new(3.0, 0.2), 0.5, mode::PER, Some(Vec2::new(3.0, 4.0)), false)).unwrap();
    assert!(h.point.near(Vec2::new(3.0, 0.0), 1e-9));
}

/// Hovering anywhere over the line finds the perpendicular, though its foot (2,0) is
/// six units from the cursor.
#[test]
fn perpendicular_from_base_anywhere_on_the_line() {
    let d = drawing();
    let h = osnap(&d, &look(Vec2::new(8.0, 0.1), 0.5, mode::PER, Some(Vec2::new(2.0, 4.0)), false)).unwrap();
    assert!(h.point.near(Vec2::new(2.0, 0.0), 1e-9), "{h:?}");
    assert_eq!(h.mode, mode::PER);
}

/// The tangent point is found from anywhere on the circle; of its two tangent points
/// from the base, the one nearer the cursor.
#[test]
fn tangent_from_base_anywhere_on_the_circle() {
    let d = drawing();
    // From (30,0), 10 from the centre (20,0) of the radius-2 circle: the tangent points are
    // at cos = 2/10 from the line to the base, (20.4, ±1.9596).
    let upper = Vec2::new(20.4, 2.0 * (1.0f64 - 0.04).sqrt());
    let on_circle = Vec2::new(20.0 - 2.0 * std::f64::consts::FRAC_1_SQRT_2, 2.0 * std::f64::consts::FRAC_1_SQRT_2);
    let h = osnap(&d, &look(on_circle, 0.5, mode::TAN, Some(Vec2::new(30.0, 0.0)), false)).unwrap();
    assert!(h.point.near(upper, 1e-9), "{h:?}");
    let mirrored = Vec2::new(on_circle.x, -on_circle.y);
    let h = osnap(&d, &look(mirrored, 0.5, mode::TAN, Some(Vec2::new(30.0, 0.0)), false)).unwrap();
    assert!(h.point.near(Vec2::new(upper.x, -upper.y), 1e-9), "{h:?}");
}

/// A circle offers both perpendicular points from the base, so a pick on its far side snaps
/// there, not to the near side across the circle.
#[test]
fn perpendicular_from_base_on_a_circle_takes_the_side_under_the_cursor() {
    let d = drawing();
    // The circle at (20,0), radius 2, seen from (30,0): perpendicular at (22,0) and (18,0).
    let base = Some(Vec2::new(30.0, 0.0));
    let far = osnap(&d, &look(Vec2::new(18.1, 0.1), 0.5, mode::PER, base, false)).unwrap();
    assert!(far.point.near(Vec2::new(18.0, 0.0), 1e-9), "{far:?}");
    // Away from both points, at (19, √3) on the circle: 2 from (18,0) and √12 from (22,0).
    let top = osnap(&d, &look(Vec2::new(19.0, 3.0f64.sqrt()), 0.5, mode::PER, base, false)).unwrap();
    assert!(top.point.near(Vec2::new(18.0, 0.0), 1e-9), "{top:?}");
    let near = osnap(&d, &look(Vec2::new(21.9, 0.1), 0.5, mode::PER, base, false)).unwrap();
    assert!(near.point.near(Vec2::new(22.0, 0.0), 1e-9), "{near:?}");
}

/// With several objects under the aperture, the one nearest the cursor gives the
/// perpendicular, even when another object's foot is nearer.
#[test]
fn perpendicular_from_base_takes_the_object_nearest_the_cursor() {
    let d = drawing();
    // 0.4 above the horizontal line and 0.2 right of the vertical one: the vertical line wins,
    // with its foot (5,4) farther from the cursor than the horizontal line's (2,0).
    let h = osnap(&d, &look(Vec2::new(5.2, 0.4), 0.5, mode::PER, Some(Vec2::new(2.0, 4.0)), false)).unwrap();
    assert!(h.point.near(Vec2::new(5.0, 4.0), 1e-9), "{h:?}");
}

/// A snap point under the cursor still beats a perpendicular whose foot is away from it, and
/// an object outside the aperture gives none, though its box is near.
#[test]
fn perpendicular_from_base_yields_to_points_under_the_cursor() {
    let d = drawing();
    let base = Some(Vec2::new(2.0, 4.0));
    let h = osnap(&d, &look(Vec2::new(9.9, 0.05), 0.5, mode::END | mode::PER, base, false)).unwrap();
    assert_eq!((h.point, h.mode), (Vec2::new(10.0, 0.0), mode::END));
    assert!(osnap(&d, &look(Vec2::new(8.0, 0.7), 0.5, mode::PER, base, false)).is_none());
}

#[test]
fn ortho_and_polar() {
    assert_eq!(ortho(Vec2::ZERO, Vec2::new(5.0, 1.0)), Vec2::new(5.0, 0.0));
    assert_eq!(ortho(Vec2::ZERO, Vec2::new(1.0, 5.0)), Vec2::new(0.0, 5.0));
    let (p, a) = polar(Vec2::ZERO, Vec2::new(5.0, 5.1), 45f64 * PI / 180.0, 3f64 * PI / 180.0).unwrap();
    assert!((a - PI / 4.0).abs() < 1e-12);
    assert!((p.x - p.y).abs() < 1e-9);
    assert_eq!(grid_snap(Vec2::new(0.74, 1.26), Vec2::new(0.5, 0.5), Vec2::ZERO, 0.0), Vec2::new(0.5, 1.5));
}

#[test]
fn off_bit_disables() {
    let d = drawing();
    assert!(osnap(&d, &look(Vec2::new(9.8, 0.1), 0.5, mode::END | mode::OFF, None, false)).is_none());
}

/// Distance from `c` to the infinite line through `p` and `q`.
fn line_dist(c: Vec2, p: Vec2, q: Vec2) -> f64 {
    ((q - p).cross(c - p) / p.dist(q)).abs()
}

fn tan(center: (f64, f64), radius: f64, at: (f64, f64)) -> LineEnd {
    let curve = SnapCurve::Circle { center: Vec2::new(center.0, center.1), radius };
    LineEnd::Deferred(Deferred { mode: mode::TAN, curve, at: Vec2::new(at.0, at.1) })
}

fn pt(x: f64, y: f64) -> LineEnd {
    LineEnd::Point(Vec2::new(x, y))
}

#[test]
fn deferred_tangent_without_base() {
    let d = drawing();
    let at = Vec2::new(20.0, 2.1);
    // Without a base, tangent snaps only as deferred, and only where the prompt resolves it.
    assert!(osnap(&d, &look(at, 0.5, mode::TAN, None, false)).is_none());
    let h = osnap(&d, &look(at, 0.5, mode::TAN, None, true)).unwrap();
    assert_eq!((h.mode, h.name), (mode::TAN, "Deferred Tangent"));
    assert!(h.point.near(Vec2::new(20.0, 2.0), 1e-9));
    let df = h.deferred.unwrap();
    assert_eq!(df.curve, SnapCurve::Circle { center: Vec2::new(20.0, 0.0), radius: 2.0 });
    // With a base it is an ordinary tangent, unless the prompt resolves it (CIRCLE's radius).
    let t = osnap(&d, &look(Vec2::new(19.9, 1.9), 1.0, mode::TAN, Some(Vec2::new(10.0, 0.0)), false)).unwrap();
    assert!(t.deferred.is_none() && t.name == "Tangent");
    let t = osnap(&d, &look(at, 0.5, mode::TAN, Some(Vec2::new(10.0, 0.0)), true)).unwrap();
    assert_eq!(t.name, "Deferred Tangent");
    // A perpendicular from the base is still resolved from it.
    let p = osnap(&d, &look(Vec2::new(2.0, 0.2), 0.5, mode::PER, Some(Vec2::new(2.0, 5.0)), true)).unwrap();
    assert!(p.deferred.is_none() && p.point.near(Vec2::new(2.0, 0.0), 1e-9));
    // A specific snap still wins over a deferred one.
    let q = osnap(&d, &look(at, 0.5, mode::TAN | mode::QUA, None, true)).unwrap();
    assert_eq!(q.mode, mode::QUA);
    // Deferred perpendicular on a line.
    let p = osnap(&d, &look(Vec2::new(2.0, 0.2), 0.5, mode::PER, None, true)).unwrap();
    assert_eq!(p.name, "Deferred Perpendicular");
    assert!(p.point.near(Vec2::new(2.0, 0.0), 1e-9));
}

#[test]
fn resolve_tangent_to_free_point() {
    let (a, b) = resolve_deferred(tan((0.0, 0.0), 5.0, (0.0, 5.0)), pt(20.0, 5.0)).unwrap();
    assert!(b.near(Vec2::new(20.0, 5.0), 1e-12));
    assert!((a.len() - 5.0).abs() < 1e-9 && (line_dist(Vec2::ZERO, a, b) - 5.0).abs() < 1e-9);
    assert!(a.y > 0.0, "the tangent point nearest the pick wins");
    let (a2, _) = resolve_deferred(tan((0.0, 0.0), 5.0, (0.0, -5.0)), pt(20.0, 5.0)).unwrap();
    assert!(a2.y < 0.0);
    // Order of the ends is kept.
    let (p, q) = resolve_deferred(pt(20.0, 5.0), tan((0.0, 0.0), 5.0, (0.0, 5.0))).unwrap();
    assert!(p.near(Vec2::new(20.0, 5.0), 1e-12) && q.near(a, 1e-12));
}

#[test]
fn resolve_belt_tangent_between_circles() {
    let (c1, r1, c2, r2) = (Vec2::ZERO, 10.0, Vec2::new(30.0, 0.0), 4.0);
    // Both picked on top: the outer (belt) tangent above.
    let (a, b) = resolve_deferred(tan((0.0, 0.0), r1, (0.0, 10.0)), tan((30.0, 0.0), r2, (30.0, 4.0))).unwrap();
    assert!((line_dist(c1, a, b) - r1).abs() < 1e-9 && (line_dist(c2, a, b) - r2).abs() < 1e-9);
    assert!((a.dist(c1) - r1).abs() < 1e-9 && (b.dist(c2) - r2).abs() < 1e-9);
    assert!(a.y > 0.0 && b.y > 0.0);
    // Top of one, bottom of the other: the crossed (inner) tangent.
    let (a, b) = resolve_deferred(tan((0.0, 0.0), r1, (0.0, 10.0)), tan((30.0, 0.0), r2, (30.0, -4.0))).unwrap();
    assert!((line_dist(c1, a, b) - r1).abs() < 1e-9 && (line_dist(c2, a, b) - r2).abs() < 1e-9);
    assert!(a.y > 0.0 && b.y < 0.0);
}

#[test]
fn resolve_perpendicular_cases() {
    let per_line = |a: (f64, f64), b: (f64, f64), at: (f64, f64)| {
        let curve = SnapCurve::Line { a: Vec2::new(a.0, a.1), b: Vec2::new(b.0, b.1) };
        LineEnd::Deferred(Deferred { mode: mode::PER, curve, at: Vec2::new(at.0, at.1) })
    };
    // Perpendicular from a free point onto a line (its extension counts).
    let (a, b) = resolve_deferred(per_line((0.0, 0.0), (10.0, 0.0), (5.0, 0.0)), pt(15.0, 7.0)).unwrap();
    assert!(a.near(Vec2::new(15.0, 0.0), 1e-9) && b.near(Vec2::new(15.0, 7.0), 1e-12));
    // Tangent to a circle and perpendicular to a line: runs along the line's normal.
    let (a, b) = resolve_deferred(tan((0.0, 10.0), 2.0, (2.0, 10.0)), per_line((0.0, 0.0), (10.0, 0.0), (2.0, 0.0))).unwrap();
    assert!(a.near(Vec2::new(2.0, 10.0), 1e-9) && b.near(Vec2::new(2.0, 0.0), 1e-9));
    // Non-parallel lines have no common perpendicular.
    assert!(resolve_deferred(per_line((0.0, 0.0), (10.0, 0.0), (1.0, 0.0)), per_line((0.0, 0.0), (0.0, 10.0), (0.0, 1.0))).is_none());
}

#[test]
fn resolve_degenerate_input_is_none_not_panic() {
    // Point inside (or on) the circle: no tangent.
    assert!(resolve_deferred(tan((0.0, 0.0), 5.0, (0.0, 5.0)), pt(1.0, 1.0)).is_none());
    assert!(resolve_deferred(tan((0.0, 0.0), 5.0, (0.0, 5.0)), pt(5.0, 0.0)).is_none());
    // Concentric or nested circles: no common tangent.
    assert!(resolve_deferred(tan((0.0, 0.0), 5.0, (0.0, 5.0)), tan((0.0, 0.0), 2.0, (0.0, 2.0))).is_none());
    assert!(resolve_deferred(tan((0.0, 0.0), 5.0, (0.0, 5.0)), tan((1.0, 0.0), 2.0, (1.0, 2.0))).is_none());
    // Same circle twice.
    assert!(resolve_deferred(tan((0.0, 0.0), 5.0, (0.0, 5.0)), tan((0.0, 0.0), 5.0, (0.0, -5.0))).is_none());
    // Zero radius: degenerates to a line through the point, without panicking.
    let _ = resolve_deferred(tan((0.0, 0.0), 0.0, (0.0, 0.0)), pt(10.0, 0.0));
    let _ = resolve_deferred(tan((0.0, 0.0), 0.0, (0.0, 0.0)), tan((10.0, 0.0), 0.0, (10.0, 0.0)));
    // Non-finite and huge numbers.
    for v in [f64::NAN, f64::INFINITY, -f64::INFINITY, 1e308, -1e308] {
        let _ = resolve_deferred(tan((v, 0.0), 5.0, (0.0, 5.0)), pt(20.0, v));
        let _ = resolve_deferred(tan((0.0, 0.0), v, (v, 5.0)), tan((v, v), 2.0, (0.0, v)));
        let r = resolve_deferred(tan((0.0, 0.0), 5.0, (0.0, 5.0)), pt(v, 0.0));
        assert!(r.is_none_or(|(a, b)| a.is_finite() && b.is_finite()));
    }
    // A degenerate line can't be perpendicular to anything.
    let curve = SnapCurve::Line { a: Vec2::ZERO, b: Vec2::ZERO };
    assert!(resolve_deferred(LineEnd::Deferred(Deferred { mode: mode::PER, curve, at: Vec2::ZERO }), pt(3.0, 3.0)).is_none());
    // Tangent to a line is meaningless.
    let curve = SnapCurve::Line { a: Vec2::ZERO, b: Vec2::X };
    assert!(resolve_deferred(LineEnd::Deferred(Deferred { mode: mode::TAN, curve, at: Vec2::ZERO }), pt(3.0, 3.0)).is_none());
}

/// A drawing with one arc: center (20,0), radius 2, swept CCW from 0° to 90° (the first
/// quadrant only, so the rest of its circle is the gap).
fn arc_drawing() -> Drawing {
    let mut d = Drawing::new_metric();
    d.add(
        Common::default(),
        EntityKind::Arc(doc::Arc { center: Vec3::new(20.0, 0.0, 0.0), radius: 2.0, start: 0.0, end: std::f64::consts::FRAC_PI_2 }),
    );
    d
}

fn on_arc(p: Vec2) -> bool {
    let a = Vec2::new(20.0, 0.0).angle_to(p);
    geom::angle_in_sweep(a, 0.0, std::f64::consts::FRAC_PI_2) && (p.dist(Vec2::new(20.0, 0.0)) - 2.0).abs() < 1e-9
}

#[test]
fn arc_tangent_only_on_the_arc_not_its_circle() {
    let d = arc_drawing();
    // From (20,5), the circle's tangents touch at about ±23.6° from the vertical through the
    // center: one lands at 90+23.6 = 113.6° (the gap), the other at 90-23.6 = 66.4° (on the
    // arc). Only the one on the arc may snap.
    let base = Some(Vec2::new(20.0, 5.0));
    let t = osnap(&d, &look(Vec2::new(20.0 + 2.0, 0.0), 8.0, mode::TAN, base, false)).expect("the arc's tangent");
    assert!(on_arc(t.point), "tangent must lie on the arc, got {:?}", t.point);
    // The other solution is on the circle but off the arc, so it is not offered.
    let off = Vec2::polar(Vec2::new(20.0, 0.0), 2.0, 113.6f64 * PI / 180.0);
    assert!(!on_arc(off));
    let none = osnap(&d, &look(off, 0.05, mode::TAN, base, false));
    assert!(none.is_none(), "a tangent in the arc's gap must not snap, got {none:?}");
}

#[test]
fn arc_perpendicular_clamps_to_the_arc() {
    let d = arc_drawing();
    // The foot of the perpendicular from below lands at 270°, in the gap. The opposite
    // antipode at (20,2) is on the arc. The cursor is 5 units away from it, so the aperture
    // is a little larger to keep the distance test off the boundary.
    let h = osnap(&d, &look(Vec2::new(20.0, -3.0), 5.5, mode::PER, Some(Vec2::new(20.0, -6.0)), false)).expect("the perpendicular on the arc");
    assert!(on_arc(h.point), "perpendicular must stay on the arc, got {:?}", h.point);
    assert!(h.point.near(Vec2::new(20.0, 2.0), 1e-9), "the opposite antipode on the arc, got {:?}", h.point);
}

#[test]
fn arc_deferred_tangent_keeps_its_sweep() {
    let d = arc_drawing();
    let at = Vec2::polar(Vec2::new(20.0, 0.0), 2.0, 45f64 * PI / 180.0);
    let h = osnap(&d, &look(at, 0.5, mode::TAN, None, true)).expect("deferred tangent on the arc");
    assert_eq!((h.mode, h.name), (mode::TAN, "Deferred Tangent"));
    let df = h.deferred.unwrap();
    // The sweep travels with the curve, so a later solve stays on the arc.
    assert!(matches!(df.curve, SnapCurve::Arc { .. }), "the arc's sweep must be kept: {:?}", df.curve);
    // A deferred tangent solves to a point on the arc, not into its gap.
    let solved = resolve_deferred(LineEnd::Deferred(df), pt(10.0, 10.0)).expect("a tangent from (10,10)");
    // "In the order given": the deferred end solves first.
    assert!(on_arc(solved.0), "resolved tangent must lie on the arc, got {:?}", solved.0);
}

#[test]
fn deferred_tangent_pairs_with_arcs() {
    // The arc is the top half of a circle at (0,0) r=5.
    let arc = SnapCurve::Arc { center: Vec2::new(0.0, 0.0), radius: 5.0, start: 0.0, end: std::f64::consts::PI };
    // The circle is at (10,0) r=5.
    let circle = SnapCurve::Circle { center: Vec2::new(10.0, 0.0), radius: 5.0 };

    let d_arc = Deferred { mode: mode::TAN, curve: arc, at: Vec2::new(0.0, 5.0) };
    let d_circle = Deferred { mode: mode::TAN, curve: circle, at: Vec2::new(10.0, 5.0) };

    // Common tangents of the carrier circles: two outer (y=5 and y=-5) and two inner.
    // The y=-5 tangent touches the arc's circle at (0,-5), which is in the gap.
    // The y=5 tangent touches at (0,5), on the arc.
    // The inner tangents touch the left circle at angles that are also not on the top half.
    // Only the y=5 solution survives the arc's sweep.
    let solved = resolve_deferred(LineEnd::Deferred(d_arc), LineEnd::Deferred(d_circle)).unwrap();
    assert!(solved.0.near(Vec2::new(0.0, 5.0), 1e-9), "expected the belt tangent on the top arc, got {:?}", solved.0);
    assert!(solved.1.near(Vec2::new(10.0, 5.0), 1e-9));
}

#[test]
fn a_point_rested_on_lines_up_until_it_is_rested_on_again() {
    use super::tracking::{Aim, DWELL, Tracker};
    let d = drawing();
    let mut tracker = Tracker::default();
    let mut at = |x: f64, y: f64, now: f64| {
        let look = look(Vec2::new(x, y), 0.5, mode::END | mode::INT, None, false);
        tracker.cursor(&d, &Aim { look, reach: 0.3, tracking: true, polar: None, ortho: false, grid: None, now })
    };
    // Passing over the end of a line takes nothing.
    at(0.1, 0.1, 0.0);
    assert!(at(0.1, 3.0, DWELL / 2.0).track.is_none());
    assert!(at(0.1, 0.1, 10.0).wait);
    assert!(!at(0.1, 0.1, 10.0 + DWELL).wait);
    let up = at(0.1, 3.0, 11.0);
    assert!(up.point.near(Vec2::new(0.0, 3.0), 1e-9) && up.track.is_some(), "{up:?}");
    // Two points rested on: where their paths cross.
    at(5.0, 5.0, 12.0);
    at(5.0, 5.0, 12.0 + DWELL);
    let crossing = at(0.2, 5.1, 13.0);
    assert!(crossing.point.near(Vec2::new(0.0, 5.0), 1e-9), "{crossing:?}");
    // Rested on again, the first is let go.
    at(0.1, 0.1, 14.0);
    at(0.1, 0.1, 14.0 + DWELL);
    assert!(at(0.1, 3.0, 15.0).track.is_none());
}
