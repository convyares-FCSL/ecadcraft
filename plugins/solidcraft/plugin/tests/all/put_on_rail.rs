//! `put-on-rail` against the stand-in SolidCraft: where a device goes, what is remembered for its part number, and what is refused.
//!
//! A device here is 40 wide, 80 high and 60 deep, and has besides the faces of its box a notch: a face 25 above its foot that looks down
//! and one 59 above it that looks up, so the middle of the notch is 2 above that of the device.

use ecad_solidcraft_plugin::{Error, execute};
use serde_json::{Value, json};

use crate::entries::{Corners, Stand};
use crate::rails::{DOOR, PLATE, across, cabinet, on_door};

const FRONT: u64 = 2;
/// The back of a device's box, which looks at the plate.
const BACK: u64 = 3;
const LEFT: u64 = 0;
const NOTCH: [u64; 2] = [6, 7];

/// `-K1`, part number LC1D09, 2 mm clear of the upper of two rails and 1 mm high.
fn two_rails() -> Stand {
    let mut h = cabinet(&[(PLATE, "one", across(20.0, 300.0, 440.0)), (PLATE, "two", across(20.0, 100.0, 440.0))]);
    h.stand_at("-K1", 100.0, 301.0, -9.5);
    number(&mut h, "-K1", "LC1D09");
    notched(&mut h, "-K1");
    h
}

fn number(h: &mut Stand, name: &str, number: &str) {
    let at = h.at(name);
    h.components[at].manufacturer_part_no = json!(number);
}

fn notched(h: &mut Stand, name: &str) {
    let body = h.components[h.at(name)].bodies[0].clone();
    h.faces.push((body.clone(), [20.0, 55.0, 25.0], [0.0, 0.0, 1.0]));
    h.faces.push((body, [20.0, 55.0, 59.0], [0.0, 0.0, -1.0]));
}

/// A second one of the same model, assigned to nothing, with its middle at `x`, `z` and its back at `y`.
fn second(h: &mut Stand, name: &str, x: f64, z: f64, y: f64) {
    h.add(0, name);
    let at = h.at(name);
    let body = format!("{name} body");
    h.components[at].bodies.push(body.clone());
    h.bodies.insert(body, ([0.0; 3], [40.0, 60.0, 80.0]));
    h.stand_at(name, x, z, y);
    number(h, name, "LC1D09");
    notched(h, name);
}

fn face(h: &Stand, of: &str, index: u64) -> Value {
    json!({"type": "face", "body": h.components[h.at(of)].bodies[0], "index": index, "point": [0.0, 0.0, 0.0]})
}

fn rail(name: &str) -> Value {
    json!([{"type": "face", "body": name, "index": 1, "point": [0.0, 0.0, 0.0]}])
}

fn put(h: &mut Stand, params: Value) -> Result<Value, Error> {
    execute(h, "put-on-rail", &params.to_string()).map(|r| serde_json::from_str(&r).unwrap())
}

/// [`put`] and [`refused`] with what is picked worked out first, from the same design.
macro_rules! put {
    ($h:ident, $params:expr) => {{
        let params = $params;
        put(&mut $h, params)
    }};
}

macro_rules! refused {
    ($h:ident, $params:expr) => {{
        let params = $params;
        refused(&mut $h, params)
    }};
}

fn words(r: &Value) -> &str {
    r["message"].as_str().unwrap()
}

fn refused(h: &mut Stand, params: Value) -> String {
    let before = (h.bodies.clone(), h.joints.clone(), h.seats.clone());
    let e = put(h, params).unwrap_err().to_string();
    assert_eq!((h.bodies.clone(), h.joints.clone(), h.seats.clone()), before, "{e}");
    e
}

/// The middle of the device along x and z, and its back.
fn place(h: &Stand, name: &str) -> [f64; 3] {
    let (lo, hi) = h.corners(name);
    [(lo[0] + hi[0]) / 2.0, hi[1], (lo[2] + hi[2]) / 2.0].map(|v| (v * 1e6).round() / 1e6)
}

fn made(h: &Stand) -> &Value {
    &h.calls.iter().rfind(|(c, _)| c == "joint.create").unwrap().1
}

#[test]
fn a_device_is_seated_by_its_back_where_it_is_along_the_rail_and_slides_between_its_ends() {
    let mut h = two_rails();
    let r = put!(h, json!({"seat": [face(&h, "-K1", BACK)], "rail": rail("one")})).unwrap();
    assert_eq!(place(&h, "-K1"), [100.0, -7.5, 300.0]);
    assert!(words(&r).starts_with("-K1 on Rail 1: 2 back, 1 down."), "{r}");
    let j = made(&h);
    assert_eq!(
        (&j["type"], &j["name"], &j["values"], &j["limits"]),
        (&json!("slider"), &json!("-K1 on Rail 1"), &json!([80.0]), &json!([[20.0, 420.0]]))
    );
    assert_eq!(h.status(), "-K1 on Rail 1");
}

/// A device seated by its notch is as high as its notch says, and the offsets go up and to the front.
#[test]
fn the_notch_sets_the_height_and_the_offsets_go_up_and_to_the_front() {
    let mut h = two_rails();
    let notch = NOTCH.map(|n| face(&h, "-K1", n));
    let seat = json!([face(&h, "-K1", BACK)]);
    put!(h, json!({"seat": seat, "notch": notch, "rail": rail("one")})).unwrap();
    assert_eq!(place(&h, "-K1"), [100.0, -7.5, 298.0]);
    put!(h, json!({"seat": seat, "notch": notch, "rail": rail("one"), "height": 1.5, "depth": 3.0})).unwrap();
    assert_eq!(place(&h, "-K1"), [100.0, -10.5, 299.5]);
    assert_eq!(h.joints.len(), 1, "the joint of the first run is replaced");
}

/// The rails are held once, and the person is told how to free them.
#[test]
fn the_plates_rails_are_grounded_the_first_time_and_it_is_said_once() {
    let mut h = two_rails();
    second(&mut h, "K", 200.0, 300.0, -7.5);
    let first = put!(h, json!({"seat": [face(&h, "-K1", BACK)]})).unwrap();
    let folder = h.components[h.at(PLATE)].placements[0].0;
    assert!(words(&first).contains("grounded now") && words(&first).contains("Unground") && h.grounded.contains(&folder), "{first}");
    let next = put!(h, json!({"seat": [face(&h, "K", BACK)]})).unwrap();
    assert!(!words(&next).contains("ground"), "{next}");
    assert_eq!(h.calls.iter().filter(|(c, _)| c == "occurrence.ground").count(), 1);
}

/// For the second of a type any face of it does, wherever that one stands, and whether it is assigned or not.
#[test]
fn what_was_picked_is_remembered_for_the_part_number_and_in_other_cabinets() {
    let mut h = two_rails();
    let notch = NOTCH.map(|n| face(&h, "-K1", n));
    let r = put!(h, json!({"seat": [face(&h, "-K1", BACK)], "notch": notch, "depth": 3.0})).unwrap();
    assert!(words(&r).contains("Remembered for LC1D09"), "{r}");
    let mut other = two_rails();
    other.seats = h.seats.clone();
    second(&mut other, "K", 700.0, 500.0, -200.0);
    for index in [FRONT, LEFT] {
        let r = put!(other, json!({"seat": [face(&other, "K", index)], "rail": rail("two"), "height": 0.0, "depth": 0.0})).unwrap();
        // It stood beside the cabinet, so it goes to the nearest place on the rail.
        assert_eq!(place(&other, "K"), [440.0, -10.5, 98.0]);
        assert!(words(&r).contains("as remembered for LC1D09 (depth offset 3)"), "{r}");
    }
    // An offset given takes the place of the one remembered, and a seat picked starts over.
    put!(other, json!({"seat": [face(&other, "K", FRONT)], "depth": 1.0})).unwrap();
    put!(other, json!({"seat": [face(&other, "K", FRONT)]})).unwrap();
    assert_eq!(place(&other, "K"), [440.0, -8.5, 98.0]);
    put!(other, json!({"seat": [face(&other, "K", BACK)]})).unwrap();
    put!(other, json!({"seat": [face(&other, "K", FRONT)]})).unwrap();
    assert_eq!(place(&other, "K"), [440.0, -7.5, 100.0]);
}

#[test]
fn faces_that_are_not_as_remembered_are_asked_for_again() {
    let mut h = two_rails();
    put!(h, json!({"seat": [face(&h, "-K1", BACK)], "notch": NOTCH.map(|n| face(&h, "-K1", n))})).unwrap();
    // Another model with the same part number: its notch is 5 higher.
    let body = h.components[h.at("-K1")].bodies[0].clone();
    h.faces.iter_mut().filter(|(b, ..)| *b == body).for_each(|(_, at, _)| at[2] += 5.0);
    let why = refused!(h, json!({"seat": [face(&h, "-K1", FRONT)]}));
    assert!(why.contains("the faces remembered for LC1D09 are not on -K1") && why.contains("Pick its Seat again"), "{why}");
    put!(h, json!({"seat": [face(&h, "-K1", BACK)], "notch": NOTCH.map(|n| face(&h, "-K1", n))})).unwrap();
    put!(h, json!({"seat": [face(&h, "-K1", FRONT)]})).unwrap();
}

/// A device without a part number is seated and nothing is kept.
#[test]
fn a_device_with_no_part_number_works_and_is_not_remembered() {
    let mut h = two_rails();
    number(&mut h, "-K1", "");
    let r = put!(h, json!({"seat": [face(&h, "-K1", BACK)]})).unwrap();
    assert!(words(&r).contains("no part number") && h.seats.is_none(), "{r}");
    assert!(refused!(h, json!({"seat": [face(&h, "-K1", FRONT)]})).contains("does not look at the rail"));
}

/// The rows clicked stand for what is not picked, and a rail that was selected when the form opened is the rail.
#[test]
fn with_nothing_picked_it_is_the_device_and_the_rail_clicked_in_the_list() {
    let mut h = two_rails();
    let go = |h: &mut Stand, name: &str| execute(h, "goto", &json!({"device": name}).to_string()).unwrap();
    assert!(refused!(h, json!({})).contains("click the device in the list first"));
    go(&mut h, "-K1");
    assert!(refused!(h, json!({})).contains("was not put on a rail before"));
    put!(h, json!({"seat": [face(&h, "-K1", BACK)]})).unwrap();
    // The person took it off the rail and put it beside the cabinet.
    h.joints.clear();
    h.shift("-K1", [600.0, 0.0, 0.0]);
    go(&mut h, "-K1");
    assert!(refused!(h, json!({})).contains("-K1 stands at no rail: pick any face of the rail"));
    put!(h, json!({"seat": rail("two")})).unwrap();
    assert_eq!(place(&h, "-K1"), [440.0, -7.5, 100.0]);
    h.joints.clear();
    h.shift("-K1", [600.0, 0.0, 0.0]);
    go(&mut h, "Rail 1");
    let r = put!(h, json!({"seat": [face(&h, "-K1", FRONT)]})).unwrap();
    assert_eq!((&r["rail"], place(&h, "-K1")), (&json!("Rail 1"), [440.0, -7.5, 300.0]));
}

#[test]
fn a_wrong_face_is_refused_by_how_far_the_device_would_move() {
    let mut h = two_rails();
    // A face 12 before its back, and a notch 15 too high.
    let body = h.components[h.at("-K1")].bodies[0].clone();
    h.faces.push((body.clone(), [20.0, 46.0, 40.0], [0.0, 1.0, 0.0]));
    h.faces.push((body, [20.0, 55.0, 95.0], [0.0, 0.0, -1.0]));
    let deep = refused!(h, json!({"seat": [face(&h, "-K1", 8)]}));
    assert!(deep.contains("-K1 would move 16 mm in depth to sit on Rail 1. A wrong face, most likely: Seat"), "{deep}");
    let high = refused!(h, json!({"seat": [face(&h, "-K1", BACK)], "notch": [face(&h, "-K1", 6), face(&h, "-K1", 9)]}));
    assert!(high.contains("in height") && high.contains("most likely: Notch"), "{high}");
    // Said with an offset it is meant so.
    put!(h, json!({"seat": [face(&h, "-K1", BACK)], "height": 14.0})).unwrap();
    // To the other rail is no wrong face, while a wrong face is one there too.
    assert!(refused!(h, json!({"seat": [face(&h, "-K1", 8)], "rail": rail("two")})).contains("in depth"));
    h.stand_at("-K1", 100.0, 300.0, -9.5);
    put!(h, json!({"seat": [face(&h, "-K1", BACK)], "rail": rail("two")})).unwrap();
    assert_eq!(place(&h, "-K1"), [100.0, -7.5, 100.0]);
}

#[test]
fn picks_that_do_not_fit_are_refused_and_say_what_to_pick() {
    let mut h = two_rails();
    let k1 = |n: u64, h: &Stand| face(h, "-K1", n);
    let cases = [
        (json!({"seat": [k1(LEFT, &h)]}), "does not look at the rail"),
        (json!({"seat": [k1(FRONT, &h)]}), "choose it from the list"),
        (json!({"seat": [face(&h, "Mounting plate", 2)]}), "is of the mounting plate, not of a device"),
        (json!({"seat": [k1(BACK, &h)], "rail": [k1(LEFT, &h)]}), "is no rail"),
        (json!({"seat": [k1(BACK, &h)], "notch": [k1(6, &h)]}), "or none"),
        (json!({"seat": [k1(BACK, &h)], "notch": [k1(6, &h), k1(LEFT, &h)]}), "or none"),
        (json!({"seat": [k1(BACK, &h)], "notch": [k1(6, &h), face(&h, "-K2", 5)]}), "or none"),
    ];
    for (params, why) in cases {
        let said = refused!(h, params);
        assert!(said.contains(why), "{said}");
    }
    let long: Corners = ([700.0, -60.0, 0.0], [1200.0, 0.0, 80.0]);
    h.insert_at_top("strip", long);
    assert!(refused!(h, json!({"seat": [face(&h, "strip", BACK)], "rail": rail("one")})).contains("500 mm wide and Rail 1 is 440 mm long"));
    let mut none = cabinet(&[]);
    assert!(refused!(none, json!({"seat": [face(&none, "-K1", BACK)]})).contains("no rail is assigned"));
}

#[test]
fn a_joint_of_the_persons_is_left_and_named() {
    let mut h = two_rails();
    let of = |h: &Stand, name: &str| h.components[h.at(name)].placements[0].0;
    let (device, plate) = (of(&h, "-K1"), of(&h, "Mounting plate"));
    h.joints.insert(7, json!({"id": 7, "name": "Rigid1", "type": "rigid", "a": plate, "b": device, "suppressed": false}));
    let why = refused!(h, json!({"seat": [face(&h, "-K1", BACK)]}));
    assert!(why.contains("the joint `Rigid1`, which was not made with Put on rail"), "{why}");
    h.joints.clear();
    h.grounded.insert(device);
    assert!(refused!(h, json!({"seat": [face(&h, "-K1", BACK)]})).contains("-K1 is grounded"));
}

/// SolidCraft makes a joint that holds nothing and only reports it.
#[test]
fn a_conflict_that_solidcraft_reports_fails_the_run() {
    let mut h = two_rails();
    h.conflict = Some(json!({"message": "both its parts are grounded"}));
    let why = refused!(h, json!({"seat": [face(&h, "-K1", BACK)]}));
    assert!(why.contains("both its parts are grounded") && why.contains("Nothing was changed"), "{why}");
}

#[test]
fn a_neighbour_it_overlaps_is_named_and_not_moved() {
    let mut h = two_rails();
    second(&mut h, "K", 135.0, 300.0, -7.5);
    let r = put!(h, json!({"seat": [face(&h, "-K1", BACK)]})).unwrap();
    assert!(words(&r).contains("It overlaps K by 5 mm: slide one of them"), "{r}");
    assert_eq!(place(&h, "K"), [135.0, -7.5, 300.0]);
    h.shift("K", [5.0, 0.0, 0.0]);
    assert!(!words(&put!(h, json!({"seat": [face(&h, "-K1", BACK)]})).unwrap()).contains("overlaps"), "side by side is no overlap");
}

/// On an upright rail height is to the right, and it slides up and down.
#[test]
fn a_device_goes_on_an_upright_rail() {
    let mut h = cabinet(&[(PLATE, "up", ([82.5, -7.5, 50.0], [117.5, 0.0, 600.0]))]);
    h.stand_at("-K1", 101.0, 300.0, -9.5);
    let r = put!(h, json!({"seat": [face(&h, "-K1", BACK)], "height": 4.0, "depth": 2.0})).unwrap();
    assert_eq!(place(&h, "-K1"), [104.0, -9.5, 300.0]);
    assert!(words(&r).starts_with("-K1 on Rail 1: 3 to the right."), "{r}");
    assert_eq!(made(&h)["limits"], json!([[40.0, 510.0]]));
}

/// The door swings, so its rails are left free. What stands on one looks into the cabinet.
#[test]
fn a_device_goes_on_a_rail_of_the_door_which_stays_free() {
    let corners = on_door(&cabinet(&[]), 60.0, 600.0);
    let mut h = cabinet(&[(DOOR, "door rail", corners)]);
    h.stand_at("-K1", 150.0, 601.0, corners.1[1] + 62.0);
    let r = put!(h, json!({"seat": [face(&h, "-K1", FRONT)], "depth": 1.0})).unwrap();
    assert_eq!((place(&h, "-K1"), h.grounded.len()), ([150.0, corners.1[1] + 61.0, 600.0], 0));
    assert!(words(&r).starts_with("-K1 on Rail 1: 1 towards the door, 1 down.") && !words(&r).contains("ground"), "{r}");
    // ECADCraft has it on the plate, and that is not changed by itself.
    assert!(words(&r).contains("It is located inside and the rail on the door: press Location"), "{r}");
}

#[test]
fn a_rail_on_a_wall_takes_no_device() {
    let mut h = cabinet(&[(PLATE, "one", across(20.0, 300.0, 440.0))]);
    let at = h.at(PLATE);
    h.components[at].properties["ecad.location"] = json!("left");
    let seat = json!([face(&h, "-K1", BACK)]);
    let rail = json!([{"type": "body", "name": "one"}]);
    assert!(refused!(h, json!({"seat": seat, "rail": rail})).contains("Rail 1 is on the left side"));
}

/// The settings of a plugin hold 64 KiB for all it keeps.
#[test]
fn the_part_numbers_used_last_are_kept_within_what_the_settings_hold() {
    let mut h = two_rails();
    for n in 0..200 {
        number(&mut h, "-K1", &format!("part {n}"));
        put!(h, json!({"seat": [face(&h, "-K1", BACK)], "notch": NOTCH.map(|n| face(&h, "-K1", n))})).unwrap();
    }
    let kept = h.seats.as_ref().unwrap();
    assert!(
        kept.to_string().len() <= 32_000 && kept.as_array().unwrap().len() > 50 && kept[0][0] == "part 199",
        "{}",
        kept.as_array().unwrap().len()
    );
}
