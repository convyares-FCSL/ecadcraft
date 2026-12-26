//! The plugin's entries that change a design, `import` and `drawing`, run against any [`Host`].
//!
//! # Semantics
//! - **import** reads one panel exchange file from the approved folder: the one named, or with no name the newest in the list
//!   ECADCraft keeps there (`waiting`); `import-selected` takes the row picked in the table of them. In a design that holds the panel already it
//!   brings that up to date (`again`). In any other it makes
//!   every component of [`layout::plan`] (a component per part, its boxes, its properties) and keeps a summary
//!   of the export in the design's plugin data: the exchange file's version, the fingerprint, the enclosure, the plate and door
//!   and each device's id, enclosure, location, tag, description, place, size and part, the runs and cut-outs, and the place in the folder it was read from. Every component carries `ecad.role` and
//!   `ecad.enclosure` (the cabinet's ECAD id); a device's also `ecad.device` (its ECAD id), `ecad.location` and
//!   `ecad.location_id` (its own location's full designation and ECAD id), `ecad.face` (where the import put it; the drawing
//!   does not read it), `ecad.turn` (the turn its box was made at) and, for a 50 mm placeholder, `ecad.placeholder`. A device's and a run's has `ecad.box`, the
//!   feature that makes its box and the sides it was given. A rail's or trunking run's has `ecad.run` (its ECAD id),
//!   `ecad.run_of` (the component itself, so that a copy is known by being another) and `ecad.run_type`. Cut-outs are holes in the plate and the door.
//!   One run is one undo step. It ends by fitting the view, as the panel is far larger than what a new design shows.
//! - **drawing** reads the components back as they are now (the person may have moved them), so the outlines follow the 3D
//!   layout, not the export. It brings the drawing of the asked detail up to date (`page`), made the first time: the plate's
//!   front view and, when there is a door, the door seen from outside, both at the largest ISO scale at which each whole view
//!   (everything in it, wherever it was moved) fits its share of the sheet. The views draw one plain box per part (`outline`)
//!   or the models themselves. Each device's box is projected to an outline in the view of every face it stands on now
//!   (`standing`), with the bodies of any model nested in its component (`design`), from where the view stands now.
//! - It writes the DXF and its map beside the exchange file the panel was imported from, under the same name, so a drawing goes
//!   back to its own project whatever else is waiting. A design imported from text has no such place and is refused with files. The outline's DXF comes as text and gets each tag and
//!   view title as text (`dxf_tags`); full detail is written by SolidCraft itself, so its size is no matter. Either way a DXF
//!   that cannot be replaced leaves the earlier pair.
//! - SolidCraft puts each file in place whole, but one after the other, and its own export at once. So the map comes last and
//!   names its DXF by length and SHA-256 (by length alone when it is too large to read back, [`READ_BACK_BYTES`]); ECAD refuses
//!   a pair that does not agree.
//! - Every device in the map has its enclosure and location: as exported, or, for one the export does not hold (copied from
//!   another design), as its component carries them. One that carries none, or another cabinet's, is named as not drawn.
//! - The map's `built_from` is the fingerprint of the export the panel was imported from; a device with no tag has none in the
//!   map. It also says, for each device of the export, its place, size and part as exported and as they are in 3D now. Its
//!   drawing area is the views and their titles with a little paper round them, or, with anything of the person's on the
//!   sheet, all of the space inside SolidCraft's sheet border, so ECAD crops the border off.
//! - The `message` says how many devices it drew, names every other device of the panel with why it is not on the sheet, and
//!   says what else the person should know: a drawing made again, a view past its place, a device in both views.
//! - Both check the work fits the commands one run may make ([`MAX_COMMANDS`])
//!   before changing anything. `drawing` checks its reply fits SolidCraft's 1 MiB result limit
//!   ([`MAX_REPLY_BYTES`]) before writing a file.
//! - A file the approved folder refuses is reported with the approval it needs and how to do without it. One that is not there is
//!   named with the folder looked in.
//!
//! Excludes: the projection itself (`projection`) and the map's shape (`drawing_map`).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use crate::again;
use crate::design::{self, Built, Design};
use crate::drawing_map::{BuiltDevice, DxfMark, Home, LooksAt, Map, MapDevice, MapView, State};
use crate::dxf_tags::{self, Tag};
use crate::exchange::{self, Exchange, Face, Run, Shape};
use crate::layout::{self, Block, Hole, Role};
use crate::outline::{self, Outline, Piece};
use crate::page::{Page, Stands};
use crate::projection::fitting_scale;
use crate::standing::{self, Sheet};
use crate::waiting::{self, Place, project_word};
use crate::{Error, Host};

/// The folder grant the plugin reads exchange files from and writes drawings to.
pub const GRANT: &str = "panel";
/// Most commands one run makes, so a panel of any size ends in good time. SolidCraft's own limit is far above it, as both
/// entries are long jobs.
pub const MAX_COMMANDS: usize = 4000;
/// The plugin's name and version, as the drawing map's `made_by` gives it.
pub const MADE_BY: &str = concat!("SolidCraft with ECAD panel plugin ", env!("CARGO_PKG_VERSION"));
/// Smallest box side made, so a device with a zero size still has a body.
const MIN_SIDE_MM: f64 = 0.1;
/// Paper margin round each view, in millimetres.
const MARGIN_MM: f64 = 15.0;
/// Most progress reports `import` makes: SolidCraft counts each as a command.
const REPORTS: usize = 50;
/// Commands `drawing` makes besides reading the design, drawing the outline and writing the tags.
const OTHER_COMMANDS: usize = 32;
/// Largest reply one run may give back: SolidCraft's limit on a plugin's result.
pub const MAX_REPLY_BYTES: usize = 1024 * 1024;
/// Largest file SolidCraft lets a plugin read.
const READ_BACK_BYTES: u64 = 1024 * 1024;
/// Largest DXF ECAD reads for a drawing from 3D.
const ECAD_READS_BYTES: u64 = 16 * 1024 * 1024;
/// How far, in sheet millimetres, a view may reach past its place before the reply says so.
const FIT_SLACK_MM: f64 = 0.5;
/// Paper kept round the views in the map's drawing area, in millimetres.
const AREA_MARGIN_MM: f64 = 2.0;
/// How far inside the paper's edges the drawing area always stays, in millimetres: past SolidCraft's sheet
/// border (10 mm in) and the zone marks outside it.
const AREA_INSET_MM: f64 = 12.0;

/// The title written under a view on the sheet.
fn title_of(looks: LooksAt) -> &'static str {
    match looks {
        LooksAt::Plate => "Mounting plate",
        LooksAt::Door => "Door",
    }
}

/// `n` and the noun, singular or plural.
pub(crate) fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// A refused file, with which approval it needs and how to do without one.
pub(crate) fn granted<T>(r: Result<T, Error>, without: &str) -> Result<T, Error> {
    r.map_err(|e| match e {
        Error::Permission(s) => Error::Permission(format!("{s}: approve the folder `{GRANT}` when installing ECAD Panel, open Panels > 3D in ECADCraft if that folder was deleted (it is made again), or {without}")),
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
                let bytes = granted(read, "give the exchange file's content to the entry `import-text` as `exchange`")?;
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

/// Device `d` as the export gives it.
pub(crate) fn exported(d: &exchange::Device) -> State {
    State {
        placement: d.placement.as_ref().map(|p| (p.face, p.at, p.rail.clone())),
        size: d.size,
        manufacturer: d.part.manufacturer.clone(),
        manufacturer_part_no: d.part.manufacturer_part_no.clone(),
    }
}

/// What the design keeps of the export it was built from and of where its files are. Each `agreed` is the place in this export, as a
/// first import takes them all.
pub(crate) fn summary(x: &Exchange, place: Option<&Place>) -> Value {
    let devices: Vec<Value> = (x.devices.iter())
        .map(|d| {
            let agreed = d.placement.as_ref().map(|p| json!({"face": p.face.word(), "at": p.at, "turn": p.turn}));
            let turn = d.placement.as_ref().map(|p| p.turn);
            json!({"id": d.id, "enclosure": d.enclosure, "location": d.location, "tag": d.tag, "description": d.description, "exported": exported(d).to_json(), "turn": turn, "agreed": agreed})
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

/// Everything the plugin keeps in the design: `panel` (the export it was built from), `drawings` (one per detail) and
/// `outline` (its component).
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

/// Every device of the export kept in `panel` ([`summary`]), with its state in 3D now: its box on the face it stands
/// on, no place for one on neither face or in several components, and its part number.
fn built_devices(panel: &Value, stood: &[Stood], built: &[Built]) -> Vec<BuiltDevice> {
    let side = |v: &Value| Some([v.get(0)?.as_f64()?, v.get(1)?.as_f64()?]);
    let plate = side(&panel["plate"]).unwrap_or_default();
    let door = side(&panel["door"]).unwrap_or(plate);
    let state = |d: &Value, s: &Stood| -> Option<State> {
        let (c, b) = s.component.and_then(|i| built.get(i)).and_then(|c| Some((c, c.block()?)))?;
        let [x, y, z] = b.size();
        // The box as it stands is the device's own size, turned or not: a part put in by hand may stand either way, so the way
        // nearer the exported size counts. A placeholder's size says nothing.
        let own = side(&d["exported"]["size"]).unwrap_or([x, z]);
        let off = |w: f64, h: f64| (w - own[0]).abs() + (h - own[1]).abs();
        let (w, h) = if off(z, x) < off(x, z) { (z, x) } else { (x, z) };
        // The map holds one place: for a device on both faces, the one ECAD has it on.
        let on = s.faces.as_ref().ok().and_then(|f| f.iter().find(|f| d["exported"]["placement"]["face"] == face_word(Some(**f))).or(f.first()));
        Some(State {
            placement: on.map(|f| (*f, layout::centre_on(*f, &b, plate, door), None)),
            size: d["exported"]["size"].is_array().then_some([w, h, y]),
            manufacturer: None,
            manufacturer_part_no: c.manufacturer_part_no.clone(),
        })
    };
    // In several components: it is there, but which place, size and part are its own is not known.
    let several = |id: &str| built.iter().any(|c| c.device.as_deref() == Some(id) && !c.bodies.is_empty()).then(State::default);
    let kept = panel["devices"].as_array().into_iter().flatten();
    kept.filter_map(|d| {
        let id = d["id"].as_str()?;
        let s = stood.iter().find(|s| s.id == id);
        Some(BuiltDevice {
            id: id.to_string(),
            home: home_in(d)?,
            exported: d.get("exported")?.clone(),
            in_3d: s.and_then(|s| state(d, s)).or_else(|| several(id)),
        })
    })
    .collect()
}

/// One device of the panel and where it stands in 3D now.
#[derive(Debug, Clone)]
pub(crate) struct Stood {
    pub(crate) id: String,
    /// Its tag, or its id with none.
    pub(crate) name: String,
    tag: Option<String>,
    /// Its enclosure and location; `None` only for a device on no face.
    home: Option<Home>,
    /// The one component that is this device, by its place in the list read.
    pub(crate) component: Option<usize>,
    /// The faces it is on, or why it is on none.
    pub(crate) faces: Result<&'static [Face], String>,
}

/// The enclosure and location of a device of the export, as [`summary`] keeps them.
fn home_in(d: &Value) -> Option<Home> {
    serde_json::from_value(json!({"enclosure": d["enclosure"], "location": d["location"]})).ok()
}

/// Every device kept in `panel`, then any other that carries an ECAD id, each with where it stands. A device's box
/// left from the import is set aside in `built` when its model is there too. One the export does not hold belongs where
/// its component says: with no cabinet and location on it, or another cabinet's, it is on no face.
pub(crate) fn stand(panel: &Value, built: &mut [Built], plate: &Sheet, door: &Sheet) -> Vec<Stood> {
    let mut devices: Vec<(String, Option<String>, Option<Home>)> = Vec::new();
    for d in panel["devices"].as_array().into_iter().flatten() {
        if let Some(id) = d["id"].as_str() {
            devices.push((id.to_string(), d["tag"].as_str().map(str::to_string), home_in(d)));
        }
    }
    let mut holders: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, c) in built.iter().enumerate().filter(|(_, c)| c.role == "device") {
        if let Some(id) = &c.device {
            holders.entry(id.clone()).or_default().push(i);
        }
    }
    let known: BTreeSet<String> = devices.iter().map(|(id, _, _)| id.clone()).collect();
    for (id, carriers) in holders.iter().filter(|(id, _)| !known.contains(*id)) {
        let home = carriers.first().and_then(|i| built.get(*i)).and_then(|c| c.home.clone());
        devices.push((id.clone(), None, home));
    }
    let mut stood = Vec::new();
    for (id, tag, home) in devices {
        let name = tag.clone().unwrap_or_else(|| id.clone());
        let carriers = holders.get(&id).map(Vec::as_slice).unwrap_or_default();
        let mut boxes = Vec::new();
        for i in carriers {
            if let Some(c) = built.get_mut(*i) {
                c.set_box_aside(&name);
                boxes.extend(c.block().map(|b| (*i, b)));
            }
        }
        let (component, faces) = match boxes.as_slice() {
            [(i, b)] => (Some(*i), standing::faces_of(b, plate, door)),
            [] if carriers.is_empty() => (None, Err("is no longer in 3D".to_string())),
            [] => (None, Err("has no body in 3D".to_string())),
            several => (None, Err(format!("is in 3D {} times", several.len()))),
        };
        let faces = faces.and_then(|f| match &home {
            None => Err("carries no ECAD location, as it did not come from this panel's import".to_string()),
            Some(h) if panel["enclosure"] != h.enclosure.as_str() => Err(format!("belongs to another cabinet, at {}", h.location.designation)),
            Some(_) => Ok(f),
        });
        stood.push(Stood { id, name, tag, home, component, faces });
    }
    stood
}

/// The devices left off the sheet, each named, those left off for one reason together: `-K1, -K2 (why); -K3 (why)`.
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

/// How much of each part the DXF shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Detail {
    /// One plain box per part (`outline`).
    Outline,
    /// Every line of the models, as SolidCraft draws them.
    Full,
}

impl Detail {
    fn of(params: &Value) -> Result<Detail, Error> {
        match params.get("detail").filter(|v| !v.is_null()).map(Value::as_str) {
            None | Some(Some("outline")) => Ok(Detail::Outline),
            Some(Some("full")) => Ok(Detail::Full),
            Some(_) => Err(Error::invalid("detail", "one of outline and full")),
        }
    }

    fn word(self) -> &'static str {
        match self {
            Detail::Outline => "outline",
            Detail::Full => "full",
        }
    }
}

/// How to have a drawing whose DXF is too large to pass back as text.
fn ways_out(detail: Detail) -> &'static str {
    match detail {
        Detail::Outline => "run drawing with `include_dxf: false` and read the files it writes",
        Detail::Full => {
            "run drawing with `include_dxf: false` and `files: true`, which writes the DXF as a file of any size, or with `detail: outline`, which is small"
        }
    }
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

/// The sheet as SolidCraft exports it, as text, with the tags and titles in it as text.
fn export_text(host: &mut dyn Host, sheet: &Value, detail: Detail, tags: &[Tag], titles: &[Tag]) -> Result<String, Error> {
    let exported = host.run("drawing.export", &json!({"sheet": sheet, "format": "dxf"})).map_err(|e| match e {
        Error::Limit(s) if detail == Detail::Full => {
            Error::Limit(format!("in full detail the DXF is too large to pass back as text ({s}): {}", ways_out(detail)))
        }
        Error::Limit(s) => Error::Limit(format!(
            "this panel has too many parts for the outline, which SolidCraft passes back as text of at most 1 MiB ({s}): draw with `detail: full`, which goes by file"
        )),
        other => other,
    })?;
    let dxf = exported["dxf"].as_str().ok_or_else(|| Error::command("drawing.export", "its reply holds no DXF"))?;
    dxf_tags::add(dxf, tags, titles)
}

/// The mark of the DXF `name` that SolidCraft wrote, `bytes` long: with its hash when it is small enough to read back.
fn mark_of_file(host: &mut dyn Host, name: &str, bytes: u64) -> Result<DxfMark, Error> {
    // SolidCraft ends a run that reads a larger file.
    if bytes > READ_BACK_BYTES { Ok(DxfMark::of_length(bytes)) } else { Ok(DxfMark::of(&host.read_file(GRANT, name)?)) }
}

/// The sheet in full detail as `<name>` in the approved folder, written by SolidCraft itself, so of any size; its size in
/// bytes.
fn full_to_file(host: &mut dyn Host, sheet: &Value, name: &str) -> Result<u64, Error> {
    let path = format!("grant:{GRANT}/{name}");
    host.run("drawing.export", &json!({"sheet": sheet, "format": "dxf", "path": path})).and_then(|r| r["bytes"].as_u64().ok_or_else(|| Error::command("drawing.export", "its reply gives no size"))).map_err(|e| match e {
        Error::Permission(s) => Error::Permission(format!(
            "{s}: in full detail SolidCraft writes the DXF itself, so install ECAD Panel again and approve both `file` commands and the folder `{GRANT}` (read and write), or draw with `detail: outline`, which needs only the folder"
        )),
        Error::Command { command, reason } => {
            Error::Command { command, reason: format!("{name} could not be written, so the earlier drawing and its map are left as they were: {reason}") }
        }
        other => other,
    })
}

/// The faces of a panel a view may look at.
struct Panel<'a> {
    design: &'a Design,
    stood: &'a [Stood],
    blocks: &'a [Option<Block>],
}

impl Panel<'_> {
    /// The components on the face `looks` looks at that have a body, each with its place in the list read.
    fn members(&self, looks: LooksAt) -> Vec<(usize, &Built)> {
        let face = match looks {
            LooksAt::Plate => Face::Plate,
            LooksAt::Door => Face::Door,
        };
        let on = |i: usize, c: &Built| match c.role.as_str() {
            "plate" | "plate runs" | "plate run" => face == Face::Plate,
            "door" | "door runs" | "door run" => face == Face::Door,
            "device" => self.stood.iter().any(|s| s.component == Some(i) && s.faces.as_ref().is_ok_and(|f| f.contains(&face))),
            _ => false,
        };
        self.design.built.iter().enumerate().filter(|(i, c)| self.block(*i).is_some() && on(*i, c)).collect()
    }

    fn block(&self, i: usize) -> Option<&Block> {
        self.blocks.get(i).and_then(Option::as_ref)
    }

    fn has(&self, role: &str) -> bool {
        self.design.built.iter().enumerate().any(|(i, c)| c.role == role && self.block(i).is_some())
    }
}

/// `drawing`: bring the panel's drawing in this design up to date, made the first time, and write its DXF and map.
///
/// # Errors
/// `unsupported` for a design with no imported panel or one imported from an older export, with files to write and no place kept for them, with neither its mounting plate
/// nor its door in 3D, with both of the drawing's views deleted, with a view kept of a face that is no longer in 3D, or, for the outline, with changes its active configuration does not hold; `limit` when
/// the reply (the map, and the DXF when asked for) would pass SolidCraft's 1 MiB result limit ([`MAX_REPLY_BYTES`]),
/// checked before any file is written; whatever a command or the approved folder refuses.
pub fn drawing(host: &mut dyn Host, params: &Value) -> Result<Value, Error> {
    let mut document = document(host)?;
    let panel = Some(document["panel"].clone())
        .filter(Value::is_object)
        .ok_or_else(|| Error::Unsupported("this design holds no panel imported from ECAD: run the plugin's import entry first".into()))?;
    if panel["version"] != exchange::VERSION {
        return Err(Error::Unsupported(
            "this panel was imported from a file of an older ECADCraft: export the panel again and import it into a new design".into(),
        ));
    }
    let location = panel["location"].as_str().unwrap_or("panel").to_string();
    let fingerprint = panel["fingerprint"].as_str().unwrap_or_default().to_string();
    let enclosure = panel["enclosure"].as_str().unwrap_or_default().to_string();
    let write_files = params.get("files").and_then(Value::as_bool).unwrap_or(true);
    let include_dxf = params.get("include_dxf").and_then(Value::as_bool).unwrap_or(false);
    let place = Place::kept(&panel["place"]);
    if write_files && place.is_none() {
        return Err(Error::Unsupported(
            "this design does not say which project of the exchange folder it belongs to, so its drawing has nowhere to go: run Export for 3D in ECADCraft and import the panel from the list into a new design (an agent that imported it as text runs drawing with `files: false` and `include_dxf: true`)".into(),
        ));
    }
    let detail = Detail::of(params)?;
    let paper = params.get("paper").and_then(Value::as_str).unwrap_or("a3");
    if !matches!(paper, "a4" | "a3" | "a2" | "a1" | "a0") {
        return Err(Error::invalid("paper", "one of a4, a3, a2, a1 and a0"));
    }

    // The components as they are now, and the faces each device stands on.
    let mut design = design::read(host, outline::component_of(&document["outline"]))?;
    let sheet_of = |built: &[Built], role: &str, name: &str| {
        let parts: Vec<Block> = built.iter().filter(|c| c.role == role).flat_map(|c| c.bodies.iter().map(|b| b.block.clone())).collect();
        Sheet::of(name, &parts)
    };
    let plate = sheet_of(&design.built, "plate", "mounting plate");
    let has_door = panel["door"].is_array() || design.built.iter().any(|c| c.role == "door");
    let door = if has_door { sheet_of(&design.built, "door", "door") } else { Sheet::Absent };
    let stood = stand(&panel, &mut design.built, &plate, &door);
    let blocks: Vec<Option<Block>> = design.built.iter().map(Built::block).collect();
    let on = Panel { design: &design, stood: &stood, blocks: &blocks };
    if !on.has("plate") && !on.has("door") {
        return Err(Error::Unsupported(
            "neither the mounting plate nor the door has a body in 3D, so no device can be drawn on them: put the plate's model in the component `Mounting plate` and the door's in `Door`".into(),
        ));
    }
    let mut faces = vec![LooksAt::Plate];
    if on.has("door") {
        faces.push(LooksAt::Door);
    }

    // The drawing itself: each detail has its own, so changing the detail leaves the other as the person has it.
    let drawings = document["drawings"].take();
    let name = match detail {
        Detail::Outline => format!("Panel {location}"),
        Detail::Full => format!("Panel {location} in full detail"),
    };
    let mut page = Page::open(host, &drawings[detail.word()], &name, paper)?;
    let mut notes: Vec<String> = Vec::new();
    if page.remade {
        notes.push("the drawing made before was deleted, so it was made again".into());
    }
    let deleted: Vec<LooksAt> = faces.iter().copied().filter(|l| page.deleted(l.word())).collect();
    if deleted.len() == faces.len() {
        return Err(Error::Unsupported(format!(
            "every view ECAD Panel made was deleted from the drawing {}: undo that, or delete the drawing and run this again to have it made anew",
            page.name
        )));
    }
    faces.retain(|l| !deleted.contains(l));
    // A view kept from before whose face has nothing left would go to ECAD as it was.
    for looks in [LooksAt::Plate, LooksAt::Door] {
        if page.holds(looks.word()) && (!faces.contains(&looks) || on.members(looks).is_empty()) {
            let (face, component) = match looks {
                LooksAt::Plate => ("mounting plate", "Mounting plate"),
                LooksAt::Door => ("door", "Door"),
            };
            return Err(Error::Unsupported(format!(
                "the {face} has no body in 3D now, but the drawing {} still has its view: put its model in the component `{component}`, or delete that view from the drawing, and run this again",
                page.name
            )));
        }
    }
    // The configurations, when the outline has a row of its own among them or is about to.
    let table = if detail == Detail::Outline || !document["outline"]["row"].is_null() { host.run("config.table", &json!({}))? } else { Value::Null };
    if outline::drawn_in_own_row(&document["outline"], &table) {
        notes.push("the configuration `ECAD outline` is active and another one differs from it, so the panel is drawn as `ECAD outline` has it: activate your own configuration and draw again".into());
    }

    // One scale for the views made now, the largest that fits each one's share of the sheet. A view draws everything in
    // it, so its size is the box round all its members (a run longer than the plate, a device moved past its edge), not
    // its largest part.
    let size = page.size;
    let shares = (faces.len() + deleted.len()) as f64;
    let share = [(size[0] - MARGIN_MM * (shares + 1.0)) / shares, size[1] - 2.0 * MARGIN_MM];
    let mut need = [1.0_f64, 1.0_f64];
    for looks in &faces {
        if let Some(b) = Block::around("view", on.members(*looks).iter().filter_map(|(i, _)| on.block(*i))) {
            let [x, _, z] = b.size();
            need = [need[0].max(x), need[1].max(z)];
        }
    }
    let (scale_text, _) = fitting_scale(need, share);

    // What is left of the run's commands for the outline's boxes and then the tags.
    let mut room = MAX_COMMANDS.saturating_sub(design.commands + OTHER_COMMANDS);
    let mut plain = None;
    if detail == Detail::Outline {
        let wanted: Vec<(LooksAt, Vec<Piece>)> = (faces.iter())
            .map(|l| {
                let face = match l {
                    LooksAt::Plate => &plate,
                    LooksAt::Door => &door,
                };
                (*l, outline::pieces(&on.members(*l), face.block()))
            })
            .collect();
        // A box that changes face is taken out and made again.
        let boxes = 2 * wanted.iter().map(|(_, p)| p.len()).sum::<usize>();
        if boxes > room {
            return Err(Error::Unsupported(format!(
                "the outline needs about {boxes} more SolidCraft commands and this run has {room} of its {MAX_COMMANDS} left: draw in full detail"
            )));
        }
        room -= boxes;
        let mut o = Outline::update(host, &document["outline"], table, &design, &wanted)?;
        if faces.iter().any(|l| page.needs(l.word(), &o.view_of(*l))) {
            o.show(host)?;
        }
        plain = Some(o);
    }

    let mut views = Vec::new();
    let mut drawn: BTreeSet<&str> = BTreeSet::new();
    let mut tags: Vec<(Stands, Tag)> = Vec::new();
    let mut titles: Vec<(LooksAt, Stands, Tag)> = Vec::new();
    let mut scales: Vec<String> = Vec::new();
    let mut area_lo = [f64::INFINITY; 2];
    let mut area_hi = [f64::NEG_INFINITY; 2];
    for looks in &faces {
        let members = on.members(*looks);
        if members.is_empty() {
            continue;
        }
        let left = MARGIN_MM + if *looks == LooksAt::Door { share[0] + MARGIN_MM } else { 0.0 };
        // Like the place and scale, the style is the person's from then on.
        let place = json!({"scale": scale_text, "position_mm": [left + share[0] / 2.0, size[1] / 2.0], "visual_style": "visible"});
        let draws = plain.as_ref().map_or_else(|| models(&design.built, &members), |o| o.view_of(*looks));
        let made_now = page.new;
        let stands = page.view(host, looks.word(), draws, &place)?;
        let (lo, hi) = (stands.frame.boundary_min, stands.frame.boundary_max);
        if !scales.contains(&stands.scale_text) {
            scales.push(stands.scale_text.clone());
        }
        let past = |a: f64, b: f64| a > b + FIT_SLACK_MM;
        let (word, edges) = (looks.word(), if made_now { [left, left + share[0]] } else { [0.0, size[0]] });
        if past(edges[0], lo[0]) || past(hi[0], edges[1]) || past(0.0, lo[1]) || past(hi[1], size[1]) {
            notes.push(format!("the {word} view runs past its place on the sheet, so it may overlap the next view or be cut at the edge"));
        }
        // The view's title under it, which the drawing area takes in so ECAD shows it.
        let title = dxf_tags::title_under(title_of(*looks), lo, hi, AREA_INSET_MM + AREA_MARGIN_MM + dxf_tags::TITLE_HEIGHT_MM / 2.0);
        let mut reach = vec![(lo, hi)];
        if let Some(t) = page.title(host, word, &stands, title)? {
            let half = [t.text.chars().count() as f64 * dxf_tags::WIDTH_PER_HEIGHT * t.height / 2.0, t.height / 2.0];
            reach.push(([t.at[0] - half[0], t.at[1] - half[1]], [t.at[0] + half[0], t.at[1] + half[1]]));
            titles.push((*looks, stands.clone(), t));
        }
        for (lo, hi) in reach {
            for k in 0..2 {
                area_lo[k] = area_lo[k].min(lo[k]);
                area_hi[k] = area_hi[k].max(hi[k]);
            }
        }
        let mut devices = Vec::new();
        for s in &stood {
            let Some((i, _)) = members.iter().find(|(i, _)| s.component == Some(*i)) else { continue };
            let (Some(outline), Some(home)) = (on.block(*i).and_then(|b| stands.frame.outline(b, size)), &s.home) else { continue };
            // A device with no tag has none in the map: its name in 3D is its id, never a tag.
            if let Some(t) = s.tag.as_deref().and_then(|t| dxf_tags::tag_in(t, &outline)) {
                tags.push((stands.clone(), t));
            }
            devices.push(MapDevice { id: s.id.clone(), home: home.clone(), tag: s.tag.clone(), outline });
            drawn.insert(&s.id);
        }
        let view_name = match looks {
            LooksAt::Plate => "Plate",
            LooksAt::Door => "Door",
        };
        views.push(MapView { name: view_name.to_string(), looks_at: *looks, scale: stands.frame.scale, devices });
    }
    if let Some(o) = plain.as_mut() {
        o.hide(host)?;
        if o.remade {
            let status = host.run("drawing.status", &json!({}))?;
            let lost = status["dimensions"].as_array().into_iter().flatten().filter(|d| d["status"] == "lost").count();
            let lost = if lost > 0 {
                format!("; {} on this drawing no longer finds what it measured", count(lost, "dimension", "dimensions"))
            } else {
                String::new()
            };
            notes.push(format!("some or all of the component `ECAD outline` was deleted, so it was made again{lost}"));
        }
        document["outline"] = o.to_json();
    }

    // The views' area, a little paper round it, kept inside the sheet's border so ECAD crops the border off. With anything
    // of the person's on the sheet, all of the space inside the border, so nothing of theirs is cut away.
    let edge = |v: f64, k: usize| v.clamp(AREA_INSET_MM, size[k] - AREA_INSET_MM);
    let drawing_area = if page.has_more {
        Some([[edge(0.0, 0), edge(0.0, 1)], [edge(size[0], 0), edge(size[1], 1)]])
    } else {
        (area_lo[0] <= area_hi[0]).then(|| {
            [
                [edge(area_lo[0] - AREA_MARGIN_MM, 0), edge(area_lo[1] - AREA_MARGIN_MM, 1)],
                [edge(area_hi[0] + AREA_MARGIN_MM, 0), edge(area_hi[1] + AREA_MARGIN_MM, 1)],
            ]
        })
    };
    let drawing_area = drawing_area.filter(|[a, b]| b[0] > a[0] && b[1] > a[1]);
    let mut map = Map {
        made_by: MADE_BY.into(),
        built_from: fingerprint,
        dxf: None,
        enclosure,
        sheet_name: page.name.clone(),
        sheet_size: size,
        drawing_area,
        views,
        devices: built_devices(&panel, &stood, &design.built),
    };

    // The DXF is the sheet's own export, so what SolidCraft shows is what is sent. As text it has the tags and titles as
    // text; as a file it has the titles as SolidCraft writes them and no tags, which ECAD draws from the map either way.
    let as_text = detail == Detail::Outline || include_dxf;
    let dxf = if as_text {
        page.lift(host, true)?;
        let texts = |of: &mut dyn Iterator<Item = &Tag>| of.cloned().collect::<Vec<Tag>>();
        let (t, v) = (texts(&mut tags.iter().map(|(_, t)| t)), texts(&mut titles.iter().map(|(_, _, t)| t)));
        Some(export_text(host, &page.sheet, detail, &t, &v)?)
    } else {
        page.lift(host, false)?;
        None
    };
    // SolidCraft writes the full detail later: until then the map's size allows for its mark.
    let to_come = (write_files && detail == Detail::Full).then(|| DxfMark { bytes: ECAD_READS_BYTES, sha256: Some("0".repeat(64)) });
    map.dxf = to_come.or_else(|| dxf.as_ref().map(|text| DxfMark::of(text.as_bytes())));
    for (looks, stands, t) in &titles {
        page.put_title(host, looks.word(), stands, t)?;
    }

    let place = place.filter(|_| write_files);
    let files: Vec<String> = place.iter().flat_map(|p| [".dxf", ".map.json"].map(|ending| p.file(ending))).collect();
    let off_sheet: Vec<(String, String)> = stood
        .iter()
        .filter(|s| !drawn.contains(s.id.as_str()))
        .map(|s| {
            let gone = s.faces.as_ref().is_ok_and(|f| {
                let face = |l: &LooksAt| if *l == LooksAt::Plate { Face::Plate } else { Face::Door };
                deleted.iter().any(|l| f.contains(&face(l)))
            });
            let why = if gone { "its view was deleted from the sheet" } else { "shows no outline on the sheet" };
            (s.name.clone(), s.faces.as_ref().err().cloned().unwrap_or_else(|| why.into()))
        })
        .collect();

    let mut words = format!("Drew {} at {} with {}", page.name, scales.join(" and "), count(drawn.len(), "device", "devices"));
    if stood.is_empty() {
        words.push_str("; the panel has no devices");
    }
    if !off_sheet.is_empty() {
        let verb = if off_sheet.len() == 1 { "is" } else { "are" };
        words.push_str(&format!("; {} {verb} not on the sheet: {}", count(off_sheet.len(), "device", "devices"), left_off(&off_sheet)));
    }
    let on_both: Vec<&str> = stood.iter().filter(|s| s.faces.as_ref().is_ok_and(|f| f.len() > 1)).map(|s| s.name.as_str()).collect();
    if !on_both.is_empty() {
        words.push_str(&format!("; on both the mounting plate and the door, as it reaches both: {}", on_both.join(", ")));
    }
    let modelled: Vec<&str> = (stood.iter())
        .filter(|s| s.component.and_then(|i| design.built.get(i)).is_some_and(|c| c.set_aside.is_some()))
        .map(|s| s.name.as_str())
        .collect();
    if !modelled.is_empty() {
        words.push_str(&format!("; the import's box is left out where a model is there too: {}", modelled.join(", ")));
    }
    let tags_on_sheet = 2 * tags.len() <= room;
    if !tags_on_sheet {
        notes.push("SolidCraft's own sheet shows no tags, as the panel has too many for one run (ECAD shows them all)".into());
    }
    for n in &notes {
        words.push_str(&format!("; {n}"));
    }
    words.push('.');
    let mut reply = json!({
        "drawing": page.name,
        "sheet": page.sheet,
        "scale": scales.first(),
        "detail": detail.word(),
        "devices_drawn": drawn.len(),
        "not_drawn": off_sheet.iter().map(|(name, _)| name).collect::<Vec<_>>(),
        "files": files,
        "map": map.to_json(),
        "message": words,
    });
    if let Some(text) = dxf.as_ref().filter(|_| include_dxf) {
        reply["dxf"] = json!(text);
    }
    // Checked before any file is written: a refused run keeps none of its files.
    let bytes = reply.to_string().len();
    if bytes > MAX_REPLY_BYTES {
        let kib = |n: usize| n.div_ceil(1024);
        return Err(Error::Limit(if let Some(text) = dxf.as_ref().filter(|_| include_dxf) {
            format!(
                "the DXF ({} KiB) and the map make a reply of {} KiB, past SolidCraft's 1 MiB limit on a plugin's result: {}",
                kib(text.len()),
                kib(bytes),
                ways_out(detail)
            )
        } else {
            format!("the drawing map makes a reply of {} KiB, past SolidCraft's 1 MiB limit on a plugin's result: draw a smaller panel", kib(bytes))
        }));
    }
    let mut keep = |host: &mut dyn Host, page: &Page| {
        document["drawings"] = drawings.clone();
        document["drawings"][detail.word()] = page.to_json();
        host.run("storage.set", &json!({"document": document})).map(|_| ())
    };
    keep(host, &page)?;
    if let [dxf_name, map_name] = files.as_slice() {
        // SolidCraft publishes what a plugin writes when the run has succeeded, in the order written, and stops at the
        // first file it cannot replace; what its own export writes is there at once. So the DXF, which another program may
        // hold open, comes first either way: published before the map, or exported while the map is still held back. When
        // it cannot be written, the earlier pair is left as it was. A run stopped after the export (Cancel, a limit)
        // leaves the new DXF beside the earlier map, which names another DXF, so ECAD refuses the two and says why.
        let without = "run drawing with `files: false` and `include_dxf: true`";
        match (detail, &dxf) {
            (Detail::Outline, Some(text)) => {
                granted(host.write_file(GRANT, dxf_name, text.as_bytes()), without)?;
                granted(host.write_file(GRANT, map_name, &map.to_file()?), without)?;
            }
            // The export cannot be taken back, so only the map's mark and the tags follow it. The map is written before it as
            // well: that makes the project's subfolder, which the export needs, and finds a folder that refuses files first.
            _ => {
                granted(host.write_file(GRANT, map_name, &map.to_file()?), without)?;
                let bytes = full_to_file(host, &page.sheet, dxf_name)?;
                map.dxf = Some(mark_of_file(host, dxf_name, bytes)?);
                granted(host.write_file(GRANT, map_name, &map.to_file()?), without)?;
                reply["map"] = map.to_json();
                if bytes > ECAD_READS_BYTES {
                    words.push_str(&format!(
                        " {dxf_name} is {} MB and ECAD reads at most {} MB: draw with `detail: outline`.",
                        bytes.div_ceil(1024 * 1024),
                        ECAD_READS_BYTES / (1024 * 1024)
                    ));
                }
            }
        }
    }
    // After the export, so they are on SolidCraft's sheet as ECAD will show them and not twice in ECAD, which draws the tags
    // from the map. The DXF is written by now, so a tag the sheet refuses is said and does not undo the run.
    if tags_on_sheet {
        let mut lacks = false;
        for (stands, t) in &tags {
            match page.put_tag(host, stands, t) {
                Ok(()) => {}
                Err(Error::Command { .. }) => lacks = true,
                Err(e) => return Err(e),
            }
        }
        // A tag that is not kept as the plugin's would count as the person's, so then none stays.
        if keep(host, &page).is_err() {
            page.lift(host, false)?;
            lacks = true;
        }
        if lacks {
            words.push_str(" SolidCraft's own sheet lacks some of the tags.");
        }
    }
    reply["message"] = json!(words);
    Ok(reply)
}
