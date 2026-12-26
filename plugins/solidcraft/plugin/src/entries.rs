//! The plugin's entry `import`, run against any [`Host`], and what the other entries share with it.
//!
//! # Semantics
//! - It reads one panel exchange file from the approved folder: the one named, or with no name the newest in the list
//!   ECADCraft keeps there (`waiting`); `import-selected` takes the row picked in the table of them. In a design that holds the panel already it
//!   brings that up to date (`again`). In any other it makes
//!   every component of [`layout::plan`] (a component per part, its boxes, its properties) and keeps a summary
//!   of the export in the design's plugin data: the exchange file's version, the fingerprint, the enclosure, the plate and door
//!   and each device's id, enclosure, location, tag, description, place, size and part, the runs and cut-outs, and the place in the folder it was read from. Every component carries `ecad.role` and
//!   `ecad.enclosure` (the cabinet's ECAD id); a device's also `ecad.device` (its ECAD id), `ecad.location` and
//!   `ecad.location_id` (its own location's full designation and ECAD id), `ecad.face` (where the import put it),
//!   `ecad.turn` (the turn its box was made at) and, for a 50 mm placeholder, `ecad.placeholder`. A device's and a run's has `ecad.box`, the
//!   feature that makes its box and the sides it was given. A rail's or trunking run's has `ecad.run` (its ECAD id),
//!   `ecad.run_of` (the component itself, so that a copy is known by being another) and `ecad.run_type`. Cut-outs are holes in the plate and the door.
//!   One run is one undo step. It ends by fitting the view, as the panel is far larger than what a new design shows.
//! - It checks the work fits the commands one run may make ([`MAX_COMMANDS`]) before changing anything.
//! - A file the approved folder refuses is reported with the approval it needs and how to do without it. One that is not there is
//!   named with the folder looked in.
//!
//! Excludes: how the panel goes back to ECAD (`send`).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use crate::again;
use crate::design::{self, Built};
use crate::exchange::{self, Exchange, Face, Run, Shape};
use crate::layout::{self, Block, Hole, Role};
use crate::panel_drawing::{rounded, text};
use crate::standing::{self, Sheet};
use crate::waiting::{self, Place, project_word};
use crate::{Error, Host};

/// The folder grant the plugin reads exchange files from and writes the panel drawing file to.
pub const GRANT: &str = "panel";
/// Most commands one run makes, so a panel of any size ends in good time. SolidCraft's own limit is far above it, as an
/// entry that makes many is a long job.
pub const MAX_COMMANDS: usize = 4000;
/// The plugin's name and version, as the panel drawing file's `made_by` gives it.
pub const MADE_BY: &str = concat!("SolidCraft with ECAD panel plugin ", env!("CARGO_PKG_VERSION"));
/// Smallest box side made, so a device with a zero size still has a body.
const MIN_SIDE_MM: f64 = 0.1;
/// Largest reply one run may give back: SolidCraft's limit on a plugin's result.
pub const MAX_REPLY_BYTES: usize = 1024 * 1024;
/// Most progress reports `import` makes: SolidCraft counts each as a command.
const REPORTS: usize = 50;

/// `n` and the noun, singular or plural.
pub(crate) fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// A refused file, with which approval it needs and, when there is a way, how to do without one.
pub(crate) fn granted<T>(r: Result<T, Error>, without: Option<&str>) -> Result<T, Error> {
    let or = without.map(|w| format!(", or {w}")).unwrap_or_default();
    r.map_err(|e| match e {
        Error::Permission(s) => Error::Permission(format!("{s}: approve the folder `{GRANT}` when installing ECAD Panel, and open Panels > 3D in ECADCraft if that folder was deleted (it is made again){or}")),
        other => other,
    })
}

fn role_word(r: &Role) -> &'static str {
    match r {
        Role::Enclosure => "enclosure",
        Role::Plate => "plate",
        Role::Door => "door",
        Role::Runs(Face::Plate) => "plate runs",
        Role::Runs(Face::Door) => "door runs",
        Role::Run { face: Face::Plate, .. } => "plate run",
        Role::Run { face: Face::Door, .. } => "door run",
        Role::Device { .. } => "device",
    }
}

pub(crate) fn face_word(f: Option<Face>) -> &'static str {
    f.map_or("not in panel", Face::word)
}

/// The approved folder's path, for a message, or its name in the approval when SolidCraft does not say it.
fn approved_folder(host: &mut dyn Host) -> String {
    // Only its reply's `folder` is of use: the command lists the lock files in it.
    let listed = host.run("file.locks", &json!({"folder": format!("grant:{GRANT}/")}));
    let path = listed.ok().and_then(|r| r["folder"].as_str().map(str::to_string));
    path.unwrap_or_else(|| format!("approved as `{GRANT}`"))
}

/// The panel exchange file `name` in the approved folder, with no name the newest in its list, and its place there.
fn file_in_folder(host: &mut dyn Host, name: Option<&str>) -> Result<(Exchange, Option<Place>), Error> {
    let asked = match name {
        Some(name) => Ok(name.replace('\\', "/")),
        None => waiting::panels(host)?.and_then(|p| p.into_iter().next().map(|p| p.file).ok_or_else(|| "No panel is waiting".to_string())),
    };
    let gone = match asked {
        Err(why) => why,
        Ok(name) => match host.read_file(GRANT, &name) {
            Err(Error::Invalid { reason, .. }) => format!("`{name}` could not be read: {reason}"),
            read => {
                let bytes = granted(read, Some("give the exchange file's content to the entry `import-text` as `exchange`"))?;
                return Ok((exchange::read(&bytes)?, Some(Place::of(&name))));
            }
        },
    };
    // Asking for the folder ends the run when the `file` commands are not approved, and then this is what says why.
    host.note(&gone);
    let folder = approved_folder(host);
    Err(Error::invalid(
        "file",
        format!(
            "{gone}. ECAD Panel looks only in the folder approved when it was installed: {folder}. Run Export for 3D in ECADCraft; if it writes to another folder, install ECAD Panel again and approve the one its Panels > 3D shows"
        ),
    ))
}

/// The exchange named by `import`'s parameters: `exchange` (its JSON, as text or as an object) or `file` (a
/// path in the approved folder; the newest waiting with neither), and the place of a file.
fn source(host: &mut dyn Host, params: &Value) -> Result<(Exchange, Option<Place>), Error> {
    match (params.get("exchange").filter(|v| !v.is_null()), params.get("file").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())) {
        (Some(_), Some(_)) => Err(Error::invalid("file", "give the exchange file's text or its file name, not both")),
        (Some(Value::String(text)), None) => Ok((exchange::read(text.as_bytes())?, None)),
        (Some(v @ Value::Object(_)), None) => Ok((exchange::read(v.to_string().as_bytes())?, None)),
        (Some(_), None) => Err(Error::invalid("exchange", "the panel exchange file's JSON, as text or as an object")),
        (None, name) => file_in_folder(host, name),
    }
}

/// Device `d`'s place, size and part as the export gives them: what it does not give is left out. Lengths are to 0.001 mm.
pub(crate) fn exported(d: &exchange::Device) -> Value {
    let mut o = json!({});
    if let Some(p) = &d.placement {
        o["placement"] = json!({"face": p.face.word(), "at": p.at.map(rounded)});
        if let Some(r) = &p.rail {
            o["placement"]["rail"] = json!(r);
        }
    }
    if let Some(s) = d.size {
        o["size"] = json!(s.map(rounded));
    }
    for (key, words) in [("manufacturer", &d.part.manufacturer), ("manufacturer_part_no", &d.part.manufacturer_part_no)] {
        if let Some(w) = words.as_deref().and_then(text) {
            o[key] = json!(w);
        }
    }
    o
}

/// What the design keeps of the export it was built from and of where its files are. Each `agreed` is the place in this export, as a
/// first import takes them all.
pub(crate) fn summary(x: &Exchange, place: Option<&Place>) -> Value {
    let devices: Vec<Value> = (x.devices.iter())
        .map(|d| {
            let agreed = d.placement.as_ref().map(|p| json!({"face": p.face.word(), "at": p.at, "turn": p.turn}));
            let turn = d.placement.as_ref().map(|p| p.turn);
            json!({"id": d.id, "enclosure": d.enclosure, "location": d.location, "tag": d.tag, "description": d.description, "exported": exported(d), "turn": turn, "agreed": agreed})
        })
        .collect();
    let part = |p: &exchange::Part| json!({"manufacturer": p.manufacturer, "manufacturer_part_no": p.manufacturer_part_no});
    let runs = x.runs.iter().map(|r| match r {
        Run::Rail { id, face, from, axis, part: p, .. } | Run::Trunking { id, face, from, axis, part: p, .. } => {
            let at = json!({"face": face.word(), "from": from, "axis": axis.word()});
            json!({"id": id, "exported": at, "agreed": at, "part": part(p)})
        }
    });
    let cut_outs = x.cut_outs.iter().map(|c| json!({"id": c.id, "agreed": {"face": c.face.word(), "at": c.at}, "shape": c.shape.to_json()}));
    json!({
        "version": x.version,
        "fingerprint": x.fingerprint,
        "project": x.project.id,
        "drawing_taken": x.drawing_taken,
        "enclosure": x.enclosure.id,
        "location": x.location_name(),
        "location_id": x.enclosure.location.id,
        "size": x.enclosure.size,
        "runs": runs.collect::<Vec<Value>>(),
        "cut_outs": cut_outs.collect::<Vec<Value>>(),
        "plate": x.enclosure.plate,
        "door": x.enclosure.door,
        "devices": devices,
        "place": place.map(Place::to_json),
    })
}

/// Everything the plugin keeps in the design: `panel` (the export it was built from) and what `kept` holds.
pub(crate) fn document(host: &mut dyn Host) -> Result<Value, Error> {
    let kept = host.run("storage.get", &json!({}))?["document"].take();
    Ok(if kept.is_object() { kept } else { json!({}) })
}

/// `import-selected`: import the panel picked in the table of those waiting, whose row the button or the double-click names.
///
/// # Errors
/// `invalid-input` with no row picked; as [`import`].
pub fn import_selected(host: &mut dyn Host, params: &Value) -> Result<Value, Error> {
    match params["row"].as_str().filter(|s| !s.is_empty()) {
        Some(file) => import(host, &json!({"file": file})),
        None => Err(Error::invalid("row", "no panel is picked: pick one in the list first, or press Refresh if the list is empty")),
    }
}

/// A component made for one piece of the panel.
pub(crate) struct Made {
    pub(crate) component: Value,
    /// How many of its holes could not be cut.
    pub(crate) uncut: usize,
}

/// Make `piece` in the component `parent`, with what it is in its properties. It is the active component afterwards.
///
/// # Errors
/// Whatever a command refuses, but a hole that cuts nothing.
pub(crate) fn make(host: &mut dyn Host, piece: &layout::Piece, enclosure: &str, parent: &Value) -> Result<Made, Error> {
    let made = host.run("component.create", &json!({"name": piece.name, "parent": parent, "activate": true}))?;
    let component = made.get("component").cloned().ok_or_else(|| Error::command("component.create", "its reply names no component"))?;
    let mut feature = None;
    for b in &piece.blocks {
        let s = sides(b);
        let made =
            host.run("solid.box", &json!({"length": s[0], "width": s[1], "height": s[2], "corner": b.min, "name": b.name, "body_name": b.name}))?;
        feature = feature.or(made["feature"].as_i64().map(|f| (f, s)));
    }
    let mut uncut = 0;
    if let Some(b) = piece.blocks.first() {
        for hole in &piece.holes {
            uncut += usize::from(!cut(host, b, hole)?);
        }
    }
    let mut props = json!({"ecad.role": role_word(&piece.role), "ecad.enclosure": enclosure});
    match &piece.role {
        Role::Run { id, run_type, .. } => {
            props["ecad.run"] = json!(id);
            props["ecad.run_of"] = json!(component.to_string());
            props["ecad.run_type"] = json!(run_type);
        }
        Role::Device { id, location, face, turn, placeholder } => {
            props["ecad.device"] = json!(id);
            props["ecad.location"] = json!(location.designation);
            props["ecad.location_id"] = json!(location.id);
            props["ecad.face"] = json!(face_word(*face));
            props["ecad.turn"] = json!(turn.to_string());
            if *placeholder {
                props["ecad.placeholder"] = json!(format!("no datasheet size: a {} mm placeholder", layout::PLACEHOLDER_MM));
            }
        }
        _ => feature = None,
    }
    if let Some((feature, size)) = feature {
        props["ecad.box"] = json!(design::box_text(feature, size));
    }
    let mut meta = json!({"component": component, "properties": props});
    if let Some(pn) = &piece.manufacturer_part_no {
        meta["part_number"] = json!(pn);
    }
    host.run("component.metadata.set", &meta)?;
    Ok(Made { component, uncut })
}

/// The sides `b` is made with.
pub(crate) fn sides(b: &Block) -> [f64; 3] {
    b.size().map(|v| v.max(MIN_SIDE_MM))
}

/// `import`: build the panel of one exchange file, or bring the design that holds it up to date (`again`).
///
/// # Errors
/// `invalid-input` for a missing or broken file; `unsupported` for a design that holds another
/// panel or a panel too large for one run; whatever a command refuses.
pub fn import(host: &mut dyn Host, params: &Value) -> Result<Value, Error> {
    let (x, place) = source(host, params)?;
    let document = document(host)?;
    if document["panel"].is_object() {
        return again::update(host, &x, place.as_ref(), document);
    }
    let plan = layout::plan(&x);
    let needed = 4 + REPORTS + plan.pieces.iter().map(|p| 2 + p.blocks.len() + p.holes.len()).sum::<usize>();
    if needed > MAX_COMMANDS {
        return Err(Error::Unsupported(format!(
            "this panel needs about {needed} SolidCraft commands and one run of the plugin may make {MAX_COMMANDS}: export a smaller enclosure"
        )));
    }
    let total = plan.pieces.len();
    let every = total.div_ceil(REPORTS - 1).max(1);
    let mut placeholders = Vec::new();
    let mut unplaced = Vec::new();
    let mut placed = 0usize;
    let mut no_hole = 0usize;
    // The component that holds the runs being made.
    let mut runs_in = json!(0);
    for (i, piece) in plan.pieces.iter().enumerate() {
        if host.cancelled() {
            return Err(Error::Cancelled);
        }
        if i % every == 0 {
            host.progress(i as f32 / total as f32, &piece.name);
        }
        let parent = if matches!(piece.role, Role::Run { .. }) { runs_in.clone() } else { json!(0) };
        let made = make(host, piece, &x.enclosure.id, &parent)?;
        no_hole += made.uncut;
        if matches!(piece.role, Role::Runs(_)) {
            runs_in = made.component;
        }
        if let Role::Device { face, placeholder, .. } = &piece.role {
            if *placeholder {
                placeholders.push(piece.name.clone());
            }
            match face {
                Some(_) => placed += 1,
                None => unplaced.push(piece.name.clone()),
            }
        }
    }
    host.run("component.activate", &json!({"component": 0}))?;
    host.run("storage.set", &json!({"document": {"panel": summary(&x, place.as_ref())}}))?;
    // The view command of a run is applied when it is done; with no window it does nothing.
    host.run("view.fit", &json!({}))?;
    host.progress(1.0, "done");
    let cut_outs = no_hole + x.devices.iter().filter(|d| d.cut_out.is_some()).count();
    let project = project_word(x.project.name.as_deref());
    let mut words =
        format!("Built panel {} of project {project} with {}: {placed} in place", x.location_name(), count(x.devices.len(), "device", "devices"));
    if !unplaced.is_empty() {
        words.push_str(&format!(", {} not in panel yet (set beside the enclosure)", unplaced.len()));
    }
    if !placeholders.is_empty() {
        let n = placeholders.len();
        words.push_str(&format!(", {n} drawn as 50 mm placeholder{} (no datasheet size)", if n == 1 { "" } else { "s" }));
    }
    words.push('.');
    if cut_outs > 0 {
        let verb = if cut_outs == 1 { "is" } else { "are" };
        words.push_str(&format!(" {} {verb} not built in 3D.", count(cut_outs, "cut-out", "cut-outs")));
    }
    Ok(json!({
        "project": x.project.name,
        "enclosure": x.location_name(),
        "file": place.map(|p| p.file(".panel.json")),
        "fingerprint": x.fingerprint,
        "components": plan.pieces.len(),
        "devices": x.devices.len(),
        "placed": placed,
        "not_in_panel": unplaced,
        "placeholders": placeholders,
        "cut_outs_not_built": cut_outs,
        "message": words,
    }))
}

/// Cut `hole` through `face`, the box of the plate or the door. Whether it cut anything: one past the edge does not.
///
/// # Errors
/// What stops the run.
pub(crate) fn cut(host: &mut dyn Host, face: &Block, hole: &Hole) -> Result<bool, Error> {
    let ([x, z], start, depth) = (hole.at, face.min[1] - 1.0, face.size()[1] + 2.0);
    let made = json!({"operation": "cut", "targets": [face.name], "name": "ECAD cut-out"});
    let (command, shape) = match hole.shape {
        Shape::Round(diameter) => ("solid.cylinder", json!({"diameter": diameter, "height": depth, "base": [x, start, z], "axis": "Y"})),
        Shape::Rect([w, h]) => ("solid.box", json!({"length": w, "width": depth, "height": h, "corner": [x - w / 2.0, start, z - h / 2.0]})),
    };
    let mut args = made;
    if let (Value::Object(args), Value::Object(shape)) = (&mut args, shape) {
        args.extend(shape);
    }
    match host.run(command, &args) {
        Ok(_) => Ok(true),
        Err(Error::Command { .. }) => Ok(false),
        Err(e) => Err(e),
    }
}

/// One device of the panel and where it stands in 3D now.
#[derive(Debug, Clone)]
pub(crate) struct Stood {
    pub(crate) id: String,
    /// Its tag, or its id with none.
    pub(crate) name: String,
    /// The one component that is this device, by its place in the list read.
    pub(crate) component: Option<usize>,
    /// The faces it is on, none when it is clear of both, or why no one component is it.
    pub(crate) faces: Result<&'static [Face], String>,
}

/// Every device kept in `panel`, then any other that carries an ECAD id, each with where it stands. A device's box
/// left from the import is set aside in `built` when its model is there too.
pub(crate) fn stand(panel: &Value, built: &mut [Built], plate: &Sheet, door: &Sheet) -> Vec<Stood> {
    let kept = panel["devices"].as_array().into_iter().flatten();
    let mut devices: Vec<(String, String)> =
        kept.filter_map(|d| d["id"].as_str().map(|id| (id.to_string(), d["tag"].as_str().unwrap_or(id).to_string()))).collect();
    let mut holders: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, c) in built.iter().enumerate().filter(|(_, c)| c.role == "device") {
        if let Some(id) = &c.device {
            holders.entry(id.clone()).or_default().push(i);
        }
    }
    let known: BTreeSet<String> = devices.iter().map(|(id, _)| id.clone()).collect();
    devices.extend(holders.keys().filter(|id| !known.contains(*id)).map(|id| (id.clone(), id.clone())));
    let mut stood = Vec::new();
    for (id, name) in devices {
        let carriers = holders.get(&id).map(Vec::as_slice).unwrap_or_default();
        let mut boxes = Vec::new();
        for i in carriers {
            if let Some(c) = built.get_mut(*i) {
                c.set_box_aside(&name);
                boxes.extend(c.block().map(|b| (*i, b)));
            }
        }
        let (component, faces) = match boxes.as_slice() {
            [(i, b)] => (Some(*i), Ok(standing::faces_of(b, plate, door))),
            [] if carriers.is_empty() => (None, Err("is no longer in 3D".to_string())),
            [] => (None, Err("has no body in 3D".to_string())),
            several => (None, Err(format!("is in 3D {} times", several.len()))),
        };
        stood.push(Stood { id, name, component, faces });
    }
    stood
}

/// What was left out, each named, those left out for one reason together: `-K1, -K2 (why); -K3 (why)`.
pub(crate) fn left_off(devices: &[(String, String)]) -> String {
    let mut reasons: Vec<(&str, Vec<&str>)> = Vec::new();
    for (name, why) in devices {
        match reasons.iter_mut().find(|(w, _)| w == why) {
            Some((_, names)) => names.push(name),
            None => reasons.push((why, vec![name])),
        }
    }
    reasons.iter().map(|(why, names)| format!("{} ({why})", names.join(", "))).collect::<Vec<_>>().join("; ")
}

/// What a view of the models draws: `members` and nothing nested in them that belongs elsewhere.
pub(crate) fn models(built: &[Built], members: &[(usize, &Built)]) -> Value {
    // A component brings everything nested in it, so one nested in another member is there already, and one that
    // does not belong in this view is hidden.
    let inside = |c: &Built| members.iter().any(|(_, m)| c.is_inside(m));
    let occurrences: Vec<&Vec<Value>> = members.iter().filter(|(_, c)| !inside(c)).map(|(_, c)| &c.path).collect();
    let is_member = |i: usize| members.iter().any(|(m, _)| *m == i);
    let hidden: Vec<&Vec<Value>> = built.iter().enumerate().filter(|(i, c)| inside(c) && !is_member(*i)).map(|(_, c)| &c.path).collect();
    let boxes: Vec<Value> = members.iter().filter_map(|(_, c)| Some(json!({"body": c.set_aside.as_ref()?, "path": c.path}))).collect();
    let mut draws = json!({"source": {"occurrences": occurrences}});
    if !hidden.is_empty() {
        draws["hide"] = json!(hidden);
    }
    if !boxes.is_empty() {
        draws["hide_bodies"] = json!(boxes);
    }
    draws
}
