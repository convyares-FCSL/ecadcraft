//! `put-on-rail` against the stand-in SolidCraft: where a device goes, what is remembered for its part number, and what is refused.
//!
//! A device here is 40 wide, 80 high and 60 deep, and has besides the faces of its box a slot for the rail: a face 25 above its foot that looks up
//! and one 59 above it that looks down, so the middle of the slot is 2 above that of the device.

use ecad_solidcraft_plugin::{Error, execute, fields};
use serde_json::{Value, json};

use crate::entries::{Corners, Stand};
use crate::rails::{DOOR, PLATE, across, cabinet, on_door};

const FRONT: u64 = 2;
/// The back of a device's box, which looks at the plate.
const BACK: u64 = 3;
const LEFT: u64 = 0;
const BOTTOM: u64 = 6;
const TOP: u64 = 7;

/// `-K1`, part number LC1D09, 2 mm clear of the upper of two rails and 1 mm high.
pub(crate) fn two_rails() -> Stand {
    let mut h = cabinet(&[(PLATE, "one", across(20.0, 300.0, 440.0)), (PLATE, "two", across(20.0, 100.0, 440.0))]);
    h.stand_at("-K1", 100.0, 301.0, -9.5);
    number(&mut h, "-K1", "LC1D09");
    slotted(&mut h, "-K1");
    h
}

fn number(h: &mut Stand, name: &str, number: &str) {
    let at = h.at(name);
    h.components[at].manufacturer_part_no = json!(number);
}

fn slotted(h: &mut Stand, name: &str) {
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
    slotted(h, name);
}

pub(crate) fn face(h: &Stand, of: &str, index: u64) -> Value {
    json!({"type": "face", "body": h.components[h.at(of)].bodies[0], "index": index, "point": [0.0, 0.0, 0.0]})
}

/// A rail, not said where on it.
fn rail(name: &str) -> Value {
    json!([{"type": "face", "body": name, "index": 1}])
}

/// The front of a rail, clicked at `x`, `z`.
pub(crate) fn rail_at(name: &str, x: f64, z: f64) -> Value {
    json!([{"type": "face", "body": name, "index": 2, "point": [x, -7.5, z]}])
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
}

/// The rails go from 20 to 460, and the device is 40 wide.
#[test]
fn the_middle_of_the_device_goes_to_where_the_rail_was_clicked() {
    let mut h = two_rails();
    let seat = json!([face(&h, "-K1", BACK)]);
    let r = put!(h, json!({"seat": seat, "rail": rail_at("one", 250.0, 310.0)})).unwrap();
    assert_eq!((place(&h, "-K1"), &made(&h)["values"]), ([250.0, -7.5, 300.0], &json!([230.0])));
    assert!(words(&r).starts_with("-K1 on Rail 1: 150 to the right, 2 back, 1 down."), "{r}");
    // It is on that rail now, and goes to the other end, whole, and with none picked stays where it is.
    put!(h, json!({"seat": seat, "rail": rail_at("one", 455.0, 300.0)})).unwrap();
    assert_eq!(place(&h, "-K1"), [440.0, -7.5, 300.0]);
    put!(h, json!({"seat": seat, "rail": rail_at("two", 21.0, 100.0)})).unwrap();
    assert_eq!(place(&h, "-K1"), [40.0, -7.5, 100.0]);
    put!(h, json!({"seat": seat, "height": 1.0})).unwrap();
    assert_eq!(place(&h, "-K1"), [40.0, -7.5, 101.0]);
    // SolidCraft put the rail that was selected into the first field.
    execute(&mut h, "goto", &json!({"device": "-K1"}).to_string()).unwrap();
    put!(h, json!({"seat": rail_at("one", 180.0, 300.0)})).unwrap();
    assert_eq!(place(&h, "-K1")[0], 180.0);
    // Keep open: the click stays, so it goes to the same place again.
    put!(h, json!({"seat": seat, "rail": rail_at("one", 300.0, 300.0), "keep_open": true})).unwrap();
    let again = h.filled.clone();
    assert_eq!(again["rail"], rail_at("one", 300.0, 300.0));
    h.shift("-K1", [-50.0, 0.0, 0.0]);
    put!(h, again).unwrap();
    assert_eq!(place(&h, "-K1")[0], 300.0);
}

/// Where it was clicked it may overlap another, which is named: nothing is moved out of the way.
#[test]
fn clicked_on_a_neighbour_it_goes_there_and_names_it() {
    let mut h = two_rails();
    second(&mut h, "K", 300.0, 300.0, -7.5);
    let r = put!(h, json!({"seat": [face(&h, "-K1", BACK)], "rail": rail_at("one", 290.0, 300.0)})).unwrap();
    assert_eq!((place(&h, "-K1")[0], place(&h, "K")[0]), (290.0, 300.0));
    assert!(words(&r).contains("It overlaps K by 30 mm"), "{r}");
}

/// The rail is 35 high, from 282.5 to 317.5. One of the two faces is enough, and with both the slot's middle is level with the rail.
#[test]
fn the_top_or_the_bottom_rests_on_its_edge_and_the_offsets_go_up_and_to_the_front() {
    let mut h = two_rails();
    let (seat, top, bottom) = (json!([face(&h, "-K1", BACK)]), json!([face(&h, "-K1", TOP)]), json!([face(&h, "-K1", BOTTOM)]));
    put!(h, json!({"seat": seat, "top": top, "rail": rail("one")})).unwrap();
    assert_eq!(place(&h, "-K1"), [100.0, -7.5, 317.5 - 59.0 + 40.0]);
    put!(h, json!({"seat": seat, "bottom": bottom, "rail": rail("one")})).unwrap();
    assert_eq!(place(&h, "-K1"), [100.0, -7.5, 282.5 - 25.0 + 40.0]);
    put!(h, json!({"seat": seat, "top": top, "bottom": bottom, "rail": rail("one")})).unwrap();
    assert_eq!(place(&h, "-K1"), [100.0, -7.5, 298.0]);
    put!(h, json!({"seat": seat, "top": top, "bottom": bottom, "rail": rail("one"), "height": 1.5, "depth": 3.0})).unwrap();
    assert_eq!(place(&h, "-K1"), [100.0, -10.5, 299.5]);
    assert_eq!(h.joints.len(), 1, "the joint of the first run is replaced");
}

/// Of a real slot often one side slopes: it is refused, and the other alone does.
#[test]
fn a_face_that_slopes_or_looks_the_wrong_way_is_refused_and_the_other_is_named() {
    let mut h = two_rails();
    let body = h.components[h.at("-K1")].bodies[0].clone();
    h.faces.push((body, [20.0, 55.0, 59.0], [0.0, 0.6, -0.8]));
    let seat = json!([face(&h, "-K1", BACK)]);
    for (field, index, way, other) in
        [("top", 8, "looks down", "pick Bottom"), ("top", BOTTOM, "looks down", "pick Bottom"), ("bottom", TOP, "looks up", "pick Top")]
    {
        let mut params = json!({"seat": seat});
        params[field] = json!([face(&h, "-K1", index)]);
        let why = refused(&mut h, params);
        assert!(why.starts_with(field) && why.contains(way) && why.contains(other), "{why}");
    }
    // Remembered with a top, and a bottom picked for the next one: the bottom alone counts.
    put!(h, json!({"seat": seat, "top": [face(&h, "-K1", TOP)]})).unwrap();
    put!(h, json!({"bottom": [face(&h, "-K1", BOTTOM)], "seat": [face(&h, "-K1", FRONT)]})).unwrap();
    assert_eq!(place(&h, "-K1"), [100.0, -7.5, 297.5]);
}

/// The form of a device that is on a rail opens with its present offsets, so what is not touched stays, and an offset of 0 is none.
#[test]
fn the_form_shows_the_offsets_the_device_has() {
    let mut h = two_rails();
    second(&mut h, "K", 300.0, 301.0, -9.5);
    let shown = |h: &mut Stand, values: Value| -> Value { serde_json::from_str(&fields(h, "put-on-rail", &values.to_string()).unwrap()).unwrap() };
    let of = |height: f64, depth: f64| json!({"height": {"default": height}, "depth": {"default": depth}});
    let (k1, k) = (json!([face(&h, "-K1", FRONT)]), json!([face(&h, "K", FRONT)]));
    assert_eq!(shown(&mut h, json!({"seat": k1})), json!({}), "it is on no rail");
    put!(h, json!({"seat": [face(&h, "-K1", BACK)], "height": 1.5, "depth": -2.0})).unwrap();
    assert_eq!(shown(&mut h, json!({"seat": k1})), of(1.5, -2.0));
    assert_eq!(shown(&mut h, json!({"seat": k})), json!({}), "another of the same type");
    // With no device picked it is the one clicked in the list, also when the rail was selected.
    assert_eq!(shown(&mut h, json!({})), json!({}));
    execute(&mut h, "goto", &json!({"device": "-K1"}).to_string()).unwrap();
    assert_eq!(shown(&mut h, json!({})), of(1.5, -2.0));
    assert_eq!(shown(&mut h, json!({"seat": rail("one")})), of(1.5, -2.0));
    put!(h, json!({"seat": k1, "height": 0.0, "depth": 0.0})).unwrap();
    assert_eq!(place(&h, "-K1"), [100.0, -7.5, 300.0]);
    assert_eq!(shown(&mut h, json!({"seat": k1})), of(0.0, 0.0));
}

/// SolidCraft reads the large imported models again when a preview changes the design, so a preview makes one move that is not captured and nothing
/// else: no joint, none taken off, no rail grounded, no tag moved.
#[test]
fn a_preview_moves_the_device_and_changes_nothing_of_the_design() {
    let mut h = two_rails();
    execute(&mut h, "show-or-hide", &json!({"tags": true}).to_string()).unwrap();
    execute(&mut h, "goto", &json!({"device": "-K1"}).to_string()).unwrap();
    let kept = |h: &Stand| {
        let design = (h.joints.clone(), h.grounded.clone(), h.notes.clone(), h.stored.clone());
        (design, h.seats.clone(), h.kept.clone(), h.said.len(), h.shown.len(), h.opened.len())
    };
    for is_on_a_rail in [false, true] {
        let (before, from) = (kept(&h), h.calls.len());
        h.is_preview = true;
        put!(h, json!({"seat": [face(&h, "-K1", BACK)], "height": 2.0, "keep_open": true})).unwrap();
        assert_eq!((place(&h, "-K1"), kept(&h)), ([100.0, -7.5, 302.0], before), "{is_on_a_rail}");
        let reads =
            ["plugin.preview", "storage.get", "component.list", "component.metadata", "assembly.bom", "inspect.measure", "model.faces", "joint.list"];
        let others: Vec<&str> = h.calls[from..].iter().map(|(c, _)| c.as_str()).filter(|c| !reads.contains(c)).collect();
        assert_eq!(others, ["occurrence.move"], "{is_on_a_rail}");
        h.is_preview = false;
        put!(h, json!({"seat": [face(&h, "-K1", BACK)], "height": 0.0})).unwrap();
        assert_eq!(h.joints.len(), 1);
    }
}

/// A joint of the person's is refused in the preview too, before OK.
#[test]
fn a_preview_refuses_what_the_run_refuses() {
    let mut h = two_rails();
    put!(h, json!({"seat": [face(&h, "-K1", BACK)]})).unwrap();
    for j in h.joints.values_mut() {
        j["name"] = json!("Mine");
    }
    h.is_preview = true;
    let from = place(&h, "-K1");
    let why = put!(h, json!({"seat": [face(&h, "-K1", BACK)], "height": 2.0})).unwrap_err();
    assert!(matches!(&why, Error::Unsupported(w) if w.contains("Mine")), "{why:?}");
    assert_eq!(place(&h, "-K1"), from);
}

/// Where the one tag in 3D is.
fn tag(h: &Stand) -> [f64; 3] {
    let k1 = h.notes.values().find(|n| n["text"] == "-K1").unwrap();
    [0, 1, 2].map(|k| k1["anchor"][k].as_f64().unwrap())
}

/// OK and Apply: each run takes the tag along, and with Keep open the form opens with the same values, its picks where the device is now.
#[test]
fn with_keep_open_the_form_opens_again_and_the_tag_goes_along_each_time() {
    let mut h = two_rails();
    execute(&mut h, "show-or-hide", &json!({"tags": true}).to_string()).unwrap();
    let mut seat = face(&h, "-K1", BACK);
    seat["point"] = json!([100.0, -9.5, 301.0]);
    put!(h, json!({"seat": [seat], "rail": rail("one"), "depth": 1.0, "keep_open": true})).unwrap();
    assert_eq!((h.opened.last().unwrap().as_str(), tag(&h)), ("put-on-rail", [100.0, -68.5, 300.0]));
    let mut again = h.filled.clone();
    assert_eq!((&again["height"], &again["depth"], &again["keep_open"], &again["rail"]), (&json!(0.0), &json!(1.0), &json!(true), &rail("one")));
    assert_eq!(again["seat"][0]["point"], json!([100.0, -8.5, 300.0]));
    again["height"] = json!(3.0);
    put!(h, again).unwrap();
    assert_eq!((h.joints.len(), h.opened.len(), tag(&h)), (1, 2, [100.0, -68.5, 303.0]));
    put!(h, json!({"seat": [face(&h, "-K1", BACK)]})).unwrap();
    assert_eq!(h.opened.len(), 2, "not without the tick");
}

/// What SolidCraft takes seconds for is to measure the makers' models, so a preview measures the device, the rails and what these are on, once.
#[test]
fn a_preview_measures_only_what_it_needs_and_shows_the_same_as_the_run() {
    let mut h = two_rails();
    execute(&mut h, "show-or-hide", &json!({"tags": true}).to_string()).unwrap();
    execute(&mut h, "goto", &json!({"device": "-K1"}).to_string()).unwrap();
    put!(h, json!({"seat": [face(&h, "-K1", BACK)]})).unwrap();
    second(&mut h, "K", 300.0, 301.0, -9.5);
    h.insert_at_top("big model", ([900.0; 3], [990.0; 3]));
    let body = |h: &Stand, name: &str| h.components[h.at(name)].bodies[0].clone();
    let cabinet = [body(&h, "Mounting plate"), "one".into(), "two".into()];
    // By its face, by the row clicked, and one that is assigned to nothing.
    let k1 = |h: &Stand| json!([face(h, "-K1", FRONT)]);
    let cases = [
        ("-K1", json!({"seat": k1(&h), "rail": rail_at("one", 250.0, 300.0), "height": 2.0})),
        ("-K1", json!({"rail": rail_at("two", 250.0, 100.0)})),
        ("-K1", json!({"seat": rail_at("two", 150.0, 100.0)})),
        ("K", json!({"seat": [face(&h, "K", BACK)], "depth": 2.0})),
    ];
    for (name, params) in cases {
        let mut shown = h.clone();
        (shown.is_preview, shown.calls) = (true, Vec::new());
        put(&mut shown, params.clone()).unwrap();
        let measured: Vec<&Value> = shown.calls.iter().filter(|(c, a)| c == "inspect.measure" && a["names_only"] != true).map(|(_, a)| a).collect();
        let mut of: Vec<String> = measured[0]["bodies"].as_array().unwrap().iter().map(|b| b.as_str().unwrap().to_string()).collect();
        let mut wanted: Vec<String> = cabinet.iter().cloned().chain([body(&h, name)]).collect();
        of.sort();
        wanted.sort();
        assert_eq!((measured.len(), of), (1, wanted), "{params}");
        let named: Vec<&Value> = shown.calls.iter().filter(|(c, a)| c == "inspect.measure" && a["names_only"] == true).map(|(_, a)| a).collect();
        assert!(named.len() == 1 && named[0]["within"].is_object(), "{named:?}");
        assert!(!shown.calls.iter().any(|(c, _)| c == "component.metadata") || name == "K", "{params}");
        assert!(shown.calls.len() <= 20, "{:?}", shown.calls.iter().map(|(c, _)| c).collect::<Vec<_>>());
        let mut run = h.clone();
        put(&mut run, params.clone()).unwrap();
        assert_eq!(place(&shown, name), place(&run, name), "{params}");
    }
    // A rail of the door is counted from the door, and nothing of the plate is.
    let corners = on_door(&cabinet_of_door(), 60.0, 600.0);
    let mut h = cabinet_of_door();
    h.stand_at("-K1", 150.0, 601.0, corners.1[1] + 62.0);
    h.is_preview = true;
    put!(h, json!({"seat": [face(&h, "-K1", FRONT)]})).unwrap();
    let of = &h.calls.iter().find(|(c, a)| c == "inspect.measure" && a["bodies"].is_array()).unwrap().1["bodies"];
    let has = |name: &str| of.as_array().unwrap().contains(&json!(body(&h, name)));
    assert_eq!((has("Door"), has("Mounting plate"), has("-K1")), (true, false, true), "{of}");
}

/// One rail, on the door.
fn cabinet_of_door() -> Stand {
    let corners = on_door(&cabinet(&[]), 60.0, 600.0);
    cabinet(&[(DOOR, "door rail", corners)])
}

/// SolidCraft can work out no box of some bodies, and then it lists none of those within a box.
#[test]
fn a_preview_works_with_a_body_that_has_no_box() {
    let mut h = two_rails();
    (h.no_boxes, h.is_preview) = (true, true);
    put!(h, json!({"seat": [face(&h, "-K1", BACK)], "rail": rail_at("one", 250.0, 300.0)})).unwrap();
    assert_eq!(place(&h, "-K1"), [250.0, -7.5, 300.0]);
}

/// SolidCraft gives a form with a preview 256 commands. All that is placed in one component is asked with one, and nothing inside a device.
#[test]
fn it_makes_no_more_commands_than_a_form_may_however_many_devices_there_are() {
    let mut h = two_rails();
    execute(&mut h, "show-or-hide", &json!({"tags": true}).to_string()).unwrap();
    let count = |h: &mut Stand| {
        let before = h.calls.len();
        let seat = face(h, "-K1", BACK);
        put(h, json!({"seat": [seat], "height": 1.0})).unwrap();
        // Besides the commands, what it keeps and shows counts too, a dozen at most.
        h.calls.len() - before + 12
    };
    // The first run grounds the rails besides.
    count(&mut h);
    let few = count(&mut h);
    let device = h.components[h.at("-K1")].clone();
    for n in 0..600 {
        h.add(0, &format!("part {n}"));
        h.components.last_mut().unwrap().properties = json!({"ecad.role": "device", "ecad.device": format!("other {n}")});
        h.add(device.id, &format!("screw {n}"));
    }
    assert_eq!(count(&mut h), few);
    // One that counts in no bill of materials is asked by itself.
    h.no_bill.insert(device.id);
    assert_eq!(count(&mut h), few + 1);
    // Assemblies that are no device are looked into, as a device can be in one.
    for n in 0..200 {
        let id = h.add(0, &format!("frame {n}"));
        h.add(id, &format!("bar {n}"));
    }
    assert!(refused!(h, json!({"seat": [face(&h, "-K1", BACK)]})).contains("more than 200 assemblies beside its devices"));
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
    let r =
        put!(h, json!({"seat": [face(&h, "-K1", BACK)], "top": [face(&h, "-K1", TOP)], "bottom": [face(&h, "-K1", BOTTOM)], "depth": 3.0})).unwrap();
    assert!(words(&r).contains("Remembered for LC1D09"), "{r}");
    let mut other = two_rails();
    other.seats = h.seats.clone();
    second(&mut other, "K", 700.0, 500.0, -200.0);
    for index in [FRONT, LEFT] {
        let r = put!(other, json!({"seat": [face(&other, "K", index)], "rail": rail("two")})).unwrap();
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
    put!(h, json!({"seat": [face(&h, "-K1", BACK)], "top": [face(&h, "-K1", TOP)]})).unwrap();
    // Another model with the same part number: its slot is 5 higher.
    let body = h.components[h.at("-K1")].bodies[0].clone();
    h.faces.iter_mut().filter(|(b, ..)| *b == body).for_each(|(_, at, _)| at[2] += 5.0);
    let why = refused!(h, json!({"seat": [face(&h, "-K1", FRONT)]}));
    assert!(why.contains("the faces remembered for LC1D09 are not on -K1") && why.contains("Pick its Seat again"), "{why}");
    put!(h, json!({"seat": [face(&h, "-K1", BACK)], "top": [face(&h, "-K1", TOP)]})).unwrap();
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
    // A face 12 before its back, and one 5 above its foot, 16.5 under the edge.
    let body = h.components[h.at("-K1")].bodies[0].clone();
    h.faces.push((body.clone(), [20.0, 46.0, 40.0], [0.0, 1.0, 0.0]));
    h.faces.push((body, [20.0, 55.0, 5.0], [0.0, 0.0, 1.0]));
    let deep = refused!(h, json!({"seat": [face(&h, "-K1", 8)]}));
    assert!(deep.contains("-K1 would move 16 mm in depth to sit on Rail 1. A wrong face, most likely: Seat"), "{deep}");
    let high = refused!(h, json!({"seat": [face(&h, "-K1", BACK)], "bottom": [face(&h, "-K1", 9)]}));
    assert!(high.starts_with("bottom") && high.contains("in height") && high.contains("Bottom on the bottom edge"), "{high}");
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
        (json!({"seat": [k1(BACK, &h)], "top": [k1(LEFT, &h)]}), "leave Top empty"),
        (json!({"seat": [k1(BACK, &h)], "top": [k1(TOP, &h)], "bottom": [face(&h, "-K2", 5)]}), "leave Bottom empty"),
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
    // Its top edge is its right one, at 117.5.
    let body = h.components[h.at("-K1")].bodies[0].clone();
    h.faces.push((body, [35.0, 55.0, 40.0], [-1.0, 0.0, 0.0]));
    put!(h, json!({"seat": [face(&h, "-K1", BACK)], "top": [face(&h, "-K1", 6)]})).unwrap();
    assert_eq!(place(&h, "-K1"), [102.5, -7.5, 300.0]);
    // Clicked, it goes there upwards, and at its end no further than it is whole on the rail.
    for (z, stands) in [(450.0, 450.0), (55.0, 90.0)] {
        put!(h, json!({"seat": [face(&h, "-K1", BACK)], "rail": rail_at("up", 90.0, z)})).unwrap();
        assert_eq!(place(&h, "-K1"), [100.0, -7.5, stands]);
    }
    assert!(refused!(h, json!({"seat": [face(&h, "-K1", BACK)], "bottom": [face(&h, "-K1", 6)]})).contains("looks to the right"));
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
    assert!(words(&r).contains("It is located on the mounting plate and the rail on the inside of the door: press Location"), "{r}");
}

#[test]
fn a_rail_on_a_wall_takes_no_device() {
    let mut h = cabinet(&[(PLATE, "one", across(20.0, 300.0, 440.0))]);
    let at = h.at(PLATE);
    h.components[at].properties["ecad.location"] = json!("left-inside");
    let seat = json!([face(&h, "-K1", BACK)]);
    let rail = json!([{"type": "body", "name": "one"}]);
    assert!(refused!(h, json!({"seat": seat, "rail": rail})).contains("Rail 1 is on the inside of the left side"));
}

/// The settings of a plugin hold 64 KiB for all it keeps.
#[test]
fn the_part_numbers_used_last_are_kept_within_what_the_settings_hold() {
    let mut h = two_rails();
    for n in 0..200 {
        number(&mut h, "-K1", &format!("part {n}"));
        put!(h, json!({"seat": [face(&h, "-K1", BACK)], "top": [face(&h, "-K1", TOP)], "bottom": [face(&h, "-K1", BOTTOM)]})).unwrap();
    }
    let kept = h.seats.as_ref().unwrap();
    assert!(
        kept.to_string().len() <= 32_000 && kept.as_array().unwrap().len() > 50 && kept[0][0] == "part 199",
        "{}",
        kept.as_array().unwrap().len()
    );
}
