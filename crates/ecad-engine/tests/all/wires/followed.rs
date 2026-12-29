//! What a command says of the wires that follow when it gives their potential another wire (docs/user/wires.md, "The wire a
//! potential takes"): several parts at once, cable cores, a merge and a wire type replaced.

use ecad_electrical::styles::wire::wire_draw;
use ecad_model::{ConnectionPointId, WireId};
use serde_json::{Value, json};

use crate::common::{H, id, pts};

/// A wire at height `y`, on `potential`.
fn wire(h: &mut H, y: f64, potential: &str) -> WireId {
    let _: Vec<ConnectionPointId> = h.points_at(&[(0.0, y), (60.0, y)]);
    id(&h.run("wire", json!({"points": pts(&[(0.0, y), (60.0, y)]), "potential": potential})).unwrap(), "wire")
}

fn set(h: &mut H, w: WireId, key: &str, value: &str) {
    h.run("setprop", json!({"wire": w, "key": key, "value": value})).unwrap();
}

fn new_type(h: &mut H, name: &str) -> String {
    h.run("setstyle", json!({"catalogue": "wire", "new": true, "name": name})).unwrap()["id"].as_str().unwrap().to_string()
}

/// `rewired` of an answer: potential, wires, by hand, and the parts that changed.
fn said(v: &Value) -> Vec<(String, u64, u64, Vec<String>)> {
    let part = |c: &Value| format!("{} {} {}", c["part"].as_str().unwrap(), c["from"].as_str().unwrap_or("-"), c["to"].as_str().unwrap_or("-"));
    let row = |r: &Value| {
        let parts = r["changes"].as_array().unwrap().iter().map(part).collect();
        (r["potential"].as_str().unwrap().to_string(), r["wires"].as_u64().unwrap(), r["by_hand"].as_u64().unwrap(), parts)
    };
    v["rewired"].as_array().map(|a| a.iter().map(row).collect()).unwrap_or_default()
}

fn s(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|p| (*p).to_string()).collect()
}

/// Several parts at once are one line. A wire that keeps one of them by hand and takes another changes too; one that keeps
/// all does not. A core takes the look alone, and its colour is not one set by hand.
#[test]
fn several_parts_are_one_line_and_a_core_takes_the_look_alone() {
    let mut h = H::new(3231);
    let [plain, coloured, both, core] = [20.0, 40.0, 60.0, 80.0].map(|y| wire(&mut h, y, "24V"));
    wire(&mut h, 100.0, "0V");
    set(&mut h, coloured, "colours", "RD");
    set(&mut h, both, "colours", "RD");
    set(&mut h, both, "size", "1");
    h.run("cableslash", json!({"from": [30.0, 78.0], "to": [30.0, 82.0], "tag": "-W1"})).unwrap();
    assert!(!h.doc().cables_of(core).is_empty());
    let v = h.change_potential("24V", &json!({"colour": "OG", "smallest_size": "0.75"})).unwrap();
    assert_eq!(said(&v), [("24V".into(), 2, 2, s(&["colour BU OG", "size 0.5 mm\u{b2} 0.75 mm\u{b2}"]))]);
    assert_eq!(wire_draw(&h.doc(), plain).colour_text().as_deref(), Some("OG"));

    let v = h.change_potential("24V", &json!({"look": {"line_type": "dashed"}})).unwrap();
    assert_eq!(said(&v), [("24V".into(), 4, 0, s(&["look - -"]))], "the core's line too");
    // The same said by the potential as by its wire type draws no wire otherwise.
    let v = h.change_potential("24V", &json!({"look": {"line_type": "dashed", "line_colour": "wire"}})).unwrap();
    assert_eq!(said(&v), []);
    let v = h.change_potential("24V", &json!({"smallest_size": null})).unwrap();
    assert_eq!(said(&v), [("24V".into(), 2, 1, s(&["size 0.75 mm\u{b2} -"]))], "to blank");
    h.check();
}

/// A wire type deleted and replaced at its potentials: a line for each, the wires that had it by hand among them.
#[test]
fn a_wire_type_replaced_says_what_follows_at_each_potential() {
    let mut h = H::new(3232);
    let (a, b) = (new_type(&mut h, "Panel A"), new_type(&mut h, "Panel B"));
    let [_, own, other] = [20.0, 40.0, 60.0].map(|y| wire(&mut h, y, "24V"));
    wire(&mut h, 80.0, "0V");
    for p in ["24V", "0V"] {
        h.change_potential(p, &json!({"wire_type": a})).unwrap();
    }
    h.run("wiretype", json!({"wire": own, "value": a})).unwrap();
    h.run("wiretype", json!({"wire": other, "value": b})).unwrap();
    let v = h.run("deletestyle", json!({"catalogue": "wire", "id": a, "replace_with": "Panel B"})).unwrap();
    let parts = s(&["wire_type Panel A Panel B"]);
    let mut rows = said(&v);
    rows.sort();
    assert_eq!(rows, [("0V".into(), 1, 0, parts.clone()), ("24V".into(), 2, 1, parts)]);
    assert!(h.doc().wires().keys().all(|w| wire_draw(&h.doc(), *w).wire_type.is_some_and(|t| t.text() == b)));
    // One that no potential takes says nothing.
    let c = new_type(&mut h, "Panel C");
    assert_eq!(said(&h.run("deletestyle", json!({"catalogue": "wire", "id": c})).unwrap()), []);
}

/// Merged into a potential with another wire, the wires of the one that goes change; one with the same wire changes none.
#[test]
fn a_merge_counts_the_wires_of_the_potential_that_goes() {
    let mut h = H::new(3233);
    for (y, p) in [(20.0, "24V"), (40.0, "24V"), (60.0, "L1"), (80.0, "0V")] {
        wire(&mut h, y, p);
    }
    let v = h.run("renamepotential", json!({"from": "0V", "to": "24V", "merge": true})).unwrap();
    assert_eq!(said(&v), [], "of one type, colour and size: {v}");
    let v = h.run("renamepotential", json!({"from": "24V", "to": "24VDC"})).unwrap();
    assert_eq!(said(&v), [], "a name alone");
    let v = h.run("renamepotential", json!({"from": "24VDC", "to": "L1", "merge": true})).unwrap();
    let rows = said(&v);
    assert_eq!((rows.len(), rows[0].0.as_str(), rows[0].1), (1, "24VDC", 3), "{rows:?}");
    assert!(rows[0].3.contains(&"size 0.5 mm\u{b2} 2.5 mm\u{b2}".to_string()), "{rows:?}");
}

/// Asked beforehand, a command says what it then answers, and records nothing.
#[test]
fn what_a_command_would_answer_is_what_it_answers() {
    let mut h = H::new(3234);
    for y in [20.0, 40.0] {
        wire(&mut h, y, "24V");
    }
    let mut rows = h.run("wiresettings", json!({})).unwrap()["potentials"].clone();
    for r in rows.as_array_mut().unwrap().iter_mut().filter_map(Value::as_object_mut) {
        r.retain(|_, v| !v.is_null());
        if r["name"] == json!("24V") {
            r.insert("smallest_size".into(), json!("0.75"));
        }
    }
    let (head, params) = (h.head(), json!({"potentials": rows}));
    let p = h.project.clone();
    let would = ecad_engine::commands::would_answer(&mut h.s, &p, "wiresettings", &params).unwrap();
    assert_eq!((h.head(), said(&would).len()), (head, 1), "nothing recorded");
    assert_eq!(h.run("wiresettings", params).unwrap(), would);
    assert_eq!(h.head(), head + 1, "and the next command is run for real");
    assert!(ecad_engine::commands::would_answer(&mut h.s, &p, "wiresettings", &json!({"digits": 99})).is_err());
    h.run("wiresettings", json!({"digits": 3})).unwrap();
    assert_eq!(h.head(), head + 2, "after a refusal too");
}

/// The commands a screen asks about first are those that answer with what follows.
#[test]
fn the_commands_asked_about_are_those_that_say_what_follows() {
    use ecad_engine::commands::{reply_schema_of, specs};
    let says = |id: &str| reply_schema_of(id).is_some_and(|s| s["properties"].get("rewired").is_some());
    let mut ids: Vec<&str> = specs().iter().map(|c| c.id).filter(|id| says(id)).collect();
    let mut asked = ecad_electrical::wires::followed::COMMANDS.to_vec();
    ids.sort_unstable();
    asked.sort_unstable();
    assert_eq!(ids, asked);
}
