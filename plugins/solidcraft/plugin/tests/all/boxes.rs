//! Make box against the stand-in SolidCraft: the size, the place and the link of the box, and what is said when ECAD gives no size or no
//! place.

use ecad_solidcraft_plugin::Error;
use serde_json::{Value, json};

use crate::built::{assigned, door_offset};
use crate::common::{door_device, example_value, plate_device, sealed, through_device, with_devices};
use crate::entries::{Corners, Stand, press};
use crate::export::{Cabinet, on_walls};

const SIZE: [f64; 3] = [40.0, 80.0, 60.0];

/// The cabinet of `devices`, all assigned but `-K1`, which has no part in 3D.
fn without_first(devices: Vec<Value>) -> Stand {
    let mut h = assigned(&with_devices(devices));
    h.delete_component("-K1");
    h
}

fn make(h: &mut Stand, device: &str) -> Result<Value, Error> {
    press(h, "make-box", device)
}

fn near(a: Corners, b: Corners) {
    let off = (0..3).map(|k| (a.0[k] - b.0[k]).abs().max((a.1[k] - b.1[k]).abs())).fold(0.0, f64::max);
    assert!(off < 1e-6, "{a:?} is not {b:?}");
}

/// The test's own cabinet has every part at its place in ECAD, so the box must stand where that part stood.
#[test]
fn a_box_stands_at_its_place_in_ecad_on_the_plate_and_on_the_rail_turned_as_there() {
    for (turn, on_rail) in [(0, false), (90, false), (0, true)] {
        let mut first = plate_device(1, [100.0, 600.0], Some(SIZE), turn, on_rail);
        first["part"]["manufacturer_part_no"] = json!("LC1D09");
        let mut h = assigned(&with_devices(vec![first]));
        let stood = h.corners("-K1");
        h.delete_component("-K1");
        // The plate moved in 3D takes the place with it.
        h.shift("Mounting plate", [30.0, -5.0, 0.0]);
        let r = make(&mut h, "-K1").unwrap();
        assert_eq!(r["at_ecad_place"], true, "{r}");
        near(
            h.corners("-K1"),
            (std::array::from_fn(|k| stood.0[k] + [30.0, -5.0, 0.0][k]), std::array::from_fn(|k| stood.1[k] + [30.0, -5.0, 0.0][k])),
        );
        let c = &h.components[h.at("-K1")];
        assert_eq!((&c.manufacturer_part_no, &c.properties["ecad.role"]), (&json!("LC1D09"), &json!("device")));
        assert_eq!(h.count(), "1 of 1");
        let mut c = Cabinet::holding(h);
        c.export();
        let k1 = c.file()["devices"][0].clone();
        assert_eq!((&k1["size"], &k1["placement"]["at"], &k1["placement"]["turn"]), (&json!(SIZE), &json!([100.0, 600.0]), &json!(turn)));
        assert_eq!(k1["agreed"], json!({"face": "plate", "at": [100.0, 600.0], "turn": turn}));
    }
}

/// A box wholly behind the door would not be drawn: it goes through the door, as a button does.
#[test]
fn a_box_on_the_door_shows_in_front_of_it() {
    let mut h = without_first(vec![door_device(1, [300.0, 500.0], Some(SIZE))]);
    make(&mut h, "-K1").unwrap();
    let ((lo, hi), door) = (h.corners("-K1"), h.corners("Door"));
    assert!(lo[1] < door.0[1] && hi[1] > door.1[1]);
    let off = door_offset(&example_value());
    assert_eq!([(lo[0] + hi[0]) / 2.0, (lo[2] + hi[2]) / 2.0], [300.0 - off[0], 500.0 - off[1]]);
    let mut c = Cabinet::holding(h);
    c.export();
    let f = c.file();
    assert_eq!((&f["devices"][0]["placement"]["face"], &f["left_out"]), (&json!("door-outside"), &json!([])));
}

/// The test's own cabinet stands as ECAD's depth behind the face says, and the box must stand where the part stood.
#[test]
fn a_box_on_a_wall_goes_through_it_by_what_ecad_has_behind_it() {
    let on = |face: &str| through_device(1, face, [120.0, 100.0], SIZE, 35.0);
    for face in ["door-outside", "door-inside", "left-outside", "right-outside", "top-outside", "bottom-outside", "back-outside"] {
        let mut h = assigned(&with_devices(vec![on(face)]));
        let stood = h.corners("-K1");
        h.delete_component("-K1");
        assert_eq!(make(&mut h, "-K1").unwrap()["at_ecad_place"], true);
        near(h.corners("-K1"), stood);
        let mut c = Cabinet::holding(h);
        c.export();
        let k1 = c.file()["devices"][0].clone();
        assert_eq!((&k1["placement"]["face"], &k1["placement"]["at"], &k1["front"]), (&json!(face), &json!([120.0, 100.0]), &json!(25.0)));
    }
    let mut h = without_first(vec![on("left-outside")]);
    press(&mut h, "unassign", "enclosure").unwrap();
    let r = make(&mut h, "-K1").unwrap();
    assert!(r["message"].as_str().unwrap().contains("the enclosure is not assigned"), "{r}");
}

/// A rail on a wall carries its devices there.
#[test]
fn a_box_on_a_rail_on_a_wall_stands_in_front_of_the_rail() {
    let mut x = on_walls();
    x["devices"].as_array_mut().unwrap().retain(|d| d["tag"] == "-K2");
    x["devices"][0]["tag"] = json!("-K1");
    let mut h = assigned(&sealed(x));
    let stood = h.corners("-K1");
    h.delete_component("-K1");
    make(&mut h, "-K1").unwrap();
    // From the outer side of the wall, which is 2 mm from the inner one.
    near(h.corners("-K1"), ([stood.0[0] + 2.0, stood.0[1], stood.0[2]], [stood.1[0] + 2.0, stood.1[1], stood.1[2]]));
}

#[test]
fn a_box_with_no_place_to_stand_at_stands_beside_everything_and_says_why() {
    let place = |d: &mut Value| d["placement"] = Value::Null;
    let mut nowhere = plate_device(1, [100.0, 300.0], Some(SIZE), 0, false);
    place(&mut nowhere);
    let placed = plate_device(1, [100.0, 300.0], Some(SIZE), 0, false);
    for (device, plate, why) in [(nowhere, true, "no place in ECADCraft"), (placed, false, "mounting plate is not assigned")] {
        let mut h = without_first(vec![device, plate_device(2, [300.0, 300.0], Some(SIZE), 0, false)]);
        if !plate {
            press(&mut h, "unassign", "plate").unwrap();
        }
        let right = h.bodies.values().map(|b| b.1[0]).fold(f64::MIN, f64::max);
        let r = make(&mut h, "-K1").unwrap();
        assert!(r["message"].as_str().unwrap().contains(why), "{r}");
        let (lo, hi) = h.corners("-K1");
        assert!(lo[0] > right);
        near(([0.0; 3], std::array::from_fn(|k| hi[k] - lo[k])), ([0.0; 3], [SIZE[0], SIZE[2], SIZE[1]]));
        assert_eq!(h.stored.as_ref().unwrap()["panel"]["devices"][0]["agreed"], Value::Null);
    }
}

#[test]
fn a_device_with_no_size_gets_no_box_and_one_with_a_part_is_refused() {
    let mut h = without_first(vec![plate_device(1, [100.0, 300.0], None, 0, false), plate_device(2, [300.0, 300.0], Some(SIZE), 0, false)]);
    let before = h.components.len();
    let r = make(&mut h, "-K1").unwrap();
    assert!(r["changed"] == false && r["message"].as_str().unwrap().contains("no size in ECADCraft"), "{r}");
    assert!(matches!(make(&mut h, "-K2"), Err(Error::Invalid { reason, .. }) if reason.contains("has a part, `-K2`")));
    assert!(matches!(make(&mut h, "rails"), Err(Error::Invalid { reason, .. }) if reason.contains("Rails is no device")));
    assert!(matches!(make(&mut h, "door"), Err(Error::Invalid { reason, .. }) if reason.contains("Door is no device")));
    assert_eq!(h.components.len(), before);
}

/// Another import keeps what 3D took from ECAD only while ECAD has taken no drawing since.
#[test]
fn the_place_a_box_took_from_ecad_holds_until_ecad_takes_a_drawing() {
    let text = with_devices(vec![plate_device(1, [100.0, 300.0], Some(SIZE), 0, false)]);
    let mut h = assigned(&text);
    h.delete_component("-K1");
    make(&mut h, "-K1").unwrap();
    let agreed = |h: &Stand| h.stored.as_ref().unwrap()["panel"]["devices"][0]["agreed"].clone();
    let taken = agreed(&h);
    assert!(taken.is_object());
    h.import(&text);
    assert_eq!(agreed(&h), taken);
    let mut newer: Value = serde_json::from_str(&text).unwrap();
    newer["drawing_taken"] = json!("0".repeat(64));
    h.import(&crate::common::sealed(newer));
    assert_eq!(agreed(&h), Value::Null);
}

/// ECADCraft keeps a fitted plate's width and height and no thickness.
#[test]
fn a_fitted_plate_gets_a_box_of_its_size_at_its_place() {
    let x = on_walls();
    let mut h = assigned(&sealed(x.clone()));
    for (i, name) in ["Gland plate 1", "Side mounting plate 1"].into_iter().enumerate() {
        let id = x["fitted_plates"][i]["id"].as_str().unwrap();
        let stood = h.corners(name);
        h.delete_component(name);
        let r = make(&mut h, id).unwrap();
        assert_eq!((&r["at_ecad_place"], &r["changed"]), (&json!(true), &json!(true)), "{r}");
        let words = r["message"].as_str().unwrap();
        assert!(words.contains("2 mm thick"), "{words}");
        // The side mounting plate from the wall's outer side, as nobody says how thick the wall is.
        let wall = [0.0, 2.0][i];
        near(h.corners(name), ([stood.0[0] - wall, stood.0[1], stood.0[2]], [stood.1[0] - wall, stood.1[1], stood.1[2]]));
        let properties = &h.components[h.at(name)].properties;
        assert_eq!((&properties["ecad.role"], &properties["ecad.plate"]), (&json!("fitted-plate"), &json!(id)));
    }
    let mut c = Cabinet::holding(h);
    c.export();
    let f = c.file();
    for i in 0..2 {
        for key in ["id", "use", "face", "at", "size"] {
            assert_eq!(f["fitted_plates"][i][key], x["fitted_plates"][i][key], "{i} {key}");
        }
    }
}

#[test]
fn a_box_for_a_fitted_plate_says_what_has_to_be_cut_and_needs_a_wall_and_a_size() {
    let x = on_walls();
    let gland = x["fitted_plates"][0]["id"].as_str().unwrap();
    let without = || {
        let mut h = assigned(&sealed(x.clone()));
        h.delete_component("Gland plate 1");
        h
    };
    let r = make(&mut without(), gland).unwrap();
    assert!(r["message"].as_str().unwrap().contains("1 cut-out in it"), "{r}");
    let mut h = without();
    press(&mut h, "unassign", "enclosure").unwrap();
    let r = make(&mut h, gland).unwrap();
    assert!(r["at_ecad_place"] == false && r["message"].as_str().unwrap().contains("the enclosure is not assigned"), "{r}");
    // As the plugin before this one kept it.
    let mut h = without();
    h.stored.as_mut().unwrap()["panel"]["fitted_plates"][0].as_object_mut().unwrap().remove("size");
    let before = h.components.len();
    let r = make(&mut h, gland).unwrap();
    assert!(r["changed"] == false && r["message"].as_str().unwrap().contains("press Import/Refresh"), "{r}");
    assert_eq!(h.components.len(), before);
}
