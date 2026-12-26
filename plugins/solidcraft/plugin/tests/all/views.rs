//! One part's view: its lines read from SolidCraft's SVG and joined up, its outline traced from the silhouette and put on them, and
//! the one order and the limits it is written with.

use std::f64::consts::PI;

use ecad_solidcraft_plugin::part_view::{Hole, Line, MAX_SHAPES, Mm, PartView, Region};
use ecad_solidcraft_plugin::picture::{Curve, Picture, read};
use ecad_solidcraft_plugin::silhouette::{Rows, regions};
use serde_json::{Value, json};

fn path(points: &[Mm]) -> Line {
    Line::Path(points.iter().map(|p| (*p, None)).collect())
}

fn plate(w: f64, h: f64, holes: Vec<Line>) -> Region {
    Region { outer: path(&[[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]]), holes }
}

fn json_of(v: &PartView) -> Value {
    serde_json::from_str(&v.canonical()).unwrap()
}

/// The sheet's SVG with a view of `d`, as SolidCraft writes it.
fn svg(d: &str) -> String {
    format!(
        r#"<svg width="200mm" height="100mm"><g data-kind="drawing_border"><path d="M0 0L9 9"/></g><g data-kind="view"><path d="{d}"/></g></svg>"#
    )
}

fn lines_of(d: &str) -> Value {
    let curves = read(&svg(d), &|p| p, 0.0).unwrap();
    json_of(&PartView::of([200.0, 100.0], &[plate(200.0, 100.0, vec![])], &Picture::of(curves).lines(&[])).0)["lines"].take()
}

#[test]
fn a_view_has_one_text_however_its_shapes_are_given() {
    let circle = Line::Circle { centre: [10.0, 10.0], radius: 3.0 };
    let one = PartView::of([45.0, 90.0], &[plate(45.0, 90.0, vec![circle.clone()])], &[path(&[[0.0, 20.0], [45.0, 20.0]]), circle.clone()]).0;
    let outer = path(&[[45.0, 90.0], [45.0, 0.0], [0.0, 0.0], [0.0, 90.0]]);
    let lines = [circle.clone(), path(&[[45.0, 20.0], [0.0, 20.000000001]]), circle.clone()];
    let other = PartView::of([45.0, 90.0], &[Region { outer, holes: vec![circle] }], &lines).0;
    assert_eq!((one.canonical(), one.name()), (other.canonical(), other.name()));
    assert_eq!(json_of(&one)["lines"], json!([{"circle": [1000, 1000, 300]}, {"line": [0, 2000, 4500, 2000]}]));
    assert_eq!(json_of(&one.plain())["lines"], json!([]));
    assert_eq!(PartView::kept(&one.canonical()).unwrap(), one);
}

#[test]
fn an_outline_with_no_area_is_the_box_and_lines_over_a_limit_are_left_out_and_said() {
    let flat = Region { outer: path(&[[0.0, 0.0], [45.0, 0.0]]), holes: vec![] };
    let (v, heavy) = PartView::of([45.0, 90.0], &[flat], &[]);
    assert!(!heavy);
    assert_eq!(json_of(&v)["outline"][0]["outer"], json!({"path": [[0, 0], [4500, 0], [4500, 9000], [0, 9000]]}));
    let many: Vec<Line> = (0..=MAX_SHAPES).map(|i| path(&[[0.0, i as f64 / 100.0], [45.0, i as f64 / 100.0]])).collect();
    let (v, heavy) = PartView::of([45.0, 300.0], &[plate(45.0, 300.0, vec![])], &many);
    assert!(heavy && json_of(&v)["lines"] == json!([]));
}

#[test]
fn round_and_upright_rectangular_holes_are_found_and_taken_out_one_by_one() {
    let slot = path(&[[60.0, 20.0], [60.0, 50.0], [80.0, 50.0], [80.0, 20.0]]);
    let skew = path(&[[60.0, 60.0], [65.0, 90.0], [80.0, 90.0]]);
    let v = PartView::of([100.0, 100.0], &[plate(100.0, 100.0, vec![Line::Circle { centre: [20.0, 30.0], radius: 11.25 }, slot, skew])], &[]).0;
    let round = Hole::Round { centre: [20.0, 30.0], diameter: 22.5 };
    assert_eq!(v.holes(), [round, Hole::Rect { centre: [70.0, 35.0], size: [20.0, 30.0] }]);
    let without = v.without_hole(round);
    assert_eq!((without.holes().len(), json_of(&without)["outline"][0]["holes"].as_array().unwrap().len()), (1, 2));
}

#[test]
fn a_view_is_read_with_y_up_and_its_pieces_joined() {
    // A line in three pieces, one given backwards, and a circle in two halves; the border is no part of the view.
    let lines = lines_of("M10 20L30 20M50 20L30 20M50 20L70.5 20M40 50A5 5 0 0 1 30 50M30 50A5 5 0 0 1 40 50");
    assert_eq!(lines, json!([{"circle": [3500, 5000, 500]}, {"line": [1000, 8000, 7050, 8000]}]));
    // Which side of its ends an arc runs: with y down on the sheet, sweep 1 is clockwise as one sees it.
    assert_eq!(lines_of("M40 50A5 5 0 0 1 30 50"), json!([{"arc": [3000, 5000, 3500, 4500, 4000, 5000]}]));
    assert!(read(&svg("M0 0C1 1 2 2 3 3"), &|p| p, 0.0).is_err() && read("<svg/>", &|p| p, 0.0).is_err());
}

#[test]
fn numbers_of_every_form_are_read_as_they_are() {
    let given = ["12.345678", "-0.5", "1.5e1", "123456789.123456789", "7"];
    for n in given {
        let curves = read(&svg(&format!("M{n} 0L{n} 50")), &|p| p, 0.0).unwrap();
        assert_eq!(curves, [Curve::Line { a: [n.parse().unwrap(), 100.0], b: [n.parse().unwrap(), 50.0] }], "{n}");
    }
}

/// SolidCraft leaves out a piece of an edge that lies exactly behind another. A gap may be real too, so a longer one is closed only
/// when the part seen from a little aside has the line.
#[test]
fn a_small_gap_is_closed_when_it_is_sure_or_a_witness_has_the_line() {
    let picture = |d: &str| Picture::of(read(&svg(d), &|p| p, 0.0).unwrap());
    let whole = path(&[[10.0, 80.0], [50.0, 80.0]]);
    let tiny = picture("M10 20L30 20M30.1 20L50 20");
    assert_eq!(tiny.sure_lines().unwrap(), std::slice::from_ref(&whole));
    let gap = picture("M10 20L30 20M31 20L50 20");
    assert!(gap.sure_lines().is_none(), "only a witness can tell");
    assert_eq!(gap.lines(&[]).len(), 2, "with none it stays");
    assert_eq!(gap.lines(&[picture("M10 20.02L50 20.02")]), [whole]);
    let far = picture("M10 20L30 20M33 20L50 20");
    assert_eq!(far.sure_lines().unwrap().len(), 2, "a gap of 3 mm is a gap");
    // Of a circle as well.
    let (a, b) = (0.05f64, 2.0 * PI - 0.05);
    let at = |t: f64| format!("{} {}", 50.0 + 20.0 * t.cos(), 50.0 + 20.0 * t.sin());
    let ring = picture(&format!("M{}A20 20 0 1 1 {}", at(a), at(b)));
    let witness = picture("M70 50A20 20 0 0 1 30 50M30 50A20 20 0 0 1 70 50");
    assert!(ring.sure_lines().is_none() && matches!(ring.lines(&[witness]).as_slice(), [Line::Circle { .. }]));
}

/// The rows of a picture of `w` by `h` pixels in which `is_filled` says what is covered at a pixel's middle, from the top down.
fn picture_of(w: usize, h: usize, is_filled: &dyn Fn(Mm) -> bool) -> Rows {
    (0..h)
        .map(|r| {
            let mut spans: Vec<[i64; 2]> = Vec::new();
            for c in (0..w).filter(|c| is_filled([*c as f64 + 0.5, (h - r) as f64 - 0.5])) {
                match spans.last_mut() {
                    Some(s) if s[1] == c as i64 => s[1] += 1,
                    _ => spans.push([c as i64, c as i64 + 1]),
                }
            }
            spans
        })
        .collect()
}

fn traced(size: usize, is_filled: &dyn Fn(Mm) -> bool, curves: &[Curve]) -> Value {
    let rows = picture_of(size, size, is_filled);
    let r = regions(&rows, &|p| [p[0], size as f64 - p[1]], 1.0, curves);
    json_of(&PartView::of([size as f64; 2], &r, &[]).0)["outline"].take()
}

fn side(a: Mm, b: Mm) -> Curve {
    Curve::Line { a, b }
}

#[test]
fn a_side_of_the_outline_is_the_outermost_line_drawn_along_it() {
    let inside = |p: Mm| p[0] > 10.3 && p[0] < 80.3 && p[1] > 10.3 && p[1] < 60.3;
    let (a, b, c, d) = ([10.3, 10.3], [80.3, 10.3], [80.3, 60.3], [10.3, 60.3]);
    // The front edge of a chamfer is drawn half a pixel inside each side.
    let near = [side([10.8, 10.8], [79.8, 10.8]), side([10.8, 10.8], [10.8, 59.8])];
    let curves = [&near[..], &[side(a, b), side(c, b), side(c, d), side(a, d)]].concat();
    let outline = traced(100, &inside, &curves);
    assert_eq!(outline, json!([{"holes": [], "outer": {"path": [[1030, 1030], [8030, 1030], [8030, 6030], [1030, 6030]]}}]));
}

#[test]
fn a_hole_keeps_its_straight_sides_and_the_small_roundings_between_them() {
    // 30 by 20 with corners rounded by half a pixel, too small for the picture to show.
    let r = 0.5;
    let (x, y) = ([35.3, 65.3], [40.4, 60.4]);
    let arc = |cx: f64, cy: f64, from: f64| Curve::Arc { centre: [cx, cy], radius: r, from, to: from + PI / 2.0 };
    let curves = [
        side([x[0] + r, y[0]], [x[1] - r, y[0]]),
        side([x[1], y[0] + r], [x[1], y[1] - r]),
        side([x[1] - r, y[1]], [x[0] + r, y[1]]),
        side([x[0], y[1] - r], [x[0], y[0] + r]),
        arc(x[0] + r, y[0] + r, PI),
        arc(x[1] - r, y[0] + r, 1.5 * PI),
        arc(x[1] - r, y[1] - r, 0.0),
        arc(x[0] + r, y[1] - r, 0.5 * PI),
    ];
    let filled = |p: Mm| !(p[0] > x[0] && p[0] < x[1] && p[1] > y[0] && p[1] < y[1]);
    let hole = traced(100, &filled, &curves)[0]["holes"][0]["path"].take();
    // Clockwise from its lowest point of the left side, each rounding an arc.
    let expected = json!([
        [3530, 4090],
        [3530, 5990, 3545, 6025],
        [3580, 6040],
        [6480, 6040, 6515, 6025],
        [6530, 5990],
        [6530, 4090, 6515, 4055],
        [6480, 4040],
        [3580, 4040, 3545, 4055]
    ]);
    assert_eq!(hole, expected);
}

#[test]
fn a_round_outline_and_a_round_hole_are_their_circles() {
    let off = |p: Mm| (p[0] - 50.0).hypot(p[1] - 50.0);
    let circle = |radius: f64| Curve::Arc { centre: [50.0, 50.0], radius, from: 0.0, to: 2.0 * PI };
    let outline = traced(100, &|p| off(p) < 40.2 && off(p) > 12.6, &[circle(40.2), circle(12.6), circle(38.0)]);
    assert_eq!(outline, json!([{"holes": [{"circle": [5000, 5000, 1260]}], "outer": {"circle": [5000, 5000, 4020]}}]));
}

#[test]
fn what_follows_no_line_is_right_to_a_pixel_and_a_part_in_two_pieces_is_two() {
    let outline = traced(100, &|p| p[0] < 30.0 || (p[0] > 60.0 && p[1] < 50.0), &[]);
    let boxes =
        [[0, 0, 3000, 10000], [6000, 0, 10000, 5000]].map(|[a, b, c, d]| json!({"holes": [], "outer": {"path": [[a, b], [c, b], [c, d], [a, d]]}}));
    assert_eq!(outline, json!(boxes));
}
