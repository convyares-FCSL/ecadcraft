//! The panel exchange file (`ecad.panel-exchange`, version 5), read strictly as
//! `docs/reference/panel-exchange.md` describes it.
//!
//! # Semantics
//! - The format and version are checked first, so another file is refused in words before its shape is.
//! - Every key the reference lists is read; an unknown key is refused.
//! - Lengths are finite and within ±100,000 mm, sizes and run lengths never below zero; at most 10,000
//!   devices, runs, cut-outs and fitted plates.
//! - Ids are their prefix (`prj-`, `enc-`, `pni-`, `cmp-`, `loc-`) and 32 hex digits, and a device's rail and the fitted plate a
//!   thing is on are in the file, so the map never hands ECAD an id it will refuse.
//! - Every device, run, cut-out and fitted plate names its enclosure, which is the file's: one file is one enclosure.
//! - A location is an id and a full designation (`+CP1+DOOR`), taken as written: nothing is read out of its text.
//! - A face is one word of ECAD's closed list ([`Face`]).
//! - The fingerprint must be the SHA-256 of the file's canonical JSON (keys sorted, no space) with `fingerprint`,
//!   `project`, `drawing_taken`, the enclosure's `description` and each device's `description` left out, as ECAD computes it,
//!   so a file changed by hand is refused rather than drawn and mapped as the export.
//!   The keys are sorted here, not left to the map type's order.
//!
//! Excludes: building anything from the file (`layout`).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::Error;
/// A face of an enclosure, as both files write it.
pub use crate::facing::Side as Face;

/// The file's `format`.
pub const FORMAT: &str = "ecad.panel-exchange";
/// The one version read.
pub const VERSION: u64 = 5;
/// Largest length, in millimetres, either way.
pub const MAX_MM: f64 = 100_000.0;
/// Most devices, runs, cut-outs or fitted plates in one file.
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
    /// The fingerprint of the drawing from 3D ECAD last took of this enclosure; `null` when it has taken none.
    #[serde(deserialize_with = "Option::deserialize")]
    pub drawing_taken: Option<String>,
    pub runs: Vec<Run>,
    pub cut_outs: Vec<CutOut>,
    pub fitted_plates: Vec<FittedPlate>,
    pub devices: Vec<Device>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    /// `prj-` and 32 hex digits: it stays when the project is renamed.
    pub id: String,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub manufacturer_part_no: Option<String>,
    pub manufacturer: Option<String>,
    pub supplier_part_no: Option<String>,
}

/// A location of the project, as ECAD names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Location {
    /// `loc-` and 32 hex digits: it stays when the location is renamed.
    pub id: String,
    /// Its full designation when exported (`+CP1+DOOR`).
    pub designation: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Enclosure {
    pub id: String,
    pub location: Location,
    pub description: Option<String>,
    /// Width, height, depth.
    pub size: [f64; 3],
    /// Width, height.
    pub plate: [f64; 2],
    pub door: Option<[f64; 2]>,
    /// From the front of the plate to the shut door; `None` while nobody typed it.
    #[serde(deserialize_with = "Option::deserialize")]
    pub room: Option<f64>,
    /// Its IP code (`IP65`).
    #[serde(deserialize_with = "Option::deserialize")]
    pub ip_rating: Option<String>,
    pub part: Part,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Axis {
    Horizontal,
    Vertical,
}

impl Axis {
    /// Its word in both files.
    pub fn word(self) -> &'static str {
        match self {
            Axis::Horizontal => "horizontal",
            Axis::Vertical => "vertical",
        }
    }
}

/// A rail or a trunking run.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Run {
    Rail {
        id: String,
        enclosure: String,
        face: Face,
        /// The fitted plate it is on.
        #[serde(deserialize_with = "Option::deserialize")]
        plate: Option<String>,
        from: [f64; 2],
        length: f64,
        axis: Axis,
        part: Part,
        profile: RailProfile,
    },
    Trunking {
        id: String,
        enclosure: String,
        face: Face,
        /// The fitted plate it is on.
        #[serde(deserialize_with = "Option::deserialize")]
        plate: Option<String>,
        from: [f64; 2],
        length: f64,
        axis: Axis,
        part: Part,
        width: f64,
        depth: f64,
        #[serde(rename = "type")]
        trunking_type: TrunkingType,
    },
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

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrunkingType {
    Slotted,
    Closed,
    Tray,
    /// The name of a type of the project's own.
    Custom(String),
}

/// A hole's shape: `{"round": diameter}` or `{"rect": [width, height]}`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    Round(f64),
    Rect([f64; 2]),
}

impl Shape {
    pub fn to_json(self) -> Value {
        match self {
            Shape::Round(d) => serde_json::json!({"round": d}),
            Shape::Rect(size) => serde_json::json!({"rect": size}),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CutOut {
    pub id: String,
    pub enclosure: String,
    pub face: Face,
    /// The fitted plate it is in.
    #[serde(deserialize_with = "Option::deserialize")]
    pub plate: Option<String>,
    pub at: [f64; 2],
    pub shape: Shape,
    pub note: Option<String>,
}

/// What a fitted plate is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlateUse {
    Gland,
    Connector,
    Mounting,
}

impl PlateUse {
    /// Its word in both files.
    pub fn word(self) -> &'static str {
        match self {
            PlateUse::Gland => "gland",
            PlateUse::Connector => "connector",
            PlateUse::Mounting => "mounting",
        }
    }
}

/// A gland plate, a connector plate or a side mounting plate, screwed to a face.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FittedPlate {
    pub id: String,
    pub enclosure: String,
    pub face: Face,
    #[serde(rename = "use")]
    pub usage: PlateUse,
    /// Its centre, in face millimetres.
    pub at: [f64; 2],
    /// Width, height.
    pub size: [f64; 2],
    pub part: Part,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mounting {
    Rail,
    Plate,
    Door,
    Wall,
}

/// What a device looks like when it is no box of its size. A length nobody typed is `None`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum DeviceShape {
    /// A circle as wide as the size.
    Round,
    /// A raised middle `nose` high, as deep as the size; above and below it the device is `shoulder` deep.
    Stepped {
        nose: Option<f64>,
        shoulder: Option<f64>,
    },
    Custom {
        blocks: Vec<Block>,
    },
}

/// A block of a custom shape, by its bottom-left corner from the front's.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Block {
    pub at: [f64; 2],
    /// Width, height.
    pub size: [f64; 2],
    pub depth: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

/// A terminal where it is printed on the front: the row inwards from its edge and the place along it, each counted from 1.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Terminal {
    pub label: String,
    pub edge: Edge,
    pub row: u16,
    pub place: u32,
}

/// What a comb busbar lies across.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Across {
    /// The rail its devices are on.
    pub rail: String,
    pub ends: Ends,
    pub edge: Edge,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Ends {
    /// The devices ECAD worked out.
    Auto,
    Between {
        from: String,
        to: String,
    },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Device {
    pub id: String,
    /// The enclosure it is in.
    pub enclosure: String,
    /// Its own location: the enclosure's or one under it.
    pub location: Location,
    pub tag: Option<String>,
    pub description: Option<String>,
    pub part: Part,
    /// Width, height, depth; `None` when the device has no datasheet size.
    pub size: Option<[f64; 3]>,
    /// How much of the depth is behind the face, of a device that goes through it; `None` while nobody typed it.
    #[serde(deserialize_with = "Option::deserialize")]
    pub behind: Option<f64>,
    pub mounting: Option<Mounting>,
    pub cut_out: Option<Shape>,
    pub pitch: Option<f64>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub shape: Option<DeviceShape>,
    pub terminals: Vec<Terminal>,
    /// Of a comb busbar on the panel, whose size and placement ECAD worked out.
    #[serde(deserialize_with = "Option::deserialize")]
    pub across: Option<Across>,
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
    /// The fitted plate it is on. One on a rail names the rail alone.
    #[serde(deserialize_with = "Option::deserialize")]
    pub plate: Option<String>,
}

impl Device {
    /// The name shown for the device: its tag, or its id when it has none.
    pub fn name(&self) -> &str {
        self.tag.as_deref().unwrap_or(&self.id)
    }

    /// Whether it goes through the face it is placed on: one on the door or a wall that is neither on a rail nor made to be mounted on a rail
    /// or a plate.
    pub fn goes_through(&self) -> bool {
        let is_made_for_plate = matches!(self.mounting, Some(Mounting::Rail | Mounting::Plate));
        self.placement.as_ref().is_some_and(|p| p.face != Face::Plate && p.rail.is_none() && !is_made_for_plate)
    }
}

impl Exchange {
    /// The enclosure's name for people: its location's full designation.
    pub fn location_name(&self) -> &str {
        &self.enclosure.location.designation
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

    /// The enclosure it is in.
    pub fn enclosure(&self) -> &str {
        match self {
            Run::Rail { enclosure, .. } | Run::Trunking { enclosure, .. } => enclosure,
        }
    }

    /// The fitted plate it is on.
    fn plate(&self) -> Option<&str> {
        match self {
            Run::Rail { plate, .. } | Run::Trunking { plate, .. } => plate.as_deref(),
        }
    }
}

fn bad(why: impl std::fmt::Display) -> Error {
    Error::invalid("exchange", format!("this is not a panel exchange file the plugin can read: {why}"))
}

/// The fingerprint ECAD gives `v`: the SHA-256, as 64 lower-case hex digits, of its canonical JSON (keys sorted,
/// no space) with `fingerprint`, `project`, `drawing_taken`, the enclosure's `description` and each device's `description`
/// left out. It covers only what a drawing from 3D depends on, so describing a device or renaming the
/// project does not change it.
pub fn fingerprint_of(v: &Value) -> String {
    let mut v = v.clone();
    if let Value::Object(m) = &mut v {
        m.remove("fingerprint");
        m.remove("project");
        m.remove("drawing_taken");
        if let Some(Value::Object(e)) = m.get_mut("enclosure") {
            e.remove("description");
            e.remove("ip_rating");
        }
        if let Some(Value::Array(ds)) = m.get_mut("devices") {
            for d in ds.iter_mut().filter_map(Value::as_object_mut) {
                d.remove("description");
                d.remove("terminals");
            }
        }
    }
    let text = sorted(&v).to_string();
    let hash = Sha256::digest(text.as_bytes());
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

/// `v` with every object's keys in sorted order, whatever order the map type keeps, so writing it is the
/// canonical form.
pub(crate) fn sorted(v: &Value) -> Value {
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

/// The first id that is not shaped as the reference says, an entry of another enclosure, or a rail a device names, or a fitted plate
/// anything names, that is not one of the file.
fn id_problem(x: &Exchange) -> Option<String> {
    if !id_shaped(&x.project.id, "prj-") {
        return Some(format!("the project's id {} is not `prj-` and 32 hex digits", x.project.id));
    }
    if !id_shaped(&x.enclosure.id, "enc-") {
        return Some(format!("the enclosure's id {} is not `enc-` and 32 hex digits", x.enclosure.id));
    }
    let items = x.runs.iter().map(Run::id).chain(x.cut_outs.iter().map(|c| c.id.as_str())).chain(x.fitted_plates.iter().map(|p| p.id.as_str()));
    if let Some(id) = items.into_iter().find(|id| !id_shaped(id, "pni-")) {
        return Some(format!("the run, cut-out or fitted plate id {id} is not `pni-` and 32 hex digits"));
    }
    if let Some(d) = x.devices.iter().find(|d| !id_shaped(&d.id, "cmp-")) {
        return Some(format!("the device id {} is not `cmp-` and 32 hex digits", d.id));
    }
    let mut locations = std::iter::once(&x.enclosure.location).chain(x.devices.iter().map(|d| &d.location));
    if let Some(l) = locations.find(|l| !id_shaped(&l.id, "loc-") || l.designation.trim().is_empty()) {
        return Some(format!("the location {} ({}) is not `loc-` and 32 hex digits with a designation", l.designation, l.id));
    }
    let runs = x.runs.iter().map(|r| (r.id(), r.enclosure()));
    let cut_outs = x.cut_outs.iter().map(|c| (c.id.as_str(), c.enclosure.as_str()));
    let plates = x.fitted_plates.iter().map(|p| (p.id.as_str(), p.enclosure.as_str()));
    let devices = x.devices.iter().map(|d| (d.name(), d.enclosure.as_str()));
    if let Some((name, e)) = runs.chain(cut_outs).chain(plates).chain(devices).find(|(_, e)| *e != x.enclosure.id) {
        return Some(format!("{name} is in enclosure {e}, and the file is for {}", x.enclosure.id));
    }
    for d in &x.devices {
        if let Some(rail) = d.placement.as_ref().and_then(|p| p.rail.as_deref())
            && !matches!(x.run(rail), Some(Run::Rail { .. }))
        {
            return Some(format!("device {} is placed on rail {rail}, which is not a rail of this file", d.name()));
        }
    }
    let runs = x.runs.iter().map(|r| (r.id(), r.plate()));
    let cut_outs = x.cut_outs.iter().map(|c| (c.id.as_str(), c.plate.as_deref()));
    let devices = x.devices.iter().map(|d| (d.name(), d.placement.as_ref().and_then(|p| p.plate.as_deref())));
    let named = runs.chain(cut_outs).chain(devices).filter_map(|(name, plate)| Some((name, plate?)));
    let mut lost = named.filter(|(_, plate)| !x.fitted_plates.iter().any(|p| p.id == *plate));
    lost.next().map(|(name, plate)| format!("{name} is on fitted plate {plate}, which is not in this file"))
}

/// Read a panel exchange file.
///
/// # Errors
/// `invalid-input` in words: more than [`MAX_BYTES`]; not JSON; another format or version; an unknown key or a
/// shape the reference does not describe; too many items; a length that is not finite or not within
/// ± [`MAX_MM`], or a size or run length below zero; an id not shaped as the reference says, an entry of another
/// enclosure, or one on a rail or a fitted plate the file does not hold; a turn that is not a quarter; a `drawing_taken` that is not 64 hex digits; a fingerprint that does not match the content.
pub fn read(bytes: &[u8]) -> Result<Exchange, Error> {
    if bytes.len() > MAX_BYTES {
        return Err(bad(format!("it is larger than {} MiB", MAX_BYTES / (1024 * 1024))));
    }
    let v: Value = serde_json::from_slice(bytes).map_err(|e| bad(format!("it is not JSON ({e})")))?;
    if v.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(bad(format!("its format is not {FORMAT}")));
    }
    if v.get("version").and_then(Value::as_u64) != Some(VERSION) {
        return Err(bad(match v.get("version").and_then(Value::as_u64) {
            Some(n) if n < VERSION => format!("it is version {n} and only version {VERSION} is read: export the panel again with this ECAD"),
            _ => format!("only version {VERSION} is read; update the plugin for a newer ECAD"),
        }));
    }
    let x: Exchange = serde_json::from_value(v.clone()).map_err(bad)?;
    if [x.devices.len(), x.runs.len(), x.cut_outs.len(), x.fitted_plates.len()].iter().any(|n| *n > MAX_ITEMS) {
        return Err(bad(format!("it has more than {MAX_ITEMS} devices, runs, cut-outs or fitted plates")));
    }
    if let Some(why) = length_problem(&x).or_else(|| id_problem(&x)) {
        return Err(bad(why));
    }
    if x.drawing_taken.as_ref().is_some_and(|f| f.len() != 64 || !f.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))) {
        return Err(bad("its `drawing_taken` is not a fingerprint"));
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
    lengths.extend(e.room.map(|v| ("the room's depth", v)));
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
    for p in &x.fitted_plates {
        lengths.extend(p.at.iter().map(|v| ("a fitted plate's centre", *v)));
        lengths.extend(p.size.iter().map(|v| ("a fitted plate's size", *v)));
    }
    for d in &x.devices {
        if let Some(s) = d.size {
            lengths.extend(s.iter().map(|v| ("a device's size", *v)));
        }
        lengths.extend(d.behind.map(|v| ("a device's depth", v)));
        if let Some(p) = &d.placement {
            lengths.extend(p.at.iter().map(|v| ("a device's place", *v)));
        }
        match &d.shape {
            Some(DeviceShape::Stepped { nose, shoulder }) => lengths.extend(nose.iter().chain(shoulder).map(|v| ("a device's depth", *v))),
            Some(DeviceShape::Custom { blocks }) => {
                lengths.extend(blocks.iter().flat_map(|b| b.size.into_iter().chain(b.depth)).map(|v| ("a block's size", v)));
                lengths.extend(blocks.iter().flat_map(|b| b.at).map(|v| ("a block's corner", v)));
            }
            Some(DeviceShape::Round) | None => {}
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
