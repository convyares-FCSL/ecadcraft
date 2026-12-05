//! The plugin's two entries, `import` and `drawing`, run against any [`Host`].
//!
//! # Semantics
//! - **import** reads one panel exchange file, refuses a design that already holds an imported panel, makes
//!   every component of [`layout::plan`] (a component per part, its boxes, its properties) and keeps a summary
//!   of the export in the design's plugin data: the fingerprint, the enclosure, the plate and door and each
//!   device's id and tag. Every component carries `ecad.role`; a device's also `ecad.device` (its ECAD id),
//!   `ecad.face` and, for a 50 mm placeholder, `ecad.placeholder`. One run is one undo step.
//! - **drawing** reads the components back as they are now (the person may have moved them), so the outlines
//!   follow the 3D layout, not the export. It makes a drawing `Panel <location>` (replacing one of that name)
//!   with the plate's front view and, when there is a door, the door seen from outside, both at the largest
//!   ISO scale that fits; projects each device's box to an outline in its view; exports the sheet as DXF; and
//!   writes `<name>.dxf` and `<name>.map.json` into the approved folder. The map's `built_from` is the
//!   fingerprint of the export the panel was imported from.
//! - Both check the work fits the commands one run may make ([`MAX_COMMANDS`]) before changing anything.
//!
//! Excludes: the projection itself (`projection`) and the map's shape (`drawing_map`).

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::drawing_map::{LooksAt, Map, MapDevice, MapView};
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
        (None, Some(path)) => exchange::read(&host.read_file(GRANT, path)?),
        (None, None) => Err(Error::invalid("file", "name the panel exchange file (`*.panel.json`) in the approved folder")),
    }
}

/// What the design keeps of the export it was built from.
fn summary(x: &Exchange) -> Value {
    let devices: Vec<Value> = x.devices.iter().map(|d| json!({"id": d.id, "tag": d.tag})).collect();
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
        if let Some(pn) = &piece.part_number {
            meta["part_number"] = json!(pn);
        }
        host.run("component.metadata.set", &meta)?;
    }
    host.run("component.activate", &json!({"component": 0}))?;
    host.run("storage.set", &json!({"document": {"panel": summary(&x)}}))?;
    host.progress(1.0, "done");
    let cut_outs = x.cut_outs.len() + x.devices.iter().filter(|d| d.cut_out.is_some()).count();
    let mut words = format!("Built panel {} with {} devices: {placed} in place", x.location_name(), x.devices.len());
    if !unplaced.is_empty() {
        words.push_str(&format!(", {} not in panel yet (set beside the enclosure)", unplaced.len()));
    }
    if !placeholders.is_empty() {
        let n = placeholders.len();
        words.push_str(&format!(", {n} drawn as 50 mm placeholder{} (no datasheet size)", if n == 1 { "" } else { "s" }));
    }
    words.push('.');
    if cut_outs > 0 {
        words.push_str(&format!(" {cut_outs} cut-outs are not built in 3D."));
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
/// `unsupported` for a design with no imported panel, or a sheet's DXF too large to pass back; whatever a
/// command or the approved folder refuses.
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

    // One scale for both views, the largest that fits each view's share of the sheet.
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
    let size = [sheet["size_mm"][0].as_f64().unwrap_or(420.0), sheet["size_mm"][1].as_f64().unwrap_or(297.0)];
    let share = [(size[0] - MARGIN_MM * (faces.len() as f64 + 1.0)) / faces.len() as f64, size[1] - 2.0 * MARGIN_MM];
    let mut need = [1.0_f64, 1.0_f64];
    for (_, looks) in &faces {
        let word = looks.word();
        for b in built.iter().filter(|c| in_view(c, word)).filter_map(block_of) {
            need[0] = need[0].max(b.max[0] - b.min[0]);
            need[1] = need[1].max(b.max[2] - b.min[2]);
        }
    }
    let (scale_text, _) = fitting_scale(need, share);

    let mut views = Vec::new();
    let mut drawn: BTreeMap<String, ()> = BTreeMap::new();
    for (i, (view_name, looks)) in faces.iter().enumerate() {
        let word = looks.word();
        let members: Vec<&Built> = built.iter().filter(|c| in_view(c, word)).collect();
        if members.is_empty() {
            continue;
        }
        let occurrences: Vec<Value> = members.iter().map(|c| json!([c.occurrence])).collect();
        let centre = [MARGIN_MM + share[0] / 2.0 + i as f64 * (share[0] + MARGIN_MM), size[1] / 2.0];
        let mut args =
            json!({"sheet": sheet_id, "view": "front", "scale": scale_text, "position_mm": centre, "source": {"occurrences": occurrences}});
        if *looks == LooksAt::Door {
            // A door device's body is behind the door, as the operator sees it: its lines show dashed.
            args["visual_style"] = json!("visible_hidden");
        }
        let base = host.run("drawing.view.base", &args)?;
        let view = base.get("view").cloned().ok_or_else(|| Error::command("drawing.view.base", "its reply names no view"))?;
        let frame = ViewFrame::from_inspect(&host.run("drawing.view.inspect", &json!({"view": view}))?)?;
        let mut devices = Vec::new();
        for c in members.iter().filter(|c| c.role == "device") {
            let (Some(id), Some(b)) = (&c.device, block_of(c)) else { continue };
            if let Some(outline) = frame.outline(&b, size) {
                let tag = tags.get(id).cloned().flatten().or_else(|| Some(c.name.clone()));
                devices.push(MapDevice { id: id.clone(), tag, outline });
                drawn.insert(id.clone(), ());
            }
        }
        views.push(MapView { name: (*view_name).to_string(), looks_at: *looks, devices });
    }

    let map = Map { made_by: MADE_BY.into(), built_from: fingerprint, enclosure, sheet_name: name.clone(), sheet_size: size, views };
    let exported = host.run("drawing.export", &json!({"sheet": sheet_id, "format": "dxf"}))?;
    let dxf = exported["dxf"].as_str().ok_or_else(|| Error::command("drawing.export", "its reply holds no DXF"))?.to_string();
    let mut files = Vec::new();
    if write_files {
        let dxf_name = format!("{stem}.dxf");
        let map_name = format!("{stem}.map.json");
        host.write_file(GRANT, &dxf_name, dxf.as_bytes())?;
        host.write_file(GRANT, &map_name, &map.to_file())?;
        files.extend([dxf_name, map_name]);
    }
    let placed: Vec<&Built> = built.iter().filter(|c| c.role == "device" && c.face.as_deref() != Some("not in panel")).collect();
    let not_drawn: Vec<String> =
        placed.iter().filter(|c| c.device.as_ref().is_none_or(|id| !drawn.contains_key(id))).map(|c| c.name.clone()).collect();
    let mut reply = json!({
        "drawing": name,
        "sheet": sheet_id,
        "scale": scale_text,
        "devices_drawn": drawn.len(),
        "not_drawn": not_drawn,
        "files": files,
        "map": map.to_json(),
    });
    if include_dxf {
        reply["dxf"] = json!(dxf);
    }
    Ok(reply)
}
