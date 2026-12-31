//! Which face a device stands on: the cases a real panel brings, and the ones that must not be guessed.

use ecad_solidcraft_plugin::block::Block;
use ecad_solidcraft_plugin::facing::Side;
use ecad_solidcraft_plugin::sheet::{Sheet, Sheets};
use ecad_solidcraft_plugin::standing::{faces_of, is_well_off, side_of, side_of_plate};

/// A box `across` wide, 100 high and `from`..`to` in depth (the front is towards minus), its middle at x and z 300.
fn device(from: f64, to: f64) -> Block {
    Block { name: "-K1".into(), min: [280.0, from, 250.0], max: [320.0, to, 350.0] }
}

fn flat(name: &str, front: f64, back: f64) -> Sheet {
    Sheet::of(name, &[Block { name: name.into(), min: [0.0, front, 0.0], max: [600.0, back, 600.0] }])
}

/// A plate with its front at 0 and a door from -202 to -200.
fn panel() -> (Sheet, Sheet) {
    (flat("mounting plate", 0.0, 2.0), flat("door", -202.0, -200.0))
}

#[test]
fn a_device_is_on_the_face_it_is_at() {
    let (plate, door) = panel();
    let cases = [
        ("on the plate", device(-60.0, 0.0), Side::Plate),
        ("a little into the plate", device(-60.0, 3.4), Side::Plate),
        ("on a 15 mm rail", device(-75.0, -15.0), Side::Plate),
        ("on a rail on brackets", device(-100.0, -40.0), Side::Plate),
        ("behind the door", device(-200.0, -150.0), Side::DoorInside),
        ("through the door", device(-240.0, -150.0), Side::DoorOutside),
        ("on the door's outside", device(-230.0, -202.0), Side::DoorOutside),
        ("a hair through the door", device(-202.8, -150.0), Side::DoorInside),
        ("a little short of the door", device(-187.0, -140.0), Side::DoorInside),
    ];
    for (what, b, face) in cases {
        assert_eq!(faces_of(&b, &plate, &door), &[face][..], "{what}");
    }
    assert_eq!(faces_of(&device(-198.0, 0.0), &plate, &door), &[Side::Plate, Side::DoorInside][..], "from plate to door");
}

#[test]
fn a_device_near_neither_face_is_not_guessed() {
    let (plate, door) = panel();
    let mut beside = device(-60.0, 0.0);
    (beside.min[0], beside.max[0]) = (650.0, 690.0);
    let cases = [
        ("half way between them", device(-120.0, -80.0)),
        ("in front of the closed door", device(-400.0, -350.0)),
        ("behind the plate", device(10.0, 40.0)),
        ("beside the enclosure", beside),
    ];
    for (what, b) in cases {
        assert!(faces_of(&b, &plate, &door).is_empty(), "{what}");
    }
}

/// The enclosure is 700 wide and high, 250 deep, 50 more than the plate on each side.
fn in_enclosure(plate: Sheet, door: Sheet) -> Sheets {
    Sheets { plate, door, enclosure: Some(Block { name: "enclosure".into(), min: [-50.0, -202.0, -50.0], max: [650.0, 48.0, 650.0] }) }
}

#[test]
fn a_part_that_reaches_both_faces_is_where_ecad_or_its_location_has_it_and_one_that_touches_a_wall_is_on_that() {
    let (plate, door) = panel();
    let sheets = in_enclosure(plate, door);
    let through = device(-198.0, 0.0);
    let decided = |by: &[Side]| side_of(&through, by, &sheets).unwrap();
    assert_eq!([Side::DoorInside, Side::Plate, Side::LeftOutside].map(|s| decided(&[s])), [Side::DoorInside, Side::Plate, Side::Plate]);
    assert_eq!(decided(&[Side::DoorInside, Side::Plate]), Side::DoorInside, "the first that it is at decides");
    assert_eq!(decided(&[Side::TopInside, Side::DoorInside]), Side::DoorInside);
    let on_top = |clear: f64| Block { name: "-H1".into(), min: [280.0, -100.0, 650.0 + clear], max: [320.0, -60.0, 720.0] };
    assert_eq!(side_of(&on_top(1.0), &[Side::Plate], &sheets), Some(Side::TopOutside));
    assert_eq!(side_of(&on_top(10.0), &[Side::TopOutside], &sheets), None, "it does not touch the wall");
    // What is a little clear of the wall it is said to be on is not worth a word.
    let off = |b: &Block, side: Side| is_well_off(b, side, &sheets);
    assert_eq!([off(&on_top(10.0), Side::TopOutside), off(&on_top(40.0), Side::TopOutside), off(&on_top(10.0), Side::Plate)], [false, true, true]);
    assert_eq!([Side::Plate, Side::DoorOutside, Side::RightInside].map(|s| off(&through, s)), [false, false, true]);
}

/// Each wall as that of [`in_enclosure`], with a part of 40 x 40 on its middle that starts `from` and ends `to` out of its outer face.
#[test]
fn a_part_at_a_wall_is_outside_when_it_stands_out_of_it_and_inside_when_it_is_near_it() {
    // No plate or door, so that nothing else is near.
    let sheets = in_enclosure(Sheet::Absent, Sheet::Absent);
    let all = sheets.enclosure.clone().unwrap();
    let part = |wall: Side, from: f64, to: f64| {
        let flat = wall.flat_box(&all);
        let [x, y] = flat.centre();
        let [a, b] = [[x - 20.0, y - 20.0, flat.max[2] + from], [x + 20.0, y + 20.0, flat.max[2] + to]].map(|p| wall.in_design(p));
        Block { name: "-K1".into(), min: [0, 1, 2].map(|k| a[k].min(b[k])), max: [0, 1, 2].map(|k| a[k].max(b[k])) }
    };
    for wall in Side::ALL.into_iter().filter(|s| s.is_outside() && !s.is_door()) {
        let at = |from: f64, to: f64| side_of(&part(wall, from, to), &[], &sheets);
        let outside = [(0.0, 30.0), (-50.0, 30.0), (-50.0, 1.5), (2.5, 30.0)].map(|(a, b)| at(a, b));
        assert_eq!(outside, [Some(wall); 4], "{wall:?}");
        assert_eq!([at(4.0, 30.0), at(-60.0, -21.0)], [None; 2], "{wall:?}: well clear of it on either side");
        // Out of it by no more than a rounding, flat on it, and on a rail.
        let inside = [(-50.0, 0.8), (-52.0, -2.0), (-60.0, -19.0)].map(|(a, b)| at(a, b));
        assert_eq!(inside, [wall.inside(); 3], "{wall:?}");
    }
}

/// A side mounting plate reaches almost to the door, and a device on the door may stand close to a wall.
#[test]
fn of_the_door_and_a_wall_the_nearest_has_what_is_inside_both() {
    let sheets =
        in_enclosure(Sheet::Absent, Sheet::of("door", &[Block { name: "door".into(), min: [-50.0, -202.0, -50.0], max: [650.0, -200.0, 650.0] }]));
    let at = |x: [f64; 2], y: [f64; 2]| side_of(&Block { name: "plate".into(), min: [x[0], y[0], 200.0], max: [x[1], y[1], 500.0] }, &[], &sheets);
    assert_eq!(at([-48.0, -46.0], [-185.0, -20.0]), Some(Side::LeftInside));
    assert_eq!(at([-35.0, 5.0], [-200.0, -150.0]), Some(Side::DoorInside));
    assert_eq!(at([-50.0, -10.0], [-200.0, -150.0]), Some(Side::DoorInside), "as near to both");
}

/// A device on the plate beside a side wall touches both.
#[test]
fn a_part_on_the_plate_beside_a_wall_is_where_ecad_has_it() {
    let sheets = in_enclosure(flat("mounting plate", 0.0, 2.0), Sheet::Absent);
    let beside = Block { name: "-K1".into(), min: [-40.0, -60.0, 300.0], max: [60.0, 0.0, 340.0] };
    let at = |by: &[Side]| side_of(&beside, by, &sheets);
    assert_eq!([at(&[]), at(&[Side::LeftInside, Side::Plate]), at(&[Side::Plate])], [Side::Plate, Side::LeftInside, Side::Plate].map(Some));
}

#[test]
fn a_door_that_is_open_or_gone_leaves_only_what_is_at_the_plate() {
    let (plate, _) = panel();
    let open = Sheet::of("door", &[Block { name: "Door".into(), min: [600.0, -800.0, 0.0], max: [602.0, -200.0, 600.0] }]);
    for (door, why) in [(open, "does not lie flat"), (Sheet::of("door", &[]), "no body")] {
        assert!(matches!(&door, Sheet::Unknown(w) if w.contains(why)), "{door:?}");
        assert_eq!(faces_of(&device(-60.0, 0.0), &plate, &door), &[Side::Plate][..]);
        assert!(faces_of(&device(-110.0, -50.0), &plate, &door).is_empty(), "between the two it could be on either");
    }
    assert_eq!(faces_of(&device(-110.0, -50.0), &plate, &Sheet::Absent), &[Side::Plate][..], "a panel with no door");
}

/// A gland plate as wide as the enclosure touches its side walls too, and one in the opening stands out of neither side of the wall.
#[test]
fn a_fitted_plate_is_on_the_wall_it_lies_flat_in_and_on_the_side_of_it_that_ecad_has() {
    let sheets = in_enclosure(flat("mounting plate", 0.0, 2.0), flat("door", -202.0, -200.0));
    // The bottom's outer face is at -50.
    let lying = |z: [f64; 2]| Block { name: "Gland plate 1".into(), min: [-50.0, -195.0, z[0]], max: [650.0, 45.0, z[1]] };
    let at = |z: [f64; 2], by: &[Side]| side_of_plate(&lying(z), by, &sheets);
    let (out, inside) = (Side::BottomOutside, Side::BottomInside);
    for (what, z, first) in [
        ("on the outside", [-52.0, -50.0], out),
        ("flush in the opening", [-50.0, -48.0], out),
        ("laid on the inside, over the opening", [-48.5, -46.5], inside),
    ] {
        assert_eq!([at(z, &[out]), at(z, &[inside])], [Some(out), Some(inside)], "{what}: ECADCraft has the side");
        assert_eq!(at(z, &[Side::RightOutside]), Some(first), "{what}: moved here from another wall");
    }
    assert_eq!(at([-40.0, -38.0], &[out]), Some(inside), "well inside the enclosure it is not on its outside");
    assert_eq!(at([0.0, 2.0], &[out]), None, "in the middle of the cabinet");
    // With its connectors in it a plate is as deep as it is wide, and is taken as any other part.
    let deep = Block { name: "Connector plate 1".into(), min: [200.0, -120.0, -50.0], max: [260.0, -60.0, 20.0] };
    assert_eq!(side_of_plate(&deep, &[], &sheets), Some(inside));
}
