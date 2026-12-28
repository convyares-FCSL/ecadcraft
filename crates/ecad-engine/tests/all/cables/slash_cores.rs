//! Each slash of a cable shows the cores it was drawn over (docs/user/cables.md, "Which cores a slash shows"): the
//! list is the slash's own, and stays true when wires move, are renumbered, deleted or copied.

use crate::common::{H, id};
use ecad_electrical::cables::slash::{ShownSlash, shown_on, slashes};
use ecad_engine::pointer::hover::hover_lines;
use ecad_model::{CableId, ItemId, PageId, RepresentationId, Subject, WireId};
use serde_json::{Value, json};

/// Three wires in one cable, seen by two slashes: the left one over W0 and W5, the right one over W10.
struct F {
    h: H,
    page: PageId,
    wires: [WireId; 3],
    cable: CableId,
    left: Value,
    right: Value,
}

fn fixture() -> F {
    let mut h = H::new(0x514);
    let wires = [0.0, 5.0, 10.0].map(|y| {
        let w: WireId = id(&h.wire_pp(&[(0.0, y), (60.0, y)]).unwrap(), "wire");
        h.run("wirenumber", json!({"wire": w.hex(), "value": format!("W{y}")})).unwrap();
        w
    });
    let page = h.first_page();
    let k = h.run("cablenew", json!({"tag": "-W1", "cores": "3"})).unwrap()["cable"].clone();
    let left = h.run("cableslash", json!({"from": [15, -3], "to": [15, 7], "cable": k})).unwrap();
    let right = h.run("cableslash", json!({"from": [45, 8], "to": [45, 13], "cable": k})).unwrap();
    let cable = serde_json::from_value(k).unwrap();
    F { h, page, wires, cable, left, right }
}

impl F {
    /// The cores each slash lists, left then right.
    fn lists(&mut self) -> [Vec<String>; 2] {
        let d = self.h.doc();
        let all = slashes(&d, self.cable);
        [&self.left, &self.right].map(|r| {
            let rep: RepresentationId = id(r, "representation");
            all.iter().find(|s| s.representation == rep).map(|s| s.cores.clone()).unwrap_or_default()
        })
    }

    fn drawn(&mut self, r: &Value) -> ShownSlash {
        let d = self.h.doc();
        let rep: RepresentationId = id(r, "representation");
        shown_on(&d, self.page, self.cable, 1e-6).into_iter().find(|(x, _)| *x == rep).unwrap().1
    }

    fn line(&mut self, wire: usize) -> String {
        self.h.route_handle(self.page, self.wires[wire]).hex()
    }

    fn move_by(&mut self, handle: String, by: (f64, f64)) {
        self.h.run("move", json!({"handles": [handle], "delta": [by.0, by.1]})).unwrap();
    }

    fn misses(&mut self) -> Vec<Value> {
        self.h.run("checks", json!({"kinds": ["slash-misses-core"]})).unwrap()["checks"].as_array().unwrap().clone()
    }
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

#[test]
fn a_wire_moved_across_to_the_other_slash_stays_with_its_own() {
    let mut f = fixture();
    assert_eq!(f.lists(), [s(&["1", "2"]), s(&["3"])]);
    let line = f.line(1);
    f.move_by(line, (0.0, 6.0));
    assert_eq!(f.lists(), [s(&["1", "2"]), s(&["3"])], "the lists are the slashes' own");
    let (left, right) = (f.left.clone(), f.right.clone());
    let (left, right) = (f.drawn(&left), f.drawn(&right));
    assert_eq!((left.crossings.len(), left.missed.len()), (2, 0));
    assert!(!left.reach.is_empty(), "the left slash is drawn on to the moved wire: {left:?}");
    assert_eq!(right.crossings.len(), 1, "the right slash crosses the moved wire and shows only its own: {right:?}");
    assert!(f.misses().is_empty());
    f.h.run("u", Value::Null).unwrap();
    let left = f.left.clone();
    assert!(f.drawn(&left).reach.is_empty(), "undone");
}

#[test]
fn a_slash_that_cannot_meet_its_wire_is_a_check() {
    let mut f = fixture();
    let item: ItemId = id(&f.right, "item");
    let handle = f.h.handle_of(f.page, item).hex();
    f.move_by(handle, (500.0, 0.0));
    assert_eq!(f.lists()[1], s(&["3"]), "moved clear, it still says what it shows");
    let rows = f.misses();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0]["which"].as_str().unwrap().contains("core 3: its slash does not meet the wire"), "{rows:?}");
    // The same from the other side: the wire moved clear of the slash.
    f.h.run("u", Value::Null).unwrap();
    assert!(f.misses().is_empty());
    let line = f.line(2);
    f.move_by(line, (500.0, 0.0));
    assert_eq!(f.misses().len(), 1);
}

#[test]
fn renumbering_keeps_the_list_and_deleting_a_wire_takes_its_core_off() {
    let mut f = fixture();
    let (w0, w5) = (f.wires[0].hex(), f.wires[1].hex());
    f.h.run("wirenumber", json!({"wire": w0, "value": "900"})).unwrap();
    assert_eq!(f.lists(), [s(&["1", "2"]), s(&["3"])]);
    f.h.run("ecaddelete", json!({"wire": w5})).unwrap();
    assert_eq!(f.lists(), [s(&["1"]), s(&["3"])]);
    f.h.run("u", Value::Null).unwrap();
    assert_eq!(f.lists(), [s(&["1", "2"]), s(&["3"])], "undo gives it back");
}

#[test]
fn a_wire_added_where_a_slash_crosses_it_is_shown_by_that_slash() {
    let mut f = fixture();
    let w: WireId = id(&f.h.wire_pp(&[(0.0, 12.0), (60.0, 12.0)]).unwrap(), "wire");
    f.h.run("cableadd", json!({"cable": f.cable.hex(), "wires": [w.hex()]})).unwrap();
    let lists = f.lists();
    assert_eq!((lists[0].len(), lists[1].len()), (2, 2), "{lists:?}");
}

#[test]
fn a_copied_slash_is_a_plain_line() {
    let mut f = fixture();
    let item: ItemId = id(&f.left, "item");
    let handle = f.h.handle_of(f.page, item).hex();
    f.h.run("copy", json!({"handles": [handle], "delta": [10, 0]})).unwrap();
    let d = f.h.doc();
    assert_eq!(d.representations_of(Subject::Cable(f.cable)).count(), 2, "no third slash says anything of the cable");
    assert_eq!(f.lists(), [s(&["1", "2"]), s(&["3"])]);
}

#[test]
fn the_hover_slot_and_the_cable_list_give_each_slashs_own_cores() {
    let mut f = fixture();
    let uid = f.h.p(|p| p.pages[&f.page].uid).unwrap();
    let item: ItemId = id(&f.left, "item");
    let handle = f.h.handle_of(f.page, item);
    let lines: Vec<String> = f.h.p(|p| hover_lines(p, uid, handle)).unwrap().iter().map(|l| l.to_string()).collect();
    assert!(lines.contains(&"Shows 2 of its 3 cores".to_string()), "{lines:?}");
    assert!(lines.iter().any(|l| l.contains("W5")) && !lines.iter().any(|l| l.contains("W10")), "{lines:?}");
    let rows = f.h.run("cablelist", json!({})).unwrap()["rows"].clone();
    let cores: Vec<&Value> = rows[0]["slashes"].as_array().unwrap().iter().map(|x| &x["cores"]).collect();
    assert!(cores.len() == 2 && cores.contains(&&json!(["1", "2"])) && cores.contains(&&json!(["3"])), "{cores:?}");
    // Properties' links, from the same list.
    let places: Vec<String> = ecad_electrical::cables::drawn_at(&f.h.doc(), f.cable).into_iter().map(|(_, w)| w).collect();
    assert!(places.iter().any(|w| w.ends_with(": 1, 2")) && places.iter().any(|w| w.ends_with(": 3")), "{places:?}");
}

#[test]
fn erasing_one_slash_keeps_the_cores_another_there_shows() {
    let mut f = fixture();
    // A third slash over all three wires, then W5 moved: only the lists say who shows it.
    f.h.run("cableslash", json!({"from": [30, -3], "to": [30, 13], "cable": f.cable.hex()})).unwrap();
    let line = f.line(1);
    f.move_by(line, (0.0, 40.0));
    let item: ItemId = id(&f.left, "item");
    let handle = f.h.handle_of(f.page, item).hex();
    f.h.run("erase", json!({"handles": [handle]})).unwrap();
    assert_eq!(f.h.doc().cables()[&f.cable].cores.iter().filter(|c| c.position != ecad_model::CorePosition::Unplaced).count(), 3);
    assert_eq!(f.lists(), [s(&[]), s(&["3"])], "the erased slash has gone and the other still says its own");
}

#[test]
fn two_cables_made_one_keep_what_each_slash_shows() {
    let mut f = fixture();
    for y in [20.0, 25.0] {
        f.h.wire_pp(&[(0.0, y), (60.0, y)]).unwrap();
    }
    let other = f.h.run("cableslash", json!({"from": [15, 18], "to": [15, 27]})).unwrap();
    let tag = f.h.doc().cables()[&f.cable].tag().unwrap().to_string();
    f.h.run("setprop", json!({"cable": other["cable"], "key": "tag", "value": tag, "conflict": "merge"})).unwrap();
    assert_eq!(f.lists(), [s(&["1", "2"]), s(&["3"])]);
    let (mine, joined) = (id::<RepresentationId>(&other, "representation"), slashes(&f.h.doc(), f.cable));
    assert_eq!(joined.iter().find(|x| x.representation == mine).map(|x| x.cores.len()), Some(2), "{joined:?}");
}
