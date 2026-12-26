//! Locations across the 3D link: the export gives each device's own location and each entry's enclosure, for a cabinet at
//! the top level (`+CP1`) and for one under another location (`+CP1+A`), and a location renamed or changed in ECAD since the
//! export is named by tag.

use crate::common::{H, id, place, tmp_dir};

use ecad_model::PageId;
use serde_json::{Value, json};

const SEED: u64 = 0x25_0506;
const DXF: &str = "0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nVISIBLE\n10\n10\n20\n10\n11\n200\n21\n10\n0\nENDSEC\n0\nEOF\n";

/// Cabinet `cabinet` with one device in its `+DOOR` and one in its `+RAIL1`, both in panel; the devices' ids.
fn cabinet(cabinet: &str) -> (H, [String; 2]) {
    let mut h = H::new(SEED);
    let mut ids = Vec::new();
    for (i, part) in ["+DOOR", "+RAIL1"].into_iter().enumerate() {
        let d = place(&mut h, "coil", (100.0 + 60.0 * i as f64, 100.0))["device"].as_str().unwrap().to_string();
        for (key, value) in [("location", format!("{cabinet}{part}")), ("size", "18x90x70".into())] {
            h.run("setprop", json!({"device": d, "key": key, "value": value})).unwrap();
        }
        ids.push(d);
    }
    let layout: PageId = id(&h.run("newpage", json!({"location": cabinet})).unwrap(), "page");
    h.run("rail", json!({"location": cabinet, "from": [20, 300], "length": 400})).unwrap();
    for (i, d) in ids.iter().enumerate() {
        h.run("placefootprint", json!({"device": d, "page": layout, "at": [100 + 100 * i, 300]})).unwrap();
    }
    (h, ids.try_into().unwrap())
}

fn export(h: &mut H, cabinet: &str) -> Value {
    h.run("panelexport", json!({"location": cabinet})).unwrap()["exchange"].clone()
}

/// The map a 3D program makes of export `x`, with nothing changed in 3D.
fn map_of(x: &Value) -> Value {
    let devices = x["devices"].as_array().unwrap();
    let outlines: Vec<Value> = devices
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let l = 20.0 + 50.0 * i as f64;
            json!({"id": d["id"], "tag": d["tag"], "enclosure": d["enclosure"], "location": d["location"],
                "outline": [[l, 20], [l + 40.0, 20], [l + 40.0, 80], [l, 80]]})
        })
        .collect();
    let built: Vec<Value> = devices
        .iter()
        .map(|d| json!({"id": d["id"], "enclosure": d["enclosure"], "location": d["location"], "exported": {"size": d["size"]}}))
        .collect();
    json!({
        "format": "ecad.panel-drawing", "version": 3, "dxf": super::mark(DXF), "built_from": x["fingerprint"], "enclosure": x["enclosure"]["id"],
        "sheet": {"name": "Panel", "size": [420, 297]},
        "views": [{"name": "Plate", "looks_at": "plate", "devices": outlines}], "devices": built
    })
}

/// The status word and the lines of what changed.
fn says(h: &mut H, page: PageId) -> (String, Vec<String>) {
    let v = h.run("underlayinfo", json!({"page": page})).unwrap();
    (v["status"].as_str().unwrap().to_string(), serde_json::from_value(v["changes"].clone()).unwrap())
}

/// The drawing of `cabinet` placed from its two files in a folder named `what`.
fn placed(h: &mut H, cabinet: &str, what: &str) -> (PageId, std::path::PathBuf) {
    let map = map_of(&export(h, cabinet));
    let dir = tmp_dir(what);
    let file = dir.join("panel.dxf");
    std::fs::write(&file, DXF).unwrap();
    std::fs::write(dir.join("panel.map.json"), map.to_string()).unwrap();
    (id(&h.run("underlay", json!({"location": cabinet, "path": file.to_str().unwrap()})).unwrap(), "page"), dir)
}

#[test]
fn every_entry_of_the_export_names_its_cabinet_and_each_device_its_own_location() {
    for code in ["+CP1", "+CP1+A"] {
        let (mut h, _) = cabinet(code);
        let x = export(&mut h, code);
        let cabinet_id = &x["enclosure"]["id"];
        assert_eq!(x["enclosure"]["location"]["designation"], json!(code), "{x}");
        let where_: Vec<&str> = x["devices"].as_array().unwrap().iter().map(|d| d["location"]["designation"].as_str().unwrap()).collect();
        assert_eq!(where_, [format!("{code}+DOOR"), format!("{code}+RAIL1")]);
        let doc = h.doc();
        for d in x["devices"].as_array().unwrap() {
            let l = ecad_model::LocationId::parse(d["location"]["id"].as_str().unwrap().strip_prefix("loc-").unwrap()).unwrap();
            assert_eq!(doc.project().location_designation(l).as_deref(), d["location"]["designation"].as_str(), "the id is that location's");
        }
        for list in ["devices", "runs", "cut_outs"] {
            assert!(x[list].as_array().unwrap().iter().all(|e| e["enclosure"] == *cabinet_id), "{list}: {x}");
        }
        assert!(!x["runs"].as_array().unwrap().is_empty());
    }
}

/// Two cabinets under one location are each their own: neither takes the other's devices.
#[test]
fn cabinets_under_one_location_export_their_own_devices() {
    let (mut h, _) = cabinet("+CP1+A");
    let d = place(&mut h, "coil", (300.0, 100.0))["device"].as_str().unwrap().to_string();
    h.run("setprop", json!({"device": d, "key": "location", "value": "+CP1+B"})).unwrap();
    h.run("newpage", json!({"location": "+CP1+B"})).unwrap();
    let (a, b) = (export(&mut h, "+CP1+A"), export(&mut h, "+CP1+B"));
    assert_eq!((a["devices"].as_array().unwrap().len(), b["devices"].as_array().unwrap().len()), (2, 1));
    assert_eq!(b["devices"][0]["location"], b["enclosure"]["location"], "a device in the cabinet itself");
    assert_ne!(a["enclosure"]["id"], b["enclosure"]["id"]);
}

#[test]
fn a_location_renamed_or_changed_since_the_export_is_named_by_tag() {
    for code in ["+CP1", "+CP1+A"] {
        let (mut h, [door, _]) = cabinet(code);
        let (page, dir) = placed(&mut h, code, "underlay-locations");
        assert_eq!(says(&mut h, page), ("current".into(), vec![]));

        h.run("designationedit", json!({"aspect": "location", "code": format!("{code}+DOOR"), "to": "+FRONT"})).unwrap();
        let renamed = format!("-K01: location renamed, {code}+DOOR → {code}+FRONT");
        assert_eq!(says(&mut h, page), ("out of date".into(), vec![renamed]));

        h.run("setprop", json!({"device": door, "key": "location", "value": format!("{code}+RAIL1")})).unwrap();
        assert_eq!(says(&mut h, page).1, [format!("-K01: location {code}+DOOR → {code}+RAIL1")]);

        // Out of the cabinet altogether: still where it went, not `removed`.
        h.run("setprop", json!({"device": door, "key": "location", "value": "+FIELD"})).unwrap();
        assert_eq!(says(&mut h, page).1, [format!("-K01: location {code}+DOOR → +FIELD")]);
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// The cabinet's own rename reaches every device in it.
#[test]
fn a_renamed_cabinet_renames_the_location_of_each_device() {
    let (mut h, _) = cabinet("+CP1+A");
    let (page, dir) = placed(&mut h, "+CP1+A", "underlay-cabinet-renamed");
    h.run("designationedit", json!({"aspect": "location", "code": "+CP1+A", "to": "+C"})).unwrap();
    let said = says(&mut h, page).1;
    assert_eq!(said, ["-K01: location renamed, +CP1+A+DOOR → +CP1+C+DOOR", "-K02: location renamed, +CP1+A+RAIL1 → +CP1+C+RAIL1"]);
    let _ = std::fs::remove_dir_all(dir);
}

/// The project keeps no locations with its copy of the map, so a drawing placed from data is out of date with no device
/// named.
#[test]
fn a_drawing_placed_from_data_is_out_of_date_without_saying_whose_location() {
    let (mut h, _) = cabinet("+CP1");
    let map = map_of(&export(&mut h, "+CP1"));
    let page: PageId = id(&h.run("underlay", json!({"location": "+CP1", "dxf": DXF, "map": map.to_string()})).unwrap(), "page");
    assert_eq!(says(&mut h, page), ("from data".into(), vec![]));
    h.run("designationedit", json!({"aspect": "location", "code": "+CP1+DOOR", "to": "+FRONT"})).unwrap();
    let (status, changes) = says(&mut h, page);
    assert_eq!(status, "out of date");
    assert!(changes.len() == 1 && changes[0].starts_with("something else changed"), "{changes:?}");
}

/// A map of the version before is refused with what to do.
#[test]
fn a_map_of_an_older_version_is_refused_in_words() {
    let (mut h, _) = cabinet("+CP1");
    let mut map = map_of(&export(&mut h, "+CP1"));
    map["version"] = json!(1);
    let e = h.run("underlay", json!({"location": "+CP1", "dxf": DXF, "map": map.to_string()})).unwrap_err();
    assert!(e.contains("version 1") && e.contains("export the panel again"), "{e}");
}
