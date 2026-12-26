//! The list and assigning by hand and by name, against the stand-in SolidCraft: what the list shows, what assigning and unassigning
//! change and refuse, and that a part assigned by hand is sent.

use ecad_solidcraft_plugin::{Error, execute};
use serde_json::{Value, json};

use crate::built::{assigned, imported};
use crate::common::{door_device, plate_device, with_devices};
use crate::entries::{Stand, press};
use crate::send::Cabinet;

const SIZE: Option<[f64; 3]> = Some([45.0, 90.0, 60.0]);
/// The rows of the cabinet's own parts, which come before the devices.
const CABINET: [&str; 3] = ["Mounting plate", "Door", "Enclosure"];

fn id(n: u32) -> String {
    format!("cmp-{n:032x}")
}

/// Three devices, `-K1` with a description and a part number.
fn panel() -> String {
    let mut first = plate_device(1, [100.0, 300.0], SIZE, 0, false);
    first["description"] = json!("Main contactor");
    first["part"]["manufacturer_part_no"] = json!("LC1D09");
    with_devices(vec![first, plate_device(2, [200.0, 300.0], SIZE, 0, false), plate_device(10, [300.0, 300.0], SIZE, 0, false)])
}

/// The cabinet of [`panel`] with everything assigned.
fn three() -> Stand {
    assigned(&panel())
}

/// A part of the person's own in the design, named `name`, 90 wide and 45 high: a device's size on its side.
fn own_part(h: &mut Stand, name: &str) -> i64 {
    let (lo, _) = h.corners("-K2");
    h.insert_at_top(name, ([lo[0], lo[1], lo[2] - 100.0], [lo[0] + 90.0, lo[1] + 60.0, lo[2] - 55.0]));
    h.components[h.at(name)].id
}

fn run(h: &mut Stand, entry: &str, params: Value) -> Result<Value, Error> {
    execute(h, entry, &params.to_string()).map(|r| serde_json::from_str(&r).unwrap())
}

/// What the button `entry` says, with `row` clicked last; with `None` whatever was clicked before.
fn said(h: &mut Stand, entry: &str, row: Option<&str>) -> String {
    button(h, entry, row).unwrap()["message"].as_str().unwrap().to_string()
}

fn button(h: &mut Stand, entry: &str, row: Option<&str>) -> Result<Value, Error> {
    if let Some(row) = row { press(h, entry, row) } else { run(h, entry, json!({})) }
}

fn refused(h: &mut Stand, entry: &str, row: Option<&str>) -> String {
    let before: Vec<Value> = h.components.iter().map(|c| c.properties.clone()).collect();
    let e = button(h, entry, row).unwrap_err().to_string();
    assert_eq!(before, h.components.iter().map(|c| c.properties.clone()).collect::<Vec<_>>(), "a refusal changes nothing");
    e
}

/// Select components as a click on one of the bodies of each in 3D does.
fn pick(h: &mut Stand, names: &[&str]) {
    h.selection = names.iter().map(|n| json!({"kind": "face", "component": {"id": h.components[h.at(n)].id}})).collect();
}

/// A click on the row `row` of the list, as SolidCraft tells it.
fn click(h: &mut Stand, row: &str) -> String {
    run(h, "goto", json!({"panel": "devices", "event": "select", "row": row})).unwrap()["said"].as_str().unwrap().to_string()
}

/// The list as last filled: each row's tag and 3D part.
fn table(h: &Stand) -> Vec<(String, String)> {
    h.shown.last().unwrap().1.iter().map(|r| (r.tag.clone(), r.part.clone())).collect()
}

/// The part the list has for `tag`.
fn part(h: &Stand, tag: &str) -> String {
    table(h).into_iter().find(|(t, _)| t == tag).unwrap_or_else(|| panic!("no {tag}")).1
}

fn words(h: &Stand) -> String {
    h.shown.last().unwrap().0.join(" ")
}

/// A finished cabinet and the pass over it: a part, its row, Assign, and nothing between two of them.
#[test]
fn the_pass_over_a_finished_cabinet_assigns_each_part_with_one_click_and_one_button() {
    let mut h = imported(&panel());
    let tags = |h: &Stand| table(h).into_iter().map(|(t, _)| t).collect::<Vec<_>>();
    assert_eq!(tags(&h), ["Mounting plate", "Door", "Enclosure", "-K1", "-K2", "-K10"], "-K2 comes before -K10");
    assert!(words(&h).starts_with("0 of 6 assigned."), "{}", words(&h));
    let first = h.shown.last().unwrap().1[3].clone();
    assert_eq!((first.id, first.part_number, first.part), (id(1), "LC1D09".to_string(), "not assigned".to_string()));
    for (n, (row, name)) in [("plate", "Mounting plate"), ("door", "Door"), (id(2).as_str(), "-K2")].into_iter().enumerate() {
        pick(&mut h, &[name]);
        click(&mut h, row);
        // The ribbon's button is given no row.
        said(&mut h, "assign", None);
        assert!(words(&h).starts_with(&format!("{} of 6 assigned.", n + 1)), "{}", words(&h));
    }
    assert_eq!(tags(&h), ["Enclosure", "-K1", "-K10", "Mounting plate", "Door", "-K2"], "what has no part stays on top");
}

/// The next part selected and Assign pressed with no click between must not take the last device from its part.
#[test]
fn a_device_just_assigned_is_not_given_the_next_part_by_a_click_forgotten() {
    let mut h = three();
    own_part(&mut h, "My relay");
    pick(&mut h, &["My relay"]);
    click(&mut h, &id(1));
    said(&mut h, "assign", None);
    // The part -K1 had is assigned to nothing now.
    pick(&mut h, &["-K1"]);
    assert!(refused(&mut h, "assign", None).contains("-K1 was assigned just now"));
    // The other buttons still mean that row.
    assert!(said(&mut h, "outline", None).contains("draws -K1 as an outline"));
    click(&mut h, &id(1));
    assert!(said(&mut h, "assign", None).starts_with("-K1 is `-K1` now."));
}

#[test]
fn assigning_by_name_takes_the_one_component_called_so_and_names_the_rest() {
    let mut h = imported(&panel());
    let name = |h: &mut Stand, old: &str, new: &str| {
        let at = h.at(old);
        h.components[at].name = new.into();
    };
    name(&mut h, "-K1", "-K1:1");
    name(&mut h, "Door", "door");
    name(&mut h, "Enclosure", "Maker 1360");
    // Two that fit, and one whose name only begins so.
    name(&mut h, "-K10", "-K2:1");
    own_part(&mut h, "-K100");
    let r = run(&mut h, "assign-by-name", json!({})).unwrap();
    assert_eq!(r["assigned"], json!(["Mounting plate", "Door", "-K1"]));
    assert_eq!((&r["no_component"], &r["several"]), (&json!(["Enclosure", "-K10"]), &json!(["-K2"])));
    let message = r["message"].as_str().unwrap();
    assert!(message.contains("No component has the name of Enclosure, -K10.") && message.contains("assign it by hand"), "{message}");
    // What is assigned stays, whatever else is called so by now.
    own_part(&mut h, "-K1");
    let r = run(&mut h, "assign-by-name", json!({})).unwrap();
    assert_eq!((&r["changed"], part(&h, "-K1")), (&json!(false), "-K1:1".to_string()));
}

#[test]
fn devices_with_no_part_come_first_and_the_reply_says_the_same_as_the_list() {
    let mut h = three();
    h.delete_component("-K10");
    let reply = run(&mut h, "refresh", json!({})).unwrap();
    assert_eq!(table(&h)[0], ("-K10".to_string(), "not assigned".to_string()));
    assert_eq!((words(&h).as_str(), &reply["said"]), ("5 of 6 assigned. Select a part, its row, Assign", &json!("5 of 6 assigned.")));
    let of = |list: &str| reply[list].as_array().unwrap().iter().map(|d| (d["tag"].clone(), d["assigned"].clone())).collect::<Vec<_>>();
    assert_eq!(of("cabinet"), CABINET.map(|t| (json!(t), json!(true))));
    assert_eq!(of("devices"), [("-K1", true), ("-K2", true), ("-K10", false)].map(|(t, a)| (json!(t), json!(a))));
    // A part with nothing in it is still the device's, and said to be empty.
    h.delete_bodies("-K2");
    run(&mut h, "refresh", json!({})).unwrap();
    assert_eq!(part(&h, "-K2"), "-K2 (no body)");
}

/// SolidCraft's budget for the run on opening the workspace is too small to read a cabinet: the list stays as it was.
#[test]
fn a_design_with_no_panel_says_so_and_opening_the_workspace_leaves_the_list_of_one_with_a_panel() {
    let mut h = Stand::default();
    assert!(refused(&mut h, "assign", Some("-K1")).contains("no panel is imported"));
    let mut h = three();
    let (calls, shown) = (h.calls.len(), h.shown.len());
    run(&mut h, "open", json!({"workspace": "ecad"})).unwrap();
    assert_eq!(h.shown.len(), shown);
    assert!(h.calls[calls..].iter().all(|(c, _)| c == "storage.get"));
}

/// To assign, a person selects the part and then clicks the row: that click must not select something else.
#[test]
fn a_click_on_a_row_keeps_a_part_that_can_be_assigned_selected_and_a_double_click_goes() {
    let mut h = three();
    own_part(&mut h, "My relay");
    pick(&mut h, &["My relay"]);
    let kept = h.selection.clone();
    assert!(click(&mut h, &id(1)).contains("`My relay` is selected: press Assign to make it -K1"));
    assert_eq!(h.selection, kept);
    run(&mut h, "goto", json!({"event": "edit", "row": id(1)})).unwrap();
    assert_ne!(h.selection, kept);
    // With a device's part selected, a click goes as well.
    click(&mut h, &id(2));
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
    let words = said(&mut h, "assign", Some(&id(1)));
    assert_eq!(words, "-K1 is `My relay` now. `-K1` is not assigned any more.");
    assert_eq!([h.corners("My relay"), h.corners("-K1")], bodies);
    assert_eq!((&h.components[at].manufacturer_part_no, h.components[at].id), (&json!("MINE-1"), own));
    assert_eq!(h.components[old].properties, json!({}));
    let p = &h.components[at].properties;
    assert_eq!((&p["ecad.role"], &p["ecad.device"]), (&json!("device"), &json!(id(1))));
    assert_eq!(part(&h, "-K1"), "My relay");
    // The same again changes nothing, and says so.
    assert!(said(&mut h, "assign", Some("-K1")).contains("is `My relay` already"));
}

#[test]
fn a_part_assigned_by_hand_is_sent_with_its_own_size_and_where_it_is_moved_to() {
    let mut h = three();
    own_part(&mut h, "My relay");
    let at = h.at("My relay");
    pick(&mut h, &["My relay"]);
    said(&mut h, "assign", Some("-K1"));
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

/// A square part, or one of a device with no size, says nothing of its turn: it has the one ECAD has.
#[test]
fn a_part_that_cannot_show_its_turn_keeps_ecads() {
    for size in [Some([60.0, 60.0, 40.0]), None] {
        let mut c = Cabinet::holding(assigned(&with_devices(vec![plate_device(1, [100.0, 300.0], size, 90, false)])));
        c.send();
        assert_eq!(c.file()["devices"][0]["placement"]["turn"], 90, "{size:?}");
    }
}

#[test]
fn unassigning_takes_the_link_off_and_changes_no_shape() {
    let mut h = three();
    let at = h.at("-K1");
    let before = h.corners("-K1");
    click(&mut h, &id(1));
    assert_eq!(said(&mut h, "unassign", None), "-K1 has no part now. `-K1` keeps its shape and name.");
    assert_eq!((h.corners("-K1"), &h.components[at].properties), (before, &json!({})));
    assert_eq!(table(&h)[0], ("-K1".to_string(), "not assigned".to_string()));
    assert!(said(&mut h, "unassign", Some("-K1")).contains("nothing to unassign"));
}

/// The plate, the door and the enclosure are assigned as a device is, and one part is one of them.
#[test]
fn a_part_that_was_something_else_leaves_that_without_and_says_so() {
    let mut h = three();
    pick(&mut h, &["-K2"]);
    let words = said(&mut h, "assign", Some("-K1"));
    assert!(words.contains("It was -K2, which has no part now."), "{words}");
    assert_eq!((part(&h, "-K2"), part(&h, "-K1")), ("not assigned".to_string(), "-K2".to_string()));
    pick(&mut h, &["Mounting plate"]);
    assert!(said(&mut h, "assign", Some("Enclosure")).contains("It was Mounting plate, which has no part now."));
    assert_eq!((part(&h, "Mounting plate"), part(&h, "Enclosure")), ("not assigned".to_string(), "Mounting plate".to_string()));
}

/// A component pasted as a new one keeps the properties of the one it was copied from.
#[test]
fn a_device_on_two_parts_is_named_and_assigning_the_right_one_settles_it() {
    let mut h = three();
    let mut copy = h.components[h.at("-K1")].clone();
    (copy.id, copy.name, copy.placements) = (9000, "-K1 (2)".into(), vec![(9001, [80.0, 0.0, 0.0])]);
    h.components.push(copy);
    run(&mut h, "refresh", json!({})).unwrap();
    assert_eq!(part(&h, "-K1"), "on 2 parts: -K1, -K1 (2)");
    assert!(h.said.last().unwrap().starts_with("5 of 6 assigned. -K1 is in 3D more than once"), "{}", words(&h));
    click(&mut h, &id(1));
    assert_eq!(h.selection.len(), 2, "both are shown");
    // Selecting one of them and clicking the row again keeps that one selected.
    pick(&mut h, &["-K1 (2)"]);
    click(&mut h, &id(1));
    assert_eq!(h.selection.len(), 1);
    said(&mut h, "assign", None);
    assert_eq!(part(&h, "-K1"), "-K1 (2)");
    assert_eq!(words(&h), "6 of 6 assigned. Next: Send to ECADCraft");
}

#[test]
fn a_part_placed_twice_is_not_assigned_and_cannot_be() {
    let mut h = three();
    let at = h.at("-K1");
    h.components[at].placements.push((9001, [80.0, 0.0, 0.0]));
    run(&mut h, "refresh", json!({})).unwrap();
    assert_eq!(part(&h, "-K1"), "-K1, placed 2 times");
    assert!(words(&h).starts_with("5 of 6 assigned."));
    assert!(
        {
            pick(&mut h, &["-K1"]);
            refused(&mut h, "assign", Some("-K2"))
        }
        .contains("in the design 2 times")
    );
}

#[test]
fn a_part_that_is_nothing_of_this_export_has_a_row_and_can_be_unassigned_there() {
    let mut h = three();
    let (device, plate) = (h.at("-K1"), h.at("Mounting plate"));
    h.components[device].properties["ecad.device"] = json!(id(77));
    h.components[plate].properties["ecad.enclosure"] = json!("enc-00000000000000000000000000000099");
    run(&mut h, "refresh", json!({})).unwrap();
    assert_eq!((part(&h, "(not in the export)"), part(&h, "(of another cabinet)")), ("-K1".to_string(), "Mounting plate".to_string()));
    assert!(h.said.last().unwrap().contains("2 parts are assigned to nothing of this export"), "{:?}", h.said);
    assert!(words(&h).ends_with("Not in the export: 2"), "{}", words(&h));
    let row = h.shown.last().unwrap().1.iter().find(|r| r.tag == "(not in the export)").unwrap().id.clone();
    click(&mut h, &row);
    assert_eq!(h.selection.len(), 1);
    pick(&mut h, &["-K2"]);
    assert!(refused(&mut h, "assign", Some(&row)).contains("click the device it should be"));
    assert!(said(&mut h, "unassign", Some(&row)).contains("`-K1` is assigned to nothing now"));
    assert!(table(&h).iter().all(|(t, _)| t != "(not in the export)"));
    // The other one can be given to a device: its own row goes to it, and another row keeps it selected for Assign.
    let stray = h.shown.last().unwrap().1.iter().find(|r| r.tag == "(of another cabinet)").unwrap().id.clone();
    pick(&mut h, &["Mounting plate"]);
    assert!(!click(&mut h, &stray).contains("press Assign"));
    assert!(click(&mut h, "plate").contains("`Mounting plate` is selected: press Assign to make it Mounting plate"));
    said(&mut h, "assign", None);
    assert_eq!(part(&h, "Mounting plate"), "Mounting plate");
    assert!(refused(&mut h, "unassign", Some(&row)).contains("press Refresh"));
}

#[test]
fn what_cannot_be_assigned_is_refused_in_words() {
    let mut h = three();
    own_part(&mut h, "My relay");
    let device = Some("-K1");
    assert!(refused(&mut h, "assign", None).contains("no device is picked"));
    assert!(refused(&mut h, "assign", device).contains("nothing is selected in 3D"));
    assert!(refused(&mut h, "assign", Some("-K99")).contains("`-K99` is no device"));
    pick(&mut h, &["My relay", "-K2"]);
    assert!(refused(&mut h, "assign", device).contains("2 parts are selected (`My relay`, `-K2`)"));
    // The folder of the rails and trunking, and what is in it.
    for name in ["Rails and trunking", "Rail 2"] {
        pick(&mut h, &[name]);
        assert!(refused(&mut h, "assign", device).contains("holds the rails and trunking"), "{name}");
    }
    h.selection = vec![json!({"kind": "body", "component": {"id": 0}})];
    assert!(refused(&mut h, "assign", device).contains("in no component"));
    // Two faces of one part are one part.
    pick(&mut h, &["My relay", "My relay"]);
    assert!(said(&mut h, "assign", device).starts_with("-K1 is `My relay` now."));
}

#[test]
fn a_body_stands_for_the_device_it_lies_in_or_the_linked_design_it_came_from() {
    let mut h = three();
    let block = h.corners("-K2");
    h.insert_model("-K2", "Maker's model", block);
    pick(&mut h, &["Maker's model"]);
    assert!(said(&mut h, "assign", Some("-K2")).contains("is `-K2` already"));
    // In a holder that is no device, the piece picked is taken, and the message names the holder.
    let holder = own_part(&mut h, "Relay and socket");
    h.insert_model("Relay and socket", "Socket", block);
    pick(&mut h, &["Socket"]);
    let words = said(&mut h, "assign", Some("-K1"));
    assert!(words.starts_with("-K1 is `Socket` now. That part lies inside `Relay and socket`"), "{words}");
    // A piece of a linked design carries nothing of its own.
    let at = h.at("Socket");
    h.components[at].properties = json!({});
    h.components[at].link = Some(holder);
    assert!(said(&mut h, "assign", Some("-K1")).starts_with("-K1 is `Relay and socket` now."));
}

/// The whole cabinet may lie in one component, as an assembly that was inserted does: that is no holder to offer.
#[test]
fn an_assembly_with_other_parts_of_the_panel_in_it_is_not_offered_for_a_device() {
    let mut h = three();
    let all = h.add(0, "Cabinet 1");
    own_part(&mut h, "My relay");
    h.components.iter_mut().filter(|c| c.parent == 0 && c.id != all).for_each(|c| c.parent = all);
    pick(&mut h, &["My relay"]);
    assert_eq!(said(&mut h, "assign", Some("-K1")), "-K1 is `My relay` now. `-K1` is not assigned any more.");
}

#[test]
fn a_device_with_no_tag_is_found_by_its_id() {
    let mut untagged = door_device(5, [300.0, 500.0], SIZE);
    untagged["tag"] = Value::Null;
    let mut h = assigned(&with_devices(vec![untagged]));
    assert!(table(&h).contains(&(id(5), id(5))));
    assert!(said(&mut h, "unassign", Some(&id(5))).starts_with(&format!("{} has no part now.", id(5))));
}

/// The person says how each part is drawn; the plate and the door are plain and the devices detailed until they do.
#[test]
fn the_way_each_part_is_drawn_is_chosen_for_the_row_clicked_and_goes_with_the_device() {
    let mut h = three();
    let drawn = |h: &mut Stand| {
        let r = run(h, "refresh", json!({})).unwrap();
        let all: Vec<Value> = ["cabinet", "devices"].iter().flat_map(|l| r[l].as_array().unwrap().clone()).collect();
        all.iter().map(|d| d["drawn"].as_str().unwrap_or("-").to_string()).collect::<Vec<_>>()
    };
    assert_eq!(drawn(&mut h), ["outline", "outline", "outline", "detailed", "detailed", "detailed"]);
    click(&mut h, &id(1));
    assert!(said(&mut h, "outline", None).contains("draws -K1 as an outline"));
    assert!(click(&mut h, &id(1)).contains("Sent as an outline."));
    click(&mut h, "plate");
    said(&mut h, "detailed", None);
    assert_eq!(drawn(&mut h), ["detailed", "outline", "outline", "outline", "detailed", "detailed"]);
    own_part(&mut h, "My relay");
    pick(&mut h, &["My relay"]);
    said(&mut h, "assign", Some("-K1"));
    assert_eq!(drawn(&mut h)[3], "outline", "the new part is drawn as the old one was");
    assert!(refused(&mut h, "detailed", Some("enclosure")).contains("sent as its size alone"));
    h.delete_component("-K10");
    assert!(refused(&mut h, "outline", Some("-K10")).contains("has no part"));
}
