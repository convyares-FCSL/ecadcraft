//! A cable or a wire named in a command by its printed tag or number (docs/user/devices.md, "Naming a device or a pin in
//! a command").

use crate::common::H;
use serde_json::{Value, json};

fn err(h: &mut H, cmd: &str, p: Value) -> String {
    h.run(cmd, p).unwrap_err().to_string()
}

#[test]
fn a_command_takes_a_cable_by_its_tag_and_a_wire_by_its_number() {
    let mut h = H::numbered(3201);
    let mut wires = Vec::new();
    h.points_at(&[(100.0, 250.0), (100.0, 150.0), (120.0, 250.0), (120.0, 150.0), (200.0, 250.0), (200.0, 150.0), (240.0, 200.0)]);
    for x in [100, 120, 200] {
        let r = h.run("wire", json!({"points": [[x, 250], [x, 150]]})).unwrap();
        wires.push(r["wire"].as_str().unwrap().to_string());
    }
    let number = |h: &mut H, w: &str| h.run("net", json!({"wire": w})).unwrap()["number"].as_str().unwrap().to_string();
    let first = number(&mut h, &wires[0]);
    let cable = h.run("cableslash", json!({"from": [90, 200], "to": [130, 200], "tag": "W01"})).unwrap()["cable"].as_str().unwrap().to_string();

    assert_eq!(h.run("net", json!({"wire": first})).unwrap(), h.run("net", json!({"wire": wires[0]})).unwrap());
    for name in ["-W01", "w1"] {
        assert_eq!(h.run("cablecores", json!({"cable": name})).unwrap(), h.run("cablecores", json!({"cable": cable})).unwrap());
    }
    assert!(err(&mut h, "net", json!({"wire": "nope"})).contains("No wire is numbered nope"));
    assert!(err(&mut h, "cablecores", json!({"cable": "-W77"})).contains("No cable"));

    // A second wire on the same net has the same number: neither is guessed, both are offered.
    let r = h.run("wire", json!({"points": [[200, 150], [240, 200]]})).unwrap();
    let second = r["wire"].as_str().unwrap().to_string();
    let shared = number(&mut h, &wires[2]);
    assert_eq!(shared, number(&mut h, &second));
    let e = err(&mut h, "net", json!({"wire": shared}));
    assert!(e.contains("name one by its ID") && e.contains(&wires[2]) && e.contains(&second), "{e}");
}
