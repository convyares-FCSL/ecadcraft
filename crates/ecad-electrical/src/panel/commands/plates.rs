//! `fittedplate` draws a gland plate, a connector plate or a side mounting plate on a face of an enclosure, or changes one;
//! what stands on a plate, and what a command does about it.
//!
//! # Semantics
//! - A plate is put on the face the call names: with none it is refused, since most stand on a wall and not on the mounting
//!   plate.
//! - A thing is on a plate because a call says so (`plate`). Where one lies over a plate and is not on it, nothing puts it on.
//! - What is on a plate moves with it, to another face too, in the same transaction. A rail on it carries its devices.
//! - A thing on a plate that is itself moved stays on it while its middle is over it, and else comes off it; the answer says
//!   so. A call that names a plate decides instead.
//! - Deleting a plate leaves what stood on it where it was, on no plate.

use ecad_model::objects::panel::{Face, FacePt, PlateUse, Size2};
use ecad_model::objects::parts::PartLine;
use ecad_model::{Document, EnclosureId, Form, Op, PanelItem, PanelItemId, PanelItemKind, PanelPlacement, Subject};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::enclosure::PartTyped;
use super::footprints::{on_rail, place_op};
use super::items::{PanelItemReply, finish_carrying, item_name, needs, note_or, part, point, target, wrong_kind};
use crate::commands::input::nullable;
use crate::commands::request::Request;
use crate::commands::run::{Cx, Generic, Outcome};
use crate::error::CmdError;
use crate::panel::Footprint;
use crate::panel::checks::code;
use crate::panel::geometry::item_rect;

/// The refusal of a fitted plate's size that does not read.
pub const PLATE_SIZE_WORDS: &str = "A fitted plate's size is width x height in mm, e.g. 200x100.";

/// A fitted plate as a call names it: absent (as it was), null (off its plate) or a plate.
pub(super) type OnPlate = Option<Option<PanelItemId>>;

/// The fitted plate `id`, when it is on `face` of enclosure `e`.
pub(super) fn plate_there(doc: &Document, e: EnclosureId, face: Face, id: PanelItemId) -> Result<PanelItemId, CmdError> {
    match doc.panel_items().get(&id) {
        Some(it) if it.is_fitted_plate() && it.enclosure == e && it.face == face => Ok(id),
        _ => {
            let cp = doc.enclosures().get(&e).map_or_else(String::new, |enc| code(doc, enc));
            Err(CmdError::refused(format!("That fitted plate is not on {cp}'s {}.", face.name())))
        }
    }
}

/// Whether `at` on `face` is over fitted plate `plate`.
fn is_over(plate: &PanelItem, face: Face, at: FacePt) -> bool {
    let holds = |r: crate::panel::geometry::Rect| at.x.0 >= r.x0 && at.x.0 <= r.x1 && at.y.0 >= r.y0 && at.y.0 <= r.y1;
    plate.face == face && item_rect(&plate.kind).is_some_and(holds)
}

/// Whether a thing on a plate stays on it when its middle goes from `was` to `now` and the plate itself from `before` to `after`: unless
/// that takes the one off the other. One that hung over the edge before stays, whichever way it goes on the same face.
pub(crate) fn stays_on(before: &PanelItem, after: &PanelItem, was: (Face, FacePt), now: (Face, FacePt)) -> bool {
    let is_still = was == now && (before.face, &before.kind) == (after.face, &after.kind);
    let hung = was.0 == now.0 && after.face == now.0 && !is_over(before, was.0, was.1);
    is_still || is_over(after, now.0, now.1) || hung
}

/// The plate a thing on `plate` is on after its middle went from `was` to `now`: the same one, unless the move takes it off
/// ([`stays_on`]).
pub(super) fn plate_after(doc: &Document, plate: Option<PanelItemId>, was: (Face, FacePt), now: (Face, FacePt)) -> Option<PanelItemId> {
    plate.filter(|p| doc.panel_items().get(p).is_some_and(|it| stays_on(it, it, was, now)))
}

/// The middle of what `kind` covers.
pub(crate) fn middle(kind: &PanelItemKind) -> FacePt {
    item_rect(kind).map_or_else(FacePt::default, |r| r.centre())
}

/// `gland plate 1`: fitted plate `id` in the middle of a sentence.
pub fn plate_name(doc: &Document, id: PanelItemId) -> String {
    doc.panel_items().get(&id).map_or_else(|| "a fitted plate".to_string(), |it| item_name(doc, id, it))
}

/// What a change of plate from `was` to `now` adds to an answer: `, now on gland plate 1`, `, no longer on gland plate 1`, or
/// nothing.
pub(super) fn change_words(doc: &Document, was: Option<PanelItemId>, now: Option<PanelItemId>) -> String {
    match (was, now) {
        (was, now) if was == now => String::new(),
        (_, Some(p)) => format!(", now on {}", plate_name(doc, p)),
        (Some(p), None) => format!(", no longer on {}", plate_name(doc, p)),
        (None, None) => String::new(),
    }
}

/// What stands on a fitted plate.
pub struct OnThePlate {
    pub items: Vec<(PanelItemId, PanelItem)>,
    /// The devices that name the plate; those on a rail of it name the rail.
    pub devices: Vec<Footprint>,
}

impl OnThePlate {
    /// What stands on fitted plate `plate`.
    pub fn of(doc: &Document, plate: PanelItemId) -> Self {
        let items = doc.panel_items().iter().filter(|(_, it)| it.plate == Some(plate)).map(|(id, it)| (*id, it.clone())).collect();
        let on = |(rep, r): (&ecad_model::RepresentationId, &ecad_model::Representation)| match (&r.form, r.subject) {
            (Form::Footprint(p), Subject::Device(device)) if p.plate == Some(plate) => Some(Footprint { rep: *rep, device, place: p.clone() }),
            _ => None,
        };
        OnThePlate { items, devices: doc.representations().iter().filter_map(on).collect() }
    }

    /// How many things those are, the devices on its rails counted.
    pub fn count(&self, doc: &Document) -> usize {
        let on_rails: usize = self.items.iter().filter(|(_, it)| it.is_rail()).map(|(id, _)| on_rail(doc, *id).len()).sum();
        self.items.len() + self.devices.len() + on_rails
    }

    /// `2 cut-outs, 1 rail and 3 devices`, the devices on its rails counted; nothing for an empty plate.
    pub fn words(&self, doc: &Document) -> Option<String> {
        let of = |is: fn(&PanelItemKind) -> bool| self.items.iter().filter(|(_, it)| is(&it.kind)).count();
        let rails: Vec<_> = self.items.iter().filter(|(_, it)| it.is_rail()).map(|(id, _)| *id).collect();
        let on_rails: usize = rails.iter().map(|r| on_rail(doc, *r).len()).sum();
        let counted = [
            (of(|k| matches!(k, PanelItemKind::CutOut { .. })), "cut-out", "cut-outs"),
            (rails.len(), "rail", "rails"),
            (of(|k| matches!(k, PanelItemKind::Trunking { .. })), "trunking run", "trunking runs"),
            (self.devices.len() + on_rails, "device", "devices"),
        ];
        let words: Vec<String> =
            counted.iter().filter(|c| c.0 > 0).map(|(n, one, many)| format!("{n} {}", if *n == 1 { one } else { many })).collect();
        match words.split_last() {
            None => None,
            Some((one, [])) => Some(one.clone()),
            Some((last, rest)) => Some(format!("{} and {last}", rest.join(", "))),
        }
    }
}

/// `kind` moved by `by` millimetres on its face; a dimension and a busbar follow what they are between.
pub(crate) fn shift(kind: &mut PanelItemKind, by: [f64; 2]) {
    let to = |p: &mut FacePt| *p = FacePt::new(p.x.0 + by[0], p.y.0 + by[1]);
    match kind {
        PanelItemKind::Rail { from, .. } | PanelItemKind::Trunking { from, .. } => to(from),
        PanelItemKind::CutOut { at, .. } | PanelItemKind::FittedPlate { at, .. } => to(at),
        PanelItemKind::Dimension { .. } | PanelItemKind::Busbar { .. } => {}
    }
}

/// The ops that move what stands on fitted plate `plate` by `by`, to `face`: its items, their rails' devices and its own.
pub(super) fn carried_by(doc: &Document, plate: PanelItemId, by: [f64; 2], face: Face) -> Vec<Op> {
    let on = OnThePlate::of(doc, plate);
    let mut ops = Vec::new();
    let mut devices = on.devices;
    for (id, before) in on.items {
        if before.is_rail() {
            devices.extend(on_rail(doc, id));
        }
        let mut after = PanelItem { face, ..before.clone() };
        shift(&mut after.kind, by);
        ops.push(Op::ModifyPanelItem { id, before, after });
    }
    for f in devices {
        let at = FacePt::new(f.place.at.x.0 + by[0], f.place.at.y.0 + by[1]);
        ops.extend(place_op(doc, &f, PanelPlacement { face, at, ..f.place.clone() }));
    }
    ops
}

/// The ops that take everything off fitted plate `plate`, where it is.
pub(super) fn let_go(doc: &Document, plate: PanelItemId) -> Vec<Op> {
    let on = OnThePlate::of(doc, plate);
    let items = on.items.into_iter().map(|(id, before)| Op::ModifyPanelItem { id, after: PanelItem { plate: None, ..before.clone() }, before });
    let devices = on.devices.iter().filter_map(|f| place_op(doc, f, PanelPlacement { plate: None, ..f.place.clone() }));
    items.chain(devices).collect()
}

/// The fitted plate of enclosure `e` on `face` under `at`: the smallest, where one lies on another. The forms offer it to what is
/// put there; no command puts anything on a plate by it.
pub fn plate_under(doc: &Document, e: EnclosureId, face: Face, at: FacePt) -> Option<PanelItemId> {
    let area = |it: &PanelItem| item_rect(&it.kind).map_or(0.0, |r| r.width() * r.height());
    doc.panel_items()
        .iter()
        .filter(|(_, it)| it.enclosure == e && it.is_fitted_plate() && is_over(it, face, at))
        .min_by(|a, b| area(a.1).total_cmp(&area(b.1)))
        .map(|(id, _)| *id)
}

/// The fitted plates on `face` of enclosure `e`, with their names (`Gland plate 1`).
pub fn plates_on(doc: &Document, e: EnclosureId, face: Face) -> Vec<(PanelItemId, crate::checks::Sentence)> {
    let there = |id: &PanelItemId| doc.panel_items().get(id).is_some_and(|it| it.is_fitted_plate() && it.face == face);
    crate::panel::checks::run_names(doc, e).into_iter().filter(|(id, _)| there(id)).map(|(id, n)| (id, n.sentence())).collect()
}

/// Draws a fitted plate on a face of an enclosure, or changes one (`{location, face, at, size, use?, note?}` or
/// `{item, …}`). One transaction.
///
/// It is a loose part screwed to the face: a `gland` plate (unless `use` says otherwise), a `connector` plate or a side
/// `mounting` plate, one piece on the BOM. `at` is its centre, `size` its width x height in mm as seen on the face. A plate
/// given a new `at` carries what stands on it. The opening in the wall behind it is a `cutout` of its own. An empty note or
/// part field clears it.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct FittedplateParams {
    /// The fitted plate to change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<PanelItemId>,
    /// The enclosure's location, by its code (`+CP1`), for a new plate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// The face it is fitted to (`bottom-outside`): a new plate needs one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<Face>,
    /// The centre, `[x, y]` in mm on the face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<[f64; 2]>,
    /// Width x height in mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    /// What it is for: `gland`, `connector` or `mounting`.
    #[serde(default, rename = "use", skip_serializing_if = "Option::is_none")]
    pub usage: Option<PlateUse>,
    /// Its note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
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
    /// Its part in words, as the BOM lists it; with none the BOM says its use and size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The web address of the manufacturer's page or document about it, http:// or https:// (empty clears it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub datasheet: Option<String>,
    /// The web address of the company's own place for it, http:// or https:// (empty clears it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// Where the BOM lists it: `listed`, `consumables` or `left_out` (null: listed, as an enclosure is).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub on_bom: Option<Option<ecad_model::objects::parts::OnBom>>,
}

/// `fittedplate`: a gland plate, a connector plate or a side mounting plate.
pub enum FittedplateCmd {}
impl Request for FittedplateCmd {
    const ID: &'static str = "fittedplate";
    type Params = FittedplateParams;
    type Reply = PanelItemReply;
}

impl Generic for FittedplateCmd {
    const TITLE: &'static str = "Fitted Plate";

    fn run(p: FittedplateParams, cx: &mut Cx<'_>) -> Result<Outcome<PanelItemReply>, CmdError> {
        if p.item.is_none() && p.face.is_none() {
            return Err(needs("fitted plate", "`face`, `at` and `size`"));
        }
        let t = target(cx.doc, cx.ids, p.item, p.location.as_deref(), p.face)?;
        let (usage0, at0, size0, part0) = match t.before.as_ref().map(|b| &b.kind) {
            Some(PanelItemKind::FittedPlate { usage, at, size, part }) => (*usage, Some(*at), Some(*size), part.clone()),
            Some(_) => return Err(wrong_kind("fitted plate")),
            None => (PlateUse::default(), None, None, PartLine::default()),
        };
        let at = p.at.map(point).or(at0).ok_or_else(|| needs("fitted plate", "`face`, `at` and `size`"))?;
        let size = match &p.size {
            Some(s) => Size2::read(s).ok_or_else(|| CmdError::refused(PLATE_SIZE_WORDS))?,
            None => size0.ok_or_else(|| needs("fitted plate", "`face`, `at` and `size`"))?,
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
            stock_length: None,
        };
        let kind = PanelItemKind::FittedPlate { usage: p.usage.unwrap_or(usage0), at, size, part: part(part0, &typed)? };
        let note = note_or(p.note.as_deref(), &t)?;
        let carried = match at0.filter(|o| *o != at) {
            Some(old) => carried_by(cx.doc, t.id, [at.x.0 - old.x.0, at.y.0 - old.y.0], t.face),
            None => Vec::new(),
        };
        let with = if carried.is_empty() { None } else { OnThePlate::of(cx.doc, t.id).words(cx.doc) };
        finish_carrying(cx.doc, cx.look, t, kind, note, carried, with)
    }
}
