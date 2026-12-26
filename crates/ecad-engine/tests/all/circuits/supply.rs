//! The supply a cable's volt drop uses: its own values, else its cores' potentials, never the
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
    for (key, v) in [("cores", "4G1.5"), ("length", "12 m")] {
        h.run("setprop", json!({"cable": k.hex(), "key": key, "value": v})).unwrap();
    }
    h.run("rating", json!({"cable": k.hex(), "current_drawn": "5"})).unwrap();
    k
}

fn voltdrop(h: &mut H, k: CableId) -> Value {
    h.run("ratings", json!({"cable": k.hex()})).unwrap()["ratings"][0]["voltdrop"].clone()
}

/// What is missing for the cable's volt drop; it has no figure.
fn missing(h: &mut H, k: CableId) -> Value {
    assert!(voltdrop(h, k).is_null(), "no figure on a supply that is not known");
    h.run("ratings", json!({"cable": k.hex()})).unwrap()["ratings"][0]["no_voltdrop"].clone()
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
    // Only its system typed, and not the cores': its voltage is missing, never the project's or the cores'
    // line-to-neutral one.
    h.run("rating", json!({"cable": one.hex(), "system": "ac3"})).unwrap();
    assert_eq!(missing(&mut h, one), json!(["voltage"]));
    // The cores' own system typed: their voltage goes with it.
    h.run("rating", json!({"cable": one.hex(), "system": "ac1"})).unwrap();
    assert_eq!(voltdrop(&mut h, one)["supply"].as_str(), Some("230 V 1~"));
    h.run("rating", json!({"cable": one.hex(), "system": null})).unwrap();

    // No line-to-neutral voltage typed: no volt drop, and a row says to type it.
    supplies(&mut h, &[("L1", "400 V 3~")]);
    assert_eq!(missing(&mut h, one), json!(["neutral_voltage"]));
    let r = rows(&mut h, "rating-supply-no-voltage");
    assert_eq!(r.len(), 1, "{r:?}");
    assert!(r[0].contains("L1 of 400 V 3~"), "{r:?}");
    // And L1 now differs from L2 and L3: the three-core cable is mixed and has no figure.
    let r = rows(&mut h, "rating-supply-mixed");
    assert_eq!(r.len(), 1, "{r:?}");
    assert!(r[0].ends_with("cores carry L1 (400 V 3~), L2 (400/230 V 3~ 50 Hz), L3 (400/230 V 3~ 50 Hz)"), "{r:?}");
    assert_eq!(missing(&mut h, three), json!(["mixed"]));

    // Potentials with no supply: none, and Checks counts both cables.
    supplies(&mut h, &[("L1", ""), ("L2", ""), ("L3", "")]);
    assert_eq!(missing(&mut h, three), json!(["supply"]));
    assert_eq!(rows(&mut h, "voltdrop-missing"), ["Cables with no volt drop, no supply typed for the potential: 2"]);
    assert!(rows(&mut h, "rating-supply-mixed").is_empty());
    assert!(rows(&mut h, "rating-supply-no-voltage").is_empty());

    // A line and a DC potential in one cable.
    supplies(&mut h, &[("L1", "400/230 V 3~ 50 Hz")]);
    cable(&mut h, 300.0, &["L1", "24V"], "-W03");
    let r = rows(&mut h, "rating-supply-mixed");
    assert_eq!(r, vec!["-W03's cores carry L1 (400/230 V 3~ 50 Hz), 24V (24 V DC)".to_string()]);
}

/// `cable`'s settings on a cable slashed from `from` to `to`: 1.5 mm², 12 m, a 5 A load.
fn slashed(h: &mut H, from: [f64; 2], to: [f64; 2], tag: &str) -> CableId {
    let k: CableId = id(&h.run("cableslash", json!({"from": from, "to": to, "tag": tag})).unwrap(), "cable");
    for (key, v) in [("cores", "3G1.5"), ("length", "12 m")] {
        h.run("setprop", json!({"cable": k.hex(), "key": key, "value": v})).unwrap();
    }
    h.run("rating", json!({"cable": k.hex(), "current_drawn": "5"})).unwrap();
    k
}

/// With one line in a cable and no neutral core, what the load's other side reaches says how it is fed. The table gives
/// 10 Ω/km for 1.5 mm² (made up), 11.965 at 70 °C: out and back, 2 × 11.965 × 5 A × 12 m / 1000 = 1.4358 V.
#[test]
fn a_lone_line_is_fed_as_its_loads_other_side_says() {
    let mut h = H::new(0x0255_0612);
    let t = h.run("ratingtable", json!({"name": "Test (synthetic)", "csv": SYNTHETIC})).unwrap();
    h.run("setdefault", json!({"key": "rating.table", "level": "project", "value": t["id"]})).unwrap();
    let typed = |h: &mut H, s: &str| supplies(h, &[("L1", s), ("L2", s), ("L3", s)]);
    typed(&mut h, "400/230 V 3~ 50 Hz");
    let place = |h: &mut H, symbol: &str, x: f64, y: f64| {
        h.run("place", json!({"symbol": symbol, "at": [x, y]})).unwrap();
    };
    let wire = |h: &mut H, points: Value, potential: Option<&str>| -> ecad_model::WireId {
        let v = h.run("wire", json!({"points": points})).unwrap();
        assert!(v["wire"].is_string(), "{points}: {v}");
        let w: ecad_model::WireId = id(&v, "wire");
        if let Some(p) = potential {
            h.run("potential", json!({"wire": w.hex(), "value": p})).unwrap();
        }
        w
    };
    let answer = |h: &mut H, k: CableId| {
        let v = voltdrop(h, k);
        let volts = v["volts"].as_f64().unwrap_or_else(|| panic!("a figure: {:?}", missing(h, k)));
        assert!((volts - 1.4358).abs() < 1e-6, "{v}");
        (v["supply"].as_str().unwrap().to_string(), v["supply_from"].as_str().unwrap().to_string(), v["percent"].as_f64().unwrap())
    };

    // A switched live to a coil: breaker, push button, coil; the neutral comes from a terminal, not in the cable.
    for (symbol, y) in [("mcb1", 100.0), ("pbno", 60.0), ("coil", 0.0), ("terminal_block", -30.0), ("terminal_block", -60.0)] {
        place(&mut h, symbol, 50.0, y);
    }
    wire(&mut h, json!([[50, 95], [50, 65]]), Some("L1"));
    let live = wire(&mut h, json!([[50, 55], [50, 5]]), None);
    wire(&mut h, json!([[50, -5], [50, -30]]), None);
    wire(&mut h, json!([[50, -30], [50, -60]]), Some("N"));
    assert!(h.doc().wires()[&live].potential.is_none(), "the switched live has no potential of its own");
    let coil = slashed(&mut h, [45.0, 30.0], [55.0, 30.0], "-W01");
    let (supply, from, percent) = answer(&mut h, coil);
    // 1.4358 V of 230 V.
    assert_eq!((supply.as_str(), from.as_str()), ("230 V 1~", "from L1"));
    assert!((percent - 0.624_260_87).abs() < 1e-6, "{percent}");

    // A control transformer on L1 and L2, only L1 in the cable.
    for (symbol, x, y) in [("mcb1", 195.0, 100.0), ("mcb1", 235.0, 100.0), ("trafo", 200.0, 60.0)] {
        place(&mut h, symbol, x, y);
    }
    wire(&mut h, json!([[195, 95], [195, 70]]), Some("L1"));
    let second = wire(&mut h, json!([[235, 95], [235, 80], [205, 80], [205, 70]]), Some("L2"));
    let trafo = slashed(&mut h, [190.0, 88.0], [200.0, 88.0], "-W02");
    let (supply, from, percent) = answer(&mut h, trafo);
    // 1.4358 V of 400 V.
    assert_eq!((supply.as_str(), from.as_str()), ("400 V 1~", "from L1\u{2013}L2"));
    assert!((percent - 0.358_95).abs() < 1e-6, "{percent}");

    // The voltages are the supply's as typed, not fixed numbers.
    typed(&mut h, "690/400 V 3~ 50 Hz");
    assert_eq!(answer(&mut h, coil).0, "400 V 1~");
    assert_eq!(answer(&mut h, trafo).0, "690 V 1~");
    typed(&mut h, "400/230 V 3~ 50 Hz");

    // 120/240 V split phase: each line is typed at 120 V to the neutral. 1.4358 V of 120 V for the coil on L1 and N; the
    // transformer is between the lines, whose voltage a single-phase supply does not hold: missing, neither 120 V nor
    // 120 V × √3.
    typed(&mut h, "120 V 1~ 60 Hz");
    let (supply, _, percent) = answer(&mut h, coil);
    assert_eq!(supply, "120 V 1~");
    assert!((percent - 1.1965).abs() < 1e-6, "{percent}");
    assert_eq!(missing(&mut h, trafo), json!(["line_voltage"]));
    assert_eq!(rows(&mut h, "voltdrop-missing"), ["Cables with no volt drop, no voltage between two lines typed: 1"]);
    // The voltage between the lines typed too: 1.4358 V of 120 V for the coil, of 240 V for the transformer.
    typed(&mut h, "120/240 V 1~ 60 Hz");
    let (supply, _, percent) = answer(&mut h, coil);
    assert_eq!(supply, "120 V 1~");
    assert!((percent - 1.1965).abs() < 1e-6, "{percent}");
    let (supply, from, percent) = answer(&mut h, trafo);
    assert_eq!((supply.as_str(), from.as_str()), ("240 V 1~", "from L1\u{2013}L2"));
    assert!((percent - 0.598_25).abs() < 1e-6, "{percent}");
    // It is the voltage typed, whatever its ratio to the other one, and either may be typed first.
    typed(&mut h, "208/120 V 1~ 60 Hz");
    assert_eq!((answer(&mut h, coil).0, answer(&mut h, trafo).0), ("120 V 1~".into(), "208 V 1~".into()));
    typed(&mut h, "120 V 1~ 60 Hz");
    // Typed on the cable: 1.4358 V of 240 V.
    h.run("rating", json!({"cable": trafo.hex(), "voltage": 240, "system": "ac1"})).unwrap();
    let (supply, _, percent) = answer(&mut h, trafo);
    assert_eq!(supply, "240 V 1~");
    assert!((percent - 0.598_25).abs() < 1e-6, "{percent}");
    h.run("rating", json!({"cable": trafo.hex(), "voltage": null, "system": null})).unwrap();
    typed(&mut h, "400/230 V 3~ 50 Hz");

    // Its second line's potential taken off: it cannot be told.
    h.run("potential", json!({"wire": second.hex(), "value": null})).unwrap();
    assert_eq!(missing(&mut h, trafo), json!(["phases"]));
}

/// A cable behind a breaker is judged by the supply the breaker is fed from, and again when that changes; a cable whose
/// type says no rated voltage, and a supply nobody typed, say nothing.
#[test]
fn a_cable_rated_below_the_supply_it_is_fed_from_is_a_warning() {
    let mut h = H::new(0x0320_0611);
    supplies(&mut h, &[("L1", "690/400 V 3~ 50 Hz"), ("24V", "24 V DC")]);
    h.run("place", json!({"symbol": "terminal_block", "at": [100, 60]})).unwrap();
    h.run("place", json!({"symbol": "mcb1", "at": [100, 20]})).unwrap();
    h.run("place", json!({"symbol": "terminal_block", "at": [100, -40]})).unwrap();
    let feed = h.run("wire", json!({"points": [[100, 60], [100, 30]], "potential": "L1"})).unwrap()["wire"].clone();
    h.run("wire", json!({"points": [[100, 15], [100, -40]]})).unwrap();
    assert_eq!(h.doc().wires().len(), 2, "both sides of the breaker are wired");
    let k: CableId = id(&h.run("cableslash", json!({"from": [95, -15], "to": [105, -15], "tag": "-W01"})).unwrap(), "cable");
    let ty = h.run("setstyle", json!({"catalogue": "cable", "new": true, "name": "Synth 1x1.5", "fields": {"size": "1.5"}})).unwrap()["id"].clone();
    h.run("cableedit", json!({"cable": k.hex(), "set": {"cable_type": ty}})).unwrap();
    let kind = "rating-cable-voltage";
    let said = |h: &mut H, what: &str| {
        h.checks_as_built(what);
        rows(h, kind)
    };
    assert!(said(&mut h, "no rated voltage").is_empty());
    let rate = |h: &mut H, v: &str| h.run("setstyle", json!({"catalogue": "cable", "id": ty, "fields": {"rated_voltage": v}})).unwrap();
    rate(&mut h, "300/500 V");
    assert_eq!(said(&mut h, "rated"), ["-W01 is rated 300/500 V, below the supply of L1 (690/400 V 3~ 50 Hz)"]);
    rate(&mut h, "0,6/1 kV");
    assert!(said(&mut h, "made for it").is_empty());
    // Between the cores it would do, to earth it does not.
    rate(&mut h, "300/750 V");
    assert_eq!(said(&mut h, "to earth").len(), 1);
    h.run("potential", json!({"wire": feed, "value": "24V"})).unwrap();
    assert!(said(&mut h, "fed from another potential").is_empty());
    h.run("potential", json!({"wire": feed, "value": "L1"})).unwrap();
    assert_eq!(said(&mut h, "fed from it again").len(), 1);
    supplies(&mut h, &[("L1", "")]);
    assert!(said(&mut h, "no supply typed").is_empty());
    // A voltage typed on the cable is what it is fed with.
    h.run("rating", json!({"cable": k.hex(), "voltage": 1000, "system": "dc"})).unwrap();
    assert_eq!(said(&mut h, "typed on it"), ["-W01 is rated 300/750 V, below its supply of 1000 V"]);
    let e = h.run("setstyle", json!({"catalogue": "cable", "id": ty, "fields": {"rated_voltage": "500/300 V"}})).unwrap_err();
    assert!(e.contains("300/500 V"), "{e}");
}

/// A core with no potential that lands on a PLC slot's common is the return of the supply beside it.
#[test]
fn a_slots_common_is_the_return_of_a_cable_that_lands_on_it() {
    let mut h = H::new(0x0255_0613);
    let t = h.run("ratingtable", json!({"name": "Test (synthetic)", "csv": SYNTHETIC})).unwrap();
    h.run("setdefault", json!({"key": "rating.table", "level": "project", "value": t["id"]})).unwrap();
    supplies(&mut h, &[("24V", "24 V DC")]);
    h.run("place", json!({"symbol": "plccpu", "at": [50, 400]})).unwrap();
    let di = ecad_model::DeviceId(id(&h.run("place", json!({"symbol": "plcdi", "at": [100, 400]})).unwrap(), "device"));
    h.run("plcterminals", json!({"slot": di.hex(), "rows": "1;signal;0\n2;signal;1\n9;common;0-1"})).unwrap();
    h.run("plcterminals", json!({"slot": di.hex(), "draw": ["9"], "at": [300, 10]})).unwrap();
    for at in [[180, 0], [260, 0], [180, 10]] {
        h.run("place", json!({"symbol": "terminal_block", "at": at})).unwrap();
    }
    h.run("wire", json!({"points": [[180, 0], [260, 0]], "potential": "24V"})).unwrap();
    h.run("wire", json!({"points": [[180, 10], [300, 10]]})).unwrap();
    let k: CableId = id(&h.run("cableslash", json!({"from": [220, -5], "to": [220, 15], "tag": "-W01"})).unwrap(), "cable");
    for (key, v) in [("cores", "2x1.5"), ("length", "12 m")] {
        h.run("setprop", json!({"cable": k.hex(), "key": key, "value": v})).unwrap();
    }
    h.run("rating", json!({"cable": k.hex(), "current_drawn": "5"})).unwrap();
    let v = voltdrop(&mut h, k);
    assert_eq!((v["supply"].as_str(), v["supply_from"].as_str()), (Some("24 V DC"), Some("from 24V")), "{v}");
}
