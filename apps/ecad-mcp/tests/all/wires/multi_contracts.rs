//! MCP contract: `multiwire` says it all in one call: which wires, their potentials, one of them new, and a type, a colour and
//! a size by hand. One transaction by the agent; and a potential is never chosen by its name where several fit.

use serde_json::{Value, json};

use crate::common::{assert_one_by_agent, writer};

const SEED: u64 = 0x0E_CAD0_0961;

fn potentials(v: &Value) -> Vec<Option<&str>> {
    v["wires"].as_array().unwrap().iter().map(|w| w["potential"].as_str()).collect()
}

#[test]
fn a_whole_set_is_one_call_and_one_transaction_by_the_agent() {
    let mut c = writer(SEED);
    for (x, tag) in [(0, "-X1"), (100, "-X2")] {
        for y in [100, 90, 80] {
            c.exec("place", json!({"symbol": "terminal_block", "at": [x, y], "tag": tag}));
        }
    }
    let before = c.log().len();
    let r = c.exec(
        "multiwire",
        json!({"points": [[0, 100], [100, 100]], "kind": "DC", "conductors": ["+", "0", "-"], "turn": "lanes",
            "add_potentials": [{"name": "-15V", "kind": "dc_minus"}], "wire_type": "Panel wire", "colour": "VT", "size": "0.75"}),
    );
    assert_eq!(potentials(&r), [Some("24V"), Some("0V"), Some("-15V")], "{r}");
    assert_one_by_agent(&mut c, before, "a set of wires");
    let d = c.doc();
    assert_eq!(d.wires().len(), 3);
    for w in d.wires().values() {
        let given =
            (w.wire_type.as_ref().map(ecad_model::StyleRef::text), w.colours.as_ref().map(ToString::to_string), w.size.map(|s| s.to_string()));
        assert_eq!(given, (Some("panel".into()), Some("VT".into()), Some("0.75".into())));
    }
    // One undo takes back the wires and the potential.
    c.exec("undo", json!({}));
    let d = c.doc();
    assert!(d.wires().is_empty() && d.settings().wiring.potential("-15V").is_none());
}

#[test]
fn what_cannot_be_so_is_refused_in_words_and_draws_nothing() {
    let mut c = writer(SEED + 1);
    let before = c.log().len();
    let mut no = |more: Value| {
        let mut p = json!({"points": [[0, 200], [100, 200]]});
        p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        c.refused("execute", json!({"command": "multiwire", "params": p}))
    };
    // L is a phase as well as L1, L2 and L3: which are meant is said, not taken from their names.
    let m = no(json!({"kind": "3P"}));
    assert!(m.contains("Several potentials fit L1: L, L1, L2, L3"), "{m}");
    let m = no(json!({"kind": "DC", "conductors": ["+", "PE"]}));
    assert!(m.contains("no PE in DC"), "{m}");
    let m = no(json!({"kind": "control"}));
    assert!(m.contains("wires"), "{m}");
    let m = no(json!({"kind": "DC", "add_potentials": [{"name": "24v", "kind": "dc_plus"}]}));
    assert!(m.contains("There is a potential 24V already"), "{m}");
    let m = no(json!({"wires": 2, "colour": "tartan"}));
    assert!(m.contains("tartan"), "{m}");
    assert_eq!(c.log().len(), before);
}
