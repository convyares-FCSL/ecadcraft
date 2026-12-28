//! Whether a part has the shape it was drawn with, and how it stands on each face of the enclosure.

use ecad_solidcraft_plugin::block::Block;
use ecad_solidcraft_plugin::facing::{NOT_TURNED, Pose, Rotation, Side, after, back};
use ecad_solidcraft_plugin::shape::{Counted, Same, Shape};
use serde_json::{Value, json};

fn shape(v: Value) -> Shape {
    let mut whole = json!({"size": [450000, 900000, 600000], "cut": null, "bodies": 1, "faces": [], "edges": [], "unread": []});
    for (k, x) in v.as_object().unwrap() {
        whole[k] = x.clone();
    }
    serde_json::from_value(whole).unwrap()
}

/// Numbers are in ten-thousandths of a millimetre, and 0.01 mm is no change.
#[test]
fn faces_are_paired_in_any_order_and_within_a_hundredth() {
    let faces = [[0, 100000, 1000, 2000, 0, 0], [1, 50000, 200000, 400000, 0, 112500], [1, 50000, 250000, 400000, 0, 112500]];
    let one = shape(json!({"faces": faces}));
    let near = shape(json!({"faces": [[1, 50080, 250000, 399920, 0, 112500], faces[0], faces[1]]}));
    assert_eq!((one.compare(&near), near.compare(&one)), (Same::Yes, Same::Yes));
    // A hole moved by a fiftieth, and one face standing for two.
    for other in [json!([faces[0], faces[1], [1, 50000, 250200, 400000, 0, 112500]]), json!([faces[0], faces[1], faces[1]])] {
        assert_eq!(one.compare(&shape(json!({"faces": other}))), Same::No, "{other}");
    }
    assert_eq!(one.compare(&shape(json!({"faces": faces, "cut": 100000}))), Same::No, "cut at a door and not");
    assert_eq!(one.compare(&shape(json!({"faces": faces, "size": [450000, 900000, 600200]}))), Same::No);
}

#[test]
fn a_body_that_cannot_be_read_is_never_said_to_be_the_same() {
    let unread = |volume: f64| shape(json!({"unread": [{"name": "Body", "volume": volume, "area": 5000.0, "centre": [1, 2, 3]}]}));
    assert_eq!(unread(1000.0).compare(&unread(1000.0)), Same::NotSure(vec!["Body".into()]));
    assert_eq!(unread(1000.0).compare(&unread(1010.0)), Same::No);
    let of = |faces, edges| Counted { faces, edges, ..Counted::default() }.is_readable();
    assert!(of(2000, 2900) && !of(2400, 0) && !of(0, 3100));
}

fn quarter_about(out: [f64; 3]) -> Rotation {
    // Anticlockwise as seen by one towards whom `out` points.
    let cross = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    NOT_TURNED.map(|e| [0, 1, 2].map(|k| cross(out, e)[k] + out[k] * dot(out, e)))
}

#[test]
fn a_quarter_turn_is_counted_anticlockwise_as_one_looks_at_the_face() {
    for side in Side::ALL {
        let turn = quarter_about(side.axes()[2]);
        let half = after(&turn, &turn);
        let turns = [NOT_TURNED, turn, half, after(&turn, &half)].map(|r| side.quarter(&r));
        assert_eq!(turns, [Some(0), Some(90), Some(180), Some(270)], "{side:?}");
        assert_eq!(side.quarter(&after(&turn, &back(&turn))), Some(0));
        let (s, c) = 30f64.to_radians().sin_cos();
        assert_eq!(side.quarter(&[[c, s, 0.0], [-s, c, 0.0], [0.0, 0.0, 1.0]]), None, "{side:?}");
    }
}

#[test]
fn each_face_is_looked_at_from_in_front_with_right_up_and_out_square_to_one_another() {
    for side in Side::ALL {
        let [r, u, o] = side.axes();
        let cross = [r[1] * u[2] - r[2] * u[1], r[2] * u[0] - r[0] * u[2], r[0] * u[1] - r[1] * u[0]];
        assert_eq!(cross.map(|v| v + 0.0), o.map(|v| v + 0.0), "{side:?} is not mirrored");
    }
    // The front of the enclosure is towards -y.
    let out = [Side::DoorOutside, Side::LeftOutside, Side::RightOutside, Side::TopOutside].map(|s| s.axes()[2]);
    assert_eq!(out, [[0.0, -1.0, 0.0], [-1.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]);
}

/// The faces read of a part are used for its view from the left too, so each has to come out where it would be read from there.
#[test]
fn a_place_on_a_part_is_found_again_as_it_stands_seen_from_the_left() {
    let b = Block { name: "part".into(), min: [100.0, -80.0, 300.0], max: [140.0, -5.0, 390.0] };
    let p = [111.0, -70.0, 317.0];
    for side in [Side::Plate, Side::DoorOutside, Side::DoorInside] {
        for turn in [0, 90, 180, 270] {
            let pose = Pose { side, turn, flat: side.flat_box(&b) };
            let left = pose.from_left();
            assert_eq!((left.size(), left.local(b.min).map(|v| v + 0.0)), ([75.0, 90.0, 40.0], [75.0, 0.0, 0.0]), "right is towards the door");
            assert_eq!(pose.stood(pose.local(p)), left.local(p), "{side:?} {turn}");
        }
    }
}

/// ECAD's rule: the inside is what one sees after walking round the wall, so right is left there; on the top and the bottom up turns instead.
#[test]
fn the_inside_of_a_wall_is_its_outside_mirrored() {
    for outside in Side::ALL.into_iter().filter(|s| s.is_outside() && s.inside().is_some()) {
        let ([r, u, o], [r2, u2, o2]) = (outside.axes(), outside.inside().unwrap().axes());
        let minus = |v: [f64; 3]| v.map(|x| 0.0 - x);
        let is_level = matches!(outside, Side::TopOutside | Side::BottomOutside);
        assert_eq!((r2, u2, o2), if is_level { (r, minus(u), minus(o)) } else { (minus(r), u, minus(o)) }, "{outside:?}");
    }
    assert_eq!((Side::BackOutside.inside(), Side::Plate.inside()), (None, None));
    assert!(Side::ALL.into_iter().all(|s| Side::of_word(s.word()) == Some(s)));
}

/// One place in the design as each wall has it, by hand: the enclosure is 600 wide, 800 high and 250 deep, its front at y = -250.
#[test]
fn a_place_on_each_wall_is_where_ecad_says_it_is() {
    let all = Block { name: "all".into(), min: [0.0, -250.0, 0.0], max: [600.0, 0.0, 800.0] };
    let cases = [
        // 40 from the front edge and 100 up on the left side: seen from outside the front is to the right.
        (Side::LeftOutside, [210.0, 100.0], [0.0, -210.0, 100.0]),
        (Side::LeftInside, [40.0, 100.0], [0.0, -210.0, 100.0]),
        (Side::RightOutside, [40.0, 100.0], [600.0, -210.0, 100.0]),
        (Side::RightInside, [210.0, 100.0], [600.0, -210.0, 100.0]),
        (Side::TopOutside, [70.0, 40.0], [70.0, -210.0, 800.0]),
        (Side::TopInside, [70.0, 210.0], [70.0, -210.0, 800.0]),
        (Side::BottomOutside, [70.0, 210.0], [70.0, -210.0, 0.0]),
        (Side::BottomInside, [70.0, 40.0], [70.0, -210.0, 0.0]),
        (Side::BackOutside, [530.0, 100.0], [70.0, 0.0, 100.0]),
    ];
    for (side, at, design) in cases {
        let low = side.flat_box(&all).min;
        assert_eq!(side.in_design([low[0] + at[0], low[1] + at[1], side.plane(&all)]).map(|v| v + 0.0), design, "{side:?}");
    }
}

#[test]
fn a_place_on_a_turned_part_is_the_same_place_before_its_turn() {
    // 40 wide, 80 high and 60 deep, on the plate's front at y = 0, with a screw 5 from its left and 10 from its foot.
    for (turn, screw, size) in
        [(0, [5.0, 10.0], [40.0, 80.0]), (90, [70.0, 5.0], [80.0, 40.0]), (180, [35.0, 70.0], [40.0, 80.0]), (270, [10.0, 35.0], [80.0, 40.0])]
    {
        let b = Block { name: "part".into(), min: [100.0, -60.0, 200.0], max: [100.0 + size[0], 0.0, 200.0 + size[1]] };
        let pose = Pose { side: Side::Plate, turn, flat: Side::Plate.flat_box(&b) };
        assert_eq!(pose.size(), [40.0, 80.0, 60.0]);
        assert_eq!(pose.local([100.0 + screw[0], -45.0, 200.0 + screw[1]]), [5.0, 10.0, 15.0], "{turn}");
    }
}
