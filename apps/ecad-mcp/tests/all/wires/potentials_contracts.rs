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
        r["kind"] = json!("dc_plus");
        r["fed_by"] = json!(tag);
    });
    let before = c.log().len();
    let r = c.exec("wiresettings", json!({"potentials": rows}));
    let row = r["potentials"].as_array().unwrap().iter().find(|p| p["name"] == "24V").cloned().unwrap();
    assert_eq!(row["kind"], json!("dc_plus"), "{row}");
    assert_eq!(row["fed_by"], json!(tag), "{row}");
    assert_one_by_agent(&mut c, before, "wiresettings");
    let doc = c.doc();
    let def = doc.settings().wiring.potentials.iter().find(|p| p.name.as_str() == "24V").unwrap();
    assert_eq!(def.kind, Some(PotentialKind::DcPlus));
    assert_eq!(def.fed_by.map(|d| d.hex()), Some(g));
    // A fed by naming no device is refused in words.
    let rows = table_with(&mut c, "24V", |r| r["fed_by"] = json!("-G99"));
    let m = c.refused("execute", json!({"command": "wiresettings", "params": {"potentials": rows}}));
    assert!(m.contains("-G99"), "{m}");
}

#[test]
/// Wires name their potential by its row: renaming the row changes no wire, and the wire reads the new name.
fn renamepotential_renames_the_row_and_changes_no_wire() {
    let mut c = writer(SEED);
    let w = c.wire_pp(json!({"points": [[200, 20], [260, 20]], "potential": "24V"}))["wire"].as_str().unwrap().to_string();
    let wire = ecad_model::WireId::parse(&w).unwrap();
    let held = c.doc().wires()[&wire].potential;
    let before = c.log().len();
    let r = c.exec("renamepotential", json!({"from": "24V", "to": "24VDC"}));
    assert_eq!(r["wires"], json!(0), "{r}");
    assert_eq!(r["merged"], json!(false), "{r}");
    let t = assert_one_by_agent(&mut c, before, "renamepotential");
    assert!(matches!(t.ops.as_slice(), [Op::SetProjectSettings { .. }]), "the row alone: {:?}", t.ops);
    let doc = c.doc();
    assert_eq!(doc.wires()[&wire].potential, held, "the wire is unchanged");
    assert_eq!(held.map(|p| doc.settings().wiring.potential_name(p)).as_deref(), Some("24VDC"), "and reads the new name");
    assert!(!doc.settings().wiring.potentials.iter().any(|p| p.name.as_str() == "24V"));
    c.exec("undo", json!({"count": 1}));
    let doc = c.doc();
    assert_eq!(held.map(|p| doc.settings().wiring.potential_name(p)).as_deref(), Some("24V"), "one undo restores the name");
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

/// Following the incoming supply, being left out of the checks, and a split-phase supply are written and read back; what
/// cannot be is refused in words.
#[test]
fn a_potential_follows_is_left_out_and_is_split_phase_by_wiresettings() {
    let mut c = writer(SEED);
    c.exec("setdefault", json!({"key": "wiring.incoming_supply", "value": "120/240 V 1~ 60 Hz"}));
    let row = |v: &Value, name: &str| v["potentials"].as_array().unwrap().iter().find(|p| p["name"] == name).cloned().unwrap();
    let v = c.exec("wiresettings", json!({}));
    let l1 = row(&v, "L1");
    let split = json!({"system": "ac1", "line_to_neutral": 120.0, "line_to_line": 240.0, "frequency": 60.0});
    assert_eq!((&l1["supply"], &l1["follows_incoming"], &l1["checked"]), (&split, &json!(true), &json!(true)), "{l1}");
    // The same supply typed is the row's own.
    let rows = table_with(&mut c, "L1", |r| {
        r["follows_incoming"] = json!(false);
        r["checked"] = json!(false);
    });
    let before = c.log().len();
    let v = c.exec("wiresettings", json!({"potentials": rows}));
    assert_one_by_agent(&mut c, before, "wiresettings");
    let l1 = row(&v, "L1");
    assert_eq!((&l1["supply"], &l1["follows_incoming"], &l1["checked"]), (&split, &json!(false), &json!(false)), "{l1}");
    c.exec("setdefault", json!({"key": "wiring.incoming_supply", "value": "230 V 1~ 50 Hz"}));
    let v = c.exec("wiresettings", json!({}));
    assert_eq!((&row(&v, "L1")["supply"], &row(&v, "L2")["supply"]["line_to_neutral"]), (&split, &json!(230.0)));
    // Back to following, with no supply given.
    let rows = table_with(&mut c, "L1", |r| {
        r["follows_incoming"] = json!(true);
        r.as_object_mut().unwrap().remove("supply");
    });
    let v = c.exec("wiresettings", json!({"potentials": rows}));
    assert_eq!(row(&v, "L1")["supply"]["line_to_neutral"], json!(230.0));
    for (name, edit, word) in [
        ("L1", json!({"supply": "400/230 V 3~", "follows_incoming": true}), "follows_incoming"),
        ("PE", json!({"follows_incoming": true}), "earth"),
        ("L1", json!({"supply": {"system": "ac1", "line_to_neutral": 240, "line_to_line": 120}, "follows_incoming": false}), "line"),
    ] {
        let rows = table_with(&mut c, name, |r| r.as_object_mut().unwrap().extend(edit.as_object().unwrap().clone()));
        let before = c.log().len();
        let m = c.refused("execute", json!({"command": "wiresettings", "params": {"potentials": rows}}));
        assert!(m.contains(word), "{m}");
        assert_eq!(c.log().len(), before, "nothing changed");
    }
    // A PEN is a kind of its own: it follows, and carries the neutral's current back.
    let rows = table_with(&mut c, "PE", |r| {
        r["kind"] = json!("pen");
        r["follows_incoming"] = json!(true);
    });
    let v = c.exec("wiresettings", json!({"potentials": rows}));
    assert_eq!((&row(&v, "PE")["kind"], &row(&v, "PE")["supply"]["line_to_neutral"]), (&json!("pen"), &json!(230.0)));
    let kind = c.doc().settings().wiring.potential("PE").and_then(|p| p.kind).unwrap();
    assert!(kind == PotentialKind::Pen && kind.goes_back() && kind.is_earth() && !kind.feeds());
}
