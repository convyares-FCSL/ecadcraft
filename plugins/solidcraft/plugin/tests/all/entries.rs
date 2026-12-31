//! The import against a stand-in SolidCraft: what it keeps, that it changes nothing in 3D, and what it refuses; and the manifest: the
//! commands, the forms and the buttons it lists are those the plugin uses and has.

use std::collections::{BTreeMap, BTreeSet};

use ecad_solidcraft_plugin::entries::MAX_REPLY_BYTES;
use ecad_solidcraft_plugin::facing::turned;
use ecad_solidcraft_plugin::list::{Lists, Pane, Row, THIN};
use ecad_solidcraft_plugin::panels::{Shown, UI, columns};
use ecad_solidcraft_plugin::{Error, Host, MANIFEST, execute};
use serde_json::{Value, json};

use crate::built::{assigned, build};
use crate::common::{example_text, example_value, index_of, of_project, plate_device, sealed, with_devices};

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
    /// `view.list` is refused.
    pub views_refused: bool,
    /// The last id given out, and the component new bodies go into.
    made: i64,
    pub(crate) active: i64,
    /// Each drawing: its id and name.
    drawings: Vec<(String, String)>,
    /// The approved folder's files.
    pub(crate) disk: BTreeMap<String, Vec<u8>>,
    pub(crate) staged: Vec<(String, Vec<u8>)>,
    no_file_commands: bool,
    /// What the person was shown, in the finish message and in the plugin's panels, and the causes noted for SolidCraft.
    pub(crate) said: Vec<String>,
    pub(crate) shown: Vec<Lists>,
    /// In each list that has had a click, the id of the row SolidCraft keeps blue, whether or not there is such a row now.
    pub(crate) blue: BTreeMap<Pane, String>,
    /// The panels that are open, and which were chosen to be.
    open: BTreeSet<String>,
    panels: Shown,
    /// What the panel Messages was filled with, by itself.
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
    /// The notes of the design, by their ids, and the most it takes.
    pub(crate) notes: BTreeMap<i64, Value>,
    pub(crate) most_notes: Option<usize>,
    /// What the plugin keeps in its own settings of the user.
    pub(crate) kept: Option<Value>,
    pub(crate) seats: Option<Value>,
    pub(crate) known_view: Option<Value>,
    /// The design's own Front and Top, null for none, and whether the person's up axis is Y.
    pub(crate) front: Value,
    pub(crate) is_y_up: bool,
    /// The named views, and those at each checkpoint of the run.
    pub(crate) views: Vec<Value>,
    back: Vec<Vec<Value>>,
    /// How each occurrence stands turned: three columns.
    pub(crate) rotations: BTreeMap<i64, [[f64; 3]; 3]>,
    /// Flat faces that bodies have besides the six of their boxes: the body, the middle from the box's lower corner and where it looks. They are numbered from 6.
    pub(crate) faces: Vec<(String, [f64; 3], [f64; 3])>,
    /// The joints, by their ids, each as `joint.list` gives it.
    pub(crate) joints: BTreeMap<i64, Value>,
    /// The occurrences that are grounded.
    pub(crate) grounded: BTreeSet<i64>,
    /// The occurrences that stand turned a little about the way to the front.
    pub(crate) tilted: BTreeSet<i64>,
    /// What `joint.create` reports as a conflict.
    pub(crate) conflict: Option<Value>,
    /// Whether the run is a preview of a form.
    pub(crate) is_preview: bool,
    /// Whether SolidCraft can work out no box of one of the bodies.
    pub(crate) no_boxes: bool,
    /// The components that count in no bill of materials.
    pub(crate) no_bill: BTreeSet<i64>,
    /// A command that this SolidCraft answers in a way of its own, and how.
    odd: Option<(String, Result<Value, Error>)>,
}

/// About how wide `cell` is in SolidCraft, in points: its font at 13 points, the circles and the hexagons from the fonts it takes them from.
fn points(cell: &str) -> f64 {
    let names = [
        ("Cabinet", 44.9),
        ("Enclosure", 57.9),
        ("Door", 28.1),
        ("Mounting plate", 87.5),
        ("Rails", 28.4),
        ("Trunking", 51.3),
        ("All devices", 62.8),
        ("Not in export", 75.7),
        ("None assigned", 85.8),
    ];
    let (signs, name_width) = names.iter().find_map(|(n, w)| Some((cell.strip_suffix(n)?, *w))).unwrap_or((cell, 0.0));
    let sign = |c: char| match c {
        '○' => 13.0,
        '◐' | '●' | '▸' | '▾' => 7.8,
        '⬢' | '⬡' => 10.3,
        ' ' => 3.1,
        '\u{2002}' => 6.5,
        '\u{2005}' => 3.3,
        THIN => 1.5,
        // No letter of a group's code or a rail's name is wider.
        _ => 9.0,
    };
    name_width + signs.chars().map(sign).sum::<f64>()
}

/// The width of each of the three columns in a panel `panel` points wide: less the edges of the table and the gaps, they share it equally.
fn column_of(panel: f64) -> f64 {
    (panel - 26.0 - 40.0) / 3.0
}

/// No cell wraps, and what is too long for its column is cut off. In a panel 350 points wide every name fits, but **Mounting plate**, which is the name
/// the person knows it by: with its two signs it needs 416. A tag and a part's own name may be of any length.
fn fits_its_panel(lists: &Lists) {
    let rows = Pane::ALL.into_iter().flat_map(|p| lists.of(p));
    for r in rows.clone() {
        assert!(points(&r.cells()[2]) <= column_of(350.0), "its location is too long for its column: {r:?}");
    }
    for r in rows.filter(|r| !matches!(r, Row::Item { .. } | Row::Stray { .. })) {
        let panel = if matches!(r, Row::Part { name, .. } if name == "Mounting plate") { 416.0 } else { 350.0 };
        assert!(r.indent() == 0 && points(&r.cells()[0]) <= column_of(panel), "too long for its column: {r:?}");
    }
}

impl Stand {
    /// The two lists as they were filled last.
    pub(crate) fn lists(&self) -> &Lists {
        self.shown.last().unwrap()
    }

    /// A click on the row whose own id is `row` in the list `pane`, as SolidCraft tells it, and what is said.
    pub(crate) fn click(&mut self, pane: Pane, row: &str) -> Value {
        let lists = self.lists();
        let id = lists.of(pane).iter().find(|r| r.id() == row).map_or(row.to_string(), |r| lists.id(pane, r));
        self.blue.insert(pane, id.clone());
        let event = json!({"panel": pane.panel(), "event": "select", "path": "/rows", "row": id});
        serde_json::from_str::<Value>(&execute(self, "goto", &event.to_string()).unwrap()).unwrap()["said"].take()
    }

    /// The rows that are blue: each list and what the first cell says.
    pub(crate) fn blue_rows(&self) -> Vec<(Pane, String)> {
        let lists = self.lists();
        let row = |(pane, id): (&Pane, &String)| {
            let row = lists.of(*pane).iter().find(|r| lists.id(*pane, r) == *id)?;
            Some((*pane, row.cells()[0].clone()))
        };
        self.blue.iter().filter_map(row).collect()
    }

    /// How many devices are assigned, as their heading has it.
    pub(crate) fn count(&self) -> String {
        assert!(matches!(self.rows()[0], Row::Total { .. }), "{:?}", self.rows());
        self.rows()[0].cells()[1].clone()
    }

    /// The rows of the devices, from their heading on, or of the panels waiting.
    pub(crate) fn rows(&self) -> &[Row] {
        let all = &self.lists().devices;
        &all[all.iter().position(|r| matches!(r, Row::Total { .. })).unwrap_or(0)..]
    }

    /// The rows of the cabinet under its heading.
    pub(crate) fn cabinet(&self) -> &[Row] {
        let all = &self.lists().devices;
        all[..all.len() - self.rows().len()].get(1..).unwrap_or_default()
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

    /// Turn everything there is by `by`, three columns made of axes, as a person moving the whole cabinet does.
    pub(crate) fn turn(&mut self, by: [[f64; 3]; 3]) {
        for (lo, hi) in self.bodies.values_mut() {
            let (a, b) = (turned(&by, *lo), turned(&by, *hi));
            (*lo, *hi) = ([0, 1, 2].map(|k| a[k].min(b[k])), [0, 1, 2].map(|k| a[k].max(b[k])));
        }
        for (_, at, looks) in &mut self.faces {
            (*at, *looks) = (turned(&by, *at), turned(&by, *looks));
        }
        for (_, by_placement) in self.components.iter_mut().flat_map(|c| &mut c.placements) {
            *by_placement = turned(&by, *by_placement);
        }
        // What lies in another component goes with that.
        let outermost: Vec<i64> = self.components.iter().filter(|c| c.parent == 0).flat_map(|c| c.placements.iter().map(|(id, _)| *id)).collect();
        for id in outermost {
            let now = self.rotations.get(&id).copied().unwrap_or([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
            self.rotations.insert(id, now.map(|column| turned(&by, column)));
        }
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
        if let Some((_, reply)) = self.odd.as_ref().filter(|(odd, _)| odd == command) {
            return reply.clone();
        }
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
                        .map(|(n, (id, _))| json!({"id": id, "component": c.id, "parent": c.parent, "name": format!("{}:{}", c.name, n + 1), "grounded": self.grounded.contains(id), "transform": self.tilted.contains(id).then_some([[0.8, 0.0, 0.6], [0.0, 1.0, 0.0], [-0.6, 0.0, 0.8]]).or(self.rotations.get(id).copied())}))
                        .collect();
                    let is_counted = args["compact"] == true && args["bodies"] != true;
                    let bodies = if is_counted { json!(c.bodies.len()) } else { json!(c.bodies) };
                    json!({"id": c.id, "name": c.name, "parent": c.parent, "bodies": bodies, "link": c.link, "occurrences": occurrences})
                }));
                json!({"components": list, "active": self.active})
            }
            // The types a bill of materials has no row for are not in it.
            "assembly.bom" => {
                let above = args["component"].as_i64().unwrap();
                let listed = self.components.iter().filter(|c| c.parent == above && !c.placements.is_empty() && !self.no_bill.contains(&c.id));
                let rows = listed.map(|c| json!({"components": [c.id], "properties": c.properties, "part_number": c.manufacturer_part_no}));
                json!({"rows": rows.collect::<Vec<_>>()})
            }
            "inspect.measure" if args["within"].is_object() && (self.no_boxes || args["within"]["max"][0].as_f64().unwrap() >= 1e9) => {
                return Err(Error::Command { command: command.into(), reason: "could not bound `odd`, or no such point".into() });
            }
            "inspect.measure" if args["names_only"] == true => {
                json!({"bodies": self.world().iter().map(|(n, ..)| json!({"name": n})).collect::<Vec<_>>()})
            }
            "inspect.measure" => {
                let is_asked = |n: &str| args["bodies"].as_array().is_none_or(|of| of.iter().any(|b| b == n));
                let bodies: Vec<Value> = (self.world().iter().filter(|(n, ..)| is_asked(n)))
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
            "model.faces" => {
                let name = args["body"].as_str().unwrap();
                let (lo, hi) = self.bodies[name];
                let mut faces = Vec::new();
                for k in 0..3 {
                    for (at, way) in [(lo[k], -1.0), (hi[k], 1.0)] {
                        let (mut middle, mut looks) = ([0, 1, 2].map(|k| (lo[k] + hi[k]) / 2.0), [0.0; 3]);
                        (middle[k], looks[k]) = (at, way);
                        faces.push((middle, looks));
                    }
                }
                faces.extend(self.faces.iter().filter(|(b, ..)| b == name).map(|(_, at, looks)| ([0, 1, 2].map(|k| lo[k] + at[k]), *looks)));
                // The area of a box's side; a further face is small.
                let side = |looks: &[f64; 3]| (0..3).filter(|k| looks[*k] == 0.0).map(|k| hi[k] - lo[k]).product::<f64>();
                let area = |i: usize, looks: &[f64; 3]| if i < 6 { side(looks) } else { 1.0 };
                let faces = faces.iter().enumerate();
                let faces = faces.map(|(i, (middle, looks))| json!({"index": i, "centroid": middle, "plane_normal": looks, "area": area(i, looks)}));
                json!({"body": name, "faces": faces.collect::<Vec<_>>()})
            }
            "model.edges" => {
                let (lo, hi) = self.bodies[args["body"].as_str().unwrap()];
                json!({"edges": [{"start": lo, "end": [hi[0], lo[1], lo[2]]}, {"start": [lo[0], hi[1], hi[2]], "end": hi}]})
            }
            "joint.list" => {
                let Some(of) = args["occurrences"].as_array() else {
                    let listed: Vec<&Value> = self.joints.values().filter(|j| args["kinds"].as_array().unwrap().contains(&j["type"])).collect();
                    return Ok(json!({"joints": listed}));
                };
                let listed: Vec<&Value> = self.joints.values().filter(|j| of.contains(&j["a"]) || of.contains(&j["b"])).collect();
                let dof = |o: &Value| json!({"occurrence": o, "dof": if self.grounded.contains(&o.as_i64().unwrap()) { 0 } else { 6 }});
                json!({"joints": listed, "dof": of.iter().map(dof).collect::<Vec<_>>(), "conflicts": [], "errors": []})
            }
            "joint.delete" => {
                assert!(self.joints.remove(&args["joint"].as_i64().unwrap()).is_some());
                json!({"conflicts": [], "errors": []})
            }
            "occurrence.ground" => {
                self.grounded.insert(args["occurrence"].as_i64().unwrap());
                json!({"conflicts": [], "errors": []})
            }
            "occurrence.move" => {
                assert_eq!((&args["space"], &args["capture"]), (&json!("world"), &json!(false)), "a captured move changes the design");
                let last = args["path"].as_array().unwrap().last().unwrap();
                assert_eq!(*last, args["occurrence"]);
                let name = self.components.iter().find(|c| c.placements.iter().any(|(o, _)| last == o)).unwrap().name.clone();
                self.shift(&name, [0, 1, 2].map(|k| args["translate"][k].as_f64().unwrap()));
                json!({"pending": true})
            }
            "joint.create" => {
                if let Some(why) = &self.conflict {
                    return Ok(json!({"conflicts": [why], "errors": [], "joint": 1}));
                }
                let three = |v: &Value| [0, 1, 2].map(|k| v[k].as_f64().unwrap());
                let (a, b, z, x) = (three(&args["a"]["point"]), three(&args["b"]["point"]), three(&args["a"]["z"]), three(&args["a"]["x"]));
                assert_eq!((&args["a"]["z"], &args["a"]["x"], &args["flip"]), (&args["b"]["z"], &args["b"]["x"], &json!(true)));
                let y = [z[1] * x[2] - z[2] * x[1], z[2] * x[0] - z[0] * x[2], z[0] * x[1] - z[1] * x[0]];
                let [value, up, out] = [&args["values"][0], &args["offset_x"], &args["offset_y"]].map(|v| v.as_f64().unwrap());
                let by = [0, 1, 2].map(|k| a[k] + z[k] * value + x[k] * up + y[k] * out - b[k]);
                let occurrence = args["b"]["occurrence"].as_i64().unwrap();
                let name = self.components.iter().find(|c| c.placements.iter().any(|(o, _)| *o == occurrence)).unwrap().name.clone();
                self.shift(&name, by);
                let id = self.fresh();
                let joint = json!({"id": id, "name": args["name"], "type": args["type"], "a": args["a"]["occurrence"], "b": occurrence, "suppressed": false, "limits": args["limits"], "offset_xy": [up, out]});
                self.joints.insert(id, joint);
                json!({"conflicts": [], "errors": [], "joint": id, "name": args["name"]})
            }
            "edit.checkpoint" => {
                self.back.push(self.views.clone());
                json!({"checkpoint": self.back.len()})
            }
            "edit.restore_checkpoint" => {
                let to = args["checkpoint"].as_u64().unwrap() as usize - 1;
                // Of the design only what the plugin changes between the two, and nothing is selected after it.
                self.views = self.back.drain(to..).next().unwrap();
                self.selection.clear();
                json!({})
            }
            "view.save" => {
                let mut view = args["camera"].clone();
                assert!(view.get("frame").is_none(), "SolidCraft would take the camera's own");
                view["name"] = args["name"].clone();
                if !self.front.is_null() {
                    view["frame"] = self.front.clone();
                }
                self.views.push(view);
                json!({"view": args["name"]})
            }
            "view.list" if self.views_refused => return Err(Error::Command { command: command.into(), reason: "busy".into() }),
            "view.list" => json!({"views": self.views}),
            "view.apply" => json!({"camera": {"up": if self.is_y_up { "y" } else { "z" }, "frame": self.front}}),
            "plugin.preview" => json!({"preview": self.is_preview}),
            "selection.get" if args["detail"] == false => {
                let mut items = self.selection.clone();
                items.iter_mut().for_each(|i| i["type"] = i["kind"].clone());
                json!({"count": items.len(), "items": items})
            }
            "selection.get" => json!({"count": self.selection.len(), "items": self.selection}),
            "select.set" => {
                let last = |i: &Value| i["path"].as_array().and_then(|p| p.last().cloned()).unwrap();
                let of = |occ: Value| self.components.iter().find(|c| c.placements.iter().any(|(id, _)| occ == *id)).unwrap();
                let items = args["items"].as_array().unwrap();
                let holder = |body: &Value| self.components.iter().find(|c| c.bodies.iter().any(|b| body == b)).unwrap();
                let selected = |i: &Value| match i["type"].as_str() {
                    // As `selection.get` gave it.
                    Some(kind) if i["component"].is_object() => {
                        let mut item = i.clone();
                        item.as_object_mut().unwrap().remove("type");
                        item["kind"] = json!(kind);
                        item
                    }
                    Some("body") => json!({"kind": "body", "name": i["name"], "component": {"id": holder(&i["name"]).id}}),
                    _ => json!({"kind": "occurrence", "path": i["path"], "component": {"id": of(last(i)).id}}),
                };
                self.selection = items.iter().map(selected).collect();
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
            "document.inspect" => {
                let is_hidden = |path: &[i64]| (1..=path.len()).any(|n| self.hidden.contains(&json!(path[..n])));
                let bodies: Vec<Value> = self.world().iter().map(|(name, _, path, _)| json!({"name": name, "visible": !is_hidden(path)})).collect();
                json!({"bodies": bodies})
            }
            "note.list" => {
                let of = |(id, n): (&i64, &Value)| json!({"id": id, "text": n["text"], "anchor": n["anchor"], "hidden": n["hidden"], "component": 0});
                json!({"notes": self.notes.iter().map(of).collect::<Vec<_>>()})
            }
            "note.add" => {
                if self.most_notes.is_some_and(|most| self.notes.len() >= most) {
                    return Err(Error::Command { command: command.into(), reason: "a design has no more notes".into() });
                }
                let id = self.fresh();
                self.notes.insert(id, json!({"text": args["text"], "anchor": args["anchor"], "hidden": args["hidden"] == true}));
                json!({"note": id})
            }
            "note.update" => {
                let note = self.notes.get_mut(&args["note"].as_i64().unwrap()).unwrap();
                for (key, value) in args.as_object().unwrap().iter().filter(|(k, _)| *k != "note") {
                    note[key] = value.clone();
                }
                json!({"note": args["note"]})
            }
            "note.delete" => {
                assert!(self.notes.remove(&args["note"].as_i64().unwrap()).is_some(), "SolidCraft refuses a note that is not there");
                json!({"deleted": args["note"]})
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
    fn show(&mut self, lists: &Lists) {
        fits_its_panel(lists);
        self.shown.push(lists.clone());
    }
    fn show_panel(&mut self, panel: &str, is_shown: bool) -> Result<(), Error> {
        if is_shown {
            self.open.insert(panel.into());
        } else {
            self.open.remove(panel);
        }
        Ok(())
    }
    fn fill_messages(&mut self, message: &str) {
        self.messages.push(message.into());
    }
    fn keep_panels_shown(&mut self, shown: Shown) -> Result<(), Error> {
        self.panels = shown;
        Ok(())
    }
    fn panels_shown(&mut self) -> Result<Shown, Error> {
        Ok(self.panels)
    }
    fn remember(&mut self, value: &Value) -> Result<(), Error> {
        self.kept = Some(value.clone());
        Ok(())
    }
    fn remembered(&mut self) -> Result<Option<Value>, Error> {
        Ok(self.kept.clone())
    }
    fn keep_known_view(&mut self, value: &Value) -> Result<(), Error> {
        self.known_view = Some(value.clone());
        Ok(())
    }
    fn known_view(&mut self) -> Result<Option<Value>, Error> {
        Ok(self.known_view.clone())
    }
    fn keep_seats(&mut self, seats: &Value) -> Result<(), Error> {
        self.seats = Some(seats.clone());
        Ok(())
    }
    fn seats(&mut self) -> Result<Option<Value>, Error> {
        Ok(self.seats.clone())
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

/// The commands that write, of those asked for since `from`. What reads the design's Front and Top is taken back at once (`front`).
fn writes(h: &Stand, from: usize) -> Vec<&str> {
    let reads = ["storage.get", "component.list", "component.metadata", "file.locks", "inspect.measure", "document.inspect", "note.list"];
    let front = ["selection.get", "edit.checkpoint", "view.save", "view.list", "edit.restore_checkpoint"];
    h.calls[from..].iter().map(|(c, _)| c.as_str()).filter(|c| !reads.contains(c) && !front.contains(c)).collect()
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
    let (stored, before, notes) = (h.stored.clone(), in_3d(&h), h.notes.clone());
    for (entry, params) in
        [("import-text", json!({"exchange": example_text()})), ("import-refresh", json!({})), ("auto-assign", json!({})), ("export", json!({}))]
    {
        let r = run(&mut h, entry, params);
        assert!(matches!(&r, Err(Error::Unsupported(s)) if s.contains("earlier version") && s.contains("new design")), "{entry}: {r:?}");
    }
    assert!(run(&mut h, "refresh", json!({})).unwrap()["said"].as_str().unwrap().contains("earlier version"));
    assert_eq!((&h.stored, in_3d(&h), &h.notes), (&stored, before, &notes));
}

/// The exchange file has another version now, and which part is which device is on the parts.
#[test]
fn a_design_with_an_export_of_an_earlier_version_goes_on_once_it_is_imported_again() {
    let mut h = assigned(&example_text());
    let (stored, parts) = (h.stored.clone(), in_3d(&h));
    h.stored.as_mut().unwrap()["panel"]["version"] = json!(4);
    let earlier = h.stored.clone();
    for entry in ["auto-assign", "auto-locate", "export", "show-inside-outside"] {
        let r = run(&mut h, entry, json!({}));
        assert!(matches!(&r, Err(Error::Unsupported(s)) if s.contains("press Export for 3D in ECADCraft and then Import/Refresh")), "{entry}: {r:?}");
    }
    assert!(run(&mut h, "refresh", json!({})).unwrap()["said"].as_str().unwrap().contains("Import/Refresh"));
    assert_eq!((&h.stored, in_3d(&h)), (&earlier, parts.clone()), "nothing was changed yet");
    let r = run(&mut h, "import-refresh", json!({})).unwrap();
    assert_eq!((r["changed"].clone(), in_3d(&h)), (json!(true), parts), "{r}");
    assert_eq!(h.stored.as_ref().unwrap()["panel"], stored.unwrap()["panel"]);
    assert!(run(&mut h, "auto-assign", json!({})).is_ok());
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

/// What a run returns as its message is what the notice says, whole, and what Messages has when it is opened.
#[test]
fn each_run_shows_the_person_its_message() {
    let mut h = Stand::default();
    let imported = h.import(&example_text())["message"].clone();
    let again = h.import(&example_text())["message"].clone();
    assert_eq!((h.said.len(), h.shown.len()), (2, 2));
    assert_eq!(h.said.iter().map(|s| json!(s)).collect::<Vec<_>>(), [imported, again]);
    run(&mut h, "show-or-hide", json!({"messages": true})).unwrap();
    assert_eq!((h.messages.last(), h.said.len()), (h.said.last(), 2));
}

/// The plugin is not told how wide a panel is, and of the texts it can change SolidCraft breaks only a list's into lines.
#[test]
fn the_message_is_in_a_widget_that_breaks_it_into_lines() {
    let messages = serde_json::to_value(UI.panels.iter().find(|p| p.id == "messages").unwrap()).unwrap();
    let nodes = messages["layout"]["nodes"].as_array().unwrap();
    assert!(nodes.iter().all(|n| n["widget"]["table"].is_null()), "a table cuts a long message off");
    let lists: Vec<&Value> = nodes.iter().map(|n| &n["widget"]["item-list"]).filter(|l| !l.is_null()).collect();
    assert_eq!(lists, [&json!({"bind": "/rows", "on_select": null})], "a click on it does nothing");
}

/// The entries with a button in a tab of SolidCraft's, in the manifest's order, each with what is written on it.
fn buttons(manifest: &Value, tab: &str) -> Vec<(Value, String)> {
    let slots = |e: &Value| e["slots"].as_array().cloned().unwrap_or_default();
    let entries = manifest["runtime"]["entries"].as_array().unwrap().clone();
    let of = |e: Value| {
        slots(&e)
            .into_iter()
            .filter(|s| s["kind"] == "ribbon" && s["name"] == tab)
            .map(move |s| (e.clone(), s["label"].as_str().unwrap().to_string()))
    };
    entries.into_iter().flat_map(of).collect()
}

/// SolidCraft runs a button on the click only when its entry has no properties at all and says so; with one it opens a form.
#[test]
fn every_button_but_those_with_a_form_runs_on_the_click() {
    let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    let all = ["Assemble", "View", "Insert"].into_iter().flat_map(|tab| buttons(&manifest, tab));
    for (e, label) in all.filter(|(_, l)| !["Put on rail", "Location"].contains(&l.as_str())) {
        let schema = &e["input_schema"];
        assert_eq!((&schema["properties"], &schema["x-solidcraft-dialog"]), (&json!({}), &json!(false)), "{label}");
        assert!(schema["required"].is_null() && e["dialog_hook"].is_null(), "{label}");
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
    // long job over a million whatever that ceiling is. It previews no long job, so the one form with a preview is none.
    assert!(manifest["runtime"]["limits"]["host_calls"].as_u64().unwrap() <= 256);
    let short = manifest["runtime"]["entries"].as_array().unwrap().iter().filter(|e| e["job"] != true && e["effect"] != "read");
    assert_eq!(short.map(|e| &e["name"]).collect::<Vec<_>>(), ["put-on-rail"]);
    let allowed: Vec<&str> = manifest["runtime"]["commands"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    let mut h = assigned(&with_devices(vec![plate_device(1, [100.0, 300.0], Some([40.0, 80.0, 60.0]), 0, false)]));
    run(&mut h, "show-or-hide", json!({"tags": true})).unwrap();
    h.shift("-K1", [1.0, 0.0, 0.0]);
    run(&mut h, "refresh", json!({})).unwrap();
    run(&mut h, "goto", json!({"device": "-K1"})).unwrap();
    run(&mut h, "goto", json!({"device": "door"})).unwrap();
    for entry in ["unassign", "make-box", "detail-outline", "refresh"] {
        press(&mut h, entry, "-K1").unwrap();
    }
    let rail = run(&mut h, "refresh", json!({})).unwrap()["rails"][0]["bodies"][0].clone();
    // Twice, so that the first joint is replaced.
    for _ in 0..2 {
        let seat = json!([{"type": "face", "body": h.components[h.at("-K1")].bodies[0], "index": 3}]);
        run(&mut h, "put-on-rail", json!({"seat": seat, "rail": [{"type": "body", "name": rail}]})).unwrap();
    }
    let at = h.at("-K1");
    h.selection = vec![json!({"kind": "body", "component": {"id": h.components[at].id}})];
    press(&mut h, "assign", "-K1").unwrap();
    run(&mut Stand::default(), "import", json!({})).unwrap_err();
    // What `export` asks for, with a view drawn again, a part cut at the door and one that is turned.
    let sent = crate::export::commands_of_a_full_run();
    for c in h.calls.iter().map(|(c, _)| c).chain(&sent) {
        assert!(allowed.contains(&c.as_str()), "{c} is listed in the manifest");
    }
    // And no more than those is asked of the person, but for what an open door and a view with no lines take.
    let used: Vec<&str> = h.calls.iter().map(|(c, _)| c.as_str()).chain(sent.iter().map(String::as_str)).collect();
    let unused: Vec<&&str> = allowed.iter().filter(|a| !used.contains(a)).collect();
    assert_eq!(unused, [&"occurrence.move", &"storage.delete_blob", &"file.locks"]);
}

/// The plugin's buttons are a group in each of these tabs of SolidCraft's own, and in no other. Unless told not to, SolidCraft puts each in its Model tab
/// too, and docks each panel as soon as the plugin loads.
#[test]
fn the_buttons_are_in_these_tabs_alone_and_the_lists_closed_until_asked_for() {
    let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    let labels = |tab: &str| buttons(&manifest, tab).into_iter().map(|(_, l)| l).collect::<Vec<_>>();
    let assemble = ["Import/Refresh", "Export", "Assign/Unassign", "Location", "Detail/Outline", "Put on rail", "Auto assign", "Auto locate"];
    let (view, insert) = (["Show inside/outside", "Devices", "Rails", "Messages", "Tags"], ["Make box"]);
    assert_eq!(
        (labels("Assemble"), labels("View"), labels("Insert")),
        (assemble.map(String::from).to_vec(), view.map(String::from).to_vec(), insert.map(String::from).to_vec())
    );
    let entries = manifest["runtime"]["entries"].as_array().unwrap();
    assert_eq!(entries.iter().filter(|e| e["slots"].is_array()).count(), assemble.len() + view.len() + insert.len());
    // SolidCraft refuses a slot on an entry kept for agents.
    assert!(entries.iter().all(|e| if e["slots"].is_array() { e["host_ui"].is_null() } else { true }));
    assert!(entries.iter().all(|e| e["host_ui"] == false || e["model_group"] == false));
    let ui = &manifest["runtime"]["ui"];
    assert_eq!(ui["workspaces"], json!([]));
    let open: Vec<&Value> = ui["panels"].as_array().unwrap().iter().filter(|p| p["initially_visible"] != false).map(|p| &p["id"]).collect();
    assert_eq!(open, ["messages"]);
}

/// SolidCraft shows its plug, and says so nowhere in its window, for an entry with no icon, one that is not in the package or one it refuses.
#[test]
fn every_entry_a_person_sees_has_an_icon_in_the_package_and_each_button_its_own() {
    let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    let package = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../package");
    let mut named = std::collections::BTreeSet::new();
    for e in manifest["runtime"]["entries"].as_array().unwrap().iter().filter(|e| e["host_ui"] != false) {
        let icon = e["input_schema"]["x-solidcraft-icon"].as_str().unwrap_or_else(|| panic!("{} names no icon", e["name"]));
        let svg = std::fs::read_to_string(package.join(icon)).unwrap_or_else(|error| panic!("{icon}, of {}: {error}", e["name"]));
        assert!(svg.contains(r#"viewBox="0 0 64 64""#), "{icon} is on SolidCraft's grid");
        named.insert(icon.to_string());
    }
    let buttons: Vec<_> = ["Assemble", "View", "Insert"].iter().flat_map(|tab| buttons(&manifest, tab)).collect();
    let on_buttons: std::collections::BTreeSet<&str> = buttons.iter().filter_map(|(e, _)| e["input_schema"]["x-solidcraft-icon"].as_str()).collect();
    assert_eq!(on_buttons.len(), buttons.len(), "each button has an icon of its own");
    // And no file is shipped that nothing shows.
    let files = std::fs::read_dir(package.join("icons")).unwrap().map(|f| format!("icons/{}", f.unwrap().file_name().to_string_lossy()));
    assert_eq!(files.collect::<std::collections::BTreeSet<_>>(), named);
}

/// The install screen lists each button by its title, which SolidCraft takes up to 80 characters of, on one line. It starts with the word on the button.
#[test]
fn every_button_has_a_title_that_starts_with_its_label() {
    let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    for (e, label) in ["Assemble", "View", "Insert"].into_iter().flat_map(|tab| buttons(&manifest, tab)) {
        let title = e["title"].as_str().unwrap_or_else(|| panic!("{label} has no title"));
        assert!(title.starts_with(&format!("{label}: ")) && title.chars().count() <= 80 && !title.contains('\n'), "{title}");
    }
}

#[test]
fn each_button_turns_its_panel_on_and_off_and_leaves_the_others() {
    let mut h = Stand::default();
    h.import(&example_text());
    let said = h.said.len();
    for panel in ["devices", "rails"] {
        let shown = h.shown.len();
        let on = run(&mut h, panel, json!({})).unwrap();
        assert!(on[panel] == true && h.open.contains(panel) && h.open.contains("messages"), "{on} {:?}", h.open);
        assert_eq!((h.shown.len(), h.count().as_str()), (shown + 1, "0 of 3"), "the lists are filled");
        assert_eq!(run(&mut h, panel, json!({})).unwrap()[panel], false);
        assert!(h.open.iter().eq(["messages"]) && h.shown.len() == shown + 1, "{:?}", h.open);
    }
    assert_eq!(run(&mut h, "messages", json!({})).unwrap()["messages"], false);
    assert!(h.open.is_empty());
    run(&mut h, "messages", json!({})).unwrap();
    assert!(h.open.iter().eq(["messages"]) && h.messages.last() == h.said.last() && h.said.len() == said);
}

/// Nothing else in the panels says what a run did, so the first that says something opens Messages. Once closed it stays closed.
#[test]
fn messages_is_open_from_the_first_message_on_and_the_lists_are_not() {
    let mut h = Stand::default();
    h.import(&example_text());
    assert!(h.open.iter().eq(["messages"]), "{:?}", h.open);
    run(&mut h, "messages", json!({})).unwrap();
    h.import(&example_text());
    assert!(h.open.is_empty(), "{:?}", h.open);
}

/// With no devices to show, what to do is said, as an empty list does not tell.
#[test]
fn devices_in_a_design_with_nothing_imported_says_what_to_do() {
    let mut h = Stand::default();
    run(&mut h, "devices", json!({})).unwrap();
    assert!(h.open.contains("devices") && h.said.last().unwrap().contains("press Export for 3D"), "{:?}", h.said);
}

/// SolidCraft tells the plugin nothing when a panel is closed with its ×, so a button goes by what was chosen last.
#[test]
fn a_panel_closed_by_hand_is_back_after_two_presses_at_the_most() {
    let mut h = Stand::default();
    h.import(&example_text());
    for panel in ["devices", "rails", "messages"] {
        run(&mut h, "show-or-hide", json!({panel: true})).unwrap();
        assert!(h.open.remove(panel));
        for _ in 0..2 {
            run(&mut h, panel, json!({})).unwrap();
        }
        assert!(h.open.contains(panel), "{panel}: {:?}", h.open);
    }
}

#[test]
fn an_agent_sets_each_whatever_it_was_and_one_left_out_stays() {
    let mut h = Stand::default();
    h.import(&example_text());
    for _ in 0..2 {
        let r = run(&mut h, "show-or-hide", json!({"devices": true, "rails": true, "messages": true})).unwrap();
        assert!(["devices", "rails", "messages", "tags"].iter().all(|k| r[k] == true) && h.open.len() == 3, "{r}");
    }
    let r = run(&mut h, "show-or-hide", json!({"messages": false})).unwrap();
    assert!(r["devices"] == true && r["rails"] == true && r["messages"] == false && h.open.iter().eq(["devices", "rails"]));
    run(&mut h, "show-or-hide", json!({"devices": false, "rails": false})).unwrap();
    assert!(h.open.is_empty());
}

/// SolidCraft compares what the plugin declares with the manifest, and each row must name an entry there is.
#[test]
fn the_plugin_declares_the_manifests_panels() {
    let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    assert_eq!(manifest["version"], env!("CARGO_PKG_VERSION"));
    let ui = &manifest["runtime"]["ui"];
    assert_eq!(serde_json::to_value(&UI).unwrap(), *ui);
    assert!(manifest["runtime"]["entries"].as_array().unwrap().iter().any(|e| e["name"] == "goto"));
    let panels = ui["panels"].as_array().unwrap();
    assert_eq!(panels.iter().map(|p| p["title"].as_str().unwrap()).collect::<Vec<_>>(), ["Devices", "Rails", "Messages"]);
    for (pane, panel) in Pane::ALL.into_iter().zip(panels) {
        assert_eq!(panel["id"], pane.panel());
        // SolidCraft cuts off a table with another under it when the panel gets lower, so each list has its panel to itself.
        let [node] = &panel["layout"]["nodes"].as_array().unwrap()[..] else { panic!("{pane:?} has one table and nothing else") };
        let table = &node["widget"]["table"];
        assert_eq!((&table["on_select"], &table["on_edit"]), (&json!("goto"), &json!("goto")));
        let labels = |of: &[ecad_solidcraft_plugin::panels::Column]| of.iter().map(|c| c.label).collect::<Vec<_>>();
        let of_table: Vec<&str> = table["columns"].as_array().unwrap().iter().map(|c| c["label"].as_str().unwrap()).collect();
        assert_eq!(of_table, labels(columns(pane)));
        let wanted: &[&str] = match pane {
            Pane::Devices => &["Device", "Part", "Location"],
            Pane::Rails => &["Rail", "Size", "Location"],
        };
        assert_eq!(of_table, wanted);
    }
    let opens = |id: &str| panels.iter().find(|p| p["id"] == id).map(|p| (p["initially_visible"].clone(), p["zones"][0].clone())).unwrap();
    assert_eq!(opens("devices"), (json!(false), json!("right")), "where it was");
    assert_eq!(opens("rails"), (json!(false), json!("left")));
    assert_eq!(opens("messages"), (json!(true), json!("bottom")));
}

/// In points: SolidCraft's title bar, the edges of a table, its headings and one row of it.
const TITLE: f64 = 32.0;
const EDGES: f64 = 26.0;
const HEADINGS: f64 = 34.0;
const ROW: f64 = 36.0;

/// SolidCraft opens a panel at the height the manifest names, whatever is in it.
#[test]
fn the_rails_open_with_room_for_three_and_the_devices_as_high_as_can_be() {
    let opens = |pane: Pane| f64::from(UI.panels.iter().find(|p| p.id == pane.panel()).unwrap().default_height);
    let spare = opens(Pane::Rails) - (TITLE + EDGES + HEADINGS + ROW * 3.0);
    assert!((0.0..ROW / 2.0).contains(&spare), "{spare}");
    assert!(opens(Pane::Devices) > 1000.0);
}

/// SolidCraft keeps Run off for a form with a field it cannot draw, and heads the dialog with the schema's own title.
#[test]
fn every_form_has_a_title_and_only_fields_solidcraft_can_draw() {
    let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    let entries = manifest["runtime"]["entries"].as_array().unwrap();
    // SolidCraft installs no plugin with a longer one.
    assert!(entries.iter().all(|e| e["description"].as_str().unwrap().chars().count() <= 240));
    let runs = |e: &Value| e["input_schema"]["x-solidcraft-dialog"] == false;
    let forms: Vec<&Value> = entries.iter().filter(|e| e["host_ui"] != false && !runs(e)).collect();
    assert!(forms.iter().any(|e| e["name"] == "location") && forms.iter().any(|e| e["name"] == "export-with"));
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
    (kept["row"], kept["done"]) = (json!(row), json!([]));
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

/// The ribbon's button asks nothing: one panel waiting is that one, of several the one clicked, after listing them, and in a design that holds one its own.
#[test]
fn the_import_and_refresh_button_takes_the_one_waiting_or_the_one_clicked_or_the_designs_own() {
    let (one, two) = (of_project(ONE.1, Some("Pump")), of_project(TWO.1, None));
    let both = [(ONE.0, &*one), (TWO.0, &*two)];
    let mut h = Stand::with_files(&[both[0], ("index.json", &index_of(&both[..1]))]);
    assert_eq!(run(&mut h, "import-refresh", json!({})).unwrap()["file"], ONE.0);

    let mut h = Stand::with_files(&[both[0], both[1], ("index.json", &index_of(&both))]);
    let r = run(&mut h, "import-refresh", json!({})).unwrap();
    assert!(r["said"].as_str().unwrap().contains("2 panels are waiting. Click one"), "{r}");
    assert_eq!((h.rows().len(), h.stored.is_none()), (2, true), "they are listed, and none is taken");
    let row = h.rows()[1].id();
    let clicked = run(&mut h, "goto", json!({"event": "select", "row": row})).unwrap();
    assert!(clicked["said"].as_str().unwrap().contains("Press Import/Refresh"));
    assert_eq!(run(&mut h, "import-refresh", json!({})).unwrap()["file"], TWO.0);
    // The list is of devices now, and the other panel being newer changes nothing.
    assert_eq!(run(&mut h, "import-refresh", json!({})).unwrap()["file"], TWO.0);
}

/// A stand whose design holds the panel of [`ONE`], imported from its file and with every part assigned.
fn holding_one() -> Stand {
    let text = of_project(ONE.1, Some("Pump"));
    let mut h = Stand::with_files(&[(ONE.0, &text), ("index.json", &index_of(&[(ONE.0, &text)]))]);
    build(&mut h, &text);
    run(&mut h, "import-refresh", json!({})).unwrap();
    run(&mut h, "auto-assign", json!({})).unwrap();
    h
}

/// The one button brings in what is newer and always reads the list again; with nothing newer it writes nothing but the tags in 3D of what was deleted.
#[test]
fn import_and_refresh_takes_a_newer_export_and_reads_the_list_again_either_way() {
    let mut h = holding_one();
    let gone = h.components.iter().find(|c| c.properties["ecad.role"] == "device").unwrap().name.clone();
    let before = h.count();
    h.delete_component(&gone);
    let from = h.calls.len();
    let r = run(&mut h, "import-refresh", json!({})).unwrap();
    assert_eq!((&r["changed"], writes(&h, from)), (&json!(false), vec!["note.delete", "storage.set"]));
    let from = h.calls.len();
    run(&mut h, "import-refresh", json!({})).unwrap();
    assert_eq!(writes(&h, from), Vec::<&str>::new(), "no undo step");
    assert!(r["message"].as_str().unwrap().contains("up to date"), "{r}");
    assert!(
        h.count() != before && h.said.last().unwrap().contains("ECADCraft has nothing new"),
        "the part deleted is missed: {} {:?}",
        h.count(),
        h.said
    );

    let mut newer: Value = serde_json::from_str(&of_project(ONE.1, Some("Pump"))).unwrap();
    newer["devices"].as_array_mut().unwrap().pop();
    h.from_ecad.insert(ONE.0.into(), sealed(newer));
    let (from, before) = (h.calls.len(), in_3d(&h));
    let r = run(&mut h, "import-refresh", json!({})).unwrap();
    assert_eq!((&r["changed"], writes(&h, from), in_3d(&h)), (&json!(true), vec!["storage.set", "note.delete", "storage.set"], before));
}

#[test]
fn import_and_refresh_with_the_export_gone_or_unreadable_still_reads_the_list_and_says_so() {
    let spoil: [fn(&mut Stand); 4] = [
        |h| drop(h.from_ecad.remove(ONE.0)),
        |h| drop(h.from_ecad.insert(ONE.0.into(), "{ no export".into())),
        |h| h.files_refused = true,
        // SolidCraft ends a run that asks for the folder's path without the `file` commands.
        |h| (h.no_file_commands, _) = (true, h.from_ecad.remove(ONE.0)),
    ];
    for (n, spoil) in spoil.into_iter().enumerate() {
        let mut h = holding_one();
        spoil(&mut h);
        h.components.retain(|c| c.properties["ecad.role"] != "device");
        let panel = |h: &Stand| h.stored.as_ref().unwrap()["panel"].clone();
        let stored = panel(&h);
        let from = h.calls.len();
        let r = run(&mut h, "import-refresh", json!({})).unwrap();
        let words = r["message"].as_str().unwrap();
        assert!(words.contains("The list was read again") && words.contains("was not found") && words.contains(ONE.0), "{n}: {words}");
        assert_eq!(panel(&h), stored, "{n}");
        assert!(h.said.last().unwrap().contains("was not found"), "{n}: {:?}", h.said);
        assert!(h.notes.is_empty(), "{n}: the tags go with the parts");
        assert!(!h.calls[from..].iter().any(|(c, _)| c == "file.locks"), "{n}");
        assert!(h.rows()[2..].iter().all(|r| matches!(r, Row::Group { done: 0, .. })), "{n}: {:?}", h.rows());
    }
}

/// A panel an agent gave as text has no file to look for.
#[test]
fn import_and_refresh_of_a_panel_given_as_text_reads_the_list_again() {
    let mut h = Stand::default();
    run(&mut h, "import-text", json!({"exchange": example_text()})).unwrap();
    let from = h.calls.len();
    let r = run(&mut h, "import-refresh", json!({})).unwrap();
    assert!(r["message"].as_str().unwrap().contains("The list was read again"), "{r}");
    assert_eq!((h.count().as_str(), writes(&h, from)), ("0 of 3", vec![]));
}

/// The entries behind a joined button are an agent's, each for one thing.
#[test]
fn what_a_joined_button_does_an_agent_has_apart() {
    let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    let entries = manifest["runtime"]["entries"].as_array().unwrap();
    for name in ["refresh", "assign", "unassign", "draw-as", "import-text"] {
        let e = entries.iter().find(|e| e["name"] == name).unwrap_or_else(|| panic!("no {name}"));
        assert!(e["host_ui"] == false && e["slots"].is_null() && e["description"].as_str().unwrap().starts_with("For agents"), "{name}");
    }
    assert!(entries.iter().any(|e| e["name"] == "import"));
}

/// SolidCraft refuses to install the plugin when it is older than the manifest says. One that no longer has a command, or answers it in another
/// form, is told by that.
#[test]
fn a_solidcraft_whose_interface_is_another_is_said_in_words() {
    let oldest = serde_json::from_str::<Value>(MANIFEST).unwrap()["min_host_version"].as_str().unwrap().to_string();
    let unknown = Error::Command { command: "component.list".into(), reason: "unknown command `component.list`".into() };
    for (command, reply) in [("component.list", Err(unknown)), ("component.list", Ok(json!({}))), ("inspect.measure", Ok(json!({"items": []})))] {
        let mut h = assigned(&example_text());
        h.odd = Some((command.into(), reply));
        let e = run(&mut h, "auto-locate", json!({})).unwrap_err();
        assert!(matches!(&e, Error::Unsupported(s) if s.contains(command) && s.contains("do not fit together") && s.contains(&oldest)), "{e:?}");
    }
    // Any other refusal is SolidCraft's own.
    let mut h = assigned(&example_text());
    let own = Error::Command { command: "component.list".into(), reason: "the design is busy".into() };
    h.odd = Some(("component.list".into(), Err(own.clone())));
    assert_eq!(run(&mut h, "refresh", json!({})).unwrap_err(), own);
}
