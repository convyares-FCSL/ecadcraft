//! The symbols of what controls a machine, placed with the program's own commands.

use ecad_model::connectivity::derive::connection_point_positions;
use ecad_model::{DeviceId, Pt};
use serde_json::{Value, json};

use crate::common::{H, id};

fn place(h: &mut H, how: Value) -> DeviceId {
    id(&h.run("place", how.clone()).unwrap_or_else(|e| panic!("{how}: {e}")), "device")
}

/// Where point `label` of `c` is on the first page.
fn at(h: &mut H, c: DeviceId, label: &str) -> Pt {
    let page = h.first_page();
    let doc = h.doc();
    let is_it = |t| doc.connection_points()[&t].device() == Some(c) && doc.connection_points()[&t].label.as_deref() == Some(label);
    connection_point_positions(&doc, page).into_iter().find(|(t, ..)| is_it(*t)).unwrap_or_else(|| panic!("no {label}")).2
}

/// An emergency stop over its relay is turned over: 11 and 21 are at the bottom, each at its own x still, so straight over the test pulses.
#[test]
fn an_emergency_stop_is_turned_over_above_its_safety_relay() {
    let mut h = H::new(1);
    let upright = place(&mut h, json!({"symbol": "estop2", "at": [100, 200]}));
    let over = place(&mut h, json!({"symbol": "estop2", "at": [200, 200], "rotation": 180, "mirror": true}));
    for (c, x, up) in [(upright, 100.0, 5.0), (over, 200.0, -5.0)] {
        for (label, dx, side) in [("11", 0.0, up), ("12", 0.0, -up), ("21", 10.0, up), ("22", 10.0, -up)] {
            let p = at(&mut h, c, label);
            assert!((p.x - x - dx).abs() < 1e-6 && (p.y - 200.0 - side).abs() < 1e-6, "{label} at {p:?}");
        }
    }
    // The relay under it, with its S11 at the same x.
    let relay = place(&mut h, json!({"symbol": "safetyrelay", "at": [185, 150]}));
    for (from, to) in [("11", "S11"), ("21", "S21")] {
        assert!((at(&mut h, over, from).x - at(&mut h, relay, to).x).abs() < 1e-6, "{from} over {to}");
    }
}

/// The emergency stop is a switch: a contact placed with its tag is its next one. So are the contacts of a safety relay drawn apart.
#[test]
fn contacts_join_an_emergency_stop_and_a_safety_relay() {
    let mut h = H::new(2);
    let stop = place(&mut h, json!({"symbol": "estop2", "at": [50, 200]}));
    let relay = place(&mut h, json!({"symbol": "safetyhead", "at": [100, 200]}));
    for (c, x, want) in [(stop, 50, ["33", "34"]), (relay, 200, ["13", "14"])] {
        place(&mut h, json!({"symbol": "no", "device": c.hex(), "at": [x, 100]}));
        for label in want {
            at(&mut h, c, label);
        }
    }
}

#[test]
fn a_drive_takes_its_control_terminals_on_another_place() {
    let mut h = H::new(3);
    let drive = place(&mut h, json!({"symbol": "drive3", "at": [100, 200]}));
    assert_eq!(place(&mut h, json!({"symbol": "drivectl", "device": drive.hex(), "at": [100, 100]})), drive);
    assert_ne!(at(&mut h, drive, "L1"), at(&mut h, drive, "EN"));
}

/// The termination points of an earth bar are one piece of copper, and all of it is earth, as both earth points of a drive are.
#[test]
fn an_earth_bar_is_one_net_of_earth() {
    let mut h = H::new(4);
    let bar = place(&mut h, json!({"symbol": "earthbar5", "at": [100, 200]}));
    let drive = place(&mut h, json!({"symbol": "drive1", "at": [200, 200]}));
    let doc = h.doc();
    let of_bar: Vec<_> = doc.connection_points_of(bar).collect();
    assert!(of_bar.len() == 5 && of_bar.iter().all(|(_, p)| p.protective_earth));
    let nets: std::collections::BTreeSet<_> = of_bar.iter().map(|(t, _)| doc.connectivity().net_of_connection_point(*t)).collect();
    assert_eq!(nets.len(), 1, "one net");
    let earths: Vec<_> = doc.connection_points_of(drive).filter(|(_, p)| p.protective_earth).filter_map(|(_, p)| p.label.as_deref()).collect();
    assert_eq!(earths.len(), 2, "{earths:?}");
}
