//! `rail`, `trunking`, `cutout`, `dimension` and `panelbusbar` draw a panel item on a face of an enclosure, or change
//! one (`item`); `deletepanelitem` deletes one.
//!
//! # Semantics
//! - A new item names its enclosure by `location` (`+CP1`) and its face (`plate` unless given); a change
//!   names the `item` and sets only the fields it gives.
//! - A rail given a new start carries the footprints on it by as much (its busbars and dimensions follow them), in the
//!   same transaction; turning one with devices on it is `panelrotate`'s.
//! - Deleting a rail leaves the footprints on it where they are, no longer on a rail (on the fitted plate the rail stood on,
//!   if it did), and deletes its busbars, in the same transaction. Deleting a fitted plate leaves what stood on it.
//! - A command that sets a note (or adds an item with one) answers with every note of the enclosure that does not fit
//!   its page (`not_shown`), so no note goes missing without a word.

use ecad_model::geometry::units::{Mm, number_text};
use ecad_model::look::Look;
use ecad_model::objects::panel::{Anchor, Axis, CutOutShape, Face, FacePt, ItemNote, RailProfile, TrunkingType, read_mm};
use ecad_model::{DeviceId, Document, EnclosureId, Form, IdAllocator, Noun, Op, PanelItem, PanelItemId, PanelItemKind};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::enclosure::{PartTyped, location_of_code, set_part};
use super::plates::{OnPlate, OnThePlate, change_words, let_go, middle, plate_after, plate_name, plate_there};
use crate::commands::input::{TextOrNumber, nullable};
use crate::commands::request::{Reply, Request};
use crate::commands::run::{Cx, Generic, Outcome};
use crate::error::CmdError;
use crate::panel::checks::{code, run_numbers};
use crate::panel::{enclosure_at, profile_text};
use ecad_model::objects::parts::PartLine;

/// The refusal of a trunking size that does not read.
pub const TRUNKING_SIZE_WORDS: &str = "A trunking size is width x depth in mm, e.g. 60x80.";
/// The refusal of a trunking type that does not read.
pub const TRUNKING_TYPE_WORDS: &str = "A trunking type is slotted, closed, tray, or custom: and a name of at most 64 characters on one line.";
/// The refusal of a cut-out size that does not read.
pub const CUT_OUT_SIZE_WORDS: &str = "A cut-out is a diameter (22.5) or width x height (92x92) in mm.";
/// The refusal of a new item with neither `item` nor `location`.
pub const ITEM_OR_LOCATION: &str = "Give `location` for a new item, or `item` to change one.";

/// What the panel item commands answer.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct PanelItemReply {
    /// The item.
    pub item: PanelItemId,
    /// Whether anything changed.
    pub changed: bool,
    /// What was done, in words.
    pub message: String,
    /// The enclosure's notes that a page has no room for, one line each (`crate::panel::notes`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_shown: Vec<String>,
}

impl Reply for PanelItemReply {}

/// The item to change, or where a new one goes.
pub(super) struct Target {
    pub(super) id: PanelItemId,
    pub(super) before: Option<PanelItem>,
    enclosure: EnclosureId,
    pub(super) face: Face,
    /// The fitted plate the call puts it on.
    plate: OnPlate,
}

pub(super) fn target(
    doc: &Document, ids: &mut IdAllocator, item: Option<PanelItemId>, location: Option<&str>, face: Option<Face>,
) -> Result<Target, CmdError> {
    match (item, location) {
        (Some(_), Some(_)) => Err(CmdError::refused("Give `item` or `location`, not both.")),
        (Some(id), None) => {
            let before = doc.panel_items().get(&id).cloned().ok_or(CmdError::NotFound(Noun::Object))?;
            // Another face is a move: `panelmove` carries a rail's devices with it.
            if let Some(f) = face.filter(|f| *f != before.face) {
                let name = item_name(doc, id, &before);
                return Err(CmdError::refused(format!("Use `panelmove` to move the {name} to the {}.", f.name())));
            }
            Ok(Target { id, enclosure: before.enclosure, face: before.face, before: Some(before), plate: None })
        }
        (None, Some(code)) => {
            let location = location_of_code(doc, code)?;
            let enclosure = enclosure_at(doc, location)
                .ok_or_else(|| CmdError::refused(format!("{} has no enclosure; make one with `enclosure`.", code.trim())))?;
            let face = face.unwrap_or_default();
            super::has_face(doc, enclosure, face)?;
            Ok(Target { id: ids.fresh(), before: None, enclosure, face, plate: None })
        }
        (None, None) => Err(CmdError::refused(ITEM_OR_LOCATION)),
    }
}

/// The name of item `id` in words (`rail 2`, `trunking 1`, `gland plate 1`, `cut-out`, `dimension`, `busbar -Q1 to -Q3`).
pub fn item_name(doc: &Document, id: PanelItemId, it: &PanelItem) -> String {
    run_numbers(doc, it.enclosure).into_iter().find(|(r, _)| *r == id).map_or_else(
        || match &it.kind {
            PanelItemKind::CutOut { .. } => "cut-out".to_string(),
            PanelItemKind::Dimension { .. } => "dimension".to_string(),
            PanelItemKind::Rail { .. } => "rail".to_string(),
            PanelItemKind::Trunking { .. } => "trunking".to_string(),
            PanelItemKind::FittedPlate { usage, .. } => usage.name().to_string(),
            PanelItemKind::Busbar { from, to, .. } => busbar_words(doc, *from, *to),
        },
        |(_, n)| n.to_lowercase(),
    )
}

/// `busbar -Q1 to -Q3`: a busbar by its end devices' tags.
fn busbar_words(doc: &Document, from: DeviceId, to: DeviceId) -> String {
    let tag = |d: DeviceId| crate::devices::tags::tag_words(doc, d);
    format!("busbar {} to {}", tag(from), tag(to))
}

/// What a new item is, in words (`rail TS35 × 7.5, 500 mm`).
fn new_words(doc: &Document, kind: &PanelItemKind) -> String {
    let mm = |v: f64| number_text(v, "mm");
    match kind {
        PanelItemKind::Rail { length, profile, .. } => format!("rail {}, {}", profile_text(*profile), mm(length.0)),
        PanelItemKind::Trunking { length, width, depth, .. } => {
            format!("trunking {} \u{d7} {}, {}", number_text(width.0, ""), number_text(depth.0, ""), mm(length.0))
        }
        PanelItemKind::CutOut { shape: CutOutShape::Round { diameter }, .. } => format!("cut-out {} round", mm(diameter.0)),
        PanelItemKind::CutOut { shape: CutOutShape::Rect { width, height }, .. } => {
            format!("cut-out {} \u{d7} {}", number_text(width.0, ""), mm(height.0))
        }
        PanelItemKind::Dimension { .. } => "dimension".to_string(),
        PanelItemKind::Busbar { from, to, .. } => busbar_words(doc, *from, *to),
        PanelItemKind::FittedPlate { usage, size, .. } => format!("{} {} \u{d7} {}", usage.name(), number_text(size.width.0, ""), mm(size.height.0)),
    }
}

/// Item `t` as `kind`, its note kept.
fn finish(doc: &Document, look: &'static dyn Look, t: Target, kind: PanelItemKind) -> Result<Outcome<PanelItemReply>, CmdError> {
    let note = t.before.as_ref().and_then(|b| b.note.clone());
    finish_noted(doc, look, t, kind, note)
}

/// The reply `message` about item `id` of enclosure `e`, read once committed: with every note of `e` that a page has no
/// room for, in its words and in `not_shown`.
fn noted_reply(doc: &Document, look: &dyn Look, id: PanelItemId, e: EnclosureId, message: String) -> PanelItemReply {
    let not_shown = crate::panel::notes::not_shown_words(doc, e, look);
    let message = std::iter::once(message).chain(not_shown.iter().cloned()).collect::<Vec<_>>().join(" ");
    PanelItemReply { item: id, changed: true, message, not_shown }
}

/// Item `t` as `kind` with `note`. One transaction; the answer names every note of the enclosure with no room on a page.
fn finish_noted(
    doc: &Document, look: &'static dyn Look, t: Target, kind: PanelItemKind, note: Option<ItemNote>,
) -> Result<Outcome<PanelItemReply>, CmdError> {
    finish_carrying(doc, look, t, kind, note, Vec::new(), None)
}

/// [`finish_noted`] with `carried`: the ops that move what a changed rail or fitted plate carries, in the same transaction, and
/// what that is in words.
pub(super) fn finish_carrying(
    doc: &Document, look: &'static dyn Look, t: Target, kind: PanelItemKind, note: Option<ItemNote>, carried: Vec<Op>, with: Option<String>,
) -> Result<Outcome<PanelItemReply>, CmdError> {
    // What 3D last said stays: the item changed here, not there.
    let in_3d = t.before.as_ref().and_then(|b| b.in_3d.clone());
    let plate = match (t.plate, &t.before) {
        (Some(None), _) | (None, None) => None,
        (Some(Some(id)), _) => Some(plate_there(doc, t.enclosure, t.face, id)?),
        (None, Some(b)) => plate_after(doc, b.plate, (b.face, middle(&b.kind)), (t.face, middle(&kind))),
    };
    let item = PanelItem { enclosure: t.enclosure, face: t.face, kind, note, plate, in_3d };
    if let Some(why) = item.problem() {
        return Err(CmdError::refused(format!("It cannot be so: {why}.")));
    }
    let cp = doc.enclosures().get(&t.enclosure).map_or_else(String::new, |e| code(doc, e));
    let (id, e) = (t.id, t.enclosure);
    match t.before {
        Some(before) => {
            let name = item_name(doc, t.id, &before);
            if before == item {
                let message = format!("The {name} on {cp} is already so.");
                return Ok(Outcome::answer(PanelItemReply { changed: false, ..noted_reply(doc, look, id, e, message) }));
            }
            let label = format!("Change {name} on {cp}");
            let with = with.map_or_else(String::new, |w| format!(" with {w}"));
            let message = format!("Changed the {name} on {cp}{with}{}.", change_words(doc, before.plate, item.plate));
            let mut ops = carried;
            ops.push(Op::ModifyPanelItem { id, before, after: item });
            Ok(Outcome::edit_then(label, ops, move |doc| noted_reply(doc, look, id, e, message)).echo_message())
        }
        None => {
            let label = format!("Add {} on {cp} {}", new_words(doc, &item.kind), item.face.name());
            let on = item.plate.map_or_else(String::new, |p| format!(", on {}", plate_name(doc, p)));
            let message = format!("Added {} on {cp}'s {}{on}.", new_words(doc, &item.kind), item.face.name());
            Ok(Outcome::edit_then(label, vec![Op::CreatePanelItem { id, item }], move |doc| noted_reply(doc, look, id, e, message)).echo_message())
        }
    }
}

pub(super) fn point(p: [f64; 2]) -> FacePt {
    FacePt::new(p[0], p[1])
}

pub(super) fn part(mut part: PartLine, typed: &PartTyped<'_>) -> Result<PartLine, CmdError> {
    set_part(&mut part, typed)?;
    Ok(part)
}

pub(super) fn wrong_kind(what: &str) -> CmdError {
    CmdError::refused(format!("That item is not a {what}."))
}

pub(super) fn needs(what: &str, fields: &str) -> CmdError {
    CmdError::refused(format!("A new {what} needs {fields}."))
}

/// Draws a DIN rail run on a face of an enclosure, or changes one (`{location, face?, from, length, axis?,
/// profile?}` or `{item, …}`). One transaction.
///
/// `from` is the run's left or bottom end on its centre line, face millimetres from the face's bottom-left
/// corner; `axis` is `horizontal` unless given, `profile` `ts35x7.5`. An empty part field clears it.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct RailParams {
    /// The rail to change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<PanelItemId>,
    /// The enclosure's location, by its tag (`+CP1`), for a new rail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// The face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<Face>,
    /// The start, `[x, y]` in mm on the face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<[f64; 2]>,
    /// The length in mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<f64>,
    /// The direction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis: Option<Axis>,
    /// The profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<RailProfile>,
    /// The fitted plate it is on, one on the same face (null: none). With none given one that is moved stays on its own while its middle is over it.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub plate: Option<Option<PanelItemId>>,
    /// The part number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer_part_no: Option<String>,
    /// The manufacturer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<String>,
    /// Who it is bought from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supplier: Option<String>,
    /// The supplier part number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supplier_part_no: Option<String>,
    /// Its part in words, as the BOM lists it; with none the BOM says its profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The web address of the manufacturer's page or document about it, http:// or https:// (empty clears it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub datasheet: Option<String>,
    /// The web address of the company's own place for it, http:// or https:// (empty clears it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// Where the BOM lists it: `listed`, `consumables` or `left_out` (null: consumables, as a rail, trunking or busbar is).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub on_bom: Option<Option<ecad_model::objects::parts::OnBom>>,
    /// The length one piece is sold in, in metres: the BOM then buys whole pieces (null or empty clears it).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub stock_length: Option<Option<TextOrNumber>>,
}

/// `rail`: a DIN rail run.
pub enum RailCmd {}
impl Request for RailCmd {
    const ID: &'static str = "rail";
    type Params = RailParams;
    type Reply = PanelItemReply;
}

impl Generic for RailCmd {
    const TITLE: &'static str = "Rail";

    fn run(p: RailParams, cx: &mut Cx<'_>) -> Result<Outcome<PanelItemReply>, CmdError> {
        let t = Target { plate: p.plate, ..target(cx.doc, cx.ids, p.item, p.location.as_deref(), p.face)? };
        let (from0, length0, axis0, profile0, part0) = match t.before.as_ref().map(|b| &b.kind) {
            Some(PanelItemKind::Rail { from, length, axis, profile, part }) => (Some(*from), Some(*length), *axis, *profile, part.clone()),
            Some(_) => return Err(wrong_kind("rail")),
            None => (None, None, Axis::default(), RailProfile::default(), PartLine::default()),
        };
        let from = p.from.map(point).or(from0).ok_or_else(|| needs("rail", "`from` and `length`"))?;
        let length = p.length.map(Mm).or(length0).ok_or_else(|| needs("rail", "`from` and `length`"))?;
        let typed = PartTyped {
            manufacturer_part_no: p.manufacturer_part_no.as_deref(),
            manufacturer: p.manufacturer.as_deref(),
            supplier: p.supplier.as_deref(),
            supplier_part_no: p.supplier_part_no.as_deref(),
            description: p.description.as_deref(),
            datasheet: p.datasheet.as_deref(),
            link: p.link.as_deref(),
            on_bom: p.on_bom,
            stock_length: p.stock_length.as_ref().map(Option::as_ref),
        };
        let part = part(part0, &typed)?;
        let axis = p.axis.unwrap_or(axis0);
        // A rail carries what is mounted on it: a new start moves its footprints by as much, in the same transaction
        // (its busbars and the dimensions to its devices follow them).
        let mut carried = Vec::new();
        if let Some(old) = from0.filter(|o| *o != from) {
            let on = super::footprints::on_rail(cx.doc, t.id);
            if axis != axis0 && !on.is_empty() {
                return Err(CmdError::refused("Turn a rail with devices on it with `panelrotate`, which turns them with it."));
            }
            let by = (from.x.0 - old.x.0, from.y.0 - old.y.0);
            for f in on {
                let place = ecad_model::PanelPlacement { at: FacePt::new(f.place.at.x.0 + by.0, f.place.at.y.0 + by.1), ..f.place.clone() };
                carried.extend(super::footprints::place_op(cx.doc, &f, place));
            }
        }
        let kind = PanelItemKind::Rail { from, length, axis, profile: p.profile.unwrap_or(profile0), part };
        let note = t.before.as_ref().and_then(|b| b.note.clone());
        let n = carried.len();
        let with = (n > 0).then(|| format!("{n} device{}", if n == 1 { "" } else { "s" }));
        finish_carrying(cx.doc, cx.look, t, kind, note, carried, with)
    }
}

/// Draws a trunking run on a face of an enclosure, or changes one (`{location, face?, from, length, axis?,
/// size?, type?}` or `{item, …}`). One transaction.
///
/// `size` is width x depth in mm (`60x80`); a new run takes the first of the standard's sizes. `type` is `slotted` (a new run's),
/// `closed`, `tray`, or `custom:` and a name of your own (`custom:Halogen-free`). An empty part field clears it.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct TrunkingParams {
    /// The run to change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<PanelItemId>,
    /// The enclosure's location, by its tag (`+CP1`), for a new run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// The face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<Face>,
    /// The start, `[x, y]` in mm on the face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<[f64; 2]>,
    /// The length in mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<f64>,
    /// The direction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis: Option<Axis>,
    /// Width x depth in mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    /// The type: `slotted`, `closed`, `tray`, or `custom:` and a name.
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub trunking_type: Option<String>,
    /// The fitted plate it is on, one on the same face (null: none). With none given one that is moved stays on its own while its middle is over it.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub plate: Option<Option<PanelItemId>>,
    /// The part number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer_part_no: Option<String>,
    /// The manufacturer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<String>,
    /// Who it is bought from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supplier: Option<String>,
    /// The supplier part number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supplier_part_no: Option<String>,
    /// Its part in words, as the BOM lists it; with none the BOM says its size and type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The web address of the manufacturer's page or document about it, http:// or https:// (empty clears it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub datasheet: Option<String>,
    /// The web address of the company's own place for it, http:// or https:// (empty clears it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// Where the BOM lists it: `listed`, `consumables` or `left_out` (null: consumables, as a rail, trunking or busbar is).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub on_bom: Option<Option<ecad_model::objects::parts::OnBom>>,
    /// The length one piece is sold in, in metres: the BOM then buys whole pieces (null or empty clears it).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub stock_length: Option<Option<TextOrNumber>>,
}

/// `trunking`: a wiring duct run.
pub enum TrunkingCmd {}
impl Request for TrunkingCmd {
    const ID: &'static str = "trunking";
    type Params = TrunkingParams;
    type Reply = PanelItemReply;
}

impl Generic for TrunkingCmd {
    const TITLE: &'static str = "Trunking";

    fn run(p: TrunkingParams, cx: &mut Cx<'_>) -> Result<Outcome<PanelItemReply>, CmdError> {
        let doc = cx.doc;
        let t = Target { plate: p.plate, ..target(doc, cx.ids, p.item, p.location.as_deref(), p.face)? };
        let first = crate::defaults::panel::sizes(doc).first().copied().unwrap_or((60.0, 80.0));
        let (from0, length0, axis0, size0, type0, part0) = match t.before.as_ref().map(|b| &b.kind) {
            Some(PanelItemKind::Trunking { from, length, axis, width, depth, trunking_type, part }) => {
                (Some(*from), Some(*length), *axis, (width.0, depth.0), trunking_type.clone(), part.clone())
            }
            Some(_) => return Err(wrong_kind("trunking run")),
            None => (None, None, Axis::default(), first, TrunkingType::default(), PartLine::default()),
        };
        let from = p.from.map(point).or(from0).ok_or_else(|| needs("trunking run", "`from` and `length`"))?;
        let length = p.length.map(Mm).or(length0).ok_or_else(|| needs("trunking run", "`from` and `length`"))?;
        let (width, depth) = match &p.size {
            Some(s) => read_mm(s, 2).map(|v| (v[0], v[1])).ok_or_else(|| CmdError::refused(TRUNKING_SIZE_WORDS))?,
            None => size0,
        };
        let trunking_type = match &p.trunking_type {
            Some(t) => TrunkingType::parse(t).ok_or_else(|| CmdError::refused(TRUNKING_TYPE_WORDS))?,
            None => type0,
        };
        let typed = PartTyped {
            manufacturer_part_no: p.manufacturer_part_no.as_deref(),
            manufacturer: p.manufacturer.as_deref(),
            supplier: p.supplier.as_deref(),
            supplier_part_no: p.supplier_part_no.as_deref(),
            description: p.description.as_deref(),
            datasheet: p.datasheet.as_deref(),
            link: p.link.as_deref(),
            on_bom: p.on_bom,
            stock_length: p.stock_length.as_ref().map(Option::as_ref),
        };
        let part = part(part0, &typed)?;
        let kind = PanelItemKind::Trunking { from, length, axis: p.axis.unwrap_or(axis0), width: Mm(width), depth: Mm(depth), trunking_type, part };
        finish(doc, cx.look, t, kind)
    }
}

/// Draws a cut-out on a face of an enclosure, or changes one (`{location, face?, at, size, note?}` or
/// `{item, …}`). One transaction.
///
/// `at` is its centre; `size` is a diameter (`22.5`) or width x height (`92x92`) in mm. An empty note clears it.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct CutoutParams {
    /// The cut-out to change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<PanelItemId>,
    /// The enclosure's location, by its tag (`+CP1`), for a new cut-out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// The face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<Face>,
    /// The centre, `[x, y]` in mm on the face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<[f64; 2]>,
    /// A diameter, or width x height, in mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    /// What it is for (`Fan`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// The fitted plate it is cut in, one on the same face (null: the wall itself). With none given one that is moved stays on its own while its middle is over it.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub plate: Option<Option<PanelItemId>>,
}

/// `cutout`: a hole in a face.
pub enum CutoutCmd {}
impl Request for CutoutCmd {
    const ID: &'static str = "cutout";
    type Params = CutoutParams;
    type Reply = PanelItemReply;
}

impl Generic for CutoutCmd {
    const TITLE: &'static str = "Cut-out";

    fn run(p: CutoutParams, cx: &mut Cx<'_>) -> Result<Outcome<PanelItemReply>, CmdError> {
        let t = Target { plate: p.plate, ..target(cx.doc, cx.ids, p.item, p.location.as_deref(), p.face)? };
        let (at0, shape0) = match t.before.as_ref().map(|b| &b.kind) {
            Some(PanelItemKind::CutOut { at, shape }) => (Some(*at), Some(*shape)),
            Some(_) => return Err(wrong_kind("cut-out")),
            None => (None, None),
        };
        let at = p.at.map(point).or(at0).ok_or_else(|| needs("cut-out", "`at` and `size`"))?;
        let shape = match &p.size {
            Some(s) => CutOutShape::read(s).ok_or_else(|| CmdError::refused(CUT_OUT_SIZE_WORDS))?,
            None => shape0.ok_or_else(|| needs("cut-out", "`at` and `size`"))?,
        };
        let note = note_or(p.note.as_deref(), &t)?;
        finish_noted(cx.doc, cx.look, t, PanelItemKind::CutOut { at, shape }, note)
    }
}

/// The note of item `t` once `typed` is: as it was with nothing typed.
pub(super) fn note_or(typed: Option<&str>, t: &Target) -> Result<Option<ItemNote>, CmdError> {
    typed.map_or_else(|| Ok(t.before.as_ref().and_then(|b| b.note.clone())), read_note)
}

/// A note as typed: an empty one clears it.
fn read_note(v: &str) -> Result<Option<ItemNote>, CmdError> {
    match v.trim() {
        "" => Ok(None),
        v => v
            .parse::<ItemNote>()
            .map(Some)
            .map_err(|_| CmdError::refused(format!("A note is one line of at most {} characters.", ecad_model::objects::panel::MAX_NOTE))),
    }
}

/// Sets the note of a rail, trunking run, busbar, cut-out or dimension (`{item, note}`): one line, printed beside every view
/// of it with a leader. A dimension's is its `text`, printed in place of the length it measures. An empty note clears it. One transaction.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PanelnoteParams {
    /// The rail, trunking run, cut-out or dimension.
    pub item: PanelItemId,
    /// What it is for (`Rail 1 - motor starters`); empty clears it.
    pub note: String,
}

/// `panelnote`: a panel item's note.
pub enum PanelnoteCmd {}
impl Request for PanelnoteCmd {
    const ID: &'static str = "panelnote";
    type Params = PanelnoteParams;
    type Reply = PanelItemReply;
}

impl Generic for PanelnoteCmd {
    const TITLE: &'static str = "Panel item note";

    fn run(p: PanelnoteParams, cx: &mut Cx<'_>) -> Result<Outcome<PanelItemReply>, CmdError> {
        let t = target(cx.doc, cx.ids, Some(p.item), None, None)?;
        let kind = t.before.as_ref().map(|b| b.kind.clone()).ok_or(CmdError::NotFound(Noun::Object))?;
        let note = read_note(&p.note)?;
        finish_noted(cx.doc, cx.look, t, kind, note)
    }
}

/// Draws a dimension between two anchors, or changes one (`{location, face?, a, b, axis?, offset?, text?}` or
/// `{item, …}`). One transaction.
///
/// An anchor is `{"face": {"face": "plate", "point": "bottom-left"}}`, `{"item": {"item": "<id>", "point":
/// "end"}}` or `{"footprint": {"rep": "<id>", "point": "centre"}}`. The line sits `offset` mm (10 unless
/// given) from the measured points; `axis` is `horizontal` unless given. It prints the length it measures, or `text`.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct DimensionParams {
    /// The dimension to change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<PanelItemId>,
    /// The enclosure's location, by its tag (`+CP1`), for a new dimension.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// The face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<Face>,
    /// The first anchor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub a: Option<Anchor>,
    /// The second anchor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub b: Option<Anchor>,
    /// The direction measured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis: Option<Axis>,
    /// The line's distance from the measured points, in mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<f64>,
    /// Words printed in place of the measured length, one line; empty prints the measured length again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

/// `dimension`: a dimension between two anchors.
pub enum DimensionCmd {}
impl Request for DimensionCmd {
    const ID: &'static str = "dimension";
    type Params = DimensionParams;
    type Reply = PanelItemReply;
}

/// Refuses anchor `a` unless it names a point on `face` of enclosure `e`: a face corner, or a point of an item or
/// footprint of that enclosure on that face. A dimension is never made an orphan or across enclosures.
fn anchor_on(doc: &Document, e: EnclosureId, face: Face, a: &Anchor) -> Result<(), CmdError> {
    let enc = doc.enclosures().get(&e).ok_or(CmdError::NotFound(ecad_model::Noun::Object))?;
    let ours = match a {
        Anchor::Face { .. } => true,
        Anchor::Item { item, .. } => doc.panel_items().get(item).is_some_and(|it| it.enclosure == e),
        Anchor::Footprint { rep, .. } => doc
            .representations()
            .get(rep)
            .and_then(|r| doc.pages().get(&r.page))
            .is_some_and(|p| matches!(p.kind, ecad_model::PageKind::PanelLayout { enclosure, .. } if enclosure == e)),
    };
    match crate::panel::anchor_point(doc, enc, a) {
        Some((f, _)) if ours && f == face => Ok(()),
        _ => Err(CmdError::refused(format!("A dimension's ends are on its own face: one end is not on {}'s {}.", code(doc, enc), face.name()))),
    }
}

/// A new dimension's offset, in mm.
const DIMENSION_OFFSET: f64 = 10.0;

impl Generic for DimensionCmd {
    const TITLE: &'static str = "Dimension";

    fn run(p: DimensionParams, cx: &mut Cx<'_>) -> Result<Outcome<PanelItemReply>, CmdError> {
        let t = target(cx.doc, cx.ids, p.item, p.location.as_deref(), p.face)?;
        let (a0, b0, axis0, offset0) = match t.before.as_ref().map(|b| &b.kind) {
            Some(PanelItemKind::Dimension { a, b, axis, offset }) => (Some(*a), Some(*b), *axis, *offset),
            Some(_) => return Err(wrong_kind("dimension")),
            None => (None, None, Axis::default(), Mm(DIMENSION_OFFSET)),
        };
        for given in [&p.a, &p.b].into_iter().flatten() {
            anchor_on(cx.doc, t.enclosure, t.face, given)?;
        }
        let a = p.a.or(a0).ok_or_else(|| needs("dimension", "`a` and `b`"))?;
        let b = p.b.or(b0).ok_or_else(|| needs("dimension", "`a` and `b`"))?;
        let kind = PanelItemKind::Dimension { a, b, axis: p.axis.unwrap_or(axis0), offset: p.offset.map(Mm).unwrap_or(offset0) };
        let text = match &p.text {
            Some(typed) => read_note(typed)?,
            None => t.before.as_ref().and_then(|b| b.note.clone()),
        };
        finish_noted(cx.doc, cx.look, t, kind, text)
    }
}

/// Lays a busbar across the devices side by side on one rail, or changes one (`{from, to, manufacturer_part_no?, manufacturer?,
/// supplier_part_no?, description?}` or `{item, …}`). One transaction.
///
/// `from` and `to` are the devices at its two ends, by tag or ID: both must be on the panel, on one rail. The busbar
/// is on that rail; its length is theirs and follows them. `description` is its part in words, as the BOM lists it.
/// An empty part field clears it.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct PanelbusbarParams {
    /// The busbar to change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<PanelItemId>,
    /// The device at one end: a tag or an ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// The device at the other end: a tag or an ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// The part number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer_part_no: Option<String>,
    /// The manufacturer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<String>,
    /// Who it is bought from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supplier: Option<String>,
    /// The supplier part number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supplier_part_no: Option<String>,
    /// Its part in words, as the BOM lists it; with none the BOM says `Busbar`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The web address of the manufacturer's page or document about it, http:// or https:// (empty clears it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub datasheet: Option<String>,
    /// The web address of the company's own place for it, http:// or https:// (empty clears it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// Where the BOM lists it: `listed`, `consumables` or `left_out` (null: consumables, as a rail, trunking or busbar is).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub on_bom: Option<Option<ecad_model::objects::parts::OnBom>>,
    /// The length one piece is sold in, in metres: the BOM then buys whole pieces (null or empty clears it).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub stock_length: Option<Option<TextOrNumber>>,
}

/// `panelbusbar`: a busbar across devices on a rail.
pub enum PanelbusbarCmd {}
impl Request for PanelbusbarCmd {
    const ID: &'static str = "panelbusbar";
    type Params = PanelbusbarParams;
    type Reply = PanelItemReply;
}

/// The rail device `d`'s footprint sits on, refused when it is not on the panel or on no rail.
fn rail_of(doc: &Document, d: DeviceId) -> Result<PanelItemId, CmdError> {
    let tag = crate::devices::tags::tag_words(doc, d);
    let f = crate::panel::footprint_of(doc, d).ok_or_else(|| CmdError::refused(format!("{tag} is not on the panel; place it first.")))?;
    f.place.rail.ok_or_else(|| CmdError::refused(format!("{tag} is on no rail; a busbar lies across devices on one rail.")))
}

impl Generic for PanelbusbarCmd {
    const TITLE: &'static str = "Panel Busbar";

    fn run(p: PanelbusbarParams, cx: &mut Cx<'_>) -> Result<Outcome<PanelItemReply>, CmdError> {
        let doc = cx.doc;
        let before = match p.item {
            Some(id) => Some(doc.panel_items().get(&id).cloned().ok_or(CmdError::NotFound(Noun::Object))?),
            None => None,
        };
        let (from0, to0, part0) = match before.as_ref().map(|b| &b.kind) {
            Some(PanelItemKind::Busbar { from, to, part, .. }) => (Some(*from), Some(*to), part.clone()),
            Some(_) => return Err(wrong_kind("busbar")),
            None => (None, None, PartLine::default()),
        };
        let device = |t: &Option<String>| -> Result<Option<DeviceId>, CmdError> {
            t.as_deref().map(|t| crate::connectors::commands::device(doc, Some(t))?.ok_or(CmdError::NotFound(Noun::Object))).transpose()
        };
        let from = device(&p.from)?.or(from0).ok_or_else(|| needs("busbar", "`from` and `to`"))?;
        let to = device(&p.to)?.or(to0).ok_or_else(|| needs("busbar", "`from` and `to`"))?;
        let rail = rail_of(doc, from)?;
        if rail_of(doc, to)? != rail {
            let tag = |d: DeviceId| crate::devices::tags::tag_words(doc, d);
            return Err(CmdError::refused(format!("{} and {} are on different rails; a busbar lies across one rail.", tag(from), tag(to))));
        }
        let on = doc.panel_items().get(&rail).ok_or(CmdError::NotFound(Noun::Object))?;
        let t = Target { id: p.item.unwrap_or_else(|| cx.ids.fresh()), enclosure: on.enclosure, face: on.face, before, plate: None };
        let typed = PartTyped {
            manufacturer_part_no: p.manufacturer_part_no.as_deref(),
            manufacturer: p.manufacturer.as_deref(),
            supplier: p.supplier.as_deref(),
            supplier_part_no: p.supplier_part_no.as_deref(),
            description: p.description.as_deref(),
            datasheet: p.datasheet.as_deref(),
            link: p.link.as_deref(),
            on_bom: p.on_bom,
            stock_length: p.stock_length.as_ref().map(Option::as_ref),
        };
        let part = part(part0, &typed)?;
        finish(doc, cx.look, t, PanelItemKind::Busbar { rail, from, to, part })
    }
}

/// Deletes a rail, trunking run, cut-out, fitted plate, dimension or busbar (`{item}`). The footprints on a deleted rail stay
/// where they are, no longer on a rail, and its busbars go with it. What stood on a deleted fitted plate stays where it is, and the plate's own page goes with it.
/// One transaction.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeletePanelItemParams {
    /// The item.
    pub item: PanelItemId,
}

/// `deletepanelitem`: deletes a panel item.
pub enum DeletePanelItemCmd {}
impl Request for DeletePanelItemCmd {
    const ID: &'static str = "deletepanelitem";
    type Params = DeletePanelItemParams;
    type Reply = PanelItemReply;
}

/// The ops of deleting panel item `id`: what is on it taken off it, a rail's busbars deleted, then the item, and the page of a fitted
/// plate.
///
/// # Errors
/// No such item.
pub fn plan_delete_panel_item(doc: &Document, id: PanelItemId) -> Result<Vec<Op>, CmdError> {
    let item = doc.panel_items().get(&id).cloned().ok_or(CmdError::NotFound(Noun::Object))?;
    let mut ops = if item.is_fitted_plate() { let_go(doc, id) } else { Vec::new() };
    for (rep, r) in doc.representations() {
        if let Form::Footprint(place) = &r.form
            && place.rail == Some(id)
        {
            let place = ecad_model::PanelPlacement { rail: None, plate: item.plate, ..place.clone() };
            let after = ecad_model::Representation { form: Form::Footprint(place), ..r.clone() };
            ops.push(Op::ModifyRepresentation { id: *rep, before: r.clone(), after });
        }
    }
    for (b, it) in doc.panel_items().iter().filter(|(_, it)| matches!(it.kind, PanelItemKind::Busbar { rail, .. } if rail == id)) {
        ops.push(Op::DeletePanelItem { id: *b, item: it.clone() });
    }
    ops.push(Op::DeletePanelItem { id, item });
    ops.extend(page_with_it(doc, id).map(|(_, ops)| ops).unwrap_or_default());
    Ok(ops)
}

/// The page that is the drilling drawing of fitted plate `plate`, which goes with it, and the ops that delete it. The project's only
/// page stays.
fn page_with_it(doc: &Document, plate: PanelItemId) -> Option<(ecad_model::PageId, Vec<Op>)> {
    let page = crate::panel::drilling_page_of(doc, plate)?;
    let gone = crate::pages::commands::page_types::plan_deletepage(doc, &[page], page, &crate::pages::erase::erase_pages).ok()?;
    Some((page, gone.ops))
}

impl Generic for DeletePanelItemCmd {
    const TITLE: &'static str = "Delete Panel Item";

    fn run(p: DeletePanelItemParams, cx: &mut Cx<'_>) -> Result<Outcome<PanelItemReply>, CmdError> {
        let doc = cx.doc;
        let ops = plan_delete_panel_item(doc, p.item)?;
        let it = doc.panel_items().get(&p.item).ok_or(CmdError::NotFound(Noun::Object))?;
        let cp = doc.enclosures().get(&it.enclosure).map_or_else(String::new, |e| code(doc, e));
        let name = item_name(doc, p.item, it);
        let on = OnThePlate::of(doc, p.item);
        let stays = on.words(doc).map_or_else(String::new, |w| {
            let (stay, they) = if on.count(doc) == 1 { ("stays", "it was") } else { ("stay", "they were") };
            format!(" {w} {stay} on the {}, where {they}.", it.face.name())
        });
        let book = ecad_model::document::book::Book::of(doc);
        let page = page_with_it(doc, p.item)
            .map_or_else(String::new, |(page, _)| format!(" Its drilling drawing, page {}, is deleted with it.", book.number(doc, page)));
        let message = format!("Deleted the {name} on {cp}.{stays}{page}");
        let reply = PanelItemReply { item: p.item, changed: true, message, not_shown: Vec::new() };
        Ok(Outcome::edit(format!("Delete {name} on {cp}"), ops, reply).echo_message())
    }
}
