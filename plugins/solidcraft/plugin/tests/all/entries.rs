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

struct Component {
    id: i64,
    /// The component it is in; 0 is the design.
    parent: i64,
    name: String,
    bodies: Vec<String>,
    properties: Value,
    manufacturer_part_no: Value,
    /// Each placement: its occurrence's id and how far it stands from where its bodies were made.
    placements: Vec<(i64, [f64; 3])>,
}

/// One placement of a component in the world: the occurrences down to it, by id and name, and its offset.
#[derive(Clone)]
struct Placed {
    path: Vec<i64>,
    names: Vec<String>,
    component: usize,
    offset: [f64; 3],
}

type Corners = ([f64; 3], [f64; 3]);

/// One view the stand-in drew: the model box it shows (x and z) and where that lands on the sheet.
#[derive(Debug, Clone)]
struct View {
    scale: String,
    /// The bodies it shows.
    drawn: Vec<String>,
    extents: ([f64; 2], [f64; 2]),
    boundary: ([f64; 2], [f64; 2]),
}

/// Answers the commands the plugin uses as SolidCraft would for axis-aligned boxes and front views, keeping what
/// it would keep in the design.
#[derive(Default)]
struct Stand {
    calls: Vec<(String, Value)>,
    components: Vec<Component>,
    bodies: BTreeMap<String, Corners>,
    /// Bodies that are not plain boxes.
    shaped: Vec<String>,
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

    fn at(&self, name: &str) -> usize {
        self.components.iter().position(|c| c.name == name).unwrap()
    }

    /// Move every body of the component named `name`, as a person moving it in 3D would.
    fn shift(&mut self, name: &str, by: [f64; 3]) {
        for b in self.components[self.at(name)].bodies.clone() {
            let (lo, hi) = self.bodies.get_mut(&b).unwrap();
            for k in 0..3 {
                lo[k] += by[k];
                hi[k] += by[k];
            }
        }
    }

    /// Where the only body of component `name` is.
    fn corners(&self, name: &str) -> Corners {
        self.bodies[&self.components[self.at(name)].bodies[0]]
    }

    /// Move the box of component `name` so its middle is at `x`, `z` and its back at `y`.
    fn stand_at(&mut self, name: &str, x: f64, z: f64, y: f64) {
        let (lo, hi) = self.corners(name);
        self.shift(name, [x - (lo[0] + hi[0]) / 2.0, y - hi[1], z - (lo[2] + hi[2]) / 2.0]);
    }

    fn add(&mut self, parent: i64, name: &str) -> i64 {
        let id = 100 * (self.components.len() as i64 + 1);
        let placements = vec![(id + 1, [0.0; 3])];
        self.components.push(Component {
            id,
            parent,
            name: name.into(),
            bodies: vec![],
            properties: json!({}),
            manufacturer_part_no: Value::Null,
            placements,
        });
        id
    }

    /// Insert a model as a person does: a component of its own inside the component named `into`, with one body.
    fn insert_model(&mut self, into: &str, name: &str, body: Corners) {
        let parent = self.components[self.at(into)].id;
        self.add(parent, name);
        self.components.last_mut().unwrap().bodies.push(name.into());
        self.bodies.insert(name.into(), body);
        self.shaped.push(name.into());
    }

    fn delete_bodies(&mut self, name: &str) {
        let at = self.at(name);
        for b in std::mem::take(&mut self.components[at].bodies) {
            self.bodies.remove(&b);
        }
    }

    fn placed(&self) -> Vec<Placed> {
        let mut out = Vec::new();
        let mut todo = vec![(0, Placed { path: vec![], names: vec![], component: 0, offset: [0.0; 3] })];
        while let Some((id, p)) = todo.pop() {
            for (i, c) in self.components.iter().enumerate().filter(|(_, c)| c.parent == id) {
                for (n, (occ, by)) in c.placements.iter().enumerate() {
                    let mut q = p.clone();
                    q.path.push(*occ);
                    q.names.push(format!("{}:{}", c.name, n + 1));
                    q.component = i;
                    q.offset = [0, 1, 2].map(|k| p.offset[k] + by[k]);
                    out.push(q.clone());
                    todo.push((c.id, q));
                }
            }
        }
        out
    }

    /// Every body in the world: its name there, its name in its component, its placement and its corners. A body of
    /// a further placement is named with the way to it, as SolidCraft names it.
    fn world(&self) -> Vec<(String, String, Vec<i64>, Corners)> {
        let moved = |p: [f64; 3], by: [f64; 3]| [0, 1, 2].map(|k| p[k] + by[k]);
        let mut out = Vec::new();
        for p in self.placed() {
            for b in &self.components[p.component].bodies {
                let Some((lo, hi)) = self.bodies.get(b) else { continue };
                let first = p.names.iter().all(|n| n.ends_with(":1"));
                let name = if first { b.clone() } else { format!("{b} ({})", p.names.join("/")) };
                out.push((name, b.clone(), p.path.clone(), (moved(*lo, p.offset), moved(*hi, p.offset))));
            }
        }
        out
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
                let id = self.add(args["parent"].as_i64().unwrap(), args["name"].as_str().unwrap());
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
                list.extend(self.components.iter().map(|c| {
                    let occurrences: Vec<Value> = (c.placements.iter().enumerate())
                        .map(|(n, (id, _))| json!({"id": id, "component": c.id, "parent": c.parent, "name": format!("{}:{}", c.name, n + 1)}))
                        .collect();
                    json!({"id": c.id, "name": c.name, "parent": c.parent, "bodies": c.bodies, "occurrences": occurrences})
                }));
                json!({"components": list})
            }
            "inspect.measure" => {
                let bodies: Vec<Value> = (self.world().iter())
                    .map(|(n, body, _, (lo, hi))| {
                        let faces = if self.shaped.contains(body) { 9 } else { 6 };
                        json!({"name": n, "bbox": {"min": lo, "max": hi}, "faces": faces, "face_types": {"plane": faces}})
                    })
                    .collect();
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
                let paths = |v: &Value| -> Vec<Vec<i64>> { serde_json::from_value(v.clone()).unwrap_or_default() };
                let (shown, hidden) = (paths(&args["source"]["occurrences"]), paths(&args["hide"]));
                let left_out = |body: &str, path: &[i64]| {
                    args["hide_bodies"].as_array().is_some_and(|a| a.iter().any(|h| h["body"] == body && h["path"] == json!(path)))
                };
                let mut drawn = Vec::new();
                for (_, body, path, (blo, bhi)) in self.world() {
                    let under = |list: &[Vec<i64>]| list.iter().any(|p| path.starts_with(p));
                    if under(&shown) && !under(&hidden) && !left_out(&body, &path) {
                        lo = [lo[0].min(blo[0]), lo[1].min(blo[2])];
                        hi = [hi[0].max(bhi[0]), hi[1].max(bhi[2])];
                        drawn.push(body);
                    }
                }
                let text = args["scale"].as_str().unwrap().to_string();
                let s = scale_of(&text).unwrap();
                let at = [args["position_mm"][0].as_f64().unwrap(), args["position_mm"][1].as_f64().unwrap()];
                let half = [(hi[0] - lo[0]) * s / 2.0, (hi[1] - lo[1]) * s / 2.0];
                self.views.push(View {
                    scale: text,
                    drawn,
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
    assert_eq!(reply["not_drawn"], json!(["-F01"]), "the device not in panel is named");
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
fn a_device_hanging_past_the_plate_still_leaves_each_view_in_its_place() {
    let mut h = Stand { dxf_bytes: 100, ..Stand::default() };
    h.import(&with_devices(vec![plate_device(1, [265.0, 300.0], Some([500.0, 90.0, 75.0]), 0, false)]));
    let first = h.drawing(json!({})).unwrap();
    // The person drags the wide device to the right until nearly half of it hangs past the plate, and lengthens it.
    h.shift("-K1", [260.0, 0.0, 0.0]);
    let b = h.bodies.get_mut("-K1").unwrap();
    (b.0[0], b.1[0]) = (b.0[0] - 250.0, b.1[0] + 250.0);
    h.views.clear();
    let moved = h.drawing(json!({})).unwrap();
    assert_views_fit(&h);
    let s = |r: &Value| scale_of(r["scale"].as_str().unwrap()).unwrap();
    assert!(s(&moved) < s(&first), "a wider plate view is drawn smaller");
    assert!(in_view(view(&moved["map"], "plate"), &id(1)).is_some(), "the moved device is still drawn");
}

/// The ECAD id of the fixtures' device `n`.
fn id(n: u32) -> String {
    format!("cmp-{n:032x}")
}

/// `d` with no place in ECAD: not in panel yet.
fn unplaced(mut d: Value) -> Value {
    d["placement"] = Value::Null;
    d
}

/// The corners of `c`, `by` further on.
fn moved_by(c: Corners, by: [f64; 3]) -> Corners {
    ([0, 1, 2].map(|k| c.0[k] + by[k]), [0, 1, 2].map(|k| c.1[k] + by[k]))
}

const SMALL: Option<[f64; 3]> = Some([45.0, 90.0, 60.0]);

/// Three devices ECAD never placed: moved onto the plate, moved through the door and left beside the enclosure.
#[test]
fn devices_laid_out_only_in_3d_are_drawn_where_they_stand_and_one_still_outside_is_named() {
    let mut h = Stand { dxf_bytes: 100, ..Stand::default() };
    h.import(&with_devices((1..=3).map(|n| unplaced(plate_device(n, [0.0, 0.0], SMALL, 0, false))).collect()));
    let none = h.drawing(json!({})).unwrap();
    assert_eq!(none["not_drawn"], json!(["-K1", "-K2", "-K3"]));
    let said = none["message"].as_str().unwrap();
    assert!(said.contains("-K1, -K2, -K3 (stands outside the panel)"), "a drawing with no device says which and why: {said}");

    // A little into the plate, as real models are.
    let front = h.corners("Mounting plate").0[1];
    h.stand_at("-K1", 100.0, 300.0, front + 1.5);
    // Half in front of the door and half behind it.
    let door = h.corners("Door").1[1];
    h.stand_at("-K2", 300.0, 400.0, door + 30.0);
    let reply = h.drawing(json!({})).unwrap();
    let (plate, door) = (view(&reply["map"], "plate"), view(&reply["map"], "door"));
    assert!(in_view(plate, &id(1)).is_some() && in_view(door, &id(1)).is_none(), "on the plate view only");
    assert!(in_view(door, &id(2)).is_some() && in_view(plate, &id(2)).is_none(), "on the door view only");
    assert_eq!(reply["not_drawn"], json!(["-K3"]));
    let in_3d = |i: usize| reply["map"]["devices"][i]["in_3d"]["placement"]["face"].clone();
    assert_eq!((in_3d(0), in_3d(1), in_3d(2)), (json!("plate"), json!("door"), Value::Null), "the map says the face it stands on");
}

#[test]
fn a_device_moved_from_the_plate_to_the_door_changes_view() {
    let mut h = Stand { dxf_bytes: 100, ..Stand::default() };
    h.import(&with_devices(vec![plate_device(1, [200.0, 300.0], SMALL, 0, true)]));
    assert!(in_view(view(&h.drawing(json!({})).unwrap()["map"], "plate"), &id(1)).is_some());
    let door = h.corners("Door").1[1];
    h.stand_at("-K1", 200.0, 300.0, door + 60.0);
    let map = h.drawing(json!({})).unwrap()["map"].clone();
    assert!(in_view(view(&map, "door"), &id(1)).is_some() && in_view(view(&map, "plate"), &id(1)).is_none(), "{map}");
}

/// A maker's model inserted into a device, at first beside the import's box and then alone.
#[test]
fn a_model_nested_in_a_device_is_the_device_and_the_box_it_replaces_is_left_out() {
    let mut h = Stand { dxf_bytes: 100, ..Stand::default() };
    h.import(&with_devices(vec![plate_device(1, [200.0, 300.0], SMALL, 0, false)]));
    let of = |r: &Value| in_view(view(&r["map"], "plate"), &id(1)).cloned().expect("the device is drawn");
    let boxed = of(&h.drawing(json!({})).unwrap());
    // Half as high again as the box, and beside it.
    let (lo, hi) = moved_by(h.corners("-K1"), [100.0, 0.0, 0.0]);
    h.insert_model("-K1", "Maker's model", (lo, [hi[0], hi[1], hi[2] + 45.0]));
    h.views.clear();
    let both = h.drawing(json!({})).unwrap();
    assert!(!h.views[0].drawn.contains(&"-K1".to_string()), "the box is not in the picture: {:?}", h.views[0]);
    assert!(h.views[0].drawn.contains(&"Maker's model".to_string()));
    assert!(both["message"].as_str().unwrap().contains("left out where a model is there too: -K1"), "{}", both["message"]);
    h.delete_bodies("-K1");
    let alone = h.drawing(json!({})).unwrap();
    assert_eq!(of(&both)["outline"], of(&alone)["outline"], "the model's outline, with the box and without");
    assert_eq!(of(&alone)["tag"], "-K1");
    assert_ne!(of(&alone)["outline"], boxed["outline"]);
    assert_eq!(alone["not_drawn"], json!([]));
}

/// A terminal strip made of one block's model placed several times is as wide as all of them, and a device kept inside
/// another is itself.
#[test]
fn every_placement_nested_in_a_device_counts_and_a_device_inside_another_is_its_own() {
    let mut h = Stand { dxf_bytes: 100, ..Stand::default() };
    h.import(&with_devices(vec![plate_device(1, [100.0, 300.0], SMALL, 0, false), door_device(2, [300.0, 500.0], SMALL)]));
    let first = h.corners("-K1");
    h.delete_bodies("-K1");
    h.insert_model("-K1", "Block", first);
    let block = h.at("Block");
    h.components[block].placements.extend([(901, [45.0, 0.0, 0.0]), (902, [90.0, 0.0, 0.0])]);
    let (strip, inner) = (h.at("-K1"), h.at("-K2"));
    h.components[inner].parent = h.components[strip].id;
    let reply = h.drawing(json!({})).unwrap();
    let width = |v: &Value| v["in_3d"]["size"][0].as_f64().unwrap();
    assert!((width(&reply["map"]["devices"][0]) - 3.0 * width(&reply["map"]["devices"][1])).abs() < 0.01, "{}", reply["map"]["devices"]);
    assert!(in_view(view(&reply["map"], "door"), &id(2)).is_some());
    assert!(!h.views[0].drawn.contains(&"-K2".to_string()), "the door device is not in the plate's picture: {:?}", h.views[0]);
}

/// The walls and the plate replaced by a maker's enclosure, whose plate stands further from the back.
#[test]
fn a_makers_enclosure_in_place_of_ours_still_has_a_plate_and_a_door() {
    let mut h = Stand { dxf_bytes: 100, ..Stand::default() };
    h.import(&with_devices(vec![unplaced(plate_device(1, [0.0, 0.0], SMALL, 0, false))]));
    let plate = moved_by(h.corners("Mounting plate"), [0.0, -40.0, 0.0]);
    h.delete_bodies("Mounting plate");
    h.delete_bodies("Enclosure");
    h.insert_model("Mounting plate", "Maker's plate", plate);
    // A stud on the plate does not bring the plate forward.
    h.insert_model("Mounting plate", "Stud", ([10.0, plate.0[1] - 80.0, 10.0], [18.0, plate.0[1], 18.0]));
    h.stand_at("-K1", 100.0, 300.0, plate.0[1]);
    let reply = h.drawing(json!({})).unwrap();
    assert!(in_view(view(&reply["map"], "plate"), &id(1)).is_some(), "{}", reply["message"]);
}

#[test]
fn a_device_deleted_or_copied_in_3d_is_named_with_the_reason() {
    let mut h = Stand { dxf_bytes: 100, ..Stand::default() };
    h.import(&with_devices((1..=3).map(|n| plate_device(n, [100.0 * n as f64, 300.0], SMALL, 0, false)).collect()));
    let gone = h.at("-K1");
    h.components.remove(gone);
    let copied = h.at("-K2");
    h.components[copied].placements.push((900, [0.0, 0.0, 150.0]));
    let reply = h.drawing(json!({})).unwrap();
    assert_eq!((&reply["devices_drawn"], &reply["not_drawn"]), (&json!(1), &json!(["-K1", "-K2"])));
    let said = reply["message"].as_str().unwrap();
    assert!(said.contains("-K1 (is no longer in 3D)") && said.contains("-K2 (is in 3D 2 times)"), "{said}");
}

#[test]
fn a_design_with_neither_plate_nor_door_is_refused_before_its_drawing_is_replaced() {
    let mut h = Stand { dxf_bytes: 100, ..Stand::default() };
    h.import(&example_text());
    h.delete_bodies("Mounting plate");
    h.delete_bodies("Door");
    assert!(matches!(h.drawing(json!({})), Err(Error::Unsupported(s)) if s.contains("Mounting plate")));
    assert!(h.calls.iter().all(|(c, _)| !c.starts_with("drawing.")));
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
    h.shift("-K96", [25.0, 0.0, 0.0]);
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
    h.delete_bodies("-K01");
    let reply = h.drawing(json!({})).unwrap();
    assert_eq!(reply["not_drawn"], json!(["-F01", "-K01"]));
    assert!(reply["message"].as_str().unwrap().contains("; -K01 (has no body in 3D)"), "{}", reply["message"]);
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
