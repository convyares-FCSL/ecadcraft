//! A drawing from 3D names each device that was moved, resized or given another part, in ECAD since the export or in
//! 3D, from what its map says each device was built from and how it stands in 3D.

use crate::common::{H, id, place};

use ecad_model::PageId;
use serde_json::{Value, json};

const SEED: u64 = 0x25_0504;
const DXF: &str = "0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nVISIBLE\n10\n10\n20\n10\n11\n200\n21\n10\n0\nENDSEC\n0\nEOF\n";

/// `+CP1` with two rails (rail 1 above rail 2) and `-K01`, 18 × 90 × 70 mm with a part, on rail 1.
struct Panel {
    h: H,
    device: String,
    /// The export, and the map a 3D program makes of it with nothing changed in 3D.
    map: Value,
}

fn panel() -> Panel {
    let mut h = H::new(SEED);
    let device = place(&mut h, "coil", (100.0, 100.0))["device"].as_str().unwrap().to_string();
    for (key, value) in
        [("location", "+CP1"), ("size", "18x90x70"), ("mounting", "rail"), ("manufacturer", "ACME"), ("manufacturer_part_no", "PSU-5A")]
    {
        h.run("setprop", json!({"device": device, "key": key, "value": value})).unwrap();
    }
    let layout: PageId = id(&h.run("newpage", json!({"location": "+CP1"})).unwrap(), "page");
    for y in [600, 300] {
        h.run("rail", json!({"location": "+CP1", "from": [20, y], "length": 400})).unwrap();
    }
    h.run("placefootprint", json!({"device": device, "page": layout, "at": [100, 600]})).unwrap();
    let x = h.run("panelexport", json!({"location": "+CP1"})).unwrap();
    let d = &x["exchange"]["devices"][0];
    let map = json!({
        "format": "ecad.panel-drawing", "version": 3, "dxf": super::mark(DXF),
        "built_from": x["fingerprint"], "enclosure": x["exchange"]["enclosure"]["id"],
        "sheet": {"name": "Panel +CP1", "size": [420, 297]},
        "views": [{"name": "Plate", "looks_at": "plate", "devices": [
            {"id": d["id"], "enclosure": d["enclosure"], "location": d["location"], "tag": d["tag"], "outline": [[20, 20], [60, 20], [60, 80], [20, 80]]}]}],
        "devices": [{
            "id": d["id"], "enclosure": d["enclosure"], "location": d["location"],
            "exported": {
                "placement": {"face": d["placement"]["face"], "at": d["placement"]["at"], "rail": d["placement"]["rail"]},
                "size": d["size"], "manufacturer": d["part"]["manufacturer"], "manufacturer_part_no": d["part"]["manufacturer_part_no"],
            },
            "in_3d": {
                "placement": {"face": d["placement"]["face"], "at": d["placement"]["at"]},
                "size": d["size"], "manufacturer_part_no": d["part"]["manufacturer_part_no"],
            }
        }]
    });
    Panel { h, device, map }
}

impl Panel {
    /// The drawing placed with its map, `in_3d` changed as `f` says; its page.
    fn drawn(&mut self, f: impl Fn(&mut Value)) -> PageId {
        let mut map = self.map.clone();
        f(&mut map["devices"][0]["in_3d"]);
        id(&self.h.run("underlay", json!({"location": "+CP1", "dxf": DXF, "map": map.to_string()})).unwrap(), "page")
    }

    fn set(&mut self, key: &str, value: &str) {
        self.h.run("setprop", json!({"device": self.device, "key": key, "value": value})).unwrap();
    }

    fn move_by(&mut self, by: [f64; 2]) {
        self.h.run("panelmove", json!({"device": self.device, "by": by})).unwrap();
    }

    /// The status word, and the lines of what changed.
    fn says(&mut self, page: PageId) -> (String, Vec<String>) {
        let v = self.h.run("underlayinfo", json!({"page": page})).unwrap();
        (v["status"].as_str().unwrap().to_string(), serde_json::from_value(v["changes"].clone()).unwrap())
    }
}

fn row(h: &mut H) -> Vec<String> {
    ecad_engine::checks::all(&h.doc(), 0.1).into_iter().filter(|c| c.kind.name().starts_with("underlay-")).map(|c| c.what()).collect()
}

#[test]
fn a_device_moved_in_ecad_is_named_with_both_places() {
    let mut p = panel();
    let page = p.drawn(|_| {});
    assert_eq!(p.says(page), ("from data".into(), vec![]), "as exported");
    p.move_by([0.0, -300.0]);
    assert_eq!(p.says(page), ("out of date".into(), vec!["-K01 moved from rail 1 to rail 2".into()]));
    p.move_by([40.0, 300.0]);
    assert_eq!(p.says(page).1, ["-K01 moved on rail 1 from x 100, y 600 mm to x 140, y 600 mm"]);
    assert_eq!(row(&mut p.h), ["+CP1's drawing from 3D: Out of date: 1 device changed; export again"]);
}

#[test]
fn a_device_resized_in_ecad_is_named_with_both_sizes_and_its_depth_only_when_that_changed() {
    let mut p = panel();
    let page = p.drawn(|_| {});
    p.set("size", "36x90x70");
    assert_eq!(p.says(page).1, ["-K01 was 18 × 90 mm, now 36 × 90 mm"]);
    p.set("size", "18x90x82.5");
    assert_eq!(p.says(page).1, ["-K01 was 18 × 90 × 70 mm, now 18 × 90 × 82.5 mm"]);
}

#[test]
fn a_device_given_another_part_is_named_with_both_parts_and_a_blank_says_nothing() {
    let mut p = panel();
    let page = p.drawn(|_| {});
    p.set("manufacturer_part_no", "PSU-10A");
    assert_eq!(p.says(page).1, ["-K01: another part, PSU-5A → PSU-10A"]);
    p.set("manufacturer", "Example Ltd");
    assert_eq!(p.says(page).1, ["-K01: another part, ACME PSU-5A → Example Ltd PSU-10A"]);
    // No part and no size is no data, not another part or size.
    p.set("manufacturer_part_no", "");
    p.set("size", "");
    assert!(p.says(page).1.iter().all(|c| !c.contains("-K01")), "{:?}", p.says(page));
}

#[test]
fn a_device_changed_in_3d_is_named_against_ecads_layout() {
    let mut p = panel();
    let page = p.drawn(|d| {
        d["placement"]["at"] = json!([100, 301.2]);
        d["size"] = json!([36, 90, 70]);
        d["manufacturer_part_no"] = json!("PSU-10A");
    });
    let (status, changes) = p.says(page);
    assert_eq!(status, "differs", "the panel is as exported");
    assert_eq!(
        changes,
        ["-K01 moved in 3D from rail 1 to rail 2", "-K01 was 18 × 90 mm, now 36 × 90 mm in 3D", "-K01: another part in 3D, PSU-5A → PSU-10A"]
    );
    assert_eq!(row(&mut p.h), ["+CP1's drawing from 3D: 1 device changed in 3D"], "one device, whatever changed on it");
    // ECAD follows the 3D in two of the three: only the place still differs.
    p.set("size", "36x90x70");
    p.set("manufacturer_part_no", "PSU-10A");
    assert_eq!(p.says(page).1, ["-K01 moved in 3D from rail 1 to rail 2"]);
    // ECAD moves it elsewhere: each side's move is said.
    p.move_by([100.0, 0.0]);
    assert_eq!(p.says(page).1, ["-K01 moved on rail 1 from x 100, y 600 mm to x 200, y 600 mm", "-K01 moved in 3D from rail 1 to rail 2"]);
}

#[test]
fn a_device_only_moved_in_3d_is_listed_and_raises_no_check() {
    let mut p = panel();
    let page = p.drawn(|d| d["placement"]["at"] = json!([100, 300]));
    assert_eq!(p.says(page), ("differs".into(), vec!["-K01 moved in 3D from rail 1 to rail 2".to_string()]));
    assert!(row(&mut p.h).is_empty(), "laying out in 3D is the usual way");
}

#[test]
fn rounding_in_3d_and_values_the_3d_does_not_give_are_silent() {
    let mut p = panel();
    let page = p.drawn(|d| {
        d["placement"]["at"] = json!([100.3, 599.8]);
        d["size"] = json!([18.2, 89.9, 70.4]);
    });
    assert_eq!(p.says(page), ("from data".into(), vec![]));
    let bare = p.drawn(|d| *d = json!({}));
    assert_eq!(p.says(bare), ("from data".into(), vec![]));
    assert!(row(&mut p.h).is_empty());
}
