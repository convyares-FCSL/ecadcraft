//! The panel drawing file (`ecad.panel-drawing`, version 5) as a 3D program writes it: where each device of one enclosure stands,
//! its rails, trunking, plate, door, cut-outs and fitted plates, and one view for each different part. Read here into typed values, or refused.
//!
//! # Semantics
//! - Reading is strict: at most [`MAX_BYTES`], the one version, every key written, no other key, every limit of the reference. The
//!   first thing wrong refuses the whole file, in one sentence that names it. Whoever reads the file from disk checks its size
//!   against [`MAX_BYTES`] first.
//! - The file is whole and unchanged: its fingerprint and the name of every view are worked out again from what was read.
//! - What the file says is kept together where it holds together: a device that stands in 3D has a place, with all of
//!   [`DrawnShape`] or, for a stand-in, none of it, and any other device has neither. Only one with a shape on the plate or the door has an outline from
//!   the left; a component left out names its device where the reason needs one ([`LeftOutWhy`]).
//! - A `null` that is no reason to refuse stays one: a rail's profile that is not one of ECAD's, a trunking's type, a
//!   room 3D could not measure.
//! - [`DrawingFile::check_for`] is the only part that looks at a project: whether the file is for it.
//!
//! Excludes: comparing the file with the project and recording anything from it.

use std::collections::BTreeMap;
use std::fmt::Display;
use std::marker::PhantomData;

use ecad_model::geometry::units::Mm;
use ecad_model::naming::text::{Text, clip, strip_hidden};
use ecad_model::naming::words::unknown_word_message;
use ecad_model::objects::panel::{Axis, CutOutShape, Face, FacePt, MAX_MM, PlateUse, QuarterTurn, RailProfile, Size2, Size3, TrunkingType};
use ecad_model::objects::underlay::AssetHash;
use ecad_model::{DeviceId, Document, EnclosureId, LocationId, PanelItemId, PanelItemKind, ProjectId, Word};
use serde::de::{Error as _, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use serde_json::value::RawValue;

use crate::CmdError;
use crate::panel::exchange::{ExchangeShape, Fingerprint, device_id, enclosure_id, item_id, item_text, project_id, version_words};
use crate::panel::part_view::PartView;

/// A text of the file: a tag, a designation, a part's number, the program that made it.
pub type DrawingText = Text<256>;

/// The file's `format`.
pub const FORMAT: &str = "ecad.panel-drawing";
/// The one version read.
pub const VERSION: u32 = 5;
/// Largest file read, in bytes.
pub const MAX_BYTES: usize = 64 * 1024 * 1024;
/// Most devices, runs, cut-outs, fitted plates and components left out, each.
pub const MAX_ENTRIES: usize = 10_000;
/// Most views.
pub const MAX_VIEWS: usize = 2_000;
/// How far a view's box may differ from the size of what it shows, in millimetres.
const SIZE_SLACK: f64 = 0.1;

/// A panel drawing file as read.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawingFile {
    pub fingerprint: Fingerprint,
    /// The program that made it and its version, for messages.
    pub made_by: Option<DrawingText>,
    pub project: ProjectId,
    /// The fingerprint of the export last imported in 3D.
    pub built_from: Fingerprint,
    /// The fingerprint of the drawing ECAD had last taken when it wrote that export.
    pub drawing_taken: Option<Fingerprint>,
    pub enclosure: DrawnEnclosure,
    pub runs: BTreeMap<PanelItemId, DrawnRun>,
    pub cut_outs: BTreeMap<PanelItemId, DrawnCutOut>,
    pub fitted_plates: BTreeMap<PanelItemId, DrawnPlate>,
    pub devices: BTreeMap<DeviceId, DrawnDevice>,
    pub left_out: Vec<LeftOut>,
    /// Each view under its name; every one is the plate's, the door's or a device's.
    pub views: BTreeMap<AssetHash, PartView>,
}

/// The enclosure in 3D.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawnEnclosure {
    pub id: EnclosureId,
    pub location: DrawnLocation,
    /// Its outer size.
    pub size: Size3,
    pub size_from: Origin,
    /// From the front of the plate to the shut door; `None` when it could not be measured.
    pub room: Option<Mm>,
    pub plate: DrawnFace,
    pub door: Option<DrawnFace>,
}

/// A location as the export gave it, for matching and messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawnLocation {
    pub id: LocationId,
    pub designation: DrawingText,
}

/// The mounting plate or the door in 3D.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawnFace {
    pub size: Size2,
    /// Its outline, with every hole that is not a cut-out of its own.
    pub view: AssetHash,
}

/// Where a length or size comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// Read from the model's own geometry.
    Measured,
    /// From other numbers: positions and a pitch, or a box round a part at an angle.
    WorkedOut,
}

/// The maker and part number of the model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrawnPart {
    #[serde(deserialize_with = "written")]
    pub manufacturer: Option<DrawingText>,
    #[serde(deserialize_with = "written")]
    pub manufacturer_part_no: Option<DrawingText>,
}

/// A rail or a trunking run in 3D.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawnRun {
    pub kind: DrawnRunKind,
    pub place: RunPlace,
    /// The length to cut.
    pub length: Mm,
    pub width: Mm,
    pub depth: Mm,
    pub length_from: Origin,
    pub part: DrawnPart,
    /// The place in the export, when the 3D design took it or already stood there.
    pub agreed: Option<RunPlace>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrawnRunKind {
    /// `None`: a profile that is not one of ECAD's.
    Rail(Option<RailProfile>),
    /// `None`: the 3D program does not know the type.
    Trunking(Option<TrunkingType>),
}

/// Where a run lies: its left or bottom end, on the centre line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RunPlace {
    pub face: Face,
    pub from: FacePt,
    pub axis: Axis,
}

/// A hole that is something by itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawnCutOut {
    pub place: CentrePlace,
    pub shape: CutOutShape,
    pub agreed: Option<CentrePlace>,
}

/// A gland plate, a connector plate or a side mounting plate in 3D.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawnPlate {
    pub place: CentrePlace,
    pub usage: PlateUse,
    pub size: Size2,
    pub part: DrawnPart,
    pub agreed: Option<CentrePlace>,
}

/// Where the centre of a cut-out or a fitted plate is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CentrePlace {
    pub face: Face,
    pub at: FacePt,
}

/// A device of the export.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawnDevice {
    pub location: DrawnLocation,
    pub tag: Option<DrawingText>,
    pub part: DrawnPart,
    /// The size in the export the 3D part was made from.
    pub exported_size: Option<Size3>,
    /// `None` when it is not in the 3D design, or not on a face.
    pub stands: Option<Stands>,
    /// The place in the export, when the 3D design took it or already stood there.
    pub agreed: Option<DevicePlace>,
}

/// How a device stands in 3D.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stands {
    pub place: DevicePlace,
    /// The rail of this file it sits on, on the same face.
    pub rail: Option<PanelItemId>,
    /// `None` for a stand-in: a box that marks the place of a device whose size the 3D program does not know.
    pub shape: Option<DrawnShape>,
}

/// What a device is like in 3D.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawnShape {
    /// How far its foremost point stands from its face, outwards.
    pub front: Mm,
    /// Its box before the turn.
    pub size: Size3,
    pub size_from: Origin,
    pub drawn: Drawn,
    pub view: AssetHash,
    /// Its outline from the cabinet's left as it stands, its whole depth by its height; `None` on a wall, or when none could be made.
    pub from_left: Option<AssetHash>,
}

/// Where the centre of a device's front is, and its turn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DevicePlace {
    pub face: Face,
    pub at: FacePt,
    pub turn: QuarterTurn,
}

/// How a device's view was drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Drawn {
    Detailed,
    /// An outline, as the person chose.
    Outline,
    /// An outline, because its lines could not be made.
    TooHeavy,
}

/// A component of the 3D design that is not placed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftOut {
    pub name: DrawingText,
    pub why: LeftOutWhy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftOutWhy {
    /// No device of ECAD's is assigned to it.
    NoDevice,
    /// It stands on none of the twelve faces.
    OffFace(Option<DeviceId>),
    /// The device is on two parts, and neither is placed.
    UsedTwice(DeviceId),
    /// All of it lies behind the door or the wall it is on, so nothing of it is seen.
    BehindDoor(DeviceId),
}

// The file as written: every struct's fields stand in the order of the canonical form, so writing one out gives that form.

#[derive(Deserialize)]
struct Head {
    #[serde(default)]
    format: Value,
    #[serde(default)]
    version: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileText<'a> {
    built_from: String,
    #[serde(deserialize_with = "cut_outs")]
    cut_outs: Vec<FileCutOut>,
    #[serde(deserialize_with = "devices")]
    devices: Vec<FileDevice>,
    #[serde(deserialize_with = "written")]
    drawing_taken: Option<String>,
    enclosure: FileEnclosure,
    fingerprint: String,
    #[serde(deserialize_with = "fitted_plates")]
    fitted_plates: Vec<FilePlate>,
    format: String,
    #[serde(deserialize_with = "left_out")]
    left_out: Vec<FileLeftOut>,
    #[serde(deserialize_with = "written")]
    made_by: Option<DrawingText>,
    project: String,
    #[serde(deserialize_with = "runs")]
    runs: Vec<FileRun>,
    version: u32,
    #[serde(borrow, deserialize_with = "views")]
    views: Vec<(String, &'a RawValue)>,
}

/// What the fingerprint is worked out from: all but `fingerprint` and `made_by`.
#[derive(Serialize)]
struct Content<'a> {
    built_from: &'a str,
    cut_outs: &'a [FileCutOut],
    devices: &'a [FileDevice],
    drawing_taken: Option<&'a str>,
    enclosure: &'a FileEnclosure,
    fitted_plates: &'a [FilePlate],
    format: &'a str,
    left_out: &'a [FileLeftOut],
    project: &'a str,
    runs: &'a [FileRun],
    version: u32,
    views: &'a BTreeMap<AssetHash, PartView>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileLocation {
    designation: DrawingText,
    id: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileEnclosure {
    #[serde(deserialize_with = "written")]
    door: Option<FileFace>,
    id: String,
    location: FileLocation,
    plate: FileFace,
    #[serde(deserialize_with = "written")]
    room: Option<f64>,
    size: [f64; 3],
    size_from: Origin,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileFace {
    size: [f64; 2],
    view: String,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum FileRunKind {
    Rail,
    Trunking,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileRunPlace {
    #[serde(deserialize_with = "word")]
    axis: Axis,
    #[serde(deserialize_with = "word")]
    face: Face,
    from: [f64; 2],
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileRun {
    #[serde(deserialize_with = "written")]
    agreed: Option<FileRunPlace>,
    #[serde(deserialize_with = "word")]
    axis: Axis,
    depth: f64,
    enclosure: String,
    #[serde(deserialize_with = "word")]
    face: Face,
    from: [f64; 2],
    id: String,
    kind: FileRunKind,
    length: f64,
    length_from: Origin,
    part: DrawnPart,
    /// A rail's key only: `None` where it is not written.
    #[serde(default, deserialize_with = "word_or_null", skip_serializing_if = "Option::is_none")]
    profile: Option<Option<RailProfile>>,
    /// A trunking's key only: `None` where it is not written.
    #[serde(default, rename = "type", deserialize_with = "type_or_null", skip_serializing_if = "Option::is_none")]
    trunking_type: Option<Option<TrunkingType>>,
    width: f64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileCentrePlace {
    at: [f64; 2],
    #[serde(deserialize_with = "word")]
    face: Face,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileCutOut {
    #[serde(deserialize_with = "written")]
    agreed: Option<FileCentrePlace>,
    at: [f64; 2],
    enclosure: String,
    #[serde(deserialize_with = "word")]
    face: Face,
    id: String,
    shape: ExchangeShape,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FilePlate {
    #[serde(deserialize_with = "written")]
    agreed: Option<FileCentrePlace>,
    at: [f64; 2],
    enclosure: String,
    #[serde(deserialize_with = "word")]
    face: Face,
    id: String,
    part: DrawnPart,
    size: [f64; 2],
    #[serde(rename = "use", deserialize_with = "word")]
    usage: PlateUse,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileDevicePlace {
    at: [f64; 2],
    #[serde(deserialize_with = "word")]
    face: Face,
    turn: u16,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FilePlacement {
    at: [f64; 2],
    #[serde(deserialize_with = "word")]
    face: Face,
    #[serde(deserialize_with = "written")]
    rail: Option<String>,
    turn: u16,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileDevice {
    #[serde(deserialize_with = "written")]
    agreed: Option<FileDevicePlace>,
    #[serde(deserialize_with = "written")]
    drawn: Option<Drawn>,
    enclosure: String,
    #[serde(deserialize_with = "written")]
    exported_size: Option<[f64; 3]>,
    #[serde(deserialize_with = "written")]
    from_left: Option<String>,
    #[serde(deserialize_with = "written")]
    front: Option<f64>,
    id: String,
    location: FileLocation,
    part: DrawnPart,
    #[serde(deserialize_with = "written")]
    placement: Option<FilePlacement>,
    #[serde(deserialize_with = "written")]
    size: Option<[f64; 3]>,
    #[serde(deserialize_with = "written")]
    size_from: Option<Origin>,
    #[serde(deserialize_with = "written")]
    tag: Option<DrawingText>,
    #[serde(deserialize_with = "written")]
    view: Option<String>,
}

impl FileDevice {
    /// Its name in a message: its tag, or its id when it has none.
    fn name(&self) -> String {
        match &self.tag {
            Some(t) => clip(t, 60),
            None => format!("device {}", clip(&self.id, 60)),
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum FileWhy {
    NoDevice,
    OffFace,
    UsedTwice,
    BehindDoor,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileLeftOut {
    #[serde(deserialize_with = "written")]
    device: Option<String>,
    name: DrawingText,
    why: FileWhy,
}

/// A value that may be `null` but whose key must be there.
fn written<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    Option::deserialize(d)
}

/// A word written exactly as it is.
fn exact<T: Word, E: serde::de::Error>(text: &str) -> Result<T, E> {
    T::parse(text).filter(|w| w.word() == text).ok_or_else(|| E::custom(unknown_word_message(&clip(text, 60), "", T::WORDS).replacen("  ", " ", 1)))
}

fn word<'de, D: Deserializer<'de>, T: Word>(d: D) -> Result<T, D::Error> {
    exact(&String::deserialize(d)?)
}

/// A word or `null` of a key that is written.
fn word_or_null<'de, D: Deserializer<'de>, T: Word>(d: D) -> Result<Option<Option<T>>, D::Error> {
    Option::<String>::deserialize(d)?.map(|t| exact(&t)).transpose().map(Some)
}

/// A trunking type or `null` of a key that is written.
fn type_or_null<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Option<TrunkingType>>, D::Error> {
    Option::<TrunkingType>::deserialize(d).map(Some)
}

/// A list of at most [`MAX_ENTRIES`], given up at the first entry over it.
fn at_most<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D, what: &'static str) -> Result<Vec<T>, D::Error> {
    struct List<T>(&'static str, PhantomData<T>);
    impl<'de, T: Deserialize<'de>> Visitor<'de> for List<T> {
        type Value = Vec<T>;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "a list of {}", self.0)
        }

        fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Vec<T>, A::Error> {
            let mut out = Vec::new();
            while out.len() < MAX_ENTRIES {
                match a.next_element()? {
                    Some(v) => out.push(v),
                    None => return Ok(out),
                }
            }
            match a.next_element::<IgnoredAny>()? {
                Some(_) => Err(A::Error::custom(format_args!("it has more than {MAX_ENTRIES} {}", self.0))),
                None => Ok(out),
            }
        }
    }
    d.deserialize_seq(List(what, PhantomData))
}

fn devices<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<FileDevice>, D::Error> {
    at_most(d, "devices")
}

fn runs<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<FileRun>, D::Error> {
    at_most(d, "runs")
}

fn cut_outs<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<FileCutOut>, D::Error> {
    at_most(d, "cut-outs")
}

fn fitted_plates<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<FilePlate>, D::Error> {
    at_most(d, "fitted plates")
}

fn left_out<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<FileLeftOut>, D::Error> {
    at_most(d, "components left out")
}

/// The views' names and their texts, not read yet: each is measured first.
fn views<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<(String, &'de RawValue)>, D::Error> {
    struct Views;
    impl<'de> Visitor<'de> for Views {
        type Value = Vec<(String, &'de RawValue)>;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("the views, each under its name")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Self::Value, A::Error> {
            let mut out = Vec::new();
            while let Some(entry) = a.next_entry()? {
                if out.len() == MAX_VIEWS {
                    return Err(A::Error::custom(format_args!("it has more than {MAX_VIEWS} views")));
                }
                out.push(entry);
            }
            Ok(out)
        }
    }
    d.deserialize_map(Views)
}

fn bad(why: impl Display) -> CmdError {
    CmdError::refused(format!("The drawing from 3D cannot be used: {why}."))
}

/// What is wrong with a text that is not JSON, or not of the shape asked for. A long value it quotes is cut in the middle: the
/// reason and the place in the text stand at the end.
pub(super) fn shape_problem(e: &serde_json::Error) -> String {
    const START: usize = 100;
    const END: usize = 200;
    if e.is_eof() {
        return "it ends too soon, so the 3D program may still be writing it".to_string();
    }
    let text = strip_hidden(&e.to_string());
    let long = text.chars().count();
    if long <= START + END { text } else { clip(&text, START) + &text.chars().skip(long - END).collect::<String>() }
}

fn hash(text: &str) -> Option<AssetHash> {
    AssetHash::parse(text).filter(|h| h.hex() == text)
}

fn fingerprint_text(text: String, what: &str) -> Result<Fingerprint, CmdError> {
    let f = Fingerprint(text);
    if f.is_well_formed() { Ok(f) } else { Err(bad(format!("its {what} is not 64 lower-case hex digits"))) }
}

fn given<T>(id: Option<T>, text: &str, what: &str) -> Result<T, CmdError> {
    id.ok_or_else(|| bad(format!("`{}` is not {what}", clip(text, 60))))
}

fn position(v: f64, who: &str) -> Result<Mm, CmdError> {
    if v.is_finite() && v.abs() <= MAX_MM { Ok(Mm(v)) } else { Err(bad(format!("{who} has a place that is not within 100 m"))) }
}

fn point([x, y]: [f64; 2], who: &str) -> Result<FacePt, CmdError> {
    Ok(FacePt { x: position(x, who)?, y: position(y, who)? })
}

fn length(v: f64, who: &str) -> Result<Mm, CmdError> {
    if v > 0.0 && v <= MAX_MM { Ok(Mm(v)) } else { Err(bad(format!("{who} has a size that is not more than 0 and at most 100 m"))) }
}

fn size2([w, h]: [f64; 2], who: &str) -> Result<Size2, CmdError> {
    Ok(Size2 { width: length(w, who)?, height: length(h, who)? })
}

fn size3([w, h, d]: [f64; 3], who: &str) -> Result<Size3, CmdError> {
    Ok(Size3 { width: length(w, who)?, height: length(h, who)?, depth: length(d, who)? })
}

fn turn(v: u16, who: &str) -> Result<QuarterTurn, CmdError> {
    match v {
        0 => Ok(QuarterTurn::R0),
        90 => Ok(QuarterTurn::R90),
        180 => Ok(QuarterTurn::R180),
        270 => Ok(QuarterTurn::R270),
        _ => Err(bad(format!("{who} is turned by {v} degrees, which is not 0, 90, 180 or 270"))),
    }
}

fn location(l: &FileLocation) -> Result<DrawnLocation, CmdError> {
    let id = l.id.strip_prefix("loc-").and_then(LocationId::parse);
    Ok(DrawnLocation { id: given(id, &l.id, "a location's id")?, designation: l.designation.clone() })
}

/// The view `name`, once its box is known to be `size`.
fn view_of(views: &BTreeMap<AssetHash, PartView>, name: &str, size: Size2, who: &str) -> Result<AssetHash, CmdError> {
    let found = hash(name).and_then(|h| views.get(&h).map(|v| (h, v.size())));
    let (name, [w, h]) = found.ok_or_else(|| bad(format!("the view of {who} is not in the file")))?;
    let agrees = |side: i32, mm: Mm| (f64::from(side) / 100.0 - mm.0).abs() <= SIZE_SLACK;
    if agrees(w, size.width) && agrees(h, size.height) { Ok(name) } else { Err(bad(format!("the view of {who} is not of its size"))) }
}

/// The file's text, with its views read and named right.
fn parse(bytes: &[u8]) -> Result<(FileText<'_>, BTreeMap<AssetHash, PartView>), CmdError> {
    if bytes.len() > MAX_BYTES {
        return Err(bad(format!("it is larger than {} MiB", MAX_BYTES / (1024 * 1024))));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| bad("it is not UTF-8 text"))?;
    // The format and version first, so another version's file is not refused for its keys.
    let head: Head = serde_json::from_str(text).map_err(|e| bad(shape_problem(&e)))?;
    if head.format != FORMAT {
        return Err(bad(format!("its format is not `{FORMAT}`")));
    }
    if head.version != VERSION {
        return Err(bad(version_words(&serde_json::json!({ "version": head.version }), VERSION, "draw the panel again in 3D")));
    }
    let file: FileText<'_> = serde_json::from_str(text).map_err(|e| bad(shape_problem(&e)))?;
    let mut owners: BTreeMap<&str, String> = BTreeMap::new();
    owners.insert(&file.enclosure.plate.view, "the plate".to_string());
    if let Some(d) = &file.enclosure.door {
        owners.entry(&d.view).or_insert_with(|| "the door".to_string());
    }
    for d in &file.devices {
        for v in d.view.iter().chain(&d.from_left) {
            owners.entry(v).or_insert_with(|| d.name());
        }
    }
    let mut views = BTreeMap::new();
    for (name, raw) in &file.views {
        let Some(who) = owners.get(name.as_str()) else {
            return Err(bad(format!("nothing in it has the view `{}`", clip(name, 12))));
        };
        let view = PartView::read(raw.get()).map_err(|e| bad(format!("the view of {who} {e}")))?;
        let named = hash(name).filter(|h| *h == view.name());
        let named = named.ok_or_else(|| bad(format!("the view of {who} is not the one its name was made from")))?;
        if views.insert(named, view).is_some() {
            return Err(bad(format!("the view of {who} is given twice")));
        }
    }
    Ok((file, views))
}

fn content_fingerprint(f: &FileText<'_>, views: &BTreeMap<AssetHash, PartView>) -> Result<Fingerprint, CmdError> {
    let content = Content {
        built_from: &f.built_from,
        cut_outs: &f.cut_outs,
        devices: &f.devices,
        drawing_taken: f.drawing_taken.as_deref(),
        enclosure: &f.enclosure,
        fitted_plates: &f.fitted_plates,
        format: &f.format,
        left_out: &f.left_out,
        project: &f.project,
        runs: &f.runs,
        version: f.version,
        views,
    };
    let mut text = serde_json::to_string(&content).map_err(|e| bad(shape_problem(&e)))?;
    text.push('\n');
    Ok(Fingerprint(AssetHash(ecad_file::schema::asset_hash(text.as_bytes())).hex()))
}

/// The `fingerprint` that belongs in the file `bytes`, whatever stands there: what a program that writes one checks itself with.
///
/// # Errors
/// The text is not JSON of the file's shape, or a view in it is refused or misnamed.
pub fn fingerprint(bytes: &[u8]) -> Result<Fingerprint, CmdError> {
    let (file, views) = parse(bytes)?;
    content_fingerprint(&file, &views)
}

/// Reads a panel drawing file.
///
/// # Errors
/// Anything the reference refuses a file for, in one sentence: `The drawing from 3D cannot be used: -K01 is given twice.`
///
/// # Example
/// ```
/// use ecad_electrical::panel::drawing_file::read;
/// let old = br#"{ "format": "ecad.panel-drawing", "version": 4 }"#;
/// assert!(read(old).unwrap_err().to_string().contains("draw the panel again in 3D"));
/// ```
pub fn read(bytes: &[u8]) -> Result<DrawingFile, CmdError> {
    let (file, views) = parse(bytes)?;
    let right = content_fingerprint(&file, &views)?;
    let project = given(project_id(&file.project), &file.project, "a project's id")?;
    let enclosure = enclosure(&file.enclosure, &views)?;
    let here = |entry: &str, who: &str| {
        if enclosure_id(entry) == Some(enclosure.id) { Ok(()) } else { Err(bad(format!("{who} is in another enclosure than the file"))) }
    };
    let mut runs = BTreeMap::new();
    for r in &file.runs {
        let id = given(item_id(&r.id), &r.id, "a run's id")?;
        let who = run_name(r.kind, &r.id);
        here(&r.enclosure, &who)?;
        if runs.insert(id, run(r, &who)?).is_some() {
            return Err(bad(format!("{who} is given twice")));
        }
    }
    let mut cut_outs = BTreeMap::new();
    for c in &file.cut_outs {
        let id = given(item_id(&c.id), &c.id, "a cut-out's id")?;
        let who = format!("cut-out {}", clip(&c.id, 60));
        here(&c.enclosure, &who)?;
        if cut_outs.insert(id, cut_out(c, &who)?).is_some() || runs.contains_key(&id) {
            return Err(bad(format!("{who} is given twice")));
        }
    }
    let mut fitted_plates = BTreeMap::new();
    for p in &file.fitted_plates {
        let id = given(item_id(&p.id), &p.id, "a fitted plate's id")?;
        let who = format!("fitted plate {}", clip(&p.id, 60));
        here(&p.enclosure, &who)?;
        if fitted_plates.insert(id, fitted_plate(p, &who)?).is_some() || runs.contains_key(&id) || cut_outs.contains_key(&id) {
            return Err(bad(format!("{who} is given twice")));
        }
    }
    let mut devices = BTreeMap::new();
    for d in &file.devices {
        let id = given(device_id(&d.id), &d.id, "a device's id")?;
        let who = d.name();
        here(&d.enclosure, &who)?;
        if devices.insert(id, device(d, &who, &runs, &views)?).is_some() {
            return Err(bad(format!("{who} is given twice")));
        }
    }
    let left_out = file.left_out.iter().map(|l| left_out_of(l, &devices)).collect::<Result<_, _>>()?;
    let built_from = fingerprint_text(file.built_from, "built_from")?;
    let drawing_taken = file.drawing_taken.map(|t| fingerprint_text(t, "drawing_taken")).transpose()?;
    // Last, so what is wrong with one entry is said before it.
    if file.fingerprint != right.0 {
        return Err(bad("its fingerprint is not that of what it holds, so it was changed or cut short after it was written"));
    }
    Ok(DrawingFile {
        fingerprint: right,
        made_by: file.made_by,
        project,
        built_from,
        drawing_taken,
        enclosure,
        runs,
        cut_outs,
        fitted_plates,
        devices,
        left_out,
        views,
    })
}

fn enclosure(e: &FileEnclosure, views: &BTreeMap<AssetHash, PartView>) -> Result<DrawnEnclosure, CmdError> {
    let face = |f: &FileFace, who: &str| {
        let size = size2(f.size, who)?;
        Ok::<_, CmdError>(DrawnFace { size, view: view_of(views, &f.view, size, who)? })
    };
    Ok(DrawnEnclosure {
        id: given(enclosure_id(&e.id), &e.id, "an enclosure's id")?,
        location: location(&e.location)?,
        size: size3(e.size, "the enclosure")?,
        size_from: e.size_from,
        room: e.room.map(|r| length(r, "the room from the plate to the door")).transpose()?,
        plate: face(&e.plate, "the plate")?,
        door: e.door.as_ref().map(|d| face(d, "the door")).transpose()?,
    })
}

fn run_name(kind: FileRunKind, id: &str) -> String {
    let kind = match kind {
        FileRunKind::Rail => "rail",
        FileRunKind::Trunking => "trunking",
    };
    format!("{kind} {}", clip(id, 60))
}

fn run(r: &FileRun, who: &str) -> Result<DrawnRun, CmdError> {
    let kind = match (r.kind, r.profile, &r.trunking_type) {
        (FileRunKind::Rail, Some(profile), None) => DrawnRunKind::Rail(profile),
        (FileRunKind::Trunking, None, Some(t)) => DrawnRunKind::Trunking(t.clone()),
        (FileRunKind::Rail, ..) => return Err(bad(format!("{who} must have a `profile`, which may be null, and no `type`"))),
        (FileRunKind::Trunking, ..) => return Err(bad(format!("{who} must have a `type`, which may be null, and no `profile`"))),
    };
    Ok(DrawnRun {
        kind,
        place: RunPlace { face: r.face, from: point(r.from, who)?, axis: r.axis },
        length: length(r.length, who)?,
        width: length(r.width, who)?,
        depth: length(r.depth, who)?,
        length_from: r.length_from,
        part: r.part.clone(),
        agreed: match &r.agreed {
            Some(a) => Some(RunPlace { face: a.face, from: point(a.from, who)?, axis: a.axis }),
            None => None,
        },
    })
}

fn cut_out(c: &FileCutOut, who: &str) -> Result<DrawnCutOut, CmdError> {
    Ok(DrawnCutOut {
        place: CentrePlace { face: c.face, at: point(c.at, who)? },
        shape: match c.shape {
            ExchangeShape::Round(d) => CutOutShape::Round { diameter: length(d, who)? },
            ExchangeShape::Rect([w, h]) => CutOutShape::Rect { width: length(w, who)?, height: length(h, who)? },
        },
        agreed: match &c.agreed {
            Some(a) => Some(CentrePlace { face: a.face, at: point(a.at, who)? }),
            None => None,
        },
    })
}

fn fitted_plate(p: &FilePlate, who: &str) -> Result<DrawnPlate, CmdError> {
    Ok(DrawnPlate {
        place: CentrePlace { face: p.face, at: point(p.at, who)? },
        usage: p.usage,
        size: size2(p.size, who)?,
        part: p.part.clone(),
        agreed: match &p.agreed {
            Some(a) => Some(CentrePlace { face: a.face, at: point(a.at, who)? }),
            None => None,
        },
    })
}

fn device(d: &FileDevice, who: &str, runs: &BTreeMap<PanelItemId, DrawnRun>, views: &BTreeMap<AssetHash, PartView>) -> Result<DrawnDevice, CmdError> {
    let stands = |p: &FilePlacement, shape| {
        Ok::<_, CmdError>(Stands {
            place: DevicePlace { face: p.face, at: point(p.at, who)?, turn: turn(p.turn, who)? },
            rail: p.rail.as_ref().map(|r| rail(r, p.face, who, runs)).transpose()?,
            shape,
        })
    };
    // Seen from the left it is as deep as it is, and as high as it stands.
    let from_left = |p: &FilePlacement, size: Size3| {
        let Some(name) = &d.from_left else { return Ok(None) };
        if p.face != Face::Plate && !p.face.is_door() {
            return Err(bad(format!("{who} is on neither the plate nor the door, so it must have no from_left")));
        }
        let height = if turn(p.turn, who)?.is_sideways() { size.width } else { size.height };
        view_of(views, name, Size2 { width: size.depth, height }, &format!("{who} from the left")).map(Some)
    };
    let stands = match (&d.placement, d.front, d.size, d.size_from, d.drawn, &d.view) {
        (_, None, None, None, None, None) if d.from_left.is_some() => {
            return Err(bad(format!("{who} has no size, so it must have no from_left")));
        }
        (None, None, None, None, None, None) => None,
        (Some(p), None, None, None, None, None) => Some(stands(p, None)?),
        (Some(p), Some(front), Some(size), Some(size_from), Some(drawn), Some(view)) => {
            let size = size3(size, who)?;
            let front = position(front, who)?;
            let view = view_of(views, view, size.front(), who)?;
            Some(stands(p, Some(DrawnShape { front, size, size_from, drawn, view, from_left: from_left(p, size)? }))?)
        }
        (Some(_), ..) => return Err(bad(format!("{who} must have all of front, size, size_from, drawn and view, or none of them"))),
        (None, ..) => return Err(bad(format!("{who} has no placement, so it must have no front, size, size_from, drawn or view"))),
    };
    Ok(DrawnDevice {
        location: location(&d.location)?,
        tag: d.tag.clone(),
        part: d.part.clone(),
        exported_size: d.exported_size.map(|s| size3(s, who)).transpose()?,
        stands,
        agreed: match &d.agreed {
            Some(a) => Some(DevicePlace { face: a.face, at: point(a.at, who)?, turn: turn(a.turn, who)? }),
            None => None,
        },
    })
}

fn rail(id: &str, face: Face, who: &str, runs: &BTreeMap<PanelItemId, DrawnRun>) -> Result<PanelItemId, CmdError> {
    let on = item_id(id).filter(|i| runs.get(i).is_some_and(|r| matches!(r.kind, DrawnRunKind::Rail(_)) && r.place.face == face));
    on.ok_or_else(|| bad(format!("{who} is on `{}`, which is not a rail of the file on the same face", clip(id, 60))))
}

fn left_out_of(l: &FileLeftOut, devices: &BTreeMap<DeviceId, DrawnDevice>) -> Result<LeftOut, CmdError> {
    let who = clip(&l.name, 60);
    let device = l.device.as_ref().map(|d| given(device_id(d), d, "a device's id")).transpose()?;
    if device.and_then(|d| devices.get(&d)).is_some_and(|d| d.stands.is_some()) {
        return Err(bad(format!("{who} is left out and its device is placed")));
    }
    let why = match (l.why, device) {
        (FileWhy::NoDevice, None) => LeftOutWhy::NoDevice,
        (FileWhy::OffFace, d) => LeftOutWhy::OffFace(d),
        (FileWhy::UsedTwice, Some(d)) => LeftOutWhy::UsedTwice(d),
        (FileWhy::BehindDoor, Some(d)) => LeftOutWhy::BehindDoor(d),
        (FileWhy::NoDevice, Some(_)) => return Err(bad(format!("{who} is left out for having no device, and names one"))),
        (FileWhy::UsedTwice | FileWhy::BehindDoor, None) => return Err(bad(format!("{who} is left out for its device, and names none"))),
    };
    Ok(LeftOut { name: l.name.clone(), why })
}

impl DrawingFile {
    /// Whether the file is for enclosure `enclosure` of `doc`, whose project's id is `project`.
    ///
    /// # Errors
    /// It was made for another project or enclosure, or the id of a run, cut-out or fitted plate is already something else in ECAD.
    pub fn check_for(&self, doc: &Document, project: ProjectId, enclosure: EnclosureId) -> Result<(), CmdError> {
        if self.project != project {
            return Err(bad("it was made for another project"));
        }
        if self.enclosure.id != enclosure {
            return Err(bad(format!("it was made for another enclosure, {}", clip(&self.enclosure.location.designation, 60))));
        }
        let taken = |id: &PanelItemId, same: fn(&PanelItemKind) -> bool| {
            doc.panel_items().get(id).is_some_and(|i| i.enclosure != enclosure || !same(&i.kind))
        };
        let run = self.runs.iter().find(|(id, r)| match r.kind {
            DrawnRunKind::Rail(_) => taken(id, |k| matches!(k, PanelItemKind::Rail { .. })),
            DrawnRunKind::Trunking(_) => taken(id, |k| matches!(k, PanelItemKind::Trunking { .. })),
        });
        let hole = || self.cut_outs.keys().find(|id| taken(id, |k| matches!(k, PanelItemKind::CutOut { .. })));
        let plate = || self.fitted_plates.keys().find(|id| taken(id, |k| matches!(k, PanelItemKind::FittedPlate { .. })));
        let ids: Option<&PanelItemId> = run.map(|(id, _)| id).or_else(hole).or_else(plate);
        match ids {
            Some(id) => Err(bad(format!("{} is already something else in ECAD", item_text(*id)))),
            None => Ok(()),
        }
    }
}
