//! A motor's rated voltage against the supply typed on its potentials: the Checks row, the offer
//! on the Device tab, and `setprop rating.voltage`.

use std::collections::BTreeSet;

use ecad_model::DeviceId;
use ecad_model::geometry::units::Volts;
use ecad_model::objects::devices::DeviceType;
use serde_json::{Value, json};

use crate::common::{H, id};

fn mismatches(h: &mut H) -> Vec<String> {
    let all = h.run("checks", json!({"kinds": ["supply-mismatch"], "limit": 100})).unwrap();
    all["checks"].as_array().cloned().unwrap_or_default().iter().map(|c| c["which"].as_str().unwrap_or_default().to_string()).collect()
}

fn rated_voltage(h: &mut H, m: DeviceId) -> Option<Volts> {
    match &h.doc().devices()[&m].device_type {
        DeviceType::Motor(x) => x.rated_voltage,
        _ => None,
    }
}

/// The Rated voltage row of `m` on the Device tab: its value and its offer.
fn voltage_row(h: &mut H, m: DeviceId) -> (String, Option<(String, String)>) {
    let doc = h.doc();
    let s = ecad_electrical::properties::device_section(&doc, &ecad_drawing_style::REGISTRY, None, &BTreeSet::from([m]), None);
    let r = s.rows.iter().find(|r| r.key == "rating.voltage").expect("a motor has the row");
    (r.value.clone(), r.proposal.clone())
}

/// A motor wired to L1, L1 supplied with 400/230 V 3~ 50 Hz.
fn fixture() -> (H, DeviceId, ecad_model::WireId, (f64, f64)) {
    let mut h = H::new(0x00d4_0032);
    let mut table: Vec<Value> = h.run("wiresettings", json!({})).unwrap()["potentials"].as_array().unwrap().clone();
    for row in &mut table {
        if row["name"] == "L1" {
            row["supply"] = json!("400/230 V 3~ 50 Hz");
        }
    }
    h.run("wiresettings", json!({"potentials": table})).unwrap();
    let m: DeviceId = id(&crate::common::place(&mut h, "motor3", (100.0, 100.0)), "device");
    let doc = h.doc();
    let at = ecad_model::connectivity::derive::connection_point_positions(&doc, doc.page_order()[0])
        .into_iter()
        .find(|(t, _, _)| doc.connection_points().get(t).and_then(|x| x.device()) == Some(m))
        .map(|(_, _, p)| p)
        .unwrap();
    let w: ecad_model::WireId = id(&h.wire_pp(&[(at.x, at.y), (at.x, at.y + 40.0)]).unwrap(), "wire");
    h.run("potential", json!({"wire": w.hex(), "value": "L1"})).unwrap();
    (h, m, w, (at.x, at.y + 40.0))
}

/// An unrated motor is offered its supply's voltage and nothing is written; `setprop` takes it.
#[test]
fn a_motor_is_offered_its_supply_voltage_and_never_given_it() {
    let (mut h, m, _, _) = fixture();
    let (value, offer) = voltage_row(&mut h, m);
    assert_eq!((value.as_str(), offer), ("", Some(("400 V".to_string(), "From L1: 400/230 V 3~ 50 Hz".to_string()))));
    assert_eq!(rated_voltage(&mut h, m), None, "never filled in by itself");
    assert!(mismatches(&mut h).is_empty(), "nothing to compare");
    // The offer's link sets the row's key to its value.
    h.run("setprop", json!({"device": m.hex(), "key": "rating.voltage", "value": "400 V"})).unwrap();
    assert_eq!(rated_voltage(&mut h, m), Some(Volts(400.0)));
    assert_eq!(voltage_row(&mut h, m), ("400 V".to_string(), None));
    // Empty clears it; text that is no voltage is refused.
    h.run("setprop", json!({"device": m.hex(), "key": "rating.voltage", "value": ""})).unwrap();
    assert_eq!(rated_voltage(&mut h, m), None);
    let e = h.run("setprop", json!({"device": m.hex(), "key": "rating.voltage", "value": "15 A"})).unwrap_err();
    assert!(e.contains("Rated voltage takes a voltage"), "{e}");
}

/// The earth is shared by every supply: a motor on a supply of its own, earthed on a `PE` with another supply typed on
/// it, is still offered its own supply's voltage.
#[test]
fn a_motors_earth_does_not_hide_its_supply() {
    let (mut h, m, _, _) = fixture();
    let mut table = h.run("wiresettings", json!({})).unwrap()["potentials"].clone();
    for r in table.as_array_mut().unwrap() {
        r.as_object_mut().unwrap().retain(|_, v| !v.is_null());
        if r["name"] == json!("PE") {
            r["supply"] = json!("480/277 V 3~ 60 Hz");
        }
    }
    h.run("wiresettings", json!({"potentials": table})).unwrap();
    let doc = h.doc();
    let points = ecad_model::connectivity::derive::connection_point_positions(&doc, doc.page_order()[0]);
    let mut mine = points.into_iter().filter(|(t, _, _)| doc.connection_points().get(t).and_then(|x| x.device()) == Some(m));
    let at = mine.nth(1).unwrap().2;
    let earth: ecad_model::WireId = id(&h.wire_pp(&[(at.x, at.y), (at.x, at.y + 30.0)]).unwrap(), "wire");
    h.run("potential", json!({"wire": earth.hex(), "value": "PE"})).unwrap();
    assert!(h.doc().settings().wiring.potential("PE").unwrap().supply.is_some(), "the earth has a supply of its own");
    assert_eq!(voltage_row(&mut h, m).1.map(|o| o.0).as_deref(), Some("400 V"));
}

/// A rated voltage that differs from the line-to-line voltage is a Checks row; the rating read
/// from typed text and the frequency are compared too, and the row goes when they agree.
#[test]
fn a_motor_rated_for_another_voltage_is_a_checks_row() {
    let (mut h, m, _, _) = fixture();
    h.run("setprop", json!({"device": m.hex(), "key": "rating.voltage", "value": "230"})).unwrap();
    let rows = mismatches(&mut h);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].ends_with("is rated 230 V; its supply gives 400 V line-to-line, L1 (400/230 V 3~ 50 Hz)"), "{rows:?}");
    h.run("setprop", json!({"device": m.hex(), "key": "rating", "value": "7.5 kW 400 V 60 Hz"})).unwrap();
    let rows = mismatches(&mut h);
    assert!(rows.len() == 1 && rows[0].contains("rated 60 Hz; its supply is 50 Hz"), "{rows:?}");
    h.run("setprop", json!({"device": m.hex(), "key": "rating", "value": "7.5 kW 400 V 50 Hz"})).unwrap();
    assert!(mismatches(&mut h).is_empty());
}

/// The kept Checks list follows the potential of a wire away from the motor: the row comes and
/// goes as a wire elsewhere on its net changes potential, and the kept list equals a fresh build.
#[test]
fn the_row_follows_a_potential_set_on_another_wire_of_the_net() {
    let (mut h, m, w, end) = fixture();
    let kept_and_fresh = |h: &mut H| {
        h.cfg(|p| {
            let doc = p.ledger.document().clone();
            let of = |ch: &ecad_electrical::checks::kept::Checks| {
                ch.sorted(&doc)
                    .iter()
                    .filter(|c| c.kind == ecad_electrical::checks::Kind::SupplyMismatch)
                    .map(|c| c.which().clone())
                    .collect::<Vec<_>>()
            };
            let kept = of(p.checks());
            (kept, of(ecad_engine::project::engine_views().checks(&doc, p.tolerance)))
        })
    };
    // Shown once: kept from here on.
    h.cfg(|p| {
        p.checks();
    });
    h.run("setprop", json!({"device": m.hex(), "key": "rating.voltage", "value": "230"})).unwrap();
    let (kept, fresh) = kept_and_fresh(&mut h);
    assert_eq!((kept.len(), &kept), (1, &fresh));
    // A second wire on the net, away from the motor, with no potential; then the motor's wire
    // loses L1: no supply, no row.
    let far: ecad_model::WireId = id(&h.wire_pp(&[end, (end.0 + 40.0, end.1)]).unwrap(), "wire");
    h.run("potential", json!({"wire": w.hex(), "value": null})).unwrap();
    let (kept, fresh) = kept_and_fresh(&mut h);
    assert!(fresh.is_empty(), "{fresh:?}");
    assert_eq!(kept, fresh);
    // The far wire given L1: the row is back, kept as built.
    h.run("potential", json!({"wire": far.hex(), "value": "L1"})).unwrap();
    let (kept, fresh) = kept_and_fresh(&mut h);
    assert_eq!((fresh.len(), &kept), (1, &fresh));
    // The project's tolerance widened past 230 against 400: the row goes, kept as built.
    h.run("setdefault", json!({"key": "rating.supply_tolerance", "level": "project", "value": 50})).unwrap();
    let (kept, fresh) = kept_and_fresh(&mut h);
    assert!(fresh.is_empty(), "{fresh:?}");
    assert_eq!(kept, fresh);
}

/// A DC motor on a 24 V line is offered 24 V, draws what its power, efficiency and voltage give, and has no row for being on
/// DC; an AC motor there has one, and so has the DC motor on the mains.
#[test]
fn a_dc_motor_is_at_home_on_dc() {
    let mut h = H::new(0x00d4_0035);
    let mut table: Vec<Value> = h.run("wiresettings", json!({})).unwrap()["potentials"].as_array().unwrap().clone();
    for row in &mut table {
        match row["name"].as_str() {
            Some("24V") => row["supply"] = json!("24 V DC"),
            Some("L1") => row["supply"] = json!("400/230 V 3~ 50 Hz"),
            _ => {}
        }
    }
    h.run("wiresettings", json!({"potentials": table})).unwrap();
    let mut on = |symbol: &str, x: f64, line: &str| -> (DeviceId, ecad_model::WireId) {
        let c: DeviceId = id(&crate::common::place(&mut h, symbol, (x, 100.0)), "device");
        let doc = h.doc();
        let at = ecad_model::connectivity::derive::connection_point_positions(&doc, doc.page_order()[0])
            .into_iter()
            .find(|(t, _, _)| doc.connection_points().get(t).is_some_and(|p| p.device() == Some(c) && !p.protective_earth))
            .map(|(_, _, p)| p)
            .unwrap();
        let w: ecad_model::WireId = id(&h.wire_pp(&[(at.x, at.y), (at.x, at.y + 40.0)]).unwrap(), "wire");
        h.run("potential", json!({"wire": w.hex(), "value": line})).unwrap();
        (c, w)
    };
    let (dc, wire) = on("motordc", 100.0, "24V");
    let (ac, _) = on("motor1", 200.0, "24V");
    assert!(matches!(&h.doc().devices()[&dc].device_type, DeviceType::Motor(m) if m.kind == ecad_model::objects::devices::MotorKind::Dc));
    assert_eq!(voltage_row(&mut h, dc).1.map(|o| o.0).as_deref(), Some("24 V"));
    let tag = |h: &mut H, c| ecad_electrical::devices::tags::tag_words(&h.doc(), c);
    let ac = tag(&mut h, ac);
    assert_eq!(mismatches(&mut h), [format!("{ac} is on a DC supply, 24V (24 V DC)")]);
    for (key, value) in [("rating.power", "250 W"), ("rating.efficiency", "80")] {
        h.run("setprop", json!({"device": dc.hex(), "key": key, "value": value})).unwrap();
    }
    let doc = h.doc();
    let (amps, _) = ecad_electrical::circuits::budget::current_of(&doc, dc, doc.connectivity().net_of_conductor(wire));
    assert!((amps - 13.0).abs() < 1e-9, "250 W / (24 V x 0.8): {amps}");
    // An AC motor's fields are not its own.
    assert!(h.run("setprop", json!({"device": dc.hex(), "key": "rating.frequency", "value": "50 Hz"})).is_err());
    h.run("potential", json!({"wire": wire.hex(), "value": "L1"})).unwrap();
    let dc = tag(&mut h, dc);
    assert!(mismatches(&mut h).contains(&format!("{dc} is a DC motor on an AC supply, L1 (400/230 V 3~ 50 Hz)")));
}

/// A single-phase motor on a three-phase supply typed with no line-to-neutral voltage is a row,
/// and nothing is offered: no voltage is computed from another.
#[test]
fn a_single_phase_motor_on_a_supply_without_neutral_voltage_is_a_row() {
    let mut h = H::new(0x00d4_0033);
    let mut table: Vec<Value> = h.run("wiresettings", json!({})).unwrap()["potentials"].as_array().unwrap().clone();
    for row in &mut table {
        if row["name"] == "L1" {
            row["supply"] = json!("400 V 3~");
        }
    }
    h.run("wiresettings", json!({"potentials": table})).unwrap();
    let m: DeviceId = id(&crate::common::place(&mut h, "motor1", (100.0, 100.0)), "device");
    let doc = h.doc();
    let at = ecad_model::connectivity::derive::connection_point_positions(&doc, doc.page_order()[0])
        .into_iter()
        .find(|(t, _, _)| doc.connection_points().get(t).is_some_and(|x| x.device() == Some(m) && !x.protective_earth))
        .map(|(_, _, p)| p)
        .unwrap();
    let w: ecad_model::WireId = id(&h.wire_pp(&[(at.x, at.y), (at.x, at.y + 40.0)]).unwrap(), "wire");
    h.run("potential", json!({"wire": w.hex(), "value": "L1"})).unwrap();
    let rows = mismatches(&mut h);
    assert!(rows.len() == 1 && rows[0].ends_with("is single-phase: supply line-to-neutral voltage unknown, L1 (400 V 3~)"), "{rows:?}");
    assert_eq!(voltage_row(&mut h, m), (String::new(), None));
}

/// On split phase a single-phase motor and a lamp's power go by the lines they are connected to: the voltage to the
/// neutral, or the one typed between the two lines, never worked out from it. A potential left out has no row.
#[test]
fn a_device_on_split_phase_sees_the_voltage_it_is_connected_to() {
    let mut h = H::new(0x00d4_0034);
    let supply = |h: &mut H, typed: &str, checked: bool| {
        let table: Vec<Value> = ["L1", "L2", "N"]
            .iter()
            .map(|n| json!({"name": n, "prefix": "", "supply": typed, "checked": checked || *n != "L1", "kind": if *n == "N" { "neutral" } else { "phase" }}))
            .collect();
        h.run("wiresettings", json!({"potentials": table})).unwrap();
    };
    supply(&mut h, "120/240 V 1~ 60 Hz", true);
    // Each device's two points, on L1 and on `other`.
    let mut on = |symbol: &str, x: f64, other: &str| -> DeviceId {
        let c: DeviceId = id(&crate::common::place(&mut h, symbol, (x, 100.0)), "device");
        let doc = h.doc();
        let mut ends: Vec<_> = ecad_model::connectivity::derive::connection_point_positions(&doc, doc.page_order()[0])
            .into_iter()
            .filter(|(t, _, _)| doc.connection_points().get(t).is_some_and(|p| p.device() == Some(c) && !p.protective_earth))
            .map(|(_, _, p)| p)
            .collect();
        ends.sort_by(|a, b| (b.y, a.x).partial_cmp(&(a.y, b.x)).unwrap());
        assert_eq!(ends.len(), 2, "{symbol}: {ends:?}");
        // Away from the body: up or down for points one over the other, else both up.
        let second = if ends[0].y == ends[1].y { 1.0 } else { -1.0 };
        for (at, name, way) in [(ends[0], "L1", 1.0), (ends[1], other, second)] {
            let w: ecad_model::WireId = id(&h.wire_pp(&[(at.x, at.y), (at.x, at.y + way * 40.0)]).unwrap(), "wire");
            h.run("potential", json!({"wire": w.hex(), "value": name})).unwrap();
        }
        c
    };
    let (between, neutral) = (on("motor1", 100.0, "L2"), on("motor1", 200.0, "N"));
    let (lamp_between, lamp_neutral) = (on("lamp", 300.0, "L2"), on("lamp", 400.0, "N"));
    let offer = |h: &mut H, m| voltage_row(h, m).1.map(|o| o.0);
    assert_eq!((offer(&mut h, between), offer(&mut h, neutral)), (Some("240 V".into()), Some("120 V".into())));
    // 24 W: 0.1 A at 240 V, 0.2 A at 120 V.
    for c in [lamp_between, lamp_neutral] {
        h.run("setprop", json!({"device": c.hex(), "key": "rating.power", "value": "24"})).unwrap();
    }
    let amps = |h: &mut H, c: DeviceId| {
        let doc = h.doc();
        let net = doc.connection_points_of(c).find_map(|(t, _)| doc.connectivity().net_of(&ecad_model::connectivity::Node::ConnectionPoint(t)));
        ecad_electrical::circuits::budget::current_of(&doc, c, net).0
    };
    assert!((amps(&mut h, lamp_between) - 0.1).abs() < 1e-9 && (amps(&mut h, lamp_neutral) - 0.2).abs() < 1e-9);
    // A motor rated for the other voltage is a row, unless its potentials are left out.
    for (m, volts) in [(between, "120"), (neutral, "240")] {
        h.run("setprop", json!({"device": m.hex(), "key": "rating.voltage", "value": volts})).unwrap();
    }
    assert_eq!(mismatches(&mut h).len(), 2);
    supply(&mut h, "120/240 V 1~ 60 Hz", false);
    assert!(mismatches(&mut h).is_empty());
    // The voltage between the lines not typed: said, not guessed, and the lamp has no current.
    supply(&mut h, "120 V 1~ 60 Hz", true);
    assert!(mismatches(&mut h).iter().any(|r| r.contains("the voltage between them is not typed")));
    assert_eq!((amps(&mut h, lamp_between), amps(&mut h, lamp_neutral)), (0.0, 0.2));
}
