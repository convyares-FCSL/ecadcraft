//! A potential left out of the checks on supplies and joins (docs/user/wires.md, "Leaving a potential out"), on the demo:
//! which rows go, which stay, and what a release says of it.

use ecad_electrical::checks::Kind;
use serde_json::{Value, json};

use super::miswired::Drawn;

/// Potential `name`'s **Check**, as `wiresettings` takes it: the whole table, one field changed.
fn checked(d: &mut Drawn, name: &str, on: bool) {
    let mut rows = d.run("wiresettings", json!({}))["potentials"].clone();
    for r in rows.as_array_mut().unwrap() {
        let r = r.as_object_mut().unwrap();
        r.retain(|_, v| !v.is_null());
        r.entry("prefix").or_insert(json!(""));
        if r["name"] == json!(name) {
            r.insert("checked".into(), json!(on));
        }
    }
    d.run("wiresettings", json!({"potentials": rows}));
}

/// A strip with a terminal on a line of each of `potentials`, 1, 2, …
fn strip(d: &mut Drawn, potentials: &[&str]) -> Value {
    for (i, p) in potentials.iter().enumerate() {
        let x = 100.0 + 30.0 * i as f64;
        d.place("lamp", &format!("H8{i}1"), [x, 260.0]);
        d.place("lamp", &format!("H8{i}2"), [x, 200.0]);
        d.live(&[[x, 255.0], [x, 205.0]], p);
    }
    let to = 105.0 + 30.0 * (potentials.len() - 1) as f64;
    d.run("terminalblocks", json!({"from": [95, 230], "to": [to, 230]}))["strip"].clone()
}

/// Of two potentials joined, one left out is enough to silence the row; two others joined through it are still reported.
#[test]
fn a_join_is_reported_between_the_potentials_that_are_checked() {
    let mut d = Drawn::new("left-out-join");
    let x = strip(&mut d, &["L1", "L3", "N"]);
    let before = d.rows(Kind::JoinsPotentials);
    d.run("jumperbar", json!({"strip": x, "positions": "1-2"}));
    assert_eq!(d.rows(Kind::JoinsPotentials).len(), before.len() + 1);
    checked(&mut d, "L3", false);
    assert_eq!(d.rows(Kind::JoinsPotentials), before, "L1 to L3, and L3 is left out");
    d.run("jumperbar", json!({"strip": x, "positions": "2-3"}));
    let rows = d.rows(Kind::JoinsPotentials);
    let new: Vec<&String> = rows.iter().filter(|r| !before.contains(r)).collect();
    assert_eq!(new.len(), 1, "{rows:?}");
    assert!(new[0].contains("(L1)") && new[0].contains("(N)") && !new[0].contains("(L3)"), "L1 to N through L3's terminal: {new:?}");
    checked(&mut d, "L3", true);
    assert!(d.rows(Kind::JoinsPotentials).iter().any(|r| r.contains("(L3)")), "checked again, it is back");
}

/// A short circuit on a potential left out has no row; the same one on another potential keeps its row.
#[test]
fn a_short_circuit_on_a_potential_left_out_has_no_row() {
    let mut d = Drawn::new("left-out-short");
    for (tag, x, p) in [("K91", 150.0, "L1"), ("K92", 250.0, "L2")] {
        d.place("coil", tag, [x, 200.0]);
        d.live(&[[x, 205.0], [x + 10.0, 205.0], [x + 10.0, 195.0], [x, 195.0]], p);
    }
    let both = d.rows(Kind::LoadShorted).len();
    checked(&mut d, "L1", false);
    let rows = d.rows(Kind::LoadShorted);
    assert_eq!(rows.len(), both - 1);
    assert!(rows.iter().any(|r| r.contains("K92")) && !rows.iter().any(|r| r.contains("K91")), "{rows:?}");
    let r = d.run("checks", json!({"limit": 1}));
    assert_eq!(r["potentials_not_checked"], json!(["L1"]), "the list says what it leaves out");
    assert_eq!(d.run("prerelease", json!({}))["potentials_not_checked"], json!(["L1"]));
    d.run("u", json!({}));
    assert_eq!(d.rows(Kind::LoadShorted).len(), both, "Undo");
}
