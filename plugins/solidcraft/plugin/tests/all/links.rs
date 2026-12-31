//! The list and assigning by hand and by name, against the stand-in SolidCraft: what the list shows, what assigning and unassigning
//! change and refuse, and that a part assigned by hand is exported.

use ecad_solidcraft_plugin::list::{NO_HEXAGON, NO_LOCATION, Pane, Row, THIN, code};
use ecad_solidcraft_plugin::{Error, execute};
use serde_json::{Value, json};

use crate::built::{RAILS, TRUNKING, assigned, imported};
use crate::common::{door_device, example_value, fitted_plate, plate_device, sealed, with_devices};
use crate::entries::{Stand, press};
use crate::export::Cabinet;

const SIZE: Option<[f64; 3]> = Some([45.0, 90.0, 60.0]);
/// The rows of the cabinet's own parts, which come before the devices.
const CABINET: [&str; 3] = ["Enclosure", "Door", "Mounting plate"];
/// The person's one button for assigning and unassigning.
const BUTTON: &str = "assign-unassign";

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

/// A click on the row `row`, in Devices.
fn click(h: &mut Stand, row: &str) -> String {
    h.click(Pane::Devices, row).as_str().unwrap().to_string()
}

/// `rows` as they are shown, with `_` for the space in place of a hexagon and `|` between the columns, and nothing for no location.
fn as_shown(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .map(|r| {
            r.cells().join(" | ").replace(NO_HEXAGON, "_").replace(THIN, " ").trim_end_matches(NO_LOCATION).trim_end_matches([' ', '|']).to_string()
        })
        .collect()
}

/// The rows of the devices under the first.
fn table(h: &Stand) -> Vec<String> {
    as_shown(&h.rows()[1..])
}

/// A click on the heading of the group `name`.
fn click_group(h: &mut Stand, name: &str) {
    let is_it = |r: &&Row| matches!(r, Row::Group { name: n, .. } if n == name);
    let row = h.rows().iter().find(is_it).unwrap_or_else(|| panic!("no group {name}")).id();
    h.click(Pane::Devices, &row);
}

/// The names of the parts `tag` has, as Refresh returns them.
fn parts(h: &mut Stand, tag: &str) -> Vec<String> {
    let r = run(h, "refresh", json!({})).unwrap();
    let all = ["cabinet", "devices"].iter().flat_map(|l| r[l].as_array().unwrap().clone()).collect::<Vec<_>>();
    let of = all.iter().find(|d| d["tag"] == tag).unwrap_or_else(|| panic!("no {tag}"));
    of["parts"].as_array().unwrap().iter().map(|p| p["name"].as_str().unwrap().to_string()).collect()
}

/// What was said last.
fn words(h: &Stand) -> &str {
    h.said.last().unwrap()
}

/// A finished cabinet and the pass over it: a part, its row, the button, and nothing between two of them.
#[test]
fn the_pass_over_a_finished_cabinet_assigns_each_part_with_one_click_and_one_button() {
    let mut h = imported(&panel());
    assert_eq!((h.count().as_str(), table(&h)), ("0 of 3", vec!["▸ ○ -K | 0 of 3 | Plate".to_string()]));
    assert_eq!(as_shown(h.cabinet()), ["○ _ Enclosure", "○ _ Door", "○ _ Mounting plate", "○ _ Rails", "○ _ Trunking"]);
    click_group(&mut h, "-K");
    let rows = ["▾ ○ -K | 0 of 3 | Plate", "○ _ -K1 | LC1D09 | Plate", "○ _ -K2 |  | Plate", "○ _ -K10 |  | Plate"];
    assert_eq!(table(&h), rows, "-K2 comes before -K10");
    let first = &h.rows()[2];
    assert_eq!((first.id(), first.indent()), (id(1), 1));
    for (n, (row, name)) in [("plate", "Mounting plate"), ("door", "Door"), (id(2).as_str(), "-K2")].into_iter().enumerate() {
        pick(&mut h, &[name]);
        click(&mut h, row);
        // The ribbon's button is given no row.
        said(&mut h, BUTTON, None);
        assert_eq!(h.count(), format!("{} of 3", n / 2), "of the cabinet none counts");
    }
    let rows = ["▾ ◐ -K | 1 of 3 | Plate", "○ _ -K1 | LC1D09 | Plate", "● ⬢ -K2 |  | Plate", "○ _ -K10 |  | Plate"];
    assert_eq!(table(&h), rows, "each stays where it was, and the group stays open");
    let cabinet = ["○ _ Enclosure", "● ⬡ Door | Door", "● ⬡ Mounting plate | Mounting plate", "○ _ Rails", "○ _ Trunking"];
    assert_eq!(as_shown(h.cabinet()), cabinet);
}

/// The next part selected and the button pressed with no click between must not take the last device from its part.
#[test]
fn a_device_just_assigned_is_not_given_the_next_part_by_a_click_forgotten() {
    let mut h = three();
    own_part(&mut h, "My relay");
    pick(&mut h, &["My relay"]);
    click(&mut h, &id(1));
    said(&mut h, "assign", None);
    // The part -K1 had is assigned to nothing now.
    pick(&mut h, &["-K1"]);
    assert!(refused(&mut h, "assign", None).contains("-K1 was dealt with just now"));
    // The other buttons still mean that row.
    assert!(said(&mut h, "detail-outline", None).contains("draws -K1 as an outline"));
    click(&mut h, &id(1));
    assert!(said(&mut h, "assign", None).starts_with("-K1 assigned to `-K1`."));
}

/// The part selected is the row's own, as a click on the row leaves it, or nothing is: the button takes it off. Another part: that one is assigned.
#[test]
fn the_one_button_unassigns_the_rows_own_part_and_assigns_any_other() {
    let mut h = three();
    own_part(&mut h, "My relay");
    let relay = h.corners("My relay");
    click(&mut h, &id(1));
    assert_eq!(said(&mut h, BUTTON, None), "-K1 unassigned. `-K1` stays as it was in 3D.");
    assert_eq!((parts(&mut h, "-K1"), h.count()), (vec![], "2 of 3".to_string()));
    // With nothing selected in 3D.
    click(&mut h, &id(2));
    h.selection.clear();
    assert!(said(&mut h, BUTTON, None).starts_with("-K2 unassigned."));
    // Another part takes the place of the one it had, chosen before the click on the row or after it.
    pick(&mut h, &["My relay"]);
    click(&mut h, &id(10));
    assert_eq!(said(&mut h, BUTTON, None), "-K10 assigned to `My relay`. `-K10` is not assigned any more.");
    click(&mut h, "door");
    pick(&mut h, &["-K10"]);
    assert_eq!(said(&mut h, BUTTON, None), "Door assigned to `-K10`. `Door` is not assigned any more.");
    assert_eq!((parts(&mut h, "-K10"), h.corners("My relay")), (vec!["My relay".to_string()], relay));
}

#[test]
fn the_one_button_with_nothing_to_go_by_says_what_to_do() {
    let mut h = imported(&panel());
    assert!(refused(&mut h, BUTTON, None).contains("click one in the list first"));
    assert!(click(&mut h, &id(1)).contains("Select the part in 3D, click -K1 and press Assign/Unassign"));
    let before: Vec<Value> = h.components.iter().map(|c| c.properties.clone()).collect();
    let reply = button(&mut h, BUTTON, None).unwrap();
    assert_eq!((&reply["done"], &reply["changed"]), (&json!(false), &json!(false)));
    assert!(reply["reason"].as_str().unwrap().contains("nothing is selected in 3D: select the part that is -K1"), "{reply}");
    assert!(reply["message"].as_str().unwrap().starts_with("Nothing is selected in 3D"));
    assert_eq!(json!(words(&h)), reply["message"]);
    click(&mut h, "rails");
    let reply = button(&mut h, BUTTON, None).unwrap();
    assert!(reply["done"] == false && reply["reason"].as_str().unwrap().contains("select each component that holds rails"), "{reply}");
    assert_eq!(before, h.components.iter().map(|c| c.properties.clone()).collect::<Vec<_>>());
    click(&mut h, &id(1));
    pick(&mut h, &["-K1", "-K2"]);
    assert!(refused(&mut h, BUTTON, None).contains("2 parts are selected"));
    // The refusals are no use of the row: with its part selected the button still means it.
    pick(&mut h, &["-K1"]);
    assert_eq!(said(&mut h, BUTTON, None), "-K1 assigned to `-K1`.");
}

/// Pressed again and again with no click between, the button takes the same part off and puts it back.
#[test]
fn each_further_press_takes_the_same_part_off_and_puts_it_back() {
    let mut h = three();
    click(&mut h, &id(1));
    for with_nothing_selected in [false, true] {
        if with_nothing_selected {
            h.selection.clear();
        }
        for _ in 0..2 {
            assert_eq!(said(&mut h, BUTTON, None), "-K1 unassigned. `-K1` stays as it was in 3D.");
            assert_eq!(parts(&mut h, "-K1"), Vec::<String>::new());
            assert_eq!(said(&mut h, BUTTON, None), "-K1 assigned to `-K1`.");
            assert_eq!(parts(&mut h, "-K1"), ["-K1"]);
        }
    }
}

/// The row was dealt with, and another part is selected since: the person means that one for another row, and forgot the click on it.
#[test]
fn another_part_selected_after_a_press_needs_a_click_on_a_row() {
    let mut h = three();
    own_part(&mut h, "My relay");
    click(&mut h, &id(1));
    for has_part in [false, true] {
        pick(&mut h, &["-K1"]);
        said(&mut h, BUTTON, None);
        let before = parts(&mut h, "-K1");
        assert_eq!(before.len(), usize::from(has_part));
        for other in ["My relay", "-K2"] {
            pick(&mut h, &[other]);
            for entry in [BUTTON, "assign"] {
                assert!(refused(&mut h, entry, None).contains("-K1 was dealt with just now: click it again"), "{entry} with {other}");
            }
        }
        assert_eq!((parts(&mut h, "-K1"), parts(&mut h, "-K2")), (before, vec!["-K2".to_string()]));
    }
    pick(&mut h, &["My relay"]);
    click(&mut h, &id(1));
    assert!(said(&mut h, BUTTON, None).starts_with("-K1 assigned to `My relay`."));
}

/// The part just unassigned is still selected and free, which is how a part chosen for the next row looks too.
#[test]
fn a_part_just_unassigned_is_not_put_on_the_next_device_clicked_that_has_its_own() {
    let mut h = three();
    click(&mut h, &id(1));
    said(&mut h, BUTTON, None);
    let its = |h: &Stand, name: &str| json!(h.components[h.at(name)].id);
    assert_eq!(h.selection[0]["component"]["id"], its(&h, "-K1"));
    click(&mut h, &id(2));
    assert_eq!(h.selection[0]["component"]["id"], its(&h, "-K2"), "the click goes to the row's own part");
    assert!(said(&mut h, BUTTON, None).starts_with("-K2 unassigned."));
    assert_eq!((parts(&mut h, "-K1"), parts(&mut h, "-K2")), (vec![], vec![]));
    // Selected by hand after that it is a choice like any other.
    click(&mut h, &id(10));
    pick(&mut h, &["-K1"]);
    assert!(click(&mut h, &id(10)).contains("`-K1` is selected: press Assign/Unassign to make it -K10"));
    assert!(said(&mut h, BUTTON, None).starts_with("-K10 assigned to `-K1`."));
}

/// A device's part that is still selected from its own row, or from being assigned, is not taken from it by the press for another row.
#[test]
fn a_part_still_selected_from_another_device_is_not_taken_from_that() {
    let mut h = three();
    h.delete_component("-K10");
    click(&mut h, &id(1));
    click(&mut h, &id(10));
    let why = refused(&mut h, BUTTON, None);
    assert!(why.contains("`-K1` is the part of -K1") && why.contains("select the part that is -K10, or unassign -K1 first"), "{why}");
    own_part(&mut h, "My relay");
    pick(&mut h, &["My relay"]);
    click(&mut h, &id(2));
    said(&mut h, BUTTON, None);
    click(&mut h, &id(10));
    assert!(refused(&mut h, BUTTON, None).contains("`My relay` is the part of -K2"));
    pick(&mut h, &["-K2"]);
    assert_eq!(said(&mut h, BUTTON, None), "-K10 assigned to `-K2`.");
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
    let r = run(&mut h, "auto-assign", json!({})).unwrap();
    assert_eq!(r["assigned"], json!(["Door", "Mounting plate", "-K1"]));
    assert_eq!((&r["no_component"], &r["several"]), (&json!(["Enclosure", "-K10"]), &json!(["-K2"])));
    let message = r["message"].as_str().unwrap();
    assert!(message.contains("No component has the name of Enclosure, -K10.") && message.contains("assign it by hand"), "{message}");
    // What is assigned stays, whatever else is called so by now.
    own_part(&mut h, "-K1");
    let r = run(&mut h, "auto-assign", json!({})).unwrap();
    assert_eq!((&r["changed"], parts(&mut h, "-K1")), (&json!(false), vec!["-K1:1".to_string()]));
}

#[test]
fn the_reply_says_the_same_as_the_list() {
    let mut h = three();
    h.delete_component("-K10");
    let reply = run(&mut h, "refresh", json!({})).unwrap();
    assert_eq!(table(&h), ["▸ ◐ -K | 2 of 3 | Plate"]);
    assert_eq!((h.count().as_str(), &reply["said"]), ("2 of 3", &json!("2 of 3 devices assigned.")));
    let of = |list: &str| reply[list].as_array().unwrap().iter().map(|d| (d["tag"].clone(), d["assigned"].clone())).collect::<Vec<_>>();
    assert_eq!(of("cabinet"), CABINET.map(|t| (json!(t), json!(true))));
    assert_eq!(of("devices"), [("-K1", true), ("-K2", true), ("-K10", false)].map(|(t, a)| (json!(t), json!(a))));
    // A part with nothing in it is still the device's, and said to be empty.
    h.delete_bodies("-K2");
    click_group(&mut h, "-K");
    assert!(table(&h).contains(&"◐ ⬢ -K2 |  | Plate".to_string()) && h.count() == "2 of 3", "{:?}", table(&h));
    assert!(click(&mut h, &id(2)).contains("has no body yet"));
}

#[test]
fn a_design_with_no_panel_says_so() {
    assert!(refused(&mut Stand::default(), "assign", Some("-K1")).contains("no panel is imported"));
}

/// To assign, a person selects the part and then clicks the row: that click must not select something else.
#[test]
fn a_click_on_a_row_keeps_a_part_that_can_be_assigned_selected_and_a_double_click_goes() {
    let mut h = three();
    own_part(&mut h, "My relay");
    pick(&mut h, &["My relay"]);
    let kept = h.selection.clone();
    assert!(click(&mut h, &id(1)).contains("`My relay` is selected: press Assign/Unassign to make it -K1"));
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
    assert_eq!(words, "-K1 assigned to `My relay`. `-K1` is not assigned any more.");
    assert_eq!([h.corners("My relay"), h.corners("-K1")], bodies);
    assert_eq!((&h.components[at].manufacturer_part_no, h.components[at].id), (&json!("MINE-1"), own));
    assert_eq!(h.components[old].properties, json!({}));
    let p = &h.components[at].properties;
    assert_eq!((&p["ecad.role"], &p["ecad.device"]), (&json!("device"), &json!(id(1))));
    assert_eq!(parts(&mut h, "-K1"), ["My relay"]);
    // The same again changes nothing, and says so.
    assert!(said(&mut h, "assign", Some("-K1")).contains("is `My relay` already"));
}

#[test]
fn a_part_assigned_by_hand_is_exported_with_its_own_size_and_where_it_is_moved_to() {
    let mut h = three();
    own_part(&mut h, "My relay");
    let at = h.at("My relay");
    pick(&mut h, &["My relay"]);
    said(&mut h, "assign", Some("-K1"));
    let mut c = Cabinet::holding(h);
    let device = |c: &mut Cabinet| {
        c.export();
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
        c.export();
        assert_eq!(c.file()["devices"][0]["placement"]["turn"], 90, "{size:?}");
    }
}

#[test]
fn unassigning_takes_the_link_off_and_changes_no_shape() {
    let mut h = three();
    let at = h.at("-K1");
    let before = h.corners("-K1");
    click(&mut h, &id(1));
    assert_eq!(said(&mut h, "unassign", None), "-K1 unassigned. `-K1` stays as it was in 3D.");
    assert_eq!((h.corners("-K1"), &h.components[at].properties), (before, &json!({})));
    assert!(table(&h).contains(&"○ _ -K1 | LC1D09 | Plate".to_string()), "a click opens the group: {:?}", table(&h));
    assert!(said(&mut h, "unassign", Some("-K1")).contains("nothing to unassign"));
}

/// The enclosure, the door and the plate are assigned as a device is, and one part is one of them.
#[test]
fn a_part_that_was_something_else_leaves_that_without_and_says_so() {
    let mut h = three();
    pick(&mut h, &["-K2"]);
    let words = said(&mut h, "assign", Some("-K1"));
    assert!(words.contains("It was -K2, which has no part now."), "{words}");
    assert_eq!((parts(&mut h, "-K2"), parts(&mut h, "-K1")), (vec![], vec!["-K2".to_string()]));
    pick(&mut h, &["Mounting plate"]);
    assert!(said(&mut h, "assign", Some("Enclosure")).contains("It was Mounting plate, which has no part now."));
    assert_eq!((parts(&mut h, "Mounting plate"), parts(&mut h, "Enclosure")), (vec![], vec!["Mounting plate".to_string()]));
}

/// A component pasted as a new one keeps the properties of the one it was copied from.
#[test]
fn a_device_on_two_parts_is_named_and_assigning_the_right_one_settles_it() {
    let mut h = three();
    let mut copy = h.components[h.at("-K1")].clone();
    (copy.id, copy.name, copy.placements) = (9000, "-K1 (2)".into(), vec![(9001, [80.0, 0.0, 0.0])]);
    h.components.push(copy);
    run(&mut h, "refresh", json!({})).unwrap();
    assert_eq!(table(&h)[0], "▸ ◐ -K | 2 of 3 | Plate");
    assert!(h.said.last().unwrap().starts_with("2 of 3 devices assigned. -K1 is in 3D more than once"), "{}", words(&h));
    let said_of = click(&mut h, &id(1));
    assert!(said_of.contains("It is on 2 parts, `-K1`, `-K1 (2)`: select the right one and press Assign/Unassign."), "{said_of}");
    assert!(words(&h).contains("It is on 2 parts") && table(&h)[1] == "◐ _ -K1 | LC1D09 | Plate", "{} {:?}", words(&h), table(&h));
    assert_eq!(h.selection.len(), 2, "both are shown");
    // Selecting one of them and clicking the row again keeps that one selected.
    pick(&mut h, &["-K1 (2)"]);
    click(&mut h, &id(1));
    assert_eq!(h.selection.len(), 1);
    said(&mut h, "assign", None);
    assert_eq!((h.count().as_str(), parts(&mut h, "-K1")), ("3 of 3", vec!["-K1 (2)".to_string()]));
}

#[test]
fn a_part_placed_twice_is_not_assigned_and_cannot_be() {
    let mut h = three();
    let at = h.at("-K1");
    h.components[at].placements.push((9001, [80.0, 0.0, 0.0]));
    run(&mut h, "refresh", json!({})).unwrap();
    assert_eq!((h.count().as_str(), table(&h)[0].as_str()), ("2 of 3", "▸ ◐ -K | 2 of 3 | Plate"));
    assert!(click(&mut h, &id(1)).contains("`-K1` is in the design 2 times"));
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
    assert_eq!(table(&h).last().unwrap(), "▸ ◐ Not in export | 0 of 2");
    click_group(&mut h, "Not in export");
    let row_of = |h: &Stand, part: &str| h.rows().iter().find(|r| matches!(r, Row::Stray { name, .. } if name == part)).map(Row::id);
    assert!(h.said.last().unwrap().contains("2 parts are assigned to nothing of this export"), "{:?}", h.said);
    let row = row_of(&h, "-K1").unwrap();
    click(&mut h, &row);
    assert_eq!(h.selection.len(), 1);
    pick(&mut h, &["-K2"]);
    assert!(refused(&mut h, "assign", Some(&row)).contains("click the device it should be"));
    assert!(said(&mut h, "unassign", Some(&row)).contains("`-K1` unassigned"));
    assert_eq!(row_of(&h, "-K1"), None);
    // The other one can be given to a device: its own row goes to it, and another row keeps it selected for Assign.
    let stray = row_of(&h, "Mounting plate").unwrap();
    pick(&mut h, &["Mounting plate"]);
    assert!(!click(&mut h, &stray).contains("press Assign/Unassign"));
    assert!(click(&mut h, "plate").contains("`Mounting plate` is selected: press Assign/Unassign to make it Mounting plate"));
    said(&mut h, "assign", None);
    assert_eq!(parts(&mut h, "Mounting plate"), ["Mounting plate"]);
    assert!(refused(&mut h, "unassign", Some(&row)).contains("press Import/Refresh"));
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
    // What holds rails or trunking, and a model placed in it.
    let block = h.corners(RAILS);
    h.insert_model(RAILS, "Clip", block);
    for (name, row) in [(RAILS, "Rails"), (TRUNKING, "Trunking"), ("Clip", "Rails")] {
        pick(&mut h, &[name]);
        assert!(refused(&mut h, "assign", device).contains(&format!("which is assigned as {row}")), "{name}");
    }
    h.selection = vec![json!({"kind": "body", "component": {"id": 0}})];
    assert!(refused(&mut h, "assign", device).contains("make a component of it"));
    // Two faces of one part are one part.
    pick(&mut h, &["My relay", "My relay"]);
    assert!(said(&mut h, "assign", device).starts_with("-K1 assigned to `My relay`."));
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
    assert!(words.starts_with("-K1 assigned to `Socket`. That part lies inside `Relay and socket`"), "{words}");
    // A piece of a linked design carries nothing of its own.
    let at = h.at("Socket");
    h.components[at].properties = json!({});
    h.components[at].link = Some(holder);
    assert!(said(&mut h, "assign", Some("-K1")).starts_with("-K1 assigned to `Relay and socket`."));
}

/// The whole cabinet may lie in one component, as an assembly that was inserted does: that is no holder to offer.
#[test]
fn an_assembly_with_other_parts_of_the_panel_in_it_is_not_offered_for_a_device() {
    let mut h = three();
    let all = h.add(0, "Cabinet 1");
    own_part(&mut h, "My relay");
    h.components.iter_mut().filter(|c| c.parent == 0 && c.id != all).for_each(|c| c.parent = all);
    pick(&mut h, &["My relay"]);
    assert_eq!(said(&mut h, "assign", Some("-K1")), "-K1 assigned to `My relay`. `-K1` is not assigned any more.");
}

/// The fitted plates come after the rails and the trunking, one row each, and are assigned as the door is.
#[test]
fn each_fitted_plate_has_a_row_of_its_own_in_the_cabinet() {
    let mut x = example_value();
    let plate = |n: u32, usage: &str| fitted_plate(n, usage, "bottom-outside", [150.0 * f64::from(n - 0x5f), 120.0], [100.0, 100.0]);
    x["fitted_plates"] = json!([plate(0x60, "gland"), plate(0x61, "connector"), plate(0x62, "gland")]);
    let mut h = imported(&sealed(x));
    let own = |h: &Stand| as_shown(&h.cabinet()[5..]);
    assert_eq!(own(&h), ["○ _ Gland 1 |  | Bottom out", "○ _ Conn. 1 |  | Bottom out", "○ _ Gland 2 |  | Bottom out"]);
    let of = |n: u32| format!("pni-{n:032x}");
    pick(&mut h, &["Gland plate 2"]);
    let words = click(&mut h, &of(0x62));
    assert!(words.contains("Gland plate 2") && words.contains("Located on the outside of the bottom"), "{words}");
    said(&mut h, BUTTON, None);
    assert!(own(&h)[2].starts_with("● ") && own(&h)[2].ends_with("Gland 2 | Gland plate 2 | Bottom out"), "{:?}", own(&h));
    let c = &h.components[h.at("Gland plate 2")];
    assert_eq!((&c.properties["ecad.role"], &c.properties["ecad.plate"]), (&json!("fitted-plate"), &json!(of(0x62))));
    // It is named in full, and there is nothing of it to draw.
    let count = run(&mut h, "refresh", json!({})).unwrap()["said"].to_string();
    assert!(count.contains("Gland plate 1, Connector plate 1") && !count.contains("Gland plate 2"), "{count}");
    for (entry, why) in [("detail-outline", "nothing to draw"), ("make-box", "has a part")] {
        let words = press(&mut h, entry, &of(0x62)).unwrap_err().to_string();
        assert!(words.contains(why), "{entry}: {words}");
    }
    // By their names, as all else.
    run(&mut h, "auto-assign", json!({})).unwrap();
    assert!(own(&h).iter().all(|r| r.starts_with("● ")), "{:?}", own(&h));
    press(&mut h, "unassign", &of(0x62)).unwrap();
    assert!(h.components[h.at("Gland plate 2")].properties["ecad.plate"].is_null());
}

#[test]
fn a_device_with_no_tag_is_found_by_its_id() {
    let mut untagged = door_device(5, [300.0, 500.0], SIZE);
    untagged["tag"] = Value::Null;
    let mut h = assigned(&with_devices(vec![untagged]));
    click_group(&mut h, "Other");
    assert!(table(&h).contains(&format!("● ⬢ {} |  | Door out", id(5))), "{:?}", table(&h));
    assert!(said(&mut h, "unassign", Some(&id(5))).starts_with(&format!("{} unassigned.", id(5))));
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
    assert_eq!(drawn(&mut h), ["-", "outline", "outline", "detailed", "detailed", "detailed"]);
    click(&mut h, &id(1));
    assert!(said(&mut h, "detail-outline", None).contains("draws -K1 as an outline"));
    assert!(words(&h).contains("draws -K1 as an outline"));
    assert!(table(&h).contains(&"● ⬡ -K1 | LC1D09 | Plate".to_string()), "{:?}", table(&h));
    assert!(click(&mut h, &id(1)).contains("Exported as an outline."));
    click(&mut h, "plate");
    said(&mut h, "detail-outline", None);
    assert_eq!(as_shown(h.cabinet())[2], "● ⬢ Mounting plate | Mounting plate");
    assert_eq!(drawn(&mut h), ["-", "outline", "detailed", "outline", "detailed", "detailed"]);
    // An agent says which, and saying it twice changes nothing more.
    for _ in 0..2 {
        assert_eq!(run(&mut h, "draw-as", json!({"as": "outline"})).unwrap()["drawn"], "outline");
        assert_eq!(drawn(&mut h)[2], "outline");
    }
    assert!(matches!(run(&mut h, "draw-as", json!({})), Err(Error::Invalid { field, .. }) if field == "as"));
    own_part(&mut h, "My relay");
    pick(&mut h, &["My relay"]);
    said(&mut h, "assign", Some("-K1"));
    assert_eq!(drawn(&mut h)[3], "outline", "the new part is drawn as the old one was");
    assert!(refused(&mut h, "detail-outline", Some("enclosure")).contains("exported as its size alone"));
    h.delete_component("-K10");
    assert!(refused(&mut h, "detail-outline", Some("-K10")).contains("has no part"));
}

/// A heading is nothing to assign to: a click on it opens or closes the group and touches neither the design nor what is selected.
#[test]
fn a_click_on_a_heading_opens_or_closes_it_and_leaves_the_design_and_nothing_to_assign_to() {
    let mut h = three();
    own_part(&mut h, "My relay");
    pick(&mut h, &["My relay"]);
    click(&mut h, &id(1));
    let (selected, calls, said) = (h.selection.clone(), h.calls.len(), h.said.len());
    assert_eq!(h.rows().len(), 5, "the group is open");
    // The second click of a double-click is told as another event.
    let closing = h.rows()[1].id();
    run(&mut h, "goto", json!({"event": "edit", "row": closing})).unwrap();
    assert_eq!(h.rows().len(), 5);
    click_group(&mut h, "-K");
    assert_eq!(table(&h), ["▸ ● -K | 3 of 3 | Plate"]);
    assert_eq!((h.selection.clone(), h.said.len()), (selected, said));
    let changing = ["select.set", "browser.visibility", "view.apply", "storage.set", "component.metadata", "drawing.close"];
    assert!(h.calls[calls..].iter().all(|(c, args)| !changing.contains(&c.as_str()) || c == "component.metadata" && args["properties"].is_null()));
    assert!(refused(&mut h, "assign", None).contains("no device is picked"));
    // An agent that names a device sees its row.
    run(&mut h, "goto", json!({"device": "-K1"})).unwrap();
    assert_eq!(h.rows().len(), 5);
}

#[test]
fn a_device_is_grouped_by_the_letter_code_of_its_tag() {
    let codes = [
        ("-K1", "-K"),
        ("=A1+CP1-Q12", "-Q"),
        ("-X10-K1", "-K"),
        ("-2F3", "-F"),
        ("-KM1", "-KM"),
        ("-k4", "-K"),
        ("-7", "Other"),
        ("Pump", "Other"),
        ("", "Other"),
    ];
    for (tag, group) in codes {
        assert_eq!(code(tag), group, "{tag}");
    }
}

/// The person assigns everything in the one panel, so the cabinet's rows are always there, before the devices and told from them.
#[test]
fn the_cabinet_stands_first_under_a_heading_and_never_folds() {
    let mut h = three();
    let shown = |h: &Stand| h.lists().devices.iter().map(|r| (as_shown(std::slice::from_ref(r)).remove(0), r.indent())).collect::<Vec<_>>();
    let before = shown(&h);
    let heading = "● Cabinet | 3 of 3".to_string();
    assert_eq!((&before[0], before[6].0.as_str(), before[6].1), (&(heading, 0), "● All devices | 3 of 3", 0));
    assert!(before[1..6].iter().all(|(_, indent)| *indent == 0), "{before:?}");
    // Neither heading is something to assign, and a click on one folds nothing.
    for row in [0, 6] {
        click(&mut h, &id(1));
        let row = h.lists().devices[row].id();
        let opened = shown(&h);
        assert!(h.click(Pane::Devices, &row).is_null());
        assert_eq!(shown(&h), opened);
        assert!(refused(&mut h, BUTTON, None).contains("click one in the list first"));
    }
}

/// What stands for several has the one location they all have, and else says that it differs. That of the rails is that of their components.
#[test]
fn the_row_of_a_group_has_the_location_its_parts_were_given() {
    let mut h = with_two_of_each();
    for (row, parts) in [("rails", ["Rail A", "Rail B"]), ("trunking", ["Duct A", "Duct B"])] {
        pick(&mut h, &parts);
        said(&mut h, BUTTON, Some(row));
    }
    let locate = |h: &mut Stand, row: &str, side: &str| {
        click(h, row);
        run(h, "location", json!({"location": side})).unwrap();
    };
    let group = |h: &Stand| h.rows().iter().find(|r| matches!(r, Row::Group { .. })).unwrap().cells()[2].clone();
    let of_runs = |h: &Stand| [3, 4].map(|n| h.cabinet()[n].cells()[2].clone());
    assert_eq!((group(&h).as_str(), of_runs(&h)), ("Plate", ["Plate", "Plate"].map(String::from)));
    locate(&mut h, &id(1), "door-inside");
    assert_eq!(group(&h), "various");
    for n in [2, 10] {
        locate(&mut h, &id(n), "door-inside");
    }
    assert_eq!(group(&h), "Door in");
    h.selection.clear();
    locate(&mut h, "rails", "left-inside");
    assert_eq!(of_runs(&h), ["Left in", "Plate"].map(String::from));
    click(&mut h, "rails");
    pick(&mut h, &["Rail B"]);
    run(&mut h, "location", json!({"location": "right-inside"})).unwrap();
    assert_eq!(of_runs(&h), ["various", "Plate"].map(String::from));
}

/// A heading, the cabinet's own parts and a part of nothing here have no location in Devices. In Rails a row has its rail's, or none and says so
/// by its name.
#[test]
fn a_row_of_devices_that_stands_nowhere_itself_says_that_it_has_no_location() {
    let mut h = three();
    click_group(&mut h, "-K");
    let lists = h.lists();
    let has_none = |r: &Row| r.cells()[2] == "- - -";
    assert!(lists.devices.iter().any(|r| matches!(r, Row::Item { .. })));
    for r in &lists.devices {
        let is_located = match r {
            Row::Item { .. } | Row::Group { .. } => true,
            Row::Runs { parts, .. } => *parts > 0,
            _ => false,
        };
        assert_eq!(has_none(r), !is_located, "{r:?}");
    }
    assert!(!lists.rails.iter().any(has_none));
    let stray = Row::Stray { component: 7, name: "Old".into() };
    assert!(has_none(&stray) && !Row::NoRails.cells().contains(&NO_LOCATION.to_string()));
}

/// The only row that stands for nothing. A click cannot be kept from it, and a double-click tells of it twice.
#[test]
fn a_click_on_the_row_that_says_there_are_no_rails_does_nothing() {
    let mut h = three();
    h.delete_component(RAILS);
    click(&mut h, &id(1));
    let none = h.lists().rails[0].id();
    let (calls, shown, notices, kept, selected) = (h.calls.len(), h.shown.len(), h.said.len(), h.kept.clone(), h.selection.clone());
    for event in ["select", "edit"] {
        assert_eq!(run(&mut h, "goto", json!({"panel": "devices", "event": event, "row": none})).unwrap(), json!({}));
    }
    assert_eq!((h.calls.len(), h.shown.len(), h.said.len(), &h.kept, &h.selection), (calls, shown, notices, &kept, &selected));
    assert!(said(&mut h, BUTTON, None).starts_with("-K1 unassigned."), "the buttons still mean the device clicked before");
}

/// The settings of a plugin hold 64 KiB, and a panel 1 MiB.
#[test]
fn a_cabinet_of_hundreds_of_devices_stays_within_what_a_panel_and_the_settings_hold() {
    let devices = (1..=600).map(|n| {
        let mut d = plate_device(n, [100.0, 300.0], SIZE, 0, false);
        d["tag"] = json!(format!("-{}{n}", ["F", "K", "Q", "X"][n as usize % 4]));
        d
    });
    let mut h = imported(&with_devices(devices.collect()));
    assert_eq!(h.rows().len(), 5, "closed, it is all and four codes");
    for group in ["-F", "-K", "-Q", "-X"] {
        click_group(&mut h, group);
    }
    let list = h.rows();
    let bytes: usize = list.iter().map(|r| r.id().len() + r.cells().concat().len() + 90).sum();
    assert!(list.len() == 605 && bytes < 1 << 17, "{} rows, {bytes} bytes", list.len());
    assert!(h.kept.as_ref().unwrap().to_string().len() < 1 << 14);
}

/// What was done last never takes the place of the count.
#[test]
fn the_count_of_the_devices_is_always_in_their_heading() {
    let mut h = three();
    click(&mut h, &id(2));
    assert_eq!(h.count(), "3 of 3");
    said(&mut h, BUTTON, None);
    assert_eq!(h.count(), "2 of 3");
    run(&mut h, "devices", json!({})).unwrap();
    assert_eq!(h.count(), "2 of 3");
    said(&mut h, BUTTON, Some("-K2"));
    click_group(&mut h, "-K");
    assert_eq!(h.count(), "3 of 3");
}

/// Of the cabinet each row names the component it is, and only the devices are counted.
#[test]
fn the_cabinet_counts_for_none_of_the_devices() {
    let mut h = three();
    let rows = [
        "● _ Enclosure | Enclosure",
        "● ⬡ Door | Door",
        "● ⬡ Mounting plate | Mounting plate",
        "● _ Rails | 1 part, 1 rail | Plate",
        "● _ Trunking | 1 part, 1 piece | Plate",
    ];
    assert_eq!(as_shown(h.cabinet()), rows);
    let mut copy = h.components[h.at("Door")].clone();
    (copy.id, copy.name, copy.placements) = (9000, "Door (2)".into(), vec![(9001, [80.0, 0.0, 0.0])]);
    h.components.push(copy);
    h.delete_component("Mounting plate");
    let reply = run(&mut h, "refresh", json!({})).unwrap();
    assert_eq!(as_shown(h.cabinet())[1..3], ["◐ _ Door | 2 parts", "○ _ Mounting plate"]);
    assert_eq!(h.count(), "3 of 3");
    let words = reply["said"].as_str().unwrap();
    assert!(words.starts_with("3 of 3 devices assigned. Not assigned of the cabinet: Mounting plate. Door is in 3D more than once"), "{words}");
}

/// Each table of SolidCraft's keeps its own blue row. The last click counts for the buttons, whichever list it was in.
#[test]
fn after_clicks_in_two_lists_the_last_one_counts_and_is_the_only_blue_row() {
    let mut h = three();
    let rail = h.lists().rails[0].id();
    let device = id(1);
    let clicks = [
        (Pane::Devices, device.as_str(), "● ⬢ -K1"),
        (Pane::Rails, rail.as_str(), "Rail 1"),
        (Pane::Devices, "door", "● ⬡ Door"),
        (Pane::Devices, device.as_str(), "● ⬢ -K1"),
        (Pane::Rails, rail.as_str(), "Rail 1"),
        (Pane::Rails, rail.as_str(), "Rail 1"),
        (Pane::Devices, "trunking", "● \u{2002}\u{2005} Trunking"),
    ];
    for (pane, row, cell) in clicks {
        h.click(pane, row);
        assert_eq!(h.blue_rows(), [(pane, cell.to_string())]);
    }
    // An agent clicks nowhere.
    run(&mut h, "goto", json!({"device": "-K1"})).unwrap();
    assert_eq!(h.blue_rows(), []);

    h.click(Pane::Devices, &device);
    h.click(Pane::Devices, "door");
    assert!(said(&mut h, BUTTON, None).starts_with("Door unassigned."));
    assert!(h.count() == "3 of 3" && parts(&mut h, "Door").is_empty());
}

/// A cabinet as a person draws it: all in one component, the rails in two components and the trunking in two, nothing assigned as either.
fn with_two_of_each() -> Stand {
    let mut h = three();
    for name in [RAILS, TRUNKING] {
        h.delete_component(name);
    }
    let rail = |z: f64| ([20.0, -7.5, z], [460.0, 0.0, z + 35.0]);
    for (name, bodies) in
        [("Rail A", vec![rail(100.0), rail(200.0)]), ("Rail B", vec![rail(300.0)]), ("Duct A", vec![rail(400.0)]), ("Duct B", vec![rail(500.0)])]
    {
        h.add(0, name);
        for (n, corners) in bodies.into_iter().enumerate() {
            let (at, body) = (h.at(name), format!("{name} {n}"));
            h.components[at].bodies.push(body.clone());
            h.bodies.insert(body, corners);
        }
    }
    let all = h.add(0, "cabinet");
    h.components.iter_mut().filter(|c| c.parent == 0 && c.id != all).for_each(|c| c.parent = all);
    run(&mut h, "refresh", json!({})).unwrap();
    h
}

/// The rows of the rails and of the trunking.
fn runs(h: &Stand) -> Vec<String> {
    as_shown(&h.cabinet()[3..])
}

#[test]
fn several_components_become_rails_or_trunking_in_one_press_and_the_rows_say_how_many() {
    let mut h = with_two_of_each();
    let count = h.count();
    assert_eq!(runs(&h), ["○ _ Rails", "○ _ Trunking"]);
    pick(&mut h, &["Rail A", "Rail B"]);
    assert!(click(&mut h, "rails").contains("press Assign/Unassign to have them as Rails"));
    assert_eq!(h.selection.len(), 2, "they stay selected");
    let words = said(&mut h, BUTTON, None);
    assert!(words.starts_with("`Rail A`, `Rail B` are assigned as Rails: each body in them is a rail."), "{words}");
    pick(&mut h, &["Duct A"]);
    said(&mut h, BUTTON, Some("trunking"));
    assert_eq!(runs(&h), ["● _ Rails | 2 parts, 3 rails | Plate", "● _ Trunking | 1 part, 1 piece | Plate"]);
    assert_eq!(h.count(), count, "no number of them is the right one");
    // One more, with one that is assigned already.
    pick(&mut h, &["Duct A", "Duct B"]);
    assert!(said(&mut h, BUTTON, Some("trunking")).starts_with("`Duct B` is assigned as Trunking"));
    assert_eq!(runs(&h)[1], "● _ Trunking | 2 parts, 2 pieces | Plate");
    assert_eq!(h.lists().rails.len(), 3);
}

/// A click on the row selects what it has, so the next press takes that off; one of them selected alone goes alone.
#[test]
fn rails_are_taken_off_by_the_same_button() {
    let mut h = with_two_of_each();
    pick(&mut h, &["Rail A", "Rail B"]);
    said(&mut h, BUTTON, Some("rails"));
    pick(&mut h, &["Rail B"]);
    assert!(said(&mut h, BUTTON, Some("rails")).starts_with("`Rail B` is not assigned as Rails any more."));
    assert_eq!(runs(&h)[0], "● _ Rails | 1 part, 2 rails | Plate");
    said(&mut h, BUTTON, None);
    // What a press took off is no choice for the next click.
    said(&mut h, BUTTON, None);
    assert!(click(&mut h, "rails").contains("`Rail A`"));
    assert_eq!(h.selection.len(), 1);
    said(&mut h, BUTTON, None);
    assert_eq!(runs(&h)[0], "○ _ Rails");

    // An agent says which of the two it wants.
    pick(&mut h, &["Rail A"]);
    said(&mut h, "assign", Some("rails"));
    assert!(said(&mut h, "assign", Some("rails")).contains("assigned as Rails already"));
    h.selection.clear();
    assert!(refused(&mut h, "assign", Some("rails")).contains("nothing is selected"));
    said(&mut h, "unassign", Some("rails"));
    assert_eq!(runs(&h)[0], "○ _ Rails");
}

#[test]
fn what_cannot_be_rails_is_refused_in_words() {
    let mut h = with_two_of_each();
    let kind = |h: &Stand, kind: &str, name: &str| json!({"kind": kind, "component": {"id": h.components[h.at(name)].id}});
    // A body drawn beside the components in the one that holds them all, or in none.
    for loose in [kind(&h, "body", "cabinet"), json!({"kind": "face", "component": {"id": 0}})] {
        h.selection = vec![loose];
        assert!(refused(&mut h, BUTTON, Some("rails")).contains("make a component of it"));
        assert!(refused(&mut h, BUTTON, Some("-K1")).contains("make a component of it"));
    }
    h.selection = vec![kind(&h, "occurrence", "cabinet")];
    assert!(refused(&mut h, BUTTON, Some("rails")).contains("holds other parts of the panel"));
    pick(&mut h, &["Rail A", "-K1"]);
    assert!(refused(&mut h, BUTTON, Some("rails")).contains("`-K1` is assigned as -K1"));
    pick(&mut h, &["Rail A"]);
    said(&mut h, BUTTON, Some("rails"));
    pick(&mut h, &["Rail A"]);
    assert!(refused(&mut h, BUTTON, Some("trunking")).contains("`Rail A` is assigned as Rails"));
    assert!(refused(&mut h, "detail-outline", Some("rails")).contains("nothing to draw"));
    assert!(refused(&mut h, "make-box", Some("rails")).contains("is no device"));
}
