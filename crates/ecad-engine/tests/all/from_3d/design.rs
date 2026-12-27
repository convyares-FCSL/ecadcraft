//! A panel's 3D design as the 3D program sends it, made from ECAD's export. The window's tests (`ecad-app`) use it too.

use std::collections::BTreeMap;

use ecad_electrical::panel::drawing_file;
use ecad_electrical::panel::part_view::PartView;
use ecad_model::DeviceId;
use serde_json::{Value, json};

/// The JSON of the drawing file a design made from the export `x` sends, its views and fingerprint still to come.
pub(crate) fn design(x: &Value) -> Value {
    let part = |p: &Value| json!({"manufacturer": p["manufacturer"], "manufacturer_part_no": p["manufacturer_part_no"]});
    // The drawing file does not say which fitted plate a thing is on.
    let without_plate = |v: &Value| {
        let mut out = v.clone();
        out.as_object_mut().and_then(|o| o.remove("plate"));
        out
    };
    let devices: Vec<Value> = (x["devices"].as_array().unwrap().iter())
        .map(|e| {
            let on = &e["placement"];
            let agreed = json!({"face": on["face"], "at": on["at"], "turn": on["turn"]});
            json!({
                "id": e["id"], "enclosure": e["enclosure"], "location": e["location"], "tag": e["tag"], "exported_size": e["size"],
                "part": part(&e["part"]), "placement": without_plate(on), "front": 80.0, "from_left": null, "size": e["size"], "size_from": "measured", "drawn": "detailed",
                "view": "", "agreed": agreed
            })
        })
        .collect();
    let runs: Vec<Value> = (x["runs"].as_array().unwrap().iter())
        .map(|r| {
            let mut out = without_plate(r);
            out["part"] = part(&r["part"]);
            out["length_from"] = json!("measured");
            out["agreed"] = json!({"face": r["face"], "from": r["from"], "axis": r["axis"]});
            out["width"] = json!(35.0);
            out["depth"] = json!(7.5);
            out
        })
        .collect();
    let e = &x["enclosure"];
    let sheet = |size: &Value| if size.is_null() { Value::Null } else { json!({"size": size, "view": ""}) };
    json!({
        "format": "ecad.panel-drawing", "version": 5, "fingerprint": "", "made_by": null, "project": x["project"]["id"],
        "built_from": x["fingerprint"], "drawing_taken": x["drawing_taken"], "cut_outs": [], "fitted_plates": [], "left_out": [], "views": {},
        "devices": devices, "runs": runs,
        "enclosure": {"id": e["id"], "location": e["location"], "size": e["size"], "size_from": "measured", "plate": sheet(&e["plate"]),
            "door": sheet(&e["door"]), "room": e["room"]}
    })
}

/// The bytes a design sends, with a plain view of each part of its size. A device's `lines` are drawn in its view.
pub(crate) fn written(design: &Value) -> Vec<u8> {
    let mut v = design.clone();
    let mut views = BTreeMap::new();
    let mut draw = |owner: &mut Value| {
        let lines = owner.as_object_mut().and_then(|o| o.remove("lines")).unwrap_or(json!([]));
        let Some(s) = owner["size"].as_array() else { return };
        let [w, h] = [&s[0], &s[1]].map(|n| (n.as_f64().unwrap() * 100.0).round() as i64);
        let view = json!({"lines": lines, "outline": [{"holes": [], "outer": {"path": [[0, 0], [w, 0], [w, h], [0, h]]}}], "size": [w, h]});
        let name = PartView::read(&view.to_string()).unwrap().name().hex();
        // The outline from the left of a device on the plate or the door: a plain box of its depth.
        let on = owner["placement"].clone();
        if on["face"].as_str().is_some_and(|f| f == "plate" || f.starts_with("door-")) {
            let high = if matches!(on["turn"].as_i64(), Some(90 | 270)) { w } else { h };
            let deep = (s[2].as_f64().unwrap() * 100.0).round() as i64;
            let outline = json!({"lines": [], "outline": [{"holes": [], "outer": {"path": [[0, 0], [deep, 0], [deep, high], [0, high]]}}], "size": [deep, high]});
            let name = PartView::read(&outline.to_string()).unwrap().name().hex();
            owner["from_left"] = json!(name);
            views.insert(name, outline);
        }
        owner["view"] = json!(name);
        views.insert(name, view);
    };
    draw(&mut v["enclosure"]["plate"]);
    draw(&mut v["enclosure"]["door"]);
    v["devices"].as_array_mut().unwrap().iter_mut().for_each(&mut draw);
    v["views"] = json!(views);
    v["fingerprint"] = json!("0".repeat(64));
    v["fingerprint"] = json!(drawing_file::fingerprint(v.to_string().as_bytes()).unwrap().0);
    v.to_string().into_bytes()
}

/// The entry of device `d` in a design.
pub(crate) fn of(design: &mut Value, d: DeviceId) -> &mut Value {
    let id = json!(ecad_electrical::panel::exchange::device_text(d));
    design["devices"].as_array_mut().unwrap().iter_mut().find(|v| v["id"] == id).unwrap()
}

pub(crate) fn move_to(design: &mut Value, d: DeviceId, x: f64) {
    of(design, d)["placement"]["at"][0] = json!(x);
}
