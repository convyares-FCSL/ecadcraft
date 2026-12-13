//! The loose-line
//! terminal block workflow. A line drawn from a device's point into free space carries no wire; Place
//! Terminals across it lands a terminal block on the line, splitting it: the piece from the device to the
//! terminal block lands at both ends and becomes a wire, the piece beyond stays loose (no wire, a
//! `no-wire-yet` row). Drawing on from the loose end to a second device's point forms the second
//! wire. Driven through the commands' JSON forms.

use std::collections::BTreeSet;

use ecad_model::{ConnectionPointId, DeviceId, RouteEnd, RouteId};
use serde_json::{Value, json};

use crate::common::{H, ends_by_terminal, id, terminal_of};

const SEED: u64 = 0x72_d7;

/// The `no-wire-yet` rows of the checks.
fn no_wire_yet(h: &mut H) -> Vec<Value> {
    let v = h.run("checks", json!({"kinds": ["no-wire-yet"]})).unwrap();
    v["checks"].as_array().cloned().unwrap_or_default()
}

/// Each wire's two ends, as unordered pairs, a terminal's side named by its terminal.
fn wire_ends(h: &mut H) -> BTreeSet<BTreeSet<ConnectionPointId>> {
    let doc = h.doc();
    doc.wires().values().map(|w| w.ends.iter().map(|t| terminal_of(&doc, *t)).collect()).collect()
}

#[test]
fn place_terminal_blocks_on_a_loose_line_then_draw_on_to_a_second_device() {
    let mut h = H::new(SEED);
    // Two devices, each with one connection point (separate devices: one `points_at` each).
    let a = h.points_at(&[(0.0, 0.0)])[0];
    let b = h.points_at(&[(120.0, 0.0)])[0];

    // 1. A line from -A's point into free space: a route, no wire, one no-wire-yet row.
    let v = h.run("wire", json!({"points": [[0, 0], [60, 0]]})).unwrap();
    assert!(v["wire"].is_null(), "a line with a free end carries no wire: {v}");
    let line: RouteId = id(&v, "route");
    assert!(h.doc().wires().is_empty());
    assert_eq!(no_wire_yet(&mut h).len(), 1);
    h.check();

    // 2. Place Terminals across the loose line: one transaction, one terminal on the route.
    let head = h.head();
    let v = h.run("terminalblocks", json!({"from": [30, 10], "to": [30, -10]})).unwrap();
    assert_eq!(h.head(), head + 1, "one transaction: {v}");
    let strip: DeviceId = id(&v, "strip");
    let terms = v["connection_points"].as_array().cloned().unwrap_or_default();
    assert_eq!(terms.len(), 1, "one connection_point: {v}");
    let t: ConnectionPointId = id(&terms[0], "connection_point");
    let doc = h.doc();
    assert_eq!(doc.connection_points()[&t].device().unwrap(), strip);
    // The route is split at the terminal: one piece from -A's point to the terminal, one from the
    // terminal to the free end.
    let pieces: Vec<(RouteId, [RouteEnd; 2])> = doc.routes().iter().map(|(r, x)| (*r, ends_by_terminal(&doc, x.ends))).collect();
    assert_eq!(pieces.len(), 2, "split in two: {pieces:?}");
    let landed = pieces.iter().find(|(_, e)| e.contains(&RouteEnd::Point(a)) && e.contains(&RouteEnd::Point(t)));
    assert!(landed.is_some(), "a piece from -A to the connection_point: {pieces:?}");
    let (beyond, _) =
        *pieces.iter().find(|(_, e)| e.contains(&RouteEnd::Point(t)) && e.contains(&RouteEnd::Free)).unwrap_or_else(|| panic!("{pieces:?}"));
    assert!(pieces.iter().any(|(r, _)| *r == line), "the line keeps its id on one piece: {pieces:?}");
    // The landed piece is a wire (both its ends land); the piece beyond is not.
    assert_eq!(wire_ends(&mut h), BTreeSet::from([BTreeSet::from([a, t])]), "one wire, -A to the terminal");
    let rows = no_wire_yet(&mut h);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0]["object"], json!({"route": beyond.hex()}), "the piece beyond: {rows:?}");
    assert_eq!(rows[0]["at"], json!([60.0, 0.0]), "at its free end: {rows:?}");
    h.check();

    // 3. Draw on from the loose end to -B's point: the second wire forms, terminal to -B, and no
    // line is left without a wire.
    let head = h.head();
    let v = h.run("wire", json!({"points": [[60, 0], [120, 0]]})).unwrap();
    assert_eq!(h.head(), head + 1, "one commit: {v}");
    assert_eq!(wire_ends(&mut h), BTreeSet::from([BTreeSet::from([a, t]), BTreeSet::from([t, b])]), "-A to the terminal, the terminal to -B");
    assert!(no_wire_yet(&mut h).is_empty(), "every line lands at both ends");
    let doc = h.doc();
    // The terminal's sides are one net (its own bridge), so the wires either side are one net.
    let c = doc.connectivity();
    let nets: BTreeSet<_> = doc.wires().keys().map(|w| c.net_of_conductor(*w)).collect();
    assert!(nets.len() == 1 && !nets.contains(&None), "one net through the terminal: {nets:?}");
    h.check();
}

/// A line from a device's point into free space carries no wire. A symbol placed with one of its
/// connection points on the line's free end connects it: the end lands on the point and the line
/// carries a wire from the first device to the new one, in the placing transaction.
#[test]
fn a_symbol_placed_on_a_free_line_end_connects_it() {
    let mut h = H::new(SEED + 1);
    let a = h.points_at(&[(0.0, 0.0)])[0];
    let line: RouteId = id(&h.run("wire", json!({"points": [[0, 0], [60, 0]]})).unwrap(), "route");
    assert!(h.doc().wires().is_empty());
    let head = h.head();
    // A coil's A1 sits 5 above its insertion point.
    let v = h.run("place", json!({"symbol": "coil", "at": [60, -5]})).unwrap();
    assert_eq!(h.head(), head + 1, "one transaction");
    let coil: DeviceId = id(&v, "device");
    let doc = h.doc();
    let a1 = doc.connection_points_of(coil).find(|(_, p)| p.label.as_ref().is_some_and(|l| *l == "A1")).map(|(t, _)| t).unwrap();
    assert_eq!(doc.routes()[&line].ends, [RouteEnd::Point(a), RouteEnd::Point(a1)], "the free end landed on A1");
    assert_eq!(wire_ends(&mut h), BTreeSet::from([BTreeSet::from([a, a1])]), "the line carries a wire");
    assert!(no_wire_yet(&mut h).is_empty());
    h.check();
}
