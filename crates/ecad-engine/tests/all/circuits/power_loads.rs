//! A wire's load from Power: the running current of the loads the load tree reached past it on its net,
//! with diversity, when no load is typed on it (made-up values; follows "Current from Power" in
//! `docs/user/circuits.md`). The kept rating results follow a datasheet edit without a re-walk.

use ecad_model::{DeviceId, WireId};
use serde_json::{Value, json};

use crate::common::{H, id};

fn place(h: &mut H, symbol: &str, at: [f64; 2], tag: &str) -> DeviceId {
    id(&h.run("place", json!({"symbol": symbol, "at": at, "tag": tag})).unwrap_or_else(|e| panic!("place {symbol}: {e}")), "device")
}

fn wire(h: &mut H, points: &[(f64, f64)]) -> WireId {
    id(&h.wire_pp(points).unwrap_or_else(|e| panic!("wire {points:?}: {e}")), "wire")
}

fn current(h: &mut H, d: DeviceId, v: &str) {
    h.run("setprop", json!({"device": d.hex(), "key": "rating.current", "value": v})).unwrap();
}

fn load(h: &mut H, c: WireId) -> Value {
    h.run("ratings", json!({"wire": c.hex()})).unwrap()["ratings"][0]["current_drawn"].clone()
}

fn amps(v: &Value) -> f64 {
    v["amps"].as_f64().unwrap_or_else(|| panic!("a load: {v}"))
}

#[test]
fn a_wires_load_comes_from_the_loads_reached_through_its_net() {
    let mut h = H::new(0x0255_0808);
    // -Q01 (mcb1) → feed → -K01 (power3, 3–4) → out → -H01 and -H02 (lamps).
    let q = place(&mut h, "mcb1", [50.0, 100.0], "-Q01");
    place(&mut h, "power3", [50.0, 50.0], "-K01");
    let h1 = place(&mut h, "lamp", [100.0, 40.0], "-H01");
    let h2 = place(&mut h, "lamp", [150.0, 40.0], "-H02");
    h.run("setprop", json!({"device": q.hex(), "key": "rating", "value": "10A C"})).unwrap();
    h.run("setstyle", json!({"catalogue": "wire", "id": "l2", "fields": {"rated_current": "27", "rated_at": "30", "max_temperature": "70"}}))
        .unwrap();
    let feed = wire(&mut h, &[(50.0, 95.0), (50.0, 55.0)]);
    let out = wire(&mut h, &[(50.0, 45.0), (100.0, 45.0)]);
    let out2 = wire(&mut h, &[(100.0, 45.0), (150.0, 45.0)]);
    for c in [feed, out, out2] {
        h.run("potential", json!({"wire": c.hex(), "value": "L2"})).unwrap();
    }
    current(&mut h, h1, "2 A");
    current(&mut h, h2, "3 A");

    // Both lamps are reached through the contact: 2 + 3 = 5 A on the feed and on the wire to -H01. The wire on from there
    // feeds -H02 only: 3 A.
    for (c, want) in [(feed, 5.0), (out, 5.0), (out2, 3.0)] {
        let l = load(&mut h, c);
        assert_eq!((&l["from"], &l["all_of"]), (&json!("power"), &Value::Null), "{l}");
        assert!((amps(&l) - want).abs() < 1e-9, "{l}");
    }

    // A datasheet edit: the kept results follow it (the Checks list keeps them).
    h.run("checks", json!({})).unwrap();
    current(&mut h, h2, "4 A");
    assert!((amps(&load(&mut h, feed)) - 6.0).abs() < 1e-9);
    h.cfg(|p| {
        let doc = p.ledger.document().clone();
        let r = p.rating().results[&ecad_electrical::circuits::RatedSubject::Wire(feed)].clone();
        let fresh = ecad_electrical::circuits::kept::Kept::build(&doc);
        assert_eq!(Some(&r), fresh.results.get(&ecad_electrical::circuits::RatedSubject::Wire(feed)), "the kept result follows the edit");
    });

    // Diversity: one of the two on at once counts the larger.
    h.run("powergroup", json!({"name": "Lamps", "on_at_once": 1})).unwrap();
    h.run("powergroup", json!({"devices": [h1.hex(), h2.hex()], "group": "Lamps"})).unwrap();
    assert!((amps(&load(&mut h, feed)) - 4.0).abs() < 1e-9);

    // A typed load wins.
    h.run("rating", json!({"wire": feed.hex(), "current_drawn": "7"})).unwrap();
    let l = load(&mut h, feed);
    assert_eq!((l["from"].clone(), amps(&l)), (json!("typed"), 7.0), "{l}");
}
