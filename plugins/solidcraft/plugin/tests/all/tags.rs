//! The tags in the 3D view against the stand-in SolidCraft: which device has one and where, what puts them right, and that no other note
//! is touched and nothing is written for nothing.

use ecad_solidcraft_plugin::execute;
use serde_json::{Value, json};

use crate::built::{assigned, imported};
use crate::common::{door_device, plate_device, with_devices};
use crate::entries::Stand;

const SIZE: Option<[f64; 3]> = Some([40.0, 80.0, 60.0]);
/// What changes a design.
const WRITES: [&str; 5] = ["note.add", "note.update", "note.delete", "storage.set", "component.metadata.set"];

/// `-K1` and `-K3` on the plate, `-K2` behind the door.
fn panel() -> String {
    with_devices(vec![
        plate_device(1, [100.0, 300.0], SIZE, 0, false),
        door_device(2, [300.0, 500.0], SIZE),
        plate_device(3, [200.0, 300.0], SIZE, 0, false),
    ])
}

fn run(h: &mut Stand, entry: &str, params: Value) -> Value {
    serde_json::from_str(&execute(h, entry, &params.to_string()).unwrap()).unwrap()
}

/// The commands `entry` changed the design with.
fn writes(h: &mut Stand, entry: &str, params: Value) -> Vec<String> {
    let from = h.calls.len();
    run(h, entry, params);
    h.calls[from..].iter().map(|(c, _)| c.clone()).filter(|c| WRITES.contains(&c.as_str())).collect()
}

fn turn(h: &mut Stand, on: bool) -> Vec<String> {
    writes(h, "show-or-hide", json!({"tags": on}))
}

/// The panel with its devices assigned, which has its tags without being asked.
fn tagged() -> Stand {
    assigned(&panel())
}

/// The same with them turned off.
fn untagged() -> Stand {
    let mut h = tagged();
    turn(&mut h, false);
    h
}

/// Whether they are on, as an agent is told that changes nothing.
fn are_on(h: &mut Stand) -> bool {
    run(h, "show-or-hide", json!({}))["tags"].as_bool().unwrap()
}

/// What each note says, in order.
fn texts(h: &Stand) -> Vec<&str> {
    let mut all: Vec<&str> = h.notes.values().map(|n| n["text"].as_str().unwrap()).collect();
    all.sort_unstable();
    all
}

fn id_of(h: &Stand, text: &str) -> i64 {
    *h.notes.iter().find(|(_, n)| n["text"] == text).unwrap_or_else(|| panic!("no note {text}")).0
}

fn note<'a>(h: &'a Stand, text: &str) -> &'a Value {
    &h.notes[&id_of(h, text)]
}

/// The middle of the front of the part `name`.
fn front_of(h: &Stand, name: &str) -> Value {
    let (lo, hi) = h.corners(name);
    json!([(lo[0] + hi[0]) / 2.0, lo[1], (lo[2] + hi[2]) / 2.0])
}

fn click(h: &mut Stand, tag: &str) {
    run(h, "goto", json!({"event": "select", "row": format!("cmp-{:032x}", tag[2..].parse::<u32>().unwrap())}));
}

#[test]
fn each_assigned_device_has_its_tag_at_the_middle_of_its_front_and_the_cabinet_none() {
    let h = tagged();
    assert_eq!(texts(&h), ["-K1", "-K2", "-K3"]);
    for name in ["-K1", "-K2", "-K3"] {
        assert_eq!(note(&h, name)["anchor"], front_of(&h, name));
    }
}

/// SolidCraft cannot draw the button as pressed, so what became of them is said.
#[test]
fn the_button_turns_them_off_and_on_and_says_which() {
    let mut h = tagged();
    for (is_on, said) in [(false, "Tags off"), (true, "Tags on"), (false, "Tags off")] {
        assert_eq!(run(&mut h, "tags", json!({}))["tags"], is_on);
        assert_eq!((h.notes.len(), are_on(&mut h)), (if is_on { 3 } else { 0 }, is_on));
        assert_eq!((h.status(), h.said.last().unwrap().as_str()), (said, format!("{said}.").as_str()));
    }
}

/// Off is a choice kept in the design, so no other button brings them back.
#[test]
fn turned_off_they_stay_off() {
    let mut h = tagged();
    assert!(are_on(&mut h));
    turn(&mut h, false);
    let off = h.stored.clone();
    assert!(h.notes.is_empty() && !are_on(&mut h));
    for entry in ["import-refresh", "auto-assign", "refresh"] {
        run(&mut h, entry, json!({}));
    }
    h.import(&panel());
    assert_eq!((turn(&mut h, false), are_on(&mut h)), (vec![], false));
    assert!(h.notes.is_empty() && h.stored == off);
    turn(&mut h, true);
    assert_eq!((are_on(&mut h), texts(&h)), (true, vec!["-K1", "-K2", "-K3"]));
}

/// A design in which nobody set the tick: nothing is written of the tags until a device has a part, and one assigned by a plugin without them gets them.
#[test]
fn a_design_in_which_nobody_chose_gets_them_at_the_first_refresh() {
    let mut empty = imported(&panel());
    assert!(are_on(&mut empty));
    let before = empty.stored.clone();
    assert_eq!((turn(&mut empty, true), writes(&mut empty, "import-refresh", json!({}))), (vec![], vec![]));
    assert!(empty.stored == before && before.unwrap()["tags"].is_null());

    let mut h = tagged();
    h.notes.clear();
    h.stored.as_mut().unwrap().as_object_mut().unwrap().remove("tags");
    assert!(are_on(&mut h));
    assert_eq!(writes(&mut h, "import-refresh", json!({})), ["note.add", "note.add", "note.add", "storage.set"]);
    assert_eq!(texts(&h), ["-K1", "-K2", "-K3"]);
    assert_eq!(writes(&mut h, "import-refresh", json!({})), Vec::<String>::new());
}

/// SolidCraft makes an undo step of an update that changes nothing, so none is sent.
#[test]
fn with_nothing_different_nothing_is_written() {
    let mut h = tagged();
    for entry in ["import-refresh", "refresh", "auto-assign"] {
        assert_eq!(writes(&mut h, entry, json!({})), Vec::<String>::new(), "{entry}");
    }
    assert_eq!(turn(&mut h, true), Vec::<String>::new());
    assert!(!h.said.last().unwrap().contains("tags"), "{:?}", h.said.last());
    let mut off = untagged();
    off.shift("-K1", [10.0, 0.0, 0.0]);
    assert_eq!(writes(&mut off, "import-refresh", json!({})), Vec::<String>::new(), "off, they cost nothing");
}

#[test]
fn a_tag_follows_a_moved_part_and_one_edited_or_deleted_is_made_right() {
    let mut h = tagged();
    let ids: Vec<i64> = h.notes.keys().copied().collect();
    h.shift("-K1", [25.0, -5.0, 10.0]);
    assert_eq!(writes(&mut h, "import-refresh", json!({})), ["note.update"]);
    assert_eq!(note(&h, "-K1")["anchor"], front_of(&h, "-K1"));
    assert!(h.said.last().unwrap().ends_with("The tags in 3D were put right."), "{:?}", h.said.last());

    let id = id_of(&h, "-K1");
    let edited = h.notes.get_mut(&id).unwrap();
    (edited["text"], edited["anchor"], edited["hidden"]) = (json!("mine"), json!([0.0, 0.0, 0.0]), json!(false));
    assert_eq!(writes(&mut h, "refresh", json!({})), ["note.update"]);
    assert_eq!(*note(&h, "-K1"), json!({"text": "-K1", "anchor": front_of(&h, "-K1"), "hidden": true}), "behind the shut door");
    assert_eq!(h.notes.keys().copied().collect::<Vec<_>>(), ids, "the same notes");

    h.notes.remove(&id);
    assert_eq!(writes(&mut h, "import-refresh", json!({})), ["note.add", "storage.set"]);
    assert_eq!(texts(&h), ["-K1", "-K2", "-K3"]);
}

#[test]
fn a_renamed_device_has_its_new_tag_and_one_gone_from_ecad_has_none() {
    let mut h = tagged();
    let id = id_of(&h, "-K1");
    let mut x: Value = serde_json::from_str(&panel()).unwrap();
    x["devices"][0]["tag"] = json!("-Q7");
    x["devices"].as_array_mut().unwrap().pop();
    h.import(&crate::common::sealed(x));
    assert_eq!((texts(&h), id_of(&h, "-Q7")), (vec!["-K2", "-Q7"], id));
}

#[test]
fn assigning_makes_the_tag_and_unassigning_takes_it_away() {
    let mut h = imported(&panel());
    assert!(h.notes.is_empty(), "no device has a part yet");
    let part = json!({"kind": "occurrence", "component": {"id": h.components[h.at("-K1")].id}});
    h.selection = vec![part];
    click(&mut h, "-K1");
    run(&mut h, "assign-unassign", json!({}));
    assert_eq!(texts(&h), ["-K1"]);
    run(&mut h, "auto-assign", json!({}));
    assert_eq!(texts(&h), ["-K1", "-K2", "-K3"]);
    h.selection.clear();
    click(&mut h, "-K1");
    run(&mut h, "assign-unassign", json!({}));
    assert_eq!(texts(&h), ["-K2", "-K3"]);
    run(&mut h, "make-box", json!({}));
    assert_eq!(texts(&h), ["-K1", "-K2", "-K3"]);
}

/// Also not one that says the same as a tag, or stands at the same place.
#[test]
fn a_note_of_the_persons_own_is_never_touched() {
    let mut h = untagged();
    let own = [
        json!({"text": "-K1", "anchor": front_of(&h, "-K1"), "hidden": false}),
        json!({"text": "Check this", "anchor": [1.0, 2.0, 3.0], "hidden": true}),
    ];
    h.notes.extend([(900_001, own[0].clone()), (900_002, own[1].clone())]);
    let theirs = |h: &Stand| [h.notes[&900_001].clone(), h.notes[&900_002].clone()];
    turn(&mut h, true);
    assert_eq!((h.notes.len(), theirs(&h)), (5, own.clone()));
    h.shift("-K1", [25.0, 0.0, 0.0]);
    run(&mut h, "import-refresh", json!({}));
    click(&mut h, "-K1");
    run(&mut h, "unassign", json!({}));
    assert_eq!((h.notes.len(), theirs(&h)), (4, own.clone()));
    turn(&mut h, false);
    assert_eq!((h.notes.len(), theirs(&h)), (2, own));
}

/// Going to a part behind the door hides the door and what is on it, and the tags there would float before the cabinet.
#[test]
fn a_tag_is_hidden_with_its_part_and_shown_with_it() {
    let mut h = tagged();
    // Through the door, so on it.
    h.shift("-K2", [0.0, -20.0, 0.0]);
    run(&mut h, "import-refresh", json!({}));
    let hidden = |h: &Stand| ["-K1", "-K2", "-K3"].map(|t| note(h, t)["hidden"] == true);
    assert_eq!(writes(&mut h, "goto", json!({"device": "-K1"})), ["note.update"; 3]);
    assert_eq!(hidden(&h), [false, true, false]);
    assert_eq!(writes(&mut h, "goto", json!({"device": "-K3"})), Vec::<String>::new());
    assert_eq!(writes(&mut h, "import-refresh", json!({})), Vec::<String>::new());
    run(&mut h, "goto", json!({"device": "door"}));
    assert_eq!(hidden(&h), [true, false, true]);

    // By the person's own hand, it follows at the next refresh.
    h.hidden = vec![json!([h.components[h.at("-K2")].placements[0].0])];
    run(&mut h, "import-refresh", json!({}));
    assert_eq!(hidden(&h), [true; 3]);
}

/// A drag with the mouse runs nothing of the plugin, so the next click on a row brings the tags along.
#[test]
fn a_click_on_a_row_puts_every_tag_right_and_writes_nothing_when_nothing_moved() {
    let mut h = tagged();
    click(&mut h, "-K1");
    h.shift("-K3", [75.0, 0.0, 20.0]);
    assert_eq!(writes(&mut h, "goto", json!({"device": "-K1"})), ["note.update"]);
    assert_eq!(note(&h, "-K3")["anchor"], front_of(&h, "-K3"));
    assert_eq!(writes(&mut h, "goto", json!({"device": "-K1"})), Vec::<String>::new());
    // Also one that goes nowhere, as the part selected is for the row; but not one that opens a group.
    h.shift("-K3", [5.0, 0.0, 0.0]);
    let group = h.rows()[1].id();
    assert_eq!(writes(&mut h, "goto", json!({"row": group, "event": "select"})), Vec::<String>::new());
    h.insert_at_top("a relay", ([900.0, 0.0, 0.0], [940.0, 60.0, 80.0]));
    h.selection = vec![json!({"kind": "occurrence", "component": {"id": h.components[h.at("a relay")].id}})];
    assert_eq!(writes(&mut h, "goto", json!({"row": "-K1", "event": "select"})), ["note.update"]);
    // Off, they stay off.
    turn(&mut h, false);
    h.shift("-K3", [5.0, 0.0, 0.0]);
    assert_eq!(writes(&mut h, "goto", json!({"device": "-K1"})), Vec::<String>::new());
}

/// SolidCraft draws a note over everything, so on a shut door the tag of a part behind it would look like one of the door's.
#[test]
fn while_the_door_is_shown_the_tags_of_what_is_behind_it_are_hidden() {
    let hidden = |h: &Stand| ["-K1", "-K2", "-K3"].map(|t| note(h, t)["hidden"] == true);
    const SHUT: [bool; 3] = [true, false, true];
    const AWAY: [bool; 3] = [false, true, false];
    let mut h = untagged();
    h.shift("-K2", [0.0, -20.0, 0.0]);
    // When they are turned on.
    turn(&mut h, true);
    assert_eq!(hidden(&h), SHUT);
    // By going to a part, behind the door and on it.
    click(&mut h, "-K1");
    assert_eq!(hidden(&h), AWAY);
    click(&mut h, "-K2");
    assert_eq!(hidden(&h), SHUT);
    assert_eq!(writes(&mut h, "import-refresh", json!({})), Vec::<String>::new());
    // When the person hides the door alone, and shows it again.
    h.hidden = vec![json!([h.components[h.at("Door")].placements[0].0])];
    run(&mut h, "import-refresh", json!({}));
    assert_eq!(hidden(&h), [false; 3]);
    h.hidden.clear();
    run(&mut h, "import-refresh", json!({}));
    assert_eq!(hidden(&h), SHUT);
    // A door that is open covers nothing, and a cabinet may have none.
    h.delete_component("Door");
    run(&mut h, "import-refresh", json!({}));
    assert_eq!(hidden(&h), [false; 3]);
}

/// A design takes only so many notes. What the button did besides is kept, and so are the tags that were made.
#[test]
fn when_solidcraft_takes_no_more_notes_it_is_said_and_the_rest_is_kept() {
    let mut h = imported(&panel());
    h.most_notes = Some(2);
    let r = run(&mut h, "auto-assign", json!({}));
    // The cabinet's parts are assigned by name too.
    assert!(r["assigned"].as_array().unwrap().len() >= 3, "{r}");
    assert!(h.said.last().unwrap().contains("1 of the tags in 3D could not be made: a design has no more notes."), "{:?}", h.said.last());
    assert_eq!(h.notes.len(), 2);
    h.most_notes = None;
    run(&mut h, "import-refresh", json!({}));
    assert_eq!(texts(&h), ["-K1", "-K2", "-K3"]);
}
