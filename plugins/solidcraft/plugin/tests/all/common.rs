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
        "cut_out": null, "description": null, "enclosure": ENCLOSURE, "id": format!("cmp-{n:032x}"),
        "location": {"id": "loc-00000000000000000000000000000010", "designation": "+CP1"}, "mounting": if rail { "rail" } else { "plate" },
        "part": {"supplier_part_no": null, "manufacturer": null, "manufacturer_part_no": null}, "pitch": null,
        "placement": {"at": at, "face": "plate", "rail": rail_id, "turn": turn},
        "size": size, "tag": format!("-K{n}")
    })
}

/// A device on the door at `at` (as the door is seen from outside), of `size`.
pub(crate) fn door_device(n: u32, at: [f64; 2], size: Option<[f64; 3]>) -> Value {
    let mut d = plate_device(n, at, size, 0, false);
    d["mounting"] = Value::from("door");
    d["placement"]["face"] = Value::from("door");
    d
}

/// A sheet's DXF shaped as SolidCraft's export is (header with its handle seed, a layer table, the model space's
/// block record, an entities section holding the border), with comment groups making it `pad` bytes or more.
#[rustfmt::skip]
pub(crate) fn sheet_dxf(pad: usize) -> String {
    let groups: &[(&str, &str)] = &[
        ("0", "SECTION"), ("2", "HEADER"), ("9", "$ACADVER"), ("1", "AC1015"), ("9", "$HANDSEED"), ("5", "20E"), ("0", "ENDSEC"),
        ("0", "SECTION"), ("2", "TABLES"),
        ("0", "TABLE"), ("2", "LAYER"), ("5", "2F"), ("330", "0"), ("100", "AcDbSymbolTable"), ("70", "1"),
        ("0", "LAYER"), ("5", "31"), ("330", "2F"), ("100", "AcDbSymbolTableRecord"), ("100", "AcDbLayerTableRecord"), ("2", "VISIBLE"),
        ("70", "0"), ("62", "7"), ("6", "Continuous"), ("370", "50"), ("390", "27"),
        ("0", "ENDTAB"),
        ("0", "TABLE"), ("2", "BLOCK_RECORD"), ("5", "3C"), ("330", "0"), ("100", "AcDbSymbolTable"), ("70", "1"),
        ("0", "BLOCK_RECORD"), ("5", "20"), ("330", "3C"), ("100", "AcDbSymbolTableRecord"), ("100", "AcDbBlockTableRecord"), ("2", "*Model_Space"),
        ("0", "ENDTAB"), ("0", "ENDSEC"),
        ("0", "SECTION"), ("2", "ENTITIES"),
        ("0", "LWPOLYLINE"), ("5", "41"), ("330", "20"), ("100", "AcDbEntity"), ("8", "VISIBLE"), ("100", "AcDbPolyline"), ("90", "4"), ("70", "1"),
        ("10", "10.0"), ("20", "10.0"), ("10", "410.0"), ("20", "10.0"), ("10", "410.0"), ("20", "287.0"), ("10", "10.0"), ("20", "287.0"),
        ("0", "ENDSEC"), ("0", "EOF"),
    ];
    let mut s = String::new();
    for (c, v) in groups {
        if *c == "0" && *v == "EOF" {
            while s.len() < pad {
                s.push_str("999\r\npadding\r\n");
            }
        }
        s.push_str(&format!("{c:>3}\r\n{v}\r\n"));
    }
    s
}

/// The `TEXT` entities of a DXF: layer, text, alignment point and height.
pub(crate) fn dxf_texts(dxf: &str) -> Vec<(String, String, [f64; 2], f64)> {
    let lines: Vec<&str> = dxf.lines().collect();
    let mut out = Vec::new();
    let mut cur: Option<(String, String, [f64; 2], f64)> = None;
    for g in lines.chunks(2).filter(|c| c.len() == 2) {
        let (c, v) = (g[0].trim(), g[1].trim());
        if c == "0" {
            out.extend(cur.take());
            if v == "TEXT" {
                cur = Some((String::new(), String::new(), [f64::NAN; 2], 0.0));
            }
        } else if let Some(t) = cur.as_mut() {
            match c {
                "8" => t.0 = v.into(),
                "1" => t.1 = v.into(),
                "11" => t.2[0] = v.parse().unwrap(),
                "21" => t.2[1] = v.parse().unwrap(),
                "40" => t.3 = v.parse().unwrap(),
                _ => {}
            }
        }
    }
    out
}
