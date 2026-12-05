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

/// A device on the plate at `at`, of `size`, on the example's rail when `rail` says so.
pub(crate) fn plate_device(n: u32, at: [f64; 2], size: Option<[f64; 3]>, turn: u16, rail: bool) -> Value {
    let rail_id = if rail { Value::from("pni-00000000000000000000000000000040") } else { Value::Null };
    serde_json::json!({
        "cut_out": null, "description": null, "id": format!("cmp-{n:032x}"), "mounting": if rail { "rail" } else { "plate" },
        "part": {"article_number": null, "manufacturer": null, "part_number": null}, "pitch": null,
        "placement": {"at": at, "face": "plate", "rail": rail_id, "turn": turn},
        "size": size, "tag": format!("-K{n}"), "type_text": null
    })
}

/// A device on the door at `at` (as the door is seen from outside), of `size`.
pub(crate) fn door_device(n: u32, at: [f64; 2], size: Option<[f64; 3]>) -> Value {
    let mut d = plate_device(n, at, size, 0, false);
    d["mounting"] = Value::from("door");
    d["placement"]["face"] = Value::from("door");
    d
}
