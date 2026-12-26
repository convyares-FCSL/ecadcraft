//! Which face a device stands on: the cases a real panel brings, and the ones that must not be guessed.

use ecad_solidcraft_plugin::exchange::Face;
use ecad_solidcraft_plugin::layout::Block;
use ecad_solidcraft_plugin::standing::{Sheet, faces_of};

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
        ("on the plate", device(-60.0, 0.0), Face::Plate),
        ("a little into the plate", device(-60.0, 3.4), Face::Plate),
        ("on a 15 mm rail", device(-75.0, -15.0), Face::Plate),
        ("on a rail on brackets", device(-100.0, -40.0), Face::Plate),
        ("behind the door", device(-200.0, -150.0), Face::Door),
        ("through the door", device(-240.0, -150.0), Face::Door),
        ("on the door's outside", device(-230.0, -202.0), Face::Door),
        ("a little short of the door", device(-187.0, -140.0), Face::Door),
    ];
    for (what, b, face) in cases {
        assert_eq!(faces_of(&b, &plate, &door), &[face][..], "{what}");
    }
    assert_eq!(faces_of(&device(-198.0, 0.0), &plate, &door), &[Face::Plate, Face::Door][..], "from plate to door");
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

#[test]
fn a_door_that_is_open_or_gone_leaves_only_what_is_at_the_plate() {
    let (plate, _) = panel();
    let open = Sheet::of("door", &[Block { name: "Door".into(), min: [600.0, -800.0, 0.0], max: [602.0, -200.0, 600.0] }]);
    for (door, why) in [(open, "does not lie flat"), (Sheet::of("door", &[]), "no body")] {
        assert!(matches!(&door, Sheet::Unknown(w) if w.contains(why)), "{door:?}");
        assert_eq!(faces_of(&device(-60.0, 0.0), &plate, &door), &[Face::Plate][..]);
        assert!(faces_of(&device(-110.0, -50.0), &plate, &door).is_empty(), "between the two it could be on either");
    }
    assert_eq!(faces_of(&device(-110.0, -50.0), &plate, &Sheet::Absent), &[Face::Plate][..], "a panel with no door");
}
