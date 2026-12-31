//! The entry `export`: write how the panel stands in 3D now as the panel drawing file (`panel_drawing`), for ECADCraft.
//!
//! # Semantics
//! - Everything is measured as it is now: the plate and the door, each fitted plate, each rail and trunking run, each device of the export, and
//!   the holes that are ECAD's cut-outs. What is left out is in the file by its name with why.
//! - A device, a fitted plate, and each rail and trunking run, is on the face it is located at (`location`), wherever it stands. One that stands
//!   well off that face (`standing`) is exported all the same and named. What is located on a face that is not in 3D is left out.
//! - `front` is how far a device's foremost point stands from its face, towards whoever looks at that face.
//! - A device that is a plain box is its rectangle. Any other part is drawn once and kept (`kept`): its view is exported again until its
//!   faces and edges have changed. Where that cannot be told, nothing is written and the form of `export-with` opens, which names the parts
//!   and asks.
//! - A device on the plate or the door has an outline from the cabinet's left as well, of all of it as it stands. It is traced from its silhouette alone, with no
//!   drawing, and kept by the same rule; a plain box is its rectangle.
//! - On the outside of the door or a wall only what stands in front of that face is drawn. A body behind it is left out and one that passes
//!   through is cut there.
//! - A cut-out of ECAD is looked for in the fitted plate it is in, when that is assigned, and else in the mounting plate, the door or the wall. Of
//!   a wall only the outermost [`SLICE_MM`] are drawn for that, as the wall behind it would show through the hole; what is drawn is not exported.
//! - `ecad.drawn` on a part's component says how it is drawn, as the person chose: a device in detail unless it says `outline`, the plate and
//!   the door as an outline unless it says `detailed`.
//! - The rails and trunking are what the components assigned as them hold (`rails`). Each gets an id worked out from the enclosure's id and its
//!   own place in the design's list, so it is the same at every export and a copy has another.
//! - Without a mounting plate assigned nothing can be measured, and nothing is exported. Nor is it of a cabinet that does not look to the front
//!   (`front`), or when rails, trunking or a fitted plate have no body: they are named.
//! - The design is only read, and drawn from between a checkpoint and its restore (`studio`). New views are kept in it as one undo step;
//!   with none, it is not changed.
//!
//! Excludes: the views themselves (`part_view`, `picture`, `silhouette`) and what ECAD does with the file.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use crate::block::Block;
use crate::design::{self, Body, Built, Design};
use crate::door::{self, Open};
use crate::entries::{GRANT, MADE_BY, count, granted};

use crate::facing::{self, Flat, NOT_TURNED, Pose, Rotation, Side};
use crate::front;
use crate::kept::{Found, Kept, Seen};
use crate::location::{self, Locations};
use crate::panel_drawing::{self, lengths, rounded, text};
use crate::part_view::{Hole, Line, Mm, PartView, Region};
use crate::rails::{self, Run, is_square};
use crate::record;
use crate::role::Role;
use crate::shape::{Counted, Same, Shape};
use crate::sheet::{Sheet, Sheets, around_large};
use crate::standing;
use crate::stood::{self, Stood, left_off};
use crate::studio::{self, Studio, Subject, Swing};
use crate::waiting::Place;
use crate::{Error, Host};

/// The entry that asks before it exports, and its parameters.
const ASKING: &str = "export-with";
const NOT_SURE: &str = "not_sure";
const FOLDER: &str = "folder";
/// The file each view passes through, in the project's subfolder.
const VIEW_FILE: &str = "part-view.svg";
/// How far, in millimetres, a body has to stand in front of the door or a wall to be drawn on the outside of it.
const IN_FRONT_MM: f64 = 1.0;
/// How much of a wall is drawn to find the holes in it: less than any wall is thick.
const SLICE_MM: f64 = 0.5;

/// Room round a body that is cut, so the cut takes all behind the face.
const CUT_ROOM_MM: f64 = 5.0;
/// How far a hole's size, and one that was not moved, may be from the cut-out's.
const HOLE_MM: f64 = 0.05;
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

/// Whose cut-outs a part is looked for.
#[derive(Debug, Clone, PartialEq)]
enum HolesOf {
    /// Those in the mounting plate, the door or a wall, by its outside.
    Face(Side),
    /// Those in the fitted plate with this id.
    FittedPlate(String),
}

/// One part with a view.
struct Part {
    /// What its view is kept under: a device's or a fitted plate's id, or a face's word.
    key: String,
    /// What the person calls it.
    name: String,
    built: usize,
    pose: Pose,
    /// How far out its face is, for a part of which only what stands in front of that is drawn.
    cut: Option<f64>,
    /// `None` for a device.
    holes_of: Option<HolesOf>,
    /// The bodies drawn, by their place in the component's list.
    bodies: Vec<usize>,
    detailed: bool,
}

impl Part {
    /// Whether it has an outline from the cabinet's left: a device on the plate or the door.
    fn has_side(&self) -> bool {
        self.holes_of.is_none() && (self.pose.side == Side::Plate || self.pose.side.is_door())
    }
}

/// The view of a plain box.
fn rectangle([w, h]: Mm) -> PartView {
    let corners = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]];
    let outline = Region { outer: Line::Path(corners.map(|c| (c, None)).to_vec()), holes: Vec::new() };
    PartView::of([w, h], &[outline], &[]).0
}

/// Why a component is not placed, as the file says it.
struct LeftOut {
    name: String,
    why: &'static str,
    device: Option<String>,
    /// Why, for the person, where the file's word does not say it.
    words: Option<&'static str>,
}

pub(crate) fn sizes<const N: usize>(v: &Value) -> Option<[f64; N]> {
    let all: Vec<f64> = v.as_array()?.iter().map(Value::as_f64).collect::<Option<_>>()?;
    all.try_into().ok()
}

/// `export` and `export-with`: write the panel drawing file.
///
/// # Errors
/// `unsupported` for a design with no imported panel, one imported as text or by an older plugin, one without its mounting plate, or with a door
/// that cannot be shut; `limit` past the file's own limits; whatever a command or the approved folder refuses.
pub(crate) fn export(host: &mut dyn Host, params: &Value) -> Result<Value, Error> {
    let not_sure = match params[NOT_SURE].as_str() {
        None | Some("") => NotSure::Ask,
        Some("draw") => NotSure::Draw,
        Some("keep") => NotSure::Keep,
        Some(_) => return Err(Error::invalid(NOT_SURE, "one of draw and keep")),
    };
    let folder = params[FOLDER].as_str().is_some_and(|s| !s.trim().is_empty()).then_some(FOLDER);
    let mut document = record::document(host)?;
    let panel = record::panel(&document)?;
    let place = Place::kept(&panel["place"]).ok_or_else(|| {
        Error::Unsupported(
            "this panel was imported as text, so its drawing has no place to go: import it from the exchange folder, which changes nothing you assigned, and export again"
                .into(),
        )
    })?;
    host.progress(0.0, "Measuring the design");
    let mut design = design::read(host, panel["enclosure"].as_str().unwrap_or_default(), &Locations::of(&document))?;
    check_bodies(&panel, &design.built)?;
    if let Some(why) = front::turned_away(&design.built) {
        return Err(Error::Unsupported(format!("nothing was exported, as {why}. Then press Export again")));
    }
    let opened = open_door(host, &design)?;
    let mut desk = Desk { studio: None, place, folder };
    if let Some(open) = &opened {
        let studio = desk.studio(host)?;
        shut(host, studio, &mut design, open)?;
    }
    let sheets = Sheets::of(&design.built);
    let room = sheets.room().filter(|_| opened.is_none());
    let mut run =
        Exporting { panel: &panel, design, sheets, room, kept: Kept::open(&document, folder.is_some()), notes: Vec::new(), left_out: Vec::new() };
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
        return Err(Error::Limit("the drawing is larger than ECADCraft reads (64 MiB): choose Outline for the heaviest devices".into()));
    }
    if run.kept.close(host, &mut document)? {
        host.run("storage.set", &json!({"document": document}))?;
    }
    let mut files = Vec::new();
    for (i, part) in panel_drawing::parts(&text).into_iter().enumerate() {
        let name = desk.place.file(&panel_drawing::ending(i + 1));
        granted(host.write_file(GRANT, &name, part), None)?;
        files.push(name);
    }
    host.progress(1.0, "done");
    Ok(json!({
        "files": files,
        "fingerprint": fingerprint,
        "devices_placed": found.devices.len(),
        "views": file["views"].as_object().map_or(0, serde_json::Map::len),
        "views_drawn_now": views.drawn_now,
        "outlines_drawn_now": views.outlined_now,
        "left_out": file["left_out"],
        "message": words,
    }))
}

/// Refuse rails, trunking and a fitted plate of `panel` that have no body: whoever assigned them meant to export them, and a file without them
/// would have ECADCraft take its own off.
fn check_bodies(panel: &Value, built: &[Built]) -> Result<(), Error> {
    let name_of = |c: &Built| match c.role {
        Role::Rails | Role::Trunking => Some(c.role.name()),
        Role::FittedPlate => record::fitted_plates(panel).find(|p| p["id"].as_str() == c.device.as_deref()).and_then(|p| p["name"].as_str()),
        Role::Plate | Role::Door | Role::Enclosure | Role::Device => None,
    };
    let empty: Vec<String> = (built.iter().filter(|c| c.bodies.is_empty()))
        .filter_map(|c| {
            let name = name_of(c)?;
            Some(if name == c.name { format!("`{name}`") } else { format!("`{}` (assigned as {name})", c.name) })
        })
        .collect();
    if empty.is_empty() {
        return Ok(());
    }
    let (verb, it) = (if empty.len() == 1 { "has" } else { "have" }, crate::links::it(empty.len()));
    Err(Error::Unsupported(format!(
        "nothing was exported, as {} {verb} no body in 3D: put a body in {it}, or click the row in Devices and press Assign/Unassign to take {it} off, then export again",
        empty.join(", ")
    )))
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
            "Nothing was exported yet: it cannot be told whether {names} changed shape since the last drawing ({}). Choose in the form: draw again, or keep the last drawing.",
            left_off(parts)
        ),
    })
}

/// How the door stands open, if it does.
pub(crate) fn open_door(host: &mut dyn Host, design: &Design) -> Result<Option<Open>, Error> {
    let Some(door) = design.built.iter().find(|c| c.role == Role::Door && !c.bodies.is_empty()) else { return Ok(None) };
    let parts: Vec<Block> = door.bodies.iter().map(|b| b.block.clone()).collect();
    let looks_shut = Sheet::of("door", &parts).block().is_some();
    let enclosure = design.built.iter().find(|c| c.role == Role::Enclosure).and_then(Built::block);
    door::open(host, door, enclosure.as_ref(), looks_shut)
}

/// Shut the door for this run, with all that is located on it.
fn shut(host: &mut dyn Host, studio: &Studio, design: &mut Design, open: &Open) -> Result<(), Error> {
    let on_it = |c: &Built| match c.role {
        Role::Door => true,
        Role::Device | Role::Rails | Role::Trunking | Role::FittedPlate => c.location.side.is_door(),
        Role::Plate | Role::Enclosure => false,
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
            "the door stands open and SolidCraft does not let it be shut for the drawing ({reason}): shut it, then export again"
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

/// One fitted plate as it stands.
struct Fitted {
    /// Its id, and its use in ECAD.
    id: String,
    usage: Value,
    name: String,
    side: Side,
    /// The box round its large bodies, in the design and on its face.
    block: Block,
    flat: Flat,
    part: Value,
}

/// Where everything is.
struct Placed {
    /// Those with a view: the plate, the door, each device placed, then the fitted plates and the walls that ECAD's cut-outs are looked for in.
    parts: Vec<Part>,
    runs: Vec<Run>,
    fitted: Vec<Fitted>,
    stood: Vec<Stood>,
    /// The part of each device placed, by its id.
    devices: BTreeMap<String, usize>,
}

/// Each part's view.
struct Drawn {
    /// By the part's place in the list: the view and what it is.
    of: Vec<(PartView, &'static str)>,
    drawn_now: usize,
    /// The outline from the left of each device that has one, by the part's place in the list.
    from_left: BTreeMap<usize, PartView>,
    outlined_now: usize,
    /// Whether a view is one that was exported before.
    has_kept: bool,
}

/// One view of each part: kept already, or to draw.
struct Wanted {
    seen: Seen,
    /// The key of each part's, by the part's place in the list.
    keys: BTreeMap<usize, String>,
    /// The parts to draw with their shapes, and each part of a shape that is there already with the one that has it.
    todo: Vec<(usize, Shape)>,
    alike: Vec<(usize, usize)>,
}

impl Wanted {
    fn new(seen: Seen) -> Wanted {
        Wanted { seen, keys: BTreeMap::new(), todo: Vec::new(), alike: Vec::new() }
    }

    /// Look for the view of part `i`, `part` by its key, which is of `shape`. The bodies that cannot be compared, when that has to be asked.
    fn look(&mut self, host: &mut dyn Host, kept: &mut Kept, (i, part): (usize, &str), shape: Shape, not_sure: NotSure) -> Option<Vec<String>> {
        let mut asked = None;
        let key = match kept.find(host, self.seen, part, &shape) {
            Found::Same(key) => Some(key),
            Found::NotSure(key, _) if not_sure == NotSure::Keep => Some(key),
            Found::NotSure(_, _) if not_sure == NotSure::Draw => None,
            Found::NotSure(_, bodies) => {
                asked = Some(bodies);
                None
            }
            Found::Nothing => None,
        };
        if let Some(key) = key {
            self.uses(kept, i, part, key);
        } else if let Some((of, _)) = self.todo.iter().find(|(_, s)| shape.compare(s) == Same::Yes) {
            self.alike.push((i, *of));
        } else {
            self.todo.push((i, shape));
        }
        asked
    }

    fn uses(&mut self, kept: &mut Kept, i: usize, part: &str, key: String) {
        kept.uses(self.seen, part, &key);
        self.keys.insert(i, key);
    }

    /// Give the parts alike the view of the one that was drawn.
    fn share(&mut self, kept: &mut Kept, parts: &[Part]) {
        for (i, of) in std::mem::take(&mut self.alike) {
            if let (Some(p), Some(key)) = (parts.get(i), self.keys.get(&of).cloned()) {
                self.uses(kept, i, &p.key, key);
            }
        }
    }
}

enum Views {
    Drawn(Drawn),
    /// The parts that may have changed, each with the bodies that cannot be read.
    Ask(Vec<(String, String)>),
}

struct Exporting<'a> {
    panel: &'a Value,
    design: Design,
    sheets: Sheets,
    /// From the front of the plate to that of the door. Where an open door is when shut is known to a few millimetres only, so then it is `None`.
    room: Option<f64>,
    kept: Kept,
    /// What else the person should know.
    notes: Vec<String>,
    left_out: Vec<LeftOut>,
}

/// Why what is located on `side` is not placed, when that is not in 3D.
fn not_there(side: Side) -> &'static str {
    match side {
        Side::Plate => "is located on the mounting plate and none is assigned",
        side if side.is_door() => "is located on the door and no door is assigned",
        _ => "is located on a wall and no enclosure is assigned",
    }
}

/// What a sentence calls the plate, the door or the wall whose outside is `side`.
fn of_cabinet(side: Side) -> &'static str {
    match side.outside() {
        Side::Plate => "plate",
        Side::DoorOutside | Side::DoorInside => "door",
        Side::LeftOutside | Side::LeftInside => "left side",
        Side::RightOutside | Side::RightInside => "right side",
        Side::TopOutside | Side::TopInside => "top",
        Side::BottomOutside | Side::BottomInside => "bottom",
        Side::BackOutside => "back",
    }
}

/// The turn the part `c` stands at on `side`, given what the export says of its device, and its box there.
fn pose_of(c: &Built, side: Side, b: &Block, exported: &Value) -> Pose {
    let flat = side.flat_box(b);
    let base = c.says.base.unwrap_or(NOT_TURNED);
    let turned = facing::after(&c.rotation, &facing::back(&base));
    let Some(quarter) = side.quarter(&turned).filter(|_| is_square(&c.rotation)) else { return Pose { side, turn: 0, flat } };
    // It stood as ECAD had the device when it was assigned, unless its box is nearer the device's size the other way round.
    let was = c.says.turn;
    let [w, h, _] = Pose { side, turn: quarter, flat }.size();
    let off = |own: [f64; 3]| (w - own[0]).abs() + (h - own[1]).abs();
    let own = sizes::<3>(&exported["exported"]["size"]);
    let nearer = own.map(|o| off([o[1], o[0], o[2]]).total_cmp(&off(o)));
    let first = match (was % 180 == 90, nearer) {
        (true, Some(Ordering::Greater)) => 0,
        (false, Some(Ordering::Less)) => was + 90,
        _ => was,
    };
    Pose { side, turn: (quarter + first) % 360, flat }
}

/// The bodies of `c`, which is measured as `sheet` on `side`, that lie on it: what sticks out past its edges, such as a hinge, is not drawn.
fn on_sheet(c: &Built, side: Side, sheet: &Flat) -> Vec<usize> {
    let within = |b: &Block| {
        let b = side.flat_box(b);
        (0..2).all(|k| b.min[k] >= sheet.min[k] - 0.05 && b.max[k] <= sheet.max[k] + 0.05)
    };
    c.bodies.iter().enumerate().filter(|(_, b)| within(&b.block)).map(|(i, _)| i).collect()
}

impl Exporting<'_> {
    fn leave(&mut self, name: &str, why: &'static str, device: Option<String>, words: Option<&'static str>) {
        self.left_out.push(LeftOut { name: text(name).unwrap_or_else(|| "part".into()), why, device, words });
    }

    /// Where every part stands.
    fn find(&mut self) -> Result<Placed, Error> {
        let stood = stood::stand(self.panel, &self.design.built);
        if self.sheets.plate.block().is_none() {
            return Err(Error::Unsupported(if self.design.built.iter().any(|c| c.role == Role::Plate && !c.bodies.is_empty()) {
                "the part assigned as Mounting plate does not lie flat across the front, and every place is measured from it: assign the right part, or turn the whole cabinet with Move so that SolidCraft's view Front shows its door"
                    .into()
            } else {
                "the mounting plate is not assigned, and every place is measured from it: select it in 3D, click Mounting plate in Devices and press Assign/Unassign".into()
            }));
        }
        if let Sheet::Unknown(why) = &self.sheets.door {
            return Err(Error::Unsupported(format!("{why}, so nothing can be measured from it: assign the right part as Door")));
        }
        if self.sheets.door == Sheet::Absent && self.panel["has_door"] == true {
            self.notes.push("no door is assigned, so the panel is exported as having none".into());
        }
        let mut found = Placed { parts: Vec::new(), runs: Vec::new(), fitted: Vec::new(), stood, devices: BTreeMap::new() };
        for (role, side) in [(Role::Plate, Side::Plate), (Role::Door, Side::DoorOutside)] {
            let face = self.design.built.iter().enumerate().find(|(_, c)| c.role == role && !c.bodies.is_empty());
            let (Some((i, c)), Some(block)) = (face, self.sheets.face(side)) else { continue };
            let pose = Pose { side, turn: 0, flat: side.flat_box(block) };
            let detailed = c.says.drawn.as_deref() == Some("detailed");
            let name = if role == Role::Plate { "the mounting plate" } else { "the door" };
            let bodies = on_sheet(c, side, &pose.flat);
            let holes_of = Some(HolesOf::Face(side));
            found.parts.push(Part { key: role.word().into(), name: name.into(), built: i, pose, cut: None, holes_of, bodies, detailed });
        }
        self.find_runs(&mut found);
        self.find_devices(&mut found);
        self.find_fitted(&mut found);
        self.find_walls(&mut found);
        self.name_well_off(&found);
        if found.runs.is_empty() {
            self.notes.push("no rails or trunking are assigned: to export them, select their components, click Rails or Trunking in Devices and press Assign/Unassign".into());
        }
        for name in std::mem::take(&mut self.design.loose) {
            self.leave(&name, "no_device", None, None);
        }
        for (list, n) in [("devices", found.devices.len()), ("rails and trunking runs", found.runs.len()), ("parts left out", self.left_out.len())] {
            if n > panel_drawing::MAX_ITEMS {
                return Err(Error::Limit(format!("this design has {n} {list} and ECADCraft reads {} at most", panel_drawing::MAX_ITEMS)));
            }
        }
        Ok(found)
    }

    /// The rails and trunking (`rails`), each on its face or left out.
    fn find_runs(&mut self, found: &mut Placed) {
        let enclosure = self.panel["enclosure"].as_str().unwrap_or_default();
        for r in rails::runs_in(enclosure, &self.design.built) {
            match self.sheets.face(r.side) {
                Some(_) if r.is_square => found.runs.push(r),
                Some(_) => self.leave(&r.called, "off_face", None, Some("does not stand square")),
                None => self.leave(&r.called, "off_face", None, Some(not_there(r.side))),
            }
        }
    }

    /// The fitted plates of the export, each on its face or left out, and each as a part when ECAD has cut-outs in it.
    fn find_fitted(&mut self, found: &mut Placed) {
        let panel = self.panel;
        let mut without: Vec<&str> = Vec::new();
        for p in record::fitted_plates(panel) {
            let (Some(id), Some(name)) = (p["id"].as_str(), p["name"].as_str()) else { continue };
            let is_it = |c: &Built| c.role == Role::FittedPlate && c.device.as_deref() == Some(id) && !c.bodies.is_empty();
            let of: Vec<(usize, &Built)> = self.design.built.iter().enumerate().filter(|(_, c)| is_it(c)).collect();
            let (i, c) = match of.as_slice() {
                [] => {
                    without.push(name);
                    continue;
                }
                [one] => *one,
                _ => {
                    self.leave(name, "off_face", None, Some("is in 3D more than once"));
                    continue;
                }
            };
            let side = c.location.side;
            let blocks: Vec<Block> = c.bodies.iter().map(|b| b.block.clone()).collect();
            let block = around_large(name, &blocks, 0.5).filter(|_| is_square(&c.rotation));
            let why = if self.sheets.face(side).is_none() { not_there(side) } else { "does not stand square" };
            let Some(block) = block.filter(|_| self.sheets.face(side).is_some()) else {
                self.leave(name, "off_face", None, Some(why));
                continue;
            };
            let flat = side.flat_box(&block);
            let holes_of = Some(HolesOf::FittedPlate(id.to_string()));
            if record::cut_outs(panel).any(|cut| cut["plate"] == id) {
                let pose = Pose { side, turn: 0, flat };
                let bodies = on_sheet(c, side, &flat);
                found.parts.push(Part { key: id.into(), name: name.into(), built: i, pose, cut: None, holes_of, bodies, detailed: false });
            }
            let part = part_as(Some(&p["exported"]), c.manufacturer_part_no.as_deref());
            found.fitted.push(Fitted { id: id.into(), usage: p["use"].clone(), name: name.into(), side, block, flat, part });
        }
        if !without.is_empty() {
            let verb = if without.len() == 1 { "has" } else { "have" };
            self.notes.push(format!("{} {verb} no part assigned, so nothing is exported of {}", without.join(", "), crate::links::it(without.len())));
        }
    }

    /// The walls that ECAD has cut-outs in, each as a part of which only the outermost is drawn.
    fn find_walls(&mut self, found: &mut Placed) {
        let Some(all) = self.sheets.enclosure.clone() else { return };
        let Some((i, c)) = self.design.built.iter().enumerate().find(|(_, c)| c.role == Role::Enclosure && !c.bodies.is_empty()) else { return };
        for side in Side::ALL.into_iter().filter(|s| s.is_outside() && !s.is_door()) {
            let holes_of = HolesOf::Face(side);
            if !record::cut_outs(self.panel).any(|cut| self.holes_of(cut, found).as_ref() == Some(&holes_of)) {
                continue;
            }
            let pose = Pose { side, turn: 0, flat: side.flat_box(&all) };
            let cut = side.plane(&all) - SLICE_MM;
            let bodies = c.bodies.iter().enumerate().filter(|(_, b)| side.flat_box(&b.block).max[2] > cut + 0.01).map(|(i, _)| i).collect();
            let name = format!("the enclosure's {}", of_cabinet(side));
            found.parts.push(Part {
                key: side.word().into(),
                name,
                built: i,
                pose,
                cut: Some(cut),
                holes_of: Some(holes_of),
                bodies,
                detailed: false,
            });
        }
    }

    /// What the cut-out `cut` of the record is a hole in.
    fn holes_of(&self, cut: &Value, found: &Placed) -> Option<HolesOf> {
        let in_plate = cut["plate"].as_str().filter(|id| found.fitted.iter().any(|f| f.id == *id));
        let face = || cut["face"].as_str().and_then(Side::of_word).map(|side| HolesOf::Face(side.outside()));
        in_plate.map(|id| HolesOf::FittedPlate(id.to_string())).or_else(face)
    }

    /// Name what stands well off the face it is located at.
    fn name_well_off(&mut self, found: &Placed) {
        let is_off = |b: &Block, side: Side| standing::is_well_off(b, side, &self.sheets);
        let of = |name: &str, side: Side| format!("{name} ({})", location::name(side));
        let devices = found.devices.values().filter_map(|i| {
            let p = found.parts.get(*i)?;
            let b = self.design.built.get(p.built)?.block()?;
            is_off(&b, p.pose.side).then(|| of(&p.name, p.pose.side))
        });
        let runs = found.runs.iter().filter(|r| is_off(&r.block, r.side)).map(|r| of(&format!("`{}`", r.called), r.side));
        let fitted = found.fitted.iter().filter(|f| is_off(&f.block, f.side)).map(|f| of(&f.name, f.side));
        let mut off: Vec<String> = devices.chain(runs).chain(fitted).collect();
        if !off.is_empty() {
            off.sort_by(|a, b| crate::links::in_order(a, b));
            self.notes
                .push(format!("exported where it is located, though it stands well off that: {}. Move it, or set its Location", off.join(", ")));
        }
    }

    /// The devices of the export, each on its face or left out.
    fn find_devices(&mut self, found: &mut Placed) {
        let exported: BTreeMap<&str, &Value> =
            self.panel["devices"].as_array().into_iter().flatten().filter_map(|d| Some((d["id"].as_str()?, d))).collect();
        let mut out: Vec<(String, &'static str, Option<String>, Option<&'static str>)> = Vec::new();
        for s in &found.stood {
            let carriers: Vec<&Built> =
                self.design.built.iter().filter(|c| c.role == Role::Device && c.device.as_deref() == Some(&s.id) && !c.bodies.is_empty()).collect();
            let Some(device) = exported.get(s.id.as_str()) else {
                out.extend(carriers.iter().map(|c| (c.name.clone(), "no_device", None, None)));
                continue;
            };
            if carriers.len() > 1 {
                out.push((s.name.clone(), "used_twice", Some(s.id.clone()), None));
            }
            let Some((i, c, b)) = s.component.as_ref().ok().and_then(|i| self.design.built.get(*i).and_then(|c| Some((*i, c, c.block()?)))) else {
                continue;
            };
            let side = c.location.side;
            let Some(face) = self.sheets.face(side) else {
                out.push((s.name.clone(), "off_face", Some(s.id.clone()), Some(not_there(side))));
                continue;
            };
            let cut = side.is_outside().then(|| side.plane(face));
            let seen = |b: &Body| cut.is_none_or(|f| side.flat_box(&b.block).max[2] > f + IN_FRONT_MM);
            let bodies: Vec<usize> = c.bodies.iter().enumerate().filter(|(_, b)| seen(b)).map(|(i, _)| i).collect();
            if bodies.is_empty() {
                out.push((c.name.clone(), "behind_door", Some(s.id.clone()), None));
                continue;
            }
            found.devices.insert(s.id.clone(), found.parts.len());
            found.parts.push(Part {
                key: s.id.clone(),
                name: s.name.clone(),
                built: i,
                pose: pose_of(c, side, &b, device),
                cut,
                holes_of: None,
                bodies,
                detailed: c.says.drawn.as_deref() != Some("outline"),
            });
        }
        for (name, why, device, words) in out {
            self.leave(&name, why, device, words);
        }
    }

    /// Each part's view: kept, or drawn now.
    fn views(&mut self, host: &mut dyn Host, found: &Placed, not_sure: NotSure, desk: &mut Desk) -> Result<Views, Error> {
        // First what each part has, so that a question comes before any drawing.
        let (mut fronts, mut sides) = (Wanted::new(Seen::Front), Wanted::new(Seen::FromLeft));
        let mut unsure: Vec<(String, String)> = Vec::new();
        let all = found.parts.len().max(1) as f32;
        for (i, p) in found.parts.iter().enumerate() {
            if host.cancelled() {
                return Err(Error::Cancelled);
            }
            host.progress(0.05 + 0.25 * i as f32 / all, &format!("Reading {}", p.name));
            let bodies = self.bodies(p);
            if let [one] = bodies.as_slice()
                && one.is_block()
                && !self.is_cut_away(p)
            {
                continue;
            }
            let counted: Vec<Counted> = bodies.iter().map(|b| b.counted.clone()).collect();
            let cut = p.cut.filter(|f| bodies.iter().any(|b| p.pose.side.flat_box(&b.block).min[2] < *f)).map(|f| p.pose.flat.max[2] - f);
            let shape = Shape::read(host, &counted, p.pose.size(), cut, &|v| p.pose.local(v))?;
            let side = if p.has_side() { Some(self.shape_from_left(host, p, &shape)?) } else { None };
            let mut asked = fronts.look(host, &mut self.kept, (i, &p.key), shape, not_sure);
            if let Some(side) = side {
                let of_side = sides.look(host, &mut self.kept, (i, &p.key), side, not_sure);
                asked = asked.or(of_side);
            }
            if let Some(bodies) = asked {
                unsure.push((p.name.clone(), format!("too many faces to read in {}", bodies.join(", "))));
            }
        }
        if !unsure.is_empty() {
            return Ok(Views::Ask(unsure));
        }
        let has_kept = !fronts.keys.is_empty() || !sides.keys.is_empty();
        let drawn_now = fronts.todo.len();
        self.draw(host, found, &mut fronts, desk)?;
        fronts.share(&mut self.kept, &found.parts);
        let outlined_now = self.outline(host, found, &mut sides)?;
        sides.share(&mut self.kept, &found.parts);
        let mut of = Vec::new();
        for (i, p) in found.parts.iter().enumerate() {
            let (view, heavy) = match fronts.keys.get(&i) {
                None => {
                    let [w, h, _] = p.pose.size();
                    (rectangle([w, h]), false)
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
        let mut names: BTreeSet<String> = of.iter().map(|(v, _)| v.name()).collect();
        if names.len() > panel_drawing::MAX_VIEWS {
            return Err(Error::Limit(format!(
                "this panel has {} different parts to draw and ECADCraft reads {} at most",
                names.len(),
                panel_drawing::MAX_VIEWS
            )));
        }
        let mut from_left = BTreeMap::new();
        for (i, p) in found.parts.iter().enumerate().filter(|(_, p)| p.has_side()) {
            let view = match sides.keys.get(&i) {
                Some(key) => self.kept.view(host, key).cloned(),
                // A plain box of its own; else SolidCraft could not say what it covers.
                None if !fronts.keys.contains_key(&i) => {
                    let [d, h, _] = p.pose.from_left().size();
                    Some(rectangle([d, h]))
                }
                None => None,
            };
            from_left.extend(view.map(|v| (i, v)));
        }
        names.extend(from_left.values().map(PartView::name));
        if names.len() > panel_drawing::MAX_VIEWS {
            self.notes.push("this panel has too many different parts for outlines from the side too, so none is exported".into());
            from_left.clear();
        }
        Ok(Views::Drawn(Drawn { of, drawn_now, from_left, outlined_now, has_kept }))
    }

    /// The shape of all of `p` as it stands, seen from the left, given that of what is drawn of it from the front.
    fn shape_from_left(&self, host: &mut dyn Host, p: &Part, front: &Shape) -> Result<Shape, Error> {
        let (shape, side) = (front.clone().from_left(&p.pose), p.pose.from_left());
        let all = self.design.built.get(p.built).into_iter().flat_map(|c| c.bodies.iter().enumerate());
        let others: Vec<Counted> = all.filter(|(i, _)| !p.bodies.contains(i)).map(|(_, b)| b.counted.clone()).collect();
        if others.is_empty() {
            return Ok(shape);
        }
        Ok(shape.with(Shape::read(host, &others, side.size(), None, &|v| side.local(v))?))
    }

    /// Trace the outlines `sides` still needs, and how many that were.
    fn outline(&mut self, host: &mut dyn Host, found: &Placed, sides: &mut Wanted) -> Result<usize, Error> {
        let mut traced = 0;
        for (i, shape) in std::mem::take(&mut sides.todo) {
            if host.cancelled() {
                return Err(Error::Cancelled);
            }
            let Some(p) = found.parts.get(i) else { continue };
            host.progress(0.96, &format!("Drawing {} from the side", p.name));
            let bodies: Vec<String> = self.design.built.get(p.built).into_iter().flat_map(|c| &c.bodies).map(|b| b.counted.name.clone()).collect();
            let side = p.pose.from_left();
            let outline = studio::outline(host, &bodies, &side, &side.flat, &[])?;
            if outline.is_empty() {
                self.notes.push(format!("SolidCraft could not give the outline of {} from the side, so ECADCraft shows its box there", p.name));
                continue;
            }
            let [d, h, _] = side.size();
            let key = self.kept.add(Seen::FromLeft, shape, PartView::of([d, h], &outline, &[]).0, false);
            sides.uses(&mut self.kept, i, &p.key, key);
            traced += 1;
        }
        Ok(traced)
    }

    fn bodies(&self, p: &Part) -> Vec<&Body> {
        self.design.built.get(p.built).into_iter().flat_map(|c| p.bodies.iter().filter_map(|i| c.bodies.get(*i))).collect()
    }

    /// Whether the one body drawn is not all there is of the part, so that its rectangle is not the part's.
    fn is_cut_away(&self, p: &Part) -> bool {
        self.design.built.get(p.built).is_none_or(|c| c.bodies.len() != p.bodies.len())
    }

    /// Draw the parts `fronts` still needs.
    fn draw(&mut self, host: &mut dyn Host, found: &Placed, fronts: &mut Wanted, desk: &mut Desk) -> Result<(), Error> {
        let todo = std::mem::take(&mut fronts.todo);
        if todo.is_empty() {
            return Ok(());
        }
        // SolidCraft's own export makes no folder. This does, and it is written over when the run succeeds and dropped when it fails.
        granted(host.write_file(GRANT, &desk.place.file(&panel_drawing::ending(1)), b""), None)?;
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
                self.notes.push(format!("{} could not be cut at its face, so what is behind the face is drawn too", p.name));
            }
            if drawn.outline.is_empty() {
                self.notes.push(format!("SolidCraft could not give the outline of {}, so its box is drawn round it", p.name));
            }
            let [w, h, _] = p.pose.size();
            let (view, over) = PartView::of([w, h], &drawn.outline, drawn.lines.as_deref().unwrap_or_default());
            let key = self.kept.add(Seen::Front, shape, view, over || drawn.lines.is_none());
            fronts.uses(&mut self.kept, i, &p.key, key);
        }
        Ok(())
    }

    /// What to draw of `p`.
    fn subject<'p>(&self, p: &'p Part) -> Subject<'p> {
        let bodies = self.bodies(p);
        let of = self.design.built.get(p.built);
        let mut draws = of.map_or(Value::Null, |c| stood::drawn_of(&self.design.built, c));
        let left: Vec<Value> = (of.into_iter().flat_map(|c| c.bodies.iter().enumerate()))
            .filter(|(i, _)| !p.bodies.contains(i))
            .map(|(_, b)| json!({"body": b.name(), "path": b.path}))
            .collect();
        if !left.is_empty() {
            draws["hide_bodies"] = json!(left);
        }
        let around = Block::around("drawn", bodies.iter().map(|b| &b.block));
        // All of a body that is behind the face, as a box square to the design.
        let side = p.pose.side;
        let behind = |b: &Body, face: f64| {
            let flat = side.flat_box(&b.block);
            let (low, mut high) = (flat.min.map(|v| v - CUT_ROOM_MM), flat.max.map(|v| v + CUT_ROOM_MM));
            high[2] = face;
            let (a, z) = (side.in_design(low), side.in_design(high));
            Block { name: b.counted.name.clone(), min: [0, 1, 2].map(|k| a[k].min(z[k])), max: [0, 1, 2].map(|k| a[k].max(z[k])) }
        };
        let cuts = p.cut.into_iter().flat_map(|face| {
            let through = bodies.iter().filter(move |b| side.flat_box(&b.block).min[2] < face);
            through.map(move |b| behind(b, face))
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
            let Some(holes_of) = &p.holes_of else { continue };
            let (cuts, view) = self.cut_outs(p, holes_of, view, found);
            cut_outs.extend(cuts);
            let [w, h, _] = p.pose.size();
            if let HolesOf::Face(Side::Plate | Side::DoorOutside) = holes_of {
                faces.insert(p.key.as_str(), json!({"size": lengths(&[w, h]), "view": name_of(&view)}));
            }
        }
        // Those in something that is not in 3D.
        for side in Side::ALL.into_iter().filter(|s| s.outside() == *s) {
            let whose = Some(HolesOf::Face(side));
            let is_there = found.parts.iter().any(|p| p.holes_of == whose);
            let lost = record::cut_outs(self.panel).filter(|c| !is_there && self.holes_of(c, found) == whose).count();
            if lost > 0 {
                let (what, verb) = (count(lost, "cut-out", "cut-outs"), if lost == 1 { "is" } else { "are" });
                self.notes.push(format!("{what} of the {} {verb} not exported", of_cabinet(side)));
            }
        }
        let origin = |side: Side| -> Option<Flat> { self.sheets.face(side).map(|b| side.flat_box(b)) };
        let at = |side: Side, p: Mm| origin(side).map(|o| lengths(&[p[0] - o.min[0], p[1] - o.min[1]]));
        let enclosure = &self.panel["enclosure"];
        let runs: Vec<Value> = found.runs.iter().map(|r| run_json(r, enclosure, &at)).collect();
        let fitted = |f: &Fitted| {
            let [w, h, _] = f.flat.size();
            json!({
                "id": f.id, "enclosure": enclosure, "use": f.usage, "face": f.side.word(), "at": at(f.side, f.flat.centre()), "size": lengths(&[w, h]),
                "part": f.part, "agreed": null,
            })
        };
        let fitted_plates: Vec<Value> = found.fitted.iter().map(fitted).collect();
        let mut devices = Vec::new();
        for d in self.panel["devices"].as_array().into_iter().flatten() {
            let Some(id) = d["id"].as_str() else { continue };
            let placed = found.devices.get(id).and_then(|i| Some((*i, found.parts.get(*i)?, views.get(*i)?)));
            let mut out = json!({
                "id": id,
                "enclosure": enclosure,
                "location": d["location"],
                "tag": d["tag"].as_str().and_then(text),
                "placement": null, "front": null, "size": null, "size_from": null, "drawn": null, "view": null, "from_left": null,
                "exported_size": sizes::<3>(&d["exported"]["size"]).map(|s| lengths(&s)),
                "part": self.part(d, id),
                "agreed": agreed(d),
            });
            if let Some((i, p, (view, word))) = placed
                && let (Some(face), Some(c)) = (self.sheets.face(p.pose.side), self.design.built.get(p.built))
            {
                let centre = p.pose.flat.centre();
                out["placement"] = json!({
                    "face": p.pose.side.word(), "at": at(p.pose.side, centre), "turn": p.pose.turn,
                    "rail": rail_of(p, &found.runs, d["exported"]["placement"]["rail"].as_str()),
                });
                out["front"] = json!(rounded(p.pose.flat.max[2] - p.pose.side.plane(face)));
                out["size"] = lengths(&p.pose.size());
                out["size_from"] = json!(if is_square(&c.rotation) { "measured" } else { "worked_out" });
                out["drawn"] = json!(word);
                out["view"] = json!(name_of(view));
                out["from_left"] = json!(drawn.from_left.get(&i).map(&mut name_of));
            }
            devices.push(out);
        }
        let outer = self.sheets.enclosure.as_ref().map(|b| b.size());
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
                "room": self.room.map(rounded),
                "plate": faces.remove("plate"),
                "door": faces.remove("door"),
            },
            "runs": runs,
            "cut_outs": cut_outs,
            "fitted_plates": fitted_plates,
            "devices": devices,
            "left_out": left_out,
            "views": named,
        }))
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

    /// ECAD's cut-outs in the part `p`, which are those of `whose`, and its view without them. One is where it was, or, moved, the only other hole
    /// of its shape.
    fn cut_outs(&mut self, p: &Part, whose: &HolesOf, view: &PartView, found: &Placed) -> (Vec<Value>, PartView) {
        let panel = self.panel;
        let wanted: Vec<&Value> = record::cut_outs(panel).filter(|c| self.holes_of(c, found).as_ref() == Some(whose)).collect();
        // The face it is exported on: ECAD's, unless the plate it is in went to another.
        let face_of = |c: &Value| c["face"].as_str().and_then(Side::of_word).filter(|s| s.outside() == p.pose.side.outside()).unwrap_or(p.pose.side);
        let corner = |side: Side| self.sheets.face(side).map(|b| side.flat_box(b).min);
        // From a place on `side` to one in the part's view, and back.
        let in_view = |side: Side, at: Mm| {
            let from = corner(side)?;
            let [x, y, _] = p.pose.side.flat(side.in_design([from[0] + at[0], from[1] + at[1], 0.0]));
            Some([x - p.pose.flat.min[0], y - p.pose.flat.min[1]])
        };
        let on_face = |side: Side, at: Mm| {
            let to = corner(side)?;
            let [x, y, _] = side.flat(p.pose.side.in_design([p.pose.flat.min[0] + at[0], p.pose.flat.min[1] + at[1], 0.0]));
            Some([x - to[0], y - to[1]])
        };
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
            let Some(at) = sizes::<2>(&c["at"]).and_then(|at| in_view(face_of(c), at)) else { continue };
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
            let face = face_of(c);
            let Some((h, at)) = t.and_then(|h| Some((h, on_face(face, centre(&h))?))) else {
                lost += 1;
                continue;
            };
            view = view.without_hole(h);
            let shape = match h {
                Hole::Round { diameter, .. } => json!({"round": rounded(diameter)}),
                Hole::Rect { size, .. } => json!({"rect": lengths(&size)}),
            };
            out.push(json!({
                "id": c["id"], "enclosure": self.panel["enclosure"], "face": face.word(), "at": lengths(&at), "shape": shape,
                "agreed": null,
            }));
        }
        if lost > 0 {
            let of = match whose {
                HolesOf::Face(side) => format!("the {}", of_cabinet(*side)),
                HolesOf::FittedPlate(_) => p.name.clone(),
            };
            self.notes.push(format!(
                "{} of {of} cannot be found in 3D, so {} not exported",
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
        let fitted = found.fitted.len();
        let mut words = format!(
            "Exported panel {location} as it is in 3D: {}, {}{} and {}",
            count(found.devices.len(), "device", "devices"),
            count(found.runs.len(), "rail or trunking run", "rails and trunking runs"),
            if fitted == 0 { String::new() } else { format!(", {}", count(fitted, "fitted plate", "fitted plates")) },
            count(cut_outs, "cut-out", "cut-outs")
        );
        let outlines = count(drawn.outlined_now, "outline from the side", "outlines from the side");
        words.push_str(&match (drawn.drawn_now, drawn.outlined_now) {
            (0, 0) if drawn.has_kept => "; every view is the one exported before, as no shape changed".to_string(),
            (0, 0) => "; every part is a plain box, so no view had to be drawn".to_string(),
            (n, 0) => format!("; {} drawn now", count(n, "view", "views")),
            (0, _) if !drawn.has_kept => format!("; {outlines} drawn now"),
            (0, _) => format!("; {outlines} drawn now, and every other view is the one exported before"),
            (n, _) => format!("; {} and {outlines} drawn now", count(n, "view", "views")),
        });
        let why = |w: &str| match w {
            "no_device" => "has no device of this panel assigned",
            "used_twice" => "is in 3D more than once",
            _ => "has nothing in front of the face it is located on",
        };
        let mut off: Vec<(String, String)> = self.left_out.iter().map(|l| (l.name.clone(), l.words.unwrap_or(why(l.why)).to_string())).collect();
        let gone = found.stood.iter().filter(|s| s.component.is_err() && !self.left_out.iter().any(|l| l.device.as_deref() == Some(&s.id)));
        off.extend(gone.filter_map(|s| Some((s.name.clone(), s.component.as_ref().err()?.clone()))));
        if !off.is_empty() {
            words.push_str(&format!("; not placed: {}", left_off(&off)));
        }
        let heavy: Vec<&str> = found.parts.iter().zip(&drawn.of).filter(|(_, (_, w))| *w == "too_heavy").map(|(p, _)| p.name.as_str()).collect();
        if !heavy.is_empty() {
            words.push_str(&format!(
                "; exported as an outline, as its lines are too many to read: {} (to have them, choose Export to ECADCraft with options in the Plugins menu and give the exchange folder)",
                heavy.join(", ")
            ));
        }
        for n in &self.notes {
            words.push_str(&format!("; {n}"));
        }
        words.push_str(". In ECADCraft, press Update from 3D.");
        words
    }
}

/// `number` as a part, with its maker while that is the one `exported`.
fn part_as(exported: Option<&Value>, number: Option<&str>) -> Value {
    let number = number.and_then(text);
    let known = exported.filter(|e| e["manufacturer_part_no"].as_str().and_then(text) == number);
    json!({"manufacturer": known.and_then(|e| e["manufacturer"].as_str()).and_then(text), "manufacturer_part_no": number})
}

/// ECAD's place for a device, while 3D has taken that one.
fn agreed(d: &Value) -> Option<Value> {
    let p = &d["agreed"];
    Some(json!({"face": p["face"].as_str()?, "at": lengths(&sizes::<2>(&p["at"])?), "turn": p["turn"].as_u64()?}))
}

/// One run as the file has it.
fn run_json(r: &Run, enclosure: &Value, at: &dyn Fn(Side, Mm) -> Option<Value>) -> Value {
    let [length, width, depth] = r.sizes();
    let [x, y] = r.flat.centre();
    let from = if r.horizontal { [r.flat.min[0], y] } else { [x, r.flat.min[1]] };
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
        "part": part_as(None, None),
        "agreed": null,
    });
    out[if r.is_rail { "profile" } else { "type" }] = json!(r.word);
    out
}

/// The rail the device stands on ([`Run::carries`]): of several the one the export has it on, else the nearest.
fn rail_of(p: &Part, runs: &[Run], exported: Option<&str>) -> Option<String> {
    let under: Vec<(&Run, f64)> = runs.iter().filter(|r| r.side == p.pose.side).filter_map(|r| Some((r, r.carries(&p.pose.flat)?))).collect();
    let own = under.iter().find(|(r, _)| Some(r.id.as_str()) == exported);
    own.or_else(|| under.iter().min_by(|a, b| a.1.total_cmp(&b.1))).map(|(r, _)| r.id.clone())
}
