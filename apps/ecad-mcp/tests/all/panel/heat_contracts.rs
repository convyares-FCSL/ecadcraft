//! An enclosure's heat through `execute`, with made-up values (follows "Heat" in `docs/user/power.md`): a
//! heat-transfer entry (`setstyle`), the enclosure's heat conditions (`enclosure`), devices' heat loss,
//! airflow and heater power (`setprop`) each record one transaction as the agent and are undone by one undo;
//! `heat` answers what it can lose and the heater it needs, and reads with writes off; values that do not
//! read are refused in words.

use ecad_engine::agent::policy;
use serde_json::{Value, json};

use crate::common::{assert_one_by_agent, writer};
use crate::mcp_contracts::reader;

const SEED: u64 = 0x25_0005;

fn close(v: &Value, want: f64) -> bool {
    v.as_f64().is_some_and(|x| (x - want).abs() < 0.05)
}

/// `-A01` with 20 W and fan `-E10` of 100 m³/h at +CAB1, a 5.5 W/m²K entry, and +CAB1's 800 × 1200 × 300
/// enclosure on a wall at 35 °C with a 40 °C limit using it.
fn cabinet(c: &mut crate::common::Client) -> (String, String) {
    let a = c.exec("place", json!({"symbol": "coil", "at": [100, 100]}))["device"].as_str().unwrap().to_string();
    let fan = c.exec("place", json!({"symbol": "coil", "at": [150, 100]}))["device"].as_str().unwrap().to_string();
    for d in [&a, &fan] {
        c.exec("setprop", json!({"device": d, "key": "location", "value": "+CAB1"}));
    }
    let before = c.log().len();
    c.exec("setprop", json!({"device": a, "key": "heat_loss", "value": "20 W"}));
    assert_one_by_agent(c, before, "setprop heat loss");
    c.exec("setprop", json!({"device": fan, "key": "climate", "value": "fan"}));
    c.exec("setprop", json!({"device": fan, "key": "airflow", "value": "100 m\u{b3}/h"}));

    let before = c.log().len();
    c.exec(
        "setstyle",
        json!({"catalogue": "heattransfer", "new": true, "name": "Test steel (made up)", "fields": {"k": "5.5", "source": "made up"}}),
    );
    assert_one_by_agent(c, before, "setstyle heattransfer");

    let before = c.log().len();
    c.exec(
        "enclosure",
        json!({"location": "+CAB1", "size": "800x1200x300", "installation": "wall", "ambient": 35, "inside_limit": 40,
               "transfer": "Test steel (made up)"}),
    );
    assert_one_by_agent(c, before, "enclosure heat");
    (a, fan)
}

#[test]
fn an_enclosure_with_a_fan_can_lose_what_its_surface_and_fan_remove() {
    let mut c = writer(SEED);
    let (_, fan) = cabinet(&mut c);
    let all = c.exec("heat", json!({}));
    let e = &all["enclosures"][0];
    assert_eq!(e["enclosure"], json!("+CAB1"), "{all}");
    assert!(close(&e["area"], 2.16) && close(&e["ua"], 11.88), "{e}");
    assert!(close(&e["capacity"], 226.9) && close(&e["heat_loss"], 20.0), "{e}");
    assert_eq!(e["transfer"], json!("Test steel (made up) \u{b7} 5.5 W/m\u{b2}K"), "{e}");
    assert_eq!(e["check"], json!("ok"), "{e}");

    let one = c.exec("heat", json!({"enclosure": "+cab1"}));
    assert_eq!(one["sources"].as_array().map(Vec::len), Some(2), "{one}");
    assert!(close(&one["climate"][0]["per_kelvin"], 33.5) && one["climate"][0]["not_counted"] == json!(""), "{one}");
    assert_eq!(one["faces"].as_array().map(Vec::len), Some(5), "a wall enclosure loses no heat at its back: {one}");

    // Without the fan's airflow only the surface loses heat; one undo brings it back.
    c.exec("setprop", json!({"device": fan, "key": "climate", "value": null}));
    assert!(close(&c.exec("heat", json!({}))["enclosures"][0]["capacity"], 59.4));
    c.exec("undo", json!({"count": 1}));
    assert!(close(&c.exec("heat", json!({}))["enclosures"][0]["capacity"], 226.9));
}

#[test]
fn a_heated_enclosure_names_a_heater_that_is_short() {
    let mut c = writer(SEED);
    let (a, _) = cabinet(&mut c);
    let before = c.log().len();
    c.exec("enclosure", json!({"location": "+CAB1", "heater": {"min_ambient": -10, "min_inside": 5}}));
    assert_one_by_agent(&mut c, before, "enclosure heater");
    let h = c.exec("place", json!({"symbol": "coil", "at": [200, 100]}))["device"].as_str().unwrap().to_string();
    c.exec("setprop", json!({"device": h, "key": "location", "value": "+CAB1"}));
    c.exec("setprop", json!({"device": h, "key": "climate", "value": "heater"}));
    c.exec("setprop", json!({"device": h, "key": "heater_power", "value": "150 W"}));
    let e = c.exec("heat", json!({}))["enclosures"][0].clone();
    assert!(close(&e["heater_needed"], 178.2) && close(&e["heating"], 150.0), "{e}");
    assert_eq!(e["check"], json!("heater short"), "{e}");

    // Not heated: null clears it, in one transaction, and one undo restores it.
    let before = c.log().len();
    c.exec("enclosure", json!({"location": "+CAB1", "heater": null}));
    assert_one_by_agent(&mut c, before, "enclosure heater null");
    assert_eq!(c.exec("heat", json!({}))["enclosures"][0]["heater_needed"], Value::Null);
    c.exec("undo", json!({"count": 1}));
    assert_eq!(c.exec("heat", json!({}))["enclosures"][0]["check"], json!("heater short"));
    let _ = a;
}

#[test]
fn values_that_do_not_read_are_refused_in_words() {
    let mut c = writer(SEED);
    let (a, _) = cabinet(&mut c);
    let refused = |c: &mut crate::common::Client, cmd: &str, params: Value| c.refused("execute", json!({"command": cmd, "params": params}));
    let m = refused(&mut c, "enclosure", json!({"location": "+CAB1", "transfer": "Nope"}));
    assert!(m.contains("No heat-transfer entry \"Nope\""), "{m}");
    let m = refused(&mut c, "enclosure", json!({"location": "+CAB1", "ambient": 400}));
    assert!(m.contains("-60 to 120"), "{m}");
    let m = refused(&mut c, "setprop", json!({"device": a, "key": "heat_loss", "value": "-5"}));
    assert!(m.contains("heat_loss"), "{m}");
    let m = refused(&mut c, "setprop", json!({"device": a, "key": "climate", "value": "fan 100"}));
    assert!(m.contains("filter_fan") && m.contains("air_conditioner") && m.contains("custom"), "{m}");
    let m = refused(&mut c, "setprop", json!({"device": a, "key": "airflow", "value": "100"}));
    assert!(m.contains("fan or filter_fan") && m.contains("Set climate first"), "{m}");
    c.exec("setprop", json!({"device": a, "key": "climate", "value": "air_conditioner"}));
    let m = refused(&mut c, "setprop", json!({"device": a, "key": "cooling_power", "value": "-5"}));
    assert!(m.contains("cooling power must be"), "{m}");
    let one = c.exec("heat", json!({"enclosure": "+CAB1"}));
    let blank = one["climate"].as_array().unwrap().iter().find(|r| r["kind"] == json!("air_conditioner")).unwrap();
    assert_eq!(blank["not_counted"], json!("no cooling power or stated inside temperature or stated ambient temperature typed"), "{one}");
    let m = refused(&mut c, "setstyle", json!({"catalogue": "heattransfer", "new": true, "name": "Hot", "fields": {"k": "500"}}));
    assert!(m.contains("k is W/m²K from 0.1 to 100"), "{m}");
    let m = refused(&mut c, "heat", json!({"enclosure": "+CAB9"}));
    assert!(m.contains("No enclosure at +CAB9"), "{m}");
    // Typed W/K for the whole enclosure.
    c.exec("enclosure", json!({"location": "+CAB1", "transfer": "11.9 W/K"}));
    assert_eq!(c.exec("heat", json!({}))["enclosures"][0]["transfer"], json!("typed"));
}

#[test]
fn with_writes_off_heat_reads_and_the_heat_edits_are_refused() {
    let mut c = reader();
    assert_eq!(c.exec("heat", json!({}))["enclosures"], json!([]));
    for (cmd, params) in [
        ("enclosure", json!({"location": "+CAB1", "ambient": 35})),
        ("setstyle", json!({"catalogue": "heattransfer", "new": true, "name": "Steel"})),
        ("setprop", json!({"device": "-A1", "key": "heat_loss", "value": "20"})),
    ] {
        let m = c.refused("execute", json!({"command": cmd, "params": params}));
        assert_eq!(m, policy::WRITES_OFF, "{cmd}");
    }
}

/// A power supply in +CAB1 derated at its inside temperature (follows "Current" in `docs/user/power.md`):
/// the enclosure's computed one, else the location box's typed panel temperature, which wins.
#[test]
fn a_source_is_derated_at_its_enclosures_inside_temperature() {
    let mut c = writer(SEED + 3);
    let (_, fan) = cabinet(&mut c);
    let g = c.exec("place", json!({"symbol": "psu", "at": [200, 100], "tag": "G01"}))["device"].as_str().unwrap().to_string();
    for (k, v) in [("location", "+CAB1"), ("rating.current", "10 A"), ("derating", "35C 5%/K")] {
        c.exec("setprop", json!({"device": g, "key": k, "value": v}));
    }
    let capacity = |c: &mut crate::common::Client| -> Value {
        let all = c.exec("power", json!({}));
        let row = all["sources"].as_array().unwrap().iter().find(|r| r["source"] == json!("-G01")).cloned();
        row.unwrap_or_else(|| panic!("-G01 in {all}"))["capacity"].clone()
    };
    // 20 W over 45.4 W/K: 35.4 °C inside, 0.98 of 10 A.
    assert!(close(&capacity(&mut c), 9.8), "{}", capacity(&mut c));
    // Without the fan: 36.7 °C, 0.92.
    c.exec("setprop", json!({"device": fan, "key": "climate", "value": null}));
    assert!(close(&capacity(&mut c), 9.2), "{}", capacity(&mut c));
    // A location box at +CAB1 typed at 45 °C wins: 0.5.
    let b = c.exec("locationbox", json!({"location": "+CAB1", "corners": [[80, 60], [260, 140]]}))["aid"].as_str().unwrap().to_string();
    c.exec("setprop", json!({"aids": [b], "key": "panel_temperature", "value": "45"}));
    assert!(close(&capacity(&mut c), 5.0), "{}", capacity(&mut c));
}
