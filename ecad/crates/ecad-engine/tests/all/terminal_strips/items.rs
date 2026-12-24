//! A strip's list of items and its drawing stay in step through every edit, and what names an item names it by id: a
//! relabel moves no jumper bar.

use std::collections::BTreeMap;

use ecad_model::objects::devices::{StripItem, TerminalStrip};
use ecad_model::{ConnectionPointId, DeviceId, Document, StripItemId, Word};
use serde_json::json;

use crate::common::{H, id};

pub(crate) fn strip(doc: &Document, c: DeviceId) -> TerminalStrip {
    doc.devices()[&c].device_type.as_strip().unwrap().clone()
}

/// What is on strip `c`'s rail, in order: each block's label, each accessory's word (`!` after one that closes it).
pub(crate) fn rail(doc: &Document, c: DeviceId) -> String {
    let word = |i: &StripItem| match i.as_accessory() {
        Some(a) => format!("{}{}", a.item.word(), if a.closes { "!" } else { "" }),
        None => i.as_block().unwrap().label.to_string(),
    };
    strip(doc, c).items.iter().map(word).collect::<Vec<_>>().join(" ")
}

/// Jumper bar `n` of strip `c` as people read it.
pub(crate) fn bar(doc: &Document, c: DeviceId, n: u32) -> Option<String> {
    let s = strip(doc, c);
    s.jumper_bars.get(&n).map(|j| s.positions_of(j).text())
}

/// Each drawn label's item.
fn ids(doc: &Document, c: DeviceId) -> BTreeMap<String, StripItemId> {
    strip(doc, c).blocks().map(|(id, b)| (b.label.to_string(), id)).collect()
}

/// Four terminals on four wires, offering six; a partition after 2, an end plate that closes the strip, a marker on 3,
/// jumper bar 2-3.
fn four(seed: u64) -> (H, DeviceId, Vec<ConnectionPointId>) {
    let mut h = H::new(seed);
    h.first_page();
    for x in [0.0, 40.0, 80.0, 120.0] {
        h.wire_pp(&[(x, 100.0), (x, 0.0)]).unwrap();
    }
    let v = h.run("terminalblocks", json!({"from": [-20, 50], "to": [140, 50]})).unwrap();
    let c: DeviceId = id(&v, "strip");
    let points = v["connection_points"].as_array().unwrap().iter().map(|x| id(x, "connection_point")).collect();
    let s = c.hex();
    h.run("strip", json!({"strip": s, "offer": "6"})).unwrap();
    h.run("accessory", json!({"strip": s, "at": "2", "items": ["partition"]})).unwrap();
    h.run("accessory", json!({"strip": s, "at": "end", "items": ["end_plate"]})).unwrap();
    h.run("accessory", json!({"strip": s, "at": "3", "on": true, "items": ["marker"]})).unwrap();
    h.run("jumper", json!({"strip": s, "positions": "2-3"})).unwrap();
    assert_eq!(rail(&h.doc(), c), "1 2 partition 3 4 5 6 end_plate!");
    (h, c, points)
}

#[test]
fn a_renumber_relabels_the_items_and_leaves_the_jumper_bars_as_stored() {
    let (mut h, c, _) = four(0x2100_0001);
    let before = h.doc();
    let was = strip(&before, c);
    h.run("renumber", json!({"kind": "terminal_blocks", "scope": "all", "start": 11})).unwrap();
    let now = strip(&h.doc(), c);
    assert_eq!(now.jumper_bars, was.jumper_bars, "a bar names items, which keep their ids");
    assert_eq!(bar(&h.doc(), c, 1).as_deref(), Some("12-13"));
    let label = |n: StripItemId| now.blocks().find(|(id, _)| *id == n).map(|(_, b)| b.label.to_string());
    let at = ids(&before, c);
    assert_eq!(["1", "2", "3", "4"].map(|l| label(at[l])), ["11", "12", "13", "14"].map(|l| Some(l.to_string())), "each item goes with its terminal");
    assert!(now.block("13").unwrap().marker && rail(&h.doc(), c).contains("12 partition 13"), "{}", rail(&h.doc(), c));
    h.cmdline("u");
    assert!(h.doc() == before, "one undo takes it back");
    h.check();
}

#[test]
fn two_positions_that_change_places_take_what_they_hold_along() {
    let (mut h, c, points) = four(0x2100_0002);
    let was = ids(&h.doc(), c);
    h.run("stripposition", json!({"strip": c.hex(), "edit": "down", "at": "2"})).unwrap();
    let doc = h.doc();
    let now = ids(&doc, c);
    assert_eq!((now["2"], now["3"]), (was["3"], was["2"]));
    assert_eq!(rail(&doc, c), "1 2 3 partition 4 5 6 end_plate!", "the partition is still after the terminal it followed");
    assert!(strip(&doc, c).block("2").unwrap().marker, "so is the marker");
    let conn = doc.connectivity();
    assert_eq!(conn.net_of_connection_point(points[1]), conn.net_of_connection_point(points[2]), "the bar joins the same two");
    h.check();
}

#[test]
fn an_erased_terminal_leaves_the_accessory_after_it_on_the_rail() {
    let (mut h, c, points) = four(0x2100_0003);
    h.run("strip", json!({"strip": c.hex(), "offer": null})).unwrap();
    assert_eq!(rail(&h.doc(), c), "1 2 partition 3 4 end_plate!", "no spares without an offer");
    h.run("jumper", json!({"jumper_bar": {"strip": c.hex(), "n": 1}, "delete": true})).unwrap();
    let doc = h.doc();
    let (_, rep) = doc.representations_showing(points[1]).next().unwrap();
    let handle = h.handle_of(rep.page, rep.items[0]);
    h.run("erase", json!({"handles": [handle.hex()]})).unwrap();
    assert_eq!(rail(&h.doc(), c), "1 partition 3 4 end_plate!");
    h.cmdline("u");
    assert!(h.doc() == doc, "undo brings the block and its place back");
    h.check();
}

#[test]
fn a_position_a_jumper_bar_names_before_it_is_drawn_is_the_one_drawn_later() {
    let (mut h, c, points) = four(0x2100_0004);
    h.run("strip", json!({"strip": c.hex(), "offer": null})).unwrap();
    h.run("jumper", json!({"strip": c.hex(), "positions": "4, 9"})).unwrap();
    let named = ids(&h.doc(), c)["9"];
    // Terminal 1 relabelled 9 is another block: the bar does not join it unasked.
    h.run("terminalblocklabel", json!({"connection_point": points[0].hex(), "position": "9"})).unwrap();
    assert_ne!(ids(&h.doc(), c)["9"], named);
    assert_eq!(bar(&h.doc(), c, 2), None, "one end is no jumper bar");
    h.cmdline("u");
    // A terminal placed at 9 is the one it names.
    h.wire_pp(&[(200.0, 100.0), (200.0, 0.0)]).unwrap();
    let v = h.run("terminalblocks", json!({"strip": c.hex(), "from": [190, 50], "to": [210, 50], "position": "9"})).unwrap();
    let placed: ConnectionPointId = id(&v["connection_points"][0], "connection_point");
    let doc = h.doc();
    assert_eq!(doc.connection_points()[&placed].label.as_deref(), Some("9"), "{v}");
    assert_eq!(ids(&doc, c)["9"], named);
    let conn = doc.connectivity();
    assert_eq!(conn.net_of_connection_point(placed), conn.net_of_connection_point(points[3]));
    h.check();
}
