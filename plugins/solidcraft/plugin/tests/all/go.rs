//! A click on a row against the stand-in SolidCraft: what is selected, what is hidden so that the part is seen, and what is said.

use ecad_solidcraft_plugin::execute;
use serde_json::{Value, json};

use crate::built::{RAILS, TRUNKING, assigned};
use crate::common::{door_device, plate_device, with_devices};
use crate::entries::Stand;

const SIZE: Option<[f64; 3]> = Some([40.0, 80.0, 60.0]);

/// `-K1` on the plate with a description and a part number, `-K2` through the door.
fn cabinet() -> Stand {
    let mut first = plate_device(1, [100.0, 300.0], SIZE, 0, false);
    (first["description"], first["part"]["manufacturer_part_no"]) = (json!("Main contactor"), json!("LC1D09"));
    let mut h = assigned(&with_devices(vec![first, door_device(2, [300.0, 500.0], SIZE)]));
    h.shift("-K2", [0.0, -20.0, 0.0]);
    h
}

fn go(h: &mut Stand, params: Value) -> String {
    let r: Value = serde_json::from_str(&execute(h, "goto", &params.to_string()).unwrap()).unwrap();
    r["said"].as_str().unwrap().to_string()
}

fn way(h: &Stand, name: &str) -> Value {
    json!([h.components[h.at(name)].placements[0].0])
}

/// The names of what is hidden.
fn hidden(h: &Stand) -> Vec<&str> {
    let mut names: Vec<&str> = h.components.iter().filter(|c| h.hidden.contains(&json!([c.placements[0].0]))).map(|c| c.name.as_str()).collect();
    names.sort_unstable();
    names
}

#[test]
fn a_click_shows_a_part_behind_the_door_from_the_front_and_says_what_it_hid() {
    let mut h = cabinet();
    let words = go(&mut h, json!({"device": "-K1"}));
    assert_eq!(h.selection[0]["path"], way(&h, "-K1"));
    assert_eq!(hidden(&h), OUTSIDE);
    assert!(words.starts_with("-K1: Main contactor, LC1D09. Its part is `-K1`. Exported in detail."), "{words}");
    assert!(words.contains("The outside of the cabinet is hidden: Show inside/outside"), "{words}");
    assert_eq!(h.said.last(), Some(&words));
    let (last, view) = h.calls.iter().rfind(|(c, _)| c.starts_with("view.")).unwrap();
    let (camera, (lo, hi)) = (&view["camera"], h.corners("-K1"));
    assert_eq!((last.as_str(), &camera["up"], &camera["fov"]), ("view.apply", &json!([0.0, 0.0, 1.0]), &json!(0.0)));
    assert_eq!([&camera["target"][0], &camera["target"][2]], [&json!((lo[0] + hi[0]) / 2.0), &json!((lo[2] + hi[2]) / 2.0)]);
    let from = |k: usize| camera["eye"][k].as_f64().unwrap() - camera["target"][k].as_f64().unwrap();
    assert!(from(0) == 0.0 && from(1) < 0.0 && from(2) == 0.0, "{camera}");
    // A sheet that is open lies over the design.
    assert!(h.calls.iter().any(|(c, _)| c == "drawing.close"));
}

/// The parts of [`cabinet`] seen from outside, and those inside.
const OUTSIDE: [&str; 3] = ["-K2", "Door", "Enclosure"];
const INSIDE: [&str; 4] = ["-K1", RAILS, "Mounting plate", TRUNKING];

#[test]
fn a_click_on_the_door_or_what_is_on_it_shows_the_outside_and_hides_the_inside() {
    for row in ["door", "-K2", "enclosure"] {
        let mut h = cabinet();
        go(&mut h, json!({"device": "-K1"}));
        let words = go(&mut h, json!({"device": row}));
        assert!(hidden(&h) == INSIDE && words.contains("The inside of the cabinet is hidden"), "{row}: {words}");
    }
    for row in ["plate", "-K1", "rails", "trunking"] {
        let mut h = cabinet();
        go(&mut h, json!({"device": "-K2"}));
        go(&mut h, json!({"device": row}));
        assert_eq!(hidden(&h), OUTSIDE, "{row}");
    }
}

/// What is located on a wall is of the outside as what is on the door is.
#[test]
fn a_device_or_trunking_on_a_wall_is_seen_with_the_outside() {
    let mut h = cabinet();
    crate::export::locate(&mut h, "-K1", "left-outside");
    crate::export::locate(&mut h, "trunking", "top-outside");
    go(&mut h, json!({"device": "-K1"}));
    assert_eq!(hidden(&h), [RAILS, "Mounting plate"]);
    go(&mut h, json!({"device": "plate"}));
    assert_eq!(hidden(&h), ["-K1", "-K2", "Door", "Enclosure", TRUNKING]);
}

/// The inside of the door and of a wall is behind the shut door.
#[test]
fn what_is_on_the_inside_of_the_door_or_a_wall_is_seen_with_the_inside() {
    let mut h = cabinet();
    crate::export::locate(&mut h, "-K1", "left-inside");
    crate::export::locate(&mut h, "-K2", "door-inside");
    go(&mut h, json!({"device": "-K2"}));
    assert_eq!(hidden(&h), ["Door", "Enclosure"]);
    go(&mut h, json!({"device": "door"}));
    assert_eq!(hidden(&h), ["-K1", "-K2", RAILS, "Mounting plate", TRUNKING]);
}

#[test]
fn the_button_changes_over_between_inside_and_outside_with_the_tags() {
    let mut h = cabinet();
    let swap = |h: &mut Stand| execute(h, "show-inside-outside", "{}").map(|r| serde_json::from_str::<Value>(&r).unwrap()["shown"].clone());
    let tags = |h: &Stand| ["-K1", "-K2"].map(|t| h.notes.values().find(|n| n["text"] == t).unwrap()["hidden"] == true);
    // All is shown at first, so the door is before the inside.
    assert_eq!((swap(&mut h).unwrap(), hidden(&h), tags(&h)), (json!("inside"), OUTSIDE.to_vec(), [false, true]));
    assert!(h.said.last().unwrap().starts_with("The inside is shown"));
    assert_eq!((swap(&mut h).unwrap(), hidden(&h), tags(&h)), (json!("outside"), INSIDE.to_vec(), [true, false]));
    assert_eq!((swap(&mut h).unwrap(), hidden(&h)), (json!("inside"), OUTSIDE.to_vec()));
    assert!(!h.calls.iter().any(|(c, _)| c == "view.apply"), "the view does not turn");
    // It goes on from a click, too.
    go(&mut h, json!({"device": "-K2"}));
    assert_eq!(swap(&mut h).unwrap(), "inside");

    h.components.iter_mut().filter(|c| OUTSIDE.contains(&c.name.as_str())).for_each(|c| c.properties = json!({}));
    let refused = swap(&mut h).unwrap_err().to_string();
    assert!(refused.contains("nothing to change over to: assign the door"), "{refused}");
}

/// An enclosure that is one component with everything in it can never be hidden, and the button still changes over.
#[test]
fn a_component_with_parts_of_the_other_half_in_it_stays_shown() {
    let mut h = cabinet();
    let holder = h.components[h.at("Enclosure")].id;
    for inner in ["-K1", "Mounting plate"] {
        let at = h.at(inner);
        h.components[at].parent = holder;
    }
    let swap = |h: &mut Stand| drop(execute(h, "show-inside-outside", "{}").unwrap());
    swap(&mut h);
    assert_eq!(hidden(&h), ["-K2", "Door"]);
    swap(&mut h);
    assert!(h.said.last().unwrap().starts_with("The outside is shown"));
    swap(&mut h);
    assert!(h.said.last().unwrap().starts_with("The inside is shown"));
}

/// Hiding a component hides all that is in it.
#[test]
fn what_holds_the_part_is_never_hidden() {
    let mut h = cabinet();
    let (inner, holder) = (h.at("-K1"), h.at("Enclosure"));
    h.components[inner].parent = h.components[holder].id;
    go(&mut h, json!({"device": "-K1"}));
    assert_eq!(hidden(&h), ["-K2", "Door"]);
}

#[test]
fn a_device_with_no_part_says_so_and_selects_nothing() {
    let mut h = cabinet();
    h.delete_component("-K1");
    let words = go(&mut h, json!({"device": "-K1"}));
    assert!(words.starts_with("-K1: Main contactor, LC1D09. Located on the mounting plate. -K1 has no part yet."), "{words}");
    assert!(h.selection.is_empty() && h.hidden.is_empty());
    assert!(h.said.last().unwrap().contains("-K1 has no part yet"));
    assert!(h.said.last().unwrap().contains("-K1 has no part yet"));
}
