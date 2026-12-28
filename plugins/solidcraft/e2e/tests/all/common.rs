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

/// The thickness of every sheet of the cabinet.
const SHEET: f64 = 2.0;

/// The lowest and the highest corner of the cabinet `e`, the export's enclosure, in the design.
fn cabinet_box(e: &Value) -> [[f64; 3]; 2] {
    let size = [0, 1, 2].map(|k| number(&e["size"][k]));
    let low = [0, 1].map(|k| (number(&e["plate"][k]) - size[k]) / 2.0);
    [[low[0], 4.0 - size[2], low[1]], [low[0] + size[0], 4.0, low[1] + size[1]]]
}

/// Where the place `at` on `face` is in the design, `out` in front of the sheet's own surface there, as ECAD's reference says a face is seen:
/// written out here for each face, so that neither program is checked by itself.
fn on_face(e: &Value, face: &str, at: [f64; 2], out: f64) -> [f64; 3] {
    let [lo, hi] = cabinet_box(e);
    let door = [0, 1].map(|k| {
        if e["door"].is_null() { [0.0; 2] } else { [0, 1].map(|i| (number(&e["plate"][k]) + [-1.0, 1.0][i] * number(&e["door"][k])) / 2.0) }
    });
    let [x, y] = at;
    match face {
        "plate" => [x, -out, y],
        "door-outside" => [door[0][0] + x, lo[1] - out, door[1][0] + y],
        "door-inside" => [door[0][1] - x, lo[1] + SHEET + out, door[1][0] + y],
        "left-outside" => [lo[0] - out, hi[1] - x, lo[2] + y],
        "left-inside" => [lo[0] + SHEET + out, lo[1] + x, lo[2] + y],
        "right-outside" => [hi[0] + out, lo[1] + x, lo[2] + y],
        "right-inside" => [hi[0] - SHEET - out, hi[1] - x, lo[2] + y],
        "top-outside" => [lo[0] + x, lo[1] + y, hi[2] + out],
        "top-inside" => [lo[0] + x, hi[1] - y, hi[2] - SHEET - out],
        "bottom-outside" => [lo[0] + x, hi[1] - y, lo[2] - out],
        "bottom-inside" => [lo[0] + x, lo[1] + y, lo[2] + SHEET + out],
        "back-outside" => [hi[0] - x, hi[1] + out, lo[2] + y],
        other => panic!("no face {other}"),
    }
}

/// The box of what is `size` wide and high on `face`, its middle at `at`, from `out[0]` to `out[1]` in front of it.
pub(crate) fn block_on(e: &Value, face: &str, at: [f64; 2], size: [f64; 2], out: [f64; 2]) -> [[f64; 3]; 2] {
    let [a, b] = [0, 1].map(|i| on_face(e, face, [0, 1].map(|k| at[k] + [-0.5, 0.5][i] * size[k]), out[i]));
    [[0, 1, 2].map(|k| a[k].min(b[k])), [0, 1, 2].map(|k| a[k].max(b[k]))]
}

/// What ECAD calls the fitted plate `i` of the export `x`.
pub(crate) fn plate_name(x: &Value, i: usize) -> String {
    let all = x["fitted_plates"].as_array().unwrap();
    let usage = all[i]["use"].as_str().unwrap();
    let called = match usage {
        "gland" => "Gland plate",
        "connector" => "Connector plate",
        _ => "Side mounting plate",
    };
    format!("{called} {}", all[..=i].iter().filter(|p| p["use"] == usage).count())
}

/// The finished cabinet a person has in 3D before anything is imported: the plate, the door, an enclosure and the fitted plates with their cut-outs,
/// the rails of the plate in one component and its trunking in another, one of their own for each on another face, called as `rail door-inside`, and
/// a part for each device, all where the export `x` has them. The parts of devices and fitted plates are called as ECAD calls them and say nothing
/// else of it. The plate's lower left corner is the design's zero, and 2 mm of its back are the enclosure's.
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
    let mut fitted = Vec::new();
    for (i, p) in x["fitted_plates"].as_array().unwrap().iter().enumerate() {
        let (name, face) = (plate_name(x, i), p["face"].as_str().unwrap());
        let made = draw(sc, &root, &name, block_on(e, face, pair(&p["at"]), pair(&p["size"]), [0.0, SHEET]));
        fitted.push((p["id"].clone(), name, made));
    }
    for c in x["cut_outs"].as_array().unwrap() {
        let face = c["face"].as_str().unwrap();
        let size = if c["shape"]["round"].is_null() { pair(&c["shape"]["rect"]) } else { [number(&c["shape"]["round"]); 2] };
        let (within, target) = match fitted.iter().find(|(id, ..)| *id == c["plate"]) {
            Some((_, name, made)) => (made, name.as_str()),
            None if face == "plate" => panic!("the panels here have none in the mounting plate"),
            None if face.starts_with("door") => (&leaf, "Door"),
            None => (&housing, "Enclosure"),
        };
        ok(sc.command("component.activate", json!({"component": within})));
        // Through the sheet and a little more on either side; a fitted plate's own lies before the wall.
        let [a, b] = block_on(e, face, pair(&c["at"]), size, [-SHEET - 0.5, SHEET + 0.5]);
        let cut = json!({"operation": "cut", "targets": [target], "corner": a, "length": b[0] - a[0], "width": b[1] - a[1], "height": b[2] - a[2]});
        ok(sc.command("solid.box", cut));
    }
    ok(sc.command("component.activate", json!({"component": 0})));
    let run_block = |r: &Value| {
        let (across, depth) = if r["kind"] == "rail" { (35.0, 7.5) } else { (number(&r["width"]), number(&r["depth"])) };
        let (from, length) = (pair(&r["from"]), number(&r["length"]));
        let (at, size) = if r["axis"] == "horizontal" {
            ([from[0] + length / 2.0, from[1]], [length, across])
        } else {
            ([from[0], from[1] + length / 2.0], [across, length])
        };
        block_on(e, r["face"].as_str().unwrap(), at, size, [0.0, depth])
    };
    for (kind, holder) in [("rail", RAILS), ("trunking", TRUNKING)] {
        let runs: Vec<&Value> = x["runs"].as_array().unwrap().iter().filter(|r| r["kind"] == kind && r["face"] == "plate").collect();
        if runs.is_empty() {
            continue;
        }
        let holder = ok(sc.command("component.create", json!({"name": holder, "parent": 0, "activate": false})))["component"].clone();
        for (n, r) in runs.into_iter().enumerate() {
            draw_body(sc, &holder, &format!("{kind} {}", n + 1), run_block(r));
        }
    }
    for r in x["runs"].as_array().unwrap().iter().filter(|r| r["face"] != "plate") {
        draw(sc, &root, &format!("{} {}", r["kind"].as_str().unwrap(), r["face"].as_str().unwrap()), run_block(r));
    }
    let mut beside = door[0] + 100.0;
    for d in x["devices"].as_array().unwrap() {
        let size = [0, 1, 2].map(|k| d["size"][k].as_f64().unwrap_or(50.0));
        let block = if d["placement"].is_null() {
            beside += 100.0;
            [[beside, -size[2], 0.0], [beside + size[0], 0.0, size[1]]]
        } else {
            let (p, face) = (&d["placement"], d["placement"]["face"].as_str().unwrap());
            let on_rail = if p["rail"].is_null() { 0.0 } else { 7.5 };
            let from = match d["behind"].as_f64() {
                Some(behind) => -behind,
                // Nobody has said how much of it is before the door: none.
                None if face == "door-outside" => -SHEET - size[2],
                None => on_rail,
            };
            let across = if number(&p["turn"]) % 180.0 == 90.0 { [size[1], size[0]] } else { [size[0], size[1]] };
            block_on(e, face, pair(&p["at"]), across, [from, from + size[2]])
        };
        draw(sc, &root, d["tag"].as_str().unwrap(), block);
    }
}

/// Import the panel in `file` into the design open, which has the parts already, and assign the rails and trunking of the plate, and the rest by name;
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
