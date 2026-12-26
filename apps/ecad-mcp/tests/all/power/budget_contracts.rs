//! Power's sums through `execute`, with made-up values (follows "Current" in `docs/user/power.md`; none
//! of these values is from a standard or a real datasheet). An MCB `-Q01` of 6 A feeds the supply side of
//! a power supply `-G01` (output 10 A, boost 15 A, input 1.1 A), whose `+` feeds on `24V` (24 V DC)
//! six valves of 0.5 A (inrush 1.2 A), a 2 W lamp and a 24 W load (standing in for a PLC node); its `-`
//! is on `0V`. `powergroup` records one transaction as the agent, is undone by one undo and is refused
//! with writes off.

use ecad_engine::agent::policy;
use ecad_model::connectivity::derive::connection_point_position;
use serde_json::{Value, json};

use crate::common::{Client, assert_one_by_agent, writer};
use crate::mcp_contracts::reader;

const SEED: u64 = 0x25_0007;

fn close(v: &Value, want: f64) -> bool {
    v.as_f64().is_some_and(|x| (x - want).abs() < 0.01)
}

fn place(c: &mut Client, symbol: &str, at: [f64; 2], tag: &str) -> String {
    c.exec("place", json!({"symbol": symbol, "at": at, "tag": tag}))["device"].as_str().unwrap().to_string()
}

/// Each connection point of device `hex` on the first page: its label and where it is.
fn pins(c: &mut Client, hex: &str) -> Vec<(String, [f64; 2])> {
    let doc = c.doc();
    let page = doc.page_order()[0];
    let d = doc.devices().keys().copied().find(|d| d.hex() == hex).unwrap();
    doc.connection_points_of(d)
        .filter_map(|(t, x)| {
            let at = connection_point_position(&doc, page, t)?;
            Some((x.label.as_ref().map(ToString::to_string).unwrap_or_default(), [at.x, at.y]))
        })
        .collect()
}

fn pin(c: &mut Client, hex: &str, label: &str) -> [f64; 2] {
    let all = pins(c, hex);
    all.iter().find(|(l, _)| l == label).map(|(_, at)| *at).unwrap_or_else(|| panic!("no point {label} in {all:?}"))
}

/// A two-point load's upper and lower points.
fn ends(c: &mut Client, hex: &str) -> ([f64; 2], [f64; 2]) {
    let mut all = pins(c, hex);
    all.sort_by(|a, b| b.1[1].total_cmp(&a.1[1]));
    (all[0].1, all[all.len() - 1].1)
}

/// A wire from `a` to `b` by way of height `y`, on `potential`.
fn wire(c: &mut Client, a: [f64; 2], b: [f64; 2], y: f64, potential: &str) {
    c.exec("wire", json!({"points": [a, [a[0], y], [b[0], y], b], "potential": potential, "join": false}));
}

/// `-Q01`, `-G01` and its eight loads, with every value typed; returns the loads' IDs (valves first).
fn circuit(c: &mut Client) -> Vec<String> {
    c.exec("wiresettings", json!({}));
    let rows: Vec<Value> = c.exec("wiresettings", json!({}))["potentials"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            let mut r = r.clone();
            r.as_object_mut().unwrap().retain(|_, v| !v.is_null());
            if r["prefix"].is_null() {
                r["prefix"] = json!("");
            }
            if r["name"] == json!("24V") {
                r["supply"] = json!("24 V DC");
            }
            r
        })
        .collect();
    c.exec("wiresettings", json!({"potentials": rows}));

    let q = place(c, "mcb1", [30.0, 200.0], "Q01");
    c.exec("setprop", json!({"device": q, "key": "rating.current", "value": "6 A"}));
    let g = place(c, "psu", [80.0, 200.0], "G01");
    for (k, v) in [("rating.current", "10 A"), ("rating.input_current", "1.1 A"), ("boost", "15 A")] {
        c.exec("setprop", json!({"device": g, "key": k, "value": v}));
    }
    let (_, q_out) = ends(c, &q);
    let g_in = pin(c, &g, "L");
    wire(c, q_out, g_in, 180.0, "L");

    let mut loads = Vec::new();
    for i in 0..8 {
        let x = 160.0 + 30.0 * f64::from(i);
        let (symbol, tag) = match i {
            6 => ("lamp", "P01".to_string()),
            7 => ("valve", "A01".to_string()),
            _ => ("valve", format!("Y0{}", i + 1)),
        };
        let d = place(c, symbol, [x, 100.0], &tag);
        match i {
            6 => {
                c.exec("setprop", json!({"device": d, "key": "rating.power", "value": "2 W"}));
            }
            7 => {
                c.exec("setprop", json!({"device": d, "key": "rating.power", "value": "24 W"}));
            }
            _ => {
                c.exec("setprop", json!({"device": d, "key": "rating.current", "value": "0.5 A"}));
                c.exec("setprop", json!({"device": d, "key": "inrush", "value": "1.2 A"}));
            }
        }
        loads.push(d);
    }
    let plus = pin(c, &g, "+");
    let minus = pin(c, &g, "-");
    for (i, d) in loads.clone().iter().enumerate() {
        let (top, bottom) = ends(c, d);
        let lift = 5.0 * i as f64;
        wire(c, plus, top, 150.0 + lift, "24V");
        wire(c, minus, bottom, 40.0 - lift, "0V");
    }
    loads
}

fn source(c: &mut Client, tag: &str) -> Value {
    c.exec("power", json!({"source": tag}))
}

fn row(c: &mut Client, tag: &str) -> Value {
    source(c, tag)["sources"].as_array().unwrap().iter().find(|r| r["source"] == json!(tag)).cloned().unwrap()
}

fn kinds(c: &mut Client) -> Vec<(String, String)> {
    c.exec("checks", json!({"limit": 2000}))["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| (r["kind"].as_str().unwrap_or_default().to_string(), r["text"].as_str().unwrap_or_default().to_string()))
        .collect()
}

fn has(c: &mut Client, kind: &str) -> bool {
    kinds(c).iter().any(|(k, _)| k == kind)
}

#[test]
fn a_power_supplys_loads_diversity_inrush_branch_and_overload() {
    let mut c = writer(SEED);
    let loads = circuit(&mut c);

    // 1. A budget: 6 × 0.5 + 2 / 24 + 24 / 24 = 4.08 A of 10 A.
    let g = source(&mut c, "-G01");
    assert_eq!(g["loads"].as_array().map(Vec::len), Some(8), "{g}");
    let r = row(&mut c, "-G01");
    assert!(close(&r["current_drawn"], 4.083), "{r}");
    assert!(close(&r["load"], 40.83), "{r}");
    assert_eq!(r["potential"], json!("24V"), "{r}");

    // 4. A branch: -Q01 carries -G01's input scaled by its output share, 1.1 × 0.408.
    let q = row(&mut c, "-Q01");
    assert!(close(&q["current_drawn"], 1.1 * 4.0833 / 10.0), "{q}");

    // 2. Diversity: four of the six valves on at once, then a 70 % factor; one undo each.
    let before = c.log().len();
    let r = c.exec("powergroup", json!({"name": "Valves", "on_at_once": 4}));
    assert_eq!(r["changed"], json!(true), "{r}");
    assert_one_by_agent(&mut c, before, "powergroup name");
    let valves: Vec<String> = loads[..6].to_vec();
    let before = c.log().len();
    let r = c.exec("powergroup", json!({"devices": valves, "group": "Valves"}));
    assert_eq!(r["members"], json!(6), "{r}");
    assert_one_by_agent(&mut c, before, "powergroup devices");
    assert!(close(&row(&mut c, "-G01")["current_drawn"], 3.083));
    assert!(close(&c.exec("power", json!({"source": "-G01", "diversity": false}))["sources"][0]["current_drawn"], 4.083));
    c.exec("powergroup", json!({"name": "Valves", "factor": 70}));
    assert!(close(&row(&mut c, "-G01")["current_drawn"], 6.0 * 0.5 * 0.7 + 1.0833));
    c.exec("undo", json!({"count": 1}));
    assert!(close(&row(&mut c, "-G01")["current_drawn"], 3.083), "one undo brings the count back");

    // 3. Peak: running plus the largest start, 3.08 + (1.2 − 0.5).
    assert!(close(&row(&mut c, "-G01")["inrush"], 3.783));
    assert!(!has(&mut c, "power-peak-over"));
    let g1 = loads_supply(&mut c);
    c.exec("setprop", json!({"device": g1, "key": "boost", "value": "3.5 A"}));
    assert!(has(&mut c, "power-peak-over"));
    c.exec("setprop", json!({"device": g1, "key": "boost", "value": "15 A"}));
    assert!(!has(&mut c, "power-peak-over"));

    // A rename carries the members; a removal frees them.
    let r = c.exec("powergroup", json!({"rename": "Valves", "to": "Solenoids"}));
    assert_eq!((r["group"].clone(), r["members"].clone()), (json!("Solenoids"), json!(6)), "{r}");
    assert!(close(&row(&mut c, "-G01")["current_drawn"], 3.083));
    let r = c.exec("powergroup", json!({"remove": "Solenoids"}));
    assert_eq!(r["members"], json!(6), "{r}");
    assert!(close(&row(&mut c, "-G01")["current_drawn"], 4.083));
    c.exec("undo", json!({"count": 1}));
    assert!(close(&row(&mut c, "-G01")["current_drawn"], 3.083), "one undo restores the group and its members");

    // 7. Over: the lamp at 300 W is 12.5 A, over -G01's 10 A.
    assert!(!has(&mut c, "power-over"));
    c.exec("setprop", json!({"device": loads[6], "key": "rating.power", "value": "300 W"}));
    assert!(kinds(&mut c).iter().any(|(k, t)| k == "power-over" && t.starts_with("-G01")), "{:?}", kinds(&mut c));
}

#[test]
fn return_nets_are_not_walked_and_a_potential_with_two_supplies_needs_fed_by() {
    let mut c = writer(SEED);
    let loads = circuit(&mut c);

    // 6. Through a potential: two lamps on a 24V net with no wire to -G01 are under it.
    let p2 = place(&mut c, "lamp", [160.0, 260.0], "P02");
    let p3 = place(&mut c, "lamp", [200.0, 260.0], "P03");
    for d in [&p2, &p3] {
        c.exec("setprop", json!({"device": d, "key": "rating.power", "value": "2 W"}));
    }
    let (t2, _) = ends(&mut c, &p2);
    let (t3, _) = ends(&mut c, &p3);
    wire(&mut c, t2, t3, 290.0, "24V");
    let g = source(&mut c, "-G01");
    assert_eq!(g["loads"].as_array().map(Vec::len), Some(10), "{g}");
    assert!(g["loads"].as_array().unwrap().iter().any(|l| l["through"] == json!("24V")), "{g}");
    assert!(!has(&mut c, "power-potential-unfed"));

    // 5. Return not walked: -G02's 0V joined to -G01's, and its own 24V lamp; -G01 gains no load.
    let g2 = place(&mut c, "psu", [80.0, 320.0], "G02");
    let lamp = place(&mut c, "lamp", [260.0, 330.0], "P04");
    let (top, _) = ends(&mut c, &lamp);
    let plus2 = pin(&mut c, &g2, "+");
    let minus2 = pin(&mut c, &g2, "-");
    let g1 = loads_supply(&mut c);
    let minus1 = pin(&mut c, &g1, "-");
    wire(&mut c, plus2, top, 360.0, "24V");
    wire(&mut c, minus2, minus1, 10.0, "0V");
    let g = source(&mut c, "-G01");
    assert!(g["loads"].as_array().unwrap().iter().all(|l| l["device"] != json!("-P04")), "{g}");
    assert!(source(&mut c, "-G02")["loads"].as_array().unwrap().iter().any(|l| l["device"] == json!("-P04")));

    // A second supply on 24V: the loose 24V net has no single supply until Fed by names one.
    assert!(has(&mut c, "power-potential-unfed"), "{:?}", kinds(&mut c));
    let mut rows = c.exec("wiresettings", json!({}))["potentials"].clone();
    for r in rows.as_array_mut().unwrap() {
        r.as_object_mut().unwrap().retain(|_, v| !v.is_null());
        if r["prefix"].is_null() {
            r["prefix"] = json!("");
        }
        if r["name"] == json!("24V") {
            r["fed_by"] = json!("-G01");
        }
    }
    c.exec("wiresettings", json!({"potentials": rows}));
    assert!(!has(&mut c, "power-potential-unfed"), "{:?}", kinds(&mut c));
    let _ = loads;
}

fn loads_supply(c: &mut Client) -> String {
    let doc = c.doc();
    let g = doc.components_tagged("-G01").first().copied().unwrap();
    g.hex()
}

#[test]
fn powergroup_refuses_what_does_not_read_and_with_writes_off() {
    let mut c = writer(SEED);
    for (params, want) in [
        (json!({"devices": ["-Y01"], "group": "Nope"}), "No diversity group Nope"),
        (json!({"name": "Valves", "on_at_once": 0}), "on at once must be 1 to"),
        (json!({"name": "Valves", "factor": 150}), "factor must be"),
        (json!({"name": "Valves", "on_at_once": 2, "factor": 50}), "not both"),
        (json!({"remove": "Nope"}), "No diversity group Nope"),
    ] {
        let before = c.log().len();
        let m = c.refused("execute", json!({"command": "powergroup", "params": params}));
        assert!(m.contains(want), "{m}");
        assert_eq!(c.log().len(), before, "nothing recorded");
    }
    let mut r = reader();
    let m = r.refused("execute", json!({"command": "powergroup", "params": {"name": "Valves", "on_at_once": 4}}));
    assert_eq!(m, policy::WRITES_OFF);
}
