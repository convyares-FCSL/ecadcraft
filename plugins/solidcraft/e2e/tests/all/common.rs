//! What every test here needs: the programs, or why there are none, a panel's devices made in ECAD, and its cabinet drawn in
//! SolidCraft.

use std::path::PathBuf;

use ecad_solidcraft_e2e::{Mcp, SolidCraft, ecad_mcp, solidcraft_cli};
use serde_json::{Value, json};

use crate::export::{component, ok};

pub(crate) fn exec(ecad: &mut Mcp, command: &str, params: Value) -> Value {
    ecad.tool("execute", json!({"command": command, "params": params})).unwrap_or_else(|e| panic!("{e}"))
}

pub(crate) fn place_device(ecad: &mut Mcp, at: [f64; 2], size: Option<&str>, mounting: &str) -> String {
    let k = exec(ecad, "place", json!({"symbol": "coil", "at": at}));
    let k = k["device"].as_str().unwrap().to_string();
    exec(ecad, "setprop", json!({"device": k, "key": "location", "value": "+CP1"}));
    if let Some(s) = size {
        exec(ecad, "setprop", json!({"device": k, "key": "size", "value": s}));
    }
    exec(ecad, "setprop", json!({"device": k, "key": "mounting", "value": mounting}));
    k
}

/// Say why the test did nothing, on both outputs: cargo still reports a skipped test as `ok`.
pub(crate) fn skip(why: &str) {
    println!("skipped: {why}");
    eprintln!("skipped: {why}");
}

/// SolidCraft's program and ECAD's, or `None` having said which is not there.
pub(crate) fn programs() -> Option<(PathBuf, PathBuf)> {
    let (solidcraft, ecad) = (solidcraft_cli(), ecad_mcp());
    if solidcraft.is_none() {
        skip("SolidCraft is not installed (set SOLIDCRAFT_CLI to its solidcraft-cli)");
    } else if ecad.is_none() {
        skip("ecad-mcp is not built (cargo build -p ecad-mcp, or set ECAD_MCP)");
    }
    solidcraft.zip(ecad)
}

fn number(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("{v} is no number"))
}

/// Draw a part of one's own in the component `parent`: a component with one box, and its id.
pub(crate) fn draw(sc: &mut SolidCraft, parent: &Value, name: &str, [lo, hi]: [[f64; 3]; 2]) -> Value {
    let made = ok(sc.command("component.create", json!({"name": name, "parent": parent, "activate": false})))["component"].clone();
    draw_body(sc, &made, name, [lo, hi]);
    made
}

/// Draw one more body, a box, in the component `within`.
pub(crate) fn draw_body(sc: &mut SolidCraft, within: &Value, name: &str, [lo, hi]: [[f64; 3]; 2]) {
    ok(sc.command("component.activate", json!({"component": within})));
    let [w, d, h] = [0, 1, 2].map(|k| hi[k] - lo[k]);
    let shape = json!({"operation": "new_body", "body_name": name, "corner": lo, "length": w, "width": d, "height": h});
    ok(sc.command("solid.box", shape));
    ok(sc.command("component.activate", json!({"component": 0})));
}

/// What the person called the component with the rails of the plate in it, and that with its trunking.
pub(crate) const RAILS: &str = "DIN rail 35";
pub(crate) const TRUNKING: &str = "Wire duct";

/// Assign the components called `names` as the row `row`, `rails` or `trunking`, in one press.
pub(crate) fn assign_runs(sc: &mut SolidCraft, row: &str, names: &[&str]) -> Value {
    ok(sc.plugin("goto", json!({"device": row})));
    let items: Vec<Value> = names.iter().map(|n| json!({"type": "occurrence", "path": [component(sc, n)["occurrences"][0]["id"]]})).collect();
    ok(sc.command("select.set", json!({"items": items})));
    ok(sc.plugin("assign", json!({})))
}

/// The finished cabinet a person has in 3D before anything is imported: the plate, the door with its cut-outs, an enclosure, the rails
/// in one component and the trunking in another, and a part for each device, all where the export `x` has them. The devices' parts are called as
/// ECAD calls them and say nothing else of it. The plate's lower left corner is the design's zero, and 2 mm of its back are the enclosure's.
pub(crate) fn draw_cabinet(sc: &mut SolidCraft, x: &Value) {
    let root = json!(0);
    let e = &x["enclosure"];
    let pair = |v: &Value| [number(&v[0]), number(&v[1])];
    let (plate, door) = (pair(&e["plate"]), pair(&e["door"]));
    let off = [0, 1].map(|k| (door[k] - plate[k]) / 2.0);
    let size = [0, 1, 2].map(|k| number(&e["size"][k]));
    let front = 4.0 - size[2];
    let inside = front + 2.0;
    draw(sc, &root, "Mounting plate", [[0.0; 3], [plate[0], 2.0, plate[1]]]);
    let low = [0, 1].map(|k| (plate[k] - size[k]) / 2.0);
    let housing = draw(sc, &root, "Enclosure", [[low[0], front, low[1]], [low[0] + size[0], 4.0, low[1] + size[1]]]);
    ok(sc.command("component.activate", json!({"component": housing})));
    let hollow = json!({"operation": "cut", "targets": ["Enclosure"], "corner": [low[0] + 2.0, front, low[1] + 2.0],
                        "length": size[0] - 4.0, "width": size[2] - 2.0, "height": size[1] - 4.0});
    ok(sc.command("solid.box", hollow));
    ok(sc.command("component.activate", json!({"component": 0})));
    let leaf = draw(sc, &root, "Door", [[-off[0], front, -off[1]], [door[0] - off[0], inside, door[1] - off[1]]]);
    ok(sc.command("component.activate", json!({"component": leaf})));
    for c in x["cut_outs"].as_array().unwrap() {
        assert_eq!(c["face"], "door", "the panels here have none in the plate");
        let (at, [w, h]) =
            (pair(&c["at"]), if c["shape"]["round"].is_null() { pair(&c["shape"]["rect"]) } else { [number(&c["shape"]["round"]); 2] });
        let cut = json!({"operation": "cut", "targets": ["Door"], "corner": [at[0] - off[0] - w / 2.0, front, at[1] - off[1] - h / 2.0],
                         "length": w, "width": 2, "height": h});
        ok(sc.command("solid.box", cut));
    }
    ok(sc.command("component.activate", json!({"component": 0})));
    for (kind, holder) in [("rail", RAILS), ("trunking", TRUNKING)] {
        let runs: Vec<&Value> = x["runs"].as_array().unwrap().iter().filter(|r| r["kind"] == kind).collect();
        if runs.is_empty() {
            continue;
        }
        let holder = ok(sc.command("component.create", json!({"name": holder, "parent": 0, "activate": false})))["component"].clone();
        for (n, r) in runs.into_iter().enumerate() {
            let (across, depth) = if kind == "rail" { (35.0, 7.5) } else { (number(&r["width"]), number(&r["depth"])) };
            assert_eq!(r["axis"], "horizontal", "the panels here have no other");
            let from = pair(&r["from"]);
            let block = [[from[0], -depth, from[1] - across / 2.0], [from[0] + number(&r["length"]), 0.0, from[1] + across / 2.0]];
            draw_body(sc, &holder, &format!("{kind} {}", n + 1), block);
        }
    }
    let mut beside = door[0] + 100.0;
    for d in x["devices"].as_array().unwrap() {
        let size = [0, 1, 2].map(|k| d["size"][k].as_f64().unwrap_or(50.0));
        let block = if d["placement"].is_null() {
            beside += 100.0;
            [[beside, -size[2], 0.0], [beside + size[0], 0.0, size[1]]]
        } else {
            let at = pair(&d["placement"]["at"]);
            let on_door = d["placement"]["face"] == "door";
            let at = if on_door { [at[0] - off[0], at[1] - off[1]] } else { at };
            let (back, before) = match (on_door, d["placement"]["rail"].is_null()) {
                (true, _) => (inside + size[2], inside),
                (false, true) => (0.0, -size[2]),
                (false, false) => (-7.5, -7.5 - size[2]),
            };
            [[at[0] - size[0] / 2.0, before, at[1] - size[1] / 2.0], [at[0] + size[0] / 2.0, back, at[1] + size[1] / 2.0]]
        };
        draw(sc, &root, d["tag"].as_str().unwrap(), block);
    }
}

/// Import the panel in `file` into the design open, which has the parts already, and assign the rails and trunking, and the rest by name;
/// what that last did.
pub(crate) fn import_and_assign(sc: &mut SolidCraft, file: &str) -> Value {
    ok(sc.plugin("import", json!({"file": file})));
    let all = ok(sc.command("component.list", json!({})));
    for (row, name) in [("rails", RAILS), ("trunking", TRUNKING)] {
        if all["components"].as_array().unwrap().iter().any(|c| c["name"] == name) {
            assign_runs(sc, row, &[name]);
        }
    }
    ok(sc.plugin("auto-assign", json!({})))
}
