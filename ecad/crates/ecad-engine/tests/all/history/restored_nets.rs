//! The nets after a Restore: it writes the difference of two states, a symbol's definition after the symbols and
//! points placed with it, and a device's record with another definition in it. What joins inside a device is then
//! joined all the same, at once and after its undo, redo and a reopening, and the checks say what the wiring is.

use ecad_model::{ConnectionPointId, DeviceId};
use serde_json::{Value, json};

use crate::common::{H, close_all, id, reopen};
use crate::history::branches_and_versions::{TempDir, saved};

/// How many nets the points of `device` are in, and how many "Net joins two potentials" rows there are.
fn nets_and_shorts(h: &mut H, device: DeviceId) -> (usize, usize) {
    let d = h.doc();
    d.check_index().unwrap();
    let nets: std::collections::BTreeSet<_> =
        d.connection_points_of(device).map(|(t, _)| d.connectivity().net_of_connection_point(t).expect("a net")).collect();
    let kept = h.cfg(|p| p.checks().rows().filter(|c| c.kind == ecad_electrical::checks::Kind::JoinsPotentials).count());
    (nets.len(), kept)
}

/// A wire of potential `potential` from the point of `device` that `is` names, 20 mm to the right.
fn live(h: &mut H, device: DeviceId, is: &str, potential: &str) {
    let d = h.doc();
    let named = |t: &ConnectionPointId| d.connection_points()[t].key.as_ref().is_some_and(|k| *k == *is);
    let t = d.connection_points_of(device).map(|(t, _)| t).find(named).unwrap_or_else(|| panic!("no point {is}"));
    let page = h.first_page();
    let at = h.connection_point_pos(page, t);
    let end = (at.x + 20.0, at.y);
    h.points_at(&[end]);
    h.run("wire", json!({"points": [[at.x, at.y], [end.0, end.1]], "potential": potential})).unwrap();
}

/// Restores step `seq`, then takes the restore back and does it again, then saves and reopens: `want` after each, and
/// `without` with the restore undone.
fn restored(mut h: H, path: &str, device: DeviceId, seq: u64, without: (usize, usize), want: (usize, usize)) {
    assert_eq!(nets_and_shorts(&mut h, device), without, "before the restore");
    h.run("restore", json!({"seq": seq})).unwrap();
    assert_eq!(nets_and_shorts(&mut h, device), want, "restored");
    h.run("u", Value::Null).unwrap();
    assert_eq!(nets_and_shorts(&mut h, device), without, "the restore undone");
    h.run("redo", Value::Null).unwrap();
    assert_eq!(nets_and_shorts(&mut h, device), want, "redone");
    assert!(h.p(|p| p.ledger.diagnostics().is_empty()), "the nets were right without a fresh build");
    h.run("qsave", Value::Null).unwrap();
    close_all(&mut h.s);
    drop(h);
    let mut h = reopen(path, 5);
    assert_eq!(nets_and_shorts(&mut h, device), want, "reopened");
    close_all(&mut h.s);
}

/// The plug is the first of its symbol in the project, so undoing it takes the symbol out, and the restore brings the
/// symbol back after the plug.
#[test]
fn a_restored_connector_half_joins_its_mate() {
    let dir = TempDir::new("restored-half");
    let (mut h, path) = saved(&dir, 2701);
    let v = h.run("place", json!({"symbol": "pins", "tag": "X90", "pin": "1", "at": [100.0, 200.0]})).unwrap();
    let x: DeviceId = id(&v, "device");
    live(&mut h, x, ".s", "24V");
    let embedded = |h: &mut H| h.doc().definitions().len();
    let before = embedded(&mut h);
    h.run("place", json!({"symbol": "pinp", "device": x.hex(), "pin": "1", "at": [200.0, 200.0]})).unwrap();
    live(&mut h, x, ".p", "0V");
    let head = h.head();
    assert_eq!(nets_and_shorts(&mut h, x), (1, 1), "as drawn");
    for _ in 0..3 {
        h.run("u", Value::Null).unwrap();
    }
    assert_eq!(embedded(&mut h), before, "the plug's symbol went with it");
    let points = h.doc().connection_points_of(x).count();
    restored(h, &path, x, head, (points, 0), (1, 1));
}

/// Editing which points a project symbol joins inside gives its devices another definition; with another change to the
/// device since, the restore writes both as one change of its record.
#[test]
fn a_restored_symbol_joins_inside_what_it_joined() {
    let dir = TempDir::new("restored-symbol");
    let (mut h, path) = saved(&dir, 2702);
    let symbol = |bridges: Value| {
        json!({
            "name": "Link", "key": "link1", "graphics": [{"kind": "polyline", "vertices": [[-2.5, -5], [2.5, -5], [2.5, 5], [-2.5, 5]], "closed": true}],
            "points": [{"key": "1", "at": [0, 5]}, {"key": "2", "at": [0, -5]}],
            "slots": [{"text": "tag", "at": [-4, 0]}], "defaults": {"prefix": "B", "join": "device"}, "bridges": bridges,
        })
    };
    let made = h.run("symbolnew", symbol(json!([["1", "2"]]))).unwrap();
    let v = h.run("place", json!({"symbol": "link1", "at": [100.0, 200.0]})).unwrap();
    let b: DeviceId = id(&v, "device");
    live(&mut h, b, "1", "24V");
    live(&mut h, b, "2", "0V");
    let head = h.head();
    assert_eq!(nets_and_shorts(&mut h, b), (1, 1), "as drawn");
    let mut edit = symbol(json!([]));
    edit["definition"] = made["definition"].clone();
    h.run("symboledit", edit).unwrap();
    h.run("setprop", json!({"device": b.hex(), "key": "description", "value": "Changed"})).unwrap();
    restored(h, &path, b, head, (2, 0), (1, 1));
}
