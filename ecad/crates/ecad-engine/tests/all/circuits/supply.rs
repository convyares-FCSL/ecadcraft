//! The supply a cable's volt drop uses: its own values, else its cores' potentials, else the
//! project's default (made-up values; follows "Volt drop" in `docs/user/circuits.md`).

use ecad_model::CableId;
use serde_json::{Value, json};

use super::rating_checks::SYNTHETIC;
use crate::common::{H, id};

/// The potentials table with `supplies` typed (name, supply; empty clears it).
fn supplies(h: &mut H, supplies: &[(&str, &str)]) {
    let rows: Vec<Value> = h.run("wiresettings", json!({})).unwrap()["potentials"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            let mut r = r.clone();
            r.as_object_mut().unwrap().retain(|_, v| !v.is_null());
            if r["prefix"].is_null() {
                r["prefix"] = json!("");
            }
            for (name, s) in supplies {
                if r["name"] == json!(name) {
                    if s.is_empty() {
                        r.as_object_mut().unwrap().remove("supply");
                    } else {
                        r["supply"] = json!(s);
                    }
                }
            }
            r
        })
        .collect();
    h.run("wiresettings", json!({"potentials": rows})).unwrap();
}

/// A 12 m cable `tag` at `x` across one wire per potential (each between two terminal blocks), with a
/// 1.5 mm² type and a 5 A load.
fn cable(h: &mut H, x: f64, potentials: &[&str], tag: &str) -> CableId {
    for (i, p) in potentials.iter().enumerate() {
        let y = 10.0 * i as f64;
        for end in [x - 20.0, x + 20.0] {
            h.run("place", json!({"symbol": "terminal_block", "at": [end, y]})).unwrap();
        }
        h.run("wire", json!({"points": [[x - 20.0, y], [x + 20.0, y]], "potential": p})).unwrap();
    }
    let top = 10.0 * potentials.len() as f64 - 5.0;
    let k: CableId = id(&h.run("cableslash", json!({"from": [x, -5], "to": [x, top], "tag": tag})).unwrap(), "cable");
    for (key, v) in [("type", "H07RN-F 4G1.5"), ("length", "12 m")] {
        h.run("setprop", json!({"cable": k.hex(), "key": key, "value": v})).unwrap();
    }
    h.run("rating", json!({"cable": k.hex(), "load": "5"})).unwrap();
    k
}

fn voltdrop(h: &mut H, k: CableId) -> Value {
    h.run("ratings", json!({"cable": k.hex()})).unwrap()["ratings"][0]["voltdrop"].clone()
}

fn rows(h: &mut H, kind: &str) -> Vec<String> {
    h.run("checks", json!({"kinds": [kind]})).unwrap()["checks"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|c| c["text"].as_str().unwrap_or_default().to_string())
        .collect()
}

#[test]
fn a_cables_supply_comes_from_its_cores_potentials() {
    let mut h = H::new(0x0255_0611);
    let t = h.run("ratingtable", json!({"name": "Test (synthetic)", "csv": SYNTHETIC})).unwrap();
    h.run("setdefault", json!({"key": "rating.table", "level": "project", "value": t["id"]})).unwrap();
    supplies(&mut h, &[("L1", "400/230 V 3~ 50 Hz"), ("L2", "400/230 V 3~ 50 Hz"), ("L3", "400/230 V 3~ 50 Hz"), ("24V", "24 V DC")]);
    let three = cable(&mut h, 100.0, &["L1", "L2", "L3"], "-W01");
    let one = cable(&mut h, 200.0, &["L1", "N"], "-W02");

    // Three lines of a three-phase supply: ac3 at the line-to-line voltage.
    let v = voltdrop(&mut h, three);
    assert_eq!((v["supply"].as_str(), v["supply_from"].as_str()), (Some("400 V 3~"), Some("from L1\u{2013}L3")), "{v}");
    // One line and the neutral: ac1 at the line-to-neutral voltage.
    let v = voltdrop(&mut h, one);
    assert_eq!((v["supply"].as_str(), v["supply_from"].as_str()), (Some("230 V 1~"), Some("from L1")), "{v}");

    // The cable's own voltage and system win.
    h.run("rating", json!({"cable": one.hex(), "voltage": 110, "system": "ac1"})).unwrap();
    let v = voltdrop(&mut h, one);
    assert_eq!((v["supply"].as_str(), v["supply_from"].as_str()), (Some("110 V 1~"), Some("set here")), "{v}");
    h.run("rating", json!({"cable": one.hex(), "voltage": null, "system": null})).unwrap();
    // Only its system typed: the voltage is the project's, never the cores' line-to-neutral one.
    h.run("rating", json!({"cable": one.hex(), "system": "ac3"})).unwrap();
    let v = voltdrop(&mut h, one);
    assert_eq!(v["supply_from"].as_str(), Some("project default"), "{v}");
    assert!(v["supply"].as_str().is_some_and(|s| s.ends_with("3~")), "{v}");
    h.run("rating", json!({"cable": one.hex(), "system": null})).unwrap();

    // No line-to-neutral voltage typed: no volt drop, and a row says to type it.
    supplies(&mut h, &[("L1", "400 V 3~")]);
    assert!(voltdrop(&mut h, one).is_null());
    let r = rows(&mut h, "rating-supply-no-voltage");
    assert_eq!(r.len(), 1, "{r:?}");
    assert!(r[0].contains("L1 of 400 V 3~"), "{r:?}");
    // And L1 now differs from L2 and L3: the three-core cable is mixed and falls back to the default.
    let r = rows(&mut h, "rating-supply-mixed");
    assert_eq!(r.len(), 1, "{r:?}");
    assert!(r[0].ends_with("cores carry L1 (400 V 3~), L2 (400/230 V 3~ 50 Hz) and L3 (400/230 V 3~ 50 Hz)"), "{r:?}");
    let v = voltdrop(&mut h, three);
    assert_eq!(v["supply_from"].as_str(), Some("project default"), "{v}");

    // Potentials with no supply: the project's default.
    supplies(&mut h, &[("L1", ""), ("L2", ""), ("L3", "")]);
    assert_eq!(voltdrop(&mut h, three)["supply_from"].as_str(), Some("project default"));
    assert!(rows(&mut h, "rating-supply-mixed").is_empty());
    assert!(rows(&mut h, "rating-supply-no-voltage").is_empty());

    // A line and a DC potential in one cable.
    supplies(&mut h, &[("L1", "400/230 V 3~ 50 Hz")]);
    cable(&mut h, 300.0, &["L1", "24V"], "-W03");
    let r = rows(&mut h, "rating-supply-mixed");
    assert_eq!(r, vec!["-W03's cores carry L1 (400/230 V 3~ 50 Hz) and 24V (24 V DC)".to_string()]);
}
