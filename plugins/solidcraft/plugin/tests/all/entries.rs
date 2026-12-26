//! The import against a stand-in SolidCraft: what it asks it to do and what it refuses; and the manifest: the commands, the forms
//! and the buttons it lists are those the plugin uses and has.

use std::collections::BTreeMap;

use ecad_solidcraft_plugin::entries::{MAX_COMMANDS, MAX_REPLY_BYTES};
use ecad_solidcraft_plugin::links;
use ecad_solidcraft_plugin::panels::UI;
use ecad_solidcraft_plugin::waiting::Waiting;
use ecad_solidcraft_plugin::{Error, Host, MANIFEST, execute};
use serde_json::{Value, json};

use crate::common::{door_device, door_location, example_text, example_value, index_of, of_project, plate_device, sealed, with_devices};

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
    /// The body each box feature made.
    features: BTreeMap<i64, String>,
    /// The box each of them makes, before its component was moved.
    drawn_as: BTreeMap<i64, Corners>,
    /// Each drawing: its id and name.
    drawings: Vec<(String, String)>,
    /// The approved folder's files.
    pub(crate) disk: BTreeMap<String, Vec<u8>>,
    pub(crate) staged: Vec<(String, Vec<u8>)>,
    no_file_commands: bool,
    /// Progress reports, which SolidCraft counts with the commands.
    reports: usize,
    /// What the person was shown, in the finish message and in the plugin's panel, and the causes noted for SolidCraft.
    pub(crate) said: Vec<String>,
    pub(crate) shown: Vec<(Vec<String>, Vec<Waiting>)>,
    noted: Vec<String>,
    /// The forms opened, and what the last was filled in with.
    pub(crate) opened: Vec<String>,
    pub(crate) filled: Value,
    /// The plugin's own files in the design.
    pub(crate) blobs: BTreeMap<String, Vec<u8>>,
    /// What is selected in 3D, as SolidCraft lists it.
    pub(crate) selection: Vec<Value>,
    /// What the panel of devices was given: its lines and its rows, when it was given any.
    pub(crate) listed: Vec<(Vec<String>, Option<Vec<links::Row>>)>,
}

impl Stand {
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
        self.features.retain(|_, b| self.bodies.contains_key(b));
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

    fn add(&mut self, parent: i64, name: &str) -> i64 {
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

fn v3(v: &Value) -> [f64; 3] {
    [v[0].as_f64().unwrap(), v[1].as_f64().unwrap(), v[2].as_f64().unwrap()]
}

/// The corners of a box as `solid.box` takes it.
fn corners_of(args: &Value) -> Corners {
    let lo = v3(&args["corner"]);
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
                self.component(&active).bodies.push(name.clone());
                self.features.insert(feature, name);
                self.drawn_as.insert(feature, corners_of(args));
                json!({"feature": feature})
            }
            "component.rename" => {
                self.component(&args["component"]).name = args["name"].as_str().unwrap().into();
                json!({})
            }
            "body.rename" => {
                let (from, to) = (args["body"].as_str().unwrap(), args["name"].as_str().unwrap());
                if self.bodies.contains_key(to) {
                    return Err(Error::Command { command: command.into(), reason: format!("another body is called `{to}`") });
                }
                let to = to.to_string();
                let block = self.bodies.remove(from).unwrap();
                self.bodies.insert(to.clone(), block);
                let named = self.components.iter_mut().flat_map(|c| &mut c.bodies).chain(self.features.values_mut());
                named.filter(|b| *b == from).for_each(|b| b.clone_from(&to));
                json!({})
            }
            "timeline.inspect" => {
                let id = args["feature"].as_i64().unwrap();
                let gone = || Error::Command { command: command.into(), reason: "there is no such feature".into() };
                let (lo, hi) = self.features.get(&id).and_then(|_| self.drawn_as.get(&id)).ok_or_else(gone)?;
                json!({"definition": {"corner": lo, "length": hi[0] - lo[0], "width": hi[1] - lo[1], "height": hi[2] - lo[2]}})
            }
            "timeline.edit" => {
                let id = args["feature"].as_i64().unwrap();
                let gone = || Error::Command { command: command.into(), reason: "there is no such feature".into() };
                let body = self.features.get(&id).cloned().ok_or_else(gone)?;
                let (is, was) = (corners_of(&args["set"]), self.drawn_as[&id]);
                let by = [0, 1, 2].map(|k| self.bodies[&body].0[k] - was.0[k]);
                let moved = |p: [f64; 3]| [0, 1, 2].map(|k| p[k] + by[k]);
                self.bodies.insert(body, (moved(is.0), moved(is.1)));
                self.drawn_as.insert(id, is);
                json!({})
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
    fn progress(&mut self, _fraction: f32, _message: &str) {
        self.reports += 1;
    }
    fn say(&mut self, message: &str) {
        self.said.push(message.into());
    }
    fn show(&mut self, lines: &[String], waiting: &[Waiting]) {
        self.shown.push((lines.to_vec(), waiting.to_vec()));
    }
    fn show_devices(&mut self, lines: &[String], rows: Option<&[links::Row]>) {
        self.listed.push((lines.to_vec(), rows.map(<[links::Row]>::to_vec)));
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
        assert!(said.contains("D:/Panels/Line 3") && said.contains("Export for 3D"), "{said}");
    }
    // Without the `file` commands SolidCraft ends the run in words of its own, and adds what was noted.
    let mut h = Stand { no_file_commands: true, ..Stand::default() };
    refused(json!({"file": "+CP7.panel.json"}), &mut h);
    assert!(h.noted.iter().any(|n| n.contains("+CP7.panel.json")), "{:?}", h.noted);
}

#[test]
fn a_successful_import_ends_by_fitting_the_view_and_a_refused_one_leaves_it() {
    let mut h = Stand::default();
    h.import(&example_text());
    // The devices are listed after it, which reads the design and changes nothing.
    let reads = ["storage.get", "component.list", "component.metadata"];
    assert_eq!(h.calls.iter().map(|(c, _)| c.as_str()).rfind(|c| !reads.contains(c)), Some("view.fit"));
    let before = h.calls.len();
    let other = of_project("prj-00000000000000000000000000000099", None);
    execute(&mut h, "import", &json!({"exchange": other}).to_string()).unwrap_err();
    // Nor does bringing the panel up to date: the person is looking at something.
    h.import(&example_text());
    assert!(h.calls[before..].iter().all(|(c, _)| c != "view.fit"));
}

/// What a run returns as its message is what the person is shown, whole, in rows of the panel that do not wrap.
#[test]
fn each_run_shows_the_person_its_message() {
    let mut h = Stand::default();
    let imported = h.import(&example_text())["message"].clone();
    h.delete_component("-K01");
    let again = h.import(&example_text())["message"].clone();
    assert_eq!((h.said.len(), h.shown.len()), (2, 2));
    for ((message, (lines, _)), returned) in h.said.iter().zip(&h.shown).zip([imported, again]) {
        assert_eq!(*message, returned);
        assert_eq!(lines.join(" "), *message);
        assert!(lines.len() > 1 && lines.iter().all(|l| l.chars().count() <= 44), "{lines:?}");
    }
    assert!(h.shown[1].0.iter().any(|l| l.contains("-K01")), "{:?}", h.shown[1].0);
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
fn a_large_panel_import_accepts_fits_the_calls_one_run_may_make() {
    let devices = (0..1290).map(|n| plate_device(n, [100.0, 100.0], Some([10.0, 10.0, 10.0]), 0, false)).collect();
    let mut h = Stand::default();
    h.import(&with_devices(devices));
    assert!(h.calls.len() + h.reports <= MAX_COMMANDS, "{} commands and {} reports", h.calls.len(), h.reports);
}

#[test]
fn import_needs_a_source_and_an_entry_must_be_one_there_is() {
    let mut h = Stand::default();
    assert!(matches!(execute(&mut h, "import", "{}"), Err(Error::Invalid { .. })));
    assert!(matches!(execute(&mut h, "nothing", "{}"), Err(Error::Invalid { .. })));
}

const SMALL: Option<[f64; 3]> = Some([45.0, 90.0, 60.0]);

/// The example's panel at `code`, with a device on the plate and one on the door in the panel's `+DOOR`.
fn at_location(code: &str) -> (Stand, Value) {
    let mut v = example_value();
    v["enclosure"]["location"]["designation"] = json!(code);
    let mut on_door = door_device(2, [300.0, 500.0], SMALL);
    on_door["location"] = door_location();
    on_door["location"]["designation"] = json!(format!("{code}+DOOR"));
    let mut on_plate = plate_device(1, [150.0, 300.0], SMALL, 0, false);
    on_plate["location"] = v["enclosure"]["location"].clone();
    v["devices"] = json!([on_plate, on_door]);
    let mut h = Stand::default();
    h.import(&sealed(v.clone()));
    (h, v)
}

/// A cabinet at the top level and one under another location: every component says which cabinet it is of, and a device's its own
/// location too.
#[test]
fn each_component_carries_its_cabinet_and_a_devices_its_location() {
    for code in ["+CP1", "+CP1+A"] {
        let (h, x) = at_location(code);
        let cabinet = &x["enclosure"]["id"];
        assert!(h.components.iter().all(|c| c.properties["ecad.enclosure"] == *cabinet), "walls, plate, door, runs and devices");
        let door = &h.components[h.at("-K2")].properties;
        assert_eq!((&door["ecad.location"], &door["ecad.location_id"]), (&json!(format!("{code}+DOOR")), &door_location()["id"]));
    }
}

#[test]
fn a_folder_that_is_not_approved_is_said_with_the_way_out() {
    let mut h = Stand { files_refused: true, ..Stand::default() };
    let r = execute(&mut h, "import", &json!({"file": "+CP1.panel.json"}).to_string());
    assert!(matches!(r, Err(Error::Permission(s)) if s.contains("`panel`") && s.contains("exchange")));
}

#[test]
fn the_manifest_allows_every_command_the_entries_use_and_the_run_budget_they_count_on() {
    let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    // SolidCraft refuses a plugin that asks for more than the person's own ceiling, 256 unless they changed it, and gives a
    // long job over a million whatever that ceiling is.
    assert!(manifest["runtime"]["limits"]["host_calls"].as_u64().unwrap() <= 256);
    assert!(manifest["runtime"]["entries"].as_array().unwrap().iter().all(|e| e["job"] == true || e["effect"] == "read"));
    let allowed: Vec<&str> = manifest["runtime"]["commands"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    let mut h = Stand::default();
    h.import(&example_text());
    // The panel again with a device retagged and another resized.
    let mut newer = example_value();
    for d in newer["devices"].as_array_mut().unwrap() {
        if d["tag"] == "-K01" {
            (d["tag"], d["size"]) = (json!("-K09"), json!([50.0, 90.0, 75.0]));
        }
    }
    h.import(&sealed(newer));
    assert!(h.calls.iter().any(|(c, _)| c == "component.rename"));
    h.import(&example_text());
    for entry in ["devices", "goto", "unassign", "assign"] {
        h.selection = vec![json!({"kind": "body", "component": {"id": h.components[h.at("-K01")].id}})];
        execute(&mut h, entry, &json!({"device": "-K01"}).to_string()).unwrap();
    }
    h.from_ecad.clear();
    execute(&mut h, "import", "{}").unwrap_err();
    // What `send` asks for, with a view drawn again, a part cut at the door and one that is turned.
    let sent = crate::send::commands_of_a_full_run();
    assert!(sent.iter().any(|c| c == "drawing.export") && sent.iter().any(|c| c == "timeline.inspect" || c == "solid.box"));
    for c in h.calls.iter().map(|(c, _)| c).chain(&sent) {
        assert!(allowed.contains(&c.as_str()), "{c} is listed in the manifest");
    }
}

/// SolidCraft compares what the plugin declares with the manifest, and each button and row must name an entry there is.
#[test]
fn the_plugin_declares_the_manifests_panels_and_their_buttons_and_rows_name_entries() {
    let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    let ui = &manifest["runtime"]["ui"];
    assert!(ui.is_object());
    assert_eq!(serde_json::to_value(&UI).unwrap(), *ui);
    let has = |name: &Value| manifest["runtime"]["entries"].as_array().unwrap().iter().any(|e| e["name"] == *name);
    let nodes: Vec<&Value> = ui["panels"].as_array().unwrap().iter().flat_map(|p| p["layout"]["nodes"].as_array().unwrap()).collect();
    let buttons = nodes.iter().flat_map(|n| n["widget"]["toolbar"].as_array().into_iter().flatten()).map(|b| &b["entry"]);
    let rows = nodes.iter().flat_map(|n| ["on_select", "on_edit"].map(|k| &n["widget"]["table"][k])).filter(|v| !v.is_null());
    let named: Vec<&Value> = buttons.chain(rows).collect();
    assert_eq!(named, ["refresh", "import-selected", "assign", "unassign", "detailed", "outline", "devices", "import-selected", "goto", "goto"]);
    assert!(named.into_iter().all(has) && has(&ui["workspaces"][0]["on_enter"]));
}

/// SolidCraft keeps Run off for a form with a field it cannot draw, and heads the dialog with the schema's own title.
#[test]
fn every_form_has_a_title_and_only_fields_solidcraft_can_draw() {
    let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    let entries = manifest["runtime"]["entries"].as_array().unwrap();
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

/// SolidCraft writes a workspace's button with the entry's title, which is also its form's heading: so the buttons are entries
/// of their own, named as the buttons in the Model tab, and each opens the form of the entry that does the work.
#[test]
fn the_workspaces_buttons_have_the_short_names_and_open_the_form_with_the_full_title() {
    let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    let entry = |name: &str| manifest["runtime"]["entries"].as_array().unwrap().iter().find(|e| e["name"] == name).cloned().unwrap();
    let buttons = manifest["runtime"]["ui"]["workspaces"][0]["ribbon"][0]["groups"][0]["entries"].as_array().unwrap().clone();
    let mut h = Stand::default();
    assert_eq!(buttons, ["open-import", "send"]);
    // Sending asks nothing, so its button is the entry itself.
    assert_eq!(entry("send")["input_schema"]["x-solidcraft-dialog"], false);
    for button in buttons.iter().filter(|b| *b != "send") {
        let button = entry(button.as_str().unwrap());
        // SolidCraft runs it on the click, with no dialog of its own, only while it has no settings.
        assert_eq!((&button["effect"], &button["host_ui"]), (&json!("read"), &json!(false)));
        assert_eq!((&button["input_schema"]["x-solidcraft-dialog"], &button["input_schema"]["properties"]), (&json!(false), &json!({})));
        execute(&mut h, button["name"].as_str().unwrap(), "{}").unwrap();
        let form = entry(h.opened.last().unwrap());
        assert_eq!(form["slots"][0]["label"], button["input_schema"]["title"]);
    }
    assert_eq!(h.opened, ["import"]);
    assert!(h.calls.is_empty() && h.said.is_empty() && h.shown.is_empty());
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

pub(crate) const ONE: (&str, &str) = ("Pump 111111111111/+CP1.panel.json", "prj-11111111111100000000000000000001");
pub(crate) const TWO: (&str, &str) = ("Pump 222222222222/+CP1.panel.json", "prj-22222222222200000000000000000002");

#[test]
fn an_import_with_no_file_takes_the_newest_and_says_which_project_and_panel_it_was() {
    let (one, two) = (of_project(ONE.1, Some("Pump")), of_project(TWO.1, None));
    for (first, title) in [((ONE.0, &*one), "Pump"), ((TWO.0, &*two), "(no title)")] {
        let mut h = Stand::with_files(&[(ONE.0, &one), (TWO.0, &two), ("index.json", &index_of(&[first, (ONE.0, &one)]))]);
        let reply: Value = serde_json::from_str(&execute(&mut h, "import", r#"{"file": ""}"#).unwrap()).unwrap();
        assert_eq!(reply["file"], first.0);
        let message = reply["message"].as_str().unwrap();
        assert!(message.starts_with(&format!("Built panel +CP1 of project {title} with 3 devices")), "{message}");
        assert_eq!(h.shown.last().unwrap().1.len(), 2, "the table is filled again after the import");
    }
}

#[test]
fn import_selected_with_nothing_picked_imports_nothing() {
    let one = of_project(ONE.1, Some("Pump"));
    let mut h = Stand::with_files(&[(ONE.0, &one), ("index.json", &index_of(&[(ONE.0, &one)]))]);
    let r = execute(&mut h, "import-selected", r#"{"panel": "guide", "event": "press", "path": "import-selected"}"#);
    assert!(matches!(&r, Err(Error::Invalid { reason, .. }) if reason.contains("pick one")), "{r:?}");
    assert!(h.stored.is_none() && h.calls.is_empty());
}
