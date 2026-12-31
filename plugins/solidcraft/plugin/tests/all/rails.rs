//! The rails in the list, against the stand-in SolidCraft: which is Rail 1, what a click shows, and what the buttons for devices say.

use ecad_solidcraft_plugin::list::{Pane, Row};
use ecad_solidcraft_plugin::{Error, execute};
use serde_json::{Value, json};

use crate::built::{RAILS, TRUNKING, assigned, hold};
use crate::common::{door_device, plate_device, with_devices};
use crate::entries::{Corners, Stand, press};
use crate::export::Cabinet;

const SIZE: Option<[f64; 3]> = Some([40.0, 80.0, 60.0]);

/// A cabinet with `-K1` at 100, 300 and `-K2` through the door, and in place of its rail and trunking those in `runs`: each the folder, the
/// name and the corners.
pub(crate) fn cabinet(runs: &[(&str, &str, Corners)]) -> Stand {
    let mut h = assigned(&with_devices(vec![plate_device(1, [100.0, 300.0], SIZE, 0, false), door_device(2, [300.0, 500.0], SIZE)]));
    h.shift("-K2", [0.0, -20.0, 0.0]);
    h.delete_component(RAILS);
    h.delete_component(TRUNKING);
    for (folder, name, corners) in runs {
        if !h.components.iter().any(|c| c.name == *folder) {
            h.add(0, folder);
            hold(&mut h, folder, if *folder == DUCT { "trunking" } else { "rails" });
            if *folder == DOOR {
                let at = h.at(DOOR);
                h.components[at].properties["ecad.location"] = json!("door-inside");
            }
        }
        let at = h.at(folder);
        h.components[at].bodies.push(name.to_string());
        h.bodies.insert(name.to_string(), *corners);
    }
    execute(&mut h, "refresh", "{}").unwrap();
    h
}

/// A rail lying across the plate from `x`, its middle at the height `z`.
pub(crate) fn across(x: f64, z: f64, length: f64) -> Corners {
    ([x, -7.5, z - 17.5], [x + length, 0.0, z + 17.5])
}

/// A rail as [`across`], on the door's inside.
pub(crate) fn on_door(h: &Stand, x: f64, z: f64) -> Corners {
    let back = h.corners("Door").1[1];
    ([x, back, z - 17.5], [x + 200.0, back + 7.5, z + 17.5])
}

/// The components assigned: rails on the plate, rails on the door, and trunking.
pub(crate) const PLATE: &str = "rails of the plate";
pub(crate) const DOOR: &str = "rails of the door";
const DUCT: &str = "trunking 50 x 50";

fn go(h: &mut Stand, row: &str) -> String {
    h.click(Pane::Rails, row).as_str().unwrap().to_string()
}

/// The cells of each rail's row.
fn listed(h: &Stand) -> Vec<[String; 3]> {
    h.lists().rails.iter().map(Row::cells).collect()
}

/// The bodies of the rails in the order of their names.
fn bodies(h: &mut Stand) -> Vec<String> {
    let r: Value = serde_json::from_str(&execute(h, "refresh", "{}").unwrap()).unwrap();
    r["rails"].as_array().unwrap().iter().map(|r| r["bodies"][0].as_str().unwrap().to_string()).collect()
}

/// ECADCraft's rule: the plate's, then the door's; the upper edge from the top, then the left edge.
#[test]
fn rails_are_numbered_from_top_to_bottom_then_left_to_right_and_the_doors_last() {
    let door = on_door(&cabinet(&[]), 60.0, 600.0);
    let mut h = cabinet(&[
        (DOOR, "door", door),
        (PLATE, "low", across(20.0, 100.0, 440.0)),
        (PLATE, "right", across(260.0, 415.0, 200.0)),
        // It hangs lowest and its upper edge is the highest.
        (PLATE, "upright", ([480.0, -7.5, 50.0], [515.0, 0.0, 600.0])),
        // Drawn a hair higher than the one to its right.
        (PLATE, "left", across(20.0, 415.0 - 1e-5, 200.0)),
        // As wide and as deep as a rail, and assigned as trunking.
        (DUCT, "a duct", across(20.0, 240.0, 440.0)),
    ]);
    assert_eq!(bodies(&mut h), ["upright", "left", "right", "low", "door"]);
    let wanted = [
        ["Rail 1", "35 × 7.5, 550", "Plate"],
        ["Rail 2", "35 × 7.5, 200", "Plate"],
        ["Rail 3", "35 × 7.5, 200", "Plate"],
        ["Rail 4", "35 × 7.5, 440", "Plate"],
        ["Rail 5", "35 × 7.5, 200", "Door in"],
    ];
    assert_eq!(listed(&h), wanted.map(|r| r.map(String::from)));
    assert_eq!((h.cabinet().len(), h.count().as_str()), (5, "2 of 2"), "they are no devices");
}

/// The one row says so, and a click on it is none.
#[test]
fn with_no_rails_the_list_says_so() {
    let mut h = cabinet(&[]);
    assert_eq!(listed(&h), [["None assigned", "", ""].map(String::from)]);
    h.click(Pane::Devices, "-K1");
    let (row, calls) = (h.lists().rails[0].id(), h.calls.len());
    assert!(h.click(Pane::Rails, &row).is_null() && h.calls.len() == calls);
    assert!(h.said.last().unwrap().contains("The outside of the cabinet is hidden"));
}

/// ECADCraft names the runs of the file, and leaves out what stands at an angle as the file does. One that stands off the face it is located at
/// is exported there and named.
#[test]
fn the_rails_have_their_ids_in_the_file_and_one_at_an_angle_has_no_name() {
    let mut off = across(20.0, 500.0, 200.0);
    (off.0[1], off.1[1]) = (-107.5, -100.0);
    let mut h = cabinet(&[
        (PLATE, "off", off),
        (PLATE, "one", across(20.0, 415.0, 440.0)),
        (PLATE, "two", across(20.0, 160.0, 440.0)),
        ("tilted rails", "tilted", across(20.0, 300.0, 200.0)),
    ]);
    let tilted = h.components[h.at("tilted rails")].placements[0].0;
    h.tilted.insert(tilted);
    assert_eq!(bodies(&mut h), ["off", "one", "two"]);
    let mut c = Cabinet::holding(h);
    let sent = c.export();
    let words = sent["message"].as_str().unwrap();
    assert!(words.contains("well off that: `off` (Plate)") && words.contains("tilted (does not stand square)"), "{words}");
    let written = sent["files"][0].as_str().unwrap().to_string();
    let file: Value = serde_json::from_slice(&c.stand.disk[&written]).unwrap();
    let mut h = c.stand;
    let mut runs: Vec<(f64, &str)> =
        (file["runs"].as_array().unwrap().iter()).map(|r| (-r["from"][1].as_f64().unwrap(), r["id"].as_str().unwrap())).collect();
    runs.sort_by(|a, b| a.0.total_cmp(&b.0));
    execute(&mut h, "refresh", "{}").unwrap();
    let ids: Vec<String> = h.lists().rails.iter().map(Row::id).collect();
    assert_eq!(ids, runs.iter().map(|(_, id)| format!("rail:{id}")).collect::<Vec<_>>());
}

/// The numbers do not wait for the plate to be assigned.
#[test]
fn rails_are_listed_before_anything_else_is_assigned() {
    let mut h = cabinet(&[(PLATE, "one", across(20.0, 415.0, 440.0)), (PLATE, "two", across(20.0, 160.0, 440.0))]);
    h.components.iter_mut().filter(|c| c.name != PLATE).for_each(|c| c.properties = json!({}));
    assert_eq!(bodies(&mut h), ["one", "two"]);
}

#[test]
fn a_click_on_a_rail_selects_its_body_and_shows_all_of_it_with_what_is_on_it() {
    let mut h = cabinet(&[(PLATE, "one", across(20.0, 300.0, 440.0)), (PLATE, "two", across(20.0, 100.0, 440.0))]);
    let row = |h: &Stand, n: usize| h.lists().rails[n].id();
    let one = row(&h, 0);
    let words = go(&mut h, &one);
    assert!(
        words.starts_with("Rail 1: 35 × 7.5 mm, 440 mm long, located on the mounting plate. On it: -K1. The outside of the cabinet is hidden"),
        "{words}"
    );
    assert_eq!(h.calls.iter().rfind(|(c, _)| c == "select.set").unwrap().1, json!({"items": [{"type": "body", "name": "one"}]}));
    let camera = h.calls.iter().rfind(|(c, _)| c == "view.apply").unwrap().1["camera"].clone();
    let seen = |k: usize| camera["target"][k].as_f64().unwrap();
    let half = (camera["target"][1].as_f64().unwrap() - camera["eye"][1].as_f64().unwrap()) * 0.4;
    for name in ["one", "-K1"] {
        let (lo, hi) = h.bodies[name];
        assert!([0, 2].iter().all(|k| lo[*k] >= seen(*k) - half && hi[*k] <= seen(*k) + half), "{name} is in view: {camera}");
    }
    let two = row(&h, 1);
    assert!(go(&mut h, &two).contains("No device is on it."));
    // An agent says its name, and a rail that is gone is said to be.
    execute(&mut h, "goto", &json!({"device": "Rail 2"}).to_string()).unwrap();
    assert_eq!(h.calls.iter().rfind(|(c, _)| c == "select.set").unwrap().1["items"][0]["name"], "two");
    h.delete_component(PLATE);
    let gone = execute(&mut h, "goto", &json!({"row": two}).to_string());
    assert!(matches!(&gone, Err(Error::Invalid { reason, .. }) if reason.contains("no longer in the design")), "{gone:?}");
}

/// A rail on the inside of the door is behind the shut door; one on its outside is seen with the door, as a device there is.
#[test]
fn a_click_on_a_rail_of_the_door_shows_the_side_of_the_door_that_it_is_on() {
    let door = on_door(&cabinet(&[]), 60.0, 600.0);
    let mut h = cabinet(&[(DOOR, "door rail", door), (PLATE, "one", across(20.0, 300.0, 440.0))]);
    execute(&mut h, "goto", &json!({"device": "Rail 1"}).to_string()).unwrap();
    let shows = |h: &Stand, name: &str| !h.hidden.contains(&json!([h.components[h.at(name)].placements[0].0]));
    assert!(!shows(&h, "Door") && shows(&h, DOOR) && shows(&h, PLATE));
    let go = |h: &mut Stand| {
        execute(h, "goto", &json!({"device": "Rail 2"}).to_string()).unwrap();
        h.said.last().unwrap().clone()
    };
    let words = go(&mut h);
    assert!(!shows(&h, "Door") && shows(&h, DOOR) && shows(&h, PLATE) && words.contains("on the inside of the door"), "{words}");
    let at = h.at(DOOR);
    h.components[at].properties["ecad.location"] = json!("door-outside");
    let words = go(&mut h);
    assert!(shows(&h, "Door") && shows(&h, DOOR) && !shows(&h, PLATE) && words.contains("on the outside of the door"), "{words}");
}

/// ECADCraft numbers no rail of a wall, so they take no number from one it has.
#[test]
fn the_rails_of_a_wall_are_numbered_after_the_doors_and_say_where_they_are() {
    let door = on_door(&cabinet(&[]), 60.0, 600.0);
    let wall = |h: &Stand| {
        let (lo, _) = h.corners("Enclosure");
        ([lo[0] - 7.5, -140.0, 300.0], [lo[0], -40.0, 335.0])
    };
    let on_wall = wall(&cabinet(&[]));
    let mut h = cabinet(&[("side rails", "on the side", on_wall), (DOOR, "door", door), (PLATE, "one", across(20.0, 415.0, 440.0))]);
    let at = h.at("side rails");
    h.components[at].properties["ecad.location"] = json!("left-outside");
    assert_eq!(bodies(&mut h), ["one", "door", "on the side"]);
    assert_eq!(listed(&h)[2], ["Rail 3", "35 × 7.5, 100", "Left out"].map(String::from));
    let mut c = Cabinet::holding(h);
    let sent = c.export();
    assert!(!sent["message"].as_str().unwrap().contains("well off"), "{sent}");
    let file: Value = serde_json::from_slice(&c.stand.disk[sent["files"][0].as_str().unwrap()]).unwrap();
    let left = file["runs"].as_array().unwrap().iter().find(|r| r["face"] == "left-outside").unwrap();
    assert_eq!((&left["axis"], &left["length"], &left["profile"]), (&json!("horizontal"), &json!(100.0), &json!("ts35x7.5")));
}

#[test]
fn the_buttons_for_devices_refuse_a_rail_and_say_why() {
    let mut h = cabinet(&[(PLATE, "one", across(20.0, 300.0, 440.0))]);
    h.selection = vec![json!({"kind": "body", "component": {"id": h.components[h.at("-K1")].id}})];
    let before: Vec<Value> = h.components.iter().map(|c| c.properties.clone()).collect();
    for (entry, why) in [
        ("assign-unassign", "nothing is assigned to it"),
        ("assign", "nothing is assigned to it"),
        ("unassign", "nothing is assigned to it"),
        ("detail-outline", "exported by its place and size"),
        ("make-box", "a box is made for a device or a fitted plate"),
    ] {
        let words = press(&mut h, entry, "Rail 1").unwrap_err().to_string();
        assert!(words.contains("Rail 1 is a rail and no device") && words.contains(why), "{entry}: {words}");
    }
    assert_eq!(h.components.iter().map(|c| c.properties.clone()).collect::<Vec<_>>(), before);
}

/// A rail placed as a model of its own is no part to give to a device, though it carries nothing of ECAD.
#[test]
fn a_rail_still_selected_is_not_offered_to_the_next_device_clicked() {
    let mut h = cabinet(&[(PLATE, "one", across(20.0, 300.0, 440.0))]);
    h.insert_model(PLATE, "maker's rail", across(20.0, 100.0, 440.0));
    let rail = h.components[h.at("maker's rail")].id;
    h.selection = vec![json!({"kind": "body", "component": {"id": rail}})];
    let words = go(&mut h, "-K1");
    assert!(!words.contains("is selected: press"), "{words}");
    assert_eq!(h.selection[0]["kind"], "occurrence", "the click went to the device");
}
