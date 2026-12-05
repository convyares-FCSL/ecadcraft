//! MCP contract: the potentials table's commands through `execute`. `wiresettings` writes a potential's
//! kind and fed by; `renamepotential` moves the row, its wires and its wire type in one transaction by the
//! agent, undone by one undo; a rename onto an existing name needs `merge`; a row that wires carry cannot
//! be left out of the table; with writes off both are refused.

use ecad_engine::agent::policy;
use ecad_model::Op;
use ecad_model::connectivity::wiring::PotentialKind;
use serde_json::{Value, json};

use crate::common::{assert_one_by_agent, writer};
use crate::mcp_contracts::reader;

const SEED: u64 = 0x0E_CAD0_0250;

/// The potentials table as `wiresettings` reads it, with `edit` applied to the row named `name`.
fn table_with(c: &mut crate::mcp_contracts::Client, name: &str, edit: impl Fn(&mut Value)) -> Value {
    let mut rows = c.exec("wiresettings", json!({}))["potentials"].clone();
    for r in rows.as_array_mut().unwrap() {
        // The reply's empty columns are null; the parameters leave them out.
        r.as_object_mut().unwrap().retain(|_, v| !v.is_null());
        if r["prefix"].is_null() {
            r["prefix"] = json!("");
        }
        if r["name"] == json!(name) {
            edit(r);
        }
    }
    rows
}

#[test]
fn a_potentials_kind_and_fed_by_are_written_by_wiresettings() {
    let mut c = writer(SEED);
    let g = c.exec("place", json!({"symbol": "coil", "at": [30, 65]}))["device"].as_str().unwrap().to_string();
    let tag = c.exec("deviceprops", json!({"device": g}))["tag"]["tag"].as_str().unwrap().to_string();
    let rows = table_with(&mut c, "24V", |r| {
        r["kind"] = json!("line");
        r["fed_by"] = json!(tag);
    });
    let before = c.log().len();
    let r = c.exec("wiresettings", json!({"potentials": rows}));
    let row = r["potentials"].as_array().unwrap().iter().find(|p| p["name"] == "24V").cloned().unwrap();
    assert_eq!(row["kind"], json!("line"), "{row}");
    assert_eq!(row["fed_by"], json!(tag), "{row}");
    assert_one_by_agent(&mut c, before, "wiresettings");
    let doc = c.doc();
    let def = doc.settings().wiring.potentials.iter().find(|p| p.name.as_str() == "24V").unwrap();
    assert_eq!(def.kind, Some(PotentialKind::Line));
    assert_eq!(def.fed_by.map(|d| d.hex()), Some(g));
    // A fed by naming no device is refused in words.
    let rows = table_with(&mut c, "24V", |r| r["fed_by"] = json!("-G99"));
    let m = c.refused("execute", json!({"command": "wiresettings", "params": {"potentials": rows}}));
    assert!(m.contains("-G99"), "{m}");
}

#[test]
fn renamepotential_moves_the_row_and_its_wires_in_one_undoable_transaction() {
    let mut c = writer(SEED);
    let w = c.wire_pp(json!({"points": [[200, 20], [260, 20]], "potential": "24V"}))["wire"].as_str().unwrap().to_string();
    let before = c.log().len();
    let r = c.exec("renamepotential", json!({"from": "24V", "to": "24VDC"}));
    assert_eq!(r["wires"], json!(1), "{r}");
    assert_eq!(r["merged"], json!(false), "{r}");
    let t = assert_one_by_agent(&mut c, before, "renamepotential");
    assert!(t.ops.iter().any(|o| matches!(o, Op::SetProjectSettings { .. })), "{:?}", t.ops);
    assert!(t.ops.iter().any(|o| matches!(o, Op::ModifyWire { id, .. } if id.hex() == w)), "{:?}", t.ops);
    let doc = c.doc();
    assert!(doc.settings().wiring.potentials.iter().any(|p| p.name.as_str() == "24VDC"));
    assert!(!doc.settings().wiring.potentials.iter().any(|p| p.name.as_str() == "24V"));
    c.exec("undo", json!({"count": 1}));
    let doc = c.doc();
    assert!(doc.settings().wiring.potentials.iter().any(|p| p.name.as_str() == "24V"), "one undo restores the row");
    assert!(doc.wires().values().all(|x| x.potential.as_ref().is_none_or(|p| p.as_str() == "24V")), "and the wire");
}

#[test]
fn a_rename_onto_an_existing_potential_is_a_merge_only_when_asked() {
    let mut c = writer(SEED);
    c.wire_pp(json!({"points": [[200, 20], [260, 20]], "potential": "24V"}));
    let before = c.log().len();
    let m = c.refused("execute", json!({"command": "renamepotential", "params": {"from": "24V", "to": "0V"}}));
    assert!(m.contains("Merge"), "{m}");
    assert_eq!(c.log().len(), before, "a refusal records nothing");
    let r = c.exec("renamepotential", json!({"from": "24V", "to": "0V", "merge": true}));
    assert_eq!(r["merged"], json!(true), "{r}");
    let doc = c.doc();
    assert_eq!(doc.settings().wiring.potentials.iter().filter(|p| p.name.as_str().eq_ignore_ascii_case("0V")).count(), 1);
    assert!(!doc.settings().wiring.potentials.iter().any(|p| p.name.as_str() == "24V"));
}

#[test]
fn a_potential_that_wires_carry_cannot_be_removed() {
    let mut c = writer(SEED);
    c.wire_pp(json!({"points": [[200, 20], [260, 20]], "potential": "24V"}));
    let rows = table_with(&mut c, "", |_| {});
    let without = |name: &str| Value::Array(rows.as_array().unwrap().iter().filter(|r| r["name"] != json!(name)).cloned().collect());
    let m = c.refused("execute", json!({"command": "wiresettings", "params": {"potentials": without("24V")}}));
    assert!(m.contains("24V is on 1 wire"), "{m}");
    // One no wire carries goes at once.
    let r = c.exec("wiresettings", json!({"potentials": without("L3")}));
    assert!(!r["potentials"].as_array().unwrap().iter().any(|p| p["name"] == "L3"), "{r}");
}

#[test]
fn with_writes_off_the_potentials_commands_are_refused() {
    let mut c = reader();
    for (cmd, params) in [("renamepotential", json!({"from": "24V", "to": "24VDC"})), ("wiresettings", json!({"potentials": []}))] {
        let m = c.refused("execute", json!({"command": cmd, "params": params}));
        assert_eq!(m, policy::WRITES_OFF, "{cmd}");
    }
}
