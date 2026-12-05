//! The panel exchange file (`ecad.panel-exchange`, version 1), read strictly as
//! `docs/reference/panel-exchange.md` describes it.
//!
//! # Semantics
//! - The format and version are checked first, so another file is refused in words before its shape is.
//! - Every key the reference lists is read; an unknown key is refused.
//! - Lengths are finite and within ±100,000 mm, sizes and run lengths never below zero; at most 10,000
//!   devices, runs and cut-outs.
//! - Ids are their prefix (`enc-`, `pni-`, `cmp-`) and 32 hex digits, and a device's rail is a rail of the file,
//!   so the map never hands ECAD an id it will refuse.
//! - The fingerprint must be the SHA-256 of the file's canonical JSON (keys sorted, no space) with `fingerprint`,
//!   `project`, the enclosure's `description` and each device's `description` and `type_text` left out, as ECAD
//!   computes it, so a file changed by hand is refused rather than drawn and mapped as the export.
//!   The keys are sorted here, not left to the map type's order.
//!
//! Excludes: building anything from the file (`layout`).

use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::Error;

/// The file's `format`.
pub const FORMAT: &str = "ecad.panel-exchange";
/// The one version read.
pub const VERSION: u64 = 1;
/// Largest length, in millimetres, either way.
pub const MAX_MM: f64 = 100_000.0;
/// Most devices, runs or cut-outs in one file.
pub const MAX_ITEMS: usize = 10_000;
/// Largest file read, in bytes: well past 10,000 devices.
pub const MAX_BYTES: usize = 16 * 1024 * 1024;

/// One enclosure, as ECAD exported it.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exchange {
    pub format: String,
    pub version: u64,
    pub fingerprint: String,
    pub project: Project,
    pub enclosure: Enclosure,
    pub frame: String,
    pub runs: Vec<Run>,
    pub cut_outs: Vec<CutOut>,
    pub devices: Vec<Device>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub name: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub part_number: Option<String>,
    pub manufacturer: Option<String>,
    pub article_number: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Enclosure {
    pub id: String,
    pub location: Option<String>,
    pub description: Option<String>,
    /// Width, height, depth.
    pub size: [f64; 3],
    /// Width, height.
    pub plate: [f64; 2],
    pub door: Option<[f64; 2]>,
    pub part: Part,
}

/// Which face a run, cut-out or device is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Face {
    Plate,
    Door,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Axis {
    Horizontal,
    Vertical,
}

/// A rail or a trunking run.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Run {
    Rail { id: String, face: Face, from: [f64; 2], length: f64, axis: Axis, part: Part, profile: RailProfile },
    Trunking { id: String, face: Face, from: [f64; 2], length: f64, axis: Axis, part: Part, width: f64, depth: f64, style: TrunkingStyle },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum RailProfile {
    #[serde(rename = "ts35x7.5")]
    Ts35x7_5,
    #[serde(rename = "ts35x15")]
    Ts35x15,
    #[serde(rename = "ts15")]
    Ts15,
}

impl RailProfile {
    /// The rail's width across and its height off the face, in millimetres.
    pub fn section(self) -> (f64, f64) {
        match self {
            RailProfile::Ts35x7_5 => (35.0, 7.5),
            RailProfile::Ts35x15 => (35.0, 15.0),
            RailProfile::Ts15 => (15.0, 5.5),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrunkingStyle {
    Slotted,
    Closed,
    Tray,
}

/// A hole's shape: `{"round": diameter}` or `{"rect": [width, height]}`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    Round(f64),
    Rect([f64; 2]),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CutOut {
    pub id: String,
    pub face: Face,
    pub at: [f64; 2],
    pub shape: Shape,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mounting {
    Rail,
    Plate,
    Door,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Device {
    pub id: String,
    pub tag: Option<String>,
    pub description: Option<String>,
    pub part: Part,
    pub type_text: Option<String>,
    /// Width, height, depth; `None` when the device has no datasheet size.
    pub size: Option<[f64; 3]>,
    pub mounting: Option<Mounting>,
    pub cut_out: Option<Shape>,
    pub pitch: Option<f64>,
    /// `None` for a device not in panel yet.
    pub placement: Option<Placement>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Placement {
    pub face: Face,
    /// The footprint's centre, in face millimetres.
    pub at: [f64; 2],
    /// 0, 90, 180 or 270 degrees anticlockwise.
    pub turn: u16,
    pub rail: Option<String>,
}

impl Device {
    /// The name shown for the device: its tag, or its id when it has none.
    pub fn name(&self) -> &str {
        self.tag.as_deref().unwrap_or(&self.id)
    }
}

impl Exchange {
    /// The enclosure's name for people: its location code, or its id.
    pub fn location_name(&self) -> &str {
        self.enclosure.location.as_deref().unwrap_or(&self.enclosure.id)
    }

    /// The run with this id.
    pub fn run(&self, id: &str) -> Option<&Run> {
        self.runs.iter().find(|r| r.id() == id)
    }
}

impl Run {
    pub fn id(&self) -> &str {
        match self {
            Run::Rail { id, .. } | Run::Trunking { id, .. } => id,
        }
    }
}

fn bad(why: impl std::fmt::Display) -> Error {
    Error::invalid("exchange", format!("this is not a panel exchange file the plugin can read: {why}"))
}

/// The fingerprint ECAD gives `v`: the SHA-256, as 64 lower-case hex digits, of its canonical JSON (keys sorted,
/// no space) with `fingerprint`, `project`, the enclosure's `description` and each device's `description` and
/// `type_text` left out. It covers only what a drawing from 3D depends on, so describing a device or renaming the
/// project does not change it.
pub fn fingerprint_of(v: &Value) -> String {
    let mut v = v.clone();
    if let Value::Object(m) = &mut v {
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
    let text = sorted(&v).to_string();
    let hash = Sha256::digest(text.as_bytes());
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

/// `v` with every object's keys in sorted order, whatever order the map type keeps, so writing it is the
/// canonical form.
fn sorted(v: &Value) -> Value {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            Value::Object(keys.into_iter().map(|k| (k.clone(), sorted(&m[k]))).collect())
        }
        Value::Array(a) => Value::Array(a.iter().map(sorted).collect()),
        other => other.clone(),
    }
}

/// Whether `id` is `prefix` and 32 lower-case hex digits, as the reference writes ids.
fn id_shaped(id: &str, prefix: &str) -> bool {
    id.strip_prefix(prefix).is_some_and(|h| h.len() == 32 && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

/// The first id that is not shaped as the reference says, or a rail a device names that is not a rail of the file.
fn id_problem(x: &Exchange) -> Option<String> {
    if !id_shaped(&x.enclosure.id, "enc-") {
        return Some(format!("the enclosure's id {} is not `enc-` and 32 hex digits", x.enclosure.id));
    }
    let items = x.runs.iter().map(Run::id).chain(x.cut_outs.iter().map(|c| c.id.as_str()));
    if let Some(id) = items.into_iter().find(|id| !id_shaped(id, "pni-")) {
        return Some(format!("the run or cut-out id {id} is not `pni-` and 32 hex digits"));
    }
    if let Some(d) = x.devices.iter().find(|d| !id_shaped(&d.id, "cmp-")) {
        return Some(format!("the device id {} is not `cmp-` and 32 hex digits", d.id));
    }
    for d in &x.devices {
        if let Some(rail) = d.placement.as_ref().and_then(|p| p.rail.as_deref())
            && !matches!(x.run(rail), Some(Run::Rail { .. }))
        {
            return Some(format!("device {} is placed on rail {rail}, which is not a rail of this file", d.name()));
        }
    }
    None
}

/// Read a panel exchange file.
///
/// # Errors
/// `invalid-input` in words: more than [`MAX_BYTES`]; not JSON; another format or version; an unknown key or a
/// shape the reference does not describe; too many items; a length that is not finite or not within
/// ± [`MAX_MM`], or a size or run length below zero; an id not shaped as the reference says, or a device on a
/// rail the file does not hold; a turn that is not a quarter; a fingerprint that does not match the content.
pub fn read(bytes: &[u8]) -> Result<Exchange, Error> {
    if bytes.len() > MAX_BYTES {
        return Err(bad(format!("it is larger than {} MiB", MAX_BYTES / (1024 * 1024))));
    }
    let v: Value = serde_json::from_slice(bytes).map_err(|e| bad(format!("it is not JSON ({e})")))?;
    if v.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(bad(format!("its format is not {FORMAT}")));
    }
    if v.get("version").and_then(Value::as_u64) != Some(VERSION) {
        return Err(bad(format!("only version {VERSION} is read; update the plugin for a newer ECAD")));
    }
    let x: Exchange = serde_json::from_value(v.clone()).map_err(bad)?;
    if x.devices.len() > MAX_ITEMS || x.runs.len() > MAX_ITEMS || x.cut_outs.len() > MAX_ITEMS {
        return Err(bad(format!("it has more than {MAX_ITEMS} devices, runs or cut-outs")));
    }
    if let Some(why) = length_problem(&x).or_else(|| id_problem(&x)) {
        return Err(bad(why));
    }
    for d in &x.devices {
        if let Some(p) = &d.placement
            && !matches!(p.turn, 0 | 90 | 180 | 270)
        {
            return Err(bad(format!("device {} is turned {} degrees, not a quarter turn", d.name(), p.turn)));
        }
    }
    if fingerprint_of(&v) != x.fingerprint {
        return Err(bad("its fingerprint does not match its content (was it changed after ECAD wrote it?)"));
    }
    Ok(x)
}

fn length_problem(x: &Exchange) -> Option<String> {
    let mut lengths: Vec<(&str, f64)> = Vec::new();
    let e = &x.enclosure;
    lengths.extend(e.size.iter().map(|v| ("the enclosure's size", *v)));
    lengths.extend(e.plate.iter().map(|v| ("the plate's size", *v)));
    if let Some(d) = e.door {
        lengths.extend(d.iter().map(|v| ("the door's size", *v)));
    }
    for r in &x.runs {
        match r {
            Run::Rail { from, length, .. } => {
                lengths.extend(from.iter().map(|v| ("a rail's end", *v)));
                lengths.push(("a rail's length", *length));
            }
            Run::Trunking { from, length, width, depth, .. } => {
                lengths.extend(from.iter().map(|v| ("a trunking run's end", *v)));
                lengths.extend([("a trunking run's length", *length), ("a trunking run's width", *width), ("a trunking run's depth", *depth)]);
            }
        }
    }
    for c in &x.cut_outs {
        lengths.extend(c.at.iter().map(|v| ("a cut-out's centre", *v)));
    }
    for d in &x.devices {
        if let Some(s) = d.size {
            lengths.extend(s.iter().map(|v| ("a device's size", *v)));
        }
        if let Some(p) = &d.placement {
            lengths.extend(p.at.iter().map(|v| ("a device's place", *v)));
        }
        if let Some(p) = d.pitch {
            lengths.push(("a device's pitch", p));
        }
    }
    if let Some((what, v)) = lengths.iter().find(|(_, v)| !(v.is_finite() && v.abs() <= MAX_MM)) {
        return Some(format!("{what} is {v}, not a length within ±{MAX_MM} mm"));
    }
    lengths.into_iter().find(|(what, v)| *v < 0.0 && is_size(what)).map(|(what, v)| format!("{what} is {v}: a size or length is never below zero"))
}

/// Whether a named length is a size or a run's length (never below zero), not a place (which may be).
fn is_size(what: &str) -> bool {
    ["size", "length", "width", "depth", "pitch"].iter().any(|w| what.ends_with(w))
}
