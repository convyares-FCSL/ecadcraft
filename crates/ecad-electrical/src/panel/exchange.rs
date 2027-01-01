//! The panel exchange file (`ecad.panel-exchange`, version 5): one enclosure written for a 3D program, with
//! its faces, rails, trunking, cut-outs and fitted plates and every device in it, by stable id.
//!
//! # Semantics
//! - [`export`] reads the document and records nothing. The devices are the enclosure's
//!   ([`crate::panel::devices_of`]) whose mounting is not `elsewhere`, in natural tag order, untagged devices last by id.
//!   A device with no footprint has `placement: null`; one with no datasheet size has `size: null`.
//! - A comb busbar is one of the devices, with the place and length its devices give it and what it lies `across`. A 3D program shows it and
//!   does not move it: [`crate::panel::from_3d`] takes nothing back of one.
//! - Ids are written with their prefix and all 32 hex digits (`cmp-…`, `enc-…`, `pni-…`, `loc-…`); they are what a
//!   panel drawing names back, while tags and designations are for people and may change.
//! - A face is ECAD's own word for it ([`Face`]). What is written of an item is the same on every face.
//! - The depth of a device that goes through its face ([`goes_through`]) is the whole of it, as a 3D model has it: what stands in front
//!   and what is `behind`, which is written beside it.
//! - Every entry (device, run, cut-out, fitted plate) names its enclosure, though a file holds one. Every device gives its own location
//!   ([`ExchangeLocation`]): the enclosure's or one under it. Where the enclosure's location is in the list, and what it is
//!   called, says nothing about other enclosures.
//! - [`canonical`] writes the file: JSON with its keys sorted, no space, one newline at the end. Exporting
//!   the same enclosure twice with nothing changed gives the same bytes.
//! - The [`Fingerprint`] is the SHA-256 of the canonical JSON with `fingerprint` and what a drawing does not depend on left
//!   out ([`fingerprint`]). A panel drawing names the fingerprint of the export it was built from.
//! - `drawing_taken` is the fingerprint of the drawing from 3D the enclosure last took. A 3D program hands it back in its
//!   own file, which tells a drawing made after that update from one made before it.
//! - [`read`] is strict: the exact format and version, no unknown field, every length a finite number within
//!   ± [`MAX_MM`], at most [`MAX_DEVICES`] devices and [`MAX_RUNS`] runs, cut-outs and fitted plates, no entry of another
//!   enclosure, and a fingerprint that matches the content. It is used by tests and the reference doc's check; ECAD itself only writes the file.
//!
//! This module excludes writing the file to disk (the engine's `panelexport`) and the panel drawing that comes
//! back ([`crate::panel::drawing_file`]).

use std::cmp::Ordering;

use ecad_model::objects::panel::{
    Axis, BusbarEdge, BusbarEnds, CutOutShape, Face, MAX_MM, Mounting, PanelItemKind, PlateUse, RailProfile, TrunkingType,
};
use ecad_model::{Device, DeviceEdge, DeviceId, DeviceShape, Document, EnclosureId, LocationId, PanelItem, PanelItemId, ProjectId};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::CmdError;
use crate::locations::designations::Aspect;
use crate::panel::checks::run_names;
use crate::panel::depth::goes_through;
use crate::panel::terminals;

/// The `format` word of a panel exchange file.
pub const FORMAT: &str = "ecad.panel-exchange";
/// The only version this build writes and reads.
pub const VERSION: u32 = 5;
/// Most devices one file holds.
pub const MAX_DEVICES: usize = 10_000;
/// Most runs, most cut-outs and most fitted plates one file holds.
pub const MAX_RUNS: usize = 10_000;
/// Most bytes [`read`] reads: a file at [`MAX_DEVICES`] devices and
/// [`MAX_RUNS`] runs, cut-outs and fitted plates, each a few hundred bytes, can reach about 10 MB.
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

/// A part: number, manufacturer and supplier part number, each `null` when not set.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub manufacturer_part_no: Option<String>,
    pub manufacturer: Option<String>,
    pub supplier_part_no: Option<String>,
}

impl Part {
    fn of(p: &ecad_model::objects::parts::PartLine) -> Part {
        Part {
            manufacturer_part_no: p.manufacturer_part_no().map(str::to_string),
            manufacturer: p.manufacturer().map(str::to_string),
            supplier_part_no: p.supplier_part_no().map(str::to_string),
        }
    }
}

/// The project the file came from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExchangeProject {
    /// `prj-` and its 32 hex digits: the same after the project is renamed.
    pub id: String,
    /// The project's title, `null` when it has none.
    pub name: Option<String>,
}

/// A location of the project, by its id and its full designation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExchangeLocation {
    /// `loc-` and its 32 hex digits: the same after a rename.
    pub id: String,
    /// Its full designation (`+CP1+DOOR`).
    pub designation: String,
}

impl ExchangeLocation {
    /// Location `id` as it is in the project now; `?` for one that is not in its list.
    pub fn of(doc: &Document, id: LocationId) -> ExchangeLocation {
        let designation = doc.project().location_designation(id).unwrap_or_else(|| "?".to_string());
        ExchangeLocation { id: id_text("loc", &id.hex()), designation }
    }

    /// Whether its id is one and it has a designation.
    pub fn is_well_formed(&self) -> bool {
        self.id.strip_prefix("loc-").and_then(LocationId::parse).is_some() && !self.designation.trim().is_empty()
    }
}

/// The enclosure: its location, outer size, plate and door.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExchangeEnclosure {
    /// `enc-` and its 32 hex digits.
    pub id: String,
    /// Its location (`+CP1`, or `+CP1+A` for one under another).
    pub location: ExchangeLocation,
    /// Its location's description 1.
    pub description: Option<String>,
    /// Width, height, depth.
    pub size: [f64; 3],
    /// The plate's width and height.
    pub plate: [f64; 2],
    /// The door's width and height; `null` when it has none.
    pub door: Option<[f64; 2]>,
    /// From the front of the plate to the shut door; `null` while nobody typed it.
    pub room: Option<f64>,
    /// Its IP code (`IP65`).
    pub ip_rating: Option<String>,
    pub part: Part,
}

/// A straight run on a face: a DIN rail or a trunking run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ExchangeRun {
    Rail {
        id: String,
        enclosure: String,
        face: Face,
        /// The fitted plate it is on, `pni-…`.
        plate: Option<String>,
        from: [f64; 2],
        length: f64,
        axis: Axis,
        profile: RailProfile,
        part: Part,
    },
    Trunking {
        id: String,
        enclosure: String,
        face: Face,
        /// The fitted plate it is on, `pni-…`.
        plate: Option<String>,
        from: [f64; 2],
        length: f64,
        axis: Axis,
        width: f64,
        depth: f64,
        /// A built-in's word, or `{"custom": name}`.
        #[serde(rename = "type")]
        trunking_type: TrunkingType,
        part: Part,
    },
}

impl ExchangeRun {
    /// Its id and its enclosure's.
    fn ids(&self) -> (&str, &str) {
        match self {
            ExchangeRun::Rail { id, enclosure, .. } | ExchangeRun::Trunking { id, enclosure, .. } => (id, enclosure),
        }
    }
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
    /// The enclosure it is in, `enc-…`.
    pub enclosure: String,
    pub face: Face,
    /// The fitted plate it is in, `pni-…`; `null` for one in the face itself.
    pub plate: Option<String>,
    pub at: [f64; 2],
    pub shape: ExchangeShape,
    pub note: Option<String>,
}

/// A gland plate, a connector plate or a side mounting plate screwed to a face, by its centre.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExchangePlate {
    pub id: String,
    /// The enclosure it is in, `enc-…`.
    pub enclosure: String,
    pub face: Face,
    #[serde(rename = "use")]
    pub usage: PlateUse,
    pub at: [f64; 2],
    /// Width and height.
    pub size: [f64; 2],
    pub part: Part,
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
    /// The fitted plate it is on, `pni-…`; one on a rail names the rail alone.
    pub plate: Option<String>,
}

/// What a device looks like when it is no box of its size. Lengths are millimetres, a blank one `null`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ExchangeDeviceShape {
    /// A circle as wide as the size.
    Round,
    /// A raised middle `nose` high, as deep as the size; above and below it the device is `shoulder` deep.
    Stepped {
        nose: Option<f64>,
        shoulder: Option<f64>,
    },
    Custom {
        blocks: Vec<ExchangeBlock>,
    },
}

/// A block of a custom shape, by its bottom-left corner from the front's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExchangeBlock {
    pub at: [f64; 2],
    pub size: [f64; 2],
    pub depth: Option<f64>,
}

impl ExchangeDeviceShape {
    fn of(s: &DeviceShape) -> ExchangeDeviceShape {
        let mm = |v: &Option<ecad_model::geometry::units::Mm>| v.map(|v| v.0);
        match s {
            DeviceShape::Round => ExchangeDeviceShape::Round,
            DeviceShape::Stepped { nose, shoulder } => ExchangeDeviceShape::Stepped { nose: mm(nose), shoulder: mm(shoulder) },
            DeviceShape::Custom { blocks } => {
                let block = |b: &ecad_model::ShapeBlock| ExchangeBlock {
                    at: [b.at.x.0, b.at.y.0],
                    size: [b.size.width.0, b.size.height.0],
                    depth: mm(&b.depth),
                };
                ExchangeDeviceShape::Custom { blocks: blocks.iter().map(block).collect() }
            }
        }
    }

    fn numbers(&self) -> Vec<f64> {
        match self {
            ExchangeDeviceShape::Round => Vec::new(),
            ExchangeDeviceShape::Stepped { nose, shoulder } => nose.iter().chain(shoulder).copied().collect(),
            ExchangeDeviceShape::Custom { blocks } => blocks.iter().flat_map(|b| b.at.into_iter().chain(b.size).chain(b.depth)).collect(),
        }
    }
}

/// A terminal where it is printed on the device's front: the row inwards from its edge and the place along it, from the left or the top, each
/// counted from 1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExchangeTerminal {
    pub label: String,
    pub edge: DeviceEdge,
    pub row: u16,
    pub place: u32,
}

/// What a comb busbar lies across.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExchangeAcross {
    /// The rail its devices are on, `pni-…`.
    pub rail: String,
    pub ends: ExchangeEnds,
    pub edge: BusbarEdge,
}

/// From which device to which a comb busbar lies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ExchangeEnds {
    /// From the first to the last device on the rail that its runs join.
    Auto,
    /// From one to the other, `cmp-…` each.
    Between { from: String, to: String },
}

/// One device in the enclosure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExchangeDevice {
    /// `cmp-` and its 32 hex digits.
    pub id: String,
    /// The enclosure it is in, `enc-…`.
    pub enclosure: String,
    /// Its own location: the enclosure's or one under it.
    pub location: ExchangeLocation,
    pub tag: Option<String>,
    pub description: Option<String>,
    pub part: Part,
    /// Width, height, depth from its datasheet, a terminal strip as wide as its positions; `null` when it has none. The depth is the
    /// whole one: `behind` is part of it.
    pub size: Option<[f64; 3]>,
    /// How much of the depth lies behind the face it goes through; `null` for one that goes through none, or of which nobody typed it.
    pub behind: Option<f64>,
    pub mounting: Option<Mounting>,
    pub cut_out: Option<ExchangeShape>,
    /// A terminal strip's width per position.
    pub pitch: Option<f64>,
    /// `null` for a box of its size, and for a device with no size.
    pub shape: Option<ExchangeDeviceShape>,
    /// Its labels as they are printed on its front, typed or worked out from its symbols; none of a terminal strip, whose positions have their
    /// own order.
    pub terminals: Vec<ExchangeTerminal>,
    /// Of a comb busbar on the panel: what it lies across. Its size and placement are worked out from those devices.
    pub across: Option<ExchangeAcross>,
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
    /// The fingerprint of the drawing from 3D the enclosure last took; `null` when it has taken none.
    #[serde(deserialize_with = "Option::deserialize")]
    pub drawing_taken: Option<Fingerprint>,
    /// In the order of their numbers: the nth rail here is ECAD's `Rail n`, the nth trunking run its `Trunking n`.
    pub runs: Vec<ExchangeRun>,
    pub cut_outs: Vec<ExchangeCutOut>,
    /// In the order of their numbers: the nth of one use here is ECAD's `Gland plate n`, `Connector plate n` or `Side mounting plate n`.
    pub fitted_plates: Vec<ExchangePlate>,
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
    pub fitted_plates: usize,
}

impl PanelExchange {
    /// How many devices, rails, trunking runs, cut-outs and fitted plates it holds.
    pub fn counts(&self) -> Counts {
        Counts {
            devices: self.devices.len(),
            without_size: self.devices.iter().filter(|d| d.size.is_none()).count(),
            not_in_panel: self.devices.iter().filter(|d| d.placement.is_none()).count(),
            rails: self.runs.iter().filter(|r| matches!(r, ExchangeRun::Rail { .. })).count(),
            trunking: self.runs.iter().filter(|r| matches!(r, ExchangeRun::Trunking { .. })).count(),
            cut_outs: self.cut_outs.len(),
            fitted_plates: self.fitted_plates.len(),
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
        (None, Some(_)) => Err(CmdError::not_found("enclosure", "No such enclosure.")),
        _ => Err(CmdError::Input("Give `location` or `enclosure`.".into())),
    }
}

/// The device id a file's `cmp-…` names; `None` when it is not one.
pub fn device_id(text: &str) -> Option<DeviceId> {
    text.strip_prefix("cmp-").and_then(DeviceId::parse)
}

/// The project id a file's `prj-…` names; `None` when it is not one.
pub fn project_id(text: &str) -> Option<ProjectId> {
    text.strip_prefix("prj-").and_then(ProjectId::parse)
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

/// The item that says where comb busbar `d` lies on a panel.
pub(crate) fn busbar_of(doc: &Document, d: DeviceId) -> Option<(PanelItemId, &PanelItem)> {
    doc.panel_items().iter().find(|(_, it)| matches!(&it.kind, PanelItemKind::Busbar { device, .. } if *device == d)).map(|(id, it)| (*id, it))
}

fn across(kind: &PanelItemKind) -> Option<ExchangeAcross> {
    let PanelItemKind::Busbar { rail, ends, edge, .. } = kind else { return None };
    let ends = match ends {
        BusbarEnds::Auto => ExchangeEnds::Auto,
        BusbarEnds::Between { from, to } => ExchangeEnds::Between { from: device_text(*from), to: device_text(*to) },
    };
    Some(ExchangeAcross { rail: item_text(*rail), ends, edge: *edge })
}

fn exchange_device(doc: &Document, enclosure: &str, location: LocationId, id: DeviceId, d: &Device) -> ExchangeDevice {
    let sheet = doc.sheet_of(id).unwrap_or(std::borrow::Cow::Borrowed(&*d.datasheet));
    let placed = crate::panel::footprint_of(doc, id);
    // One not in panel yet goes through what it is made to be mounted in.
    let through = placed.as_ref().map_or(matches!(sheet.mounting, Some(Mounting::Door | Mounting::Wall)), |f| {
        goes_through(sheet.mounting, f.place.face, f.place.rail.is_some())
    });
    let behind = sheet.behind.filter(|_| through);
    let bar = busbar_of(doc, id);
    let lies = bar.and_then(|(_, item)| Some((item, crate::panel::busbar_span(doc, item)?)));
    let on_edge = lies.map(|(item, span)| {
        let at = span.bar.centre();
        // As its devices, it lies turned on an upright rail: their top is to the right.
        let turn = if span.axis == Axis::Vertical { 270 } else { 0 };
        ExchangePlacement { face: item.face, at: [at.x.0, at.y.0], turn, rail: None, plate: None }
    });
    let placement = placed.map(|f| (crate::panel::stands(doc, &f), f)).map(|((middle, turn), f)| ExchangePlacement {
        face: f.place.face,
        at: [middle.x.0, middle.y.0],
        turn: match turn {
            ecad_model::objects::panel::QuarterTurn::R0 => 0,
            ecad_model::objects::panel::QuarterTurn::R90 => 90,
            ecad_model::objects::panel::QuarterTurn::R180 => 180,
            ecad_model::objects::panel::QuarterTurn::R270 => 270,
        },
        rail: f.place.rail.map(item_text),
        plate: f.place.plate.map(item_text),
    });
    let shown = if crate::terminal_strips::strip_of(doc, id).is_some() { Default::default() } else { terminals::printed(doc, id) };
    let printed = terminals::EDGES.iter().zip(shown).flat_map(|((edge, _), line)| {
        line.rows.into_iter().flat_map(move |(row, places)| {
            places.into_iter().map(move |(place, label)| ExchangeTerminal {
                label,
                edge: *edge,
                row: u16::from(row) + 1,
                place: u32::from(place) + 1,
            })
        })
    });
    ExchangeDevice {
        id: device_text(id),
        enclosure: enclosure.to_string(),
        location: ExchangeLocation::of(doc, location),
        tag: crate::devices::tags::tag_shown_of(doc, id),
        description: text_of(&d.description),
        part: Part {
            manufacturer_part_no: d.manufacturer_part_no().map(str::to_string),
            manufacturer: d.manufacturer().map(str::to_string),
            supplier_part_no: d.supplier_part_no().map(str::to_string),
        },
        // A 3D model needs the depth too: a size without one is left out and counted (`without_size`). The front is the panel page's own.
        size: sheet.size.and_then(|s| s.whole()).map(|s| {
            let front = crate::panel::footprint_size(doc, id).size;
            // A comb busbar is as long as its devices span.
            let width = lies.map_or(front.width.0, |(_, span)| span.length);
            [width, front.height.0, s.depth.0 + behind.map_or(0.0, |b| b.0)]
        }),
        behind: behind.map(|b| b.0),
        mounting: sheet.mounting,
        cut_out: sheet.cut_out.as_ref().map(ExchangeShape::of),
        pitch: sheet.pitch.map(|p| p.0),
        shape: sheet.size.and(sheet.shape.as_ref()).map(ExchangeDeviceShape::of),
        terminals: printed.collect(),
        across: bar.and_then(|(_, item)| across(&item.kind)),
        placement: placement.or(on_edge),
    }
}

/// Enclosure `e` of project `project` as a panel exchange file, with its fingerprint.
///
/// # Errors
/// No such enclosure; more than [`MAX_DEVICES`] devices or [`MAX_RUNS`] runs, cut-outs or fitted plates (no partial file).
pub fn export(doc: &Document, project: ProjectId, e: EnclosureId) -> Result<PanelExchange, CmdError> {
    let enc = doc.enclosures().get(&e).ok_or(CmdError::not_found("enclosure", "No such enclosure."))?;
    let location = ExchangeLocation::of(doc, enc.location);
    let code = &location.designation;
    let enclosure = id_text("enc", &e.hex());
    let mut ids: Vec<(DeviceId, Option<String>)> = crate::panel::devices_of(doc, e)
        .into_iter()
        .filter(|id| doc.sheet_of(*id).is_some_and(|s| s.mounting != Some(Mounting::Elsewhere)))
        .map(|id| (id, crate::devices::tags::tag_shown_of(doc, id)))
        .collect();
    if ids.len() > MAX_DEVICES {
        return Err(CmdError::refused(format!("{code} has {} devices; a panel exchange file holds at most {MAX_DEVICES}.", ids.len())));
    }
    ids.sort_by(device_order);
    // A device is in an enclosure by its location, so each has one; one with none kept is taken to be at the enclosure's.
    let devices = (ids.iter())
        .filter_map(|(id, _)| {
            let l = crate::locations::location_id(doc, *id).unwrap_or(enc.location);
            doc.devices().get(id).map(|d| exchange_device(doc, &enclosure, l, *id, d))
        })
        .collect();
    let mut runs = Vec::new();
    let mut cut_outs = Vec::new();
    let mut fitted_plates = Vec::new();
    let numbered = run_names(doc, e).into_iter().map(|(id, _)| id);
    let others = doc.panel_items().iter().filter(|(_, i)| i.enclosure == e && matches!(i.kind, PanelItemKind::CutOut { .. })).map(|(id, _)| *id);
    for id in numbered.chain(others) {
        let Some(item) = doc.panel_items().get(&id) else { continue };
        let (face, plate) = (item.face, item.plate.map(item_text));
        match &item.kind {
            PanelItemKind::Rail { from, length, axis, profile, part } => runs.push(ExchangeRun::Rail {
                id: item_text(id),
                enclosure: enclosure.clone(),
                face,
                plate,
                from: [from.x.0, from.y.0],
                length: length.0,
                axis: *axis,
                profile: *profile,
                part: Part::of(part),
            }),
            PanelItemKind::Trunking { from, length, axis, width, depth, trunking_type, part, .. } => runs.push(ExchangeRun::Trunking {
                id: item_text(id),
                enclosure: enclosure.clone(),
                face,
                plate,
                from: [from.x.0, from.y.0],
                length: length.0,
                axis: *axis,
                width: width.0,
                depth: depth.0,
                trunking_type: trunking_type.clone(),
                part: Part::of(part),
            }),
            PanelItemKind::CutOut { at, shape } => cut_outs.push(ExchangeCutOut {
                id: item_text(id),
                enclosure: enclosure.clone(),
                face,
                plate,
                at: [at.x.0, at.y.0],
                shape: ExchangeShape::of(shape),
                note: text_of(&item.note),
            }),
            PanelItemKind::FittedPlate { usage, at, size, part } => fitted_plates.push(ExchangePlate {
                id: item_text(id),
                enclosure: enclosure.clone(),
                face,
                usage: *usage,
                at: [at.x.0, at.y.0],
                size: [size.width.0, size.height.0],
                part: Part::of(part),
            }),
            // A comb busbar is among the devices.
            PanelItemKind::Dimension { .. } | PanelItemKind::Busbar { .. } => {}
        }
    }
    if runs.len().max(cut_outs.len()).max(fitted_plates.len()) > MAX_RUNS {
        return Err(CmdError::refused(format!(
            "{code} has more than {MAX_RUNS} runs, cut-outs or fitted plates; a panel exchange file holds at most that many."
        )));
    }
    let mut x = PanelExchange {
        format: FORMAT.into(),
        version: VERSION,
        fingerprint: Fingerprint(String::new()),
        project: ExchangeProject { id: id_text("prj", &project.hex()), name: text_of(&doc.project().info.title) },
        enclosure: ExchangeEnclosure {
            id: enclosure,
            location,
            description: crate::language::description(doc, Aspect::Location, &enc.location.hex()),
            size: [enc.size.width.0, enc.size.height.0, enc.size.depth.0],
            plate: [enc.plate.width.0, enc.plate.height.0],
            door: enc.door.map(|d| [d.width.0, d.height.0]),
            room: enc.room.map(|r| r.0),
            ip_rating: enc.ip_rating.as_ref().map(ToString::to_string),
            part: Part::of(&enc.part),
        },
        frame: FRAME.into(),
        drawing_taken: enc.in_3d.as_ref().map(|d| Fingerprint(d.taken.0.hex())),
        runs,
        cut_outs,
        fitted_plates,
        devices,
    };
    x.fingerprint = fingerprint(&x)?;
    Ok(x)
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

/// The fingerprint of `x`: the SHA-256 of its canonical JSON with `fingerprint`, `drawing_taken`, the project's id
/// and name, the enclosure's description and IP code, and each device's `description` and `terminals` left out (a drawing does not show them).
///
/// # Errors
/// A number JSON cannot write (never for a file [`export`] made).
pub fn fingerprint(x: &PanelExchange) -> Result<Fingerprint, CmdError> {
    let mut v = to_value(x)?;
    if let Value::Object(m) = &mut v {
        // Only what a drawing from 3D depends on: names and descriptions are left out, so renaming the project
        // or describing a device does not ask for a new drawing, and neither does taking one.
        m.remove("fingerprint");
        m.remove("drawing_taken");
        m.remove("project");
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

/// Why a file of the 3D link whose version is not `read` is refused, and for an older one what to do.
pub(crate) fn version_words(head: &Value, read: u32, again: &str) -> String {
    match head.get("version").and_then(Value::as_u64) {
        Some(n) if n < u64::from(read) => format!("it is version {n} and only version {read} is read: {again}"),
        _ => format!("only version {read} is read"),
    }
}

fn bad(why: impl std::fmt::Display) -> CmdError {
    CmdError::refused(format!("The panel exchange file is not one ECAD can read: {why}."))
}

/// Why what the file says of enclosures and locations does not hold, if it does not.
fn belonging_problem(x: &PanelExchange) -> Option<String> {
    if project_id(&x.project.id).is_none() {
        return Some(format!("`{}` is not a project id", x.project.id));
    }
    let mut locations = std::iter::once(&x.enclosure.location).chain(x.devices.iter().map(|d| &d.location));
    if let Some(l) = locations.find(|l| !l.is_well_formed()) {
        return Some(format!("`{}` ({}) is not a location's id and designation", l.id, l.designation));
    }
    let runs = x.runs.iter().map(ExchangeRun::ids);
    let cut_outs = x.cut_outs.iter().map(|c| (c.id.as_str(), c.enclosure.as_str()));
    let plates = x.fitted_plates.iter().map(|p| (p.id.as_str(), p.enclosure.as_str()));
    let devices = x.devices.iter().map(|d| (d.id.as_str(), d.enclosure.as_str()));
    let other = runs.chain(cut_outs).chain(plates).chain(devices).find(|(_, e)| *e != x.enclosure.id);
    other.map(|(id, e)| format!("{id} is in enclosure {e}, and the file is for {}", x.enclosure.id))
}

/// Whether `t` is a SHA-256 as both files write one: 64 lower-case hex digits.
fn is_hash(t: &str) -> bool {
    t.len() == 64 && t.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn mm_ok(v: f64) -> bool {
    v.is_finite() && v.abs() <= MAX_MM
}

/// Reads a panel exchange file, strictly.
///
/// # Errors
/// More than [`MAX_BYTES`]; not JSON of this shape (an unknown field included); another format or version;
/// too many devices, runs, cut-outs or fitted plates; a project id that is not one; a location that is not an id and a designation; an entry of another enclosure; a length that is not finite or not within ± [`MAX_MM`]; a `drawing_taken` that is not 64 hex digits; a fingerprint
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
        return Err(bad(version_words(&head, VERSION, "export the panel again")));
    }
    let x: PanelExchange = serde_json::from_value(head).map_err(bad)?;
    if x.devices.len() > MAX_DEVICES {
        return Err(bad(format!("it has more than {MAX_DEVICES} devices")));
    }
    if x.runs.len().max(x.cut_outs.len()).max(x.fitted_plates.len()) > MAX_RUNS {
        return Err(bad(format!("it has more than {MAX_RUNS} runs, cut-outs or fitted plates")));
    }
    if let Some(why) = belonging_problem(&x) {
        return Err(bad(why));
    }
    if x.drawing_taken.as_ref().is_some_and(|t| !is_hash(&t.0)) {
        return Err(bad("its drawing_taken is not 64 hex digits"));
    }
    let mut numbers: Vec<f64> = Vec::new();
    numbers.extend(x.enclosure.size);
    numbers.extend(x.enclosure.plate);
    numbers.extend(x.enclosure.door.into_iter().flatten());
    numbers.extend(x.enclosure.room);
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
    for p in &x.fitted_plates {
        numbers.extend(p.at.into_iter().chain(p.size));
    }
    for d in &x.devices {
        numbers.extend(d.size.into_iter().flatten().chain(d.behind));
        numbers.extend(d.cut_out.iter().flat_map(ExchangeShape::numbers));
        numbers.extend(d.pitch);
        numbers.extend(d.shape.iter().flat_map(ExchangeDeviceShape::numbers));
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
