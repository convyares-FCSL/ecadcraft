//! The entries against a stand-in SolidCraft: what they ask it to do, what they refuse, and what the drawing's
//! map says about the components the import made.

use std::collections::BTreeMap;

use ecad_solidcraft_plugin::entries::{MAX_COMMANDS, MAX_REPLY_BYTES};
use ecad_solidcraft_plugin::projection::scale_of;
use ecad_solidcraft_plugin::{Error, Host, execute};
use serde_json::{Value, json};

use crate::common::{door_device, dxf_texts, example_text, example_value, plate_device, sealed, sheet_dxf, with_devices};

const MANIFEST: &str = include_str!("../../../package/plugin.json");
const SHEET: [f64; 2] = [420.0, 297.0];

#[derive(Default)]
struct Component {
    id: i64,
    name: String,
    bodies: Vec<String>,
    properties: Value,
    manufacturer_part_no: Value,
}

/// One view the stand-in drew: the model box it shows (x and z) and where that lands on the sheet.
#[derive(Debug, Clone)]
struct View {
    scale: String,
    extents: ([f64; 2], [f64; 2]),
    boundary: ([f64; 2], [f64; 2]),
}

/// Answers the commands the plugin uses as SolidCraft would for axis-aligned boxes and front views, keeping what
/// it would keep in the design.
#[derive(Default)]
struct Stand {
    calls: Vec<(String, Value)>,
    components: Vec<Component>,
    bodies: BTreeMap<String, ([f64; 3], [f64; 3])>,
    stored: Option<Value>,
    views: Vec<View>,
    writes: Vec<String>,
    file: Option<String>,
    files_refused: bool,
    dxf_bytes: usize,
    no_sheet_size: bool,
}

impl Stand {
    fn with_file(text: String) -> Stand {
        Stand { file: Some(text), dxf_bytes: 100, ..Stand::default() }
    }

    fn import(&mut self, text: &str) -> Value {
        serde_json::from_str(&execute(self, "import", &json!({"exchange": text}).to_string()).unwrap()).unwrap()
    }

    fn drawing(&mut self, params: Value) -> Result<Value, Error> {
        execute(self, "drawing", &params.to_string()).map(|r| serde_json::from_str(&r).unwrap())
    }

    /// Move every body of the component named `name` by `dx` along world X, as a person moving it in 3D would.
    fn shift(&mut self, name: &str, dx: f64) {
        let c = self.components.iter().find(|c| c.name == name).unwrap();
        for b in &c.bodies {
            let bb = self.bodies.get_mut(b).unwrap();
            bb.0[0] += dx;
            bb.1[0] += dx;
        }
    }

    fn component_of_occurrence(&self, occ: &Value) -> Option<&Component> {
        self.components.iter().find(|c| json!(c.id + 1) == *occ)
    }
}

fn v3(v: &Value) -> [f64; 3] {
    [v[0].as_f64().unwrap(), v[1].as_f64().unwrap(), v[2].as_f64().unwrap()]
}

impl Host for Stand {
    fn run(&mut self, command: &str, args: &Value) -> Result<Value, Error> {
        self.calls.push((command.into(), args.clone()));
        Ok(match command {
            "component.create" => {
                let id = 2 * (self.components.len() as i64 + 1);
                self.components.push(Component { id, name: args["name"].as_str().unwrap().into(), ..Component::default() });
                json!({"component": id, "occurrence": id + 1})
            }
            "solid.box" => {
                let lo = v3(&args["corner"]);
                let hi =
                    [lo[0] + args["length"].as_f64().unwrap(), lo[1] + args["width"].as_f64().unwrap(), lo[2] + args["height"].as_f64().unwrap()];
                let name = args["body_name"].as_str().unwrap().to_string();
                self.bodies.insert(name.clone(), (lo, hi));
                self.components.last_mut().unwrap().bodies.push(name);
                json!({})
            }
            "component.metadata.set" => {
                let c = self.components.iter_mut().find(|c| json!(c.id) == args["component"]).unwrap();
                c.properties = args["properties"].clone();
                c.manufacturer_part_no = args["part_number"].clone();
                json!({})
            }
            "component.metadata" => {
                let c = self.components.iter().find(|c| json!(c.id) == args["component"]).unwrap();
                json!({"properties": c.properties, "part_number": c.manufacturer_part_no})
            }
            "component.list" => {
                let mut list = vec![json!({"id": 0, "name": "Design", "bodies": [], "occurrences": []})];
                list.extend(
                    self.components.iter().map(|c| json!({"id": c.id, "name": c.name, "bodies": c.bodies, "occurrences": [{"id": c.id + 1}]})),
                );
                json!({"components": list})
            }
            "inspect.measure" => {
                let bodies: Vec<Value> = self.bodies.iter().map(|(n, (lo, hi))| json!({"name": n, "bbox": {"min": lo, "max": hi}})).collect();
                json!({"bodies": bodies})
            }
            "storage.get" => json!({"document": self.stored}),
            "storage.set" => {
                self.stored = Some(args["document"].clone());
                json!({})
            }
            "drawing.list" => json!({"drawings": []}),
            "drawing.create" if self.no_sheet_size => json!({"sheets": [{"id": 1}]}),
            "drawing.create" => json!({"sheets": [{"id": 1, "size_mm": SHEET}]}),
            "drawing.view.base" => {
                let mut lo = [f64::INFINITY; 2];
                let mut hi = [f64::NEG_INFINITY; 2];
                for occ in args["source"]["occurrences"].as_array().unwrap() {
                    let c = self.component_of_occurrence(&occ[0]).unwrap();
                    for (blo, bhi) in c.bodies.iter().filter_map(|b| self.bodies.get(b).copied()) {
                        lo = [lo[0].min(blo[0]), lo[1].min(blo[2])];
                        hi = [hi[0].max(bhi[0]), hi[1].max(bhi[2])];
                    }
                }
                let text = args["scale"].as_str().unwrap().to_string();
                let s = scale_of(&text).unwrap();
                let at = [args["position_mm"][0].as_f64().unwrap(), args["position_mm"][1].as_f64().unwrap()];
                let half = [(hi[0] - lo[0]) * s / 2.0, (hi[1] - lo[1]) * s / 2.0];
                self.views.push(View {
                    scale: text,
                    extents: (lo, hi),
                    boundary: ([at[0] - half[0], at[1] - half[1]], [at[0] + half[0], at[1] + half[1]]),
                });
                json!({"view": self.views.len()})
            }
            "drawing.view.inspect" => {
                let v = &self.views[args["view"].as_u64().unwrap() as usize - 1];
                json!({
                    "direction": {"x": [1.0, 0.0, 0.0], "y": [0.0, 0.0, 1.0]},
                    "extents": {"min": v.extents.0, "max": v.extents.1},
                    "boundary_mm": {"min": v.boundary.0, "max": v.boundary.1},
                    "settings": {"scale": {"value": v.scale}}
                })
            }
            "drawing.export" => json!({"dxf": sheet_dxf(self.dxf_bytes)}),
            _ => json!({}),
        })
    }
    fn read_file(&mut self, _grant: &str, _path: &str) -> Result<Vec<u8>, Error> {
        if self.files_refused {
            return Err(Error::Permission("no folder is approved for this plugin".into()));
        }
        Ok(self.file.clone().unwrap_or_else(example_text).into_bytes())
    }
    fn write_file(&mut self, _grant: &str, path: &str, _data: &[u8]) -> Result<(), Error> {
        if self.files_refused {
            return Err(Error::Permission("no folder is approved for this plugin".into()));
        }
        self.writes.push(path.into());
        Ok(())
    }
    fn progress(&mut self, _fraction: f32, _message: &str) {}
    fn cancelled(&mut self) -> bool {
        false
    }
}

/// The example with one more device on the plate, with no tag.
fn example_with_an_untagged_device() -> (String, String) {
    let mut v = example_value();
    let mut d = plate_device(0x60, [300.0, 300.0], Some([40.0, 40.0, 40.0]), 0, false);
    d["tag"] = Value::Null;
    let id = d["id"].as_str().unwrap().to_string();
    v["devices"].as_array_mut().unwrap().push(d);
    (sealed(v), id)
}

fn view<'a>(map: &'a Value, looks: &str) -> &'a Value {
    map["views"].as_array().unwrap().iter().find(|v| v["looks_at"] == looks).unwrap()
}

fn in_view<'a>(v: &'a Value, id: &str) -> Option<&'a Value> {
    v["devices"].as_array().unwrap().iter().find(|d| d["id"] == id)
}

/// Each view drawn lies in its half of the sheet, inside the margins' reach.
fn assert_views_fit(h: &Stand) {
    for (i, v) in h.views.iter().enumerate() {
        let half = SHEET[0] / h.views.len() as f64;
        let (lo, hi) = v.boundary;
        assert!(lo[0] >= i as f64 * half && hi[0] <= (i + 1) as f64 * half, "view {i} stays in its place: {v:?}");
        assert!(lo[1] >= 0.0 && hi[1] <= SHEET[1], "view {i} stays on the sheet: {v:?}");
    }
}

#[test]
fn import_names_every_device_by_tag_and_carries_its_ecad_id() {
    let mut h = Stand::default();
    let reply = h.import(&example_text());
    assert_eq!(reply["devices"], 3);
    let ids: Vec<&str> =
        h.calls.iter().filter(|(c, _)| c == "component.metadata.set").filter_map(|(_, a)| a["properties"]["ecad.device"].as_str()).collect();
    assert_eq!(ids.len(), 3);
    assert!(ids.contains(&"cmp-00000000000000000000000000000051"));
    let names: Vec<&str> = h.calls.iter().filter(|(c, _)| c == "component.create").filter_map(|(_, a)| a["name"].as_str()).collect();
    assert!(names.contains(&"-K01") && names.contains(&"-S01") && names.contains(&"-F01"));
    assert_eq!(h.stored.as_ref().unwrap()["panel"]["fingerprint"], reply["fingerprint"]);
}

#[test]
fn import_from_the_approved_folder_and_a_second_import_is_refused() {
    let mut h = Stand::default();
    execute(&mut h, "import", &json!({"file": "+CP1.panel.json"}).to_string()).unwrap();
    let again = execute(&mut h, "import", &json!({"file": "+CP1.panel.json"}).to_string());
    assert!(matches!(again, Err(Error::Unsupported(s)) if s.contains("+CP1")));
}

#[test]
fn import_refuses_a_panel_too_large_for_one_run_before_making_anything() {
    let devices = (0..1500).map(|n| plate_device(n, [100.0, 100.0], Some([10.0, 10.0, 10.0]), 0, false)).collect();
    let mut h = Stand::default();
    let r = execute(&mut h, "import", &json!({"exchange": with_devices(devices)}).to_string());
    assert!(matches!(r, Err(Error::Unsupported(s)) if s.contains("commands")));
    assert!(h.calls.iter().all(|(c, _)| c != "component.create"));
}

#[test]
fn drawing_needs_an_imported_panel_and_import_needs_one_source() {
    let mut h = Stand::default();
    assert!(matches!(execute(&mut h, "drawing", "{}"), Err(Error::Unsupported(_))));
    assert!(matches!(execute(&mut h, "import", "{}"), Err(Error::Invalid { .. })));
    assert!(matches!(execute(&mut h, "nothing", "{}"), Err(Error::Invalid { .. })));
}

#[test]
fn the_drawing_maps_each_device_on_the_view_of_its_face_as_imported() {
    let (text, untagged) = example_with_an_untagged_device();
    let mut h = Stand::with_file(text.clone());
    let imported = h.import(&text);
    let reply = h.drawing(json!({})).unwrap();
    let map = &reply["map"];
    assert_eq!(map["built_from"], imported["fingerprint"], "built from the export it imported");
    assert_eq!(map["enclosure"], example_value()["enclosure"]["id"]);
    let (plate, door) = (view(map, "plate"), view(map, "door"));
    let (k01, s01, f01) = ("cmp-00000000000000000000000000000051", "cmp-00000000000000000000000000000052", "cmp-00000000000000000000000000000053");
    assert!(in_view(plate, k01).is_some() && in_view(door, k01).is_none(), "a plate device on the plate view only");
    assert!(in_view(door, s01).is_some() && in_view(plate, s01).is_none(), "a door device on the door view only");
    assert!(in_view(plate, f01).is_none() && in_view(door, f01).is_none(), "a device not in panel on no view");
    assert_eq!(in_view(plate, k01).unwrap()["tag"], "-K01");
    let nameless = in_view(plate, &untagged).expect("the untagged device is drawn");
    assert!(nameless.get("tag").is_none(), "a device with no tag has none in the map: {nameless}");
    assert_eq!(reply["not_drawn"], json!([]));
    assert_eq!(h.writes, ["+CP1.dxf", "+CP1.map.json"]);
    assert!(reply["message"].as_str().unwrap().contains("3 devices"), "{}", reply["message"]);
    for (v, drawn) in [plate, door].into_iter().zip(&h.views) {
        assert_eq!(v["scale"].as_f64(), scale_of(&drawn.scale), "each view gives the scale SolidCraft drew it at: {v}");
    }
    assert_views_fit(&h);
}

#[test]
fn each_drawn_tag_is_text_in_its_outline_and_the_drawing_area_leaves_the_border_out() {
    let (text, untagged) = example_with_an_untagged_device();
    let mut h = Stand::with_file(text.clone());
    h.import(&text);
    let reply = h.drawing(json!({"include_dxf": true})).unwrap();
    let map = &reply["map"];
    let texts = dxf_texts(reply["dxf"].as_str().unwrap());
    let mut tagged = 0;
    for v in map["views"].as_array().unwrap() {
        for d in v["devices"].as_array().unwrap() {
            let outline: Vec<[f64; 2]> = d["outline"].as_array().unwrap().iter().map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()]).collect();
            let (lo, hi) = (outline[0], outline[2]);
            let inside = |p: [f64; 2]| p[0] > lo[0] && p[0] < hi[0] && p[1] > lo[1] && p[1] < hi[1];
            match d["tag"].as_str() {
                Some(tag) => {
                    tagged += 1;
                    let t = texts.iter().find(|t| t.1 == tag).unwrap_or_else(|| panic!("{tag} is text in the DXF: {texts:?}"));
                    assert_eq!(t.0, "ECAD-TAGS", "on the layer ECAD hides");
                    assert!(inside(t.2), "{tag} is centred in its outline");
                    assert!((1.8..=3.5).contains(&t.3), "{tag} is {} mm high", t.3);
                }
                None => assert_eq!(d["id"], json!(untagged), "only the untagged device has no tag"),
            }
        }
    }
    assert_eq!(texts.iter().filter(|t| t.0 == "ECAD-TAGS").count(), tagged, "one tag per tagged device drawn");
    // Each view's title under it, on the layer ECAD shows, large enough to read on printed A3.
    let titles: Vec<_> = texts.iter().filter(|t| t.0 == "ECAD-TITLES").collect();
    assert_eq!(titles.iter().map(|t| t.1.as_str()).collect::<Vec<_>>(), ["Mounting plate", "Door"], "{texts:?}");
    for (t, v) in titles.iter().zip(&h.views) {
        let (lo, hi) = v.boundary;
        assert!(t.3 >= 2.5, "{} is {} mm high", t.1, t.3);
        assert!(t.2[1] < lo[1] && t.2[0] > lo[0] && t.2[0] < hi[0], "{} under its view: {:?} and {v:?}", t.1, t.2);
    }
    assert_eq!(texts.len(), tagged + 2, "nothing else");
    let area = &map["sheet"]["drawing_area"];
    let (a, b) = ([area[0][0].as_f64().unwrap(), area[0][1].as_f64().unwrap()], [area[1][0].as_f64().unwrap(), area[1][1].as_f64().unwrap()]);
    assert!(a[0] > 10.0 && a[1] > 10.0 && b[0] < SHEET[0] - 10.0 && b[1] < SHEET[1] - 10.0, "inside the 10 mm border: {area}");
    for v in &h.views {
        let (lo, hi) = v.boundary;
        assert!(lo[0] >= a[0] && lo[1] >= a[1] && hi[0] <= b[0] && hi[1] <= b[1], "the area holds every view: {area} and {v:?}");
    }
    for t in &titles {
        assert!(t.2[1] - t.3 / 2.0 >= a[1] && t.2[0] >= a[0] && t.2[0] <= b[0], "the area holds {}: {area}", t.1);
    }
}

#[test]
fn a_device_moved_past_the_plate_still_leaves_each_view_in_its_place() {
    let mut h = Stand { dxf_bytes: 100, ..Stand::default() };
    h.import(&example_text());
    let first = h.drawing(json!({})).unwrap();
    // The person drags the contactor 900 mm to the right of the plate in 3D.
    h.shift("-K01", 900.0);
    h.views.clear();
    let moved = h.drawing(json!({})).unwrap();
    assert_views_fit(&h);
    let s = |r: &Value| scale_of(r["scale"].as_str().unwrap()).unwrap();
    assert!(s(&moved) < s(&first), "a wider plate view is drawn smaller");
    assert!(in_view(view(&moved["map"], "plate"), "cmp-00000000000000000000000000000051").is_some(), "the moved device is still drawn");
}

/// The map says each device as exported and as it stands in 3D: the same, on both faces and turned, until the person
/// changes it.
#[test]
fn the_map_says_what_each_device_was_built_from_and_how_it_stands_in_3d() {
    let mut turned = plate_device(0x60, [300.0, 300.0], Some([40.0, 80.0, 60.0]), 90, false);
    turned["part"]["manufacturer_part_no"] = json!("PSU-5A");
    let on_door = door_device(0x61, [310.0, 410.0], Some([30.0, 50.0, 20.0]));
    let mut h = Stand { dxf_bytes: 100, ..Stand::default() };
    h.import(&with_devices(vec![turned, on_door, plate_device(0x62, [100.0, 100.0], None, 0, false)]));
    let devices = |h: &mut Stand| h.drawing(json!({})).unwrap()["map"]["devices"].as_array().unwrap().clone();
    let same = devices(&mut h);
    assert_eq!(same.len(), 3);
    for d in &same {
        for key in ["at", "face"] {
            assert_eq!(d["in_3d"]["placement"][key], d["exported"]["placement"][key], "{d}");
        }
        assert_eq!(d["in_3d"]["size"], d["exported"]["size"], "its own size, before its turn; none for a placeholder: {d}");
        assert_eq!(d["in_3d"]["manufacturer_part_no"], d["exported"]["manufacturer_part_no"], "{d}");
    }
    h.shift("-K96", 25.0);
    h.components.iter_mut().find(|c| c.name == "-K96").unwrap().manufacturer_part_no = json!("PSU-10A");
    let moved = devices(&mut h);
    let d = &moved[0];
    let x = |side: &str| d[side]["placement"]["at"][0].as_f64().unwrap();
    assert!((x("in_3d") - x("exported") - 25.0).abs() < 0.01, "{d}");
    assert_ne!(d["in_3d"]["manufacturer_part_no"], d["exported"]["manufacturer_part_no"], "{d}");
}

#[test]
fn a_device_with_nothing_to_draw_is_named_in_the_message() {
    let mut h = Stand { dxf_bytes: 100, ..Stand::default() };
    h.import(&example_text());
    let k01 = h.components.iter().find(|c| c.name == "-K01").unwrap().bodies.clone();
    for b in k01 {
        h.bodies.remove(&b);
    }
    let reply = h.drawing(json!({})).unwrap();
    assert_eq!(reply["not_drawn"], json!(["-K01"]));
    assert!(reply["message"].as_str().unwrap().contains("not on the sheet: -K01"), "{}", reply["message"]);
}

#[test]
fn a_reply_past_one_mib_is_refused_in_words_before_any_file_is_written() {
    let mut h = Stand { dxf_bytes: MAX_REPLY_BYTES, ..Stand::default() };
    h.import(&example_text());
    let r = h.drawing(json!({"include_dxf": true}));
    assert!(matches!(&r, Err(Error::Limit(s)) if s.contains("include_dxf: false")), "{r:?}");
    assert!(h.writes.is_empty(), "no file of a refused run");
    h.drawing(json!({"include_dxf": false})).unwrap();
    assert_eq!(h.writes.len(), 2, "the same sheet without the DXF in the reply is drawn");
}

#[test]
fn a_sheet_with_no_size_and_a_missing_folder_are_refused_in_words() {
    let mut h = Stand::default();
    h.import(&example_text());
    h.no_sheet_size = true;
    assert!(matches!(h.drawing(json!({})), Err(Error::Command { reason, .. }) if reason.contains("sheet size")));
    h.no_sheet_size = false;
    h.files_refused = true;
    assert!(matches!(h.drawing(json!({})), Err(Error::Permission(s)) if s.contains("`panel`") && s.contains("files: false")));
    let mut fresh = Stand { files_refused: true, ..Stand::default() };
    let r = execute(&mut fresh, "import", &json!({"file": "+CP1.panel.json"}).to_string());
    assert!(matches!(r, Err(Error::Permission(s)) if s.contains("`panel`") && s.contains("exchange")));
}

#[test]
fn the_manifest_allows_every_command_the_entries_use_and_the_run_budget_they_count_on() {
    let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    assert_eq!(manifest["runtime"]["limits"]["host_calls"].as_u64(), Some(MAX_COMMANDS as u64), "one budget in the manifest and the code");
    let allowed: Vec<&str> = manifest["runtime"]["commands"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    let mut h = Stand { dxf_bytes: 100, ..Stand::default() };
    h.import(&example_text());
    h.drawing(json!({})).unwrap();
    for (c, _) in &h.calls {
        assert!(allowed.contains(&c.as_str()), "{c} is listed in the manifest");
    }
}
