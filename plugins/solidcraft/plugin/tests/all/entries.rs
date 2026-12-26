//! The entries against a stand-in SolidCraft: what they ask it to do, what they refuse, and what the drawing's
//! map says about the components the import made.

use std::collections::{BTreeMap, BTreeSet};

use ecad_solidcraft_plugin::drawing_map::DxfMark;
use ecad_solidcraft_plugin::entries::{MAX_COMMANDS, MAX_REPLY_BYTES};
use ecad_solidcraft_plugin::links;
use ecad_solidcraft_plugin::panels::UI;
use ecad_solidcraft_plugin::projection::scale_of;
use ecad_solidcraft_plugin::waiting::Waiting;
use ecad_solidcraft_plugin::{Error, Host, MANIFEST, execute};
use serde_json::{Value, json};

use crate::common::{
    door_device, door_location, dxf_texts, example_text, example_value, index_of, of_project, plate_device, sealed, sheet_dxf, with_devices,
};

const SHEET: [f64; 2] = [420.0, 297.0];
/// The panel's files in the exchange folder.
pub(crate) const FOLDER: &str = "Line 3 0a1b2c3d4e5f";
const DXF: &str = "Line 3 0a1b2c3d4e5f/+CP1.dxf";
const MAP: &str = "Line 3 0a1b2c3d4e5f/+CP1.map.json";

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

/// One view on a drawing's sheet: what it was asked to show, where its middle is, and, as last looked at, the model box it
/// shows (x and z) and where that lands on the sheet.
#[derive(Debug, Clone)]
struct View {
    id: i64,
    drawing: String,
    asked: Value,
    at: [f64; 2],
    scale: String,
    /// The bodies it shows.
    drawn: Vec<String>,
    extents: ([f64; 2], [f64; 2]),
    boundary: ([f64; 2], [f64; 2]),
}

/// A note on a drawing's sheet, tied to a view (then `at` is from its middle) or not.
#[derive(Debug, Clone)]
struct Note {
    id: String,
    drawing: String,
    view: Option<i64>,
    at: [f64; 2],
    text: String,
    cap: f64,
}

/// A configuration table's row: its id, name and values.
type Row = (i64, String, BTreeMap<String, String>);

/// Answers the commands the plugin uses as SolidCraft would for axis-aligned boxes and front views, keeping what
/// it would keep in the design.
#[derive(Default, Clone)]
pub(crate) struct Stand {
    pub(crate) calls: Vec<(String, Value)>,
    pub(crate) components: Vec<Component>,
    pub(crate) bodies: BTreeMap<String, Corners>,
    /// Bodies that are not plain boxes.
    pub(crate) shaped: Vec<String>,
    pub(crate) stored: Option<Value>,
    views: Vec<View>,
    writes: Vec<String>,
    /// What ECAD wrote into the approved folder: each file's path and text.
    pub(crate) from_ecad: BTreeMap<String, String>,
    files_refused: bool,
    dxf_bytes: usize,
    no_sheet_size: bool,
    /// The last id given out, and the component new bodies go into.
    made: i64,
    pub(crate) active: i64,
    /// The body each box feature made.
    features: BTreeMap<i64, String>,
    /// The box each of them makes, before its component was moved.
    drawn_as: BTreeMap<i64, Corners>,
    rows: Vec<Row>,
    active_row: i64,
    /// The values the design has now, and whether it has changes its row does not hold.
    now: BTreeMap<String, String>,
    unsaved: bool,
    /// Each drawing: its id and name.
    drawings: Vec<(String, String)>,
    notes: Vec<Note>,
    /// Each dimension: its view and the body it measures.
    dimensions: Vec<(i64, String)>,
    /// The approved folder's files, and those another program holds open.
    pub(crate) disk: BTreeMap<String, Vec<u8>>,
    held: BTreeSet<String>,
    pub(crate) staged: Vec<(String, Vec<u8>)>,
    no_file_commands: bool,
    /// Progress reports, which SolidCraft counts with the commands.
    reports: usize,
    /// The text of a note SolidCraft refuses to add.
    refused_note: Option<String>,
    /// The notes that were on the sheet at the last export.
    exported_with: Vec<String>,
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
        Stand { dxf_bytes: 100, from_ecad, ..Stand::default() }
    }

    /// Import `text` as ECAD's export of the panel.
    pub(crate) fn import(&mut self, text: &str) -> Value {
        let x: Value = serde_json::from_str(text).unwrap();
        let file = format!("{FOLDER}/{}.panel.json", x["enclosure"]["location"]["designation"].as_str().unwrap());
        self.from_ecad.insert(file.clone(), text.into());
        serde_json::from_str(&execute(self, "import", &json!({"file": file}).to_string()).unwrap()).unwrap()
    }

    pub(crate) fn drawing(&mut self, params: Value) -> Result<Value, Error> {
        let before = self.clone();
        let r = execute(self, "drawing", &params.to_string()).map(|r| serde_json::from_str(&r).unwrap());
        // As SolidCraft does: files are published in order when the run succeeded, up to the first it cannot replace, and
        // a run that failed leaves the design as it was.
        let staged = std::mem::take(&mut self.staged);
        if r.is_ok() {
            for (name, data) in staged {
                if self.held.contains(&name) {
                    return Err(Error::Other(format!("publication failed: {name}: Access is denied")));
                }
                self.disk.insert(name, data);
            }
        } else {
            let run = std::mem::replace(self, before);
            (self.calls, self.writes, self.disk) = (run.calls, run.writes, run.disk);
        }
        r
    }

    fn fresh(&mut self) -> i64 {
        self.made += 1;
        self.made
    }

    /// Delete every drawing with its views and notes, as a person would.
    fn delete_drawings(&mut self) {
        self.drawings.clear();
        self.views.clear();
        self.notes.clear();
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

    fn suppressed(&self, path: &[i64]) -> bool {
        path.iter().any(|o| self.now.get(&format!("suppress_occurrence:{o}")).is_some_and(|v| v == "true"))
    }

    /// Work out what view `at` in the list shows and where that lands: views follow the model.
    fn look(&mut self, at: usize) {
        let v = &self.views[at];
        let paths = |v: &Value| -> Vec<Vec<i64>> { serde_json::from_value(v.clone()).unwrap_or_default() };
        let (shown, hidden) = (paths(&v.asked["source"]["occurrences"]), paths(&v.asked["hide"]));
        let left_out = |body: &str, path: &[i64]| {
            v.asked["hide_bodies"].as_array().is_some_and(|a| a.iter().any(|h| h["body"] == body && h["path"] == json!(path)))
        };
        let (mut lo, mut hi, mut drawn) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2], Vec::new());
        for (_, body, path, (blo, bhi)) in self.world() {
            let under = |list: &[Vec<i64>]| list.iter().any(|p| path.starts_with(p));
            if under(&shown) && !under(&hidden) && !left_out(&body, &path) {
                lo = [lo[0].min(blo[0]), lo[1].min(blo[2])];
                hi = [hi[0].max(bhi[0]), hi[1].max(bhi[2])];
                drawn.push(body);
            }
        }
        let s = scale_of(&v.scale).unwrap();
        let half = [(hi[0] - lo[0]) * s / 2.0, (hi[1] - lo[1]) * s / 2.0];
        let boundary = ([v.at[0] - half[0], v.at[1] - half[1]], [v.at[0] + half[0], v.at[1] + half[1]]);
        let v = &mut self.views[at];
        (v.drawn, v.extents, v.boundary) = (drawn, (lo, hi), boundary);
    }

    /// A view can be pointed only at what is not suppressed.
    fn check_source(&self, asked: &Value) -> Result<(), Error> {
        let paths: Vec<Vec<i64>> = serde_json::from_value(asked["source"]["occurrences"].clone()).unwrap_or_default();
        let gone = paths.iter().any(|p| self.suppressed(p));
        if gone { Err(Error::Command { command: "drawing.view".into(), reason: "that part is suppressed".into() }) } else { Ok(()) }
    }

    fn sheet_of(&self, drawing: &str) -> Value {
        let notes =
            |view: Option<i64>| -> Vec<&String> { self.notes.iter().filter(|n| n.drawing == drawing && n.view == view).map(|n| &n.id).collect() };
        let views: Vec<Value> = (self.views.iter().filter(|v| v.drawing == drawing))
            .map(|v| {
                let dimensions: Vec<usize> = self.dimensions.iter().enumerate().filter(|(_, d)| d.0 == v.id).map(|(i, _)| i).collect();
                json!({"id": v.id, "dimensions": dimensions, "balloons": [], "notes": notes(Some(v.id))})
            })
            .collect();
        json!({"id": format!("sheet of {drawing}"), "size_mm": SHEET, "views": views, "notes": notes(None), "title_block": null,
               "tables": [], "images": [], "revision_tags": []})
    }

    fn table(&self) -> Value {
        let rows: Vec<Value> = self.rows.iter().map(|(id, name, values)| json!({"id": id, "name": name, "values": values})).collect();
        let columns: Vec<&String> = self.now.keys().collect();
        let active = self.rows.iter().find(|r| r.0 == self.active_row).map(|r| &r.1);
        json!({"active": active, "columns": columns, "rows": rows, "matches": !self.unsaved})
    }

    fn row(&mut self, id: &Value) -> Option<&mut Row> {
        self.rows.iter_mut().find(|r| json!(r.0) == *id)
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
    fn stand_at(&mut self, name: &str, x: f64, z: f64, y: f64) {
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
            "timeline.edit" | "timeline.delete" => {
                let id = args["feature"].as_i64().unwrap();
                let gone = || Error::Command { command: command.into(), reason: "there is no such feature".into() };
                let body = self.features.get(&id).cloned().ok_or_else(gone)?;
                if command == "timeline.edit" {
                    let (is, was) = (corners_of(&args["set"]), self.drawn_as[&id]);
                    let by = [0, 1, 2].map(|k| self.bodies[&body].0[k] - was.0[k]);
                    let moved = |p: [f64; 3]| [0, 1, 2].map(|k| p[k] + by[k]);
                    self.bodies.insert(body, (moved(is.0), moved(is.1)));
                    self.drawn_as.insert(id, is);
                } else {
                    self.features.remove(&id);
                    self.bodies.remove(&body);
                    self.components.iter_mut().for_each(|c| c.bodies.retain(|b| *b != body));
                }
                json!({})
            }
            "config.table" => self.table(),
            "config.configure" => {
                if self.rows.is_empty() {
                    self.active_row = self.fresh();
                    self.rows.push((self.active_row, "Default".into(), BTreeMap::new()));
                }
                for o in args["occurrences"].as_array().unwrap() {
                    let column = format!("suppress_occurrence:{o}");
                    self.now.insert(column.clone(), "false".into());
                    self.rows.iter_mut().for_each(|r| drop(r.2.insert(column.clone(), "false".into())));
                }
                self.table()
            }
            "config.row" => {
                if args["name"].is_string() {
                    let id = self.fresh();
                    self.rows.push((id, args["name"].as_str().unwrap().into(), self.now.clone()));
                    json!({"id": id})
                } else {
                    let row = self.row(&args["name"]).unwrap();
                    for (k, v) in args["values"].as_object().unwrap() {
                        row.2.insert(k.clone(), v.as_str().unwrap().into());
                    }
                    json!({"id": args["name"]})
                }
            }
            "config.activate" => {
                self.now = self.row(&args["row"]).unwrap().2.clone();
                self.active_row = args["row"].as_i64().unwrap();
                self.unsaved = false;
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
                let live: BTreeSet<i64> = self.placed().iter().filter(|p| !self.suppressed(&p.path)).filter_map(|p| p.path.last().copied()).collect();
                let mut list = vec![json!({"id": 0, "name": "Design", "bodies": [], "occurrences": []})];
                list.extend(self.components.iter().map(|c| {
                    let occurrences: Vec<Value> = (c.placements.iter().enumerate())
                        .filter(|(_, (id, _))| live.contains(id))
                        .map(|(n, (id, _))| json!({"id": id, "component": c.id, "parent": c.parent, "name": format!("{}:{}", c.name, n + 1)}))
                        .collect();
                    let bodies = if args["compact"] == true { json!(c.bodies.len()) } else { json!(c.bodies) };
                    json!({"id": c.id, "name": c.name, "parent": c.parent, "bodies": bodies, "link": c.link, "occurrences": occurrences})
                }));
                json!({"components": list, "active": self.active})
            }
            "inspect.measure" => {
                let bodies: Vec<Value> = (self.world().iter().filter(|b| !self.suppressed(&b.2)))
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
            "drawing.open" => {
                let (id, name) = self.drawings.iter().find(|d| args["drawing"] == d.0).unwrap();
                json!({"id": id, "name": name, "placed_symbols": [], "sheets": [self.sheet_of(id)]})
            }
            "drawing.create" if self.no_sheet_size => json!({"id": "none", "sheets": [{"id": 1}]}),
            "drawing.create" => {
                let id = format!("drawing {}", self.fresh());
                self.drawings.push((id.clone(), args["name"].as_str().unwrap().into()));
                json!({"id": id, "sheets": [self.sheet_of(&id)]})
            }
            "drawing.status" => {
                let of = |b: &String| if self.bodies.contains_key(b) { "ok" } else { "lost" };
                json!({"dimensions": self.dimensions.iter().map(|(_, b)| json!({"status": of(b)})).collect::<Vec<_>>()})
            }
            "drawing.view.base" => {
                self.check_source(args)?;
                let id = self.fresh();
                self.views.push(View {
                    id,
                    drawing: args["sheet"].as_str().unwrap().trim_start_matches("sheet of ").into(),
                    asked: args.clone(),
                    at: [args["position_mm"][0].as_f64().unwrap(), args["position_mm"][1].as_f64().unwrap()],
                    scale: args["scale"].as_str().unwrap().into(),
                    drawn: vec![],
                    extents: Default::default(),
                    boundary: Default::default(),
                });
                self.look(self.views.len() - 1);
                json!({"view": id})
            }
            "drawing.view.edit" => {
                self.check_source(&args["set"])?;
                // SolidCraft judges an edit by the configuration the view still names as well.
                let named = self.views.iter().find(|v| args["view"] == v.id).unwrap().asked["configuration"].clone();
                let of_row = self.row(&named).map(|r| r.2.clone());
                let shown = self.now.clone();
                self.now = of_row.unwrap_or(shown.clone());
                let checked = self.check_source(&args["set"]);
                self.now = shown;
                checked?;
                let v = self.views.iter_mut().find(|v| args["view"] == v.id).unwrap();
                for (k, x) in args["set"].as_object().unwrap() {
                    v.asked[k] = x.clone();
                }
                json!({})
            }
            "drawing.view.inspect" => {
                let at = self.views.iter().position(|v| args["view"] == v.id).unwrap();
                self.look(at);
                let v = &self.views[at];
                json!({
                    "direction": {"x": [1.0, 0.0, 0.0], "y": [0.0, 0.0, 1.0]},
                    "extents": {"min": v.extents.0, "max": v.extents.1},
                    "boundary_mm": {"min": v.boundary.0, "max": v.boundary.1},
                    "settings": {"scale": {"value": v.scale}, "hide": {"set": v.asked["hide"]}, "hide_bodies": {"set": v.asked["hide_bodies"]}}
                })
            }
            "drawing.note.add" => {
                if self.refused_note.as_ref().is_some_and(|t| args["content"] == **t) {
                    return Err(Error::Command { command: command.into(), reason: "the note cannot be added".into() });
                }
                let id = format!("note {}", self.fresh());
                let view = args["anchor"]["view"].as_i64();
                let drawing = self.views.iter().find(|v| Some(v.id) == view).unwrap().drawing.clone();
                let at = [args["at"][0].as_f64().unwrap(), args["at"][1].as_f64().unwrap()];
                self.notes.push(Note {
                    id: id.clone(),
                    drawing,
                    view,
                    at,
                    text: args["content"].as_str().unwrap().into(),
                    cap: args["cap_mm"].as_f64().unwrap(),
                });
                json!({"note": id})
            }
            "drawing.note.edit" => {
                let n = self.notes.iter_mut().find(|n| args["note"] == n.id).unwrap();
                n.at = [args["set"]["at"][0].as_f64().unwrap(), args["set"]["at"][1].as_f64().unwrap()];
                json!({})
            }
            "drawing.note.inspect" => {
                let n = self.notes.iter().find(|n| args["note"] == n.id).unwrap();
                json!({"text": n.text, "record": {"at": n.at, "cap_mm": n.cap}})
            }
            "drawing.note.delete" => {
                let at = self.notes.iter().position(|n| args["note"] == n.id).unwrap();
                self.notes.remove(at);
                json!({})
            }
            "drawing.export" => {
                let drawing = args["sheet"].as_str().unwrap().trim_start_matches("sheet of ");
                self.exported_with = self.notes.iter().filter(|n| n.drawing == drawing).map(|n| n.text.clone()).collect();
                let dxf = sheet_dxf(self.dxf_bytes);
                let Some(path) = args["path"].as_str() else {
                    if dxf.len() > MAX_REPLY_BYTES + 100 {
                        return Err(Error::Limit("the reply is over 1 MiB".into()));
                    }
                    return Ok(json!({"dxf": dxf}));
                };
                if self.no_file_commands || self.files_refused {
                    return Err(Error::Permission("drawing.export writes files, which was not approved".into()));
                }
                let name = path.strip_prefix("grant:panel/").unwrap().to_string();
                // SolidCraft's export makes no folder; the plugin's own write does.
                let folder = name.rsplit_once('/').map_or("", |(f, _)| f);
                let there = |p: &String| p.rsplit_once('/').map_or("", |(f, _)| f) == folder;
                if !(folder.is_empty() || self.staged.iter().any(|(p, _)| there(p)) || self.disk.keys().chain(self.from_ecad.keys()).any(there)) {
                    return Err(Error::Command { command: command.into(), reason: "The system cannot find the path specified".into() });
                }
                if self.held.contains(&name) {
                    return Err(Error::Command { command: command.into(), reason: "Access is denied".into() });
                }
                // Written at once, whatever becomes of the run.
                let bytes = dxf.len();
                self.disk.insert(name, dxf.into_bytes());
                json!({"bytes": bytes})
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
        self.writes.push(path.into());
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
    let mut h = Stand { dxf_bytes: 100, ..Stand::default() };
    let imported = h.import(&example_text())["message"].clone();
    h.delete_component("-K01");
    let drawn = h.drawing(json!({})).unwrap()["message"].clone();
    assert_eq!((h.said.len(), h.shown.len()), (2, 2));
    for ((message, (lines, _)), returned) in h.said.iter().zip(&h.shown).zip([imported, drawn]) {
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
fn drawing_needs_an_imported_panel_and_import_needs_one_source() {
    let mut h = Stand::default();
    assert!(matches!(execute(&mut h, "drawing", "{}"), Err(Error::Unsupported(_))));
    assert!(matches!(execute(&mut h, "import", "{}"), Err(Error::Invalid { .. })));
    assert!(matches!(execute(&mut h, "nothing", "{}"), Err(Error::Invalid { .. })));
}

#[test]
fn the_drawing_maps_each_device_on_the_view_of_its_face_as_imported() {
    let (text, untagged) = example_with_an_untagged_device();
    let mut h = Stand::with_files(&[]);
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
    assert_eq!(h.writes, [DXF, MAP]);
    assert!(reply["message"].as_str().unwrap().contains("3 devices"), "{}", reply["message"]);
    for (v, drawn) in [plate, door].into_iter().zip(&h.views) {
        assert_eq!(v["scale"].as_f64(), scale_of(&drawn.scale), "each view gives the scale SolidCraft drew it at: {v}");
    }
    assert_views_fit(&h);
}

#[test]
fn each_drawn_tag_is_text_in_its_outline_and_the_drawing_area_leaves_the_border_out() {
    let (text, untagged) = example_with_an_untagged_device();
    let mut h = Stand::with_files(&[]);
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
    h.delete_drawings();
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
    let boxed = of(&h.drawing(json!({"detail": "full"})).unwrap());
    // Half as high again as the box, and beside it.
    let (lo, hi) = moved_by(h.corners("-K1"), [100.0, 0.0, 0.0]);
    h.insert_model("-K1", "Maker's model", (lo, [hi[0], hi[1], hi[2] + 45.0]));
    let both = h.drawing(json!({"detail": "full"})).unwrap();
    assert!(!h.views[0].drawn.contains(&"-K1".to_string()), "the box is not in the picture: {:?}", h.views[0]);
    assert!(h.views[0].drawn.contains(&"Maker's model".to_string()));
    assert!(both["message"].as_str().unwrap().contains("left out where a model is there too: -K1"), "{}", both["message"]);
    h.delete_bodies("-K1");
    let alone = h.drawing(json!({"detail": "full"})).unwrap();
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
    let reply = h.drawing(json!({"detail": "full"})).unwrap();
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
    let mut h = Stand { dxf_bytes: 100, ..Stand::default() };
    h.import(&sealed(v.clone()));
    (h, v)
}

/// A cabinet at the top level and one under another location: every component says which cabinet it is of, a device's its own
/// location too, and the map says the same on every entry.
#[test]
fn each_component_and_each_map_entry_carries_its_cabinet_and_location() {
    for code in ["+CP1", "+CP1+A"] {
        let (mut h, x) = at_location(code);
        let cabinet = &x["enclosure"]["id"];
        assert!(h.components.iter().all(|c| c.properties["ecad.enclosure"] == *cabinet), "walls, plate, door, runs and devices");
        let door = &h.components[h.at("-K2")].properties;
        assert_eq!((&door["ecad.location"], &door["ecad.location_id"]), (&json!(format!("{code}+DOOR")), &door_location()["id"]));

        let reply = h.drawing(json!({})).unwrap();
        assert_eq!(reply["files"], json!([format!("{FOLDER}/{code}.dxf"), format!("{FOLDER}/{code}.map.json")]));
        let map = &reply["map"];
        assert_eq!((&map["version"], &map["enclosure"]), (&json!(3), cabinet));
        let views = map["views"].as_array().unwrap();
        let entries: Vec<&Value> = views.iter().map(|v| &v["devices"]).chain([&map["devices"]]).flat_map(|d| d.as_array().unwrap()).collect();
        assert_eq!(entries.len(), 4, "each device in its view and in `devices`");
        for e in entries {
            let exported = x["devices"].as_array().unwrap().iter().find(|d| d["id"] == e["id"]).unwrap();
            assert_eq!((&e["enclosure"], &e["location"]), (cabinet, &exported["location"]), "{e}");
        }
        assert_eq!(views.iter().map(|v| v["looks_at"].as_str().unwrap()).collect::<Vec<_>>(), ["plate", "door"]);
    }
}

/// A device copied in from another design is drawn as its component says where it belongs, and named when it says nothing
/// or another cabinet.
#[test]
fn a_device_the_export_does_not_hold_belongs_where_its_component_says() {
    let (mut h, _) = at_location("+CP1");
    let at = h.corners("-K1");
    let mut props = h.components[h.at("-K1")].properties.clone();
    props["ecad.device"] = json!(id(9));
    h.add(0, "Copied");
    h.components.last_mut().unwrap().bodies.push("Copied".into());
    h.bodies.insert("Copied".into(), moved_by(at, [80.0, 0.0, 0.0]));
    let mut with = |f: &dyn Fn(&mut Value)| {
        let mut p = props.clone();
        f(&mut p);
        h.components.last_mut().unwrap().properties = p;
        h.drawing(json!({"detail": "full"})).unwrap()
    };
    let same = with(&|_| {});
    let e = in_view(view(&same["map"], "plate"), &id(9)).expect("drawn").clone();
    assert_eq!(e["location"]["designation"], "+CP1");
    let other = with(&|p| {
        p["ecad.enclosure"] = json!("enc-000000000000000000000000000000ff");
        p["ecad.location"] = json!("+CP2");
    });
    assert!(in_view(view(&other["map"], "plate"), &id(9)).is_none());
    assert!(other["message"].as_str().unwrap().contains("belongs to another cabinet, at +CP2"), "{}", other["message"]);
    let none = with(&|p| p["ecad.location_id"] = Value::Null);
    assert!(none["message"].as_str().unwrap().contains("carries no ECAD location"), "{}", none["message"]);
}

/// A design imported before the files gave locations is refused with what to do.
#[test]
fn a_panel_imported_from_an_older_export_is_not_drawn() {
    let (mut h, _) = at_location("+CP1");
    h.stored.as_mut().unwrap()["panel"].as_object_mut().unwrap().remove("version");
    let r = h.drawing(json!({}));
    assert!(matches!(&r, Err(Error::Unsupported(s)) if s.contains("export the panel again")), "{r:?}");
    assert!(h.disk.is_empty());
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
    // SolidCraft refuses a plugin that asks for more than the person's own ceiling, 256 unless they changed it, and gives a
    // long job over a million whatever that ceiling is.
    assert!(manifest["runtime"]["limits"]["host_calls"].as_u64().unwrap() <= 256);
    assert!(manifest["runtime"]["entries"].as_array().unwrap().iter().all(|e| e["job"] == true || e["effect"] == "read"));
    let allowed: Vec<&str> = manifest["runtime"]["commands"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    let mut h = Stand { dxf_bytes: 100, ..Stand::default() };
    h.import(&example_text());
    for detail in ["outline", "full"] {
        h.drawing(json!({"detail": detail})).unwrap();
        // Again with a device moved, another gone and the first in both views, so everything kept is brought up to date.
        h.shift("-K01", [30.0, 0.0, 0.0]);
        h.delete_bodies("-S01");
        h.drawing(json!({"detail": detail})).unwrap();
    }
    h.delete_component("ECAD outline");
    h.drawing(json!({})).unwrap();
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
    for (c, _) in &h.calls {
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
    assert!(forms.iter().any(|e| e["name"] == "import") && forms.iter().any(|e| e["name"] == "drawing"));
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
fn the_workspaces_buttons_have_the_short_names_and_open_the_forms_with_the_full_titles() {
    let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    let entry = |name: &str| manifest["runtime"]["entries"].as_array().unwrap().iter().find(|e| e["name"] == name).cloned().unwrap();
    let buttons = manifest["runtime"]["ui"]["workspaces"][0]["ribbon"][0]["groups"][0]["entries"].as_array().unwrap().clone();
    let mut h = Stand::default();
    assert_eq!(buttons, ["open-import", "send", "open-drawing"]);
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
    assert_eq!(h.opened, ["import", "drawing"]);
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

fn two_devices() -> Stand {
    let mut h = Stand { dxf_bytes: 100, ..Stand::default() };
    h.import(&with_devices(vec![plate_device(1, [150.0, 300.0], SMALL, 0, false), door_device(2, [300.0, 500.0], SMALL)]));
    h
}

/// The corners of the outline's box for `name` that view `at` draws.
fn outline_box(h: &Stand, at: usize, name: &str) -> Corners {
    let body = h.views[at].drawn.iter().find(|b| b.split(" #").next() == Some(&format!("Outline of {name}"))).expect(name);
    h.bodies[body]
}

#[test]
fn a_panel_whose_detail_passes_one_mib_goes_by_file_and_as_text_is_refused_with_both_ways_out() {
    let mut h = Stand { dxf_bytes: 3 * MAX_REPLY_BYTES, ..two_devices() };
    let reply = h.drawing(json!({"detail": "full"})).unwrap();
    assert_eq!(reply["files"], json!([DXF, MAP]));
    assert!(h.disk[DXF].len() > MAX_REPLY_BYTES);
    assert_eq!(serde_json::from_slice::<Value>(&h.disk[MAP]).unwrap(), reply["map"], "the map of that drawing beside it");
    assert_eq!(reply["map"]["dxf"], json!({"bytes": h.disk[DXF].len()}), "too large to read back, so the map names it by length");
    h.drawing(json!({"detail": "full"})).unwrap();
    assert!(h.notes.iter().any(|n| n.text == "-K1"), "the tags are on SolidCraft's sheet after a run");
    assert_eq!(h.exported_with, ["Mounting plate", "Door"], "the titles are in the file, and the tags only in the map ECAD draws them from");
    let r = h.drawing(json!({"detail": "full", "files": false, "include_dxf": true}));
    assert!(matches!(&r, Err(Error::Limit(s)) if s.contains("files: true") && s.contains("detail: outline")), "{r:?}");
}

#[test]
fn an_outline_of_too_many_parts_is_refused_with_the_way_out() {
    let mut h = Stand { dxf_bytes: 3 * MAX_REPLY_BYTES, ..two_devices() };
    let r = h.drawing(json!({}));
    assert!(matches!(&r, Err(Error::Limit(s)) if s.contains("detail: full")), "{r:?}");
    assert!(h.disk.is_empty());
}

#[test]
fn full_detail_without_the_file_commands_says_what_to_approve_and_the_outline_does_without() {
    let mut h = Stand { no_file_commands: true, ..two_devices() };
    let r = h.drawing(json!({"detail": "full"}));
    assert!(
        matches!(&r, Err(Error::Permission(s)) if s.contains("approve") && s.contains("`file`") && s.contains("`panel`") && s.contains("detail: outline")),
        "{r:?}"
    );
    assert!(h.disk.is_empty(), "no map without its DXF");
    h.drawing(json!({})).unwrap();
    assert_eq!(h.disk.len(), 2);
}

#[test]
fn a_dxf_that_cannot_be_replaced_leaves_the_earlier_drawing_and_its_map() {
    for detail in ["outline", "full"] {
        let mut h = two_devices();
        h.drawing(json!({"detail": detail})).unwrap();
        let (before, stored) = (h.disk.clone(), h.stored.clone());
        h.shift("-K1", [100.0, 0.0, 0.0]);
        h.held.insert(DXF.into());
        assert!(h.drawing(json!({"detail": detail})).is_err());
        assert_eq!(h.disk, before, "{detail}: both files are the earlier ones");
        if detail == "full" {
            assert_eq!(h.stored, stored, "the design is as it was too");
        }
        h.held.clear();
        h.drawing(json!({"detail": detail})).unwrap();
        assert_ne!(h.disk[MAP], before[MAP], "{detail}: written once the file is free");
    }
}

#[test]
fn a_device_reaching_the_plate_and_the_door_is_in_both_views() {
    for detail in ["outline", "full"] {
        let mut h = two_devices();
        let (plate, door) = (h.corners("Mounting plate").0[1], h.corners("Door").1[1]);
        let b = h.bodies.get_mut("-K1").unwrap();
        (b.0[1], b.1[1]) = (door + 1.0, plate);
        let reply = h.drawing(json!({"detail": detail})).unwrap();
        for looks in ["plate", "door"] {
            assert!(in_view(view(&reply["map"], looks), &id(1)).is_some(), "{detail}: on the {looks} view");
        }
        for v in &h.views {
            assert!(v.drawn.iter().any(|b| b.contains("-K1")), "{detail}: drawn in {v:?}");
        }
        assert_eq!(reply["devices_drawn"], 2, "one device, though in two views");
        assert!(reply["message"].as_str().unwrap().contains("reaches both: -K1"), "{}", reply["message"]);
    }
}

/// What the person does to the drawing stays: its name, where a view and a title stand, a view's scale, and their note.
#[test]
fn a_later_run_keeps_the_drawing_and_the_map_follows_the_view_the_person_moved() {
    for detail in ["outline", "full"] {
        let mut h = two_devices();
        let first = h.drawing(json!({"detail": detail})).unwrap();
        let (drawing, view_id, title) =
            (h.drawings[0].0.clone(), h.views[0].id, h.notes.iter().find(|n| n.text == "Mounting plate").unwrap().clone());
        h.drawings[0].1 = "My cabinet".into();
        h.views[0].at[1] += 40.0;
        h.views[0].scale = "1:10".into();
        h.notes.push(Note { id: "mine".into(), drawing: drawing.clone(), view: None, at: [30.0, 30.0], text: "Ask Jo".into(), cap: 3.5 });
        h.notes.iter_mut().find(|n| n.id == title.id).unwrap().at = [5.0, 60.0];
        h.shift("-K1", [50.0, 0.0, 0.0]);
        let again = h.drawing(json!({"detail": detail, "paper": "a4"})).unwrap();
        assert_eq!(h.drawings, [(drawing, "My cabinet".to_string())], "{detail}: the same drawing");
        assert_eq!(again["sheet"], first["sheet"]);
        assert_eq!((h.views.len(), h.views[0].id, h.views[0].scale.as_str()), (2, view_id, "1:10"), "{detail}");
        assert!(h.notes.iter().any(|n| n.id == "mine" && n.text == "Ask Jo"), "{detail}: {:?}", h.notes);
        let titles: Vec<&Note> = h.notes.iter().filter(|n| n.text == "Mounting plate").collect();
        assert!(titles.len() == 1 && (titles[0].at[1] - 60.0).abs() < 0.01, "{detail}: the title where the person put it: {titles:?}");

        let (v, s) = (&h.views[0], 0.1);
        assert_eq!(view(&again["map"], "plate")["scale"].as_f64(), Some(s));
        let k1 = h.corners("-K1");
        let x = v.boundary.0[0] + (k1.0[0] - v.extents.0[0]) * s;
        let z = v.boundary.0[1] + (k1.0[2] - v.extents.0[1]) * s;
        let at = &in_view(view(&again["map"], "plate"), &id(1)).unwrap()["outline"][0];
        assert!((at[0].as_f64().unwrap() - x).abs() < 0.01 && (at[1].as_f64().unwrap() - z).abs() < 0.01, "{detail}: {at} is not {x}, {z}");
        let area = &again["map"]["sheet"]["drawing_area"];
        assert!(area[0][0].as_f64().unwrap() <= 30.0 && area[0][1].as_f64().unwrap() <= 30.0, "{detail}: the person's note is kept too: {area}");
        assert_eq!(again["map"]["sheet"]["name"], "My cabinet");
    }
}

/// Every view is made without hidden lines until the person turns them on for it; that and what they hide in it stay,
/// also when the parts on the door change.
#[test]
fn a_later_run_keeps_a_views_own_settings() {
    let mut h = two_devices();
    h.insert_model("Door", "Lock", moved_by(h.corners("Door"), [0.0; 3]));
    h.drawing(json!({"detail": "full"})).unwrap();
    h.drawing(json!({})).unwrap();
    assert!(h.views.len() == 4 && h.views.iter().all(|v| v.asked["visual_style"] == "visible"), "off at first: {:?}", h.views);
    let hidden_lines = |h: &Stand| h.views[1].asked["visual_style"] == "visible_hidden";
    let lock = h.placed().into_iter().find(|p| h.components[p.component].name == "Lock").unwrap().path;
    h.views[1].asked["visual_style"] = json!("visible_hidden");
    h.views[1].asked["tangent_edges"] = json!("show");
    h.views[1].asked["hide"] = json!([lock]);
    h.drawing(json!({"detail": "full"})).unwrap();
    assert!(hidden_lines(&h), "kept with nothing changed");

    // -K1 goes to the door with a model beside its box, so what the view draws and leaves out both change.
    let door = h.corners("Door").1[1];
    h.stand_at("-K1", 150.0, 300.0, door + 60.0);
    h.insert_model("-K1", "Maker's model", h.corners("-K1"));
    h.drawing(json!({"detail": "full"})).unwrap();
    let v = &h.views[1];
    assert!(v.drawn.contains(&"Maker's model".to_string()) && !v.drawn.contains(&"-K1".to_string()), "{v:?}");
    assert!(!v.drawn.contains(&"Lock".to_string()), "what the person hid stays hidden: {v:?}");
    assert!(hidden_lines(&h) && v.asked["tangent_edges"] == "show", "{v:?}");
}

#[test]
fn a_deleted_drawing_is_made_again_and_said_so_and_a_deleted_view_stays_deleted() {
    let mut h = two_devices();
    let first = h.drawing(json!({})).unwrap();
    assert!(!first["message"].as_str().unwrap().contains("made again"));
    h.delete_drawings();
    let again = h.drawing(json!({})).unwrap();
    assert!(again["message"].as_str().unwrap().contains("deleted, so it was made again"), "{}", again["message"]);
    assert_eq!((h.drawings.len(), h.views.len()), (1, 2));

    let door = h.views.remove(1).id;
    h.notes.retain(|n| n.view != Some(door));
    let without = h.drawing(json!({})).unwrap();
    assert_eq!((h.views.len(), &without["not_drawn"]), (1, &json!(["-K2"])));
    assert!(without["message"].as_str().unwrap().contains("-K2 (its view was deleted from the sheet)"), "{}", without["message"]);
    h.views.clear();
    let r = h.drawing(json!({}));
    assert!(matches!(&r, Err(Error::Unsupported(s)) if s.contains("delete the drawing")), "{r:?}");
    assert!(h.calls.iter().all(|(c, _)| c != "drawing.delete" && c != "drawing.view.delete"), "the plugin deletes neither");
}

/// The boxes the outline is drawn from are never read as the panel: not by the map, the full-detail views or the next
/// import, whether they are switched off, as a run leaves them, or on, as a person may have them.
#[test]
fn the_outlines_boxes_are_never_taken_for_the_panel() {
    let mut h = two_devices();
    let devices = |r: &Value| (r["map"]["devices"].clone(), r["map"]["views"].clone(), r["not_drawn"].clone());
    let before = devices(&h.drawing(json!({"detail": "full"})).unwrap());
    assert!(h.components.iter().all(|c| !c.name.contains("outline")), "full detail makes no boxes");
    h.drawing(json!({})).unwrap();
    let own = h.components[h.at("ECAD outline")].id + 1;
    assert!(h.suppressed(&[own]), "switched off after the run");

    h.now = h.rows.iter().find(|r| r.1 == "ECAD outline").unwrap().2.clone();
    h.active_row = h.rows.iter().find(|r| r.1 == "ECAD outline").unwrap().0;
    assert!(!h.suppressed(&[own]), "the person's choice to look at them");
    let full = h.drawing(json!({"detail": "full"})).unwrap();
    assert_eq!(devices(&full), before);
    let sheet = full["sheet"].as_str().unwrap().trim_start_matches("sheet of ").to_string();
    for v in h.views.iter().filter(|v| v.drawing == sheet) {
        assert!(v.drawn.iter().all(|b| !b.starts_with("Outline of")), "{v:?}");
    }
    assert_eq!(devices(&h.drawing(json!({})).unwrap()).0, before.0);
    // Not even dragged into a device, where any other component would be the device's model.
    let (at, k1) = (h.at("ECAD outline"), h.components[h.at("-K1")].id);
    h.components[at].parent = k1;
    assert_eq!(devices(&h.drawing(json!({"detail": "full"})).unwrap()).0, before.0);
    h.components[at].parent = 0;
    assert!(!h.suppressed(&[own]), "and it stays their choice");
    let boxes = h.bodies.clone();
    let again = h.import(&with_devices(vec![plate_device(1, [150.0, 300.0], SMALL, 0, false), door_device(2, [300.0, 500.0], SMALL)]));
    assert_eq!((&again["new"], &again["gone_from_ecad"], &again["missing_in_3d"]), (&json!([]), &json!([]), &json!([])));
    assert_eq!(h.bodies, boxes);
}

#[test]
fn a_moved_device_keeps_its_box_in_front_of_the_plate_and_a_part_gone_loses_it() {
    let mut h = two_devices();
    h.drawing(json!({})).unwrap();
    let (features, first) = (h.features.clone(), outline_box(&h, 0, "-K1"));
    h.calls.clear();
    h.shift("-K1", [40.0, 0.0, 10.0]);
    h.delete_bodies("-K2");
    h.drawing(json!({})).unwrap();
    assert_eq!(h.calls.iter().filter(|(c, _)| c == "timeline.edit").count(), 1, "only the box of what moved is touched");
    let moved = outline_box(&h, 0, "-K1");
    assert!((moved.0[0] - first.0[0] - 40.0).abs() < 0.01 && (moved.0[2] - first.0[2] - 10.0).abs() < 0.01, "{first:?} to {moved:?}");
    assert!(moved.1[1] < outline_box(&h, 0, "the face").0[1], "in front of the plate");
    assert!(h.features.iter().all(|(f, b)| features.get(f) == Some(b)), "no box is made anew: {:?}", h.features);
    assert_eq!(h.features.len(), features.len() - 1, "only -K2's is gone");

    // One the person deleted is made again, though nothing moved.
    let (feature, body) = h.features.iter().find(|(_, b)| b.starts_with("Outline of -K1")).map(|(f, b)| (*f, b.clone())).unwrap();
    h.features.remove(&feature);
    h.bodies.remove(&body);
    h.components.iter_mut().for_each(|c| c.bodies.retain(|b| *b != body));
    let reply = h.drawing(json!({})).unwrap();
    assert!(reply["message"].as_str().unwrap().contains("made again"), "{}", reply["message"]);
    outline_box(&h, 0, "-K1");
}

#[test]
fn a_deleted_outline_component_is_made_again_with_what_that_cost() {
    let mut h = two_devices();
    h.drawing(json!({})).unwrap();
    h.dimensions = vec![(h.views[0].id, "Outline of -K1".into()), (h.views[0].id, "-K1".into())];
    h.delete_component("ECAD outline");
    let ids = (h.drawings[0].0.clone(), h.views[0].id);
    let reply = h.drawing(json!({})).unwrap();
    let said = reply["message"].as_str().unwrap();
    assert!(said.contains("`ECAD outline` was deleted, so it was made again"), "{said}");
    assert_eq!((h.drawings[0].0.clone(), h.views[0].id), ids, "the drawing and its views are kept");
    outline_box(&h, 0, "-K1");
    assert!(h.suppressed(&[h.components[h.at("ECAD outline")].id + 1]));
}

/// Switching the boxes on and off goes through the design's configuration, which would undo what it does not hold.
/// Someone who switched the boxes on by hand and changed more keeps those changes.
#[test]
fn boxes_switched_on_by_hand_are_not_switched_off_over_other_changes() {
    let mut h = two_devices();
    h.drawing(json!({})).unwrap();
    let k1 = h.placed().into_iter().find(|p| h.components[p.component].name == "-K1").unwrap().path[0];
    h.now.values_mut().for_each(|v| *v = "false".into());
    h.now.insert(format!("suppress_occurrence:{k1}"), "true".into());
    h.unsaved = true;
    let theirs = h.now.clone();
    let r = h.drawing(json!({}));
    assert!(matches!(&r, Err(Error::Unsupported(s)) if s.contains("configuration")), "{r:?}");
    assert_eq!(h.now, theirs);
}

/// With the outline's own row active, the panel is as that row holds it: said when another row holds it otherwise.
#[test]
fn a_drawing_made_in_the_outlines_own_row_says_so_when_another_row_differs() {
    let mut h = two_devices();
    h.drawing(json!({})).unwrap();
    let theirs = h.active_row;
    let ours = h.rows.iter().find(|r| r.1 == "ECAD outline").unwrap().0;
    let warns =
        |h: &mut Stand, detail: &str| h.drawing(json!({"detail": detail})).unwrap()["message"].as_str().unwrap().contains("activate your own");
    let activate = |h: &mut Stand, row: i64| h.run("config.activate", &json!({"row": row})).unwrap();
    activate(&mut h, ours);
    assert!(!warns(&mut h, "outline") && !warns(&mut h, "full"), "nothing differs but the boxes");

    let k1 = h.placed().into_iter().find(|p| h.components[p.component].name == "-K1").unwrap().path[0];
    let column = format!("suppress_occurrence:{k1}");
    h.now.insert(column.clone(), "false".into());
    h.rows.iter_mut().for_each(|r| drop(r.2.insert(column.clone(), (r.0 == theirs).to_string())));
    assert!(warns(&mut h, "outline") && warns(&mut h, "full"));
    activate(&mut h, theirs);
    assert!(!warns(&mut h, "outline") && !warns(&mut h, "full"), "their own row is drawn as it is");
}

/// One rail model placed twice is two rails, each with a box that follows it.
#[test]
fn each_placement_of_one_rail_has_its_own_box() {
    let mut h = two_devices();
    let rails = h.components.iter().find(|c| c.properties["ecad.role"] == "plate runs").unwrap().name.clone();
    let front = h.corners("Mounting plate").0[1];
    h.insert_model(&rails, "Maker's rail", ([50.0, front - 8.0, 400.0], [250.0, front, 435.0]));
    let second = h.fresh();
    let at = h.at("Maker's rail");
    h.components[at].placements.push((second, [0.0, 0.0, 200.0]));
    let boxes = |h: &Stand| {
        let of = |b: &&String| b.starts_with("Outline of Maker");
        let mut z: Vec<f64> = h.features.values().filter(of).map(|b| h.bodies[b].0[2]).collect();
        z.sort_by(f64::total_cmp);
        z
    };
    h.drawing(json!({})).unwrap();
    assert_eq!(boxes(&h), [400.0, 600.0]);
    h.components[at].placements[1].1[2] = 100.0;
    h.drawing(json!({})).unwrap();
    assert_eq!(boxes(&h), [400.0, 500.0], "the box went with its rail");
    h.components[at].placements.pop();
    h.drawing(json!({})).unwrap();
    assert_eq!(boxes(&h), [400.0], "and goes when the rail does");
}

/// A kept view of a face that is no longer in 3D would be sent as it was: refused, with nothing written, until the person
/// puts the face back or deletes the view.
#[test]
fn a_kept_view_of_a_face_that_is_gone_is_refused() {
    for detail in ["outline", "full"] {
        for (face, at) in [("Mounting plate", 0), ("Door", 1)] {
            let mut h = two_devices();
            h.drawing(json!({"detail": detail})).unwrap();
            let (disk, notes) = (h.disk.clone(), h.notes.len());
            // Nothing is left on the face: neither it nor its rails.
            let role = h.components[h.at(face)].properties["ecad.role"].as_str().unwrap().to_string();
            let gone: Vec<String> = h
                .components
                .iter()
                .filter(|c| c.properties["ecad.role"].as_str().is_some_and(|r| r.starts_with(&role)))
                .map(|c| c.name.clone())
                .collect();
            gone.iter().for_each(|n| h.delete_bodies(n));
            let r = h.drawing(json!({"detail": detail}));
            assert!(matches!(&r, Err(Error::Unsupported(s)) if s.contains(face) && s.contains("view")), "{detail} {face}: {r:?}");
            assert!(h.disk == disk && h.notes.len() == notes, "the files and the titles are as they were");
            let view = h.views.remove(at).id;
            h.notes.retain(|n| n.view != Some(view));
            h.drawing(json!({"detail": detail})).expect("with its view deleted the other face is drawn");
        }
    }
}

/// A tag the sheet refuses is said, and those put before and after it are still known as the plugin's own at the next run.
#[test]
fn a_refused_tag_leaves_the_others_known_as_the_plugins() {
    for detail in ["outline", "full"] {
        let mut h = two_devices();
        h.refused_note = Some("-K2".into());
        let reply = h.drawing(json!({"detail": detail})).unwrap();
        assert!(reply["message"].as_str().unwrap().contains("lacks some of the tags"), "{}", reply["message"]);
        h.refused_note = None;
        let again = h.drawing(json!({"detail": detail})).unwrap();
        assert_eq!(again["map"]["sheet"]["drawing_area"], reply["map"]["sheet"]["drawing_area"], "nothing counts as the person's");
        assert_eq!(h.notes.iter().filter(|n| n.text == "-K1").count(), 1);
    }
}

#[test]
fn a_design_with_changes_its_configuration_does_not_hold_is_not_switched() {
    let mut h = two_devices();
    h.drawing(json!({})).unwrap();
    h.unsaved = true;
    h.drawing(json!({})).expect("nothing to switch when the views stay as they are");
    assert!(h.unsaved, "their changes are left alone");
    h.delete_drawings();
    let r = h.drawing(json!({}));
    assert!(matches!(&r, Err(Error::Unsupported(s)) if s.contains("configuration")), "{r:?}");
    assert!(h.unsaved);
    h.drawing(json!({"detail": "full"})).expect("full detail leaves the configurations alone");
    assert!(h.unsaved);
}

/// The map in `disk` names the DXF beside it, whichever program wrote that one.
#[test]
fn the_map_names_the_dxf_it_is_written_with() {
    for detail in ["outline", "full"] {
        let mut h = two_devices();
        let reply = h.drawing(json!({"detail": detail})).unwrap();
        let mark = DxfMark::of(&h.disk[DXF]);
        assert_eq!(reply["map"]["dxf"], json!({"bytes": mark.bytes, "sha256": mark.sha256}), "{detail}");
        assert_eq!(serde_json::from_slice::<Value>(&h.disk[MAP]).unwrap(), reply["map"], "{detail}");
        assert_eq!(h.writes.last().unwrap(), MAP, "{detail}: the map is the last file written");
    }
    let mut h = two_devices();
    let reply = h.drawing(json!({"files": false, "include_dxf": true})).unwrap();
    assert_eq!(reply["map"]["dxf"]["sha256"], json!(DxfMark::of(reply["dxf"].as_str().unwrap().as_bytes()).sha256), "of the text returned");
    let reply = h.drawing(json!({"detail": "full", "files": false})).unwrap();
    assert!(reply["map"]["dxf"].is_null(), "there is no DXF to name");
}

/// A run in full detail stopped after SolidCraft wrote the DXF leaves the earlier map, which then names another DXF.
#[test]
fn a_run_stopped_after_the_export_leaves_a_map_that_names_the_earlier_dxf() {
    let mut h = two_devices();
    h.drawing(json!({"detail": "full"})).unwrap();
    h.dxf_bytes = 5000;
    h.held.insert(MAP.into());
    assert!(h.drawing(json!({"detail": "full"})).is_err());
    let map: Value = serde_json::from_slice(&h.disk[MAP]).unwrap();
    assert_ne!(map["dxf"]["sha256"], json!(DxfMark::of(&h.disk[DXF]).sha256));
}

const ONE: (&str, &str) = ("Pump 111111111111/+CP1.panel.json", "prj-11111111111100000000000000000001");
const TWO: (&str, &str) = ("Pump 222222222222/+CP1.panel.json", "prj-22222222222200000000000000000002");

/// Two projects of one title with the same panel waiting: each design sends its drawing back to the project it was imported
/// from, however the other one is listed.
#[test]
fn a_drawing_goes_back_to_its_own_project_when_two_are_waiting() {
    let (one, two) = (of_project(ONE.1, Some("Pump")), of_project(TWO.1, Some("Pump")));
    let index = index_of(&[(TWO.0, &two), (ONE.0, &one)]);
    for (picked, detail) in [(ONE.0, "outline"), (TWO.0, "outline"), (ONE.0, "full"), (TWO.0, "full")] {
        let mut h = Stand::with_files(&[(ONE.0, &one), (TWO.0, &two), ("index.json", &index)]);
        let event = json!({"panel": "guide", "event": "press", "path": "import-selected", "row": picked, "value": null});
        execute(&mut h, "import-selected", &event.to_string()).unwrap();
        // A newer export of the other project changes nothing for this design, nor does its own subfolder being deleted.
        h.from_ecad.remove(picked);
        h.drawing(json!({"detail": detail})).unwrap();
        let folder = picked.split_once('/').unwrap().0;
        let sent: Vec<&String> = h.disk.keys().collect();
        assert_eq!(sent, [&format!("{folder}/+CP1.dxf"), &format!("{folder}/+CP1.map.json")], "{detail}");
    }
}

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

/// A design that keeps no place for its drawing (imported as text, say) is refused before anything changes, in words that say
/// what to do; an agent still gets the drawing as text.
#[test]
fn a_design_with_no_project_folder_is_told_what_to_do() {
    let mut h = Stand::with_files(&[]);
    execute(&mut h, "import-text", &json!({"exchange": example_text()}).to_string()).unwrap();
    let r = h.drawing(json!({}));
    assert!(
        matches!(&r, Err(Error::Unsupported(s)) if s.contains("Export for 3D") && s.contains("new design") && s.contains("files: false")),
        "{r:?}"
    );
    assert!(h.drawings.is_empty() && h.disk.is_empty());
    assert!(h.drawing(json!({"files": false, "include_dxf": true})).unwrap()["dxf"].is_string());
}
