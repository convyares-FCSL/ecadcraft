//! The entry `send`: write how the panel stands in 3D now as the panel drawing file (`panel_drawing`), for ECADCraft.
//!
//! # Semantics
//! - Everything is measured as it is now: the plate and the door, each rail and trunking run, each device of the export, and the holes that
//!   are ECAD's cut-outs. What is left out is in the file by its name with why.
//! - A device has one place: on the plate or the door (`standing`), the one ECAD has it on when it reaches both, or else on the wall
//!   of the enclosure it is at. A run is on the plate or the door.
//! - A device that is a plain box is its rectangle. Any other part is drawn once and kept (`kept`): its view is sent again until its
//!   faces and edges have changed. Where that cannot be told, nothing is written and the form of `send-with` opens, which names the parts
//!   and asks.
//! - The import's 50 mm box for a device with no size is a stand-in: the file has its place, and neither a size nor a view.
//! - On the door only what stands in front of the door's face is drawn. A body behind it is left out and one that passes through is cut
//!   there.
//! - `ecad.drawn` on a part's component says how it is drawn, as the person chose: a device in detail unless it says `outline`, the plate and
//!   the door as an outline unless it says `detailed`.
//! - A run made by the import keeps the id it came with. Any other gets one worked out from the enclosure's id and its own place in the
//!   design's list, so it is the same at every send and a copy has another.
//! - The design is only read, and drawn from between a checkpoint and its restore (`studio`). New views are kept in it as one undo step;
//!   with none, it is not changed.
//!
//! Excludes: the views themselves (`part_view`, `picture`, `silhouette`) and what ECAD does with the file.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::design::{self, Body, Built, Design};
use crate::door::{self, Open};
use crate::entries::{self, GRANT, MADE_BY, Stood, count, granted, left_off};
use crate::exchange::{self, Face};
use crate::facing::{self, Flat, NOT_TURNED, Pose, Rotation, Side};
use crate::kept::{Found, Kept};
use crate::layout::Block;
use crate::outline;
use crate::panel_drawing::{self, lengths, rounded, text};
use crate::part_view::{Hole, Line, Mm, PartView, Region};
use crate::shape::{Counted, Same, Shape};
use crate::standing::{self, REACH_MM, Sheet};
use crate::studio::{Studio, Subject, Swing};
use crate::waiting::Place;
use crate::{Error, Host};

/// The entry that asks before it sends, and its parameters.
const ASKING: &str = "send-with";
const NOT_SURE: &str = "not_sure";
const FOLDER: &str = "folder";
/// The file each view passes through, in the project's subfolder.
const VIEW_FILE: &str = "part-view.svg";
/// How far, in millimetres, a body has to stand in front of the door to be drawn.
const IN_FRONT_MM: f64 = 1.0;
/// How far a part may stand clear of the outside of a wall it is on: far less than the room the import leaves beside the enclosure for
/// the devices that are not in the panel yet.
const WALL_MM: f64 = 3.0;
/// Room round a body that is cut, so the cut takes all behind the door.
const CUT_ROOM_MM: f64 = 5.0;
/// How far a hole's size, and one that was not moved, may be from the cut-out's.
const HOLE_MM: f64 = 0.05;
/// How far a rail's section may be from its profile's.
const SECTION_MM: f64 = 1.0;

/// What to do with a part that may have changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NotSure {
    Ask,
    Draw,
    Keep,
}

/// Where the views are drawn: the temporary drawing once there is one, and what it takes to make it.
struct Desk {
    studio: Option<Studio>,
    place: Place,
    folder: Option<&'static str>,
}

impl Desk {
    fn studio(&mut self, host: &mut dyn Host) -> Result<&mut Studio, Error> {
        let made = match self.studio.take() {
            Some(s) => s,
            None => Studio::open(host, self.place.beside(VIEW_FILE), self.folder)?,
        };
        Ok(self.studio.insert(made))
    }
}

/// One part with a view.
struct Part {
    /// What its view is kept under: a device's id or a face's word.
    key: String,
    /// What the person calls it.
    name: String,
    built: usize,
    pose: Pose,
    /// The door's front, for a part on the door: its place in the design's y.
    door: Option<f64>,
    /// The bodies drawn, by their place in the component's list.
    bodies: Vec<usize>,
    detailed: bool,
    /// A box that only marks the place: nothing is drawn of it.
    is_stand_in: bool,
}

/// One rail or trunking run.
struct Run {
    id: String,
    side: Side,
    flat: Flat,
    horizontal: bool,
    word: Option<String>,
    is_rail: bool,
    part_no: Option<String>,
}

/// Why a component is not placed, as the file says it.
struct LeftOut {
    name: String,
    why: &'static str,
    device: Option<String>,
}

pub(crate) fn old_import(what: &str) -> Error {
    Error::Unsupported(format!("{what}: export the panel again in ECADCraft and import it into a new design"))
}

fn is_square(r: &Rotation) -> bool {
    r.iter().flatten().all(|v| v.abs() < 1e-6 || (v.abs() - 1.0).abs() < 1e-6)
}

pub(crate) fn sizes<const N: usize>(v: &Value) -> Option<[f64; N]> {
    let all: Vec<f64> = v.as_array()?.iter().map(Value::as_f64).collect::<Option<_>>()?;
    all.try_into().ok()
}

/// `send` and `send-with`: write the panel drawing file.
///
/// # Errors
/// `unsupported` for a design with no imported panel, one imported as text or from an older export, one without its mounting plate, or with a door
/// that cannot be shut; `limit` past the file's own limits; whatever a command or the approved folder refuses.
pub(crate) fn send(host: &mut dyn Host, params: &Value) -> Result<Value, Error> {
    let not_sure = match params[NOT_SURE].as_str() {
        None | Some("") => NotSure::Ask,
        Some("draw") => NotSure::Draw,
        Some("keep") => NotSure::Keep,
        Some(_) => return Err(Error::invalid(NOT_SURE, "one of draw and keep")),
    };
    let folder = params[FOLDER].as_str().is_some_and(|s| !s.trim().is_empty()).then_some(FOLDER);
    let mut document = entries::document(host)?;
    let panel = Some(document["panel"].clone())
        .filter(Value::is_object)
        .ok_or_else(|| Error::Unsupported("this design holds no panel imported from ECAD: run the plugin's import entry first".into()))?;
    if panel["version"] != exchange::VERSION || !panel["project"].is_string() {
        return Err(old_import("this panel was imported by an older ECADCraft or ECAD Panel"));
    }
    let place = Place::kept(&panel["place"])
        .ok_or_else(|| old_import("this design does not say which project of the exchange folder it belongs to, so its drawing has nowhere to go"))?;
    host.progress(0.0, "Measuring the design");
    let mut design = design::read(host, outline::component_of(&document["outline"]))?;
    let opened = open_door(host, &design)?;
    let mut desk = Desk { studio: None, place, folder };
    if let Some(open) = opened {
        let studio = desk.studio(host)?;
        shut(host, studio, &mut design, &open)?;
    }
    let mut run = Sending { panel: &panel, design, kept: Kept::open(&document, folder.is_some()), notes: Vec::new(), left_out: Vec::new() };
    let found = run.find()?;
    let drawn = run.views(host, &found, not_sure, &mut desk);
    let asked = match drawn {
        Ok(asked) => asked,
        Err(e) => {
            if let Some(s) = desk.studio {
                s.give_up(host);
            }
            return Err(e);
        }
    };
    if let Some(s) = desk.studio {
        s.close(host)?;
    }
    let views = match asked {
        Views::Ask(parts) => return Ok(ask(host, &parts, params)),
        Views::Drawn(views) => views,
    };
    let file = run.file(&found, &views)?;
    let words = run.words(&found, &views, &file);
    let (text, fingerprint) = panel_drawing::sealed(&file, MADE_BY);
    if text.len() > panel_drawing::MAX_BYTES {
        return Err(Error::Limit(
            "the drawing is larger than ECADCraft reads (64 MiB): choose Outline for the heaviest devices in the panel ECAD Devices".into(),
        ));
    }
    if run.kept.close(host, &mut document)? {
        host.run("storage.set", &json!({"document": document}))?;
    }
    let mut files = Vec::new();
    for (i, part) in panel_drawing::parts(&text).into_iter().enumerate() {
        let name = desk.place.file(&panel_drawing::ending(i + 1));
        granted(host.write_file(GRANT, &name, part), "draw with the older Send drawing")?;
        files.push(name);
    }
    host.progress(1.0, "done");
    Ok(json!({
        "files": files,
        "fingerprint": fingerprint,
        "devices_placed": found.devices.len(),
        "views": file["views"].as_object().map_or(0, serde_json::Map::len),
        "views_drawn_now": views.drawn_now,
        "left_out": file["left_out"],
        "message": words,
    }))
}

/// Nothing is written: name the parts that may have changed and open the form that asks.
fn ask(host: &mut dyn Host, parts: &[(String, String)], params: &Value) -> Value {
    let names: Vec<&str> = parts.iter().map(|(n, _)| n.as_str()).collect();
    let names = names.join(", ");
    let mut values = json!({"parts": names, NOT_SURE: "draw"});
    if let Some(folder) = params[FOLDER].as_str() {
        values[FOLDER] = json!(folder);
    }
    // With no window there is no form and SolidCraft ends the run here, in words of its own to which it adds this.
    host.note(&format!(
        "it cannot be told whether {names} changed shape since the last drawing: call `{ASKING}` with `{NOT_SURE}` as `draw` or `keep`"
    ));
    let _ = host.open_form(ASKING, &values);
    json!({
        "files": [],
        "not_sure": names,
        "message": format!(
            "Nothing was sent yet: it cannot be told whether {names} changed shape since the last drawing ({}). Choose in the form: draw again, or keep the last drawing.",
            left_off(parts)
        ),
    })
}

/// How the door stands open, if it does.
fn open_door(host: &mut dyn Host, design: &Design) -> Result<Option<Open>, Error> {
    let Some(door) = design.built.iter().find(|c| c.role == "door" && !c.bodies.is_empty()) else { return Ok(None) };
    let parts: Vec<Block> = door.bodies.iter().map(|b| b.block.clone()).collect();
    let looks_shut = Sheet::of("door", &parts).block().is_some();
    let enclosure = design.built.iter().find(|c| c.role == "enclosure").and_then(Built::block);
    door::open(host, door, enclosure.as_ref(), looks_shut)
}

/// Shut the door for this run, with all that is on it.
fn shut(host: &mut dyn Host, studio: &Studio, design: &mut Design, open: &Open) -> Result<(), Error> {
    let on_it = |c: &Built| match c.role.as_str() {
        "door" | "door runs" | "door run" => true,
        "device" => c.block().is_some_and(|b| open.carries(&b)),
        _ => false,
    };
    let moved: Vec<usize> = design.built.iter().enumerate().filter(|(_, c)| on_it(c)).map(|(i, _)| i).collect();
    let paths: Vec<Vec<Value>> = moved.iter().filter_map(|i| design.built.get(*i)).map(|c| c.path.clone()).collect();
    // What lies in another moved part goes with it.
    let within = |path: &[Value]| paths.iter().any(|p| path.len() > p.len() && path.starts_with(p));
    let swings: Vec<Swing> = paths.iter().filter(|p| !within(p)).map(|p| Swing { path: p.clone(), about: open.hinge, angle: open.angle }).collect();
    let goes = |c: &Built| paths.iter().any(|p| c.path.starts_with(p));
    let bodies: Vec<String> = design.built.iter().filter(|c| goes(c)).flat_map(|c| &c.bodies).map(|b| b.counted.name.clone()).collect();
    let world = studio.swing(host, &swings, &bodies).map_err(|e| match e {
        Error::Command { reason, .. } => Error::Unsupported(format!(
            "the door stands open and SolidCraft does not let it be shut for the drawing ({reason}): shut it, then send again"
        )),
        other => other,
    })?;
    let (s, c) = open.angle.sin_cos();
    let turn: Rotation = [[c, s, 0.0], [-s, c, 0.0], [0.0, 0.0, 1.0]];
    for b in design.built.iter_mut().filter(|b| goes(b)) {
        b.measured(&world);
        b.rotation = facing::after(&turn, &b.rotation);
    }
    Ok(())
}

/// Where everything is.
struct Placed {
    plate: Block,
    door: Option<Block>,
    /// The enclosure's outer box, when it is in 3D.
    enclosure: Option<Block>,
    /// Those with a view: the plate, the door, then each device placed.
    parts: Vec<Part>,
    runs: Vec<Run>,
    stood: Vec<Stood>,
    /// The part of each device placed, by its id.
    devices: BTreeMap<String, usize>,
}

/// Each part's view.
struct Drawn {
    /// By the part's place in the list: the view and what it is.
    of: Vec<(PartView, &'static str)>,
    drawn_now: usize,
}

enum Views {
    Drawn(Drawn),
    /// The parts that may have changed, each with the bodies that cannot be read.
    Ask(Vec<(String, String)>),
}

struct Sending<'a> {
    panel: &'a Value,
    design: Design,
    kept: Kept,
    /// What else the person should know.
    notes: Vec<String>,
    left_out: Vec<LeftOut>,
}

fn role_blocks(built: &[Built], role: &str) -> Vec<Block> {
    built.iter().filter(|c| c.role == role).flat_map(|c| c.bodies.iter().map(|b| b.block.clone())).collect()
}

/// The plate and the door as they stand now.
pub(crate) fn sheets(built: &[Built]) -> (Sheet, Sheet) {
    let has_door = built.iter().any(|c| c.role == "door" && !c.bodies.is_empty());
    let door = if has_door { Sheet::of("door", &role_blocks(built, "door")) } else { Sheet::Absent };
    (Sheet::of("mounting plate", &role_blocks(built, "plate")), door)
}

/// One rail or trunking run in 3D, whether the import made it (`is_own`) or a person did.
pub(crate) struct RunIn3d<'a> {
    pub(crate) id: String,
    name: String,
    pub(crate) block: Block,
    pub(crate) holder: &'a Built,
    pub(crate) is_own: bool,
}

/// The rails and trunking of the enclosure `enclosure`: each component the import made for one, and each body or component a person put
/// beside those.
pub(crate) fn runs_in<'a>(enclosure: &str, built: &'a [Built]) -> Vec<RunIn3d<'a>> {
    let mut runs = Vec::new();
    let mut used: BTreeSet<String> = BTreeSet::new();
    let id_from = |of: &[&str]| {
        let hash = Sha256::digest([&[enclosure], of].concat().join("\n").as_bytes());
        format!("pni-{}", hash.iter().take(16).map(|b| format!("{b:02x}")).collect::<String>())
    };
    for c in built {
        match c.role.as_str() {
            "plate run" | "door run" => {
                let Some(b) = c.block() else { continue };
                let own = c.says.run.as_ref().filter(|(id, of)| *of == c.component && used.insert(id.clone())).map(|(id, _)| id.clone());
                // A component placed twice is two runs, told apart by the placement.
                let id = own.unwrap_or_else(|| {
                    let id = id_from(&["component", &c.component.to_string()]);
                    if used.insert(id.clone()) { id } else { id_from(&["placement", &json!(c.path).to_string()]) }
                });
                runs.push(RunIn3d { id, name: c.name.clone(), block: b, holder: c, is_own: true });
            }
            "plate runs" | "door runs" => {
                // A model placed here is one run whatever it is made of; a body drawn here is one by itself.
                let mut groups: BTreeMap<String, (String, Vec<&Body>)> = BTreeMap::new();
                for b in &c.bodies {
                    let key = b.path.get(c.path.len()).map_or_else(|| format!("body {}", b.name()), |o| format!("placement {o}"));
                    groups.entry(key).or_insert_with(|| (b.name().to_string(), Vec::new())).1.push(b);
                }
                let boxes: Vec<(String, String, Block)> = (groups.into_iter())
                    .filter_map(|(key, (name, of))| Some((key, name.clone(), Block::around(&name, of.iter().map(|b| &b.block))?)))
                    .collect();
                let within = |a: &Block, b: &Block| (0..3).all(|k| a.min[k] >= b.min[k] - 0.02 && a.max[k] <= b.max[k] + 0.02);
                for (i, (key, name, b)) in boxes.iter().enumerate() {
                    // A lid or a base inside another is a piece of that.
                    let piece = boxes.iter().enumerate().any(|(j, (_, _, o))| i != j && within(b, o) && (j < i || !within(o, b)));
                    if !piece {
                        let id = id_from(&[&c.component.to_string(), key]);
                        runs.push(RunIn3d { id, name: name.clone(), block: b.clone(), holder: c, is_own: false });
                    }
                }
            }
            _ => {}
        }
    }
    runs
}

pub(crate) fn side_of(face: Face) -> Side {
    match face {
        Face::Plate => Side::Plate,
        Face::Door => Side::Door,
    }
}

/// The wall of the enclosure that `b` is at: the nearest that it touches ([`WALL_MM`]), in front of whose face its middle lies.
fn wall_of(b: &Block, enclosure: &Block) -> Option<Side> {
    let clear = |side: Side| {
        let (part, wall) = (side.flat_box(b), side.flat_box(enclosure));
        let middle = part.centre();
        let within = (0..2).all(|k| middle[k] >= wall.min[k] && middle[k] <= wall.max[k]);
        let off = (part.min[2] - wall.max[2]).max(wall.max[2] - part.max[2]).max(0.0);
        (within && off <= WALL_MM).then_some((side, off))
    };
    [Side::Left, Side::Right, Side::Top, Side::Bottom].into_iter().filter_map(clear).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(s, _)| s)
}

/// The turn the part `c` stands at on `side`, given what the export says of its device, and its box there.
pub(crate) fn pose_of(c: &Built, side: Side, b: &Block, exported: &Value) -> Pose {
    let flat = side.flat_box(b);
    let base = c.says.base.unwrap_or(NOT_TURNED);
    let turned = facing::after(&c.rotation, &facing::back(&base));
    let Some(quarter) = side.quarter(&turned).filter(|_| is_square(&c.rotation)) else { return Pose { side, turn: 0, flat } };
    let first = if c.says.base.is_none() {
        c.says.turn
    } else {
        // A part linked by hand stood as ECAD had the device then, unless its box says that it was not turned yet.
        let was = c.says.turn;
        let [w, h, _] = Pose { side, turn: quarter, flat }.size();
        let off = |own: [f64; 3]| (w - own[0]).abs() + (h - own[1]).abs();
        let own = sizes::<3>(&exported["exported"]["size"]);
        if was % 180 == 90 && own.is_none_or(|o| off(o) <= off([o[1], o[0], o[2]])) { 0 } else { was }
    };
    Pose { side, turn: (quarter + first) % 360, flat }
}

/// The bodies of the face `c`, measured as `sheet`, that lie on it: what sticks out past its edges, such as a hinge, is not drawn.
fn on_sheet(c: &Built, sheet: &Block) -> Vec<usize> {
    let within = |b: &Block| [0, 2].iter().all(|k| b.min[*k] >= sheet.min[*k] - 0.05 && b.max[*k] <= sheet.max[*k] + 0.05);
    c.bodies.iter().enumerate().filter(|(_, b)| within(&b.block)).map(|(i, _)| i).collect()
}

impl Sending<'_> {
    fn leave(&mut self, name: &str, why: &'static str, device: Option<String>) {
        self.left_out.push(LeftOut { name: text(name).unwrap_or_else(|| "part".into()), why, device });
    }

    /// Where every part stands.
    fn find(&mut self) -> Result<Placed, Error> {
        let (plate, door) = sheets(&self.design.built);
        let has_door = door != Sheet::Absent;
        let stood = entries::stand(self.panel, &mut self.design.built, &plate, &door);
        let plate_box = plate.block().cloned().ok_or_else(|| {
            Error::Unsupported("the mounting plate is not in 3D, or does not lie flat across the front, and every place is measured from it: put its model in the component `Mounting plate`".into())
        })?;
        if let Sheet::Unknown(why) = &door {
            return Err(Error::Unsupported(format!("{why}, so nothing can be measured from it: put its model in the component `Door`")));
        }
        if !has_door && self.panel["door"].is_array() {
            self.notes.push("the door is not in 3D, so it is sent as having none".into());
        }
        let walls = role_blocks(&self.design.built, "enclosure");
        let area = |b: &Block| {
            let [x, y, z] = b.size();
            (x * z).max(x * y).max(y * z)
        };
        let largest = walls.iter().map(area).fold(0.0, f64::max);
        let enclosure = Block::around("enclosure", walls.iter().filter(|w| area(w) >= largest / 10.0));
        let mut found =
            Placed { plate: plate_box, door: door.block().cloned(), enclosure, parts: Vec::new(), runs: Vec::new(), stood, devices: BTreeMap::new() };
        for (role, side, block) in [("plate", Side::Plate, Some(found.plate.clone())), ("door", Side::Door, found.door.clone())] {
            let face = self.design.built.iter().enumerate().find(|(_, c)| c.role == role && !c.bodies.is_empty());
            let (Some((i, c)), Some(block)) = (face, block) else { continue };
            let pose = Pose { side, turn: 0, flat: side.flat_box(&block) };
            let detailed = c.says.drawn.as_deref() == Some("detailed");
            let name = if role == "plate" { "the mounting plate" } else { "the door" };
            found.parts.push(Part {
                key: role.into(),
                name: name.into(),
                built: i,
                pose,
                door: None,
                bodies: on_sheet(c, &block),
                detailed,
                is_stand_in: false,
            });
        }
        self.find_runs(&mut found, &plate, &door);
        self.find_devices(&mut found);
        for name in std::mem::take(&mut self.design.loose) {
            self.leave(&name, "no_device", None);
        }
        for (list, n) in [("devices", found.devices.len()), ("rails and trunking runs", found.runs.len()), ("parts left out", self.left_out.len())] {
            if n > panel_drawing::MAX_ITEMS {
                return Err(Error::Limit(format!("this design has {n} {list} and ECADCraft reads {} at most", panel_drawing::MAX_ITEMS)));
            }
        }
        Ok(found)
    }

    /// The rails and trunking ([`runs_in`]), each on its face or left out.
    fn find_runs(&mut self, found: &mut Placed, plate: &Sheet, door: &Sheet) {
        let enclosure = self.panel["enclosure"].as_str().unwrap_or_default();
        let mut off = Vec::new();
        for RunIn3d { id, name, block: b, holder: c, is_own } in runs_in(enclosure, &self.design.built) {
            let on = standing::faces_of(&b, plate, door);
            let Some(face) = on.ok().and_then(|f| f.iter().find(|f| c.role.starts_with(f.word())).or(f.first())).filter(|_| is_square(&c.rotation))
            else {
                off.push(name);
                continue;
            };
            let side = side_of(*face);
            let flat = side.flat_box(&b);
            let [w, h, depth] = flat.size();
            let (width, horizontal) = if w >= h { (h, true) } else { (w, false) };
            let near = |a: f64, b: f64| (a - b).abs() <= SECTION_MM;
            let by_section = [("ts35x7.5", 35.0, 7.5), ("ts35x15", 35.0, 15.0), ("ts15", 15.0, 5.5)];
            let section = by_section.iter().find(|(_, w, d)| near(width, *w) && near(depth, *d)).map(|(word, _, _)| (*word).to_string());
            let said = c.says.run_type.clone().filter(|_| is_own);
            let looks_like_rail = (near(width, 35.0) || near(width, 15.0)) && depth <= 16.0;
            let is_rail = said.as_ref().map_or(looks_like_rail, |w| w.starts_with("ts"));
            // The profile a rail was imported with holds only while its section does.
            let word = if is_rail { section } else { said };
            let part_no = c.manufacturer_part_no.clone().filter(|_| is_own);
            found.runs.push(Run { id, side, flat, horizontal, word, is_rail, part_no });
        }
        for name in off {
            self.leave(&name, "off_face", None);
        }
    }

    /// The devices of the export, each on its face or left out.
    fn find_devices(&mut self, found: &mut Placed) {
        let exported: BTreeMap<&str, &Value> =
            self.panel["devices"].as_array().into_iter().flatten().filter_map(|d| Some((d["id"].as_str()?, d))).collect();
        let mut out: Vec<(String, &'static str, Option<String>)> = Vec::new();
        for s in &found.stood {
            let carriers: Vec<&Built> =
                self.design.built.iter().filter(|c| c.role == "device" && c.device.as_deref() == Some(&s.id) && !c.bodies.is_empty()).collect();
            let Some(device) = exported.get(s.id.as_str()) else {
                out.extend(carriers.iter().map(|c| (c.name.clone(), "no_device", None)));
                continue;
            };
            if carriers.len() > 1 {
                out.push((s.name.clone(), "used_twice", Some(s.id.clone())));
            }
            let Some((i, c, b)) = s.component.and_then(|i| self.design.built.get(i).and_then(|c| Some((i, c, c.block()?)))) else { continue };
            let asked = device["exported"]["placement"]["face"].as_str();
            let on_face = s.faces.as_ref().ok().and_then(|f| f.iter().find(|f| Some(f.word()) == asked).or(f.first())).map(|f| side_of(*f));
            let on_wall = || found.enclosure.as_ref().and_then(|e| wall_of(&b, e));
            let Some(side) = on_face.or_else(on_wall) else {
                out.push((c.name.clone(), "off_face", Some(s.id.clone())));
                continue;
            };
            let front = found.door.as_ref().filter(|_| side == Side::Door).map(|d| d.min[1]);
            let seen = |b: &Body| front.is_none_or(|f| b.block.min[1] < f - IN_FRONT_MM);
            let bodies: Vec<usize> = c.bodies.iter().enumerate().filter(|(_, b)| seen(b)).map(|(i, _)| i).collect();
            let is_stand_in = c.is_stand_in();
            if bodies.is_empty() && !is_stand_in {
                out.push((c.name.clone(), "behind_door", Some(s.id.clone())));
                continue;
            }
            found.devices.insert(s.id.clone(), found.parts.len());
            found.parts.push(Part {
                key: s.id.clone(),
                name: s.name.clone(),
                built: i,
                pose: pose_of(c, side, &b, device),
                door: front,
                bodies,
                detailed: c.says.drawn.as_deref() != Some("outline"),
                is_stand_in,
            });
        }
        for (name, why, device) in out {
            self.leave(&name, why, device);
        }
    }

    /// Each part's view: kept, or drawn now.
    fn views(&mut self, host: &mut dyn Host, found: &Placed, not_sure: NotSure, desk: &mut Desk) -> Result<Views, Error> {
        // First what each part has, so that a question comes before any drawing.
        let mut keys: Vec<Option<String>> = Vec::new();
        // The parts to draw with their shapes, and each part of a shape that is there already with the one that has it.
        let mut todo: Vec<(usize, Shape)> = Vec::new();
        let mut alike: Vec<(usize, usize)> = Vec::new();
        let mut unsure: Vec<(String, String)> = Vec::new();
        let all = found.parts.len().max(1) as f32;
        for (i, p) in found.parts.iter().enumerate() {
            if host.cancelled() {
                return Err(Error::Cancelled);
            }
            host.progress(0.05 + 0.25 * i as f32 / all, &format!("Reading {}", p.name));
            if p.is_stand_in {
                keys.push(None);
                continue;
            }
            let bodies = self.bodies(p);
            if let [one] = bodies.as_slice()
                && one.is_block()
                && !self.is_cut_away(p)
            {
                keys.push(None);
                continue;
            }
            let counted: Vec<Counted> = bodies.iter().map(|b| b.counted.clone()).collect();
            let cut = p.door.filter(|f| bodies.iter().any(|b| b.block.max[1] > *f)).map(|f| p.pose.local([0.0, f, 0.0])[2]);
            let shape = Shape::read(host, &counted, p.pose.size(), cut, &|v| p.pose.local(v))?;
            let key = match self.kept.find(host, &p.key, &shape) {
                Found::Same(key) => Some(key),
                Found::NotSure(key, _) if not_sure == NotSure::Keep => Some(key),
                Found::NotSure(_, _) if not_sure == NotSure::Draw => None,
                Found::NotSure(_, bodies) => {
                    unsure.push((p.name.clone(), format!("too many faces to read in {}", bodies.join(", "))));
                    None
                }
                Found::Nothing => None,
            };
            if let Some(key) = &key {
                self.kept.uses(&p.key, key);
            } else if let Some((of, _)) = todo.iter().find(|(_, s)| shape.compare(s) == Same::Yes) {
                alike.push((i, *of));
            } else {
                todo.push((i, shape));
            }
            keys.push(key);
        }
        if !unsure.is_empty() {
            return Ok(Views::Ask(unsure));
        }
        let drawn_now = todo.len();
        self.draw(host, found, &mut keys, todo, desk)?;
        for (i, of) in alike {
            let key = keys.get(of).cloned().flatten();
            if let (Some(p), Some(key), Some(k)) = (found.parts.get(i), key, keys.get_mut(i)) {
                self.kept.uses(&p.key, &key);
                *k = Some(key);
            }
        }
        let mut of = Vec::new();
        for (p, key) in found.parts.iter().zip(&keys) {
            let (view, heavy) = match key {
                None => {
                    let [w, h, _] = p.pose.size();
                    let corners = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]];
                    let outline = Region { outer: Line::Path(corners.map(|c| (c, None)).to_vec()), holes: Vec::new() };
                    (PartView::of([w, h], &[outline], &[]).0, false)
                }
                Some(key) => {
                    let heavy = self.kept.is_heavy(key);
                    let view = self.kept.view(host, key).ok_or_else(|| Error::Other(format!("the drawing kept of {} cannot be read", p.name)))?;
                    (if p.detailed { view.clone() } else { view.plain() }, heavy)
                }
            };
            of.push((
                view,
                if !p.detailed {
                    "outline"
                } else if heavy {
                    "too_heavy"
                } else {
                    "detailed"
                },
            ));
        }
        let names: BTreeSet<String> = found.parts.iter().zip(&of).filter(|(p, _)| !p.is_stand_in).map(|(_, (v, _))| v.name()).collect();
        if names.len() > panel_drawing::MAX_VIEWS {
            return Err(Error::Limit(format!(
                "this panel has {} different parts to draw and ECADCraft reads {} at most",
                names.len(),
                panel_drawing::MAX_VIEWS
            )));
        }
        Ok(Views::Drawn(Drawn { of, drawn_now }))
    }

    fn bodies(&self, p: &Part) -> Vec<&Body> {
        self.design.built.get(p.built).into_iter().flat_map(|c| p.bodies.iter().filter_map(|i| c.bodies.get(*i))).collect()
    }

    /// Whether the one body drawn is not all there is of the part, so that its rectangle is not the part's.
    fn is_cut_away(&self, p: &Part) -> bool {
        self.design.built.get(p.built).is_none_or(|c| c.bodies.len() != p.bodies.len())
    }

    /// Draw the parts `todo`, each with its shape, and give each its key.
    fn draw(
        &mut self, host: &mut dyn Host, found: &Placed, keys: &mut [Option<String>], todo: Vec<(usize, Shape)>, desk: &mut Desk,
    ) -> Result<(), Error> {
        if todo.is_empty() {
            return Ok(());
        }
        // SolidCraft's own export makes no folder. This does, and it is written over when the run succeeds and dropped when it fails.
        granted(host.write_file(GRANT, &desk.place.file(&panel_drawing::ending(1)), b""), "draw with the older Send drawing")?;
        let at_work = desk.studio(host)?;
        let largest = todo.iter().filter_map(|(i, _)| found.parts.get(*i)).flat_map(|p| p.pose.flat.size()).fold(0.0, f64::max);
        at_work.sheet(host, largest)?;
        let all = todo.len() as f32;
        for (n, (i, shape)) in todo.into_iter().enumerate() {
            if host.cancelled() {
                return Err(Error::Cancelled);
            }
            let Some(p) = found.parts.get(i) else { continue };
            host.progress(0.3 + 0.65 * n as f32 / all, &format!("Drawing {}", p.name));
            let drawn = at_work.draw(host, &self.subject(p))?;
            if drawn.uncut {
                self.notes.push(format!("{} could not be cut at the door, so what is behind the door is drawn too", p.name));
            }
            if drawn.outline.is_empty() {
                self.notes.push(format!("SolidCraft could not give the outline of {}, so its box is drawn round it", p.name));
            }
            let [w, h, _] = p.pose.size();
            let (view, over) = PartView::of([w, h], &drawn.outline, drawn.lines.as_deref().unwrap_or_default());
            let key = self.kept.add(shape, view, over || drawn.lines.is_none());
            self.kept.uses(&p.key, &key);
            if let Some(k) = keys.get_mut(i) {
                *k = Some(key);
            }
        }
        Ok(())
    }

    /// What to draw of `p`.
    fn subject<'p>(&self, p: &'p Part) -> Subject<'p> {
        let bodies = self.bodies(p);
        let members: Vec<(usize, &Built)> = self.design.built.get(p.built).map(|c| (p.built, c)).into_iter().collect();
        let mut draws = entries::models(&self.design.built, &members);
        let left: Vec<Value> = (members.iter().flat_map(|(_, c)| c.bodies.iter().enumerate()))
            .filter(|(i, _)| !p.bodies.contains(i))
            .map(|(_, b)| json!({"body": b.name(), "path": b.path}))
            .collect();
        if !left.is_empty() {
            let mut hidden = draws["hide_bodies"].as_array().cloned().unwrap_or_default();
            hidden.extend(left);
            draws["hide_bodies"] = json!(hidden);
        }
        let around = Block::around("drawn", bodies.iter().map(|b| &b.block));
        let room = |b: &Block, front: f64| {
            let (mut min, mut max) = (b.min.map(|v| v - CUT_ROOM_MM), b.max.map(|v| v + CUT_ROOM_MM));
            min[1] = front;
            max[1] = b.max[1] + CUT_ROOM_MM;
            Block { name: b.name.clone(), min, max }
        };
        let cuts = p.door.into_iter().flat_map(|front| {
            let through = bodies.iter().filter(move |b| b.block.max[1] > front);
            through.map(move |b| room(&Block { name: b.counted.name.clone(), ..b.block.clone() }, front))
        });
        Subject {
            pose: &p.pose,
            draws,
            bodies: bodies.iter().map(|b| b.counted.name.clone()).collect(),
            flat: around.map_or(p.pose.flat, |b| p.pose.side.flat_box(&b)),
            cuts: cuts.collect(),
        }
    }

    /// The file, without its fingerprint and who made it.
    fn file(&mut self, found: &Placed, drawn: &Drawn) -> Result<Value, Error> {
        let views: Vec<(PartView, &'static str)> = drawn.of.clone();
        let mut named: BTreeMap<String, Value> = BTreeMap::new();
        let mut name_of = |v: &PartView| {
            let name = v.name();
            named.entry(name.clone()).or_insert_with(|| serde_json::to_value(v).unwrap_or_default());
            name
        };
        let mut cut_outs: Vec<Value> = Vec::new();
        let mut faces: BTreeMap<&str, Value> = BTreeMap::new();
        for (p, (view, _)) in found.parts.iter().zip(&views) {
            let word = p.key.as_str();
            if !matches!(word, "plate" | "door") {
                continue;
            }
            let (cuts, view) = self.cut_outs(word, view);
            cut_outs.extend(cuts);
            let [w, h, _] = p.pose.size();
            faces.insert(word, json!({"size": lengths(&[w, h]), "view": name_of(&view)}));
        }
        if let Some(on) = self.panel["cut_outs"].as_array().filter(|_| found.door.is_none()) {
            let lost = on.iter().filter(|c| made(c)["face"] == "door").count();
            if lost > 0 {
                self.notes.push(format!("{} of the door {} not sent", count(lost, "cut-out", "cut-outs"), if lost == 1 { "is" } else { "are" }));
            }
        }
        let origin = |side: Side| -> Option<Flat> {
            let of = match side {
                Side::Plate => Some(&found.plate),
                Side::Door => found.door.as_ref(),
                _ => found.enclosure.as_ref(),
            };
            of.map(|b| side.flat_box(b))
        };
        let at = |side: Side, p: Mm| origin(side).map(|o| lengths(&[p[0] - o.min[0], p[1] - o.min[1]]));
        let enclosure = &self.panel["enclosure"];
        let runs: Vec<Value> = found.runs.iter().map(|r| self.run(r, enclosure, &at)).collect();
        let mut devices = Vec::new();
        for d in self.panel["devices"].as_array().into_iter().flatten() {
            let Some(id) = d["id"].as_str() else { continue };
            let placed = found.devices.get(id).and_then(|i| Some((*i, found.parts.get(*i)?, views.get(*i)?)));
            let mut out = json!({
                "id": id,
                "enclosure": enclosure,
                "location": d["location"],
                "tag": d["tag"].as_str().and_then(text),
                "placement": null, "front": null, "size": null, "size_from": null, "drawn": null, "view": null,
                "exported_size": sizes::<3>(&d["exported"]["size"]).map(|s| lengths(&s)),
                "part": self.part(d, id),
                "agreed": agreed(d),
            });
            if let Some((_, p, (view, word))) = placed
                && let (Some(face), Some(c)) = (origin(p.pose.side), self.design.built.get(p.built))
            {
                let centre = p.pose.flat.centre();
                out["placement"] = json!({
                    "face": p.pose.side.word(), "at": at(p.pose.side, centre), "turn": p.pose.turn,
                    "rail": rail_of(p, &found.runs, d["exported"]["placement"]["rail"].as_str()),
                });
                if !p.is_stand_in {
                    out["front"] = json!(rounded(p.pose.flat.max[2] - face.max[2]));
                    out["size"] = lengths(&p.pose.size());
                    out["size_from"] = json!(if is_square(&c.rotation) { "measured" } else { "worked_out" });
                    out["drawn"] = json!(word);
                    out["view"] = json!(name_of(view));
                }
            }
            devices.push(out);
        }
        let outer = found.enclosure.as_ref().map(|b| b.size());
        let (size, size_from) = match outer {
            Some([w, d, h]) => (lengths(&[w, h, d]), "measured"),
            None => (sizes::<3>(&self.panel["size"]).map_or(Value::Null, |s| lengths(&s)), "worked_out"),
        };
        let left_out: Vec<Value> = self.left_out.iter().map(|l| json!({"name": l.name, "why": l.why, "device": l.device})).collect();
        Ok(json!({
            "format": panel_drawing::FORMAT,
            "version": panel_drawing::VERSION,
            "project": self.panel["project"],
            "built_from": self.panel["fingerprint"],
            "drawing_taken": self.panel["drawing_taken"],
            "enclosure": {
                "id": enclosure,
                "location": {"designation": self.panel["location"], "id": self.panel["location_id"]},
                "size": size,
                "size_from": size_from,
                "plate": faces.remove("plate"),
                "door": faces.remove("door"),
            },
            "runs": runs,
            "cut_outs": cut_outs,
            "devices": devices,
            "left_out": left_out,
            "views": named,
        }))
    }

    fn run(&self, r: &Run, enclosure: &Value, at: &dyn Fn(Side, Mm) -> Option<Value>) -> Value {
        let known = self.panel["runs"].as_array().into_iter().flatten().find(|k| k["id"] == r.id.as_str());
        let [w, h, depth] = r.flat.size();
        let [x, y] = r.flat.centre();
        let (length, width, from) = if r.horizontal { (w, h, [r.flat.min[0], y]) } else { (h, w, [x, r.flat.min[1]]) };
        let mut out = json!({
            "id": r.id,
            "enclosure": enclosure,
            "kind": if r.is_rail { "rail" } else { "trunking" },
            "face": r.side.word(),
            "from": at(r.side, from),
            "axis": if r.horizontal { "horizontal" } else { "vertical" },
            "length": rounded(length),
            "width": rounded(width),
            "depth": rounded(depth),
            "length_from": "measured",
            "part": part_as(known.map(|k| &k["part"]), r.part_no.as_deref()),
            "agreed": known.map(|k| &k["agreed"]).filter(|a| a.is_object()).map(|a| {
                json!({"face": a["face"], "from": sizes::<2>(&a["from"]).map(|f| lengths(&f)), "axis": a["axis"]})
            }),
        });
        out[if r.is_rail { "profile" } else { "style" }] = json!(r.word);
        out
    }

    /// The part a device is in 3D: the export's while its part number is, else the component's own number.
    fn part(&self, d: &Value, id: &str) -> Value {
        let built = self.design.built.iter().find(|c| c.device.as_deref() == Some(id) && !c.bodies.is_empty());
        let exported = &d["exported"];
        match built {
            Some(c) => part_as(Some(exported), c.manufacturer_part_no.as_deref()),
            None => part_as(Some(exported), exported["manufacturer_part_no"].as_str()),
        }
    }

    /// ECAD's cut-outs on the face `word`, and its view without them. One is where it was, or, moved, the only other hole of its shape.
    fn cut_outs(&mut self, word: &str, view: &PartView) -> (Vec<Value>, PartView) {
        let wanted: Vec<&Value> = self.panel["cut_outs"].as_array().into_iter().flatten().filter(|c| made(c)["face"] == word).collect();
        let mut free = view.holes();
        let fits = |h: &Hole, shape: &Value| match h {
            Hole::Round { diameter, .. } => shape["round"].as_f64().is_some_and(|d| (d - diameter).abs() <= HOLE_MM),
            Hole::Rect { size, .. } => sizes::<2>(&shape["rect"]).is_some_and(|s| (0..2).all(|k| (s[k] - size[k]).abs() <= HOLE_MM)),
        };
        let centre = |h: &Hole| match h {
            Hole::Round { centre, .. } | Hole::Rect { centre, .. } => *centre,
        };
        let mut taken: Vec<Option<Hole>> = vec![None; wanted.len()];
        for (c, t) in wanted.iter().zip(&mut taken) {
            let Some(at) = sizes::<2>(&made(c)["at"]) else { continue };
            let there = |h: &Hole| (0..2).all(|k| (centre(h)[k] - at[k]).abs() <= HOLE_MM);
            *t = free.iter().position(|h| fits(h, &c["shape"]) && there(h)).map(|i| free.remove(i));
        }
        for (i, c) in wanted.iter().enumerate() {
            let alike = wanted.iter().enumerate().filter(|(j, o)| taken.get(*j).is_some_and(Option::is_none) && o["shape"] == c["shape"]).count();
            let same: Vec<usize> = free.iter().enumerate().filter(|(_, h)| fits(h, &c["shape"])).map(|(i, _)| i).collect();
            if let ([one], 1, Some(t @ None)) = (same.as_slice(), alike, taken.get_mut(i)) {
                *t = Some(free.remove(*one));
            }
        }
        let mut out = Vec::new();
        let mut view = view.clone();
        let mut lost = 0;
        for (c, t) in wanted.iter().zip(taken) {
            let Some(h) = t else {
                lost += 1;
                continue;
            };
            view = view.without_hole(h);
            let shape = match h {
                Hole::Round { diameter, .. } => json!({"round": rounded(diameter)}),
                Hole::Rect { size, .. } => json!({"rect": lengths(&size)}),
            };
            let agreed = Some(&c["agreed"]).filter(|a| a.is_object());
            out.push(json!({
                "id": c["id"], "enclosure": self.panel["enclosure"], "face": word, "at": lengths(&centre(&h)), "shape": shape,
                "agreed": agreed.map(|a| json!({"face": a["face"], "at": sizes::<2>(&a["at"]).map(|a| lengths(&a))})),
            }));
        }
        if lost > 0 {
            self.notes.push(format!(
                "{} of the {word} cannot be found in 3D, so {} not sent",
                count(lost, "cut-out", "cut-outs"),
                if lost == 1 { "it is" } else { "they are" }
            ));
        }
        (out, view)
    }

    /// What the person is told.
    fn words(&self, found: &Placed, drawn: &Drawn, file: &Value) -> String {
        let location = self.panel["location"].as_str().unwrap_or("panel");
        let cut_outs = file["cut_outs"].as_array().map_or(0, Vec::len);
        let mut words = format!(
            "Sent panel {location} as it is in 3D: {}, {} and {}",
            count(found.devices.len(), "device", "devices"),
            count(found.runs.len(), "rail or trunking run", "rails and trunking runs"),
            count(cut_outs, "cut-out", "cut-outs")
        );
        words.push_str(&match drawn.drawn_now {
            0 => "; every view is the one sent before, as no shape changed".to_string(),
            n => format!("; {} drawn now", count(n, "view", "views")),
        });
        let why = |w: &str| match w {
            "no_device" => "is no device of this panel",
            "off_face" => "stands on no face of the enclosure",
            "used_twice" => "is in 3D more than once",
            _ => "has nothing in front of the door",
        };
        let mut off: Vec<(String, String)> = self.left_out.iter().map(|l| (l.name.clone(), why(l.why).to_string())).collect();
        let gone = found.stood.iter().filter(|s| s.component.is_none() && !self.left_out.iter().any(|l| l.device.as_deref() == Some(&s.id)));
        off.extend(gone.filter_map(|s| Some((s.name.clone(), s.faces.as_ref().err()?.clone()))));
        if !off.is_empty() {
            words.push_str(&format!("; not placed: {}", left_off(&off)));
        }
        let heavy: Vec<&str> = found.parts.iter().zip(&drawn.of).filter(|(_, (_, w))| *w == "too_heavy").map(|(p, _)| p.name.as_str()).collect();
        if !heavy.is_empty() {
            words.push_str(&format!(
                "; sent as an outline, as its lines are too many to read: {} (to have them, choose Send to ECADCraft with options in the Plugins menu and give the exchange folder)",
                heavy.join(", ")
            ));
        }
        let bare: Vec<&str> = found.parts.iter().filter(|p| p.is_stand_in).map(|p| p.name.as_str()).collect();
        if !bare.is_empty() {
            words.push_str(&format!("; sent by place only, as neither ECADCraft nor a model gives a size: {}", bare.join(", ")));
        }
        for n in &self.notes {
            words.push_str(&format!("; {n}"));
        }
        words.push_str(". In ECADCraft the command panelfrom3d takes it.");
        words
    }
}

/// `number` as a part, with its maker while that is the one `exported`.
fn part_as(exported: Option<&Value>, number: Option<&str>) -> Value {
    let number = number.and_then(text);
    let known = exported.filter(|e| e["manufacturer_part_no"].as_str().and_then(text) == number);
    json!({"manufacturer": known.and_then(|e| e["manufacturer"].as_str()).and_then(text), "manufacturer_part_no": number})
}

/// The place of a device that this design took from an export, if it did.
fn agreed(d: &Value) -> Option<Value> {
    let p = &d["agreed"];
    Some(json!({"face": p["face"].as_str()?, "at": lengths(&sizes::<2>(&p["at"])?), "turn": p["turn"].as_u64()?}))
}

/// The face and the place the cut-out `c` was made at in 3D: where it was agreed, unless it says another.
pub(crate) fn made(c: &Value) -> &Value {
    if c["made"].is_object() { &c["made"] } else { &c["agreed"] }
}

/// The rail the device stands on: one under its middle, with its back no further from it than the reach of a face; of several the one
/// the export has it on, else the nearest.
fn rail_of(p: &Part, runs: &[Run], exported: Option<&str>) -> Option<String> {
    let centre = p.pose.flat.centre();
    let under = runs.iter().filter(|r| r.is_rail && r.side == p.pose.side).filter_map(|r| {
        let (along, across) = if r.horizontal { (0, 1) } else { (1, 0) };
        let line = r.flat.centre()[across];
        let is_along = centre[along] >= r.flat.min[along] && centre[along] <= r.flat.max[along];
        let covers = line >= p.pose.flat.min[across] && line <= p.pose.flat.max[across];
        // On the door's inside a part stands out backwards.
        let clear = (p.pose.flat.min[2] - r.flat.max[2]).max(r.flat.min[2] - p.pose.flat.max[2]);
        (is_along && covers && clear <= REACH_MM).then_some((r, (line - centre[across]).abs()))
    });
    let under: Vec<(&Run, f64)> = under.collect();
    let own = under.iter().find(|(r, _)| Some(r.id.as_str()) == exported);
    own.or_else(|| under.iter().min_by(|a, b| a.1.total_cmp(&b.1))).map(|(r, _)| r.id.clone())
}
