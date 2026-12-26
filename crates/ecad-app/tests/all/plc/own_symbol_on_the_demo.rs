//! On the demo project, a node drawn with the project's own symbol: a symbol made from the built-in CPU is a CPU, so
//! placing it once makes the node, its terminals named as they are printed on the part.

use super::counts_on_the_demo::{H, demo, run};
use crate::canvas::mouse::{Deltas, doc};
use crate::pages::project_panel::take;
use ecad_electrical::plc::node::SlotKind;
use ecad_electrical::plc::slot_kind_of;
use ecad_electrical::symbols::{catalogue, reps};
use ecad_model::DeviceId;
use serde_json::{Value, json};

/// What is printed on the part's terminals, in the order they are drawn.
const PRINTED: [&str; 5] = ["24V", "0V", "PE", "X1 P1", "X1 P2"];

/// The project's own drawing of a CPU: `extra` more terminals than [`PRINTED`].
fn drawing(name: &str, more: &[&str]) -> Value {
    let points: Vec<Value> = PRINTED
        .iter()
        .chain(more)
        .enumerate()
        .map(|(i, l)| json!({"key": format!("T{}", i + 1), "label": l, "at": [-25.0 + 10.0 * i as f64, 15.0]}))
        .collect();
    json!({
        "name": name, "key": "cpu1500",
        "graphics": [{"kind": "polyline", "vertices": [[-30, -15], [30, -15], [30, 10], [-30, 10]], "closed": true}],
        "points": points,
        "slots": [{"text": "tag", "at": [-28, 4]}],
        "defaults": {"prefix": "A"},
    })
}

/// Device `c`'s terminals by the names on them, sorted.
fn terminals(h: &mut H, c: DeviceId) -> Vec<String> {
    let mut v: Vec<String> = doc(h).connection_points_of(c).filter_map(|(_, p)| p.label.as_ref().map(ToString::to_string)).collect();
    v.sort();
    v
}

fn printed(more: &[&str]) -> Vec<String> {
    let mut v: Vec<String> = PRINTED.iter().chain(more).map(|t| (*t).to_string()).collect();
    v.sort();
    v
}

fn device(v: &Value) -> DeviceId {
    DeviceId::parse(v["device"].as_str().unwrap()).unwrap()
}

/// The demo with a page to draw on and the project's own CPU symbol in it: its version.
fn with_own_cpu(deltas: Deltas) -> (tempfile::TempDir, H, Value) {
    let (tmp, mut h) = demo(deltas);
    let page = run(&mut h, "newpage", json!({"title": "PLC"})).unwrap()["page"].as_str().unwrap().to_string();
    h.state_mut().show_page(ecad_model::PageId::parse(&page).unwrap()).unwrap();
    h.run_steps(2);
    let mut new = drawing("CPU 1500", &[]);
    new["from"] = json!(catalogue::by_key("plccpu").unwrap().id.hex());
    let made = run(&mut h, "symbolnew", new).unwrap();
    (tmp, h, made)
}

#[test]
fn a_node_drawn_with_the_projects_own_symbol_is_placed_in_one_step() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h, made) = with_own_cpu(deltas.clone());
    let placed = run(&mut h, "place", json!({"symbol": "cpu1500", "at": [100, 150]})).unwrap();
    let c = device(&placed);
    let d = doc(&mut h);
    assert_eq!(slot_kind_of(&d, c), Some(SlotKind::Cpu), "a node, not a general device");
    assert_eq!(reps::additional(&d, c), [], "drawn once");
    assert!(reps::main_symbol(&d, c).is_some());
    assert_eq!(terminals(&mut h, c), printed(&[]), "named as the part prints them, none counted or added");
    // It takes slots as any node does.
    let v = run(&mut h, "plcadd", json!({"symbol": "plcdi", "node": placed["tag"]})).unwrap();
    assert_eq!(v["node"], json!(c.hex()), "{v}");
    take(&h, &deltas, "own-cpu.png");

    // A new version of the symbol is still a CPU, and brings its new terminal to the node drawn with it.
    let mut edit = drawing("CPU 1500", &["X2 P1"]);
    edit["definition"] = made["definition"].clone();
    run(&mut h, "symboledit", edit).unwrap();
    assert_eq!(slot_kind_of(&doc(&mut h), c), Some(SlotKind::Cpu));
    assert_eq!(terminals(&mut h, c), printed(&["X2 P1"]));
    let again = device(&run(&mut h, "place", json!({"symbol": "cpu1500", "at": [250, 150]})).unwrap());
    assert_eq!(slot_kind_of(&doc(&mut h), again), Some(SlotKind::Cpu));
}

/// A node added on no page, then drawn with the project's own symbol: that is its one drawing and those its terminals.
#[test]
fn a_node_on_no_page_yet_is_drawn_with_the_projects_own_symbol_alone() {
    let (_tmp, mut h, _) = with_own_cpu(std::sync::Arc::default());
    let node = run(&mut h, "plcadd", json!({"symbol": "plccpu"})).unwrap();
    let c = device(&node);
    let placed = run(&mut h, "place", json!({"symbol": "cpu1500", "at": [100, 150], "tag": node["tag"]})).unwrap();
    assert_eq!(device(&placed), c);
    let d = doc(&mut h);
    assert_eq!((reps::additional(&d, c).len(), reps::main_symbol(&d, c).is_some()), (0, true), "{placed}");
    assert_eq!(terminals(&mut h, c), printed(&[]));
}

/// A built-in CPU redrawn as the project's own symbol stays the node it was, with its data and its slots.
#[test]
fn a_cpu_whose_symbol_is_edited_stays_a_node_with_its_data() {
    let (_tmp, mut h, _) = with_own_cpu(std::sync::Arc::default());
    let placed = run(&mut h, "place", json!({"symbol": "plccpu", "at": [100, 150]})).unwrap();
    let c = device(&placed);
    run(&mut h, "setprop", json!({"device": c.hex(), "key": "plc.slots", "value": "8"})).unwrap();
    let was = doc(&mut h).devices()[&c].clone();
    let labels = terminals(&mut h, c);
    let points: Vec<Value> = labels.iter().enumerate().map(|(i, l)| json!({"key": l, "label": l, "at": [-25.0 + 10.0 * i as f64, 15.0]})).collect();
    let mut edit = drawing("CPU 1200", &[]);
    edit["key"] = json!("cpu1200");
    edit["points"] = json!(points);
    edit["definition"] = json!(was.definition.unwrap().hex());
    edit["builtins"] = json!(true);
    run(&mut h, "symboledit", edit).unwrap();
    let now = doc(&mut h).devices()[&c].clone();
    assert_ne!(now.definition, was.definition, "drawn with the project's symbol");
    assert_eq!(now.device_type, was.device_type, "its slots, current and network are kept");
}
