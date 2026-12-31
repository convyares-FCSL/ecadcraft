//! A connector drawn with one half (docs/user/connectors.md, "Place a connector"): pins of a socket or a plug placed on a
//! wire between two coils on the demo project. A half is drawing: the circuit runs on through the pin, so the wire
//! list has a wire on each side of it, and the coils stay on one net.

use serde_json::{Value, json};

use crate::pages::project_panel::{doc, ok};
use crate::shell::on_the_demo::{H, demo};

/// -K09 at (150, 140) and -K10 at (150, 180), clear of the demo's drawing, joined by a wire from -K09:A2 (150, 145)
/// down to -K10:A1 (150, 175).
fn two_coils_wired(h: &mut H) {
    ok(h, r#"place {"symbol":"coil","at":[150,140],"tag":"K09"}"#);
    ok(h, r#"place {"symbol":"coil","at":[150,180],"tag":"K10"}"#);
    ok(h, r#"wire {"points":[[150,145],[150,175]]}"#);
}

/// The wire list's rows that end on the coil -`tag` or on connector `x`.
fn rows_at(h: &mut H, words: &[&str]) -> Vec<Value> {
    let v = h.state_mut().cad.run("wirelist", json!({})).unwrap();
    v["rows"].as_array().cloned().unwrap_or_default().into_iter().filter(|r| words.iter().any(|w| r.to_string().contains(w))).collect()
}

/// The wires of `rows` are on one net.
fn one_net(h: &mut H, rows: &[Value]) -> bool {
    let d = doc(h);
    let conn = d.connectivity();
    let nets: Vec<_> = rows
        .iter()
        .map(|r| r["wire"].as_str().and_then(|w| d.wires().keys().find(|k| k.hex() == w).copied()).and_then(|w| conn.net_of_conductor(w)))
        .collect();
    nets.len() > 1 && nets.iter().all(|n| n.is_some() && *n == nets[0])
}

#[test]
fn one_half_on_a_wire_keeps_the_wire_on_both_sides() {
    for half in ["socket", "plug"] {
        let (_tmp, mut h, _) = demo(&format!("half-{half}"));
        two_coils_wired(&mut h);
        let v = h.state_mut().cad.run("connector", json!({"halves": half, "layout": "pins", "pins": 1, "line": [[140, 160], [160, 160]]})).unwrap();
        h.run_steps(2);
        let x = v["tag"].as_str().map(|t| t.trim_start_matches('-').to_string()).unwrap_or_else(|| panic!("the reply names the connector: {v}"));
        let rows = rows_at(&mut h, &["K09", "K10"]);
        assert_eq!(rows.len(), 2, "{half}: a wire from each coil to the pin: {rows:?}");
        assert!(rows.iter().all(|r| r.to_string().contains(x.as_str())), "{half}: both wires land on the pin: {rows:?}");
        assert!(rows.iter().any(|r| r.to_string().contains("K09")) && rows.iter().any(|r| r.to_string().contains("K10")), "{rows:?}");
        assert!(one_net(&mut h, &rows), "{half}: the circuit runs on through the pin");
    }
}
