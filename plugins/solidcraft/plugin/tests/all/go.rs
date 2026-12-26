//! A click on a row against the stand-in SolidCraft: what is selected, what is hidden so that the part is seen, and what is said.

use ecad_solidcraft_plugin::execute;
use serde_json::{Value, json};

use crate::built::assigned;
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
    assert_eq!(hidden(&h), ["-K2", "Door", "Enclosure"]);
    assert!(words.starts_with("-K1: Main contactor, LC1D09. Its part is `-K1`. Sent in detail."), "{words}");
    assert!(words.contains("the door, what is on the door and the enclosure") && words.contains("Click Door"), "{words}");
    assert_eq!((h.said.last(), h.shown.last().unwrap()[0].text().as_str()), (Some(&words), "Door is hidden: click it"));
    let (last, view) = h.calls.iter().rfind(|(c, _)| c.starts_with("view.")).unwrap();
    let (camera, (lo, hi)) = (&view["camera"], h.corners("-K1"));
    assert_eq!((last.as_str(), &camera["yaw"], &camera["pitch"]), ("view.apply", &json!(0.0), &json!(0.0)));
    assert_eq!([&camera["target"][0], &camera["target"][2]], [&json!((lo[0] + hi[0]) / 2.0), &json!((lo[2] + hi[2]) / 2.0)]);
    // A sheet that is open lies over the design.
    assert!(h.calls.iter().any(|(c, _)| c == "drawing.close"));
}

#[test]
fn a_click_on_the_door_or_what_is_on_it_shows_them_again() {
    for row in ["door", "-K2", "enclosure"] {
        let mut h = cabinet();
        go(&mut h, json!({"device": "-K1"}));
        let words = go(&mut h, json!({"device": row}));
        assert!(hidden(&h).is_empty() && !words.contains("Hidden"), "{row}: {words}");
    }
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
    assert!(words.starts_with("-K1: Main contactor, LC1D09. -K1 has no part yet."), "{words}");
    assert!(h.selection.is_empty() && h.hidden.is_empty());
    assert!(h.said.last().unwrap().contains("-K1 has no part yet"));
    assert_eq!(h.shown.last().unwrap()[0].text(), "-K1: select its part in 3D");
}
