//! Two branches change one terminal strip: its items and its jumper bars merge one by one, and a merge, its undo and a
//! Restore leave the list of items in step with the drawing.

use ecad_model::DeviceId;
use serde_json::json;

use super::branches_and_versions::{TempDir, raw, saved, verify};
use crate::common::{H, close_all, id};
use crate::terminal_strips::items::{bar, rail, strip};

/// A saved project with a strip of three terminals and wires for more.
pub(crate) fn project(d: &TempDir, seed: u64) -> (H, String, DeviceId) {
    let (mut h, path) = saved(d, seed);
    for i in 0..6 {
        let x = 1000.0 + 40.0 * f64::from(i);
        raw(&mut h, "wire", json!({"points": [[x, 100], [x, 0]]})).unwrap();
    }
    let v = raw(&mut h, "terminalblocks", json!({"from": [980, 50], "to": [1100, 50]})).unwrap();
    let c: DeviceId = id(&v, "strip");
    assert_eq!(rail(&h.doc(), c), "1 2 3");
    (h, path, c)
}

/// Merge branch S into main with no conflict, and hold the result against the project's own rules.
pub(crate) fn merged(h: &mut H) {
    let pv = raw(h, "merge", json!({"from": "S", "preview": true})).unwrap();
    assert_eq!(pv["conflicts"], json!([]), "{pv}");
    let r = raw(h, "merge", json!({"from": "S"})).unwrap();
    assert_eq!(r["merged"], json!(true), "{r}");
    h.check();
}

#[test]
fn branches_that_change_different_items_of_a_strip_keep_both_changes() {
    let d = TempDir::new("strip-items-apart");
    let (mut h, path, c) = project(&d, 61);
    let s = c.hex();
    raw(&mut h, "branch", json!({"name": "S"})).unwrap();
    raw(&mut h, "accessory", json!({"strip": s, "at": "1", "on": true, "items": ["marker"]})).unwrap();
    raw(&mut h, "terminalblocklabel", json!({"strip": s, "at": "2", "position": "20"})).unwrap();
    raw(&mut h, "switchbranch", json!({"branch": "main"})).unwrap();
    raw(&mut h, "accessory", json!({"strip": s, "at": "2", "items": ["partition"]})).unwrap();
    raw(&mut h, "accessory", json!({"strip": s, "at": "3", "on": true, "items": ["marker"]})).unwrap();
    raw(&mut h, "jumperbar", json!({"strip": s, "positions": "1-2"})).unwrap();
    let main = h.doc();
    merged(&mut h);
    let doc = h.doc();
    // Main's partition is still after the terminal the branch relabelled, and main's bar still joins it.
    assert_eq!(rail(&doc, c), "1 3 20 partition");
    let marked: Vec<String> = strip(&doc, c).blocks().filter(|(_, b)| b.marker).map(|(_, b)| b.label.to_string()).collect();
    assert_eq!(marked, ["1", "3"]);
    assert_eq!(bar(&doc, c, 1).as_deref(), Some("1, 20"));
    raw(&mut h, "undomerge", json!({})).unwrap();
    assert!(h.doc() == main, "undo of the merge gives main's strip back");
    // A merge made again is still a merge: undoing it asks, and the step that takes it back says so.
    raw(&mut h, "redo", json!({})).unwrap();
    assert!(h.doc() == doc);
    let step = h.p(|p| ecad_engine::agent::gate::undo_step_for(&p.ledger, p.ledger.log().last().unwrap()));
    assert_eq!(step, "undomerge");
    assert!(raw(&mut h, "u", json!({})).is_err_and(|e| e.contains("undomerge")));
    raw(&mut h, "undomerge", json!({})).unwrap();
    assert!(h.doc() == main);
    close_all(&mut h.s);
    drop(h);
    verify(&path);
}

#[test]
fn branches_that_both_add_an_item_to_a_strip_keep_both() {
    let d = TempDir::new("strip-items-added");
    let (mut h, path, c) = project(&d, 62);
    let s = c.hex();
    raw(&mut h, "branch", json!({"name": "S"})).unwrap();
    raw(&mut h, "terminalblocks", json!({"strip": s, "from": [1110, 50], "to": [1130, 50], "position": "4"})).unwrap();
    raw(&mut h, "accessory", json!({"strip": s, "at": "end", "items": ["end_stop"]})).unwrap();
    raw(&mut h, "jumperbar", json!({"strip": s, "positions": "3-4"})).unwrap();
    raw(&mut h, "switchbranch", json!({"branch": "main"})).unwrap();
    raw(&mut h, "terminalblocks", json!({"strip": s, "from": [1150, 50], "to": [1170, 50], "position": "5"})).unwrap();
    raw(&mut h, "accessory", json!({"strip": s, "at": "3", "items": ["partition"]})).unwrap();
    raw(&mut h, "jumperbar", json!({"strip": s, "positions": "1-2"})).unwrap();
    merged(&mut h);
    let doc = h.doc();
    let on = rail(&doc, c);
    assert_eq!(on, "1 2 3 partition 4 5 end_stop!", "each new item once, in place");
    // Both made jumper bar 1: main's keeps the number, the branch's takes the next.
    assert_eq!((bar(&doc, c, 1).as_deref(), bar(&doc, c, 2).as_deref()), (Some("1-2"), Some("3-4")));
    close_all(&mut h.s);
    drop(h);
    verify(&path);
}

#[test]
fn a_restore_brings_a_strips_items_back_as_they_were() {
    let d = TempDir::new("strip-items-restore");
    let (mut h, path, c) = project(&d, 63);
    let s = c.hex();
    raw(&mut h, "strip", json!({"strip": s, "offer": "5"})).unwrap();
    raw(&mut h, "accessory", json!({"strip": s, "at": "2", "items": ["partition"]})).unwrap();
    raw(&mut h, "jumperbar", json!({"strip": s, "positions": "2-4"})).unwrap();
    raw(&mut h, "checkpoint", json!({"name": "A"})).unwrap();
    let was = strip(&h.doc(), c);
    raw(&mut h, "stripposition", json!({"strip": s, "edit": "delete", "at": "2"})).unwrap();
    raw(&mut h, "renumber", json!({"kind": "terminal_blocks", "scope": "all", "start": 7})).unwrap();
    raw(&mut h, "accessory", json!({"strip": s, "at": "end", "items": ["end_plate"]})).unwrap();
    assert_ne!(strip(&h.doc(), c), was);
    raw(&mut h, "restore", json!({"checkpoint": "A"})).unwrap();
    assert_eq!(strip(&h.doc(), c), was);
    h.check();
    close_all(&mut h.s);
    drop(h);
    verify(&path);
}
