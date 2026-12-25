//! The plugin's two entries, `import` and `drawing`, run against any [`Host`].
//!
//! # Semantics
//! - **import** reads one panel exchange file, refuses a design that already holds an imported panel, makes
//!   every component of [`layout::plan`] (a component per part, its boxes, its properties) and keeps a summary
//!   of the export in the design's plugin data: the fingerprint, the enclosure, the plate and door and each
//!   device's id, tag, turn, place, size and part. Every component carries `ecad.role`; a device's also `ecad.device` (its ECAD id),
//!   `ecad.face` and, for a 50 mm placeholder, `ecad.placeholder`. One run is one undo step.
//! - **drawing** reads the components back as they are now (the person may have moved them), so the outlines
//!   follow the 3D layout, not the export. It makes a drawing `Panel <location>` (replacing one of that name)
//!   with the plate's front view and, when there is a door, the door seen from outside, both at the largest
//!   ISO scale at which each whole view (everything in it, wherever it was moved) fits its share of the sheet;
//!   projects each device's box to an outline in its view; exports the sheet as DXF with each drawn device's tag
//!   added as text in its outline and each view's title ("Mounting plate", "Door") under the view (`dxf_tags`);
//!   and writes `<name>.dxf` and `<name>.map.json` into the approved folder. The map's `built_from` is the
//!   fingerprint of the export the panel was imported from; a device with no tag has no tag in the map. Its
//!   `message` says in words how many devices it drew, which placed devices it could not, and any view that runs
//!   past its place. The map also says, for each device of the export, its place, size and part as exported and as
//!   they are in 3D now, so ECAD can name what was changed on either side. Each map view gives the scale `drawing.view.inspect` reports for it. The map's drawing area
//!   is the views and their titles with a little paper round them, inside SolidCraft's sheet border, so ECAD
//!   crops the border off; SolidCraft has no sheet without a border, and the plugin leaves out its title block.
//! - Both check the work fits the commands one run may make ([`MAX_COMMANDS`], the manifest's `host_calls`)
//!   before changing anything. `drawing` checks its reply fits SolidCraft's 1 MiB result limit
//!   ([`MAX_REPLY_BYTES`]) before writing a file.
//! - A file the approved folder refuses is reported with the approval it needs and how to do without it.
//!
//! Excludes: the projection itself (`projection`) and the map's shape (`drawing_map`).

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::drawing_map::{BuiltDevice, LooksAt, Map, MapDevice, MapView, State};
use crate::dxf_tags::{self, Tag};
use crate::exchange::{self, Exchange, Face};
use crate::layout::{self, Block, Role};
use crate::projection::{ViewFrame, fitting_scale};
use crate::{Error, Host};

/// The folder grant the plugin reads exchange files from and writes drawings to.
pub const GRANT: &str = "panel";
/// Commands one run may make: the manifest's `host_calls`.
pub const MAX_COMMANDS: usize = 4000;
/// The plugin's name and version, as the drawing map's `made_by` gives it.
pub const MADE_BY: &str = concat!("SolidCraft with ECAD panel plugin ", env!("CARGO_PKG_VERSION"));
/// Smallest box side made, so a device with a zero size still has a body.
const MIN_SIDE_MM: f64 = 0.1;
/// Paper margin round each view, in millimetres.
const MARGIN_MM: f64 = 15.0;
/// Largest reply one run may give back: SolidCraft's limit on a plugin's result.
pub const MAX_REPLY_BYTES: usize = 1024 * 1024;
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
fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// A refused file, with which approval it needs and how to do without one.
fn granted<T>(r: Result<T, Error>, without: &str) -> Result<T, Error> {
    r.map_err(|e| match e {
        Error::Permission(s) => Error::Permission(format!("{s}: approve the folder `{GRANT}` when installing ECAD Panel, or {without}")),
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
        Role::Device { .. } => "device",
    }
}

fn face_word(f: Option<Face>) -> &'static str {
    match f {
        Some(Face::Plate) => "plate",
        Some(Face::Door) => "door",
        None => "not in panel",
    }
}

/// The exchange named by `import`'s parameters: `exchange` (its JSON, as text or as an object) or `file` (a
/// path in the approved folder).
fn source(host: &mut dyn Host, params: &Value) -> Result<Exchange, Error> {
    match (params.get("exchange").filter(|v| !v.is_null()), params.get("file").and_then(Value::as_str).filter(|s| !s.is_empty())) {
        (Some(_), Some(_)) => Err(Error::invalid("file", "give the exchange file's text or its file name, not both")),
        (Some(Value::String(text)), None) => exchange::read(text.as_bytes()),
        (Some(v @ Value::Object(_)), None) => exchange::read(v.to_string().as_bytes()),
        (Some(_), None) => Err(Error::invalid("exchange", "the panel exchange file's JSON, as text or as an object")),
        (None, Some(path)) => exchange::read(&granted(host.read_file(GRANT, path), "pass the exchange file's text as `exchange`")?),
        (None, None) => Err(Error::invalid("file", "name the panel exchange file (`*.panel.json`) in the approved folder")),
    }
}

/// Device `d` as the export gives it.
fn exported(d: &exchange::Device) -> State {
    State {
        placement: d.placement.as_ref().map(|p| (face_word(Some(p.face)).to_string(), p.at, p.rail.clone())),
        size: d.size,
        manufacturer: d.part.manufacturer.clone(),
        manufacturer_part_no: d.part.manufacturer_part_no.clone(),
    }
}

/// What the design keeps of the export it was built from.
fn summary(x: &Exchange) -> Value {
    let turn = |d: &exchange::Device| d.placement.as_ref().map_or(0, |p| p.turn);
    let devices: Vec<Value> =
        x.devices.iter().map(|d| json!({"id": d.id, "tag": d.tag, "turn": turn(d), "exported": exported(d).to_json()})).collect();
    json!({
        "fingerprint": x.fingerprint,
        "enclosure": x.enclosure.id,
        "location": x.location_name(),
        "plate": x.enclosure.plate,
        "door": x.enclosure.door,
        "devices": devices,
    })
}

/// The summary of the panel this design holds, if it holds one.
fn stored(host: &mut dyn Host) -> Result<Option<Value>, Error> {
    let reply = host.run("storage.get", &json!({}))?;
    Ok(reply.get("document").and_then(|d| d.get("panel")).filter(|p| p.is_object()).cloned())
}

/// `import`: build the panel of one exchange file.
///
/// # Errors
/// `invalid-input` for a missing or broken file; `unsupported` for a design that already holds an imported
/// panel or a panel too large for one run; whatever a command refuses.
pub fn import(host: &mut dyn Host, params: &Value) -> Result<Value, Error> {
    let x = source(host, params)?;
    if let Some(p) = stored(host)? {
        let loc = p["location"].as_str().unwrap_or("?");
        return Err(Error::Unsupported(format!("this design already holds panel {loc} imported from ECAD: import into a new design")));
    }
    let plan = layout::plan(&x);
    let needed = 3 + plan.pieces.iter().map(|p| 2 + p.blocks.len()).sum::<usize>();
    if needed > MAX_COMMANDS {
        return Err(Error::Unsupported(format!(
            "this panel needs about {needed} SolidCraft commands and one run of the plugin may make {MAX_COMMANDS}: export a smaller enclosure"
        )));
    }
    let total = plan.pieces.len().max(1) as f32;
    let mut placeholders = Vec::new();
    let mut unplaced = Vec::new();
    let mut placed = 0usize;
    for (i, piece) in plan.pieces.iter().enumerate() {
        if host.cancelled() {
            return Err(Error::Cancelled);
        }
        host.progress(i as f32 / total, &piece.name);
        let made = host.run("component.create", &json!({"name": piece.name, "parent": 0, "activate": true}))?;
        let component = made.get("component").cloned().ok_or_else(|| Error::command("component.create", "its reply names no component"))?;
        for b in &piece.blocks {
            let s = b.size().map(|v| v.max(MIN_SIDE_MM));
            host.run("solid.box", &json!({"length": s[0], "width": s[1], "height": s[2], "corner": b.min, "name": b.name, "body_name": b.name}))?;
        }
        let mut props = json!({"ecad.role": role_word(&piece.role)});
        if let Role::Device { id, face, placeholder } = &piece.role {
            props["ecad.device"] = json!(id);
            props["ecad.face"] = json!(face_word(*face));
            if *placeholder {
                props["ecad.placeholder"] = json!(format!("no datasheet size: a {} mm placeholder", layout::PLACEHOLDER_MM));
                placeholders.push(piece.name.clone());
            }
            match face {
                Some(_) => placed += 1,
                None => unplaced.push(piece.name.clone()),
            }
        }
        let mut meta = json!({"component": component, "properties": props});
        if let Some(pn) = &piece.manufacturer_part_no {
            meta["part_number"] = json!(pn);
        }
        host.run("component.metadata.set", &meta)?;
    }
    host.run("component.activate", &json!({"component": 0}))?;
    host.run("storage.set", &json!({"document": {"panel": summary(&x)}}))?;
    host.progress(1.0, "done");
    let cut_outs = x.cut_outs.len() + x.devices.iter().filter(|d| d.cut_out.is_some()).count();
    let mut words = format!("Built panel {} with {}: {placed} in place", x.location_name(), count(x.devices.len(), "device", "devices"));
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
        "enclosure": x.location_name(),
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

/// One component of the design as it is now.
#[derive(Debug, Clone)]
struct Built {
    name: String,
    occurrence: Value,
    role: String,
    device: Option<String>,
    face: Option<String>,
    bodies: Vec<String>,
    manufacturer_part_no: Option<String>,
}

/// Every device of the export kept in `panel` ([`summary`]), with its state in 3D now: its box from `block_of`, on the
/// face it was imported on, and its part number.
fn built_devices(panel: &Value, built: &[Built], block_of: &dyn Fn(&Built) -> Option<Block>) -> Vec<BuiltDevice> {
    let side = |v: &Value| Some([v.get(0)?.as_f64()?, v.get(1)?.as_f64()?]);
    let plate = side(&panel["plate"]).unwrap_or_default();
    let door = side(&panel["door"]).unwrap_or(plate);
    let state = |d: &Value, c: &Built| -> Option<State> {
        let b = block_of(c)?;
        let face = match c.face.as_deref() {
            Some("plate") => Some(Face::Plate),
            Some("door") => Some(Face::Door),
            _ => None,
        };
        let [x, y, z] = b.size();
        // The box as it stands is the device's own size turned; a placeholder's size says nothing.
        let (w, h) = if d["turn"].as_u64().is_some_and(|t| t % 180 == 90) { (z, x) } else { (x, z) };
        Some(State {
            placement: face.map(|f| (face_word(Some(f)).to_string(), layout::centre_on(f, &b, plate, door), None)),
            size: d["exported"]["size"].is_array().then_some([w, h, y]),
            manufacturer: None,
            manufacturer_part_no: c.manufacturer_part_no.clone(),
        })
    };
    let kept = panel["devices"].as_array().into_iter().flatten();
    kept.filter_map(|d| {
        let id = d["id"].as_str()?;
        let c = built.iter().find(|c| c.device.as_deref() == Some(id));
        Some(BuiltDevice { id: id.to_string(), exported: d.get("exported")?.clone(), in_3d: c.and_then(|c| state(d, c)) })
    })
    .collect()
}

/// The file name a drawing is written under: `name` without anything a file name may not hold.
fn file_stem(name: &str) -> String {
    let s: String = name.chars().filter(|c| !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') && !c.is_control()).collect();
    let s = s.trim().trim_matches('.').to_string();
    if s.is_empty() { "panel".into() } else { s }
}

fn bbox_of(v: &Value) -> Option<([f64; 3], [f64; 3])> {
    let p = |v: &Value| -> Option<[f64; 3]> { Some([v.get(0)?.as_f64()?, v.get(1)?.as_f64()?, v.get(2)?.as_f64()?]) };
    Some((p(&v["min"])?, p(&v["max"])?))
}

/// `drawing`: draw the panel this design holds and write its DXF and map.
///
/// # Errors
/// `unsupported` for a design with no imported panel; `limit` when the reply (the map, and the DXF when asked
/// for) would pass SolidCraft's 1 MiB result limit ([`MAX_REPLY_BYTES`]), checked before any file is written;
/// whatever a command or the approved folder refuses (SolidCraft refuses a sheet whose DXF alone passes 1 MiB at
/// `drawing.export`).
pub fn drawing(host: &mut dyn Host, params: &Value) -> Result<Value, Error> {
    let panel = stored(host)?
        .ok_or_else(|| Error::Unsupported("this design holds no panel imported from ECAD: run the plugin's import entry first".into()))?;
    let location = panel["location"].as_str().unwrap_or("panel").to_string();
    let fingerprint = panel["fingerprint"].as_str().unwrap_or_default().to_string();
    let enclosure = panel["enclosure"].as_str().unwrap_or_default().to_string();
    let tags: BTreeMap<String, Option<String>> = panel["devices"]
        .as_array()
        .map(|a| a.iter().filter_map(|d| Some((d["id"].as_str()?.to_string(), d["tag"].as_str().map(str::to_string)))).collect())
        .unwrap_or_default();
    let write_files = params.get("files").and_then(Value::as_bool).unwrap_or(true);
    let include_dxf = params.get("include_dxf").and_then(Value::as_bool).unwrap_or(false);
    let stem = file_stem(params.get("name").and_then(Value::as_str).filter(|s| !s.trim().is_empty()).unwrap_or(&location));
    let paper = params.get("paper").and_then(Value::as_str).unwrap_or("a3");
    if !matches!(paper, "a4" | "a3" | "a2" | "a1" | "a0") {
        return Err(Error::invalid("paper", "one of a4, a3, a2, a1 and a0"));
    }

    // The components as they are now.
    let list = host.run("component.list", &json!({"bodies": true}))?;
    let comps: Vec<Value> = list["components"].as_array().cloned().unwrap_or_default();
    if comps.len() + 16 > MAX_COMMANDS {
        return Err(Error::Unsupported(format!(
            "this design has {} components and one run of the plugin may make {MAX_COMMANDS} commands",
            comps.len()
        )));
    }
    let mut built = Vec::new();
    for c in comps.iter().filter(|c| c["id"].as_i64() != Some(0)) {
        if host.cancelled() {
            return Err(Error::Cancelled);
        }
        let Some(occ) = c["occurrences"].get(0).and_then(|o| o.get("id")).cloned() else { continue };
        let meta = host.run("component.metadata", &json!({"component": c["id"]}))?;
        let props = &meta["properties"];
        let Some(role) = props["ecad.role"].as_str() else { continue };
        built.push(Built {
            name: c["name"].as_str().unwrap_or_default().to_string(),
            occurrence: occ,
            role: role.to_string(),
            device: props["ecad.device"].as_str().map(str::to_string),
            face: props["ecad.face"].as_str().map(str::to_string),
            bodies: c["bodies"].as_array().map(|a| a.iter().filter_map(|b| b.as_str().map(str::to_string)).collect()).unwrap_or_default(),
            manufacturer_part_no: meta["part_number"].as_str().filter(|s| !s.trim().is_empty()).map(str::to_string),
        });
    }
    let measured = host.run("inspect.measure", &json!({}))?;
    let mut boxes: BTreeMap<String, ([f64; 3], [f64; 3])> = BTreeMap::new();
    for b in measured["bodies"].as_array().into_iter().flatten() {
        if let (Some(name), Some(bb)) = (b["name"].as_str(), bbox_of(&b["bbox"])) {
            boxes.insert(name.to_string(), bb);
        }
    }
    let block_of = |c: &Built| -> Option<Block> {
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for (l, h) in c.bodies.iter().filter_map(|b| boxes.get(b)) {
            for k in 0..3 {
                lo[k] = lo[k].min(l[k]);
                hi[k] = hi[k].max(h[k]);
            }
        }
        (lo[0] <= hi[0]).then(|| Block { name: c.name.clone(), min: lo, max: hi })
    };

    // Which components each view draws.
    let in_view = |c: &Built, face: &str| -> bool {
        match c.role.as_str() {
            "plate" => face == "plate",
            "door" => face == "door",
            "plate runs" => face == "plate",
            "door runs" => face == "door",
            "device" => c.face.as_deref() == Some(face),
            _ => false,
        }
    };
    let has_door = built.iter().any(|c| c.role == "door");
    let mut faces = vec![("Plate", LooksAt::Plate)];
    if has_door {
        faces.push(("Door", LooksAt::Door));
    }

    // One scale for both views (below), the largest that fits each view's share of the sheet.
    let name = format!("Panel {location}");
    let old = host.run("drawing.list", &json!({}))?;
    for d in old["drawings"].as_array().into_iter().flatten() {
        if d["name"].as_str() == Some(name.as_str()) {
            host.run("drawing.delete", &json!({"drawing": d["id"]}))?;
        }
    }
    let made = host.run(
        "drawing.create",
        &json!({"name": name, "omit_first_sheet_title_block": true, "first_sheet_name": name,
                "first_sheet_paper": {"size": {"standard": paper}, "orientation": "landscape"}}),
    )?;
    let sheet = &made["sheets"][0];
    let sheet_id = sheet["id"].clone();
    let size = match (sheet["size_mm"][0].as_f64(), sheet["size_mm"][1].as_f64()) {
        (Some(w), Some(h)) if w > 0.0 && h > 0.0 => [w, h],
        _ => return Err(Error::command("drawing.create", "its reply has no sheet size")),
    };
    let share = [(size[0] - MARGIN_MM * (faces.len() as f64 + 1.0)) / faces.len() as f64, size[1] - 2.0 * MARGIN_MM];
    // A view draws everything in it, so its size is the box round all its members (a run longer than the plate,
    // a device moved past its edge), not its largest part.
    let mut need = [1.0_f64, 1.0_f64];
    for (_, looks) in &faces {
        let word = looks.word();
        let mut lo = [f64::INFINITY; 2];
        let mut hi = [f64::NEG_INFINITY; 2];
        for b in built.iter().filter(|c| in_view(c, word)).filter_map(block_of) {
            for (k, axis) in [(0, 0), (1, 2)] {
                lo[k] = lo[k].min(b.min[axis]);
                hi[k] = hi[k].max(b.max[axis]);
            }
        }
        if lo[0] <= hi[0] {
            need = [need[0].max(hi[0] - lo[0]), need[1].max(hi[1] - lo[1])];
        }
    }
    let (scale_text, _) = fitting_scale(need, share);

    let mut views = Vec::new();
    let mut warnings = Vec::new();
    let mut drawn: BTreeMap<String, ()> = BTreeMap::new();
    let mut tag_texts: Vec<Tag> = Vec::new();
    let mut titles: Vec<Tag> = Vec::new();
    let mut area_lo = [f64::INFINITY; 2];
    let mut area_hi = [f64::NEG_INFINITY; 2];
    for (i, (view_name, looks)) in faces.iter().enumerate() {
        let word = looks.word();
        let members: Vec<&Built> = built.iter().filter(|c| in_view(c, word)).collect();
        if members.is_empty() {
            continue;
        }
        let occurrences: Vec<Value> = members.iter().map(|c| json!([c.occurrence])).collect();
        let left = MARGIN_MM + i as f64 * (share[0] + MARGIN_MM);
        let centre = [left + share[0] / 2.0, size[1] / 2.0];
        let mut args =
            json!({"sheet": sheet_id, "view": "front", "scale": scale_text, "position_mm": centre, "source": {"occurrences": occurrences}});
        if *looks == LooksAt::Door {
            // A door device's body is behind the door, as the operator sees it: its lines show dashed.
            args["visual_style"] = json!("visible_hidden");
        }
        let base = host.run("drawing.view.base", &args)?;
        let view = base.get("view").cloned().ok_or_else(|| Error::command("drawing.view.base", "its reply names no view"))?;
        let frame = ViewFrame::from_inspect(&host.run("drawing.view.inspect", &json!({"view": view}))?)?;
        let (lo, hi) = (frame.boundary_min, frame.boundary_max);
        // The view's title under it, which the drawing area takes in so ECAD shows it.
        let title = dxf_tags::title_under(title_of(*looks), lo, hi, AREA_INSET_MM + AREA_MARGIN_MM + dxf_tags::TITLE_HEIGHT_MM / 2.0);
        let half = [title.text.chars().count() as f64 * dxf_tags::WIDTH_PER_HEIGHT * title.height / 2.0, title.height / 2.0];
        for k in 0..2 {
            area_lo[k] = area_lo[k].min(lo[k]).min(title.at[k] - half[k]);
            area_hi[k] = area_hi[k].max(hi[k]).max(title.at[k] + half[k]);
        }
        titles.push(title);
        let room_lo = [left, MARGIN_MM];
        let room_hi = [left + share[0], size[1] - MARGIN_MM];
        let past = |a: f64, b: f64| a > b + FIT_SLACK_MM;
        if past(room_lo[0], lo[0]) || past(room_lo[1], lo[1]) || past(hi[0], room_hi[0]) || past(hi[1], room_hi[1]) {
            warnings.push(format!("the {word} view runs past its place on the sheet, so it may overlap the next view or be cut at the edge"));
        }
        let mut devices = Vec::new();
        for c in members.iter().filter(|c| c.role == "device") {
            let (Some(id), Some(b)) = (&c.device, block_of(c)) else { continue };
            if let Some(outline) = frame.outline(&b, size) {
                // A device with no tag has none in the map: its name in 3D is its id, never a tag.
                let tag = tags.get(id).cloned().flatten();
                if let Some(t) = tag.as_deref().and_then(|t| dxf_tags::tag_in(t, &outline)) {
                    tag_texts.push(t);
                }
                devices.push(MapDevice { id: id.clone(), tag, outline });
                drawn.insert(id.clone(), ());
            }
        }
        views.push(MapView { name: (*view_name).to_string(), looks_at: *looks, scale: frame.scale, devices });
    }

    // The views' area, a little paper round it, kept inside the sheet's border so ECAD crops the border off.
    let drawing_area = (area_lo[0] <= area_hi[0]).then(|| {
        let edge = |v: f64, k: usize| v.clamp(AREA_INSET_MM, size[k] - AREA_INSET_MM);
        [
            [edge(area_lo[0] - AREA_MARGIN_MM, 0), edge(area_lo[1] - AREA_MARGIN_MM, 1)],
            [edge(area_hi[0] + AREA_MARGIN_MM, 0), edge(area_hi[1] + AREA_MARGIN_MM, 1)],
        ]
    });
    let drawing_area = drawing_area.filter(|[a, b]| b[0] > a[0] && b[1] > a[1]);
    let map = Map {
        made_by: MADE_BY.into(),
        built_from: fingerprint,
        enclosure,
        sheet_name: name.clone(),
        sheet_size: size,
        drawing_area,
        views,
        devices: built_devices(&panel, &built, &block_of),
    };
    let exported = host.run("drawing.export", &json!({"sheet": sheet_id, "format": "dxf"}))?;
    let dxf = exported["dxf"].as_str().ok_or_else(|| Error::command("drawing.export", "its reply holds no DXF"))?;
    let dxf = dxf_tags::add(dxf, &tag_texts, &titles)?;
    let files: Vec<String> = if write_files { vec![format!("{stem}.dxf"), format!("{stem}.map.json")] } else { Vec::new() };
    let placed: Vec<&Built> = built.iter().filter(|c| c.role == "device" && c.face.as_deref() != Some("not in panel")).collect();
    let not_drawn: Vec<String> =
        placed.iter().filter(|c| c.device.as_ref().is_none_or(|id| !drawn.contains_key(id))).map(|c| c.name.clone()).collect();
    let mut words = format!("Drew {name} at {scale_text} with {}", count(drawn.len(), "device", "devices"));
    if !not_drawn.is_empty() {
        let verb = if not_drawn.len() == 1 { "is" } else { "are" };
        words.push_str(&format!("; {} {verb} not on the sheet: {}", count(not_drawn.len(), "placed device", "placed devices"), not_drawn.join(", ")));
    }
    for w in &warnings {
        words.push_str(&format!("; {w}"));
    }
    words.push('.');
    let mut reply = json!({
        "drawing": name,
        "sheet": sheet_id,
        "scale": scale_text,
        "devices_drawn": drawn.len(),
        "not_drawn": not_drawn,
        "files": files,
        "map": map.to_json(),
        "message": words,
    });
    if include_dxf {
        reply["dxf"] = json!(dxf);
    }
    // Checked before any file is written: a refused run keeps none of its files.
    let bytes = reply.to_string().len();
    if bytes > MAX_REPLY_BYTES {
        let kib = |n: usize| n.div_ceil(1024);
        return Err(Error::Limit(if include_dxf {
            format!(
                "the DXF ({} KiB) and the map make a reply of {} KiB, past SolidCraft's 1 MiB limit on a plugin's result: run drawing with `include_dxf: false` and read the files it writes",
                kib(dxf.len()),
                kib(bytes)
            )
        } else {
            format!("the drawing map makes a reply of {} KiB, past SolidCraft's 1 MiB limit on a plugin's result: draw a smaller panel", kib(bytes))
        }));
    }
    if write_files {
        let without = "run drawing with `files: false` and `include_dxf: true`";
        granted(host.write_file(GRANT, &files[0], dxf.as_bytes()), without)?;
        granted(host.write_file(GRANT, &files[1], &map.to_file()?), without)?;
    }
    Ok(reply)
}
