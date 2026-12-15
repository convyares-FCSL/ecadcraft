//! The `devices` read as an agent uses it, on the demo: each representation names the symbol it was placed from, a project symbol
//! by its own name as a starter by its key.

use serde_json::json;

use crate::shell::on_the_demo::demo;

/// A device drawn with a symbol made in the project (a project symbol, key `TLAMP`) names that symbol in its `representations` rows, never null. (`deviceprops`
/// gives the same row as `devices` for one device.)
#[test]
fn a_project_symbol_is_named_in_the_devices_read() {
    let (mut h, dir, _) = demo("devices-project-symbol");
    crate::pages::project_panel::ok(&mut h, "newpage {}");
    crate::pages::project_panel::ok(&mut h, "line 300,100 340,100 340,120 300,120 c");
    h.run_steps(3);
    let lines: Vec<String> = h
        .state()
        .cad
        .session
        .doc()
        .unwrap()
        .model
        .iter()
        .filter(|e| e.common.layer != ecad_electrical::pages::frames::LAYER && matches!(e.kind, cadcraft_engine::doc::EntityKind::Line(_)))
        .map(|e| e.handle.hex())
        .collect();
    let made = h
        .state_mut()
        .cad
        .run(
            "makesymbol",
            json!({ "handles": lines, "name": "Test lamp", "key": "TLAMP", "defaults": {"prefix": "P"},
        "points": [{"key": "1", "label": "X1", "at": [300, 110]}, {"key": "2", "label": "X2", "at": [340, 110]}],
        "slots": [{"text": "tag", "at": [345, 110]}] }),
        )
        .expect("a project symbol");
    let _ = made;
    let placed = h.state_mut().cad.run("place", json!({ "symbol": "TLAMP", "at": [300, 160] })).expect("placed by its key");
    let device = placed["device"].as_str().expect("the device").to_string();
    h.run_steps(3);
    let row = h.state_mut().cad.run("deviceprops", json!({ "device": device })).unwrap();
    let symbol = &row["representations"][0]["symbol"];
    assert_eq!(symbol, "TLAMP", "named by its key: {row}");
    // A starter keeps its key.
    let all = h.state_mut().cad.run("devices", json!({"tag": "-K01"})).unwrap();
    let k01 = all["devices"][0].clone();
    assert!(k01["representations"].as_array().unwrap().iter().any(|s| s["symbol"] == "coil"), "{k01}");
    let _ = std::fs::remove_dir_all(&dir);
}
