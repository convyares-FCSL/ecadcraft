//! The import against a stand-in SolidCraft: what it keeps, that it changes nothing in 3D, and what it refuses; and the manifest: the
//! commands, the forms and the buttons it lists are those the plugin uses and has.

use std::collections::BTreeMap;

use ecad_solidcraft_plugin::entries::MAX_REPLY_BYTES;
use ecad_solidcraft_plugin::list::Row;
use ecad_solidcraft_plugin::panels::UI;
use ecad_solidcraft_plugin::{Error, Host, LINE_CHARS, MANIFEST, execute, message_lines};
use serde_json::{Value, json};

use crate::built::{assigned, build};
use crate::common::{example_text, example_value, index_of, of_project, plate_device, with_devices};

/// The panel's files in the exchange folder.
pub(crate) const FOLDER: &str = "Line 3 0a1b2c3d4e5f";

#[derive(Clone)]
pub(crate) struct Component {
    pub(crate) id: i64,
    /// The component it is in; 0 is the design.
    pub(crate) parent: i64,
    pub(crate) name: String,
    pub(crate) bodies: Vec<String>,
    pub(crate) properties: Value,
    pub(crate) manufacturer_part_no: Value,
    /// The linked design's component it is a piece of.
    pub(crate) link: Option<i64>,
    /// Each placement: its occurrence's id and how far it stands from where its bodies were made.
    pub(crate) placements: Vec<(i64, [f64; 3])>,
}

/// One placement of a component in the world: the occurrences down to it, by id and name, and its offset.
#[derive(Clone)]
struct Placed {
    path: Vec<i64>,
    names: Vec<String>,
    component: usize,
    offset: [f64; 3],
}

pub(crate) type Corners = ([f64; 3], [f64; 3]);

/// Answers the commands the plugin uses as SolidCraft would for axis-aligned boxes, keeping what it would keep in
/// the design.
#[derive(Default, Clone)]
pub(crate) struct Stand {
    pub(crate) calls: Vec<(String, Value)>,
    pub(crate) components: Vec<Component>,
    pub(crate) bodies: BTreeMap<String, Corners>,
    /// Bodies that are not plain boxes.
    pub(crate) shaped: Vec<String>,
    pub(crate) stored: Option<Value>,
    /// What ECAD wrote into the approved folder: each file's path and text.
    pub(crate) from_ecad: BTreeMap<String, String>,
    files_refused: bool,
    /// The last id given out, and the component new bodies go into.
    made: i64,
    pub(crate) active: i64,
    /// Each drawing: its id and name.
    drawings: Vec<(String, String)>,
    /// The approved folder's files.
    pub(crate) disk: BTreeMap<String, Vec<u8>>,
    pub(crate) staged: Vec<(String, Vec<u8>)>,
    no_file_commands: bool,
    /// What the person was shown, in the finish message and in the plugin's panel, and the causes noted for SolidCraft.
    pub(crate) said: Vec<String>,
    pub(crate) shown: Vec<(String, Vec<Row>)>,
    /// Whether the panel with the list is open, and the panel Messages.
    pub(crate) list_is_open: bool,
    pub(crate) messages_are_open: bool,
    /// What the panel Messages was opened with.
    pub(crate) messages: Vec<String>,
    noted: Vec<String>,
    /// The forms opened, and what the last was filled in with.
    pub(crate) opened: Vec<String>,
    pub(crate) filled: Value,
    /// The plugin's own files in the design.
    pub(crate) blobs: BTreeMap<String, Vec<u8>>,
    /// What is selected in 3D, as SolidCraft lists it.
    pub(crate) selection: Vec<Value>,
    /// The occurrences hidden, each by the way to it.
    pub(crate) hidden: Vec<Value>,
    /// What the plugin keeps in its own settings of the user.
    pub(crate) kept: Option<Value>,
}

/// The status line does not wrap, and the count is short of itself.
fn fits_a_narrow_panel(status: &str) {
    assert!(status.ends_with(" assigned") || status.chars().count() <= 17, "too long for a narrow panel: {status}");
}

impl Stand {
    /// What stands under the list.
    pub(crate) fn status(&self) -> &str {
        &self.shown.last().unwrap().0
    }

    /// The rows of the list.
    pub(crate) fn rows(&self) -> &[Row] {
        &self.shown.last().unwrap().1
    }

    /// Nothing done yet, with these files from ECAD in the approved folder.
    pub(crate) fn with_files(files: &[(&str, &str)]) -> Stand {
        let from_ecad = files.iter().map(|(p, t)| (p.to_string(), t.to_string())).collect();
        Stand { from_ecad, ..Stand::default() }
    }

    /// Import `text` as ECAD's export of the panel.
    pub(crate) fn import(&mut self, text: &str) -> Value {
        let x: Value = serde_json::from_str(text).unwrap();
        let file = format!("{FOLDER}/{}.panel.json", x["enclosure"]["location"]["designation"].as_str().unwrap());
        self.from_ecad.insert(file.clone(), text.into());
        serde_json::from_str(&execute(self, "import", &json!({"file": file}).to_string()).unwrap()).unwrap()
    }

    fn fresh(&mut self) -> i64 {
        self.made += 1;
        self.made
    }

    fn component(&mut self, id: &Value) -> &mut Component {
        self.components.iter_mut().find(|c| json!(c.id) == *id).unwrap()
    }

    /// Delete the component named `name` and everything in it, as a person would.
    pub(crate) fn delete_component(&mut self, name: &str) {
        let mut gone = vec![self.components[self.at(name)].id];
        while let Some(id) = gone.pop() {
            gone.extend(self.components.iter().filter(|c| c.parent == id).map(|c| c.id));
            let at = self.components.iter().position(|c| c.id == id).unwrap();
            for b in self.components.remove(at).bodies {
                self.bodies.remove(&b);
            }
        }
    }

    pub(crate) fn at(&self, name: &str) -> usize {
        self.components.iter().position(|c| c.name == name).unwrap()
    }

    /// Move every body of the component named `name`, as a person moving it in 3D would.
    pub(crate) fn shift(&mut self, name: &str, by: [f64; 3]) {
        for b in self.components[self.at(name)].bodies.clone() {
            let (lo, hi) = self.bodies.get_mut(&b).unwrap();
            for k in 0..3 {
                lo[k] += by[k];
                hi[k] += by[k];
            }
        }
    }

    /// Where the only body of component `name` is.
    pub(crate) fn corners(&self, name: &str) -> Corners {
        self.bodies[&self.components[self.at(name)].bodies[0]]
    }

    /// Move the box of component `name` so its middle is at `x`, `z` and its back at `y`.
    pub(crate) fn stand_at(&mut self, name: &str, x: f64, z: f64, y: f64) {
        let (lo, hi) = self.corners(name);
        self.shift(name, [x - (lo[0] + hi[0]) / 2.0, y - hi[1], z - (lo[2] + hi[2]) / 2.0]);
    }

    pub(crate) fn add(&mut self, parent: i64, name: &str) -> i64 {
        let id = 100 * self.fresh();
        let placements = vec![(id + 1, [0.0; 3])];
        self.components.push(Component {
            id,
            parent,
            name: name.into(),
            bodies: vec![],
            properties: json!({}),
            manufacturer_part_no: Value::Null,
            link: None,
            placements,
        });
        id
    }

    /// Insert a model as a person does: a component of its own inside the component named `into`, with one body.
    pub(crate) fn insert_model(&mut self, into: &str, name: &str, body: Corners) {
        let parent = self.components[self.at(into)].id;
        self.add(parent, name);
        self.components.last_mut().unwrap().bodies.push(name.into());
        self.bodies.insert(name.into(), body);
        self.shaped.push(name.into());
    }

    /// Draw a part of one's own, a component with one body that is not a plain box.
    pub(crate) fn insert_at_top(&mut self, name: &str, body: Corners) {
        self.add(0, name);
        self.components.last_mut().unwrap().bodies.push(name.into());
        self.bodies.insert(name.into(), body);
        self.shaped.push(name.into());
    }

    pub(crate) fn delete_bodies(&mut self, name: &str) {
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
    pub(crate) fn world(&self) -> Vec<(String, String, Vec<i64>, Corners)> {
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

/// The corners of a box as `solid.box` takes it.
fn corners_of(args: &Value) -> Corners {
    let lo = [0, 1, 2].map(|k| args["corner"][k].as_f64().unwrap());
    (lo, [lo[0] + args["length"].as_f64().unwrap(), lo[1] + args["width"].as_f64().unwrap(), lo[2] + args["height"].as_f64().unwrap()])
}

impl Host for Stand {
    fn run(&mut self, command: &str, args: &Value) -> Result<Value, Error> {
        self.calls.push((command.into(), args.clone()));
        Ok(match command {
            "component.create" => {
                let id = self.add(args["parent"].as_i64().unwrap(), args["name"].as_str().unwrap());
                if args["activate"] != false {
                    self.active = id;
                }
                json!({"component": id, "occurrence": id + 1})
            }
            "component.activate" => {
                self.active = args["component"].as_i64().unwrap();
                json!({})
            }
            "solid.box" => {
                let feature = self.fresh();
                // Bodies of one name in two components are two bodies.
                let mut name = args["body_name"].as_str().unwrap().to_string();
                if self.bodies.contains_key(&name) {
                    name = format!("{name} #{feature}");
                }
                self.bodies.insert(name.clone(), corners_of(args));
                let active = json!(self.active);
                self.component(&active).bodies.push(name);
                json!({"feature": feature})
            }
            "component.metadata.set" => {
                let c = self.component(&args["component"]);
                if c.link.is_some() {
                    return Err(Error::Command { command: command.into(), reason: "it belongs to a linked design".into() });
                }
                // A property given as null is taken off, and what is not given stays.
                for (key, value) in args["properties"].as_object().into_iter().flatten() {
                    c.properties.as_object_mut().unwrap().retain(|k, _| k != key);
                    if !value.is_null() {
                        c.properties[key] = value.clone();
                    }
                }
                if let Some(number) = args.get("part_number") {
                    c.manufacturer_part_no = number.clone();
                }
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
                    let bodies = if args["compact"] == true { json!(c.bodies.len()) } else { json!(c.bodies) };
                    json!({"id": c.id, "name": c.name, "parent": c.parent, "bodies": bodies, "link": c.link, "occurrences": occurrences})
                }));
                json!({"components": list, "active": self.active})
            }
            "inspect.measure" => {
                let bodies: Vec<Value> = (self.world().iter())
                    .map(|(n, body, _, (lo, hi))| {
                        let faces = if self.shaped.contains(body) { 9 } else { 6 };
                        let [x, y, z] = [0, 1, 2].map(|k| hi[k] - lo[k]);
                        let middle = [0, 1, 2].map(|k| (lo[k] + hi[k]) / 2.0);
                        let volume = if faces == 6 { x * y * z } else { 0.9 * x * y * z };
                        json!({"name": n, "bbox": {"min": lo, "max": hi}, "faces": faces, "edges": 2 * faces, "face_types": {"plane": faces},
                               "volume_mm3": volume, "area_mm2": 2.0 * (x * y + y * z + z * x), "center_of_mass": middle})
                    })
                    .collect();
                json!({"bodies": bodies})
            }
            "selection.get" => json!({"count": self.selection.len(), "items": self.selection}),
            "select.set" => {
                let last = |i: &Value| i["path"].as_array().and_then(|p| p.last().cloned()).unwrap();
                let of = |occ: Value| self.components.iter().find(|c| c.placements.iter().any(|(id, _)| occ == *id)).unwrap();
                let items = args["items"].as_array().unwrap();
                self.selection =
                    items.iter().map(|i| json!({"kind": "occurrence", "path": i["path"], "component": {"id": of(last(i)).id}})).collect();
                json!({"selected": self.selection.len()})
            }
            "browser.visibility" => {
                let paths = args["paths"].as_array().unwrap();
                assert!(!paths.is_empty(), "SolidCraft refuses to hide nothing");
                self.hidden.retain(|h| !paths.contains(h));
                if args["visible"] == false {
                    self.hidden.extend(paths.iter().cloned());
                }
                json!({"changed": paths.len()})
            }
            "storage.get" => json!({"document": self.stored}),
            "storage.set" => {
                self.stored = Some(args["document"].clone());
                json!({})
            }
            "drawing.list" => json!({"drawings": self.drawings.iter().map(|(id, name)| json!({"id": id, "name": name})).collect::<Vec<_>>()}),
            "drawing.create" => {
                let id = format!("drawing {}", self.fresh());
                self.drawings.push((id.clone(), args["name"].as_str().unwrap().into()));
                json!({"id": id, "sheets": [{"id": format!("sheet of {id}")}]})
            }
            "file.locks" if self.no_file_commands => return Err(Error::Permission("command file.locks needs the `file` permission".into())),
            "file.locks" => json!({"folder": args["folder"].as_str().unwrap().replace("grant:panel/", "D:/Panels/Line 3"), "locks": []}),
            _ => json!({}),
        })
    }
    fn read_file(&mut self, _grant: &str, path: &str) -> Result<Vec<u8>, Error> {
        if self.files_refused {
            return Err(Error::Permission("no folder is approved for this plugin".into()));
        }
        let found = self.disk.get(path).cloned().or_else(|| self.from_ecad.get(path).map(|t| t.clone().into_bytes()));
        let found = found.ok_or_else(|| Error::invalid("path", "no such file"))?;
        // SolidCraft ends the run here.
        if found.len() > MAX_REPLY_BYTES { Err(Error::Limit("the file is over 1 MiB".into())) } else { Ok(found) }
    }
    fn write_file(&mut self, _grant: &str, path: &str, data: &[u8]) -> Result<(), Error> {
        if self.files_refused {
            return Err(Error::Permission("no folder is approved for this plugin".into()));
        }
        self.staged.push((path.into(), data.to_vec()));
        Ok(())
    }
    fn progress(&mut self, _fraction: f32, _message: &str) {}
    fn say(&mut self, message: &str) {
        self.said.push(message.into());
    }
    fn show(&mut self, status: &str, rows: &[Row]) {
        fits_a_narrow_panel(status);
        self.shown.push((status.into(), rows.to_vec()));
    }
    fn show_status(&mut self, status: &str) {
        fits_a_narrow_panel(status);
        self.shown.last_mut().unwrap().0 = status.into();
    }
    fn open_list(&mut self) -> Result<(), Error> {
        self.list_is_open = true;
        Ok(())
    }
    fn close_panels(&mut self) -> Result<(), Error> {
        (self.list_is_open, self.messages_are_open) = (false, false);
        Ok(())
    }
    fn open_messages(&mut self, message: &str) -> Result<(), Error> {
        self.messages_are_open = true;
        self.messages.push(message.into());
        Ok(())
    }
    fn remember(&mut self, value: &Value) -> Result<(), Error> {
        self.kept = Some(value.clone());
        Ok(())
    }
    fn remembered(&mut self) -> Result<Option<Value>, Error> {
        Ok(self.kept.clone())
    }
    fn note(&mut self, cause: &str) {
        self.noted.push(cause.into());
    }
    fn open_form(&mut self, entry: &str, values: &Value) -> Result<(), Error> {
        self.opened.push(entry.into());
        self.filled = values.clone();
        Ok(())
    }
    fn read_piece(&mut self, _field: &str, path: &str, offset: u64, len: u32) -> Result<Vec<u8>, Error> {
        let whole = self.disk.get(path).cloned().ok_or_else(|| Error::invalid("path", "no such file"))?;
        Ok(whole.into_iter().skip(offset as usize).take(len as usize).collect())
    }
    fn put_blob(&mut self, name: &str, data: &[u8], append: bool) -> Result<(), Error> {
        assert!(data.len() <= MAX_REPLY_BYTES, "at most 1 MiB at once");
        let blob = self.blobs.entry(name.into()).or_default();
        if !append {
            blob.clear();
        }
        blob.extend(data);
        Ok(())
    }
    fn get_blob(&mut self, name: &str, offset: u64, len: u32) -> Result<Vec<u8>, Error> {
        let whole = self.blobs.get(name).cloned().ok_or_else(|| Error::invalid("name", "no such file"))?;
        Ok(whole.into_iter().skip(offset as usize).take(len as usize).collect())
    }
    fn cancelled(&mut self) -> bool {
        false
    }
}

fn run(h: &mut Stand, entry: &str, params: Value) -> Result<Value, Error> {
    execute(h, entry, &params.to_string()).map(|r| serde_json::from_str(&r).unwrap())
}

/// What a component is and holds: its name, its properties, its part number and its bodies.
type Whole = (String, Value, Value, Vec<String>);

/// All there is in 3D: every component, and every body.
fn in_3d(h: &Stand) -> (Vec<Whole>, BTreeMap<String, Corners>) {
    let of = |c: &Component| (c.name.clone(), c.properties.clone(), c.manufacturer_part_no.clone(), c.bodies.clone());
    (h.components.iter().map(of).collect(), h.bodies.clone())
}

/// The commands that write, of those asked for since `from`.
fn writes(h: &Stand, from: usize) -> Vec<&str> {
    let reads = ["storage.get", "component.list", "component.metadata", "file.locks"];
    h.calls[from..].iter().map(|(c, _)| c.as_str()).filter(|c| !reads.contains(c)).collect()
}

#[test]
fn an_import_into_a_finished_cabinet_keeps_the_panels_data_and_touches_nothing_in_3d() {
    let mut h = Stand::default();
    build(&mut h, &example_text());
    let before = in_3d(&h);
    let reply = h.import(&example_text());
    assert_eq!((in_3d(&h), writes(&h, 0)), (before, vec!["storage.set"]));
    let x = example_value();
    let panel = &h.stored.as_ref().unwrap()["panel"];
    assert_eq!((&panel["enclosure"], &panel["project"]), (&x["enclosure"]["id"], &x["project"]["id"]));
    assert_eq!(panel["devices"].as_array().unwrap().len(), 3);
    let first = panel["devices"].as_array().unwrap().iter().find(|d| d["tag"] == "-K01").unwrap();
    assert_eq!(first["id"], "cmp-00000000000000000000000000000051");
    assert_eq!((&first["exported"]["size"], &first["exported"]["manufacturer_part_no"]), (&json!([45.0, 90.0, 75.0]), &json!("3RT2016-1BB41")));
    assert_eq!(first["location"], x["devices"][1]["location"]);
    assert_eq!((&panel["fingerprint"], &reply["devices"]), (&reply["fingerprint"], &json!(3)));
}

/// The data follows ECAD; the links, the names and the shapes are the person's.
#[test]
fn another_import_brings_the_data_up_to_date_and_names_what_is_new_or_gone() {
    let device = |n: u32| plate_device(n, [100.0 * f64::from(n), 300.0], Some([40.0, 80.0, 60.0]), 0, false);
    let mut h = assigned(&with_devices(vec![device(1), device(2), device(3)]));
    let before = in_3d(&h);
    let mut other = device(2);
    (other["tag"], other["size"], other["placement"]["at"]) = (json!("-Q2"), json!([50.0, 80.0, 60.0]), json!([210.0, 300.0]));
    let r = h.import(&with_devices(vec![device(1), other, device(4)]));
    assert_eq!(in_3d(&h), before);
    assert_eq!((&r["new"], &r["gone_from_ecad"], &r["retagged"]), (&json!(["-K4"]), &json!(["-K3"]), &json!(["-K2 is -Q2"])));
    let words = r["message"].as_str().unwrap();
    assert!(["New in ECADCraft: -K4.", "No longer in ECADCraft: -K3.", "Nothing in 3D was changed."].iter().all(|w| words.contains(w)), "{words}");
    let list = run(&mut h, "refresh", json!({})).unwrap();
    let of = |tag: &str| list["devices"].as_array().unwrap().iter().find(|d| d["tag"] == tag).unwrap().clone();
    assert_eq!((&of("-Q2")["parts"][0]["name"], &of("-K4")["assigned"]), (&json!("-K2"), &json!(false)));
    assert_eq!(h.stored.as_ref().unwrap()["panel"]["devices"][1]["exported"]["size"], json!([50.0, 80.0, 60.0]));
}

#[test]
fn the_same_export_again_does_not_write_to_the_design() {
    let mut h = Stand::default();
    h.import(&example_text());
    let from = h.calls.len();
    let r = h.import(&example_text());
    assert_eq!((&r["changed"], writes(&h, from)), (&json!(false), vec![]));
    assert!(r["message"].as_str().unwrap().contains("up to date"), "{r}");
}

/// A design made by a plugin that drew the panel itself has another record, whatever else it holds.
#[test]
fn a_design_built_by_an_earlier_plugin_is_refused_in_words_and_left_as_it_is() {
    let mut h = assigned(&example_text());
    h.stored.as_mut().unwrap()["panel"].as_object_mut().unwrap().remove("record");
    let (stored, before) = (h.stored.clone(), in_3d(&h));
    for (entry, params) in
        [("import-text", json!({"exchange": example_text()})), ("import-picked", json!({})), ("assign-by-name", json!({})), ("send", json!({}))]
    {
        let r = run(&mut h, entry, params);
        assert!(matches!(&r, Err(Error::Unsupported(s)) if s.contains("earlier version") && s.contains("new design")), "{entry}: {r:?}");
    }
    assert!(run(&mut h, "refresh", json!({})).unwrap()["said"].as_str().unwrap().contains("earlier version"));
    assert_eq!((&h.stored, in_3d(&h)), (&stored, before));
}

#[test]
fn import_from_the_approved_folder_and_another_panel_is_refused_in_the_same_design() {
    let other = of_project("prj-00000000000000000000000000000099", Some("Other"));
    let mut h = Stand::with_files(&[("+CP1.panel.json", &example_text()), ("other.panel.json", &other)]);
    execute(&mut h, "import", &json!({"file": "+CP1.panel.json"}).to_string()).unwrap();
    let again = execute(&mut h, "import", &json!({"file": "other.panel.json"}).to_string());
    assert!(matches!(again, Err(Error::Unsupported(s)) if s.contains("+CP1") && s.contains("new design")));
}

/// The person is told which file was asked for and which folder was looked in, as it may not be the one ECAD writes to.
#[test]
fn a_file_that_is_not_there_is_refused_naming_it_and_the_folder_looked_in() {
    let refused = |params: Value, h: &mut Stand| match execute(h, "import", &params.to_string()) {
        Err(Error::Invalid { field, reason }) if field == "file" => reason,
        other => panic!("{other:?}"),
    };
    let mut h = Stand::default();
    let gone = refused(json!({"file": "+CP7.panel.json"}), &mut h);
    assert!(gone.contains("`+CP7.panel.json`") && gone.contains("no such file"), "{gone}");
    for empty in [json!({}), json!({"file": ""}), json!({"file": "  "})] {
        assert!(refused(empty, &mut h).contains("No panel is waiting"));
    }
    for said in [&gone, &refused(json!({}), &mut h)] {
        assert!(said.contains("D:/Panels/Line 3") && said.contains("Export for 3D") && said.contains("Remove the ECAD plugin first"), "{said}");
    }
    // Without the `file` commands SolidCraft ends the run in words of its own, and adds what was noted.
    let mut h = Stand { no_file_commands: true, ..Stand::default() };
    refused(json!({"file": "+CP7.panel.json"}), &mut h);
    assert!(h.noted.iter().any(|n| n.contains("+CP7.panel.json")), "{:?}", h.noted);
}

/// What a run returns as its message is what the notice says, whole, and what Messages has when it is opened. Under the list is the count alone.
#[test]
fn each_run_shows_the_person_its_message() {
    let mut h = Stand::default();
    let imported = h.import(&example_text())["message"].clone();
    let again = h.import(&example_text())["message"].clone();
    assert_eq!((h.said.len(), h.shown.len()), (2, 2));
    for ((message, (status, _)), returned) in h.said.iter().zip(&h.shown).zip([imported, again]) {
        assert_eq!(*message, returned);
        assert_eq!(status, "0 of 6 assigned");
    }
    run(&mut h, "messages", json!({})).unwrap();
    assert_eq!((h.messages.last(), h.said.len()), (h.said.last(), 2));
}

/// A tag may be longer than a line, with no spaces to break it at, and none of it may be cut off.
#[test]
fn a_word_longer_than_a_line_goes_on_in_the_next() {
    let tag = "=PUMPING-STATION-NORTH+CONTROL-ROOM-K1";
    let long = [tag; 4].concat();
    let lines = message_lines(&format!("Select the part of {long} and press Assign."));
    assert!(lines.iter().all(|l| l.chars().count() <= LINE_CHARS) && lines.concat().contains(&long), "{lines:?}");
    assert_eq!(message_lines(""), Vec::<String>::new());
}

/// SolidCraft runs a button on the click only when its entry has no properties at all and says so; with one it opens a form.
#[test]
fn every_button_of_the_ribbon_runs_on_the_click() {
    let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    let runtime = &manifest["runtime"];
    let list = |v: &Value| v.as_array().unwrap().clone();
    let (mut buttons, entries) = (Vec::new(), list(&runtime["entries"]));
    for tab in list(&runtime["ui"]["workspaces"]).iter().flat_map(|w| list(&w["ribbon"])) {
        buttons.extend(list(&tab["groups"]).iter().flat_map(|g| list(&g["entries"])));
    }
    // One with a button in SolidCraft's own ribbon or menus and no form is held to the same.
    buttons.extend(entries.iter().filter(|e| e["slots"].is_array()).map(|e| e["name"].clone()));
    assert!(buttons.len() > 9);
    for name in buttons {
        let schema = &entries.iter().find(|e| e["name"] == name).unwrap()["input_schema"];
        assert_eq!((&schema["properties"], &schema["x-solidcraft-dialog"]), (&json!({}), &json!(false)), "{name}");
        assert!(schema["required"].is_null(), "{name}");
    }
}

#[test]
fn import_needs_a_source_and_an_entry_must_be_one_there_is() {
    let mut h = Stand::default();
    assert!(matches!(execute(&mut h, "import", "{}"), Err(Error::Invalid { .. })));
    assert!(matches!(execute(&mut h, "nothing", "{}"), Err(Error::Invalid { .. })));
}

#[test]
fn a_folder_that_is_not_approved_is_said_with_the_way_out() {
    let mut h = Stand { files_refused: true, ..Stand::default() };
    let r = execute(&mut h, "import", &json!({"file": "+CP1.panel.json"}).to_string());
    assert!(matches!(r, Err(Error::Permission(s)) if s.contains("`panel`") && s.contains("exchange") && s.contains("Remove the ECAD plugin first")));
}

#[test]
fn the_manifest_allows_every_command_the_entries_use_and_the_run_budget_they_count_on() {
    let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    // SolidCraft refuses a plugin that asks for more than the person's own ceiling, 256 unless they changed it, and gives a
    // long job over a million whatever that ceiling is.
    assert!(manifest["runtime"]["limits"]["host_calls"].as_u64().unwrap() <= 256);
    assert!(manifest["runtime"]["entries"].as_array().unwrap().iter().all(|e| e["job"] == true || e["effect"] == "read"));
    let allowed: Vec<&str> = manifest["runtime"]["commands"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    let mut h = assigned(&with_devices(vec![plate_device(1, [100.0, 300.0], Some([40.0, 80.0, 60.0]), 0, false)]));
    run(&mut h, "goto", json!({"device": "-K1"})).unwrap();
    run(&mut h, "goto", json!({"device": "door"})).unwrap();
    for entry in ["unassign", "make-box", "outline", "refresh"] {
        press(&mut h, entry, "-K1").unwrap();
    }
    let at = h.at("-K1");
    h.selection = vec![json!({"kind": "body", "component": {"id": h.components[at].id}})];
    press(&mut h, "assign", "-K1").unwrap();
    run(&mut Stand::default(), "import", json!({})).unwrap_err();
    // What `send` asks for, with a view drawn again, a part cut at the door and one that is turned.
    let sent = crate::send::commands_of_a_full_run();
    for c in h.calls.iter().map(|(c, _)| c).chain(&sent) {
        assert!(allowed.contains(&c.as_str()), "{c} is listed in the manifest");
    }
    // And no more than those is asked of the person, but for what an open door and a view with no lines take.
    let used: Vec<&str> = h.calls.iter().map(|(c, _)| c.as_str()).chain(sent.iter().map(String::as_str)).collect();
    let unused: Vec<&&str> = allowed.iter().filter(|a| !used.contains(a)).collect();
    assert_eq!(unused, [&"occurrence.move", &"storage.delete_blob", &"file.locks"]);
}

/// SolidCraft docks a panel in Design too unless it is closed at first, and puts an entry in its Model tab unless told not to.
#[test]
fn the_plugin_shows_itself_in_its_own_workspace_only() {
    let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    let ui = &manifest["runtime"]["ui"];
    assert!(ui["panels"].as_array().unwrap().iter().all(|p| p["initially_visible"] == false));
    for e in manifest["runtime"]["entries"].as_array().unwrap() {
        assert!(e["slots"].is_null() && (e["host_ui"] == false || e["model_group"] == false), "{} is in the Model tab", e["name"]);
    }
    let hook = |key: &str| ui["workspaces"][0][key].as_str().unwrap().to_string();
    let (enter, exit) = (hook("on_enter"), hook("on_exit"));
    let workspace = json!({"workspace": "ecad"});
    let mut h = Stand::default();
    h.import(&example_text());
    // Also after the person closed it, of which SolidCraft tells the plugin nothing.
    for _ in 0..2 {
        run(&mut h, &enter, workspace.clone()).unwrap();
        assert!(h.list_is_open && !h.messages_are_open, "Messages is opened by its button");
        h.list_is_open = false;
    }
    run(&mut h, &enter, workspace.clone()).unwrap();
    run(&mut h, "messages", json!({})).unwrap();
    assert!(h.messages_are_open);
    run(&mut h, &exit, workspace).unwrap();
    assert!(!h.list_is_open && !h.messages_are_open);
}

/// SolidCraft compares what the plugin declares with the manifest, and each button and row must name an entry there is.
#[test]
fn the_plugin_declares_the_manifests_panel_and_ribbon_and_all_of_it_names_entries() {
    let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    assert_eq!(manifest["version"], env!("CARGO_PKG_VERSION"));
    let ui = &manifest["runtime"]["ui"];
    assert_eq!(serde_json::to_value(&UI).unwrap(), *ui);
    let entry = |name: &Value| manifest["runtime"]["entries"].as_array().unwrap().iter().find(|e| e["name"] == *name).cloned().unwrap();
    let nodes = |panel: usize| ui["panels"][panel]["layout"]["nodes"].as_array().unwrap();
    let rows: Vec<&Value> =
        nodes(0).iter().flat_map(|n| ["on_select", "on_edit"].map(|k| &n["widget"]["table"][k])).filter(|v| !v.is_null()).collect();
    assert_eq!(rows, ["goto", "goto"]);
    let open = |panel: usize| (&ui["panels"][panel]["id"], &ui["panels"][panel]["initially_visible"]);
    assert_eq!([open(0), open(1)], [(&json!("devices"), &json!(false)), (&json!("messages"), &json!(false))]);
    let workspace = &ui["workspaces"][0];
    // SolidCraft writes a button with its entry's title.
    let groups: Vec<(String, Vec<String>)> = (workspace["ribbon"][0]["groups"].as_array().unwrap().iter())
        .map(|g| {
            let shown = g["entries"].as_array().unwrap().iter().map(|e| {
                let e = entry(e);
                e["input_schema"]["title"].as_str().unwrap().to_string()
            });
            (g["name"].as_str().unwrap().to_string(), shown.collect())
        })
        .collect();
    let given = |name: &str, of: &[&str]| (name.to_string(), of.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert_eq!(
        groups,
        [
            given("Panel", &["Import", "Refresh", "Send to ECADCraft", "Messages"]),
            given("Tag", &["Assign", "Unassign", "Assign by name", "Make box"]),
            given("Drawing", &["Detailed", "Outline"])
        ]
    );
    // The run on opening the workspace may only read, and in a second.
    assert_eq!((&entry(&workspace["on_enter"])["effect"], &entry(&workspace["on_enter"])["job"]), (&json!("read"), &Value::Null));
}

/// SolidCraft keeps Run off for a form with a field it cannot draw, and heads the dialog with the schema's own title.
#[test]
fn every_form_has_a_title_and_only_fields_solidcraft_can_draw() {
    let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    let entries = manifest["runtime"]["entries"].as_array().unwrap();
    // SolidCraft installs no plugin with a longer one.
    assert!(entries.iter().all(|e| e["description"].as_str().unwrap().chars().count() <= 240));
    let forms: Vec<&Value> = entries.iter().filter(|e| e["host_ui"] != false).collect();
    assert!(forms.iter().any(|e| e["name"] == "import") && forms.iter().any(|e| e["name"] == "send-with"));
    for e in forms {
        let schema = &e["input_schema"];
        assert!(schema["title"].as_str().is_some_and(|t| t.contains("ECAD")), "{}", e["name"]);
        assert!(schema["required"].is_null(), "{} runs as it opens or after its file name", e["name"]);
        for (name, field) in schema["properties"].as_object().unwrap() {
            let drawn = match field["type"].as_str() {
                Some("string" | "number" | "integer" | "boolean") => true,
                Some("array") => field["x-solidcraft-selection"].is_object(),
                _ => false,
            };
            assert!(drawn, "{}: SolidCraft's form cannot draw `{name}`", e["name"]);
        }
    }
}

/// An agent gives the exchange file's content to an entry of its own, as JSON or as text.
#[test]
fn an_agent_imports_the_content_without_a_file() {
    for exchange in [example_value(), json!(example_text())] {
        let mut h = Stand { files_refused: true, ..Stand::default() };
        execute(&mut h, "import-text", &json!({"exchange": exchange}).to_string()).unwrap();
        assert!(h.stored.unwrap()["panel"].is_object());
    }
}

/// Press the ribbon's button `entry` with the row `row` clicked last, a row's id or a device's tag. What the click itself does is tested apart.
pub(crate) fn press(h: &mut dyn Host, entry: &str, row: &str) -> Result<Value, Error> {
    let mut kept = h.remembered().unwrap().unwrap_or_else(|| json!({}));
    (kept["row"], kept["is_done"]) = (json!(row), json!(false));
    h.remember(&kept).unwrap();
    execute(h, entry, "{}").map(|r| serde_json::from_str(&r).unwrap())
}

pub(crate) const ONE: (&str, &str) = ("Pump 111111111111/+CP1.panel.json", "prj-11111111111100000000000000000001");
pub(crate) const TWO: (&str, &str) = ("Pump 222222222222/+CP1.panel.json", "prj-22222222222200000000000000000002");

#[test]
fn an_import_with_no_file_takes_the_newest_and_says_which_project_and_panel_it_was() {
    let (one, two) = (of_project(ONE.1, Some("Pump")), of_project(TWO.1, None));
    for (first, title) in [((ONE.0, &*one), "Pump"), ((TWO.0, &*two), "(no title)")] {
        let mut h = Stand::with_files(&[(ONE.0, &one), (TWO.0, &two), ("index.json", &index_of(&[first, (ONE.0, &one)]))]);
        let reply = run(&mut h, "import", json!({"file": ""})).unwrap();
        assert_eq!(reply["file"], first.0);
        let message = reply["message"].as_str().unwrap();
        assert!(message.starts_with(&format!("Imported panel +CP1 of project {title} with 3 devices.")), "{message}");
    }
}

/// The ribbon's button asks nothing: one panel waiting is that one, of several the one clicked, and in a design that holds one its own.
#[test]
fn the_import_button_takes_the_one_waiting_or_the_one_clicked_or_the_designs_own() {
    let (one, two) = (of_project(ONE.1, Some("Pump")), of_project(TWO.1, None));
    let both = [(ONE.0, &*one), (TWO.0, &*two)];
    let mut h = Stand::with_files(&[both[0], ("index.json", &index_of(&both[..1]))]);
    assert_eq!(run(&mut h, "import-picked", json!({})).unwrap()["file"], ONE.0);

    let mut h = Stand::with_files(&[both[0], both[1], ("index.json", &index_of(&both))]);
    let r = run(&mut h, "import-picked", json!({}));
    assert!(matches!(&r, Err(Error::Invalid { reason, .. }) if reason.contains("2 panels are waiting: click one")), "{r:?}");
    run(&mut h, "refresh", json!({})).unwrap();
    let row = h.rows()[1].id();
    let clicked = run(&mut h, "goto", json!({"event": "select", "row": row})).unwrap();
    assert!(clicked["said"].as_str().unwrap().contains("Press Import"));
    assert_eq!(run(&mut h, "import-picked", json!({})).unwrap()["file"], TWO.0);
    // The list is of devices now, and the other panel being newer changes nothing.
    assert_eq!(run(&mut h, "import-picked", json!({})).unwrap()["file"], TWO.0);
}
