//! Shared fixtures: the example exchange file, read from ECAD's own reference doc so the plugin is tested
//! against the contract as ECAD states it.

use serde_json::Value;

const REFERENCE: &str = include_str!("../../../../../docs/reference/panel-exchange.md");

/// The example exchange file in `docs/reference/panel-exchange.md`.
pub(crate) fn example_text() -> String {
    let start = REFERENCE.find("<!-- exchange example -->").unwrap_or(0);
    let body = &REFERENCE[start..];
    let open = body.find("```json").map(|i| i + "```json".len()).unwrap_or(0);
    let close = body[open..].find("```").map(|i| open + i).unwrap_or(body.len());
    body[open..close].trim().to_string()
}

pub(crate) fn example_value() -> Value {
    serde_json::from_str(&example_text()).unwrap()
}

/// `v` as an exchange file with its fingerprint made right for its content.
pub(crate) fn sealed(mut v: Value) -> String {
    v["fingerprint"] = Value::String(ecad_solidcraft_plugin::exchange::fingerprint_of(&v));
    v.to_string()
}

/// The example with `devices` replaced, sealed.
pub(crate) fn with_devices(devices: Vec<Value>) -> String {
    let mut v = example_value();
    v["devices"] = Value::Array(devices);
    sealed(v)
}

/// The example as project `id` titled `title` exports it, sealed.
pub(crate) fn of_project(id: &str, title: Option<&str>) -> String {
    let mut v = example_value();
    v["project"] = serde_json::json!({"id": id, "name": title});
    sealed(v)
}

/// The list ECAD keeps in the exchange folder, of `panels`: each the exchange file's path there and its text.
pub(crate) fn index_of(panels: &[(&str, &str)]) -> String {
    let panels: Vec<Value> = (panels.iter())
        .map(|(file, text)| {
            let x: Value = serde_json::from_str(text).unwrap();
            serde_json::json!({
                "project": {"id": x["project"]["id"], "title": x["project"]["name"]}, "designation": x["enclosure"]["location"]["designation"],
                "file": file, "exported": "2026-03-04T15:06:07+01:00", "devices": x["devices"].as_array().unwrap().len()
            })
        })
        .collect();
    serde_json::json!({"format": "ecad.panel-index", "version": 1, "panels": panels}).to_string()
}

/// The example's enclosure.
pub(crate) const ENCLOSURE: &str = "enc-00000000000000000000000000000020";

/// The location `+CP1+DOOR`, as both files write one.
pub(crate) fn door_location() -> Value {
    serde_json::json!({"id": "loc-00000000000000000000000000000011", "designation": "+CP1+DOOR"})
}

/// A device on the plate at `at`, of `size`, on the example's rail when `rail` says so.
pub(crate) fn plate_device(n: u32, at: [f64; 2], size: Option<[f64; 3]>, turn: u16, rail: bool) -> Value {
    let rail_id = if rail { Value::from("pni-00000000000000000000000000000040") } else { Value::Null };
    serde_json::json!({
        "across": null, "behind": null, "cut_out": null, "shape": null, "terminals": [], "description": null, "enclosure": ENCLOSURE, "id": format!("cmp-{n:032x}"),
        "location": {"id": "loc-00000000000000000000000000000010", "designation": "+CP1"}, "mounting": if rail { "rail" } else { "plate" },
        "part": {"supplier_part_no": null, "manufacturer": null, "manufacturer_part_no": null}, "pitch": null,
        "placement": {"at": at, "face": "plate", "plate": null, "rail": rail_id, "turn": turn},
        "size": size, "tag": format!("-K{n}")
    })
}

/// A device on the outside of the door at `at`, of `size`, that goes through it by nobody has said how much.
pub(crate) fn door_device(n: u32, at: [f64; 2], size: Option<[f64; 3]>) -> Value {
    let mut d = plate_device(n, at, size, 0, false);
    d["mounting"] = Value::from("door");
    d["placement"]["face"] = Value::from("door-outside");
    d
}

/// A device on `face` at `at`, of `size`, that goes through it with `behind` of its depth.
pub(crate) fn through_device(n: u32, face: &str, at: [f64; 2], size: [f64; 3], behind: f64) -> Value {
    let mut d = door_device(n, at, Some(size));
    (d["placement"]["face"], d["behind"], d["mounting"]) = (face.into(), behind.into(), "wall".into());
    d
}

/// A fitted plate on `face`, its centre at `at`.
pub(crate) fn fitted_plate(n: u32, usage: &str, face: &str, at: [f64; 2], size: [f64; 2]) -> Value {
    serde_json::json!({
        "id": format!("pni-{n:032x}"), "enclosure": ENCLOSURE, "use": usage, "face": face, "at": at, "size": size,
        "part": {"supplier_part_no": null, "manufacturer": null, "manufacturer_part_no": null}
    })
}
