//! The power-circuit starters on the demo project: the switch-disconnector (main isolator), the 3-pole MCB, the motor
//! circuit breaker and the overload relay. Search finds them by the words an electrician types, each places as a
//! device of its own kind with its six connection points, and a motor circuit breaker's auxiliary contact shows
//! where its poles are.

use ecad_app::shell::app::App;
use ecad_model::DeviceType;
use ecad_model::objects::devices::{Operator, Protection};
use serde_json::{Value, json};

/// A fresh app with the demo open (the checked-in command list, as `ecad-demo` writes it).
fn demo_app(tag: &str) -> (App, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("ecad-power-symbols-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = crate::checks::ui::demo_file(&dir);
    let mut t = App::new(None).unwrap();
    t.close_project();
    t.open_project(&path).unwrap();
    (t, dir)
}

fn run(t: &mut App, cmd: &str, params: Value) -> Value {
    t.cad.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"))
}

/// The starter rows `symbols {query}` lists.
fn found(t: &mut App, q: &str) -> Vec<Value> {
    run(t, "symbols", json!({"query": q}))["symbols"].as_array().cloned().unwrap_or_default()
}

fn keys(rows: &[Value]) -> Vec<String> {
    rows.iter().filter_map(|r| r["key"].as_str().map(String::from)).collect()
}

/// The page at book position `i` (0 for the first).
fn page(t: &mut App, i: usize) -> Value {
    run(t, "project", json!({}))["pages"][i]["page"].clone()
}

/// The device tagged `tag` and its type.
fn device(t: &mut App, tag: &str) -> (ecad_model::DeviceId, DeviceType) {
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| {
        let d = p.ledger.document();
        let c =
            d.devices().keys().copied().find(|c| ecad_electrical::devices::tags::tag_of(d, *c) == Some(tag)).unwrap_or_else(|| panic!("no {tag}"));
        (c, d.devices()[&c].device_type.clone())
    })
    .unwrap()
}

#[test]
fn search_finds_the_power_symbols_by_everyday_words() {
    let (mut t, dir) = demo_app("search");
    for (words, key) in [
        (&["isolator", "main isolator", "main switch", "switch-disconnector", "disconnector"][..], "isolator3"),
        (&["mcb", "breaker", "3-pole"][..], "mcb3"),
        (&["mpcb", "motor circuit breaker", "motor breaker", "motor protection", "breaker"][..], "mpcb3"),
        (&["overload", "overload relay", "thermal overload", "motor protection"][..], "overload3"),
    ] {
        for q in words {
            assert!(keys(&found(&mut t, q)).contains(&key.to_string()), "{q:?} finds {key}");
        }
    }
    let six = ["1", "2", "3", "4", "5", "6"];
    for (key, prefix) in [("isolator3", "-Q"), ("mcb3", "-Q"), ("mpcb3", "-Q"), ("overload3", "-F")] {
        let rows = found(&mut t, key);
        let row = rows.iter().find(|r| r["key"] == key).unwrap_or_else(|| panic!("{key} listed"));
        assert_eq!(row["prefix"], prefix, "{key}'s tag prefix");
        let labels: Vec<&str> = row["connection_points"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        assert_eq!(labels, six, "{key}'s connection points");
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn each_power_symbol_places_as_a_device_of_its_own_kind() {
    let (mut t, dir) = demo_app("place");
    let first = page(&mut t, 0);
    run(&mut t, "openpage", json!({"page": first}));
    for (key, tag, x) in [("isolator3", "Q10", 200), ("mcb3", "Q11", 240), ("mpcb3", "Q12", 280), ("overload3", "F10", 320)] {
        run(&mut t, "place", json!({"symbol": key, "at": [x, 200], "tag": tag}));
    }
    assert!(
        matches!(device(&mut t, "-Q10").1, DeviceType::Switching(s) if s.operator == Operator::Manual),
        "a switch-disconnector is worked by hand"
    );
    assert!(matches!(device(&mut t, "-Q11").1, DeviceType::Protection(Protection::Mcb(_))), "a 3-pole MCB is an MCB");
    assert!(matches!(device(&mut t, "-Q12").1, DeviceType::Protection(Protection::MotorBreaker(_))), "a motor circuit breaker is its own kind");
    assert!(matches!(device(&mut t, "-F10").1, DeviceType::Protection(Protection::Overload(_))), "an overload relay is its own kind");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_motor_circuit_breakers_aux_contact_shows_where_its_poles_are() {
    let (mut t, dir) = demo_app("aux");
    let (first, second) = (page(&mut t, 0), page(&mut t, 1));
    run(&mut t, "openpage", json!({"page": first}));
    run(&mut t, "place", json!({"symbol": "mpcb3", "at": [280, 200], "tag": "Q12"}));
    run(&mut t, "openpage", json!({"page": second}));
    run(&mut t, "place", json!({"symbol": "no", "at": [300, 200], "tag": "Q12"}));
    let (c, _) = device(&mut t, "-Q12");
    let rows = run(&mut t, "references", json!({"device": c}))["references"].as_array().cloned().unwrap_or_default();
    let numbers = run(&mut t, "project", json!({}))["pages"].as_array().cloned().unwrap_or_default();
    let number = |i: usize| numbers[i]["number"].as_str().unwrap_or_default().to_string();
    assert!(
        rows.iter().any(|r| r["kind"] == "contact" && r["source_page"] == number(1).as_str() && r["target_page"] == number(0).as_str()),
        "the aux contact on page {} shows the breaker's poles on page {}: {rows:?}",
        number(1),
        number(0)
    );
    assert!(rows.iter().any(|r| r["kind"] == "mirror" && r["labels"] == "13/14"), "the breaker's contact table lists the aux contact: {rows:?}");
    let _ = std::fs::remove_dir_all(dir);
}
