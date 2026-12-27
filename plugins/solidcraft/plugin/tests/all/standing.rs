//! Which face a device stands on: the cases a real panel brings, and the ones that must not be guessed.

use ecad_solidcraft_plugin::block::Block;
use ecad_solidcraft_plugin::facing::Side;
use ecad_solidcraft_plugin::sheet::{Sheet, Sheets};
use ecad_solidcraft_plugin::standing::{faces_of, is_well_off, side_of};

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
        ("behind the door", device(-200.0, -150.0), Side::Door),
        ("through the door", device(-240.0, -150.0), Side::Door),
        ("on the door's outside", device(-230.0, -202.0), Side::Door),
        ("a little short of the door", device(-187.0, -140.0), Side::Door),
    ];
    for (what, b, face) in cases {
        assert_eq!(faces_of(&b, &plate, &door), &[face][..], "{what}");
    }
    assert_eq!(faces_of(&device(-198.0, 0.0), &plate, &door), &[Side::Plate, Side::Door][..], "from plate to door");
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
fn a_part_that_reaches_both_faces_is_where_it_was_and_one_that_touches_a_wall_is_on_that() {
    let (plate, door) = panel();
    let sheets = in_enclosure(plate, door);
    let through = device(-198.0, 0.0);
    assert_eq!([Side::Door, Side::Plate, Side::Left].map(|now| side_of(&through, now, &sheets)), [Side::Door, Side::Plate, Side::Plate].map(Some));
    let on_top = |clear: f64| Block { name: "-H1".into(), min: [280.0, -100.0, 650.0 + clear], max: [320.0, -60.0, 720.0] };
    assert_eq!(side_of(&on_top(1.0), Side::Plate, &sheets), Some(Side::Top));
    assert_eq!(side_of(&on_top(10.0), Side::Plate, &sheets), None, "it does not touch the wall");
    // What is a little clear of the wall it is said to be on is not worth a word.
    let off = |b: &Block, side: Side| is_well_off(b, side, &sheets);
    assert_eq!([off(&on_top(10.0), Side::Top), off(&on_top(40.0), Side::Top), off(&on_top(10.0), Side::Plate)], [false, true, true]);
    assert_eq!([Side::Plate, Side::Door, Side::Right].map(|s| off(&through, s)), [false, false, true]);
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
