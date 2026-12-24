//! The panel exchange file (`ecad.panel-exchange`, version 1): one enclosure written for a 3D program, with
//! its faces, rails, trunking and cut-outs and every device of its location, by stable id.
//!
//! # Semantics
//! - [`export`] reads the document and records nothing. The devices are those whose location is the
//!   enclosure's and whose mounting is not `elsewhere`, in natural tag order, untagged devices last by id.
//!   A device with no footprint has `placement: null`; one with no datasheet size has `size: null`.
//! - Ids are written with their prefix and all 32 hex digits (`cmp-…`, `enc-…`, `pni-…`); they are what a
//!   drawing map names back, while tags are for people and may change.
//! - [`canonical`] writes the file: JSON with its keys sorted, no space, one newline at the end. Exporting
//!   the same enclosure twice with nothing changed gives the same bytes.
//! - The [`Fingerprint`] is the SHA-256 of the canonical JSON with `fingerprint` left out. A drawing map
//!   names the fingerprint of the export it was built from; [`fingerprint_now`] is the enclosure's as it is
//!   now.
//! - [`read`] is strict: the exact format and version, no unknown field, every length a finite number within
//!   ± [`MAX_MM`], at most [`MAX_DEVICES`] devices and [`MAX_RUNS`] runs and cut-outs, and a fingerprint that
//!   matches the content. It is used by tests and the reference doc's check; ECAD itself only writes the file.
//!
//! This module excludes writing the file to disk (the engine's `panelexport`) and the drawing map that comes
//! back.

use std::cmp::Ordering;

use ecad_model::objects::panel::{Axis, CutOutShape, Face, MAX_MM, Mounting, PanelItemKind, RailProfile, TrunkingStyle};
use ecad_model::{Device, DeviceId, Document, EnclosureId, PanelItemId};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::CmdError;

/// The `format` word of a panel exchange file.
pub const FORMAT: &str = "ecad.panel-exchange";
/// The only version this build writes and reads.
pub const VERSION: u32 = 1;
/// Most devices one file holds.
pub const MAX_DEVICES: usize = 10_000;
/// Most runs, and most cut-outs, one file holds.
pub const MAX_RUNS: usize = 10_000;
/// Most bytes [`read`] reads: above the 4 MiB of a drawing map, since a file at [`MAX_DEVICES`] devices and
/// [`MAX_RUNS`] runs and cut-outs, each a few hundred bytes, can reach about 10 MB.
pub const MAX_BYTES: usize = 64 * 1024 * 1024;
/// The words of the file's `frame`.
pub const FRAME: &str = "x right, y up, z out of the plate towards the door; origin: the plate's bottom-left corner";

/// The SHA-256 of a panel exchange file's canonical content, as 64 lower-case hex digits.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Fingerprint(pub String);

impl Fingerprint {
    /// Whether it is 64 lower-case hex digits.
    pub fn is_well_formed(&self) -> bool {
        ecad_model::objects::underlay::AssetHash::parse(&self.0).is_some_and(|h| h.hex() == self.0)
    }

    /// The first 4 hex digits, for people (`9f2c`).
    pub fn short(&self) -> &str {
        self.0.get(..4).unwrap_or(&self.0)
    }
}

/// A part: number, maker and article number, each `null` when not set.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub part_number: Option<String>,
    pub manufacturer: Option<String>,
    pub article_number: Option<String>,
}

impl Part {
    fn of(p: &ecad_model::objects::parts::PartLine) -> Part {
        Part {
            part_number: p.part_number().map(str::to_string),
            manufacturer: p.maker().map(str::to_string),
            article_number: p.order_code().map(str::to_string),
        }
    }
}

/// The project the file came from.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExchangeProject {
    /// The project's title, `null` when it has none.
    pub name: Option<String>,
}

/// The enclosure: its location, outer size, plate and door.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExchangeEnclosure {
    /// `enc-` and its 32 hex digits.
    pub id: String,
    /// Its location's code (`+CP1`).
    pub location: String,
    /// Its location's description 1.
    pub description: Option<String>,
    /// Width, height, depth.
    pub size: [f64; 3],
    /// The plate's width and height.
    pub plate: [f64; 2],
    /// The door's width and height; `null` when it has none.
    pub door: Option<[f64; 2]>,
    pub part: Part,
}

/// A straight run on a face: a DIN rail or a trunking run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ExchangeRun {
    Rail { id: String, face: Face, from: [f64; 2], length: f64, axis: Axis, profile: RailProfile, part: Part },
    Trunking { id: String, face: Face, from: [f64; 2], length: f64, axis: Axis, width: f64, depth: f64, style: TrunkingStyle, part: Part },
}

/// A cut-out's shape: `{"round": 22.5}` (its diameter) or `{"rect": [92, 92]}`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ExchangeShape {
    Round(f64),
    Rect([f64; 2]),
}

impl ExchangeShape {
    fn of(s: &CutOutShape) -> ExchangeShape {
        match *s {
            CutOutShape::Round { diameter } => ExchangeShape::Round(diameter.0),
            CutOutShape::Rect { width, height } => ExchangeShape::Rect([width.0, height.0]),
        }
    }

    fn numbers(&self) -> Vec<f64> {
        match *self {
            ExchangeShape::Round(d) => vec![d],
            ExchangeShape::Rect([w, h]) => vec![w, h],
        }
    }
}

/// A hole drawn on a face, by its centre.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExchangeCutOut {
    pub id: String,
    pub face: Face,
    pub at: [f64; 2],
    pub shape: ExchangeShape,
    pub note: Option<String>,
}

/// Where a device's footprint sits on a face.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExchangePlacement {
    pub face: Face,
    /// The footprint's centre in face millimetres.
    pub at: [f64; 2],
    /// Degrees anticlockwise: 0, 90, 180 or 270.
    pub turn: u16,
    /// The rail it sits on, `pni-…`.
    pub rail: Option<String>,
}

/// One device of the enclosure's location.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExchangeDevice {
    /// `cmp-` and its 32 hex digits.
    pub id: String,
    pub tag: Option<String>,
    pub description: Option<String>,
    pub part: Part,
    pub type_text: Option<String>,
    /// Width, height, depth from its datasheet; `null` when it has none.
    pub size: Option<[f64; 3]>,
    pub mounting: Option<Mounting>,
    pub cut_out: Option<ExchangeShape>,
    /// A terminal strip's width per position.
    pub pitch: Option<f64>,
    /// Its footprint; `null` when it is not in panel yet.
    pub placement: Option<ExchangePlacement>,
}

/// A whole panel exchange file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanelExchange {
    pub format: String,
    pub version: u32,
    pub fingerprint: Fingerprint,
    pub project: ExchangeProject,
    pub enclosure: ExchangeEnclosure,
    pub frame: String,
    pub runs: Vec<ExchangeRun>,
    pub cut_outs: Vec<ExchangeCutOut>,
    pub devices: Vec<ExchangeDevice>,
}

/// What an export holds, counted for its echo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counts {
    pub devices: usize,
    pub without_size: usize,
    pub not_in_panel: usize,
    pub rails: usize,
    pub trunking: usize,
    pub cut_outs: usize,
}

impl PanelExchange {
    /// How many devices, rails, trunking runs and cut-outs it holds.
    pub fn counts(&self) -> Counts {
        Counts {
            devices: self.devices.len(),
            without_size: self.devices.iter().filter(|d| d.size.is_none()).count(),
            not_in_panel: self.devices.iter().filter(|d| d.placement.is_none()).count(),
            rails: self.runs.iter().filter(|r| matches!(r, ExchangeRun::Rail { .. })).count(),
            trunking: self.runs.iter().filter(|r| matches!(r, ExchangeRun::Trunking { .. })).count(),
            cut_outs: self.cut_outs.len(),
        }
    }

    /// The device with id `id` (`cmp-…`), if it is in the file.
    pub fn device(&self, id: &str) -> Option<&ExchangeDevice> {
        self.devices.iter().find(|d| d.id == id)
    }
}

/// An id as the file writes it: `prefix-` and 32 hex digits.
pub fn id_text(prefix: &str, hex: &str) -> String {
    format!("{prefix}-{hex}")
}

/// The enclosure `location` or `enclosure` names.
///
/// # Errors
/// Neither or both given; a location not in the list or with no enclosure; no such enclosure.
pub fn enclosure_of(doc: &Document, location: Option<&str>, enclosure: Option<EnclosureId>) -> Result<EnclosureId, CmdError> {
    match (location, enclosure) {
        (Some(code), None) => {
            let loc = crate::panel::commands::location_of_code(doc, code)?;
            crate::panel::enclosure_at(doc, loc)
                .ok_or_else(|| CmdError::refused(format!("{} has no enclosure; add its panel layout page first.", code.trim())))
        }
        (None, Some(e)) if doc.enclosures().contains_key(&e) => Ok(e),
        (None, Some(_)) => Err(CmdError::refused("No such enclosure.")),
        _ => Err(CmdError::Input("Give `location` or `enclosure`.".into())),
    }
}

/// The device id a file's `cmp-…` names; `None` when it is not one.
pub fn device_id(text: &str) -> Option<DeviceId> {
    text.strip_prefix("cmp-").and_then(DeviceId::parse)
}

/// The enclosure id a file's `enc-…` names; `None` when it is not one.
pub fn enclosure_id(text: &str) -> Option<EnclosureId> {
    text.strip_prefix("enc-").and_then(EnclosureId::parse)
}

/// Device `d`'s id in an exchange file (`cmp-…`).
pub fn device_text(d: DeviceId) -> String {
    id_text("cmp", &d.hex())
}

/// The panel item id a file's `pni-…` names; `None` when it is not one.
pub fn item_id(text: &str) -> Option<PanelItemId> {
    text.strip_prefix("pni-").and_then(PanelItemId::parse)
}

/// Panel item `i`'s id in an exchange file (`pni-…`).
pub fn item_text(i: PanelItemId) -> String {
    id_text("pni", &i.hex())
}

fn text_of<const N: usize>(t: &Option<ecad_model::naming::text::Text<N>>) -> Option<String> {
    t.as_ref().map(|t| t.as_str().to_string())
}

/// Natural tag order, untagged last by id.
fn device_order(a: &(DeviceId, Option<String>), b: &(DeviceId, Option<String>)) -> Ordering {
    match (&a.1, &b.1) {
        (Some(x), Some(y)) => crate::locations::natural_cmp(x, y).then(a.0.cmp(&b.0)),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => a.0.cmp(&b.0),
    }
}

fn exchange_device(doc: &Document, id: DeviceId, d: &Device) -> ExchangeDevice {
    let sheet = &*d.datasheet;
    let placement = crate::panel::footprint_of(doc, id).map(|f| ExchangePlacement {
        face: f.place.face,
        at: [f.place.at.x.0, f.place.at.y.0],
        turn: match f.place.turn {
            ecad_model::objects::panel::QuarterTurn::R0 => 0,
            ecad_model::objects::panel::QuarterTurn::R90 => 90,
            ecad_model::objects::panel::QuarterTurn::R180 => 180,
            ecad_model::objects::panel::QuarterTurn::R270 => 270,
        },
        rail: f.place.rail.map(item_text),
    });
    ExchangeDevice {
        id: device_text(id),
        tag: crate::devices::tags::tag_shown_of(doc, id),
        description: text_of(&d.description),
        part: Part {
            part_number: d.part_number().map(str::to_string),
            manufacturer: d.manufacturer().map(str::to_string),
            article_number: d.article_number().map(str::to_string),
        },
        type_text: text_of(&d.type_text),
        // A 3D model needs the depth too: a size without one is left out and counted (`without_size`).
        size: sheet.size.and_then(|s| s.whole()).map(|s| [s.width.0, s.height.0, s.depth.0]),
        mounting: sheet.mounting,
        cut_out: sheet.cut_out.as_ref().map(ExchangeShape::of),
        pitch: sheet.pitch.map(|p| p.0),
        placement,
    }
}

/// Enclosure `e` as a panel exchange file, with its fingerprint.
///
/// # Errors
/// No such enclosure; more than [`MAX_DEVICES`] devices or [`MAX_RUNS`] runs or cut-outs (no partial file).
pub fn export(doc: &Document, e: EnclosureId) -> Result<PanelExchange, CmdError> {
    let enc = doc.enclosures().get(&e).ok_or(CmdError::refused("No such enclosure."))?;
    let location = doc.project().locations.iter().find(|l| l.id == enc.location);
    let code = doc.project().location_designation(enc.location).unwrap_or_else(|| "?".to_string());
    let mut ids: Vec<(DeviceId, Option<String>)> = doc
        .devices()
        .iter()
        .filter(|(id, d)| crate::locations::location_id(doc, **id) == Some(enc.location) && d.datasheet.mounting != Some(Mounting::Elsewhere))
        .map(|(id, _)| (*id, crate::devices::tags::tag_shown_of(doc, *id)))
        .collect();
    if ids.len() > MAX_DEVICES {
        return Err(CmdError::refused(format!("{code} has {} devices; a panel exchange file holds at most {MAX_DEVICES}.", ids.len())));
    }
    ids.sort_by(device_order);
    let devices = ids.iter().filter_map(|(id, _)| doc.devices().get(id).map(|d| exchange_device(doc, *id, d))).collect();
    let mut runs = Vec::new();
    let mut cut_outs = Vec::new();
    for (id, item) in doc.panel_items().iter().filter(|(_, i)| i.enclosure == e) {
        match &item.kind {
            PanelItemKind::Rail { from, length, axis, profile, part } => runs.push(ExchangeRun::Rail {
                id: item_text(*id),
                face: item.face,
                from: [from.x.0, from.y.0],
                length: length.0,
                axis: *axis,
                profile: *profile,
                part: Part::of(part),
            }),
            PanelItemKind::Trunking { from, length, axis, width, depth, style, part, .. } => runs.push(ExchangeRun::Trunking {
                id: item_text(*id),
                face: item.face,
                from: [from.x.0, from.y.0],
                length: length.0,
                axis: *axis,
                width: width.0,
                depth: depth.0,
                style: *style,
                part: Part::of(part),
            }),
            PanelItemKind::CutOut { at, shape } => cut_outs.push(ExchangeCutOut {
                id: item_text(*id),
                face: item.face,
                at: [at.x.0, at.y.0],
                shape: ExchangeShape::of(shape),
                note: text_of(&item.note),
            }),
            // A busbar is not in the exchange format yet.
            PanelItemKind::Dimension { .. } | PanelItemKind::Busbar { .. } => {}
        }
    }
    if runs.len() > MAX_RUNS || cut_outs.len() > MAX_RUNS {
        return Err(CmdError::refused(format!("{code} has more than {MAX_RUNS} runs or cut-outs; a panel exchange file holds at most that many.")));
    }
    let mut x = PanelExchange {
        format: FORMAT.into(),
        version: VERSION,
        fingerprint: Fingerprint(String::new()),
        project: ExchangeProject { name: text_of(&doc.project().info.title) },
        enclosure: ExchangeEnclosure {
            id: id_text("enc", &e.hex()),
            location: code,
            description: location.and_then(|l| l.description()).map(|d| d.as_str().to_string()),
            size: [enc.size.width.0, enc.size.height.0, enc.size.depth.0],
            plate: [enc.plate.width.0, enc.plate.height.0],
            door: enc.door.map(|d| [d.width.0, d.height.0]),
            part: Part::of(&enc.part),
        },
        frame: FRAME.into(),
        runs,
        cut_outs,
        devices,
    };
    x.fingerprint = fingerprint(&x)?;
    Ok(x)
}

/// Enclosure `e`'s fingerprint as it is now ([`export`]'s).
///
/// # Errors
/// As [`export`].
pub fn fingerprint_now(doc: &Document, e: EnclosureId) -> Result<Fingerprint, CmdError> {
    export(doc, e).map(|x| x.fingerprint)
}

fn to_value(x: &PanelExchange) -> Result<Value, CmdError> {
    serde_json::to_value(x).map_err(|e| CmdError::refused(format!("The panel exchange file could not be written: {e}.")))
}

/// `v` with every object's keys in sorted order.
fn sorted(v: Value) -> Value {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<(String, Value)> = m.into_iter().collect();
            keys.sort_by(|a, b| a.0.cmp(&b.0));
            Value::Object(keys.into_iter().map(|(k, v)| (k, sorted(v))).collect())
        }
        Value::Array(a) => Value::Array(a.into_iter().map(sorted).collect()),
        other => other,
    }
}

/// The fingerprint of `x`: the SHA-256 of its canonical JSON with `fingerprint`, the project's name, the
/// enclosure's description and each device's `description` and `type_text` left out (a drawing does not show them).
///
/// # Errors
/// A number JSON cannot write (never for a file [`export`] made).
pub fn fingerprint(x: &PanelExchange) -> Result<Fingerprint, CmdError> {
    let mut v = to_value(x)?;
    if let Value::Object(m) = &mut v {
        // Only what a drawing from 3D depends on: names and descriptions are left out, so renaming the project
        // or describing a device does not ask for a new drawing.
        m.remove("fingerprint");
        m.remove("project");
        if let Some(Value::Object(e)) = m.get_mut("enclosure") {
            e.remove("description");
        }
        if let Some(Value::Array(ds)) = m.get_mut("devices") {
            for d in ds.iter_mut().filter_map(Value::as_object_mut) {
                d.remove("description");
                d.remove("type_text");
            }
        }
    }
    let text = serde_json::to_string(&sorted(v)).map_err(|e| CmdError::refused(format!("The panel exchange file could not be written: {e}.")))?;
    let hash = ecad_file::schema::asset_hash(text.as_bytes());
    Ok(Fingerprint(hash.iter().map(|b| format!("{b:02x}")).collect()))
}

/// The file's bytes: canonical JSON (keys sorted, no space) and one newline.
///
/// # Errors
/// A number JSON cannot write (never for a file [`export`] made).
pub fn canonical(x: &PanelExchange) -> Result<Vec<u8>, CmdError> {
    let mut text =
        serde_json::to_string(&sorted(to_value(x)?)).map_err(|e| CmdError::refused(format!("The panel exchange file could not be written: {e}.")))?;
    text.push('\n');
    Ok(text.into_bytes())
}

fn bad(why: impl std::fmt::Display) -> CmdError {
    CmdError::refused(format!("The panel exchange file is not one ECAD can read: {why}."))
}

fn mm_ok(v: f64) -> bool {
    v.is_finite() && v.abs() <= MAX_MM
}

/// Reads a panel exchange file, strictly.
///
/// # Errors
/// More than [`MAX_BYTES`]; not JSON of this shape (an unknown field included); another format or version;
/// too many devices, runs or cut-outs; a length that is not finite or not within ± [`MAX_MM`]; a fingerprint
/// that does not match the content.
pub fn read(bytes: &[u8]) -> Result<PanelExchange, CmdError> {
    if bytes.len() > MAX_BYTES {
        return Err(bad(format!("it is larger than {} MB", MAX_BYTES / (1024 * 1024))));
    }
    let head: Value = serde_json::from_slice(bytes).map_err(bad)?;
    if head.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(bad(format!("its format is not {FORMAT}")));
    }
    if head.get("version").and_then(Value::as_u64) != Some(u64::from(VERSION)) {
        return Err(bad(format!("only version {VERSION} is read")));
    }
    let x: PanelExchange = serde_json::from_value(head).map_err(bad)?;
    if x.devices.len() > MAX_DEVICES {
        return Err(bad(format!("it has more than {MAX_DEVICES} devices")));
    }
    if x.runs.len() > MAX_RUNS || x.cut_outs.len() > MAX_RUNS {
        return Err(bad(format!("it has more than {MAX_RUNS} runs or cut-outs")));
    }
    let mut numbers: Vec<f64> = Vec::new();
    numbers.extend(x.enclosure.size);
    numbers.extend(x.enclosure.plate);
    numbers.extend(x.enclosure.door.into_iter().flatten());
    for r in &x.runs {
        match r {
            ExchangeRun::Rail { from, length, .. } => numbers.extend(from.iter().copied().chain([*length])),
            ExchangeRun::Trunking { from, length, width, depth, .. } => numbers.extend(from.iter().copied().chain([*length, *width, *depth])),
        }
    }
    for c in &x.cut_outs {
        numbers.extend(c.at);
        numbers.extend(c.shape.numbers());
    }
    for d in &x.devices {
        numbers.extend(d.size.into_iter().flatten());
        numbers.extend(d.cut_out.iter().flat_map(ExchangeShape::numbers));
        numbers.extend(d.pitch);
        numbers.extend(d.placement.iter().flat_map(|p| p.at));
        if let Some(p) = &d.placement
            && ![0, 90, 180, 270].contains(&p.turn)
        {
            return Err(bad(format!("{} has a turn of {} degrees", d.id, p.turn)));
        }
    }
    if numbers.iter().any(|v| !mm_ok(*v)) {
        return Err(bad(format!("a length is not a number within {MAX_MM} mm")));
    }
    if !x.fingerprint.is_well_formed() || fingerprint(&x)? != x.fingerprint {
        return Err(bad("its fingerprint does not match its content"));
    }
    Ok(x)
}
