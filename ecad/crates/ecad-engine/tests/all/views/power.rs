//! The load tree's view (`PowerView`) against its update map: after each commit with the Checks list
//! shown, the kept tree equals one traced from scratch, and an edit the map says only re-sums walks
//! no source again.

use ecad_electrical::circuits::load_tree;
use serde_json::{Value, json};

use crate::common::H;

/// The kept tree equals a fresh trace; returns how many sources the last update walked again.
fn kept_matches(h: &mut H) -> usize {
    h.cfg(|p| {
        let fresh = load_tree::tree(p.ledger.document());
        let kept = p.derived().kept_power().expect("kept with the Checks list");
        assert_eq!(kept.tree(), &fresh, "the kept load tree differs from a fresh trace");
        kept.rewalked()
    })
}

fn device(v: &Value) -> String {
    v["device"].as_str().expect("a device").to_string()
}

#[test]
fn the_load_tree_follows_its_update_map() {
    let mut h = H::new(0x0255_7001);
    // An MCB feeding a coil and a lamp on 24V.
    let q = device(&h.run("place", json!({"symbol": "mcb1", "at": [30, 160], "tag": "Q02"})).unwrap());
    let k = device(&h.run("place", json!({"symbol": "coil", "at": [30, 65], "tag": "K01"})).unwrap());
    h.run("place", json!({"symbol": "lamp", "at": [85, 65], "tag": "H01"})).unwrap();
    h.run("wire", json!({"points": [[30, 150], [30, 75]], "potential": "24V"})).unwrap();
    h.cfg(|p| {
        p.checks();
    });
    assert_eq!(kept_matches(&mut h), 1, "built whole: its one source walked");
    let loads = h.cfg(|p| {
        let kept = p.derived().kept_power().unwrap();
        kept.tree().sources.values().map(|(_, w)| w.loads.len()).sum::<usize>()
    });
    assert_eq!(loads, 1, "the coil");

    // A wire on the 24V net: the MCB walks again and finds the lamp.
    h.run("wire", json!({"points": [[30, 75], [85, 75]], "potential": "24V"})).unwrap();
    assert!(kept_matches(&mut h) >= 1);
    let loads = h.cfg(|p| p.derived().kept_power().unwrap().tree().sources.values().map(|(_, w)| w.loads.len()).sum::<usize>());
    assert_eq!(loads, 2, "the coil and the lamp");

    // Datasheet values, a description and a location re-sum only.
    h.run("setprop", json!({"device": k, "key": "dissipation", "value": "3"})).unwrap();
    assert_eq!(kept_matches(&mut h), 0, "a datasheet value walks nothing again");
    h.run("setprop", json!({"device": q, "key": "description", "value": "Control"})).unwrap();
    assert_eq!(kept_matches(&mut h), 0);

    // Undo the wire, then a new source: each matches a fresh trace.
    for _ in 0..3 {
        h.run("undo", json!({})).unwrap();
        kept_matches(&mut h);
    }
    let g = device(&h.run("place", json!({"symbol": "psu", "at": [160, 160], "tag": "G01"})).unwrap());
    kept_matches(&mut h);
    let point = h.cfg(|p| {
        let doc = p.ledger.document();
        let c = doc.devices().keys().copied().find(|c| c.hex() == g).unwrap();
        doc.connection_points_of(c)
            .find(|(_, x)| x.role == Some(ecad_model::PointRole::Output))
            .and_then(|(_, x)| x.label.as_ref().map(ToString::to_string))
    });
    if let Some(point) = point {
        h.run("pointrole", json!({"device": g, "point": point, "role": "supply"})).unwrap();
        kept_matches(&mut h);
    }
    for cmd in ["undo", "undo", "redo", "redo"] {
        h.run(cmd, json!({})).unwrap();
        kept_matches(&mut h);
    }
}
