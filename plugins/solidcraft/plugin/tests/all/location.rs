//! Where devices, rails and trunking are located, against the stand-in SolidCraft: what is kept, what the list shows, and the form.

use ecad_solidcraft_plugin::list::Row;
use ecad_solidcraft_plugin::{Error, execute, fields};
use serde_json::{Value, json};

use crate::built::{RAILS, TRUNKING, assigned};
use crate::common::{door_device, example_value, fitted_plate, plate_device, sealed, through_device, with_devices};
use crate::entries::Stand;

const WALLS: [&str; 9] =
    ["left-outside", "left-inside", "right-outside", "right-inside", "top-outside", "top-inside", "bottom-outside", "bottom-inside", "back-outside"];
const SIZE: Option<[f64; 3]> = Some([40.0, 80.0, 60.0]);

/// `-K1` on the plate and `-K2` on the door.
fn cabinet() -> Stand {
    assigned(&with_devices(vec![plate_device(1, [100.0, 300.0], SIZE, 0, true), door_device(2, [300.0, 500.0], SIZE)]))
}

fn run(h: &mut Stand, entry: &str, params: Value) -> Result<Value, Error> {
    execute(h, entry, &params.to_string()).map(|r| serde_json::from_str(&r).unwrap())
}

fn go(h: &mut Stand, row: &str) -> String {
    run(h, "goto", json!({"device": row})).unwrap()["said"].as_str().unwrap().to_string()
}

fn set(h: &mut Stand, row: &str, side: &str) -> String {
    go(h, row);
    run(h, "location", json!({"location": side})).unwrap()["message"].as_str().unwrap().to_string()
}

/// What the column Location says of the device `name`.
fn cell(h: &Stand, name: &str) -> String {
    let row = h.rows().iter().map(Row::cells).find(|c| c[0].ends_with(name)).unwrap_or_else(|| panic!("no {name}"));
    row[2].clone()
}

#[test]
fn a_device_starts_where_ecad_has_it_and_the_person_sets_it_for_good() {
    let mut h = cabinet();
    assert!(go(&mut h, "-K1").contains("Located on the mounting plate.") && go(&mut h, "-K2").contains("Located on the outside of the door."));
    assert_eq!((cell(&h, "-K1"), cell(&h, "-K2")), ("Plate".into(), "Door out".into()));
    let words = set(&mut h, "-K1", "left-inside");
    assert_eq!(words, "-K1 is located on the inside of the left side now, set by hand: Auto locate leaves it there.");
    assert_eq!(cell(&h, "-K1"), "Left in");
    assert!(go(&mut h, "-K1").contains("Located on the inside of the left side, set by hand."));
    // It is the device's and not its part's.
    run(&mut h, "unassign", json!({})).unwrap();
    assert_eq!(cell(&h, "-K1"), "Left in");
    let told = run(&mut h, "refresh", json!({})).unwrap();
    let of = |n: usize| [&told["devices"][n]["located"], &told["devices"][n]["located_by_hand"]].map(Value::clone);
    assert_eq!((of(0), of(1)), ([json!("left-inside"), json!(true)], [json!("door-outside"), json!(false)]));
}

/// Nobody chose a device's place yet, so it goes along when ECAD puts it on the door.
#[test]
fn another_import_moves_only_what_nobody_set() {
    let on = |face: fn(u32) -> Value| with_devices(vec![face(1), face(2)]);
    let mut h = assigned(&on(|n| plate_device(n, [100.0 * f64::from(n), 300.0], SIZE, 0, false)));
    set(&mut h, "-K1", "plate");
    let exchange = on(|n| door_device(n, [100.0 * f64::from(n), 300.0], SIZE));
    run(&mut h, "import-text", json!({"exchange": exchange})).unwrap();
    assert_eq!((cell(&h, "-K1"), cell(&h, "-K2")), ("Plate".into(), "Door out".into()));
}

/// SolidCraft gives what fills a form in little time, so it asks nothing of the design.
#[test]
fn the_form_opens_with_the_location_the_row_has_now() {
    let mut h = cabinet();
    let asked = |h: &mut Stand| {
        let calls = h.calls.len();
        let patch: Value = serde_json::from_str(&fields(h, "location", "{}").unwrap()).unwrap();
        assert_eq!(h.calls.len(), calls, "no command");
        patch["location"].clone()
    };
    assert!(asked(&mut h)["hint"].as_str().unwrap().contains("Click a device"));
    go(&mut h, "-K2");
    assert_eq!(asked(&mut h), json!({"default": "door-outside", "hint": "For -K2, now on the outside of the door."}));
    set(&mut h, "-K2", "top-inside");
    assert_eq!(asked(&mut h)["default"], "top-inside");
    go(&mut h, "plate");
    assert!(asked(&mut h)["default"].is_null());
}

#[test]
fn rails_and_trunking_have_the_location_of_their_component() {
    let mut h = cabinet();
    for (row, component, side) in [("Rail 1", RAILS, "door-inside"), ("trunking", TRUNKING, "right-inside")] {
        let words = set(&mut h, row, side);
        assert!(words.starts_with(&format!("`{component}`")) && words.contains("set by hand"), "{words}");
        let at = h.at(component);
        assert_eq!(h.components[at].properties["ecad.location"], side);
    }
    assert!(go(&mut h, "Rail 1").contains("located on the inside of the door, set by hand"));
    assert!(go(&mut h, "trunking").contains(&format!("`{TRUNKING}` on the inside of the right side")));
    // Of two, only the one selected.
    let block = h.corners(TRUNKING);
    h.add(0, "More duct");
    h.insert_model("More duct", "piece", block);
    h.selection = vec![json!({"kind": "occurrence", "component": {"id": h.components[h.at("More duct")].id}})];
    run(&mut h, "assign", json!({})).unwrap();
    h.selection = vec![json!({"kind": "occurrence", "component": {"id": h.components[h.at("More duct")].id}})];
    run(&mut h, "location", json!({"location": "top-outside"})).unwrap();
    assert!(go(&mut h, "trunking").contains(&format!("`{TRUNKING}` on the inside of the right side, `More duct` on the outside of the top")));
    // Unassigned, it keeps nothing.
    run(&mut h, "unassign", json!({})).unwrap();
    assert!(h.components[h.at(TRUNKING)].properties["ecad.location"].is_null());
}

#[test]
fn what_has_no_location_is_refused_in_words() {
    let mut h = cabinet();
    let refused = |h: &mut Stand, side: Value| run(h, "location", json!({"location": side})).unwrap_err().to_string();
    assert!(refused(&mut h, json!("plate")).contains("no device is picked"));
    go(&mut h, "door");
    assert!(refused(&mut h, json!("left-outside")).contains("a part of the cabinet itself"));
    go(&mut h, "-K1");
    for side in [json!("left"), Value::Null] {
        assert!(refused(&mut h, side).contains("say one of `plate`, `door-outside`, `door-inside`, `left-outside`"));
    }
}

fn auto_locate(h: &mut Stand) -> Value {
    run(h, "auto-locate", json!({})).unwrap()
}

fn words(r: &Value) -> &str {
    r["message"].as_str().unwrap()
}

/// `-K1` against the inside of the right wall in front of the plate, `-K2` through the door, `-K3` on the plate, and `-K4` beside the cabinet.
#[test]
fn auto_locate_measures_every_device_and_names_what_stands_at_no_face() {
    let on = (1..=4).map(|n| plate_device(n, [100.0 * f64::from(n), 300.0], SIZE, 0, false)).collect();
    let mut h = assigned(&with_devices(on));
    let (wall, door) = (h.bodies["Enclosure right"].1[0], h.corners("Door").1[1]);
    let from = h.corners("-K1");
    h.shift("-K1", [wall - from.1[0], -60.0, 0.0]);
    h.stand_at("-K2", 200.0, 300.0, door + 30.0);
    h.shift("-K4", [5000.0, 0.0, 0.0]);
    let r = auto_locate(&mut h);
    go(&mut h, "-K1");
    let cells = ["-K1", "-K2", "-K3", "-K4"].map(|k| cell(&h, k));
    assert_eq!(cells, ["Right in", "Door out", "Plate", "Plate"].map(String::from), "{r}");
    assert!(
        words(&r).starts_with("Located 3 devices: 1 on the mounting plate, 1 on the outside of the door, 1 on the inside of the right side."),
        "{r}"
    );
    assert!(words(&r).contains("At no face, so left as they were: -K4 (Plate)."), "{r}");
    assert_eq!(&r["changed"], &json!(true));
    // Measured, not set by hand, and the same once more changes nothing.
    assert!(!go(&mut h, "-K1").contains("by hand"));
    let (kept, writes) = (h.stored.clone(), h.calls.iter().filter(|(c, _)| c == "component.metadata.set").count());
    assert_eq!(auto_locate(&mut h)["changed"], false);
    assert_eq!((h.stored.clone(), h.calls.iter().filter(|(c, _)| c == "component.metadata.set").count()), (kept, writes));
}

#[test]
fn auto_locate_never_changes_what_was_set_by_hand() {
    let mut h = cabinet();
    set(&mut h, "-K1", "top-outside");
    set(&mut h, "Rail 1", "left-inside");
    let r = auto_locate(&mut h);
    assert_eq!((cell(&h, "-K1"), cell(&h, "-K2")), ("Top out".into(), "Door in".into()));
    assert_eq!(h.components[h.at(RAILS)].properties["ecad.location"], "left-inside");
    assert!(words(&r).contains(&format!("Set by hand and left as they are: -K1, `{RAILS}`.")), "{r}");
}

#[test]
fn auto_locate_finds_the_component_of_rails_that_is_on_the_door_and_names_one_with_pieces_apart() {
    let mut h = cabinet();
    let back = h.corners("Door").1[1];
    let ([x, _, z], _) = h.corners(RAILS);
    let on_door = ([x + 60.0, back, z], [x + 260.0, back + 7.5, z + 35.0]);
    h.insert_at_top("Rails of the door", on_door);
    crate::built::hold(&mut h, "Rails of the door", "rails");
    let r = auto_locate(&mut h);
    assert_eq!(h.components[h.at("Rails of the door")].properties["ecad.location"], "door-inside", "{r}");
    assert!(words(&r).contains("`Rails of the door` on the inside of the door"), "{r}");
    let at = h.at(RAILS);
    h.components[at].bodies.push("another".into());
    h.bodies.insert("another".into(), on_door);
    let r = auto_locate(&mut h);
    assert!(words(&r).contains(&format!("make a component of each: `{RAILS}`.")), "{r}");
}

/// One device through each outside and one on each inside wall, and a fitted plate on both sides of a wall, as they were drawn from the file and with
/// nothing located yet but what ECAD has: each is measured to stand where ECAD has it, though ECAD says the plate of every one.
#[test]
fn auto_locate_measures_each_of_the_twelve_faces() {
    let mut x = example_value();
    let faces: Vec<&str> = ["door-outside", "door-inside"].into_iter().chain(WALLS).collect();
    let device = |(i, face): (usize, &&str)| {
        let mut d = through_device(i as u32 + 1, face, [120.0, 100.0], [40.0, 40.0, 60.0], 25.0);
        if *face == "back-outside" {
            // Any deeper it would touch the mounting plate, which is as good a place for it.
            d["behind"] = json!(1.0);
        }
        if face.ends_with("inside") {
            d["mounting"] = json!("plate");
        }
        d
    };
    x["devices"] = json!(faces.iter().enumerate().map(device).collect::<Vec<_>>());
    x["fitted_plates"] = json!([
        fitted_plate(0x60, "gland", "bottom-outside", [300.0, 120.0], [200.0, 100.0]),
        fitted_plate(0x61, "mounting", "left-inside", [120.0, 400.0], [200.0, 300.0]),
    ]);
    let mut h = assigned(&sealed(x.clone()));
    // ECAD has them all on the plate now, and no location was kept.
    for d in x["devices"].as_array_mut().unwrap() {
        (d["placement"]["face"], d["behind"]) = (json!("plate"), Value::Null);
    }
    for p in x["fitted_plates"].as_array_mut().unwrap() {
        p["face"] = json!("right-outside");
    }
    h.import(&sealed(x));
    go(&mut h, "-K1");
    assert!((1..=faces.len()).all(|n| cell(&h, &format!("-K{n}")) == "Plate"));
    let r = auto_locate(&mut h);
    let located: Vec<&str> = r["devices"].as_array().unwrap().iter().map(|d| d["located"].as_str().unwrap()).collect();
    assert_eq!(located, faces, "{r}");
    assert_eq!(
        r["fitted_plates"],
        json!([
            {"name": "Gland plate 1", "located": "bottom-outside"}, {"name": "Side mounting plate 1", "located": "left-inside"}
        ])
    );
    assert!(
        words(&r).contains("Fitted plates: Gland plate 1 on the outside of the bottom, Side mounting plate 1 on the inside of the left side."),
        "{r}"
    );
    let row = |h: &Stand, name: &str| h.cabinet().iter().map(Row::cells).find(|c| c[0].ends_with(name)).unwrap()[2].clone();
    assert_eq!([row(&h, "Gland 1"), row(&h, "Side 1")], ["Bottom out", "Left in"]);
    // Set by hand it stays, as a device does.
    let id = format!("pni-{:032x}", 0x60);
    assert!(set(&mut h, &id, "back-outside").starts_with("Gland plate 1 is located on the outside of the back now"));
    assert!(words(&auto_locate(&mut h)).contains("Set by hand and left as they are: Gland plate 1."));
    assert_eq!(row(&h, "Gland 1"), "Back out");
}

/// The three are asked for in one form, which assigns them and goes on in the same run.
#[test]
fn auto_locate_asks_for_the_plate_the_door_and_the_enclosure_that_are_not_assigned() {
    let mut h = cabinet();
    for row in ["door", "enclosure"] {
        go(&mut h, row);
        run(&mut h, "unassign", json!({})).unwrap();
    }
    go(&mut h, "-K1");
    let before = h.stored.clone();
    let r = auto_locate(&mut h);
    assert!(words(&r).contains("the enclosure and the door are not assigned"), "{r}");
    assert_eq!((h.opened.last().map(String::as_str), &r["changed"]), (Some("auto-locate-with"), &json!(false)));
    assert_eq!((h.stored.clone(), &r["missing"]), (before, &json!(["enclosure", "door"])));
    let patch: Value = serde_json::from_str(&fields(&mut h, "auto-locate-with", "{}").unwrap()).unwrap();
    assert_eq!(patch, json!({"plate": {"visible": false}, "door": {"visible": true}, "enclosure": {"visible": true}}));

    let picks = json!({"door": [{"type": "face", "body": "Door", "index": 1}], "enclosure": [{"type": "body", "name": "Enclosure left"}]});
    let r = run(&mut h, "auto-locate-with", picks).unwrap();
    let role = |name: &str| h.components[h.at(name)].properties["ecad.role"].clone();
    assert_eq!((role("Door"), role("Enclosure")), (json!("door"), json!("enclosure")));
    assert!(words(&r).contains("Located 2 devices: 1 on the mounting plate, 1 on the inside of the door."), "{r}");
    // The device picked before is still the one the buttons act on.
    assert!(run(&mut h, "location", json!({"location": "plate"})).unwrap()["message"].as_str().unwrap().starts_with("-K1 "));

    // The person reads the name the row has, and an agent gets the word of the field.
    go(&mut h, "plate");
    run(&mut h, "unassign", json!({})).unwrap();
    let r = auto_locate(&mut h);
    assert!(words(&r).contains("the mounting plate is not assigned") && r["missing"] == json!(["plate"]), "{r}");
}

#[test]
fn auto_locate_does_without_what_is_left_empty_and_refuses_a_part_that_is_something_already() {
    let mut h = cabinet();
    go(&mut h, "enclosure");
    run(&mut h, "unassign", json!({})).unwrap();
    let taken = run(&mut h, "auto-locate-with", json!({"enclosure": [{"type": "body", "name": "-K1"}]})).unwrap_err().to_string();
    assert!(taken.contains("`-K1` is -K1 already"), "{taken}");
    let twice = run(&mut h, "auto-locate-with", json!({"door": [{"type": "body", "name": "Door"}]})).unwrap_err().to_string();
    assert!(twice.contains("assigned already"), "{twice}");
    let r = run(&mut h, "auto-locate-with", json!({})).unwrap();
    assert!(words(&r).contains("Located 2 devices") && words(&r).contains("enclosure is not assigned"), "{r}");
}

/// The gland plate lies in the opening of the bottom, flush with it, and reaches from one side wall to the other.
#[test]
fn auto_locate_finds_a_gland_plate_that_lies_in_the_opening_of_a_wall() {
    let mut x = example_value();
    x["fitted_plates"] = json!([fitted_plate(0x60, "gland", "bottom-outside", [300.0, 125.0], [600.0, 200.0])]);
    let mut h = assigned(&sealed(x));
    h.shift("Gland plate 1", [0.0, 0.0, 2.0]);
    let r = auto_locate(&mut h);
    assert_eq!(r["fitted_plates"], json!([{"name": "Gland plate 1", "located": "bottom-outside"}]), "{r}");
}

/// Nothing is measured in a cabinet that looks another way, as the plate and the door would be taken for each other's place.
#[test]
fn auto_locate_says_so_of_a_cabinet_that_does_not_face_the_front() {
    let mut h = cabinet();
    h.turn_all(2);
    let before = h.stored.clone();
    let r = auto_locate(&mut h);
    assert!(words(&r).contains("Nothing was located") && words(&r).contains("the door looks to the back"), "{r}");
    assert_eq!((&r["changed"], &h.stored), (&json!(false), &before));
}
