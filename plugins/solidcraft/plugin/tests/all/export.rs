//! `export` against a stand-in SolidCraft that draws, cuts and goes back: what the file says of each part, which views are drawn
//! again, what is asked first, and that the design and the person's drawings are as they were.

use std::collections::BTreeMap;

use ecad_solidcraft_plugin::facing::{Side, turned};
use ecad_solidcraft_plugin::list::Lists;
use ecad_solidcraft_plugin::panels::Shown;
use ecad_solidcraft_plugin::{Error, Host, execute};
use serde_json::{Value, json};

use crate::built::{RAILS, TRUNKING, assigned, build, hold, on_side, plate_name};
use crate::common::{
    door_device, door_location, example_value, fitted_plate, index_of, of_project, plate_device, sealed, through_device, with_devices,
};
use crate::entries::{Component, Corners, FOLDER, ONE, Stand, TWO, press};

const SIZE: Option<[f64; 3]> = Some([40.0, 80.0, 60.0]);
/// The sheet of the temporary drawing, and the middle of the view on it.
const SHEET: &str = "ECAD Panel";
const SIDE: f64 = 1200.0;

/// The design and what SolidCraft makes of it for a drawing that is undone.
#[derive(Default)]
pub(crate) struct Cabinet {
    pub(crate) stand: Stand,
    /// The design at each checkpoint of the run.
    back: Vec<Stand>,
    /// The cut-outs made: the body, the middle in the design, the axis they go along and that of their width, and the diameter or the width and height.
    holes: Vec<(String, [f64; 3], [usize; 2], Value)>,
    /// The directions that are right and up on the view that is on the sheet.
    looks: [[f64; 3]; 2],
    /// The bodies on the view that is on the sheet, each with its front.
    shown: Vec<(String, Corners)>,
    /// How many views each run made, and the bodies each cut.
    views: usize,
    cut: Vec<String>,
    /// More bytes than this end up in each view's file.
    pad: usize,
    /// The body whose faces SolidCraft counts past what one reply holds.
    huge: Option<String>,
    /// The view at which SolidCraft fails, and the run asks to stop.
    fails_at: Option<usize>,
    stops_at: Option<usize>,
    cannot_cut: bool,
    /// Whether SolidCraft can say what a part covers from the left.
    pub(crate) no_side: bool,
    /// Every command asked for.
    asked: Vec<String>,
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|k| a[k] * b[k]).sum()
}

/// Where `corners` are as seen with `looks` to the right and up.
fn as_seen(corners: &Corners, looks: &[[f64; 3]; 2]) -> ([f64; 2], [f64; 2]) {
    let of = |f: fn(f64, f64) -> f64| looks.map(|l| f(dot(corners.0, l), dot(corners.1, l)));
    (of(f64::min), of(f64::max))
}

fn axis_of(way: [f64; 3]) -> usize {
    way.iter().position(|v| *v != 0.0).unwrap()
}

/// The width and height of a cut-out of `shape`, whose width is along the axis `wide`, as seen with `looks` to the right and up.
fn rect(shape: &Value, wide: usize, looks: &[[f64; 3]; 2]) -> [f64; 2] {
    let [w, h] = [0, 1].map(|k| shape[k].as_f64().unwrap());
    if looks[0][wide] == 0.0 { [h, w] } else { [w, h] }
}

/// The axis one looks along with `looks` to the right and up.
fn along(looks: &[[f64; 3]; 2]) -> usize {
    (0..3).find(|k| looks.iter().all(|l| l[*k] == 0.0)).unwrap()
}

fn refused(command: &str) -> Error {
    Error::Command { command: command.into(), reason: "the modeller cannot do this".into() }
}

impl Cabinet {
    /// The cabinet of the exchange file `text` drawn, with its cut-outs, imported and every part assigned.
    pub(crate) fn of(text: String) -> Cabinet {
        let x: Value = serde_json::from_str(&text).unwrap();
        let hole = |c: &Value| {
            let side = Side::of_word(c["face"].as_str().unwrap()).unwrap();
            let plates = x["fitted_plates"].as_array().unwrap();
            let body = match plates.iter().position(|p| p["id"] == c["plate"]) {
                Some(i) => plate_name(&x, i),
                None if side == Side::Plate => "Mounting plate".into(),
                None if side.is_door() => "Door".into(),
                None => format!("Enclosure {}", side.word().split('-').next().unwrap()),
            };
            let shape = if c["shape"]["round"].is_null() { &c["shape"]["rect"] } else { &c["shape"]["round"] };
            let at = [0, 1].map(|k| c["at"][k].as_f64().unwrap());
            let (middle, _) = on_side(&x, side, at, [0.0; 2], [0.0; 2]);
            let [right, up, _] = side.axes();
            (body, middle, [along(&[right, up]), axis_of(right)], shape.clone())
        };
        Cabinet { holes: x["cut_outs"].as_array().unwrap().iter().map(hole).collect(), ..Cabinet::holding(assigned(&text)) }
    }

    /// The design as `stand` has it.
    pub(crate) fn holding(stand: Stand) -> Cabinet {
        Cabinet { stand, ..Cabinet::default() }
    }

    /// Run `export` as SolidCraft runs it: the plugin's files appear when it succeeds, and a failed run is undone.
    pub(crate) fn export_with(&mut self, params: Value) -> Result<Value, Error> {
        let before = self.stand.clone();
        (self.back, self.views, self.cut) = (vec![], 0, vec![]);
        let r = execute(self, "export", &params.to_string()).map(|r| serde_json::from_str(&r).unwrap());
        let staged = std::mem::take(&mut self.stand.staged);
        match r {
            Ok(_) => self.stand.disk.extend(staged),
            Err(_) => {
                let disk = std::mem::take(&mut self.stand.disk);
                self.stand = before;
                self.stand.disk = disk;
            }
        }
        r
    }

    pub(crate) fn export(&mut self) -> Value {
        self.export_with(json!({})).unwrap_or_else(|e| panic!("{e}"))
    }

    pub(crate) fn text(&self) -> String {
        String::from_utf8(self.stand.disk[&format!("{FOLDER}/+CP1.panel-drawing.json")].clone()).unwrap()
    }

    pub(crate) fn file(&self) -> Value {
        serde_json::from_str(&self.text()).unwrap()
    }

    /// Put a model with a lens in its middle in place of the box of the device `tag`.
    pub(crate) fn model(&mut self, tag: &str) {
        let block = self.stand.corners(tag);
        self.stand.delete_bodies(tag);
        self.stand.insert_model(tag, &format!("{tag} model"), block);
    }

    /// Copy the component `name` as a person does, `by` from it: the copy has the same properties.
    fn copy(&mut self, name: &str, by: [f64; 3]) {
        let mut copy = self.stand.components[self.stand.at(name)].clone();
        (copy.id, copy.name, copy.placements) = (9000, format!("{name} (2)"), vec![(9001, [0.0; 3])]);
        let (lo, hi) = self.stand.bodies[&copy.bodies[0]];
        copy.bodies = vec![copy.name.clone()];
        let moved = |p: [f64; 3]| [0, 1, 2].map(|k| p[k] + by[k]);
        self.stand.bodies.insert(copy.name.clone(), (moved(lo), moved(hi)));
        self.stand.components.push(copy);
    }

    /// Turn the whole cabinet by `by`, three columns made of axes.
    pub(crate) fn turn(&mut self, by: [[f64; 3]; 3]) {
        self.stand.turn(by);
        for (_, at, axes, _) in &mut self.holes {
            let way = |axis: usize| [0, 1, 2].map(|k| if k == axis { 1.0 } else { 0.0 });
            (*at, *axes) = (turned(&by, *at), axes.map(|axis| axis_of(turned(&by, way(axis)))));
        }
    }

    pub(crate) fn turned(&mut self, path: &Value, matrix: &Value) {
        let occurrence = path.as_array().unwrap().last().unwrap();
        let holder = self.stand.components.iter().find(|c| c.placements.iter().any(|(id, _)| *occurrence == *id)).unwrap();
        let of = |c: &&Component| c.id == holder.id || c.parent == holder.id;
        for b in self.stand.components.iter().filter(of).flat_map(|c| c.bodies.clone()).collect::<Vec<_>>() {
            let (lo, hi) = self.stand.bodies[&b];
            let at =
                |p: [f64; 3]| [0, 1, 2].map(|r| (0..3).map(|k| matrix[r][k].as_f64().unwrap() * p[k]).sum::<f64>() + matrix[r][3].as_f64().unwrap());
            let (p, q) = (at(lo), at(hi));
            self.stand.bodies.insert(b, ([0, 1, 2].map(|k| p[k].min(q[k])), [0, 1, 2].map(|k| p[k].max(q[k]))));
        }
    }

    fn corners(&self, world: &str) -> Corners {
        self.stand.world().into_iter().find(|(n, ..)| n == world).unwrap_or_else(|| panic!("no body {world}")).3
    }

    /// The box round what is on the view, as seen on it.
    fn seen(&self) -> ([f64; 2], [f64; 2]) {
        let boxes = self.shown.iter().map(|(_, corners)| as_seen(corners, &self.looks));
        boxes.reduce(|a, b| ([a.0[0].min(b.0[0]), a.0[1].min(b.0[1])], [a.1[0].max(b.1[0]), a.1[1].max(b.1[1])])).unwrap()
    }

    fn is_shaped(&self, body: &str) -> bool {
        self.stand.shaped.iter().any(|s| s == body)
    }

    /// The faces and edges of a box, and of a model three more of its lens, which is 4 mm less than its width across.
    fn topology(&self, body: &str) -> (Value, Value) {
        let (lo, hi) = self.corners(body);
        let (size, middle) = ([0, 1, 2].map(|k| hi[k] - lo[k]), [0, 1, 2].map(|k| (lo[k] + hi[k]) / 2.0));
        let (mut faces, mut edges) = (Vec::new(), Vec::new());
        for k in 0..3 {
            let (i, j) = ((k + 1) % 3, (k + 2) % 3);
            for end in [lo[k], hi[k]] {
                let (mut centre, mut normal) = (middle, [0.0; 3]);
                (centre[k], normal[k]) = (end, if end == lo[k] { -1.0 } else { 1.0 });
                faces.push(json!({"surface_type": "plane", "area": size[i] * size[j], "centroid": centre, "plane_normal": normal}));
            }
            for (a, b) in [(lo[i], lo[j]), (hi[i], lo[j]), (lo[i], hi[j]), (hi[i], hi[j])] {
                let (mut start, mut mid) = (lo, middle);
                (start[i], start[j], mid[i], mid[j]) = (a, b, a, b);
                let mut stop = start;
                stop[k] = hi[k];
                edges.push(json!({"length": size[k], "start": start, "mid": mid, "end": stop}));
            }
        }
        for (_, at, [axis, _], _) in self.holes.iter().filter(|h| h.0 == body) {
            let mut centre = *at;
            centre[*axis] = middle[*axis];
            faces.push(json!({"surface_type": "cylinder", "area": 1.0, "centroid": centre}));
        }
        if self.is_shaped(body) {
            faces.push(json!({"surface_type": "cylinder", "area": 100.0, "centroid": middle, "cylinder": {"radius": size.iter().copied().fold(f64::INFINITY, f64::min) / 2.0 - 2.0}}));
        }
        (json!({"faces": faces}), json!({"edges": edges}))
    }

    fn svg(&self) -> String {
        let (lo, hi) = self.seen();
        let centre = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
        let at = |x: f64, z: f64| format!("{} {}", SIDE / 2.0 + x - centre[0], SIDE / 2.0 - (z - centre[1]));
        let mut d = String::new();
        for (name, corners) in &self.shown {
            let (lo, hi) = as_seen(corners, &self.looks);
            d += &format!("M{}L{}L{}L{}Z", at(lo[0], lo[1]), at(hi[0], lo[1]), at(hi[0], hi[1]), at(lo[0], hi[1]));
            if self.is_shaped(name) {
                let (x, z, r) = ((lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (hi[0] - lo[0]) / 2.0 - 2.0);
                d += &format!("M{}A{r} {r} 0 0 1 {}A{r} {r} 0 0 1 {}", at(x + r, z), at(x - r, z), at(x + r, z));
            }
            for (_, middle, [_, wide], shape) in self.holes.iter().filter(|h| h.0 == *name && h.2[0] == along(&self.looks)) {
                let [x, z] = &self.looks.map(|l| dot(*middle, l));
                if let Some(r) = shape.as_f64().map(|d| d / 2.0) {
                    d += &format!("M{}A{r} {r} 0 0 1 {}A{r} {r} 0 0 1 {}", at(x + r, *z), at(x - r, *z), at(x + r, *z));
                } else {
                    let [w, h] = rect(shape, *wide, &self.looks).map(|v| v / 2.0);
                    d += &format!("M{}L{}L{}L{}Z", at(x - w, z - h), at(x + w, z - h), at(x + w, z + h), at(x - w, z + h));
                }
            }
        }
        let pad = " ".repeat(self.pad);
        format!(r#"<svg width="{SIDE}mm" height="{SIDE}mm">{pad}<g data-kind="view"><path d="{d}"/></g></svg>"#)
    }

    fn silhouette(&self, bodies: &[String], rows: usize, looks: [[f64; 3]; 2]) -> Value {
        let boxes: Vec<([f64; 2], [f64; 2])> = bodies.iter().map(|b| as_seen(&self.corners(b), &looks)).collect();
        let lo = [0, 1].map(|k| boxes.iter().map(|b| b.0[k]).fold(f64::INFINITY, f64::min));
        let hi = [0, 1].map(|k| boxes.iter().map(|b| b.1[k]).fold(f64::NEG_INFINITY, f64::max));
        let holes: Vec<([f64; 2], usize, &Value)> = (self.holes.iter())
            .filter(|h| bodies.contains(&h.0) && h.2[0] == along(&looks))
            .map(|(_, middle, [_, wide], shape)| (looks.map(|l| dot(*middle, l)), *wide, shape))
            .collect();
        let pixel = (hi[1] - lo[1]) / rows as f64;
        let columns = ((hi[0] - lo[0]) / pixel).ceil() as usize;
        let mask: Vec<Vec<[usize; 2]>> = (0..rows)
            .map(|r| {
                let z = hi[1] - (r as f64 + 0.5) * pixel;
                let open = |x: f64| {
                    holes.iter().any(|(at, wide, shape)| match shape.as_f64() {
                        Some(d) => (x - at[0]).hypot(z - at[1]) < d / 2.0,
                        None => {
                            let [w, h] = rect(shape, *wide, &looks);
                            (x - at[0]).abs() < w / 2.0 && (z - at[1]).abs() < h / 2.0
                        }
                    })
                };
                let filled = |c: usize| {
                    let x = lo[0] + (c as f64 + 0.5) * pixel;
                    boxes.iter().any(|(a, b)| (a[0]..b[0]).contains(&x) && (a[1]..b[1]).contains(&z)) && !open(x)
                };
                let mut spans: Vec<[usize; 2]> = Vec::new();
                for c in (0..columns).filter(|c| filled(*c)) {
                    match spans.last_mut() {
                        Some(s) if s[1] == c => s[1] += 1,
                        _ => spans.push([c, c + 1]),
                    }
                }
                spans
            })
            .collect();
        json!({"mask": mask, "box_mm": [lo, hi], "right": looks[0], "up": looks[1]})
    }
}

impl Host for Cabinet {
    fn run(&mut self, command: &str, args: &Value) -> Result<Value, Error> {
        self.asked.push(command.into());
        let is_ours = args["sheet"] == SHEET || args["name"] == SHEET;
        Ok(match command {
            "edit.checkpoint" => {
                self.back.push(self.stand.clone());
                json!({"checkpoint": self.back.len()})
            }
            "edit.restore_checkpoint" => {
                let to = self.back[args["checkpoint"].as_u64().unwrap() as usize - 1].clone();
                let now = std::mem::replace(&mut self.stand, to);
                // Only the design goes back.
                self.stand.staged = now.staged;
                self.stand.disk = now.disk;
                self.stand.calls = now.calls;
                self.stand.selection.clear();
                self.shown.clear();
                json!({})
            }
            "drawing.create" if is_ours => self.stand.run(command, &json!({"name": SHEET}))?,
            "drawing.view.base" if is_ours => {
                self.views += 1;
                if self.fails_at == Some(self.views) {
                    return Err(Error::Other("SolidCraft ran out of memory".into()));
                }
                let under = |list: &Value, path: &[i64]| {
                    list.as_array().into_iter().flatten().any(|p| path.starts_with(&serde_json::from_value::<Vec<i64>>(p.clone()).unwrap()))
                };
                let off = |body: &str, path: &[i64]| {
                    args["hide_bodies"].as_array().into_iter().flatten().any(|h| h["body"] == body && h["path"] == json!(path))
                };
                self.shown = (self.stand.world().into_iter())
                    .filter(|(_, b, path, _)| under(&args["source"]["occurrences"], path) && !under(&args["hide"], path) && !off(b, path))
                    .map(|(n, _, _, c)| (n, c))
                    .collect();
                // A witness looks a little from the side, which the stand-in does not draw.
                let [to, up]: [[f64; 3]; 2] = ["direction", "up"].map(|k| serde_json::from_value(args["view"][k].clone()).unwrap());
                let right = [to[1] * up[2] - to[2] * up[1], to[2] * up[0] - to[0] * up[2], to[0] * up[1] - to[1] * up[0]];
                self.looks = [right.map(f64::round), up];
                let (lo, hi) = self.seen();
                let half = [(hi[0] - lo[0]) / 2.0, (hi[1] - lo[1]) / 2.0];
                let middle = SIDE / 2.0;
                json!({"view": 1, "boundary_mm": {"min": half.map(|h| middle - h), "max": half.map(|h| middle + h)}})
            }
            "drawing.export" if is_ours => {
                let name = args["path"].as_str().unwrap().strip_prefix("grant:panel/").unwrap().to_string();
                let svg = if self.shown.is_empty() { String::new() } else { self.svg() };
                let bytes = svg.len();
                self.stand.disk.insert(name, svg.into_bytes());
                json!({"bytes": bytes})
            }
            "inspect.silhouette" => {
                if self.no_side && args["view"] == "left" {
                    return Err(refused(command));
                }
                // SolidCraft's own views, by their names.
                let looks = match args["view"].as_str().unwrap() {
                    "front" => [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
                    "back" => [[-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
                    "left" => [[0.0, -1.0, 0.0], [0.0, 0.0, 1.0]],
                    "right" => [[0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
                    "top" => [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
                    "bottom" => [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0]],
                    other => panic!("no view {other}"),
                };
                let bodies: Vec<String> = serde_json::from_value(args["bodies"].clone()).unwrap();
                self.silhouette(&bodies, args["rows"].as_u64().expect("SolidCraft takes whole rows only") as usize, looks)
            }
            "inspect.measure" => {
                let mut r = self.stand.run(command, args)?;
                let asked: Option<Vec<String>> = serde_json::from_value(args["bodies"].clone()).ok();
                let all = r["bodies"].as_array_mut().unwrap();
                all.retain(|b| asked.as_ref().is_none_or(|a| a.iter().any(|n| b["name"] == **n)));
                if args["offset"] != 0 {
                    all.clear();
                }
                for (body, ..) in &self.holes {
                    for b in all.iter_mut().filter(|b| b["name"] == **body) {
                        b["faces"] = json!(b["faces"].as_u64().unwrap() + 1);
                    }
                }
                for b in all.iter_mut().filter(|b| self.huge.as_ref().is_some_and(|h| b["name"] == **h)) {
                    b["faces"] = json!(9000);
                }
                r
            }
            "model.faces" | "model.edges" => {
                let body = args["body"].as_str().unwrap();
                assert!(self.huge.as_deref() != Some(body), "a reply over 1 MiB ends the run");
                let (faces, edges) = self.topology(body);
                if command == "model.faces" { faces } else { edges }
            }
            "solid.box" if args["operation"] == "cut" => {
                if self.cannot_cut {
                    return Err(refused(command));
                }
                let target = args["targets"][0].as_str().unwrap().to_string();
                let of = |k: &str| args[k].as_f64().unwrap();
                let from: [f64; 3] = serde_json::from_value(args["corner"].clone()).unwrap();
                let to = [from[0] + of("length"), from[1] + of("width"), from[2] + of("height")];
                let (lo, hi) = self.stand.bodies.get_mut(&target).unwrap();
                let mut left = (0..3).filter(|k| from[*k] > lo[*k] || to[*k] < hi[*k]);
                let k = left.next().expect("something of it is left");
                assert!(left.next().is_none(), "a box is left of the body");
                if from[k] <= lo[k] {
                    lo[k] = to[k]
                } else {
                    hi[k] = from[k]
                }
                self.cut.push(target);
                json!({"feature": 1})
            }
            "occurrence.move" => {
                self.turned(&args["path"], &args["matrix"]);
                json!({})
            }
            "storage.delete_blob" => {
                self.stand.blobs.remove(args["name"].as_str().unwrap()).expect("it is there");
                json!({})
            }
            _ => return self.stand.run(command, args),
        })
    }
    fn read_file(&mut self, grant: &str, path: &str) -> Result<Vec<u8>, Error> {
        self.stand.read_file(grant, path)
    }
    fn write_file(&mut self, grant: &str, path: &str, data: &[u8]) -> Result<(), Error> {
        self.stand.write_file(grant, path, data)
    }
    fn read_piece(&mut self, field: &str, path: &str, offset: u64, len: u32) -> Result<Vec<u8>, Error> {
        assert_eq!(field, "folder");
        self.stand.read_piece(field, path, offset, len)
    }
    fn put_blob(&mut self, name: &str, data: &[u8], append: bool) -> Result<(), Error> {
        self.stand.put_blob(name, data, append)
    }
    fn get_blob(&mut self, name: &str, offset: u64, len: u32) -> Result<Vec<u8>, Error> {
        self.stand.get_blob(name, offset, len)
    }
    fn progress(&mut self, fraction: f32, message: &str) {
        self.stand.progress(fraction, message);
    }
    fn say(&mut self, message: &str) {
        self.stand.say(message);
    }
    fn show(&mut self, lists: &Lists) {
        self.stand.show(lists);
    }
    fn show_panel(&mut self, panel: &str, is_shown: bool) -> Result<(), Error> {
        self.stand.show_panel(panel, is_shown)
    }
    fn fill_messages(&mut self, message: &str) {
        self.stand.fill_messages(message);
    }
    fn keep_panels_shown(&mut self, shown: Shown) -> Result<(), Error> {
        self.stand.keep_panels_shown(shown)
    }
    fn panels_shown(&mut self) -> Result<Shown, Error> {
        self.stand.panels_shown()
    }
    fn remember(&mut self, value: &Value) -> Result<(), Error> {
        self.stand.remember(value)
    }
    fn remembered(&mut self) -> Result<Option<Value>, Error> {
        self.stand.remembered()
    }
    fn keep_known_view(&mut self, value: &Value) -> Result<(), Error> {
        self.stand.keep_known_view(value)
    }
    fn known_view(&mut self) -> Result<Option<Value>, Error> {
        self.stand.known_view()
    }
    fn keep_seats(&mut self, seats: &Value) -> Result<(), Error> {
        self.stand.keep_seats(seats)
    }
    fn seats(&mut self) -> Result<Option<Value>, Error> {
        self.stand.seats()
    }
    fn note(&mut self, cause: &str) {
        self.stand.note(cause);
    }
    fn open_form(&mut self, entry: &str, values: &Value) -> Result<(), Error> {
        self.stand.open_form(entry, values)
    }
    fn cancelled(&mut self) -> bool {
        self.stops_at.is_some_and(|n| self.views >= n)
    }
}

pub(crate) fn device<'a>(file: &'a Value, tag: &str) -> &'a Value {
    file["devices"].as_array().unwrap().iter().find(|d| d["tag"] == tag).unwrap_or_else(|| panic!("no {tag}"))
}

fn view<'a>(file: &'a Value, of: &Value) -> &'a Value {
    &file["views"][of["view"].as_str().unwrap()]
}

/// A cabinet with two models of one shape on the plate, one of them turned, and a pushbutton on the door.
pub(crate) fn cabinet() -> Cabinet {
    let mut c = Cabinet::of(with_devices(vec![
        plate_device(1, [100.0, 600.0], SIZE, 0, true),
        plate_device(2, [300.0, 300.0], SIZE, 0, false),
        plate_device(3, [400.0, 300.0], SIZE, 90, false),
        door_device(4, [200.0, 500.0], SIZE),
    ]));
    c.model("-K1");
    c.model("-K2");
    c
}

#[test]
fn the_file_says_how_everything_stands_and_copies_what_the_export_said() {
    let mut c = cabinet();
    let sent = c.export();
    let (f, x) = (c.file(), example_value());
    assert_eq!((&f["format"], &f["version"], &f["project"]), (&json!("ecad.panel-drawing"), &json!(5), &x["project"]["id"]));
    assert_eq!((&f["fingerprint"], &f["drawing_taken"]), (&sent["fingerprint"], &Value::Null));
    assert_eq!(f["built_from"], c.stand.stored.as_ref().unwrap()["panel"]["fingerprint"]);
    let e = &f["enclosure"];
    assert_eq!((&e["id"], &e["location"], &e["size"]), (&x["enclosure"]["id"], &x["enclosure"]["location"], &json!([600.0, 800.0, 250.0])));
    assert_eq!((&e["plate"]["size"], &e["door"]["size"]), (&json!([530.0, 730.0]), &json!([600.0, 800.0])));
    let k1 = device(&f, "-K1");
    let [rail_run, duct] = ["rail", "trunking"].map(|k| f["runs"].as_array().unwrap().iter().find(|r| r["kind"] == k).unwrap());
    assert_eq!(k1["placement"], json!({"face": "plate", "at": [100.0, 600.0], "turn": 0, "rail": rail_run["id"]}));
    // On a rail 7.5 mm deep.
    assert_eq!(
        (&k1["front"], &k1["size"], &k1["size_from"], &k1["drawn"]),
        (&json!(67.5), &json!([40.0, 80.0, 60.0]), &json!("measured"), &json!("detailed"))
    );
    assert_eq!((&k1["exported_size"], &k1["agreed"]), (&json!([40.0, 80.0, 60.0]), &Value::Null), "3D did not take the place from ECAD");
    // Its size is before the turn.
    let k3 = device(&f, "-K3");
    assert_eq!((&k3["placement"]["turn"], &k3["placement"]["rail"], &k3["size"]), (&json!(90), &Value::Null, &json!([40.0, 80.0, 60.0])));
    let given = |r: &Value| ["kind", "from", "axis", "length", "width", "depth"].map(|k| r[k].clone());
    assert_eq!(given(rail_run), [json!("rail"), json!([40.0, 600.0]), json!("horizontal"), json!(450.0), json!(35.0), json!(7.5)]);
    assert_eq!(
        (&rail_run["profile"], &duct["type"], &duct["depth"]),
        (&json!("ts35x7.5"), &Value::Null, &json!(80.0)),
        "3D does not say what type it is"
    );
    assert!(rail_run.get("type").is_none() && duct.get("profile").is_none());
    assert_eq!((&duct["from"], &duct["agreed"]), (&json!([40.0, 660.0]), &Value::Null));
}

#[test]
fn a_model_is_drawn_once_for_all_its_like_and_a_box_not_at_all() {
    let mut c = cabinet();
    assert_eq!(c.export()["views_drawn_now"], 1, "-K1 and -K2 are one shape");
    let f = c.file();
    let (k1, k2, k3) = (device(&f, "-K1"), device(&f, "-K2"), device(&f, "-K3"));
    assert_eq!(k1["view"], k2["view"]);
    let whole = json!([{"holes": [], "outer": {"path": [[0, 0], [4000, 0], [4000, 8000], [0, 8000]]}}]);
    let edges = [[0, 0, 0, 8000], [0, 0, 4000, 0], [0, 8000, 4000, 8000], [4000, 0, 4000, 8000]].map(|l| json!({"line": l}));
    let lines: Vec<Value> = [json!({"circle": [2000, 4000, 1800]})].into_iter().chain(edges).collect();
    assert_eq!(*view(&f, k1), json!({"lines": lines, "outline": whole, "size": [4000, 8000]}));
    assert_eq!(*view(&f, k3), json!({"lines": [], "outline": whole, "size": [4000, 8000]}));
    assert_eq!(view(&f, &f["enclosure"]["plate"])["lines"], json!([]));
}

#[test]
fn the_design_its_drawings_and_its_folder_are_as_before() {
    let mut c = cabinet();
    c.stand.run("drawing.create", &json!({"name": "The person's own"})).unwrap();
    let state = |c: &Cabinet| {
        let ask = |s: &mut Stand, command: &str| s.run(command, &json!({})).unwrap();
        let mut s = c.stand.clone();
        [ask(&mut s, "component.list"), ask(&mut s, "inspect.measure"), ask(&mut s, "drawing.list")]
    };
    let before = state(&c);
    c.export();
    assert_eq!(state(&c), before);
    assert_eq!(c.stand.disk[&format!("{FOLDER}/part-view.svg")], b"", "a plugin cannot delete the file its views go through");
}

/// Drawing a part twice may give other lines, so what was drawn is exported again for as long as its faces and edges are the same.
#[test]
fn an_unchanged_design_exports_the_same_bytes_and_draws_nothing() {
    let mut c = cabinet();
    c.export();
    let (first, kept) = (c.text(), c.stand.stored.clone());
    let sent = c.export();
    assert_eq!((c.text(), &sent["views_drawn_now"], c.views), (first, &json!(0), 0));
    assert!(sent["message"].as_str().unwrap().contains("no shape changed"), "{sent}");
    assert_eq!(c.stand.stored, kept, "the design is not written to");
}

/// Of plain boxes nothing is drawn, at the first export as at any other.
#[test]
fn a_first_export_never_says_that_views_are_as_before() {
    let boxes = || Cabinet::of(with_devices(vec![plate_device(1, [100.0, 600.0], SIZE, 0, true), plate_device(2, [300.0, 300.0], SIZE, 0, false)]));
    let mut c = boxes();
    let first = c.export()["message"].as_str().unwrap().to_string();
    assert!(!first.contains("before") && first.contains("a plain box, so no view had to be drawn"), "{first}");
    let mut c = boxes();
    c.model("-K1");
    let first = c.export()["message"].as_str().unwrap().to_string();
    assert!(!first.contains("before") && first.contains("drawn now"), "{first}");
}

/// Whoever assigned an empty component as rails meant to have rails, and a file without them would take ECADCraft's off.
#[test]
fn an_export_stops_at_a_rail_trunking_or_fitted_plate_with_no_body_and_names_it() {
    let names = [RAILS, TRUNKING, "Gland plate 1"];
    for empty in [&names[..1], &names[1..2], &names[2..], &names] {
        let mut c = Cabinet::of(sealed(on_walls()));
        for name in empty {
            c.stand.delete_bodies(name);
        }
        let e = c.export_with(json!({})).unwrap_err().to_string();
        assert!(empty.iter().all(|name| e.contains(&format!("`{name}`"))) && e.contains("no body in 3D"), "{e}");
        assert!(names.iter().all(|name| empty.contains(name) || !e.contains(&format!("`{name}`"))), "{e}");
        assert!(c.stand.disk.is_empty(), "nothing is written");
        for name in empty {
            c.stand.delete_component(name);
        }
        c.export();
    }
}

#[test]
fn the_tags_in_3d_are_not_in_what_goes_to_ecad() {
    let mut c = cabinet();
    execute(&mut c.stand, "show-or-hide", &json!({"tags": false}).to_string()).unwrap();
    c.export();
    let first = c.text();
    execute(&mut c.stand, "show-or-hide", &json!({"tags": true}).to_string()).unwrap();
    assert!(!c.stand.notes.is_empty());
    let sent = c.export();
    assert_eq!((c.text(), &sent["views_drawn_now"]), (first, &json!(0)));
}

#[test]
fn a_moved_part_keeps_its_view_and_one_that_changed_is_drawn_again() {
    let mut c = cabinet();
    c.export();
    let was = c.file();
    c.stand.shift("-K2", [0.0, 0.0, 0.0]);
    let model = c.stand.at("-K2 model");
    let body = c.stand.components[model].bodies[0].clone();
    let shift = |c: &mut Cabinet, by: [f64; 3]| {
        let (lo, hi) = c.stand.bodies.get_mut(&body).unwrap();
        (0..3).for_each(|k| (lo[k], hi[k]) = (lo[k] + by[k], hi[k] + by[k]));
    };
    shift(&mut c, [-33.333, 0.0, 12.5]);
    assert_eq!(c.export()["views_drawn_now"], 0);
    let now = c.file();
    assert_eq!(device(&now, "-K2")["view"], device(&was, "-K2")["view"]);
    assert_eq!(device(&now, "-K2")["placement"]["at"], json!([266.667, 312.5]));
    // 0.005 mm is no change, 0.2 mm is one.
    c.stand.bodies.get_mut(&body).unwrap().1[0] += 0.005;
    assert_eq!(c.export()["views_drawn_now"], 0);
    c.stand.bodies.get_mut(&body).unwrap().1[0] += 0.2;
    assert_eq!(c.export()["views_drawn_now"], 1);
    assert_ne!(device(&c.file(), "-K2")["view"], device(&was, "-K2")["view"]);
    assert_eq!(device(&c.file(), "-K1")["view"], device(&was, "-K1")["view"]);
}

/// Some bodies have more faces than one reply holds, and what little is known of them can be the same after a change.
#[test]
fn a_part_that_may_have_changed_is_asked_about_before_anything_is_written() {
    let mut c = cabinet();
    c.huge = Some("-K1 model".into());
    assert_eq!(c.export()["views_drawn_now"], 2, "the first time there is nothing to ask");
    let first = c.text();
    let asked = c.export();
    assert_eq!((&asked["files"], &asked["not_sure"], c.views), (&json!([]), &json!("-K1"), 0));
    assert_eq!((c.stand.opened.last().unwrap().as_str(), &c.stand.filled["parts"]), ("export-with", &json!("-K1")));
    assert!(asked["message"].as_str().unwrap().contains("-K1"), "{asked}");
    let kept = c.export_with(json!({"not_sure": "keep"})).unwrap();
    assert_eq!((&kept["views_drawn_now"], c.text()), (&json!(0), first));
    assert_eq!(c.export_with(json!({"not_sure": "draw"})).unwrap()["views_drawn_now"], 1);
    assert!(matches!(c.export_with(json!({"not_sure": "perhaps"})), Err(Error::Invalid { field, .. }) if field == "not_sure"));
}

#[test]
fn a_part_with_too_many_lines_to_read_is_its_outline_until_the_folder_is_named() {
    let mut c = cabinet();
    c.pad = 1024 * 1024;
    let row = |c: &Cabinet| c.stand.rows().iter().map(|r| r.cells().join("  ")).find(|t| t.contains("-K1")).unwrap();
    execute(&mut c, "goto", r#"{"device": "-K1"}"#).unwrap();
    execute(&mut c, "refresh", "{}").unwrap();
    assert!(row(&c).starts_with("● ⬢ -K1"), "nothing is known of its lines yet: {}", row(&c));
    let sent = c.export();
    let f = c.file();
    assert_eq!((&device(&f, "-K1")["drawn"], &view(&f, device(&f, "-K1"))["lines"]), (&json!("too_heavy"), &json!([])));
    assert!(sent["message"].as_str().unwrap().contains("-K1, -K2"), "{sent}");
    assert_eq!(c.export()["views_drawn_now"], 0, "it is not tried again each time");
    // The list says what is exported and not what was chosen, and Detail/Outline has nothing to swap.
    assert!(row(&c).starts_with("● ⬡ -K1"), "{}", row(&c));
    let r: Value = serde_json::from_str(&press(&mut c, "detail-outline", "-K1").unwrap().to_string()).unwrap();
    assert_eq!(&r["changed"], &json!(false));
    assert!(r["message"].as_str().unwrap().contains("its lines were too many to read"), "{r}");
    c.export_with(json!({"folder": "C:/anywhere"})).unwrap();
    let f = c.file();
    assert_eq!((&device(&f, "-K1")["drawn"], view(&f, device(&f, "-K1"))["lines"].as_array().unwrap().len()), (&json!("detailed"), 5));
    assert!(row(&c).starts_with("● ⬢ -K1"), "{}", row(&c));
}

/// The lines were those of the part it had.
#[test]
fn another_part_for_a_device_with_too_many_lines_starts_as_it_was_chosen() {
    let mut c = cabinet();
    c.pad = 1024 * 1024;
    c.export();
    let row = |c: &Cabinet| c.stand.rows().iter().map(|r| r.cells().join("  ")).find(|t| t.contains("-K1")).unwrap();
    execute(&mut c, "goto", r#"{"device": "-K1"}"#).unwrap();
    execute(&mut c, "refresh", "{}").unwrap();
    assert!(row(&c).starts_with("● ⬡ -K1"), "{}", row(&c));
    press(&mut c, "unassign", "-K1").unwrap();
    press(&mut c, "make-box", "-K1").unwrap();
    assert!(row(&c).starts_with("● ⬢ -K1"), "{}", row(&c));
}

#[test]
fn a_run_that_fails_or_is_stopped_halfway_leaves_the_design_and_the_file_as_they_were() {
    let mut c = cabinet();
    c.export();
    let (first, kept) = (c.text(), c.stand.stored.clone());
    for (fails_at, stops_at) in [(Some(2), None), (None, Some(1))] {
        for tag in ["-K1 model", "-K2 model"] {
            c.stand.bodies.get_mut(tag).unwrap().1[2] += if tag.starts_with("-K1") { 1.0 } else { 2.0 };
        }
        let before = c.stand.world();
        (c.fails_at, c.stops_at) = (fails_at, stops_at);
        let e = c.export_with(json!({})).unwrap_err();
        assert!(matches!(e, Error::Cancelled) == stops_at.is_some(), "{e}");
        assert_eq!((c.text(), &c.stand.stored, c.stand.world()), (first.clone(), &kept, before));
        let left = String::from_utf8(c.stand.disk[&format!("{FOLDER}/part-view.svg")].clone()).unwrap();
        assert!(!left.contains('A'), "no part is left in the file the views go through");
    }
}

/// With the door shut one sees only what stands in front of it.
#[test]
fn a_part_through_the_door_is_cut_at_its_front_and_one_behind_it_is_left_out() {
    let mut c = Cabinet::of(with_devices(vec![door_device(1, [200.0, 500.0], SIZE), door_device(2, [400.0, 500.0], SIZE)]));
    let front = c.stand.corners("Door").0[1];
    let (lo, hi) = c.stand.corners("-K1");
    let (x, z) = ((lo[0] + hi[0]) / 2.0, (lo[2] + hi[2]) / 2.0);
    c.stand.delete_bodies("-K1");
    // A knob in front, a sleeve through the door and a wider block behind it.
    let piece = |half: f64, from: f64, to: f64| ([x - half, front + from, z - half], [x + half, front + to, z + half]);
    c.stand.insert_model("-K1", "knob", piece(15.0, -20.0, -5.0));
    c.stand.insert_model("-K1", "sleeve", piece(10.0, -5.0, 30.0));
    c.stand.insert_model("-K1", "block", piece(25.0, 10.0, 50.0));
    let sent = c.export();
    let f = c.file();
    assert_eq!(c.cut, ["sleeve"]);
    let k1 = device(&f, "-K1");
    assert_eq!((&k1["front"], &k1["size"], &k1["placement"]["face"]), (&json!(20.0), &json!([50.0, 50.0, 70.0]), &json!("door-outside")));
    let outer = &view(&f, k1)["outline"][0]["outer"]["path"];
    assert_eq!(*outer, json!([[1000, 1000], [4000, 1000], [4000, 4000], [1000, 4000]]), "the knob only, in the box of all of it");
    assert_eq!(f["left_out"], json!([{"name": "-K2", "why": "behind_door", "device": "cmp-00000000000000000000000000000002"}]));
    assert_eq!(device(&f, "-K2")["placement"], Value::Null);
    assert!(sent["message"].as_str().unwrap().contains("-K2 (has nothing in front of the face it is located on)"), "{sent}");
    assert_eq!(c.stand.bodies["sleeve"].1[1], front + 30.0, "the design is not cut");
    // What cannot be cut is drawn whole, and said.
    c.cannot_cut = true;
    c.stand.bodies.get_mut("knob").unwrap().0[1] -= 1.0;
    assert!(c.export()["message"].as_str().unwrap().contains("-K1 could not be cut at its face"));
}

#[test]
fn an_open_door_is_shut_for_the_drawing_with_what_is_on_it() {
    let mut c = Cabinet::of(with_devices(vec![door_device(1, [200.0, 500.0], SIZE), plate_device(2, [300.0, 300.0], SIZE, 0, false)]));
    c.model("-K1");
    let front = c.stand.corners("Door").0[1];
    let (lo, hi) = c.stand.bodies.get_mut("-K1 model").unwrap();
    (lo[1], hi[1]) = (lo[1] - 50.0, hi[1] - 50.0);
    c.export();
    let shut = c.file();
    // Opened by a quarter turn about its left edge.
    let hinge = c.stand.corners("Door").0;
    let open = json!([[0, 1, 0, hinge[0] - front], [-1, 0, 0, front + hinge[0]], [0, 0, 1, 0], [0, 0, 0, 1]]);
    for name in ["Door", "-K1 model"] {
        let path = json!([c.stand.components[c.stand.at(name)].placements[0].0]);
        c.turned(&path, &open);
    }
    let opened = c.stand.world();
    c.export();
    assert_eq!(c.stand.world(), opened, "it stands open still");
    let f = c.file();
    for key in ["placement", "front", "size", "view", "from_left"] {
        assert_eq!(device(&f, "-K1")[key], device(&shut, "-K1")[key], "{key}");
    }
    // Where the plugin shuts it is good for a view and not for a measure.
    assert_eq!((&shut["enclosure"]["room"], &f["enclosure"]["room"]), (&json!(246.0), &Value::Null));
    for key in ["door", "plate", "size"] {
        assert_eq!(f["enclosure"][key], shut["enclosure"][key], "{key}");
    }
}

#[test]
fn the_person_chooses_what_is_drawn_in_detail() {
    let mut c = cabinet();
    c.export();
    let before = c.file();
    press(&mut c, "detail-outline", "-K1").unwrap();
    assert_eq!(c.export()["views_drawn_now"], 0, "its outline is known");
    let f = c.file();
    let k1 = device(&f, "-K1");
    assert_eq!((&k1["drawn"], &view(&f, k1)["lines"]), (&json!("outline"), &json!([])));
    assert_eq!(view(&f, k1)["outline"], view(&before, device(&before, "-K1"))["outline"]);
    assert_eq!(device(&f, "-K2")["drawn"], "detailed");
    press(&mut c, "detail-outline", "-K1").unwrap();
    c.export();
    assert_eq!(c.file(), before);
}

#[test]
fn each_run_and_a_copy_of_one_has_an_id_of_its_own_for_good() {
    let mut c = cabinet();
    c.copy(RAILS, [0.0, 0.0, -200.0]);
    let (lo, _) = c.stand.corners("Mounting plate");
    c.stand.insert_model(TRUNKING, "My trunking", ([lo[0] + 500.0, lo[1] - 40.0, lo[2] + 100.0], [lo[0] + 525.0, lo[1], lo[2] + 600.0]));
    c.export();
    let first = c.file();
    let runs: BTreeMap<String, Value> =
        first["runs"].as_array().unwrap().iter().map(|r| (r["id"].as_str().unwrap().to_string(), r.clone())).collect();
    assert_eq!(runs.len(), 4, "each has an id of its own");
    assert!(runs.keys().all(|id| id.len() == 36 && id.starts_with("pni-")));
    let at = |x: f64, y: f64| runs.values().find(|r| r["from"] == json!([x, y])).unwrap_or_else(|| panic!("{runs:#?}"));
    assert_eq!((&at(40.0, 600.0)["profile"], &at(40.0, 400.0)["profile"]), (&json!("ts35x7.5"), &json!("ts35x7.5")));
    let new = at(512.5, 100.0);
    let given = ["kind", "axis", "length", "width", "depth", "type", "agreed"].map(|k| new[k].clone());
    assert_eq!(given, [json!("trunking"), json!("vertical"), json!(500.0), json!(25.0), json!(40.0), Value::Null, Value::Null]);
    // Another import, and another place, change none of them.
    c.stand.import(&with_devices(vec![plate_device(1, [100.0, 600.0], SIZE, 0, true)]));
    c.stand.shift("My trunking", [5.0, 0.0, 0.0]);
    c.export();
    let ids = |f: &Value| f["runs"].as_array().unwrap().iter().map(|r| r["id"].clone()).collect::<Vec<_>>();
    assert_eq!(ids(&c.file()), ids(&first));
}

/// Rails and trunking are known by what they are assigned as alone, whatever they are called.
#[test]
fn an_export_with_no_rails_assigned_says_how_to_assign_them() {
    let mut c = cabinet();
    for (name, called) in [(RAILS, "Rails and trunking"), (TRUNKING, "Trunking")] {
        let at = c.stand.at(name);
        (c.stand.components[at].name, c.stand.components[at].properties) = (called.into(), json!({}));
    }
    let words = c.export()["message"].as_str().unwrap().to_string();
    assert!(words.contains("no rails or trunking are assigned") && words.contains("click Rails or Trunking in Devices"), "{words}");
    let f = c.file();
    assert_eq!(f["runs"], json!([]));
    assert!(left_out(&f).contains(&["Trunking", "no_device"]), "{}", f["left_out"]);
    hold(&mut c.stand, "Trunking", "trunking");
    assert!(!c.export()["message"].as_str().unwrap().contains("no rails"));
}

#[test]
fn what_is_no_device_or_has_no_face_or_is_there_twice_is_left_out_by_name() {
    let mut c = cabinet();
    let (lo, hi) = c.stand.corners("-K3");
    c.stand.insert_model("Mounting plate", "Earth bar", ([lo[0], lo[1], lo[2] - 100.0], [hi[0], hi[1], lo[2] - 80.0]));
    let at = c.stand.at("Earth bar");
    c.stand.components[at].parent = 0;
    c.copy("-K3", [60.0, 0.0, 0.0]);
    c.stand.delete_bodies("Enclosure");
    locate(&mut c.stand, "-K2", "top-outside");
    let words = c.export()["message"].as_str().unwrap().to_string();
    assert!(words.contains("-K2 (is located on a wall and no enclosure is assigned)"), "{words}");
    let f = c.file();
    let mut left: Vec<[String; 2]> =
        f["left_out"].as_array().unwrap().iter().map(|l| ["name", "why"].map(|k| l[k].as_str().unwrap().into())).collect();
    left.sort();
    assert_eq!(left, [["-K2", "off_face"], ["-K3", "used_twice"], ["-K4", "behind_door"], ["Earth bar", "no_device"]].map(|l| l.map(String::from)));
    for tag in ["-K2", "-K3"] {
        assert!(["placement", "front", "size", "size_from", "drawn", "view"].iter().all(|k| device(&f, tag)[k].is_null()), "{tag}");
    }
}

#[test]
fn a_panel_imported_as_text_or_with_no_plate_assigned_is_refused_in_words() {
    let mut c = Cabinet::default();
    assert!(matches!(c.export_with(json!({})), Err(Error::Unsupported(s)) if s.contains("no panel")));
    execute(&mut c, "import-text", &json!({"exchange": sealed(example_value())}).to_string()).unwrap();
    assert!(matches!(c.export_with(json!({})), Err(Error::Unsupported(s)) if s.contains("exchange folder")));
    let mut c = cabinet();
    press(&mut c, "unassign", "plate").unwrap();
    let r = c.export_with(json!({}));
    assert!(matches!(&r, Err(Error::Unsupported(s)) if s.contains("click Mounting plate in Devices and press Assign/Unassign")), "{r:?}");
}

/// A cut-out of ECAD's is written as one, and any other hole belongs to the face's own view.
#[test]
fn a_cut_out_is_followed_where_it_is_moved_and_one_that_is_gone_is_said() {
    let mut x = example_value();
    let cut = |n: u32, face: &str, at: [f64; 2], shape: Value| json!({"id": format!("pni-{n:032x}"), "enclosure": x["enclosure"]["id"], "face": face, "plate": null, "at": at, "shape": shape, "note": null});
    let all = [
        cut(1, "door-outside", [100.0, 400.0], json!({"round": 22.5})),
        cut(2, "door-outside", [300.0, 400.0], json!({"rect": [92.0, 45.0]})),
        cut(3, "plate", [100.0, 100.0], json!({"round": 30.0})),
    ];
    x["cut_outs"] = json!(all);
    x["devices"] = json!([]);
    let mut c = Cabinet::of(sealed(x));
    let holes = c.holes.clone();
    let sent = |c: &mut Cabinet| {
        let r = c.export();
        let f = c.file();
        let of = |k: &str| view(&f, &f["enclosure"][k])["outline"][0]["holes"].as_array().unwrap().len();
        let at = f["cut_outs"].as_array().unwrap().iter().map(|o| (o["face"].clone(), o["at"].clone(), o["shape"].clone())).collect::<Vec<_>>();
        (at, [of("plate"), of("door")], f, r["message"].as_str().unwrap().to_string())
    };
    let (at, left, f, _) = sent(&mut c);
    let given = all.clone().map(|o| (o["face"].clone(), o["at"].clone(), o["shape"].clone()));
    assert_eq!((at.len(), left), (3, [0, 0]));
    assert!(given.iter().all(|g| at.contains(g)), "{at:?}");
    assert!(f["cut_outs"].as_array().unwrap().iter().all(|o| o["agreed"].is_null()));
    // Moved 40 mm to the right, with a fixing hole beside it.
    c.holes[0].1[0] += 40.0;
    let above = |by: f64, wide: f64| (holes[0].0.clone(), [holes[0].1[0], holes[0].1[1], holes[0].1[2] + by], holes[0].2, json!(wide));
    c.holes.push(above(60.0, 9.0));
    let (at, left, _, _) = sent(&mut c);
    assert!(at.contains(&(json!("door-outside"), json!([140.0, 400.0]), json!({"round": 22.5}))), "{at:?}");
    assert_eq!(left, [0, 1]);
    // Two holes that may each be the one that was moved: neither is taken for it.
    c.holes.push(above(200.0, 22.5));
    let (at, left, _, message) = sent(&mut c);
    assert_eq!((at.len(), left), (2, [0, 3]));
    assert!(message.contains("1 cut-out of the door cannot be found in 3D"), "{message}");
}

/// Have the device `tag` located at `side` by hand.
pub(crate) fn locate(h: &mut Stand, tag: &str, side: &str) {
    execute(h, "goto", &json!({"device": tag}).to_string()).unwrap();
    execute(h, "location", &json!({"location": side}).to_string()).unwrap();
}

/// A part beside the enclosure is on the wall it is located at when it is put against it.
#[test]
fn a_device_located_on_a_wall_is_exported_as_seen_from_outside() {
    let mut c = Cabinet::of(with_devices(vec![unplaced(plate_device(1, [100.0, 600.0], SIZE, 0, false))]));
    locate(&mut c.stand, "-K1", "right-outside");
    // The side is 250 mm deep and the device's height is up it: 60 mm from front to back, 40 mm out of the wall.
    c.stand.shift("-K1", [-20.0, 0.0, 300.0]);
    let words = c.export()["message"].as_str().unwrap().to_string();
    assert!(!words.contains("well off"), "{words}");
    let f = c.file();
    let k1 = device(&f, "-K1");
    assert_eq!((&k1["placement"]["face"], &k1["front"], &k1["size"]), (&json!("right-outside"), &json!(40.0), &json!([60.0, 80.0, 40.0])));
    assert_eq!((&k1["placement"]["at"][1], &k1["placement"]["rail"]), (&json!(340.0), &Value::Null));
    assert_eq!(f["left_out"], json!([]));
}

/// A cabinet with something of each kind on its walls: through the left side, on a rail on the inside of the right one, and through a gland plate
/// under it, with a cut-out in each of what ECAD can have one in.
pub(crate) fn on_walls() -> Value {
    let mut x = example_value();
    let rail = |n: u32, face: &str, from: [f64; 2], length: f64| {
        let mut r = x["runs"][1].clone();
        (r["id"], r["face"], r["from"], r["length"]) = (json!(format!("pni-{n:032x}")), json!(face), json!(from), json!(length));
        r
    };
    let gland = fitted_plate(0x60, "gland", "bottom-outside", [300.0, 120.0], [200.0, 100.0]);
    let side = fitted_plate(0x61, "mounting", "left-inside", [120.0, 600.0], [200.0, 300.0]);
    let cut = |n: u32, face: &str, plate: &Value, at: [f64; 2], shape: Value| json!({"id": format!("pni-{n:032x}"), "enclosure": x["enclosure"]["id"], "face": face, "plate": plate, "at": at, "shape": shape, "note": null});
    let cuts = json!([
        cut(0x70, "left-outside", &Value::Null, [130.0, 200.0], json!({"round": 22.5})),
        cut(0x71, "bottom-outside", &gland["id"], [260.0, 130.0], json!({"round": 20.0})),
        cut(0x72, "top-inside", &Value::Null, [300.0, 90.0], json!({"rect": [60.0, 40.0]})),
        cut(0x73, "door-inside", &Value::Null, [100.0, 400.0], json!({"round": 30.0})),
        cut(0x74, "back-outside", &Value::Null, [500.0, 700.0], json!({"round": 12.0})),
    ]);
    let on_rail = |mut d: Value, rail: u32| {
        (d["placement"]["rail"], d["mounting"], d["behind"]) = (json!(format!("pni-{rail:032x}")), json!("rail"), Value::Null);
        d
    };
    let mut through = through_device(3, "bottom-outside", [260.0, 130.0], [30.0, 30.0, 50.0], 20.0);
    through["placement"]["plate"] = gland["id"].clone();
    let mut turned = through_device(1, "left-outside", [130.0, 200.0], [40.0, 80.0, 60.0], 35.0);
    turned["placement"]["turn"] = json!(90);
    let devices = json!([
        turned,
        on_rail(through_device(2, "right-inside", [120.0, 500.0], [40.0, 80.0, 60.0], 0.0), 0x45),
        through,
        plate_device(4, [100.0, 600.0], SIZE, 0, true),
        through_device(5, "door-outside", [200.0, 500.0], [40.0, 40.0, 70.0], 45.0),
        through_device(6, "back-outside", [100.0, 300.0], [40.0, 40.0, 70.0], 10.0),
    ]);
    let rails = [rail(0x45, "right-inside", [30.0, 500.0], 190.0), rail(0x46, "door-inside", [50.0, 300.0], 400.0)];
    x["runs"].as_array_mut().unwrap().extend(rails);
    (x["cut_outs"], x["fitted_plates"], x["devices"]) = (cuts, json!([gland, side]), devices);
    x
}

/// What comes back is where ECAD has it, on every wall: each place, turn and rail, how deep a device is and how much of it is in front.
#[test]
fn what_stands_on_a_wall_goes_back_as_it_came() {
    let x = on_walls();
    let mut c = Cabinet::of(sealed(x.clone()));
    let words = c.export()["message"].as_str().unwrap().to_string();
    assert!(words.contains("6 devices, 4 rails and trunking runs, 2 fitted plates and 5 cut-outs"), "{words}");
    assert!(!words.contains("well off") && !words.contains("cannot be found") && !words.contains("not exported"), "{words}");
    let f = c.file();
    assert_eq!(f["left_out"], json!([]));
    for d in x["devices"].as_array().unwrap() {
        let (tag, found) = (&d["tag"], device(&f, d["tag"].as_str().unwrap()));
        for key in ["face", "at", "turn"] {
            assert_eq!(found["placement"][key], d["placement"][key], "{tag} {key}");
        }
        assert_eq!((&found["size"], found["placement"]["rail"].is_null()), (&d["size"], d["placement"]["rail"].is_null()), "{tag}");
    }
    // Through its face, by what is not behind it; on a rail 7.5 mm deep, from the wall's outer side, which is 2 mm behind the inner one.
    let fronts = [1, 2, 3, 4, 5, 6].map(|n| device(&f, &format!("-K{n}"))["front"].clone());
    assert_eq!(fronts, [25.0, 69.5, 30.0, 67.5, 25.0, 60.0].map(|v| json!(v)));
    let run = |face: &str| f["runs"].as_array().unwrap().iter().find(|r| r["face"] == face).unwrap();
    assert_eq!((&run("right-inside")["from"], &run("right-inside")["axis"]), (&json!([30.0, 500.0]), &json!("horizontal")));
    assert_eq!(run("door-inside")["from"], json!([50.0, 300.0]));
    assert_eq!(device(&f, "-K2")["placement"]["rail"], run("right-inside")["id"]);
    // The door's front is 246 mm before the plate's.
    assert_eq!(f["enclosure"]["room"], json!(246.0));
    let plates: Vec<Value> = (x["fitted_plates"].as_array().unwrap().iter())
        .map(|p| {
            let mut p = p.clone();
            p["agreed"] = Value::Null;
            // The part as the 3D design has it, which knows no supplier.
            p["part"].as_object_mut().unwrap().remove("supplier_part_no");
            p
        })
        .collect();
    assert_eq!(f["fitted_plates"], json!(plates));
    let by_id = |c: &Value| (c["id"].as_str().unwrap().to_string(), [c["face"].clone(), c["at"].clone(), c["shape"].clone()]);
    let of = |v: &Value| v["cut_outs"].as_array().unwrap().iter().map(by_id).collect::<BTreeMap<_, _>>();
    assert_eq!(of(&f), of(&x));
    let views: Vec<&str> = f["enclosure"].as_object().unwrap().iter().filter(|(_, v)| v["view"].is_string()).map(|(k, _)| k.as_str()).collect();
    assert_eq!(views, ["door", "plate"], "no wall is drawn in the file");
}

/// Moved in 3D, each goes back with its new place: a cut-out with the plate it is in, and a plate to another wall.
#[test]
fn a_fitted_plate_is_followed_with_the_cut_out_in_it() {
    let x = on_walls();
    let mut c = Cabinet::of(sealed(x));
    c.stand.shift("Gland plate 1", [15.0, -10.0, 0.0]);
    let hole = c.holes.iter_mut().find(|h| h.0 == "Gland plate 1").unwrap();
    (hole.1[0], hole.1[1]) = (hole.1[0] + 15.0, hole.1[1] - 10.0);
    c.export();
    let f = c.file();
    // Up is towards the front on the outside of the bottom.
    assert_eq!(f["fitted_plates"][0]["at"], json!([315.0, 130.0]));
    let cut = f["cut_outs"].as_array().unwrap().iter().find(|o| o["id"].as_str().unwrap().ends_with("71")).unwrap();
    assert_eq!((&cut["face"], &cut["at"]), (&json!("bottom-outside"), &json!([275.0, 140.0])));
    // On a face it does not stand at, it is said, and with no part it is not in the file.
    locate(&mut c.stand, &format!("pni-{:032x}", 0x61), "right-inside");
    let words = c.export()["message"].as_str().unwrap().to_string();
    assert!(words.contains("well off that: Side mounting plate 1 (Right in)"), "{words}");
    press(&mut c, "unassign", &format!("pni-{:032x}", 0x61)).unwrap();
    let words = c.export()["message"].as_str().unwrap().to_string();
    assert!(words.contains("Side mounting plate 1 has no part assigned, so nothing is exported of it"), "{words}");
    assert_eq!(c.file()["fitted_plates"].as_array().unwrap().len(), 1);
}

/// With the wall whole one would see what is behind the hole, so only its outermost part is drawn.
#[test]
fn a_cut_out_that_is_gone_from_a_wall_is_said_by_the_wall() {
    let mut c = Cabinet::of(sealed(on_walls()));
    c.holes.retain(|h| h.0 != "Enclosure left");
    let words = c.export()["message"].as_str().unwrap().to_string();
    assert!(words.contains("1 cut-out of the left side cannot be found in 3D"), "{words}");
    press(&mut c, "unassign", "enclosure").unwrap();
    let words = c.export()["message"].as_str().unwrap().to_string();
    assert!(words.contains("1 cut-out of the left side is not exported") && words.contains("1 cut-out of the back is not exported"), "{words}");
}

/// Every command a run of `export` asks SolidCraft for, over a cabinet that needs all it can do.
pub(crate) fn commands_of_a_full_run() -> Vec<String> {
    let mut c = cabinet();
    // -K4 reaches from before the door to behind it, so it is cut there.
    let door = c.stand.corners("Door").0[1];
    c.stand.bodies.get_mut("-K4").unwrap().0[1] = door - 10.0;
    c.model("-K4");
    c.asked.clear();
    c.export();
    assert!(!c.cut.is_empty(), "-K4 is cut at the door");
    std::mem::take(&mut c.asked)
}

/// `d` with no place in ECAD: not in panel yet.
fn unplaced(mut d: Value) -> Value {
    d["placement"] = Value::Null;
    d
}

fn left_out(file: &Value) -> Vec<[&str; 2]> {
    file["left_out"].as_array().unwrap().iter().map(|l| ["name", "why"].map(|k| l[k].as_str().unwrap())).collect()
}

/// Three devices ECAD never placed: moved onto the plate, moved through the door and left beside the enclosure. The face in the file is the
/// location kept, and what stands well off it is named.
#[test]
fn the_face_of_a_device_is_its_location_and_one_that_stands_well_off_it_is_named() {
    let mut c = Cabinet::of(with_devices((1..=3).map(|n| unplaced(plate_device(n, [0.0, 0.0], SIZE, 0, false))).collect()));
    // A little into the plate, as real models are, and half in front of the door.
    let (front, door) = (c.stand.corners("Mounting plate").0[1], c.stand.corners("Door").1[1]);
    c.stand.stand_at("-K1", 100.0, 300.0, front + 1.5);
    c.stand.stand_at("-K2", 300.0, 400.0, door + 30.0);
    let words = c.export()["message"].as_str().unwrap().to_string();
    let f = c.file();
    let face = |f: &Value, tag: &str| device(f, tag)["placement"]["face"].clone();
    assert!(["-K1", "-K2", "-K3"].iter().all(|k| face(&f, k) == "plate") && left_out(&f).is_empty(), "{}", f["left_out"]);
    assert!(words.contains("stands well off that: -K2 (Plate), -K3 (Plate). Move it, or set its Location"), "{words}");
    locate(&mut c.stand, "-K2", "door-outside");
    let words = c.export()["message"].as_str().unwrap().to_string();
    let f = c.file();
    assert_eq!((face(&f, "-K1"), face(&f, "-K2")), (json!("plate"), json!("door-outside")));
    assert!(words.contains("well off that: -K3 (Plate)."), "{words}");
}

/// ECAD's rail is no rail of the door.
#[test]
fn a_device_moved_from_the_plate_to_the_door_is_exported_on_the_door_once_it_is_located_there() {
    let mut c = Cabinet::of(with_devices(vec![plate_device(1, [200.0, 300.0], SIZE, 0, true)]));
    let door = c.stand.corners("Door").1[1];
    c.stand.stand_at("-K1", 200.0, 300.0, door + 30.0);
    locate(&mut c.stand, "-K1", "door-outside");
    c.export();
    let k1 = device(&c.file(), "-K1").clone();
    assert_eq!((&k1["placement"]["face"], &k1["placement"]["rail"]), (&json!("door-outside"), &Value::Null));
}

/// A terminal strip made of one block's model placed three times is as wide as all of them, and a device kept inside
/// another is itself.
#[test]
fn every_placement_in_a_device_counts_and_a_device_inside_another_is_its_own() {
    let mut c = Cabinet::of(with_devices(vec![plate_device(1, [100.0, 300.0], SIZE, 0, false), door_device(2, [300.0, 500.0], SIZE)]));
    let first = c.stand.corners("-K1");
    c.stand.delete_bodies("-K1");
    c.stand.insert_model("-K1", "Block", first);
    let block = c.stand.at("Block");
    c.stand.components[block].placements.extend([(9901, [40.0, 0.0, 0.0]), (9902, [80.0, 0.0, 0.0])]);
    let door = c.stand.corners("Door").1[1];
    c.stand.stand_at("-K2", 300.0, 500.0, door + 30.0);
    let (strip, inner) = (c.stand.at("-K1"), c.stand.at("-K2"));
    c.stand.components[inner].parent = c.stand.components[strip].id;
    c.export();
    let f = c.file();
    assert_eq!(device(&f, "-K1")["size"], json!([120.0, 80.0, 60.0]));
    assert_eq!((&device(&f, "-K2")["size"], &device(&f, "-K2")["placement"]["face"]), (&json!([40.0, 80.0, 60.0]), &json!("door-outside")));
}

/// A maker's plate stands where the maker has it, and a stud on it does not bring it forward.
#[test]
fn a_plate_with_a_stud_is_measured_from_its_sheet() {
    let mut c = Cabinet::of(with_devices(vec![unplaced(plate_device(1, [0.0, 0.0], SIZE, 0, false))]));
    let (lo, hi) = c.stand.corners("Mounting plate");
    c.stand.delete_bodies("Mounting plate");
    c.stand.delete_bodies("Enclosure");
    let front = lo[1] - 40.0;
    c.stand.insert_model("Mounting plate", "Maker's plate", ([lo[0], front, lo[2]], [hi[0], hi[1] - 40.0, hi[2]]));
    c.stand.insert_model("Mounting plate", "Stud", ([10.0, front - 80.0, 10.0], [18.0, front, 18.0]));
    c.stand.stand_at("-K1", 100.0, 300.0, front);
    c.export();
    let k1 = device(&c.file(), "-K1").clone();
    assert_eq!((&k1["placement"]["face"], &k1["front"]), (&json!("plate"), &json!(60.0)));
}

/// A device ECAD has whose part was deleted, or has nothing in it, stands nowhere; the drawing says so and keeps it.
#[test]
fn a_device_with_no_part_or_an_empty_one_stands_nowhere() {
    let mut c = Cabinet::of(with_devices((1..=3).map(|n| plate_device(n, [100.0 * f64::from(n), 300.0], SIZE, 0, false)).collect()));
    c.stand.delete_component("-K1");
    c.stand.delete_bodies("-K2");
    let sent = c.export();
    let f = c.file();
    for tag in ["-K1", "-K2"] {
        assert_eq!(device(&f, tag)["placement"], Value::Null, "{tag}");
        assert!(sent["message"].as_str().unwrap().contains(tag), "{tag}: {sent}");
    }
    assert_eq!(device(&f, "-K3")["placement"]["face"], "plate");
}

/// Two projects of one title with the same panel waiting: each design exports its drawing back to the project it was imported
/// from, however the other one is listed and though its own subfolder was deleted since.
#[test]
fn a_drawing_goes_back_to_its_own_project_when_two_are_waiting() {
    let (one, two) = (of_project(ONE.1, Some("Pump")), of_project(TWO.1, Some("Pump")));
    let index = index_of(&[(TWO.0, &two), (ONE.0, &one)]);
    for picked in [ONE.0, TWO.0] {
        let mut c = Cabinet::holding(Stand::with_files(&[(ONE.0, &one), (TWO.0, &two), ("index.json", &index)]));
        build(&mut c.stand, &one);
        press(&mut c, "import-refresh", &format!("panel:{picked}")).unwrap();
        execute(&mut c, "auto-assign", "{}").unwrap();
        c.stand.from_ecad.remove(picked);
        let folder = picked.split_once('/').unwrap().0;
        assert_eq!(c.export()["files"], json!([format!("{folder}/+CP1.panel-drawing.json")]));
    }
}

#[test]
fn a_device_is_exported_with_its_cabinet_and_its_own_location() {
    let mut on_door = door_device(1, [300.0, 500.0], SIZE);
    on_door["location"] = door_location();
    let mut c = Cabinet::of(with_devices(vec![on_door]));
    c.export();
    let k1 = device(&c.file(), "-K1").clone();
    assert_eq!((&k1["enclosure"], &k1["location"]), (&example_value()["enclosure"]["id"], &door_location()));
}
