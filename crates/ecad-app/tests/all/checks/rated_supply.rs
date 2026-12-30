//! The voltage of a coil, a lamp, a power supply and a sensor is held against the supply that feeds it
//! (docs/user/checks/ratings.md, "Rating differs from its supply"), drawn on a new page of the demo.

use ecad_electrical::checks::Kind;
use serde_json::json;

use super::miswired::Drawn;
use crate::pages::project_panel::doc;

const THREE: &str = "400/230 V 3~ 50 Hz";

/// The demo with a page to draw on, its lines supplied.
fn drawn(tag: &str) -> Drawn {
    let mut d = Drawn::new(tag);
    supplies(&mut d, Some(THREE));
    d
}

/// The lines with supply `typed`, or none.
fn supplies(d: &mut Drawn, typed: Option<&str>) {
    let mut table = d.run("wiresettings", json!({}))["potentials"].clone();
    for r in table.as_array_mut().unwrap() {
        let r = r.as_object_mut().unwrap();
        r.retain(|_, v| !v.is_null());
        // Only what is typed here counts, not the incoming supply of the demo.
        if r.remove("follows_incoming").is_some_and(|f| f == json!(true)) {
            r.remove("supply");
        }
        if r["name"].as_str().is_some_and(|n| n.starts_with('L')) {
            r.remove("supply");
            r.extend(typed.map(|t| ("supply".to_string(), json!(t))));
        }
    }
    d.run("wiresettings", json!({"potentials": table}));
}

fn rate(d: &mut Drawn, tag: &str, field: &str, value: &str) {
    d.run("setprop", json!({"device": tag, "key": format!("rating.{field}"), "value": value}));
}

/// A short wire on `potential` to a terminal away from point `label` of `tag`: up from its upper points, down from its lower ones.
fn on(d: &mut Drawn, tag: &str, label: &str, potential: &str) {
    let m = doc(&mut d.h);
    let c = m.components_tagged(tag)[0];
    let at = |t| m.page_order().iter().find_map(|p| ecad_model::connectivity::derive::connection_point_position(&m, *p, t));
    let points: Vec<_> = m.connection_points_of(c).filter_map(|(t, x)| Some((x.label.clone()?.to_string(), at(t)?))).collect();
    let middle = points.iter().map(|(_, p)| p.y).sum::<f64>() / points.len() as f64;
    let p = points.iter().find(|(l, _)| l == label).unwrap_or_else(|| panic!("{tag}:{label} in {points:?}")).1;
    let up = if p.y >= middle { 15.0 } else { -15.0 };
    d.place("terminal_block", "X99", [p.x, p.y + up]);
    d.live(&[[p.x, p.y], [p.x, p.y + up]], potential);
}

fn rows(d: &mut Drawn) -> Vec<String> {
    d.rows(Kind::SupplyMismatch)
}

#[test]
fn a_coil_and_a_lamp_are_held_against_what_feeds_them() {
    let mut d = drawn("rated-coil");
    assert_eq!(rows(&mut d), Vec::<String>::new(), "the demo's devices suit their supplies");
    // The coil is behind a contact, on a wire that names nothing.
    d.place("no", "K90", [100.0, 220.0]);
    d.place("coil", "K91", [100.0, 190.0]);
    d.wire(&[[100.0, 215.0], [100.0, 195.0]]);
    on(&mut d, "-K90", "13", "24V");
    on(&mut d, "-K91", "A2", "0V");
    assert_eq!(rows(&mut d), Vec::<String>::new(), "a blank voltage has no row");
    rate(&mut d, "-K91", "control", "110 V DC");
    assert_eq!(rows(&mut d), ["-K91's coil is rated 110 V DC; its supply gives 24 V, 24V (24 V DC)"]);
    rate(&mut d, "-K91", "control", "24 V AC");
    assert_eq!(rows(&mut d), ["-K91's coil is rated 24 V AC and is on a DC supply, 24V (24 V DC)"]);
    rate(&mut d, "-K91", "control", "24 V DC");
    assert_eq!(rows(&mut d), Vec::<String>::new());

    d.place("lamp", "H91", [150.0, 200.0]);
    rate(&mut d, "-H91", "voltage", "24 V AC");
    on(&mut d, "-H91", "X1", "L1");
    assert_eq!(rows(&mut d), Vec::<String>::new(), "one line and nothing on the other side: which voltage is not known");
    on(&mut d, "-H91", "X2", "N");
    assert_eq!(rows(&mut d), [format!("-H91 is rated 24 V AC; its supply gives 230 V line-to-neutral, L1 ({THREE})")]);
    // 10 V off, and 5 % of 230 V is 11.5 V.
    rate(&mut d, "-H91", "voltage", "240 V AC");
    assert_eq!(rows(&mut d), Vec::<String>::new());
    rate(&mut d, "-H91", "voltage", "220 V AC");
    d.run("setdefault", json!({"key": "rating.supply_tolerance", "level": "project", "value": 2}));
    assert_eq!(rows(&mut d).len(), 1, "the tolerance is the project's");
    rate(&mut d, "-H91", "voltage", "230 V DC");
    assert_eq!(rows(&mut d), [format!("-H91 is rated 230 V DC and is on an AC supply, L1 ({THREE})")]);
    supplies(&mut d, None);
    assert_eq!(rows(&mut d), Vec::<String>::new(), "no supply typed, nothing compared");
}

#[test]
fn a_power_supplys_input_and_a_sensor_are_held_against_what_feeds_them() {
    let mut d = drawn("rated-input");
    d.place("psu", "G91", [100.0, 200.0]);
    rate(&mut d, "-G91", "voltages", "230 V AC / 24 V DC");
    on(&mut d, "-G91", "L", "L1");
    on(&mut d, "-G91", "N", "L2");
    assert_eq!(rows(&mut d), [format!("-G91's input is rated 230 V AC; its supply gives 400 V line-to-line, L1 ({THREE})")]);
    rate(&mut d, "-G91", "voltages", "400 V AC / 24 V DC");
    assert_eq!(rows(&mut d), Vec::<String>::new());

    d.place("prox3", "B91", [180.0, 200.0]);
    rate(&mut d, "-B91", "supply", "12 V DC");
    on(&mut d, "-B91", "1", "24V");
    on(&mut d, "-B91", "3", "0V");
    assert_eq!(rows(&mut d), ["-B91 is rated 12 V DC; its supply gives 24 V, 24V (24 V DC)"]);
    rate(&mut d, "-B91", "supply", "24 V DC");
    assert_eq!(rows(&mut d), Vec::<String>::new());
}
