use super::*;
use crate::own::doc::{Circle, Line, LwPolyline, Prim};

fn v(x: f64, y: f64) -> Vec2 {
    Vec2::new(x, y)
}

fn line() -> EntityKind {
    EntityKind::Line(Line { a: Vec3::ZERO, b: Vec3::new(10.0, 0.0, 0.0) })
}

fn square() -> EntityKind {
    let vertices = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)].map(|(x, y)| PolyVertex::new(v(x, y))).to_vec();
    EntityKind::LwPolyline(LwPolyline { vertices, closed: true, const_width: 0.0, fill: None })
}

/// A line's end grip moves that end alone; its middle grip the whole line.
#[test]
fn a_line_is_stretched_by_its_ends_and_moved_by_its_middle() {
    let k = stretch_grip(&line(), 2, v(20.0, 5.0), false).unwrap();
    assert!(matches!(&k, EntityKind::Line(l) if l.a.xy() == Vec2::ZERO && l.b.xy() == v(20.0, 5.0)));
    let k = stretch_grip(&line(), 1, v(5.0, 3.0), false).unwrap();
    assert!(matches!(&k, EntityKind::Line(l) if l.a.xy() == v(0.0, 3.0) && l.b.xy() == v(10.0, 3.0)));
}

/// A polyline goes through the point one of its grips was dragged to, whether a corner or a piece, straight or curved.
#[test]
fn a_polylines_grip_goes_where_it_is_dragged() {
    let curved = grip_action(&square(), 1, GripAction::ToArc, Some(v(5.0, -3.0)), None).unwrap();
    for k in [square(), curved] {
        for i in 0..k.grips().len() {
            let to = k.grips()[i] + v(1.0, -2.0);
            let dragged = stretch_grip(&k, i, to, false).unwrap();
            let through = dragged.prims().iter().any(|p| matches!(p, Prim::Seg(s) if s.closest(to).near(to, 1e-9)));
            assert!(through, "grip {i} of {k:?}");
        }
    }
}

/// An upright rectangle stays one: a corner takes its two sides with it, the middle of a side that side alone.
#[test]
fn a_rectangle_stays_one() {
    let square = square();
    let rectangle = upright_rectangle(&square).expect("a square is one");
    let size = |index: usize, to: Vec2| {
        let k = stretch_rectangle(rectangle, index, to)?;
        let p = upright_rectangle(&k).expect("still a rectangle");
        let (x, y) = (p.vertices.iter().map(|v| v.p.x), p.vertices.iter().map(|v| v.p.y));
        Some([x.clone().fold(f64::MAX, f64::min), y.clone().fold(f64::MAX, f64::min), x.fold(f64::MIN, f64::max), y.fold(f64::MIN, f64::max)])
    };
    // Corners and the middles between them, round from (0, 0).
    assert_eq!(size(0, v(-5.0, -2.0)), Some([-5.0, -2.0, 10.0, 10.0]));
    assert_eq!(size(4, v(14.0, 12.0)), Some([0.0, 0.0, 14.0, 12.0]));
    assert_eq!(size(1, v(7.0, -3.0)), Some([0.0, -3.0, 10.0, 10.0]));
    assert_eq!(size(3, v(15.0, 9.0)), Some([0.0, 0.0, 15.0, 10.0]));
    assert_eq!(size(4, v(0.0, 12.0)), None, "no width would be left");
    assert_eq!(size(8, v(1.0, 1.0)), None, "no such grip");
    let skew = stretch_grip(&square, 0, v(-5.0, -2.0), false).unwrap();
    assert!(upright_rectangle(&skew).is_none());
}

/// Nothing sensible left, no such grip, or a point that is not one: refused.
#[test]
fn what_would_leave_nothing_is_refused() {
    let circle = EntityKind::Circle(Circle { center: Vec3::ZERO, radius: 2.0, fill: None });
    assert!(stretch_grip(&circle, 1, Vec2::ZERO, false).is_none());
    assert!(stretch_grip(&circle, 9, v(1.0, 1.0), false).is_none());
    assert!(stretch_grip(&line(), 0, v(f64::NAN, 0.0), false).is_none());
    assert!(grip_action(&line(), 2, GripAction::Lengthen, None, Some(-10.0)).is_none());
    let mut two = square();
    for _ in 0..2 {
        two = grip_action(&two, 0, GripAction::RemoveVertex, None, None).unwrap();
    }
    assert!(grip_action(&two, 0, GripAction::RemoveVertex, None, None).is_none(), "a polyline keeps two corners");
}

/// Turning, scaling and mirroring keep the grip they go by in its place.
#[test]
fn the_modes_go_by_the_grip() {
    let base = v(3.0, 4.0);
    for mode in [GripMode::Rotate, GripMode::Scale, GripMode::Mirror] {
        assert!(mode_matrix(mode, base, v(5.0, 9.0)).unwrap().apply(base).near(base, 1e-9), "{mode:?}");
    }
    assert!(mode_matrix(GripMode::Scale, base, base).is_none());
}
