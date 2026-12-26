//! A path cut to a rectangle.

use ecad_electrical::panel::geometry::paths_inside;
use ecad_model::Pt;

fn cut(points: &[(f64, f64)]) -> Vec<Vec<(f64, f64)>> {
    let points: Vec<Pt> = points.iter().map(|(x, y)| Pt::new(*x, *y)).collect();
    let inside = paths_inside(&points, Pt::new(0.0, 0.0), Pt::new(10.0, 10.0));
    inside.into_iter().map(|v| v.into_iter().map(|p| (p.x, p.y)).collect()).collect()
}

#[test]
fn a_path_keeps_its_corners_inside_and_ends_at_the_edge() {
    assert_eq!(cut(&[(-5.0, 5.0), (5.0, 5.0), (5.0, 20.0)]), [vec![(0.0, 5.0), (5.0, 5.0), (5.0, 10.0)]]);
}

#[test]
fn a_path_that_leaves_and_comes_back_is_two() {
    assert_eq!(cut(&[(2.0, 5.0), (2.0, 15.0), (8.0, 15.0), (8.0, 5.0)]), [vec![(2.0, 5.0), (2.0, 10.0)], vec![(8.0, 10.0), (8.0, 5.0)]]);
}

#[test]
fn a_path_outside_leaves_nothing() {
    assert!(cut(&[(-5.0, 20.0), (20.0, 20.0), (20.0, -5.0)]).is_empty());
}
