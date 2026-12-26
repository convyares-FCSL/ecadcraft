//! `import` into the design that holds the panel already: bring it up to date with a newer export, and move nothing that is laid
//! out.
//!
//! # Semantics
//! - It is for the same enclosure of the same project. Any other panel is refused, as one design holds one cabinet.
//! - **A part that stands in 3D stays where it stands**, turned as it is, whatever ECAD's place for it is now. Only a box still waiting
//!   beside the enclosure, exactly where the import put it, goes to the place ECAD has given its device since.
//! - **New** devices, runs, cut-outs and a new door are made as in a first import, measured from the plate and the door as they stand
//!   now. A new device with no place in ECAD joins the row beside everything there is.
//! - **Known** devices follow ECAD in what is ECAD's: the tag, where the component still has the old one for a name, the location, and
//!   the part number, where the component still has the one exported before.
//! - A run is called what ECAD calls it now, where the component still has a name the import gave one (`Rail 2`).
//! - A box the import made takes ECAD's new size, about its own middle and with its back where it is, as long as nobody gave it a size
//!   in 3D and no model stands in its place. A run's box does so from its own beginning.
//! - A run a person made in 3D that ECAD took and exports is known by the id `send` gives it, so it is not made a second time.
//! - What a person deleted in 3D is not made again, and what is no longer in the export is not deleted: both are named. So is what
//!   ECAD has changed and 3D keeps: a place, a size with a model in it, a cut-out, the enclosure.
//! - `agreed` ([`entries::summary`]) is the place in this export for what was made or already stands there. Anything else keeps the
//!   one it had while ECAD has taken no drawing since, and has none after that.
//!
//! Excludes: making the parts (`entries::make`), where they go (`layout`) and what ECAD does with the places (`send` writes them).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use crate::design::{self, Built, Design, box_text};
use crate::entries::{self, MAX_COMMANDS, count, face_word, sides};
use crate::exchange::{self, Device, Exchange, Face};
use crate::facing::NOT_TURNED;
use crate::layout::{self, Block, Hole, Piece, ROW_GAP_MM, Role};
use crate::outline;
use crate::send;
use crate::standing::Sheet;
use crate::waiting::Place;
use crate::{Error, Host};

/// How far, in millimetres, two places may be apart and still be the same, as ECAD has it.
const SAME_MM: f64 = 0.5;
/// How far a box's side may be from another and still be that one.
const SIDE_MM: f64 = 1e-6;
/// Most bodies of one name, by their numbers.
const MOST_ALIKE: usize = 9;
/// Most names in one part of the message.
const NAMED: usize = 8;
/// Most commands for one thing: a new part or run takes five, a known one seven.
const COMMANDS_EACH: usize = 7;
/// What else a run asks for: the components that hold the runs, the door, and the design's own record.
const OTHER_COMMANDS: usize = 32;

/// What was done, by the names the person knows.
#[derive(Default)]
struct Done {
    new: Vec<String>,
    /// Of the new ones, those with no place in ECAD yet.
    beside: Vec<String>,
    placeholders: Vec<String>,
    placed: Vec<String>,
    retagged: Vec<String>,
    /// Runs with ECAD's new numbers.
    numbered: Vec<String>,
    relocated: Vec<String>,
    renumbered: Vec<String>,
    resized: Vec<String>,
    /// ECAD has another place, size or cut-out now, and 3D keeps its own.
    elsewhere: Vec<String>,
    kept_size: Vec<String>,
    kept_cut_outs: usize,
    missing: Vec<String>,
    gone: Vec<String>,
    uncut: usize,
    notes: Vec<String>,
    /// How many components were made.
    components: usize,
}

/// The things whose place in this export is where they stand in 3D.
#[derive(Default)]
struct Agreed(BTreeSet<String>);

struct Update<'a> {
    x: &'a Exchange,
    /// The summary of the export the design had.
    old: &'a Value,
    design: Design,
    plate: Sheet,
    door: Sheet,
    /// How far the plate and the door stand from where a first import puts them.
    offsets: [[f64; 3]; 2],
    /// Where the next box beside the enclosure goes, from the left.
    row: f64,
    done: Done,
    agreed: Agreed,
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn entry<'v>(all: &'v Value, id: &str) -> Option<&'v Value> {
    list(all).iter().find(|e| e["id"] == id)
}

/// Whether `a` and `b` say the same. A number is the same however it is written: SolidCraft may keep `600.0` as `600`.
fn is_same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| is_same(a, b)),
        (Value::Object(a), Value::Object(b)) => a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| is_same(v, w))),
        _ => a == b,
    }
}

fn moved(b: &Block, by: [f64; 3]) -> Block {
    let to = |p: [f64; 3]| [0, 1, 2].map(|k| p[k] + by[k]);
    Block { name: b.name.clone(), min: to(b.min), max: to(b.max) }
}

fn is_near(a: [f64; 3], b: [f64; 3], within: f64) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= within)
}

/// `import` of `x` into the design whose record is `document`.
///
/// # Errors
/// `unsupported` for another panel than the design's, or one imported by an older plugin, or too much for one run; whatever a command
/// refuses.
pub(crate) fn update(host: &mut dyn Host, x: &Exchange, place: Option<&Place>, mut document: Value) -> Result<Value, Error> {
    let old = document["panel"].take();
    let at = old["location"].as_str().unwrap_or("?");
    if old["project"] != x.project.id.as_str() || old["enclosure"] != x.enclosure.id.as_str() {
        return Err(Error::Unsupported(format!(
            "this design holds panel {at} of ECAD, and this export is of another panel, {}: import it into a new design",
            x.location_name()
        )));
    }
    if old["version"] != exchange::VERSION {
        return Err(send::old_import("this panel was imported by an older ECADCraft or ECAD Panel"));
    }
    host.progress(0.0, "Reading the design");
    let mut design = design::read(host, outline::component_of(&document["outline"]))?;
    let (plate, door) = send::sheets(&design.built);
    // The boxes that a model stands in for are set aside by the names they were made with.
    entries::stand(&old, &mut design.built, &plate, &door);
    let needed = design.commands + OTHER_COMMANDS + COMMANDS_EACH * (x.devices.len() + x.runs.len()) + x.cut_outs.len();
    if needed > MAX_COMMANDS {
        return Err(Error::Unsupported(format!(
            "bringing this panel up to date may need {needed} SolidCraft commands and one run of the plugin may make {MAX_COMMANDS}: export a smaller enclosure"
        )));
    }
    let active = design.active;
    // What the enclosure is in 3D stays, so new parts are laid out in that one.
    let mut in_3d = x.clone();
    in_3d.enclosure.size = send::sizes(&old["size"]).unwrap_or(x.enclosure.size);
    in_3d.enclosure.plate = send::sizes(&old["plate"]).unwrap_or(x.enclosure.plate);
    in_3d.enclosure.door = send::sizes(&old["door"]).or(x.enclosure.door);
    let plan = layout::plan(&in_3d);

    let mut u = Update { x, old: &old, design, plate, door, offsets: [[0.0; 3]; 2], row: 0.0, done: Done::default(), agreed: Agreed::default() };
    u.measure(&plan.pieces);
    u.door(host, &plan.pieces)?;
    u.runs(host, &plan.pieces)?;
    u.cut_outs(host, &plan.pieces)?;
    u.devices(host, &plan.pieces)?;
    u.enclosure();
    host.run("component.activate", &json!({"component": active}))?;

    let panel = u.summary(&in_3d, place);
    let changed = !is_same(&panel, &old);
    if changed {
        document["panel"] = panel;
        host.run("storage.set", &json!({"document": document}))?;
    }
    host.progress(1.0, "done");
    let done = &u.done;
    Ok(json!({
        "project": x.project.name,
        "enclosure": x.location_name(),
        "file": place.map(|p| p.file(".panel.json")),
        "fingerprint": x.fingerprint,
        "updated": true,
        "components": u.design.components.len() + done.components,
        "devices": x.devices.len(),
        "new": done.new,
        "not_in_panel": done.beside,
        "placeholders": done.placeholders,
        "placed_now": done.placed,
        "retagged": done.retagged,
        "runs_numbered": done.numbered,
        "resized": done.resized,
        "renumbered": done.renumbered,
        "elsewhere_in_ecad": done.elsewhere,
        "size_kept": done.kept_size,
        "missing_in_3d": done.missing,
        "gone_from_ecad": done.gone,
        "message": u.words(),
    }))
}

impl Update<'_> {
    /// Find how far the faces stand from where `pieces` has them, and where the row beside everything begins.
    fn measure(&mut self, pieces: &[Piece]) {
        let of = |role: &Role| pieces.iter().find(|p| p.role == *role).and_then(|p| p.blocks.first());
        let off = |now: Option<&Block>, made: Option<&Block>, side: fn(&Block) -> f64| match (now, made) {
            (Some(now), Some(made)) => [now.min[0] - made.min[0], side(now) - side(made), now.min[2] - made.min[2]],
            _ => [0.0; 3],
        };
        // Parts stand on the plate's front and on the door's inside.
        self.offsets = [off(self.plate.block(), of(&Role::Plate), |b| b.min[1]), off(self.door.block(), of(&Role::Door), |b| b.max[1])];
        let outside = pieces.iter().filter(|p| p.role == Role::Enclosure).flat_map(|p| &p.blocks).map(|b| b.max[0]);
        let there = self.design.built.iter().flat_map(|c| &c.bodies).map(|b| b.block.max[0]);
        self.row = outside.chain(there).fold(0.0, f64::max) + ROW_GAP_MM;
    }

    fn on(&self, face: Face) -> [f64; 3] {
        let [plate, door] = self.offsets;
        match face {
            Face::Plate => plate,
            Face::Door => door,
        }
    }

    /// `block` at the end of the row beside the enclosure.
    fn beside(&mut self, block: &Block) -> Block {
        let b = moved(block, [self.row - block.min[0], 0.0, 0.0]);
        self.row = b.max[0] + ROW_GAP_MM;
        b
    }

    fn make(&mut self, host: &mut dyn Host, piece: &Piece, parent: &Value) -> Result<Value, Error> {
        let made = entries::make(host, piece, &self.x.enclosure.id, parent)?;
        self.done.uncut += made.uncut;
        self.done.components += 1;
        Ok(made.component)
    }

    /// Make the door that ECAD has given the enclosure since.
    fn door(&mut self, host: &mut dyn Host, pieces: &[Piece]) -> Result<(), Error> {
        if self.old["door"].is_array() || self.design.built.iter().any(|c| c.role == "door") {
            return Ok(());
        }
        let Some(piece) = pieces.iter().find(|p| p.role == Role::Door) else { return Ok(()) };
        self.make(host, piece, &json!(0))?;
        self.done.new.push("the door".into());
        self.agreed.0.extend(piece.holes.iter().map(|h| h.id.clone()));
        Ok(())
    }

    fn runs(&mut self, host: &mut dyn Host, pieces: &[Piece]) -> Result<(), Error> {
        let mut built = std::mem::take(&mut self.design.built);
        let done = self.number_runs(host, pieces, &mut built).and_then(|()| self.runs_among(host, pieces, &built));
        self.design.built = built;
        done
    }

    /// Call each run what ECAD calls it now: a new rail above another moves its number on.
    fn number_runs(&mut self, host: &mut dyn Host, pieces: &[Piece], built: &mut [Built]) -> Result<(), Error> {
        let mut names: BTreeMap<i64, &str> = BTreeMap::new();
        for run in send::runs_in(&self.x.enclosure.id, built) {
            let piece = pieces.iter().find(|p| matches!(&p.role, Role::Run { id, .. } if *id == run.id));
            let Some(piece) = piece.filter(|_| run.is_own && layout::is_run_name(&run.holder.name)) else { continue };
            // A component placed more than once has one name: the first run's.
            names.entry(run.holder.component).or_insert(&piece.name);
        }
        for c in built {
            let Some(name) = names.get(&c.component).filter(|n| **n != c.name) else { continue };
            host.run("component.rename", &json!({"component": c.component, "name": name}))?;
            // Its box keeps the import's name for it, by which it is told from a model.
            if let Some(made) = c.box_name(&c.name) {
                rename_box(host, made, name)?;
            }
            self.done.numbered.push(format!("{} is {name}", c.name));
            c.name = name.to_string();
            names.remove(&c.component);
        }
        Ok(())
    }

    fn runs_among(&mut self, host: &mut dyn Host, pieces: &[Piece], built: &[Built]) -> Result<(), Error> {
        let there = send::runs_in(&self.x.enclosure.id, built);
        let mut names: BTreeSet<String> = built.iter().map(|c| c.name.clone()).collect();
        let mut holders: [Option<Value>; 2] = ["plate runs", "door runs"].map(|r| built.iter().find(|c| c.role == r).map(|c| json!(c.component)));
        for piece in pieces {
            let Role::Run { id, face, run_type } = &piece.role else { continue };
            let Some(block) = piece.blocks.first().map(|b| moved(b, self.on(*face))) else { continue };
            let was = entry(&self.old["runs"], id);
            if let Some(run) = there.iter().find(|r| r.id == *id) {
                self.known_run(host, run, piece, &block, run_type, was)?;
                continue;
            }
            if was.is_some() {
                self.done.missing.push(piece.name.clone());
                continue;
            }
            let [on_plate, on_door] = &mut holders;
            let holder = if *face == Face::Plate { on_plate } else { on_door };
            let parent = match holder.clone() {
                Some(h) => h,
                None => {
                    let Some(group) = pieces.iter().find(|p| p.role == Role::Runs(*face)) else { continue };
                    let made = self.make(host, group, &json!(0))?;
                    holder.insert(made).clone()
                }
            };
            let name = free_name(&piece.name, &names);
            names.insert(name.clone());
            let new = Piece { name: name.clone(), blocks: vec![Block { name: name.clone(), ..block }], ..piece.clone() };
            self.make(host, &new, &parent)?;
            self.agreed.0.insert(id.clone());
            self.done.new.push(name);
        }
        let known: BTreeSet<&str> = self.x.runs.iter().map(exchange::Run::id).collect();
        let gone = there.iter().filter(|r| r.is_own && !known.contains(r.id.as_str()) && entry(&self.old["runs"], &r.id).is_some());
        self.done.gone.extend(gone.map(|r| r.holder.name.clone()));
        Ok(())
    }

    fn known_run(
        &mut self, host: &mut dyn Host, run: &send::RunIn3d<'_>, piece: &Piece, block: &Block, run_type: &str, was: Option<&Value>,
    ) -> Result<(), Error> {
        let name = &run.holder.name;
        let stands = |k: usize| (run.block.min[k] - block.min[k]).abs() <= SAME_MM;
        let along = if block.size()[0] >= block.size()[2] { 0 } else { 2 };
        // Its beginning and its line, as a run's length may differ.
        let line = |b: &Block| (b.min[2 - along] + b.max[2 - along]) / 2.0;
        let is_there = stands(along) && (line(&run.block) - line(block)).abs() <= SAME_MM;
        let now = entries::summary(self.x, None);
        if is_there {
            self.agreed.0.insert(run.id.clone());
        } else if was.is_some_and(|w| entry(&now["runs"], &run.id).is_some_and(|n| !is_same(&n["exported"], &w["exported"]))) {
            self.done.elsewhere.push(name.clone());
        }
        if !run.is_own {
            return Ok(());
        }
        let mut meta = json!({});
        if let Some((feature, had)) = run.holder.says.made {
            let wants = sides(block);
            let is_same_way = (had[0] >= had[2]) == (wants[0] >= wants[2]);
            if !is_near(had, wants, SIDE_MM) && is_same_way {
                match self.reshape(host, run.holder, wants, |corner, sides| {
                    let mut to = middle_kept(corner, sides, wants, run.holder.role == "door run");
                    to[along] = corner[along];
                    to
                })? {
                    Reshaped::Yes => {
                        meta["properties"] = json!({"ecad.box": box_text(feature, wants), "ecad.run_type": run_type});
                        self.done.resized.push(name.clone());
                    }
                    Reshaped::HasIt => {}
                    Reshaped::No => self.done.kept_size.push(name.clone()),
                }
            }
        }
        let number = was.and_then(|w| w["part"]["manufacturer_part_no"].as_str());
        self.number(&mut meta, run.holder, number, piece.manufacturer_part_no.as_deref(), true);
        self.set(host, run.holder, meta)
    }

    /// The part number, where the component still has the one exported before.
    fn number(&mut self, meta: &mut Value, c: &Built, was: Option<&str>, now: Option<&str>, is_made_here: bool) {
        let has = c.manufacturer_part_no.as_deref();
        if was != now && has == was && has != now && (was.is_some() || is_made_here) {
            meta["part_number"] = json!(now.unwrap_or_default());
            self.done.renumbered.push(c.name.clone());
        }
    }

    fn set(&self, host: &mut dyn Host, c: &Built, mut meta: Value) -> Result<(), Error> {
        if meta.as_object().is_some_and(|m| !m.is_empty()) {
            meta["component"] = json!(c.component);
            host.run("component.metadata.set", &meta)?;
        }
        Ok(())
    }

    /// Give the import's box in `c` the sides `wants` at the corner `to` works out from the one it has and its sides, unless somebody
    /// gave it others in 3D.
    fn reshape(&self, host: &mut dyn Host, c: &Built, wants: [f64; 3], to: impl Fn([f64; 3], [f64; 3]) -> [f64; 3]) -> Result<Reshaped, Error> {
        let Some((feature, had)) = c.says.made.filter(|_| c.is_one_box()) else { return Ok(Reshaped::No) };
        let is = match host.run("timeline.inspect", &json!({"feature": feature})) {
            Ok(r) => r["definition"].clone(),
            Err(Error::Command { .. }) => return Ok(Reshaped::No),
            Err(e) => return Err(e),
        };
        let number = |v: &Value| v.as_f64().or_else(|| v.as_str()?.trim().parse().ok());
        let side = |key: &str| number(&is[key]);
        let corner = |k: usize| number(&is["corner"][k]);
        let (Some(x), Some(y), Some(z), Some(cx), Some(cy), Some(cz)) =
            (side("length"), side("width"), side("height"), corner(0), corner(1), corner(2))
        else {
            return Ok(Reshaped::No);
        };
        if is_near([x, y, z], wants, SIDE_MM) {
            return Ok(Reshaped::HasIt);
        }
        if !is_near([x, y, z], had, SIDE_MM) {
            return Ok(Reshaped::No);
        }
        let set = json!({"length": wants[0], "width": wants[1], "height": wants[2], "corner": to([cx, cy, cz], had)});
        host.run("timeline.edit", &json!({"feature": feature, "set": set}))?;
        Ok(Reshaped::Yes)
    }

    /// Cut the new cut-outs, and name those ECAD has changed or taken off.
    fn cut_outs(&mut self, host: &mut dyn Host, pieces: &[Piece]) -> Result<(), Error> {
        let holes: Vec<(Face, &Hole)> = [(Face::Plate, Role::Plate), (Face::Door, Role::Door)]
            .into_iter()
            .flat_map(|(face, role)| pieces.iter().filter(move |p| p.role == role).flat_map(move |p| p.holes.iter().map(move |h| (face, h))))
            .collect();
        for (face, hole) in holes {
            if self.agreed.0.contains(&hole.id) {
                continue;
            }
            if let Some(was) = entry(&self.old["cut_outs"], &hole.id) {
                let now = self.x.cut_outs.iter().find(|c| c.id == hole.id);
                let at = send::made(was);
                let is_same = now.is_some_and(|c| {
                    let there = send::sizes::<2>(&at["at"]);
                    let near = there.is_some_and(|a| (0..2).all(|k| (a[k] - c.at[k]).abs() <= SAME_MM));
                    at["face"] == c.face.word() && near && is_same(&was["shape"], &c.shape.to_json())
                });
                self.done.kept_cut_outs += usize::from(!is_same);
                continue;
            }
            let role = if face == Face::Plate { "plate" } else { "door" };
            let sheet = if face == Face::Plate { &self.plate } else { &self.door };
            let area = |b: &Block| b.size()[0] * b.size()[2];
            let found = self.design.built.iter().filter(|c| c.role == role && sheet.block().is_some());
            let largest = found.flat_map(|c| c.bodies.iter().map(move |b| (c, b))).max_by(|(_, a), (_, b)| area(&a.block).total_cmp(&area(&b.block)));
            let Some((c, body)) = largest else {
                self.done.uncut += 1;
                continue;
            };
            let target = Block { name: body.counted.name.clone(), ..body.block.clone() };
            let [dx, _, dz] = self.on(face);
            host.run("component.activate", &json!({"component": c.component}))?;
            if entries::cut(host, &target, &Hole { at: [hole.at[0] + dx, hole.at[1] + dz], ..hole.clone() })? {
                self.agreed.0.insert(hole.id.clone());
                self.done.new.push(format!("a cut-out in the {role}"));
            } else {
                self.done.uncut += 1;
            }
        }
        let known: BTreeSet<&str> = self.x.cut_outs.iter().map(|c| c.id.as_str()).collect();
        let gone = list(&self.old["cut_outs"]).iter().filter(|c| c["id"].as_str().is_some_and(|id| !known.contains(id))).count();
        if gone > 0 {
            self.done.gone.push(count(gone, "cut-out", "cut-outs"));
        }
        Ok(())
    }

    fn devices(&mut self, host: &mut dyn Host, pieces: &[Piece]) -> Result<(), Error> {
        let built = std::mem::take(&mut self.design.built);
        let done = self.devices_among(host, pieces, &built);
        self.design.built = built;
        done
    }

    fn devices_among(&mut self, host: &mut dyn Host, pieces: &[Piece], built: &[Built]) -> Result<(), Error> {
        let total = self.x.devices.len().max(1) as f32;
        for (i, d) in self.x.devices.iter().enumerate() {
            if host.cancelled() {
                return Err(Error::Cancelled);
            }
            if i % 20 == 0 {
                host.progress(i as f32 / total, d.name());
            }
            let piece = pieces.iter().find(|p| matches!(&p.role, Role::Device { id, .. } if *id == d.id));
            let Some((piece, block)) = piece.and_then(|p| Some((p, p.blocks.first()?))) else { continue };
            let mut parts: Vec<&Built> = Vec::new();
            for c in built.iter().filter(|c| c.role == "device" && c.device.as_deref() == Some(&d.id)) {
                if !parts.iter().any(|p| p.component == c.component) {
                    parts.push(c);
                }
            }
            let was = entry(&self.old["devices"], &d.id);
            if parts.is_empty() && was.is_some() {
                self.done.missing.push(d.name().to_string());
            } else if parts.is_empty() {
                self.new_device(host, d, piece, block)?;
            }
            for c in &parts {
                self.known_device(host, d, was.unwrap_or(&Value::Null), c, block, parts.len() == 1)?;
            }
        }
        let known: BTreeSet<&str> = self.x.devices.iter().map(|d| d.id.as_str()).collect();
        let is_gone =
            |c: &&Built| c.role == "device" && c.device.as_deref().is_some_and(|id| !known.contains(id) && entry(&self.old["devices"], id).is_some());
        let gone: BTreeSet<&str> = built.iter().filter(is_gone).map(|c| c.name.as_str()).collect();
        self.done.gone.extend(gone.into_iter().map(str::to_string));
        Ok(())
    }

    fn new_device(&mut self, host: &mut dyn Host, d: &Device, piece: &Piece, block: &Block) -> Result<(), Error> {
        let block = match &d.placement {
            Some(p) => moved(block, self.on(p.face)),
            None => self.beside(block),
        };
        self.make(host, &Piece { blocks: vec![block], ..piece.clone() }, &json!(0))?;
        self.agreed.0.insert(d.id.clone());
        self.done.new.push(d.name().to_string());
        if d.placement.is_none() {
            self.done.beside.push(d.name().to_string());
        }
        if d.size.is_none() {
            self.done.placeholders.push(d.name().to_string());
        }
        Ok(())
    }

    /// Bring what ECAD says of the device `d` to its part `c`. `is_only` when it has no other.
    fn known_device(&mut self, host: &mut dyn Host, d: &Device, was: &Value, c: &Built, block: &Block, is_only: bool) -> Result<(), Error> {
        let mut meta = json!({});
        let had = was["tag"].as_str().or(was["id"].as_str()).unwrap_or(d.name());
        let is_named_so = had != d.name() && c.name == had;
        if had != d.name() {
            self.done.retagged.push(format!("{had} is {}", d.name()));
        }
        let is_moved_home = c.home.as_ref().is_none_or(|h| h.location != d.location || h.enclosure != d.enclosure);
        if is_moved_home {
            meta["properties"] = json!({"ecad.enclosure": d.enclosure, "ecad.location": d.location.designation, "ecad.location_id": d.location.id});
            self.done.relocated.push(d.name().to_string());
        }
        self.number(&mut meta, c, was["exported"]["manufacturer_part_no"].as_str(), d.part.manufacturer_part_no.as_deref(), c.says.base.is_none());

        let placed = d.placement.as_ref().map(|p| (p, moved(block, self.on(p.face))));
        let is_still_beside = c.says.face.as_deref() == Some(face_word(None)) && c.rotation == NOT_TURNED && self.is_where_made(host, c)?;
        if let Some((p, to)) = placed.as_ref().filter(|_| is_still_beside) {
            if let Reshaped::Yes | Reshaped::HasIt = self.lay(host, c, to)? {
                self.boxed(&mut meta, c, to, d.size.is_none());
                meta["properties"]["ecad.face"] = json!(face_word(Some(p.face)));
                meta["properties"]["ecad.turn"] = json!(p.turn.to_string());
                self.agreed.0.insert(d.id.clone());
                self.done.placed.push(d.name().to_string());
            }
        } else {
            if let Some((p, to)) = &placed
                && is_only
            {
                let side = send::side_of(p.face);
                let stands = c.block().is_some_and(|b| {
                    let near = (side.flat_box(&b).centre().iter().zip(side.flat_box(to).centre())).all(|(a, b)| (a - b).abs() <= SAME_MM);
                    let on = crate::standing::faces_of(&b, &self.plate, &self.door).is_ok_and(|f| f.contains(&p.face));
                    near && on && send::pose_of(c, side, &b, was).turn == p.turn
                });
                if stands {
                    self.agreed.0.insert(d.id.clone());
                } else if !is_same(&was["exported"]["placement"]["at"], &json!(p.at)) || !is_same(&was["turn"], &json!(p.turn)) {
                    self.done.elsewhere.push(d.name().to_string());
                }
            }
            self.size(host, d, was, c, &mut meta, is_still_beside.then_some(block))?;
        }
        if is_named_so {
            host.run("component.rename", &json!({"component": c.component, "name": d.name()}))?;
            // Its box keeps the import's name for it, by which it is told from a model.
            if let Some(made) = c.box_name(had) {
                rename_box(host, made, d.name())?;
            }
        }
        self.set(host, c, meta)
    }

    /// ECAD's new size on the import's box: about its middle, or, for one that still waits at `beside`, at the end of the row.
    fn size(&mut self, host: &mut dyn Host, d: &Device, was: &Value, c: &Built, meta: &mut Value, beside: Option<&Block>) -> Result<(), Error> {
        let Some([w, h, depth]) = d.size else { return Ok(()) };
        if is_same(&was["exported"]["size"], &entries::exported(d).to_json()["size"]) {
            return Ok(());
        }
        let wants = if c.says.turn % 180 == 90 { [h, depth, w] } else { [w, depth, h] };
        let done = match beside {
            Some(block) => {
                let to = self.beside(block);
                self.lay(host, c, &to)?
            }
            None => {
                let is_on_door = c.says.face.as_deref() == Some(face_word(Some(Face::Door)));
                self.reshape(host, c, wants, |corner, had| middle_kept(corner, had, wants, is_on_door))?
            }
        };
        match done {
            Reshaped::Yes | Reshaped::HasIt => {
                self.done.resized.push(d.name().to_string());
                self.boxed(meta, c, &Block { name: String::new(), min: [0.0; 3], max: wants }, false);
            }
            // A model that has ECAD's size already is as it should be.
            Reshaped::No if c.block().is_some_and(|b| is_near(b.size(), wants, SAME_MM)) => {}
            Reshaped::No => self.done.kept_size.push(d.name().to_string()),
        }
        Ok(())
    }

    /// Whether the import's box in `c` stands where it was made.
    fn is_where_made(&self, host: &mut dyn Host, c: &Built) -> Result<bool, Error> {
        let (Some((feature, _)), Some(b)) = (c.says.made.filter(|_| c.is_one_box()), c.block()) else { return Ok(false) };
        let is = match host.run("timeline.inspect", &json!({"feature": feature})) {
            Ok(r) => r["definition"]["corner"].clone(),
            Err(Error::Command { .. }) => return Ok(false),
            Err(e) => return Err(e),
        };
        Ok(send::sizes::<3>(&is).is_some_and(|corner| is_near(corner, b.min, SAME_MM)))
    }

    /// Put the import's box in `c`, which nobody touched, where `to` is.
    fn lay(&self, host: &mut dyn Host, c: &Built, to: &Block) -> Result<Reshaped, Error> {
        let Some((feature, _)) = c.says.made.filter(|_| c.is_one_box()) else { return Ok(Reshaped::No) };
        let [x, y, z] = sides(to);
        host.run("timeline.edit", &json!({"feature": feature, "set": {"length": x, "width": y, "height": z, "corner": to.min}}))?;
        Ok(Reshaped::Yes)
    }

    /// Write down the box as it was made now.
    fn boxed(&self, meta: &mut Value, c: &Built, b: &Block, is_placeholder: bool) {
        if let Some((feature, _)) = c.says.made {
            meta["properties"]["ecad.box"] = json!(box_text(feature, sides(b)));
        }
        if !is_placeholder {
            meta["properties"]["ecad.placeholder"] = Value::Null;
        }
    }

    /// Say where ECAD's enclosure is another than the one in 3D.
    fn enclosure(&mut self) {
        let e = &self.x.enclosure;
        let differs = [("enclosure", json!(e.size)), ("plate", json!(e.plate)), ("door", json!(e.door))];
        for (name, now) in differs {
            let was = &self.old[if name == "enclosure" { "size" } else { name }];
            // A door ECAD has given it since was made.
            if !is_same(was, &now) && (name != "door" || was.is_array()) {
                let said = if now.is_null() { format!("the {name} is no longer in ECAD") } else { format!("the {name} has another size in ECAD") };
                self.done.notes.push(format!("{said} and stays as it is in 3D"));
            }
        }
    }

    /// The record of this export, with the places 3D has of it.
    fn summary(&self, in_3d: &Exchange, place: Option<&Place>) -> Value {
        let mut panel = entries::summary(in_3d, place);
        if panel["place"].is_null() {
            panel["place"] = self.old["place"].clone();
        }
        // A place agreed on before still holds while ECAD has taken no drawing since.
        let holds = self.old["drawing_taken"] == panel["drawing_taken"];
        for key in ["devices", "runs", "cut_outs"] {
            for e in panel[key].as_array_mut().into_iter().flatten() {
                let Some(id) = e["id"].as_str().map(str::to_string) else { continue };
                let was = entry(&self.old[key], &id);
                if !self.agreed.0.contains(&id) {
                    let before = was.filter(|_| holds).map_or(Value::Null, |w| w["agreed"].clone());
                    e["agreed"] = before;
                }
                if let Some(was) = was.filter(|_| key == "cut_outs") {
                    e["made"] = send::made(was).clone();
                    e["shape"] = was["shape"].clone();
                }
            }
        }
        // Its hole is still there, so it is still told from the holes that are only the plate's.
        let known: BTreeSet<&str> = self.x.cut_outs.iter().map(|c| c.id.as_str()).collect();
        let left = list(&self.old["cut_outs"]).iter().filter(|c| c["id"].as_str().is_some_and(|id| !known.contains(id)));
        let left: Vec<Value> = left
            .map(|c| {
                let agreed = if holds { c["agreed"].clone() } else { Value::Null };
                json!({"id": c["id"], "agreed": agreed, "made": send::made(c), "shape": c["shape"]})
            })
            .collect();
        if let Some(all) = panel["cut_outs"].as_array_mut() {
            all.extend(left);
        }
        panel
    }

    /// What the person is told.
    fn words(&self) -> String {
        let d = &self.done;
        let mut said: Vec<String> = Vec::new();
        // Before what is new, which may have a number another run had.
        said_now(&mut said, &d.numbered, "numbers");
        let mut say = |names: &[String], one: &str, many: &str| {
            if !names.is_empty() {
                said.push(format!("{} {}", named(names), if names.len() == 1 { one } else { many }));
            }
        };
        say(&d.new, "is new", "are new");
        say(
            &d.beside,
            "has no place in ECADCraft yet and stands beside the enclosure",
            "have no place in ECADCraft yet and stand beside the enclosure",
        );
        say(&d.placeholders, "is a 50 mm placeholder (no datasheet size)", "are 50 mm placeholders (no datasheet size)");
        say(&d.placed, "went from beside the enclosure to its place", "went from beside the enclosure to their places");
        said_now(&mut said, &d.retagged, "tags");
        let mut say = |names: &[String], one: &str, many: &str| {
            if !names.is_empty() {
                said.push(format!("{} {}", named(names), if names.len() == 1 { one } else { many }));
            }
        };
        say(&d.relocated, "has its new location", "have their new locations");
        say(&d.renumbered, "has another part number: check its model", "have other part numbers: check their models");
        say(&d.resized, "has ECADCraft's new size", "have ECADCraft's new sizes");
        say(&d.kept_size, "has another size in ECADCraft and keeps its own here", "have other sizes in ECADCraft and keep their own here");
        say(&d.elsewhere, "was moved in ECADCraft and stays where it is here", "were moved in ECADCraft and stay where they are here");
        say(&d.missing, "is in ECADCraft and was deleted here", "are in ECADCraft and were deleted here");
        say(
            &d.gone,
            "is no longer in this panel in ECADCraft: delete it here if it should go",
            "are no longer in this panel in ECADCraft: delete them here if they should go",
        );
        if d.kept_cut_outs > 0 {
            said.push(format!("{} changed in ECADCraft and left as here", count(d.kept_cut_outs, "cut-out", "cut-outs")));
        }
        if d.uncut > 0 {
            said.push(format!("{} could not be cut", count(d.uncut, "cut-out", "cut-outs")));
        }
        said.extend(d.notes.iter().cloned());
        let at = self.x.location_name();
        if said.is_empty() {
            return format!("Panel {at} is up to date: nothing in 3D had to change.");
        }
        format!("Brought panel {at} up to date, and moved nothing that is laid out: {}.", said.join("; "))
    }
}

/// Say each of `all` (`-K1 is -K2`), or how many more have new `what`.
fn said_now(said: &mut Vec<String>, all: &[String], what: &str) {
    said.extend(all.iter().take(NAMED).map(|r| format!("{r} now")));
    if all.len() > NAMED {
        said.push(format!("{} more have new {what}", all.len() - NAMED));
    }
}

/// What became of a box that was to take another size.
enum Reshaped {
    Yes,
    /// It had that size.
    HasIt,
    /// It is a person's, or was changed by one.
    No,
}

/// Call the body `made` `name`. SolidCraft has each name once, and a tag may pass from one device to another in one run, so a name
/// that is taken is numbered as SolidCraft numbers one (`-K1 (2)`).
fn rename_box(host: &mut dyn Host, made: &str, name: &str) -> Result<(), Error> {
    let mut refused = None;
    for n in 1..=MOST_ALIKE {
        let to = if n == 1 { name.to_string() } else { format!("{name} ({n})") };
        match host.run("body.rename", &json!({"body": made, "name": to})) {
            Ok(_) => return Ok(()),
            Err(e @ Error::Command { .. }) => refused = Some(e),
            Err(e) => return Err(e),
        }
    }
    refused.map_or(Ok(()), Err)
}

/// The corner of a box of sides `had` at `corner` once it has the sides `wants`: about the same middle, and with the back where it is.
fn middle_kept(corner: [f64; 3], had: [f64; 3], wants: [f64; 3], is_on_door: bool) -> [f64; 3] {
    let y = if is_on_door { corner[1] } else { corner[1] + had[1] - wants[1] };
    [corner[0] + (had[0] - wants[0]) / 2.0, y, corner[2] + (had[2] - wants[2]) / 2.0]
}

/// `name` (`Rail 3`) with the next number no component has.
fn free_name(name: &str, taken: &BTreeSet<String>) -> String {
    let Some((word, n)) = name.rsplit_once(' ').and_then(|(w, n)| Some((w, n.parse::<usize>().ok()?))) else { return name.into() };
    (n..).map(|n| format!("{word} {n}")).find(|n| !taken.contains(n)).unwrap_or_else(|| name.into())
}

fn named(names: &[String]) -> String {
    let shown: Vec<&str> = names.iter().take(NAMED).map(String::as_str).collect();
    let more = names.len().saturating_sub(NAMED);
    if more > 0 { format!("{} and {more} more", shown.join(", ")) } else { shown.join(", ") }
}
