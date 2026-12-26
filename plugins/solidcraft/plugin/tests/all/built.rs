//! A finished cabinet as a person has drawn it before anything is imported, by the places of an exchange file: each part a component,
//! called as the list calls it, that says nothing of ECAD.

use serde_json::{Value, json};

use crate::common::ENCLOSURE;
use crate::entries::{Corners, Stand};

/// What the person called the component with the rails in it, and that with the trunking.
pub(crate) const RAILS: &str = "DIN rail";
pub(crate) const TRUNKING: &str = "Wire duct";

/// The thickness of the plate, the door and the walls.
const SHEET_MM: f64 = 2.0;
/// The side of a device for which the file gives no size.
const UNKNOWN_MM: f64 = 50.0;

fn n(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

/// How far the plate's corner is from the door's, in x and z.
pub(crate) fn door_offset(x: &Value) -> [f64; 2] {
    let (plate, door) = (&x["enclosure"]["plate"], &x["enclosure"]["door"]);
    [0, 1].map(|k| (n(&door[k]) - n(&plate[k])) / 2.0)
}

/// The cabinet of the exchange file `text`. World x and z are the plate's own, its front at y = 0. What has no place in the file stands to
/// the right of the enclosure, and a device on the door stands behind it.
pub(crate) fn build(h: &mut Stand, text: &str) {
    let x: Value = serde_json::from_str(text).unwrap();
    let e = &x["enclosure"];
    let (plate, size) = ([n(&e["plate"][0]), n(&e["plate"][1])], [n(&e["size"][0]), n(&e["size"][1]), n(&e["size"][2])]);
    let lo = [0, 1].map(|k| -(size[k] - plate[k]) / 2.0);
    let hi = [0, 1].map(|k| lo[k] + size[k]);
    let front = 2.0 * SHEET_MM - size[2];
    let part = |h: &mut Stand, parent: i64, name: &str, bodies: Vec<(String, Corners)>| -> i64 {
        let id = h.add(parent, name);
        for (body, corners) in bodies {
            h.components.last_mut().unwrap().bodies.push(body.clone());
            h.bodies.insert(body, corners);
        }
        id
    };
    let wall = |name: &str, a: [f64; 3], b: [f64; 3]| (format!("Enclosure {name}"), (a, b));
    let walls = vec![
        wall("back", [lo[0], SHEET_MM, lo[1]], [hi[0], 2.0 * SHEET_MM, hi[1]]),
        wall("left", [lo[0], front, lo[1]], [lo[0] + SHEET_MM, SHEET_MM, hi[1]]),
        wall("right", [hi[0] - SHEET_MM, front, lo[1]], [hi[0], SHEET_MM, hi[1]]),
        wall("bottom", [lo[0], front, lo[1]], [hi[0], SHEET_MM, lo[1] + SHEET_MM]),
        wall("top", [lo[0], front, hi[1] - SHEET_MM], [hi[0], SHEET_MM, hi[1]]),
    ];
    part(h, 0, "Enclosure", walls);
    let plate_name = "Mounting plate";
    part(h, 0, plate_name, vec![(plate_name.into(), ([0.0; 3], [plate[0], SHEET_MM, plate[1]]))]);
    if e["door"].is_array() {
        let at = door_offset(&x).map(|v| -v);
        let to = [0, 1].map(|k| at[k] + n(&e["door"][k]));
        part(h, 0, "Door", vec![("Door".into(), ([at[0], front, at[1]], [to[0], front + SHEET_MM, to[1]]))]);
    }
    let mut depths = std::collections::BTreeMap::new();
    let runs = x["runs"].as_array().unwrap();
    let mut held = std::collections::BTreeMap::from([(RAILS, vec![]), (TRUNKING, vec![])]);
    for (i, r) in runs.iter().enumerate() {
        let (across, depth) = if r["kind"] == "rail" { (35.0, 7.5) } else { (n(&r["width"]), n(&r["depth"])) };
        depths.insert(r["id"].to_string(), depth);
        let (from, half) = ([n(&r["from"][0]), n(&r["from"][1])], across / 2.0);
        let (a, b) = if r["axis"] == "horizontal" {
            ([from[0], from[1] - half], [from[0] + n(&r["length"]), from[1] + half])
        } else {
            ([from[0] - half, from[1]], [from[0] + half, from[1] + n(&r["length"])])
        };
        let (into, name) = if r["kind"] == "rail" { (RAILS, "Rail") } else { (TRUNKING, "Duct") };
        held.get_mut(into).unwrap().push((format!("{name} {}", i + 1), ([a[0], -depth, a[1]], [b[0], 0.0, b[1]])));
    }
    for (name, bodies) in held.into_iter().filter(|(_, bodies)| !bodies.is_empty()) {
        part(h, 0, name, bodies);
    }
    let mut beside = hi[0] + 20.0;
    for d in x["devices"].as_array().unwrap() {
        let [w, height, depth] = [0, 1, 2].map(|k| d["size"][k].as_f64().unwrap_or(UNKNOWN_MM));
        let name = d["tag"].as_str().or(d["id"].as_str()).unwrap();
        let p = &d["placement"];
        let corners = if p.is_null() {
            let from = beside;
            beside += w + 20.0;
            ([from, -depth, lo[1]], [from + w, 0.0, lo[1] + height])
        } else {
            let (w, height) = if n(&p["turn"]) % 180.0 == 90.0 { (height, w) } else { (w, height) };
            let on_door = p["face"] == "door";
            let off = if on_door { door_offset(&x) } else { [0.0; 2] };
            let at = [0, 1].map(|k| n(&p["at"][k]) - off[k]);
            let rail = depths.get(&p["rail"].to_string()).copied().unwrap_or(0.0);
            let (a, b) = if on_door { (front + SHEET_MM, front + SHEET_MM + depth) } else { (-rail - depth, -rail) };
            ([at[0] - w / 2.0, a, at[1] - height / 2.0], [at[0] + w / 2.0, b, at[1] + height / 2.0])
        };
        part(h, 0, name, vec![(name.into(), corners)]);
    }
}

/// The cabinet of `text` with its panel imported and nothing assigned.
pub(crate) fn imported(text: &str) -> Stand {
    let mut h = Stand::default();
    build(&mut h, text);
    h.import(text);
    h
}

/// Assign the component `name` as `role`, `rails` or `trunking`, as the button leaves it.
pub(crate) fn hold(h: &mut Stand, name: &str, role: &str) {
    let at = h.at(name);
    h.components[at].properties = json!({"ecad.role": role, "ecad.enclosure": ENCLOSURE});
}

/// The cabinet of `text` with its panel imported, every part assigned by its name, and the rails and trunking assigned.
pub(crate) fn assigned(text: &str) -> Stand {
    let mut h = imported(text);
    let r: Value = serde_json::from_str(&ecad_solidcraft_plugin::execute(&mut h, "auto-assign", "{}").unwrap()).unwrap();
    assert_eq!(r["several"], json!([]));
    for (name, role) in [(RAILS, "rails"), (TRUNKING, "trunking")] {
        if h.components.iter().any(|c| c.name == name) {
            hold(&mut h, name, role);
        }
    }
    ecad_solidcraft_plugin::execute(&mut h, "refresh", "{}").unwrap();
    h
}
