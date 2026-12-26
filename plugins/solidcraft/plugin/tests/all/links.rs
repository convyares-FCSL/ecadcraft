//! The panel of devices and linking by hand, against the stand-in SolidCraft: what the table shows, what goes to a part, what
//! assigning and unassigning change and refuse, and that a part assigned by hand is sent.

use ecad_solidcraft_plugin::links::Row;
use ecad_solidcraft_plugin::{Error, execute};
use serde_json::{Value, json};

use crate::common::{door_device, plate_device, with_devices};
use crate::entries::Stand;
use crate::send::Cabinet;

const SIZE: Option<[f64; 3]> = Some([45.0, 90.0, 60.0]);

fn id(n: u32) -> String {
    format!("cmp-{n:032x}")
}

/// Three devices imported, `-K1` with a description and a part number.
fn three() -> Stand {
    let mut first = plate_device(1, [100.0, 300.0], SIZE, 0, false);
    first["description"] = json!("Main contactor");
    first["part"]["manufacturer_part_no"] = json!("LC1D09");
    let mut h = Stand::with_files(&[]);
    h.import(&with_devices(vec![first, plate_device(2, [200.0, 300.0], SIZE, 0, false), plate_device(10, [300.0, 300.0], SIZE, 0, false)]));
    h
}

/// A part of the person's own in the design, named `name`, 90 wide and 45 high: a device's size on its side.
fn own_part(h: &mut Stand, name: &str) -> i64 {
    let (lo, _) = h.corners("-K2");
    // At the top of the design: a model goes into a component, which is then taken out of it.
    h.insert_model("-K2", name, ([lo[0], lo[1], lo[2] - 100.0], [lo[0] + 90.0, lo[1] + 60.0, lo[2] - 55.0]));
    let at = h.at(name);
    h.components[at].parent = 0;
    h.components[at].id
}

fn run(h: &mut Stand, entry: &str, params: Value) -> Result<Value, Error> {
    execute(h, entry, &params.to_string()).map(|r| serde_json::from_str(&r).unwrap())
}

fn said(h: &mut Stand, entry: &str, params: Value) -> String {
    run(h, entry, params).unwrap()["message"].as_str().unwrap().to_string()
}

fn refused(h: &mut Stand, entry: &str, params: Value) -> String {
    let before: Vec<Value> = h.components.iter().map(|c| c.properties.clone()).collect();
    let e = run(h, entry, params).unwrap_err().to_string();
    assert_eq!(before, h.components.iter().map(|c| c.properties.clone()).collect::<Vec<_>>(), "a refusal changes nothing");
    e
}

/// Select `component` as a click on one of its bodies in 3D does.
fn pick(h: &mut Stand, names: &[&str]) {
    h.selection = names.iter().map(|n| json!({"kind": "face", "component": {"id": h.components[h.at(n)].id}})).collect();
}

/// The table as last filled: each row's tag and 3D part, without the two rows of the enclosure's faces.
fn table(h: &Stand) -> Vec<(String, String)> {
    rows(h).into_iter().filter(|r| !FACES.contains(&r.tag.as_str())).map(|r| (r.tag, r.part)).collect()
}

/// The rows of the mounting plate and the door, which always end the table.
const FACES: [&str; 2] = ["(mounting plate)", "(door)"];

fn rows(h: &Stand) -> Vec<Row> {
    h.listed.last().unwrap().1.clone().unwrap()
}

fn words(h: &Stand) -> String {
    h.listed.last().unwrap().0.join(" ")
}

fn pairs(of: &[(&str, &str)]) -> Vec<(String, String)> {
    of.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

#[test]
fn an_import_fills_the_table_with_every_device_and_its_part() {
    let h = three();
    assert_eq!(table(&h), pairs(&[("-K1", "-K1"), ("-K2", "-K2"), ("-K10", "-K10")]), "-K2 comes before -K10");
    let first = &rows(&h)[0];
    let of = [&first.id, &first.description, &first.part_number, &first.location];
    assert_eq!(of, [&id(1), "Main contactor", "LC1D09", "+CP1"]);
    assert_eq!(words(&h), "3 of 3 linked");
}

#[test]
fn devices_with_no_part_come_first_and_the_reply_says_the_same_as_the_table() {
    let mut h = three();
    h.delete_component("-K10");
    let reply = run(&mut h, "devices", json!({})).unwrap();
    assert_eq!(table(&h), pairs(&[("-K10", "not linked"), ("-K1", "-K1"), ("-K2", "-K2")]));
    assert_eq!((words(&h).as_str(), &reply["said"]), ("2 of 3 linked", &json!("2 of 3 linked.")));
    let linked: Vec<&Value> = reply["devices"].as_array().unwrap().iter().map(|d| &d["linked"]).collect();
    assert_eq!(linked, [true, true, false]);
    // A part with nothing in it is still the device's, and said to be empty.
    h.delete_bodies("-K2");
    run(&mut h, "devices", json!({})).unwrap();
    assert_eq!(table(&h)[2].1, "-K2 (no body)");
}

#[test]
fn a_design_with_no_panel_says_so_and_opening_the_workspace_asks_for_refresh() {
    let mut h = Stand::default();
    let reply = run(&mut h, "devices", json!({})).unwrap();
    assert_eq!((words(&h), rows(&h).len()), ("No panel is imported in this design.".to_string(), 0));
    assert_eq!(reply["said"], "No panel is imported in this design.");
    assert!(refused(&mut h, "assign", json!({"device": "-K1"})).contains("No panel is imported"));
    // SolidCraft's budget for this run is too small to read a cabinet: the rows stay as they were.
    let before = h.calls.len();
    run(&mut h, "refresh", json!({"workspace": "ecad"})).unwrap();
    assert!(words(&h).contains("Press Refresh") && h.listed.last().unwrap().1.is_none());
    assert!(h.calls[before..].iter().all(|(c, _)| !c.starts_with("component.")));
}

#[test]
fn going_to_a_device_selects_its_part_and_fits_the_view_and_one_with_none_says_so() {
    let mut h = three();
    let place = h.components[h.at("-K2")].placements[0].0;
    let before = h.calls.len();
    run(&mut h, "goto", json!({"panel": "devices", "event": "select", "row": id(2)})).unwrap();
    let done: Vec<&(String, Value)> =
        h.calls[before..].iter().filter(|(c, _)| c.starts_with("select.") || c.starts_with("view.") || c.starts_with("drawing.")).collect();
    assert_eq!(done[0].0, "drawing.close", "the sheet of a drawing just sent lies over the design");
    assert_eq!(done[1], &("select.set".to_string(), json!({"items": [{"type": "occurrence", "path": [place]}]})));
    assert_eq!((done.len(), done[2].0.as_str()), (3, "view.fit"));
    h.delete_component("-K2");
    h.selection.clear();
    assert!(said(&mut h, "goto", json!({"row": id(2)})).starts_with("-K2 has no 3D part"));
    assert!(h.selection.is_empty() && words(&h).contains("-K2 has no 3D part"));
    assert_eq!(table(&h)[0], ("-K2".to_string(), "not linked".to_string()), "the click filled the table anew");
}

/// To assign, a person selects the part and then clicks the row: that click must not select something else.
#[test]
fn a_click_on_a_row_keeps_a_part_that_can_be_assigned_selected_and_a_double_click_goes() {
    let mut h = three();
    own_part(&mut h, "My relay");
    pick(&mut h, &["My relay"]);
    let kept = h.selection.clone();
    let click = |event: &str| json!({"panel": "devices", "event": event, "row": id(1)});
    assert!(said(&mut h, "goto", click("select")).contains("`My relay` stays selected"));
    assert_eq!(h.selection, kept);
    run(&mut h, "goto", click("edit")).unwrap();
    assert_ne!(h.selection, kept);
    // With a device's part selected, a click goes as well.
    run(&mut h, "goto", json!({"event": "select", "row": id(2)})).unwrap();
    assert_eq!(h.selection[0]["component"]["id"], h.components[h.at("-K2")].id);
}

#[test]
fn assigning_a_part_drawn_by_hand_moves_the_link_and_leaves_shapes_names_and_part_numbers() {
    let mut h = three();
    let own = own_part(&mut h, "My relay");
    let (at, old) = (h.at("My relay"), h.at("-K1"));
    h.components[at].manufacturer_part_no = json!("MINE-1");
    pick(&mut h, &["My relay"]);
    let bodies = [h.corners("My relay"), h.corners("-K1")];
    let words = said(&mut h, "assign", json!({"panel": "devices", "event": "press", "row": id(1)}));
    assert_eq!(words, "Linked -K1 to `My relay`. `-K1` keeps its shape and name and is no device now.");
    assert_eq!([h.corners("My relay"), h.corners("-K1")], bodies);
    assert_eq!((&h.components[at].manufacturer_part_no, h.components[at].id), (&json!("MINE-1"), own));
    assert_eq!(h.components[old].properties, json!({}));
    let p = &h.components[at].properties;
    assert_eq!((&p["ecad.role"], &p["ecad.device"], &p["ecad.location"]), (&json!("device"), &json!(id(1)), &json!("+CP1")));
    assert!(table(&h).contains(&("-K1".to_string(), "My relay".to_string())));
    // The same again changes nothing, and says so.
    assert!(said(&mut h, "assign", json!({"device": "-K1"})).contains("is `My relay` already"));
}

#[test]
fn a_part_assigned_by_hand_is_sent_with_its_own_size_and_where_it_is_moved_to() {
    let mut h = three();
    own_part(&mut h, "My relay");
    let at = h.at("My relay");
    run(&mut h, "assign", json!({"device": "-K1", "component": "My relay"})).unwrap();
    let mut c = Cabinet::holding(h);
    let device = |c: &mut Cabinet| {
        c.send();
        let f = c.file();
        assert!(f["left_out"].as_array().unwrap().iter().all(|l| l["device"] != json!(id(1))), "{}", f["left_out"]);
        f["devices"].as_array().unwrap().iter().find(|d| d["id"] == json!(id(1))).cloned().unwrap()
    };
    let first = device(&mut c);
    // Its own size, 45 wide and 90 high, though it lies on its side.
    assert_eq!((&first["size"], &first["placement"]["turn"]), (&json!([45.0, 90.0, 60.0]), &json!(90)), "{first}");
    c.stand.components[at].placements[0].1[0] += 40.0;
    let moved = device(&mut c);
    let x = |d: &Value| d["placement"]["at"][0].as_f64().unwrap();
    assert!((x(&moved) - x(&first) - 40.0).abs() < 0.01, "{moved}");
}

#[test]
fn unassigning_takes_the_link_off_and_changes_no_shape() {
    let mut h = three();
    let at = h.at("-K1");
    let before = h.corners("-K1");
    assert!(said(&mut h, "unassign", json!({"row": id(1)})).starts_with("Unassigned -K1"));
    assert_eq!((h.corners("-K1"), &h.components[at].properties), (before, &json!({})));
    assert_eq!(h.components[at].manufacturer_part_no, "LC1D09");
    assert_eq!(table(&h)[0], ("-K1".to_string(), "not linked".to_string()));
    assert!(said(&mut h, "unassign", json!({"device": "-K1"})).contains("nothing to unassign"));
}

#[test]
fn a_part_that_was_another_device_leaves_that_one_without_and_says_so() {
    let mut h = three();
    pick(&mut h, &["-K2"]);
    let words = said(&mut h, "assign", json!({"device": "-K1"}));
    assert!(words.contains("It was -K2, which has no 3D part now."), "{words}");
    assert_eq!(table(&h), pairs(&[("-K2", "not linked"), ("-K1", "-K2"), ("-K10", "-K10")]));
}

/// A component pasted as a new one keeps the properties of the one it was copied from.
#[test]
fn a_device_on_two_parts_is_named_and_assigning_the_right_one_settles_it() {
    let mut h = three();
    let mut copy = h.components[h.at("-K1")].clone();
    (copy.id, copy.name, copy.placements) = (9000, "-K1 (2)".into(), vec![(9001, [80.0, 0.0, 0.0])]);
    h.components.push(copy);
    run(&mut h, "devices", json!({})).unwrap();
    assert!(table(&h).contains(&("-K1".to_string(), "on 2 parts: -K1, -K1 (2)".to_string())));
    assert!(words(&h).starts_with("2 of 3 linked -K1 is in 3D more than once"), "{}", words(&h));
    run(&mut h, "goto", json!({"row": id(1)})).unwrap();
    assert_eq!(h.selection.len(), 2, "both are shown");
    run(&mut h, "assign", json!({"device": "-K1", "component": 9000})).unwrap();
    assert!(table(&h).contains(&("-K1".to_string(), "-K1 (2)".to_string())));
    assert!(words(&h).starts_with("3 of 3 linked Linked -K1"), "{}", words(&h));
}

#[test]
fn a_part_placed_twice_is_not_linked_and_cannot_be_assigned() {
    let mut h = three();
    let at = h.at("-K1");
    h.components[at].placements.push((9001, [80.0, 0.0, 0.0]));
    run(&mut h, "devices", json!({})).unwrap();
    assert!(table(&h).contains(&("-K1".to_string(), "-K1, placed 2 times".to_string())));
    assert!(words(&h).starts_with("2 of 3 linked"));
    assert!(refused(&mut h, "assign", json!({"device": "-K2", "component": "-K1"})).contains("in the design 2 times"));
}

#[test]
fn a_part_whose_device_the_export_does_not_hold_has_a_row_and_can_be_unassigned_there() {
    let mut h = three();
    let at = h.at("-K1");
    h.components[at].properties["ecad.device"] = json!(id(77));
    run(&mut h, "devices", json!({})).unwrap();
    let row = rows(&h).into_iter().rfind(|r| !FACES.contains(&r.tag.as_str())).unwrap();
    assert_eq!((row.tag.as_str(), row.part.as_str()), ("(not in the export)", "-K1"));
    assert!(words(&h).contains("1 part carries a device this export does not hold"), "{}", words(&h));
    run(&mut h, "goto", json!({"row": row.id})).unwrap();
    assert_eq!(h.selection.len(), 1);
    assert!(refused(&mut h, "assign", json!({"row": row.id, "component": "-K2"})).contains("pick the device it should be"));
    assert!(said(&mut h, "unassign", json!({"row": row.id})).contains("Unassigned `-K1`"));
    assert_eq!(table(&h).len(), 3);
    assert!(refused(&mut h, "unassign", json!({"row": row.id})).contains("press Refresh"));
}

#[test]
fn what_cannot_be_assigned_is_refused_in_words() {
    let mut h = three();
    own_part(&mut h, "My relay");
    let device = || json!({"device": "-K1"});
    assert!(refused(&mut h, "assign", device()).contains("nothing is selected in 3D"));
    assert!(refused(&mut h, "assign", json!({})).contains("no device is picked"));
    assert!(refused(&mut h, "assign", json!({"device": "-K99"})).contains("`-K99` is no device"));
    assert!(refused(&mut h, "assign", json!({"device": "-K1", "component": "Nothing"})).contains("no component"));
    pick(&mut h, &["My relay", "-K2"]);
    assert!(refused(&mut h, "assign", device()).contains("2 parts are selected (`My relay`, `-K2`)"));
    pick(&mut h, &["Mounting plate"]);
    assert!(refused(&mut h, "assign", device()).contains("is the mounting plate, not a device"));
    h.selection = vec![json!({"kind": "body", "component": {"id": 0}})];
    assert!(refused(&mut h, "assign", device()).contains("in no component"));
    // Two faces of one part are one part.
    pick(&mut h, &["My relay", "My relay"]);
    assert!(said(&mut h, "assign", device()).starts_with("Linked -K1 to `My relay`"));
}

#[test]
fn a_body_stands_for_the_device_it_lies_in_or_the_linked_design_it_came_from() {
    let mut h = three();
    let block = h.corners("-K2");
    h.insert_model("-K2", "Maker's model", block);
    pick(&mut h, &["Maker's model"]);
    assert!(said(&mut h, "assign", json!({"device": "-K2"})).contains("is `-K2` already"));
    // In a holder that is no device, the piece picked is taken, and the message names the holder.
    let holder = own_part(&mut h, "Relay and socket");
    h.insert_model("Relay and socket", "Socket", block);
    pick(&mut h, &["Socket"]);
    let words = said(&mut h, "assign", json!({"device": "-K1"}));
    assert!(words.starts_with("Linked -K1 to `Socket`. It lies inside `Relay and socket`"), "{words}");
    // A piece of a linked design carries nothing of its own.
    let at = h.at("Socket");
    h.components[at].properties = json!({});
    h.components[at].link = Some(holder);
    assert!(said(&mut h, "assign", json!({"device": "-K1"})).starts_with("Linked -K1 to `Relay and socket`"));
}

#[test]
fn a_device_on_the_door_and_one_with_no_tag_are_found_by_id() {
    let mut untagged = door_device(5, [300.0, 500.0], SIZE);
    untagged["tag"] = Value::Null;
    let mut h = Stand::with_files(&[]);
    h.import(&with_devices(vec![untagged]));
    assert_eq!(rows(&h)[0].tag, id(5));
    assert!(said(&mut h, "unassign", json!({"device": id(5)})).starts_with(&format!("Unassigned {}", id(5))));
}

/// The person says how each part is drawn; the plate and the door are plain and the devices detailed until they do.
#[test]
fn the_way_each_part_is_drawn_is_chosen_for_one_row_or_several_and_kept_on_the_part() {
    let mut h = three();
    let drawn = |h: &Stand| rows(h).into_iter().map(|r| (r.tag, r.drawn)).collect::<Vec<_>>();
    let as_made = [("-K1", "Detailed"), ("-K2", "Detailed"), ("-K10", "Detailed"), ("(mounting plate)", "Outline"), ("(door)", "Outline")];
    assert_eq!(drawn(&h), pairs(&as_made));
    let words = said(&mut h, "outline", json!({"panel": "devices", "row": format!("{},{}", id(1), id(10))}));
    assert!(words.contains("draws -K1, -K10 as an outline"), "{words}");
    let plate = rows(&h).into_iter().find(|r| r.tag == "(mounting plate)").unwrap().id;
    said(&mut h, "detailed", json!({"row": plate}));
    let chosen = [("-K1", "Outline"), ("-K2", "Detailed"), ("-K10", "Outline"), ("(mounting plate)", "Detailed"), ("(door)", "Outline")];
    assert_eq!(drawn(&h), pairs(&chosen));
    said(&mut h, "detailed", json!({"device": "-K1"}));
    assert_eq!(drawn(&h)[0].1, "Detailed");
    // It goes with the part, and one with no part has nothing to draw.
    h.delete_component("-K10");
    let words = said(&mut h, "outline", json!({"row": format!("{},{}", id(2), id(10))}));
    assert!(words.contains("draws -K2 as an outline") && words.contains("No 3D part: -K10"), "{words}");
    assert!(refused(&mut h, "outline", json!({"device": "-K10"})).contains("no 3D part"));
}
