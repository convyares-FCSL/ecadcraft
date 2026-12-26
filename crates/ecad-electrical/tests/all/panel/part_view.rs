//! Part views: one order and one name for one picture however it was written, the outline and lines given out as segments, and
//! every reason a view is refused for.

use ecad_electrical::panel::part_view::{MAX_BYTES, MAX_POINTS, MAX_SHAPES, MAX_SIDE, PartView, Point, Segment, Shape, ViewError};
use serde_json::{Value, json};

fn read(v: &Value) -> Result<PartView, ViewError> {
    PartView::read(&v.to_string())
}

/// A view 100 × 50 mm with its box as the outline.
fn boxed(lines: Value) -> Value {
    json!({ "size": [10000, 5000], "lines": lines, "outline": [{ "holes": [], "outer": { "path": [[0, 0], [10000, 0], [10000, 5000], [0, 5000]] } }] })
}

fn pierced(outer: Value, holes: Value) -> Value {
    json!({ "size": [10000, 5000], "lines": [], "outline": [{ "holes": holes, "outer": outer }] })
}

/// Whether two views are the same picture: the same bytes and the same name.
fn same(a: &Value, b: &Value) -> bool {
    let (a, b) = (read(a).unwrap(), read(b).unwrap());
    assert_eq!(a.canonical() == b.canonical(), a.name() == b.name());
    a.name() == b.name()
}

const fn at(x: i32, y: i32) -> Point {
    Point { x, y }
}

fn segments(s: Shape<'_>) -> (Vec<Segment>, bool) {
    match s {
        Shape::Path { segments, closed } => (segments.collect(), closed),
        Shape::Circle { .. } => panic!("a circle"),
    }
}

#[test]
fn a_line_drawn_either_way_is_one_line() {
    let cases = [
        ("a line", json!([{ "line": [900, 100, 200, 300] }]), json!([{ "line": [200, 300, 900, 100] }])),
        ("an upright line", json!([{ "line": [200, 900, 200, 300] }]), json!([{ "line": [200, 300, 200, 900] }])),
        ("an arc", json!([{ "arc": [900, 0, 500, 400, 100, 0] }]), json!([{ "arc": [100, 0, 500, 400, 900, 0] }])),
        (
            "an open path with an arc",
            json!([{ "path": [[900, 0], [500, 0, 300, 200], [100, 0]] }]),
            json!([{ "path": [[100, 0, 300, 200], [500, 0], [900, 0]] }]),
        ),
        (
            "a closed path the other way and from another point",
            json!([{ "path": [[900, 900], [900, 100], [100, 100], [100, 900], [900, 900]] }]),
            json!([{ "path": [[100, 100], [900, 100], [900, 900], [100, 900], [100, 100]] }]),
        ),
        (
            "a closed path with no area",
            json!([{ "path": [[900, 0], [100, 0], [500, 0], [900, 0]] }]),
            json!([{ "path": [[100, 0], [900, 0], [500, 0], [100, 0]] }]),
        ),
        ("an arc that is flat", json!([{ "arc": [100, 0, 500, 0, 900, 0] }]), json!([{ "line": [100, 0, 900, 0] }])),
        ("a path of one step", json!([{ "path": [[100, 0, 500, 400], [900, 0]] }]), json!([{ "arc": [100, 0, 500, 400, 900, 0] }])),
        ("a point given twice", json!([{ "path": [[100, 0], [100, 0], [500, 0], [900, 7]] }]), json!([{ "path": [[100, 0], [500, 0], [900, 7]] }])),
        (
            "shapes in another order, one twice, one with no length",
            json!([{ "line": [1, 1, 5, 5] }, { "circle": [500, 500, 9] }, { "line": [7, 7, 7, 7] }, { "line": [5, 5, 1, 1] }]),
            json!([{ "circle": [500, 500, 9] }, { "line": [1, 1, 5, 5] }]),
        ),
    ];
    for (what, a, b) in cases {
        assert!(same(&boxed(a), &boxed(b)), "{what}");
    }
    assert!(!same(&boxed(json!([{ "line": [1, 1, 5, 5] }])), &boxed(json!([{ "line": [1, 1, 5, 6] }]))), "another line is another picture");
}

/// Outer boundaries run anticlockwise and holes clockwise, whichever way they were written.
#[test]
fn boundaries_run_one_way() {
    let outer =
        [json!({ "path": [[0, 0], [10000, 0], [10000, 5000], [0, 5000]] }), json!({ "path": [[10000, 5000], [10000, 0], [0, 0], [0, 5000]] })];
    let hole = [json!({ "path": [[100, 100], [200, 100], [200, 200]] }), json!({ "path": [[200, 200], [200, 100], [100, 100]] })];
    let area = |s: Shape<'_>| {
        let twice: i64 = segments(s)
            .0
            .iter()
            .map(|s| match s {
                Segment::Line { from, to } | Segment::Arc { from, to, .. } => {
                    i64::from(from.x) * i64::from(to.y) - i64::from(to.x) * i64::from(from.y)
                }
            })
            .sum();
        twice
    };
    let all: Vec<Value> = outer.iter().flat_map(|o| hole.iter().map(|h| pierced(o.clone(), json!([h])))).collect();
    for v in &all {
        assert!(same(v, &all[0]));
        let view = read(v).unwrap();
        let piece = view.outline().next().unwrap();
        assert!(area(piece.outer()) > 0);
        assert!(piece.holes().all(|h| area(h) < 0));
    }
}

/// A half circle and its diameter: only the arc's middle point says which way it runs.
#[test]
fn an_arcs_middle_point_counts_for_the_direction() {
    let up = json!({ "path": [[100, 0], [900, 0, 500, 400]] });
    let from_the_other_end = json!({ "path": [[900, 0, 500, 400], [100, 0]] });
    let the_other_way = json!({ "path": [[100, 0, 500, 400], [900, 0]] });
    assert!(same(&pierced(up.clone(), json!([])), &pierced(from_the_other_end, json!([]))));
    assert!(same(&pierced(up.clone(), json!([])), &pierced(the_other_way, json!([]))));
    let view = read(&pierced(up, json!([]))).unwrap();
    let (s, closed) = segments(view.outline().next().unwrap().outer());
    assert!(closed);
    assert_eq!(s, [Segment::Line { from: at(100, 0), to: at(900, 0) }, Segment::Arc { from: at(900, 0), via: at(500, 400), to: at(100, 0) }]);
}

/// A path through its first point more than once has one start, found in time that grows with its length only.
#[test]
fn a_path_through_its_first_point_again_has_one_start() {
    let petals = json!([[500, 500], [900, 600], [900, 900], [500, 500], [900, 100], [900, 200]]);
    let turned = json!([[500, 500], [900, 100], [900, 200], [500, 500], [900, 600], [900, 900]]);
    assert!(same(&pierced(json!({ "path": petals }), json!([])), &pierced(json!({ "path": turned }), json!([]))));
    // The same triangle walked round tens of thousands of times.
    let round: Vec<Value> = (0..MAX_POINTS / 3).flat_map(|_| [json!([0, 0]), json!([9, 0]), json!([9, 9])]).collect();
    assert_eq!(read(&pierced(json!({ "path": round }), json!([]))).unwrap().outline().count(), 1);
}

#[test]
fn lines_are_given_out_as_segments() {
    let view = read(&boxed(json!([
        { "arc": [100, 0, 500, 400, 900, 0] },
        { "circle": [500, 600, 70] },
        { "line": [0, 1, 2, 3] },
        { "path": [[0, 0], [10, 0, 20, 5], [10, 10]] },
        { "path": [[50, 50], [60, 50], [60, 60], [50, 50]] }
    ])))
    .unwrap();
    assert_eq!(view.size(), [10000, 5000]);
    let mut lines = view.lines();
    let mut next = || lines.next().unwrap();
    assert_eq!(segments(next()), (vec![Segment::Arc { from: at(100, 0), via: at(500, 400), to: at(900, 0) }], false));
    assert!(matches!(next(), Shape::Circle { centre, radius: 70 } if centre == at(500, 600)));
    assert_eq!(segments(next()), (vec![Segment::Line { from: at(0, 1), to: at(2, 3) }], false));
    assert_eq!(
        segments(next()),
        (vec![Segment::Line { from: at(0, 0), to: at(10, 0) }, Segment::Arc { from: at(10, 0), via: at(20, 5), to: at(10, 10) }], false)
    );
    let (steps, closed) = segments(next());
    assert!(closed && steps.len() == 3);
    assert!(lines.next().is_none());
}

/// The kept bytes read back as the same view.
#[test]
fn the_kept_bytes_are_the_view() {
    let view =
        read(&pierced(json!({ "circle": [5000, 2500, 2500] }), json!([{ "circle": [5000, 2500, 90] }, { "circle": [4000, 2500, 90] }]))).unwrap();
    let kept = view.canonical();
    let again = PartView::read(&kept).unwrap();
    assert_eq!(again, view);
    assert_eq!(again.canonical(), kept);
    assert!(!kept.contains([' ', '\n']));
}

/// A circle's centre and radius are each rounded, so its edge may stand one hundredth past the box and no more.
#[test]
fn a_circle_may_stand_one_hundredth_past_its_box() {
    let radius = |r: i32| read(&boxed(json!([{ "circle": [5000, 2500, r] }])));
    assert!(radius(2501).is_ok());
    assert_eq!(radius(2502), Err(ViewError::OutsideBox));
}

#[test]
fn what_is_not_a_view_is_refused() {
    let whole = json!({ "path": [[0, 0], [10000, 0], [10000, 5000], [0, 5000]] });
    let sized = |size: Value| json!({ "size": size, "lines": [], "outline": [{ "holes": [], "outer": whole }] });
    let cases = [
        ("a box of no width", sized(json!([0, 5000])), ViewError::Size),
        ("a box over 100 m", sized(json!([10000, MAX_SIDE + 1])), ViewError::Size),
        ("a line past the box", boxed(json!([{ "line": [0, 0, 10001, 0] }])), ViewError::OutsideBox),
        ("a line below 0", boxed(json!([{ "line": [0, -1, 5, 0] }])), ViewError::OutsideBox),
        ("an arc's middle past the box", boxed(json!([{ "arc": [0, 0, 5, 5001, 10, 0] }])), ViewError::OutsideBox),
        ("a path past the box", boxed(json!([{ "path": [[0, 0], [0, 5001]] }])), ViewError::OutsideBox),
        ("an outline past the box", pierced(json!({ "path": [[0, 0], [10001, 0], [0, 5000]] }), json!([])), ViewError::OutsideBox),
        ("a hole past the box", pierced(whole.clone(), json!([{ "path": [[0, 0], [1, 0, 5, -1], [0, 5]] }])), ViewError::OutsideBox),
        ("the largest numbers", boxed(json!([{ "circle": [i32::MAX, i32::MIN, i32::MAX] }])), ViewError::OutsideBox),
        ("a circle of no radius", boxed(json!([{ "circle": [5, 5, 0] }])), ViewError::NoRadius),
        ("a circle of less", pierced(whole.clone(), json!([{ "circle": [5, 5, -5] }])), ViewError::NoRadius),
        ("no outline", json!({ "size": [10000, 5000], "lines": [], "outline": [] }), ViewError::NoOutline),
        ("a boundary of no points", pierced(json!({ "path": [] }), json!([])), ViewError::NoArea),
        ("a boundary of one point", pierced(json!({ "path": [[5, 5]] }), json!([])), ViewError::NoArea),
        ("a boundary that is a line", pierced(json!({ "path": [[0, 0], [5, 5], [9, 9]] }), json!([])), ViewError::NoArea),
        ("a hole with no area", pierced(whole.clone(), json!([{ "path": [[5, 5], [9, 9]] }])), ViewError::NoArea),
    ];
    for (what, v, want) in cases {
        assert_eq!(read(&v), Err(want), "{what}");
    }
}

#[test]
fn a_text_that_is_not_written_as_a_view_is_refused() {
    let good = boxed(json!([])).to_string();
    let cases = [
        ("half a view", good[..good.len() / 2].to_string()),
        ("a key not known", good.replacen('{', r#"{"colour":1,"#, 1)),
        ("a key twice", good.replacen('{', r#"{"size":[1,1],"#, 1)),
        ("a key missing", good.replacen(r#""lines":[],"#, "", 1)),
        ("a shape not known", boxed(json!([{ "spline": [1, 2] }])).to_string()),
        ("two shapes in one", boxed(json!([{ "line": [0, 0, 1, 1], "circle": [1, 1, 1] }])).to_string()),
        ("an arc in an outline", pierced(json!({ "arc": [0, 0, 5, 5, 9, 0] }), json!([])).to_string()),
        ("a point of three numbers", boxed(json!([{ "path": [[0, 0, 1], [5, 5]] }])).to_string()),
        ("a point of five", boxed(json!([{ "path": [[0, 0, 1, 1, 1], [5, 5]] }])).to_string()),
        ("a point of one", boxed(json!([{ "path": [[0], [5, 5]] }])).to_string()),
        ("a line of three numbers", boxed(json!([{ "line": [0, 0, 1] }])).to_string()),
        ("a part of a hundredth", boxed(json!([{ "line": [0, 0, 1.5, 1] }])).to_string()),
        ("a number too large", boxed(json!([{ "line": [0, 0, 3_000_000_000_i64, 1] }])).to_string()),
        ("deep nesting", format!(r#"{{"lines":{}"#, "[".repeat(100_000))),
        ("more after the end", format!("{good}{good}")),
    ];
    for (what, text) in cases {
        let e = PartView::read(&text).expect_err(what);
        assert!(matches!(e, ViewError::Written(_)), "{what}: {e}");
        assert!(e.to_string().chars().count() < 400, "{what}: {e}");
    }
}

#[test]
fn a_view_over_a_limit_is_refused() {
    let lines = |n: usize| boxed(Value::Array((0..n).map(|i| json!({ "line": [0, 0, i % 100 + 1, i / 100] })).collect()));
    // The outline is a shape too.
    assert_eq!(read(&lines(MAX_SHAPES - 1)).unwrap().lines().count(), MAX_SHAPES - 1);
    assert_eq!(read(&lines(MAX_SHAPES)), Err(ViewError::TooManyShapes));
    // Four points are the outline's; an arc's middle point counts.
    let arcs = |n: usize| {
        let steps: Vec<Value> = (0..n / 2).map(|i| json!([i % 2, 0, 5, 5])).collect();
        boxed(json!([{ "path": steps }]))
    };
    assert!(read(&arcs(MAX_POINTS - 4)).is_ok());
    assert_eq!(read(&arcs(MAX_POINTS - 2)), Err(ViewError::TooManyPoints));
    let text = boxed(json!([])).to_string();
    let padded = |n: usize| format!("{}{text}", " ".repeat(n - text.len()));
    assert!(PartView::read(&padded(MAX_BYTES)).is_ok());
    assert_eq!(PartView::read(&padded(MAX_BYTES + 1)), Err(ViewError::TooLarge));
}

#[test]
fn an_arc_through_three_points_bends_the_way_it_runs() {
    let p = |(x, y)| Point { x, y };
    let near = |from, via, to, want: f64| {
        let got = Segment::Arc { from: p(from), via: p(via), to: p(to) }.bulge();
        assert!((got - want).abs() < 1e-12, "{got} for {want}");
    };
    // Half circles, either way round.
    near((0, 0), (10, -10), (20, 0), 1.0);
    near((20, 0), (10, -10), (0, 0), -1.0);
    // A quarter, and the three quarters left of it.
    near((500, 0), (300, 400), (0, 500), (std::f64::consts::PI / 8.0).tan());
    near((500, 0), (-300, -400), (0, 500), -(3.0 * std::f64::consts::PI / 8.0).tan());
    assert_eq!(Segment::Line { from: p((0, 0)), to: p((3, 4)) }.bulge(), 0.0);
}
