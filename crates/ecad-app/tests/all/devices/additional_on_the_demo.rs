//! A PLC CPU drawn again with a project symbol of its own, on the demo (docs/user/devices.md, "Additional main
//! symbols"): placing the symbol with the CPU's tag adds an additional main symbol whose reply names the symbol's
//! points as every other placement does (definition key and label, in the symbol's order), and the CPU's own body
//! stays drawn: an additional main symbol draws the device again, it never removes a drawing the person placed.

use serde_json::{Value, json};

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, params: Value) -> Value {
    let r = h.state_mut().cad.run(id, params).unwrap_or_else(|e| panic!("{id}: {e}"));
    h.run_steps(2);
    r
}

#[test]
fn a_cpu_drawn_again_with_a_project_symbol_replies_with_its_own_points() {
    let (_tmp, mut h, _) = demo("additional-cpu");
    run(
        &mut h,
        "symbolnew",
        json!({
            "name": "Compact CPU", "key": "cpu2",
            "graphics": [{"kind": "polyline", "vertices": [[-20, -10], [20, -10], [20, 10], [-20, 10]], "closed": true}],
            "points": [
                {"key": "L", "label": "L", "at": [-15, 10]},
                {"key": "M", "label": "M", "at": [-5, 10]},
                {"key": "P1R", "label": "P1 R", "at": [5, 10]},
                {"key": "P2R", "label": "P2 R", "at": [15, 10]},
            ],
            "slots": [{"text": "tag", "at": [-18, 6]}],
            "defaults": {"prefix": "A"},
        }),
    );
    let cpu = run(&mut h, "place", json!({"symbol": "plccpu", "at": [40, 250]}));
    let tag = cpu["tag"].as_str().unwrap().to_string();
    let again = run(&mut h, "place", json!({"symbol": "cpu2", "at": [300, 100], "tag": tag}));
    assert_eq!((again["additional"].as_bool(), again["device"].clone()), (Some(true), cpu["device"].clone()), "{again}");

    // The symbol's own points, in its order, by its keys: the same shape a built-in symbol's place gives.
    let points: Vec<(String, String)> = again["connection_points"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["key"].as_str().unwrap_or_default().to_string(), p["label"].as_str().unwrap_or_default().to_string()))
        .collect();
    let want: Vec<(String, String)> =
        [("L", "L"), ("M", "M"), ("P1R", "P1 R"), ("P2R", "P2 R")].iter().map(|(k, l)| (k.to_string(), l.to_string())).collect();
    assert_eq!(points, want, "{again}");

    // Both drawings stay: the CPU's body is its main symbol, the project symbol an additional one.
    let d = doc(&mut h);
    let c: ecad_model::DeviceId = serde_json::from_value(cpu["device"].clone()).unwrap();
    assert_eq!(ecad_electrical::symbols::reps::main_symbol(&d, c), serde_json::from_value(cpu["representation"].clone()).ok());
    let extra: ecad_model::RepresentationId = serde_json::from_value(again["representation"].clone()).unwrap();
    assert_eq!(ecad_electrical::symbols::reps::additional(&d, c), [extra]);

    // To keep only the project symbol: delete the body, then make the project symbol the main one.
    let (page, item) = (d.representations()[&cpu_rep(&cpu)].page, d.representations()[&cpu_rep(&cpu)].items[0]);
    let handle = {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| p.pages[&page].map.item(item)).unwrap().unwrap()
    };
    run(&mut h, "erase", json!({"handles": [handle.hex()]}));
    run(&mut h, "mainsymbol", json!({"representation": extra.hex()}));
    let d = doc(&mut h);
    assert_eq!(ecad_electrical::symbols::reps::main_symbol(&d, c), Some(extra));
    assert!(d.devices().contains_key(&c), "the CPU stays one device");
}

fn cpu_rep(placed: &Value) -> ecad_model::RepresentationId {
    serde_json::from_value(placed["representation"].clone()).unwrap()
}
