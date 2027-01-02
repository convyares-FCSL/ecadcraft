//! `placefootprint` places a device's footprint on a panel layout page; `panelmove` and `panelrotate` move or
//! turn a footprint or a panel item; `removefootprint` takes a device off the panel.
//!
//! # Semantics
//! - Placing or moving a footprint onto an enclosure proposes the enclosure's location for the device, by the
//!   rules of every proposal: an unset device takes it, a device at the same location is left, a device at
//!   another location is a conflict, listed and left unless `location` is `move` (or a tag, which sets that).
//! - A rail device placed with no `rail` goes on the rail under the point it is placed at, which is then clipped to the rail's centre
//!   line: its middle is there, or as far off it as the device or its symbol says ([`Document::middle_of`]). A footprint moved off its rail is no longer on it (or is on the rail it is moved onto).
//! - A rail moved or turned carries the footprints on it, in the same transaction; a fitted plate moved carries all that is on
//!   it ([`super::plates`]).
//! - Several things moved together are one transaction, each landing as it would by itself.
//! - `panelmove` by nothing with a `plate` puts a thing on that fitted plate where it is, or with null takes it off.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::panel::{Axis, Face, FacePt, Mounting, QuarterTurn};
use ecad_model::{
    DeviceId, Document, Enclosure, EnclosureId, Form, IdAllocator, LocationId, Noun, Op, PageId, PageKind, PanelItem, PanelItemId, PanelItemKind,
    PanelPlacement, Representation, RepresentationId, Role, Subject,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::plates::{OnPlate, OnThePlate, carried_by, change_words, middle, plate_after, plate_name, plate_there, shift};
use crate::commands::input::nullable;
use crate::commands::request::{Reply, Request};
use crate::commands::run::{Cx, Generic, Outcome};
use crate::error::CmdError;
use crate::locations::designations::{self, Aspect, Pending};
use crate::panel::checks::code;
use crate::panel::geometry::item_rect;
use crate::panel::{Footprint, footprint_of, page_of};
use crate::symbols::proposals::{self, Conflict, Mode, Planned, ProposalReply, Spot};

/// The refusal of a footprint on a page that is not a panel layout.
pub const NOT_A_PANEL_PAGE: &str = "Panel footprints go on a panel layout page.";

/// The refusal of a fitted plate for what does not stand on one.
pub(super) const NOT_ON_PLATES: &str = "Only a rail, a trunking run, a cut-out and a device stand on a fitted plate.";

/// What the footprint commands answer.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct FootprintReply {
    /// The device.
    pub device: DeviceId,
    /// Its footprint (absent once removed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footprint: Option<RepresentationId>,
    /// Whether anything changed.
    pub changed: bool,
    /// What was done, in words.
    pub message: String,
    /// The location proposed: the devices set and the conflicts left.
    pub proposed: ProposalReply,
}

impl Reply for FootprintReply {}

/// What `panelmove` and `panelrotate` answer.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct PanelMoveReply {
    /// The device whose footprint moved or turned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<DeviceId>,
    /// The panel item that moved or turned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<PanelItemId>,
    /// Whether anything changed.
    pub changed: bool,
    /// What was done, in words.
    pub message: String,
    /// For a footprint moved: the location proposed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposed: Option<ProposalReply>,
}

impl Reply for PanelMoveReply {}

fn item_reply(item: PanelItemId, message: String) -> PanelMoveReply {
    PanelMoveReply { device: None, item: Some(item), changed: true, message, proposed: None }
}

pub(super) fn device_of(doc: &Document, text: &str) -> Result<DeviceId, CmdError> {
    crate::connectors::commands::device(doc, Some(text))?.ok_or(CmdError::NotFound(Noun::Object))
}

pub(super) fn tag(doc: &Document, d: DeviceId) -> String {
    crate::devices::tags::tag_words(doc, d)
}

/// The enclosure drawn on `page`.
pub(super) fn enclosure_of_page(doc: &Document, page: PageId) -> Result<(EnclosureId, &Enclosure), CmdError> {
    let p = doc.pages().get(&page).ok_or(CmdError::NotFound(Noun::Page))?;
    let PageKind::PanelLayout { enclosure, .. } = p.kind else { return Err(CmdError::refused(NOT_A_PANEL_PAGE)) };
    doc.enclosures().get(&enclosure).map(|e| (enclosure, e)).ok_or(CmdError::NotFound(Noun::Object))
}

/// The proposal of enclosure `enc`'s location for device `d` after `base`, by `mode`: nothing for a device that is in
/// that enclosure already, at a location under its own.
fn propose(doc: &Document, base: &[Op], ids: &mut IdAllocator, d: DeviceId, page: PageId, enc: &Enclosure, mode: &Mode) -> Result<Planned, CmdError> {
    match mode {
        Mode::Keep => Ok(Planned::default()),
        Mode::Value(_) => {
            let spot = Spot { device: d, page, at: None };
            proposals::plan(doc, base, ids, &[spot], &[Mode::Keep, mode.clone()], &[], &mut Pending::default())
        }
        Mode::Propose | Mode::Move | Mode::Half => Ok(propose_here(doc, base, d, enc, mode)),
    }
}

/// The proposal of enclosure `enc`'s location for device `d` after `base`: set where it has none, and with `mode` Move in place of
/// another.
pub(super) fn propose_here(doc: &Document, base: &[Op], d: DeviceId, enc: &Enclosure, mode: &Mode) -> Planned {
    let a = Aspect::Location;
    let mut out = Planned::default();
    let key = enc.location.hex();
    let shown = code(doc, enc);
    let stored = crate::devices::planned_device(doc, base, d).and_then(|x| designations::device_key(&x, a));
    let within = stored.as_deref().and_then(ecad_model::hex_id).map(LocationId);
    if within.is_some_and(|l| crate::panel::way_to_enclosure(doc, l).last() == Some(&enc.location)) {
        return out;
    }
    if stored.is_some() {
        let from = designations::shown_text(doc, a, stored.as_deref());
        out.conflicts.push(Conflict { component: d, aspect: a, from, to: shown.clone(), to_key: key.clone(), all_symbols: false, half: None });
        if *mode != Mode::Move {
            return out;
        }
        out.moved += 1;
    }
    crate::devices::edit_planned_on(doc, base, &mut out.ops, d, |x| *x = designations::with_device_key(x, a, Some(&key), false));
    out.set.push((d, a, shown));
    out
}

/// The echo of a proposal after `head` (`Placed -K01 on +CP1 plate.`).
pub(super) fn with_proposal(doc: &Document, head: String, d: DeviceId, enc: &Enclosure, p: &Planned) -> String {
    if !p.set.is_empty() {
        return format!("{}; {} is now in {}.", head.trim_end_matches('.'), tag(doc, d), code(doc, enc));
    }
    match p.conflicts.first() {
        Some(c) => format!("{} {} stays in {}.", head, tag(doc, d), c.from),
        None => head,
    }
}

/// The rail of enclosure `e` on `face` under `at`, if any.
fn rail_under(doc: &Document, e: EnclosureId, face: Face, at: FacePt) -> Option<(PanelItemId, &PanelItem)> {
    doc.panel_items().iter().map(|(id, it)| (*id, it)).find(|(_, it)| {
        it.enclosure == e
            && it.face == face
            && it.is_rail()
            && item_rect(&it.kind).is_some_and(|r| at.x.0 >= r.x0 && at.x.0 <= r.x1 && at.y.0 >= r.y0 && at.y.0 <= r.y1)
    })
}

/// `at` moved onto rail `it`'s centre line.
fn on_centre_line(it: &PanelItem, at: FacePt) -> FacePt {
    match it.kind {
        PanelItemKind::Rail { from, axis: Axis::Horizontal, .. } => FacePt { x: at.x, y: from.y },
        PanelItemKind::Rail { from, axis: Axis::Vertical, .. } => FacePt { x: from.x, y: at.y },
        _ => at,
    }
}

fn mounts_on_rail(doc: &Document, d: DeviceId) -> bool {
    doc.sheet_of(d).is_some_and(|s| s.mounting == Some(Mounting::Rail))
}

/// The rail `place` is on after it moved to `at` on `face`: the same rail while its centre is still on it, else
/// the rail under it for a rail device, else none.
fn rail_after(doc: &Document, e: EnclosureId, d: DeviceId, place: &PanelPlacement) -> Option<PanelItemId> {
    let on = |id: PanelItemId| {
        doc.panel_items().get(&id).is_some_and(|it| {
            it.face == place.face
                && item_rect(&it.kind).is_some_and(|r| place.at.x.0 >= r.x0 && place.at.x.0 <= r.x1 && place.at.y.0 >= r.y0 && place.at.y.0 <= r.y1)
        })
    };
    match place.rail {
        Some(r) if on(r) => Some(r),
        _ if mounts_on_rail(doc, d) => rail_under(doc, e, place.face, place.at).map(|(id, _)| id),
        _ => None,
    }
}

/// Where footprint `place` stands after a move by `by` that leaves it on its rail: moved along it, and as far off the centre line as it
/// was (a real device's middle is seldom on it). `None` when it is on no rail, or the move takes it off: past an end, or across by
/// more than half the rail's width.
fn along_its_rail(doc: &Document, place: &PanelPlacement, by: [f64; 2]) -> Option<FacePt> {
    let it = doc.panel_items().get(&place.rail?).filter(|it| it.face == place.face)?;
    let PanelItemKind::Rail { axis, profile, .. } = it.kind else { return None };
    let (start, end) = item_rect(&it.kind)?.along(axis);
    let (at, along, across) = match axis {
        Axis::Horizontal => (FacePt::new(place.at.x.0 + by[0], place.at.y.0), place.at.x.0 + by[0], by[1]),
        Axis::Vertical => (FacePt::new(place.at.x.0, place.at.y.0 + by[1]), place.at.y.0 + by[1], by[0]),
    };
    ((start..=end).contains(&along) && across.abs() <= profile.width().0 / 2.0).then_some(at)
}

/// Where footprint `f` of enclosure `e` lands after a move by `by`, on `face` when it changes face: along the rail it stays on, on the centre
/// line of one it comes to, else where the move takes it. `panelmove` puts it there, and the preview of a move shows it there.
pub fn landing(doc: &Document, e: EnclosureId, f: &Footprint, by: [f64; 2], face: Option<Face>) -> PanelPlacement {
    let (middle, clip) = (doc.middle_of(f.device, &f.place), doc.clip_of(f.device, &f.place));
    // Which rail it comes to is asked of the point where it is clipped on, which need not be its middle.
    let mut place = PanelPlacement { face: face.unwrap_or(f.place.face), at: shifted(clip, by), ..f.place.clone() };
    if let Some(at) = along_its_rail(doc, &f.place, by).filter(|_| place.face == f.place.face) {
        place.at = at;
        if by != [0.0, 0.0] {
            place.at = doc.clip_of(f.device, &place);
        }
    } else {
        place.rail = rail_after(doc, e, f.device, &place);
        place.at = match place.rail.and_then(|r| doc.panel_items().get(&r)) {
            Some(r) => on_centre_line(r, place.at),
            None => shifted(middle, by),
        };
    }
    // A device on a rail is where its rail is.
    let stays = |p: &PanelPlacement| plate_after(doc, p.plate, (f.place.face, middle), (p.face, p.at));
    place.plate = if place.rail.is_some() { None } else { stays(&place) };
    place
}

/// `place` on the fitted plate a call names, or as it was with none named.
///
/// # Errors
/// A plate that is not on its face; a device on a rail, which is on the plate its rail is on.
pub(super) fn on_named_plate(doc: &Document, e: EnclosureId, d: DeviceId, place: PanelPlacement, plate: OnPlate) -> Result<PanelPlacement, CmdError> {
    let Some(plate) = plate else { return Ok(place) };
    if let (Some(rail), Some(plate)) = (place.rail, plate) {
        let rail = doc.panel_items().get(&rail).map_or_else(|| "a rail".to_string(), |it| super::items::item_name(doc, rail, it));
        let plate = plate_name(doc, plate);
        return Err(CmdError::refused(format!("{} is on {rail}: put {rail} on {plate}, and the devices on it go with it.", tag(doc, d))));
    }
    let plate = plate.map(|p| plate_there(doc, e, place.face, p)).transpose()?;
    Ok(PanelPlacement { plate, ..place })
}

/// Places a device's footprint on a panel layout page (`{device, page?, face?, at, turn?, rail?, location?}`).
/// One transaction, with the device's location when it is proposed.
///
/// `device` is a tag (`-K01`) or an ID; `page` is the enclosure's panel layout page, the page of the device's
/// location's enclosure unless given. `at` is the footprint's centre, `[x, y]` in mm from the face's
/// bottom-left corner, or on a rail the point that is clipped to it; `turn` is `0`, `90`, `180` or `270`. A rail device with no `rail` goes on the rail
/// under `at`. `location` is `propose` (the default: set an unset location, leave another), `move` (also set
/// another), `keep` (propose nothing) or a tag. Refused for a device already on the panel or mounted
/// elsewhere.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct PlaceFootprintParams {
    /// The device: a tag or an ID.
    pub device: String,
    /// The panel layout page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
    /// The face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<Face>,
    /// The centre, `[x, y]` in mm on the face.
    pub at: [f64; 2],
    /// The turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<QuarterTurn>,
    /// The rail it sits on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rail: Option<PanelItemId>,
    /// The fitted plate it sits on, when it is on no rail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plate: Option<PanelItemId>,
    /// What happens to the device's location: `propose`, `move`, `keep` or a tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
}

/// `placefootprint`: a device's footprint on the panel.
pub enum PlaceFootprintCmd {}
impl Request for PlaceFootprintCmd {
    const ID: &'static str = "placefootprint";
    type Params = PlaceFootprintParams;
    type Reply = FootprintReply;
}

/// The page device `d` goes on when none is given: its enclosure's.
fn page_for(doc: &Document, d: DeviceId) -> Result<PageId, CmdError> {
    let none = || CmdError::refused(format!("Give `page`: {} is not at a location with a panel layout page.", tag(doc, d)));
    crate::panel::enclosure_of(doc, d).and_then(|e| page_of(doc, e)).ok_or_else(none)
}

impl Generic for PlaceFootprintCmd {
    const TITLE: &'static str = "Place Footprint";

    fn run(p: PlaceFootprintParams, cx: &mut Cx<'_>) -> Result<Outcome<FootprintReply>, CmdError> {
        let doc = cx.doc;
        let d = device_of(doc, &p.device)?;
        let mode = Mode::of(p.location.as_deref(), Aspect::Location)?;
        if let Some(f) = footprint_of(doc, d) {
            return Err(CmdError::refused(format!("{} is already on the panel ({}); use panelmove.", tag(doc, d), f.place.face.name())));
        }
        if crate::panel::busbar_place(doc, d).is_some() {
            return Err(CmdError::refused(format!("{} already lies across devices on the panel; take it off there first.", tag(doc, d))));
        }
        if doc.sheet_of(d).is_some_and(|s| s.mounting == Some(Mounting::Elsewhere)) {
            return Err(CmdError::refused(format!("{} mounts elsewhere; change its mounting to place it.", tag(doc, d))));
        }
        let page = match p.page {
            Some(page) => page,
            None => page_for(doc, d)?,
        };
        let (e, enc) = enclosure_of_page(doc, page)?;
        // A detail page shows the overview's footprints: a device placed on it goes on the overview.
        let page = page_of(doc, e).unwrap_or(page);
        let face = p.face.unwrap_or_default();
        super::has_face(doc, e, face)?;
        let mut at = FacePt::new(p.at[0], p.at[1]);
        let rail = match p.rail {
            Some(r) => {
                let it = doc.panel_items().get(&r).filter(|it| it.is_rail() && it.enclosure == e && it.face == face);
                let it = it.ok_or_else(|| CmdError::refused(format!("That rail is not on {}'s {}.", code(doc, enc), face.name())))?;
                at = on_centre_line(it, at);
                Some(r)
            }
            None if mounts_on_rail(doc, d) => rail_under(doc, e, face, at).map(|(id, it)| {
                at = on_centre_line(it, at);
                id
            }),
            None => None,
        };
        let mut place = PanelPlacement { face, at, turn: p.turn.unwrap_or_default(), rail, plate: None, in_3d: None };
        place.at = doc.clip_of(d, &place);
        // A device that goes on a rail is on the plate its rail is on, so a plate given with it says nothing more.
        let place = if rail.is_some() && p.rail.is_none() { place } else { on_named_plate(doc, e, d, place, p.plate.map(Some))? };
        let on = place.plate.map_or_else(String::new, |x| format!(", on {}", plate_name(doc, x)));
        if !place.is_valid() {
            return Err(CmdError::refused("A footprint's centre must be within 100 m."));
        }
        let rep_id: RepresentationId = cx.ids.fresh();
        let rep = Representation {
            texts: Default::default(),
            description: None,
            subject: Subject::Device(d),
            page,
            form: Form::Footprint(place),
            role: Role::Footprint,
            items: Vec::new(),
            connection_points: Default::default(),
            locked: false,
            draws: Default::default(),
        };
        let mut ops = vec![Op::LinkRepresentation { id: rep_id, rep }];
        let planned = propose(doc, &ops, cx.ids, d, page, enc, &mode)?;
        ops.extend(planned.ops.iter().cloned());
        let head = format!("Placed {} on {} {}{on}.", tag(doc, d), code(doc, enc), face.name());
        let message = with_proposal(doc, head, d, enc, &planned);
        let label = format!("Place {} on {} {}", tag(doc, d), code(doc, enc), face.name());
        let reply = FootprintReply { device: d, footprint: Some(rep_id), changed: true, message, proposed: proposals::reply(doc, &planned) };
        Ok(Outcome::edit(label, ops, reply).echo_message())
    }
}

/// Which footprint or item a move, turn or removal names.
enum Subjected {
    Footprint(Footprint, EnclosureId),
    Item(PanelItemId, Box<PanelItem>),
}

fn subject(doc: &Document, device: Option<&str>, item: Option<PanelItemId>) -> Result<Subjected, CmdError> {
    match (device, item) {
        (Some(t), None) => {
            let d = device_of(doc, t)?;
            let f = footprint_of(doc, d).ok_or_else(|| CmdError::refused(format!("{} is not on the panel.", tag(doc, d))))?;
            let page = doc.representations().get(&f.rep).map(|r| r.page).ok_or(CmdError::NotFound(Noun::Object))?;
            let (e, _) = enclosure_of_page(doc, page)?;
            Ok(Subjected::Footprint(f, e))
        }
        (None, Some(id)) => doc.panel_items().get(&id).cloned().map(|it| Subjected::Item(id, Box::new(it))).ok_or(CmdError::NotFound(Noun::Object)),
        _ => Err(CmdError::refused("Give `device` or `item`.")),
    }
}

/// The op that gives footprint `f` the placement `place`.
pub(super) fn place_op(doc: &Document, f: &Footprint, place: PanelPlacement) -> Option<Op> {
    let before = doc.representations().get(&f.rep)?.clone();
    let after = Representation { form: Form::Footprint(place), ..before.clone() };
    (after != before).then_some(Op::ModifyRepresentation { id: f.rep, before, after })
}

/// The footprints on rail `rail`.
pub(super) fn on_rail(doc: &Document, rail: PanelItemId) -> Vec<Footprint> {
    doc.representations()
        .iter()
        .filter_map(|(rep, r)| match (&r.form, r.subject) {
            (Form::Footprint(place), Subject::Device(device)) if place.rail == Some(rail) => {
                Some(Footprint { rep: *rep, device, place: place.clone() })
            }
            _ => None,
        })
        .collect()
}

fn shifted(p: FacePt, by: [f64; 2]) -> FacePt {
    FacePt::new(p.x.0 + by[0], p.y.0 + by[1])
}

/// Moves a footprint or a panel item (`{device | item, by, face?, location?}`), and others with it (`devices`, `items`). One
/// transaction.
///
/// `by` is `[dx, dy]` in mm on the face; `face` moves it to that face as well. A footprint stays on its
/// rail, and as far off its centre line as it was, while the move does not take it off. A rail carries its footprints. A footprint moved proposes its enclosure's
/// location as `placefootprint` does (`location`). A dimension follows its anchors and is not moved. A fitted plate carries all
/// that is on it. What stands on one stays on it while its middle is over it; `plate` puts it on one where it ends, and null
/// takes it off. Of `devices` and `items` each lands as it would by itself, one that a rail or a fitted plate among them
/// carries goes with that, and a dimension or a comb busbar follows what it is on.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct PanelMoveParams {
    /// The device whose footprint moves: a tag or an ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    /// The panel item that moves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<PanelItemId>,
    /// Other devices that move as far, by tag or ID.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub devices: Vec<String>,
    /// Other panel items that move as far.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<PanelItemId>,
    /// How far, `[dx, dy]` in mm.
    pub by: [f64; 2],
    /// The face it ends on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<Face>,
    /// The fitted plate it ends on, one on the face it ends on (null: none).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub plate: Option<Option<PanelItemId>>,
    /// What happens to a moved device's location: `propose`, `move`, `keep` or a tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
}

/// `panelmove`: moves a footprint or a panel item.
pub enum PanelMoveCmd {}
impl Request for PanelMoveCmd {
    const ID: &'static str = "panelmove";
    type Params = PanelMoveParams;
    type Reply = PanelMoveReply;
}

/// What `panelmove` or `panelrotate` did: its label, ops and message.
struct Moved {
    label: String,
    ops: Vec<Op>,
    message: String,
}

fn move_item(doc: &Document, id: PanelItemId, before: PanelItem, by: [f64; 2], face: Option<Face>, plate: OnPlate) -> Result<Moved, CmdError> {
    let mut after = before.clone();
    after.face = face.unwrap_or(before.face);
    super::has_face(doc, before.enclosure, after.face)?;
    shift(&mut after.kind, by);
    match &mut after.kind {
        PanelItemKind::Rail { .. } | PanelItemKind::Trunking { .. } | PanelItemKind::CutOut { .. } | PanelItemKind::FittedPlate { .. } => {}
        PanelItemKind::Dimension { .. } => {
            return Err(CmdError::refused("A dimension follows what it measures; change its offset with `dimension`."));
        }
        PanelItemKind::Busbar { .. } => {
            return Err(CmdError::refused("A comb busbar follows its devices; move them, or change its ends with `panelbusbar`."));
        }
    }
    after.plate = match plate {
        None => plate_after(doc, before.plate, (before.face, middle(&before.kind)), (after.face, middle(&after.kind))),
        Some(None) => None,
        Some(Some(_)) if !before.stands_on_plates() => return Err(CmdError::refused(NOT_ON_PLATES)),
        Some(Some(p)) => Some(plate_there(doc, before.enclosure, after.face, p)?),
    };
    let mut ops = if before.is_fitted_plate() { carried_by(doc, id, by, after.face) } else { Vec::new() };
    if before.is_rail() {
        for f in on_rail(doc, id) {
            let place = PanelPlacement { face: after.face, at: shifted(f.place.at, by), ..f.place.clone() };
            ops.extend(place_op(doc, &f, place));
        }
    }
    let cp = doc.enclosures().get(&before.enclosure).map_or_else(String::new, |e| code(doc, e));
    let name = super::items::item_name(doc, id, &before);
    let carried = ops.len();
    let stayed = by == [0.0, 0.0] && before.face == after.face;
    let now = change_words(doc, before.plate, after.plate);
    let with = match OnThePlate::of(doc, id).words(doc) {
        Some(w) => format!(" with {w}"),
        None if carried > 0 => format!(" with {carried} device{}", if carried == 1 { "" } else { "s" }),
        None => String::new(),
    };
    ops.push(Op::ModifyPanelItem { id, before, after });
    if stayed && !now.is_empty() {
        let message = format!("The {name} on {cp} is{}.", now.trim_start_matches(','));
        return Ok(Moved { label: format!("Fitted plate of {name} on {cp}"), ops, message });
    }
    Ok(Moved { label: format!("Move {name} on {cp}"), ops, message: format!("Moved the {name} on {cp}{with}{now}.") })
}

/// The devices and items a move of several names, without those another of them carries.
struct Together {
    devices: Vec<(Footprint, EnclosureId)>,
    items: Vec<(PanelItemId, PanelItem)>,
}

impl Together {
    fn of(doc: &Document, p: &PanelMoveParams) -> Result<Self, CmdError> {
        let mut named = vec![subject(doc, p.device.as_deref(), p.item)?];
        for d in &p.devices {
            named.push(subject(doc, Some(d), None)?);
        }
        for id in &p.items {
            named.push(subject(doc, None, Some(*id))?);
        }
        let (mut devices, mut items) = (BTreeMap::new(), BTreeMap::new());
        for (n, one) in named.into_iter().enumerate() {
            match one {
                Subjected::Footprint(f, e) => {
                    devices.entry(f.device).or_insert((f, e));
                }
                // One of these named first is refused by its own move; among others it follows what it is on.
                Subjected::Item(_, it) if n > 0 && matches!(it.kind, PanelItemKind::Dimension { .. } | PanelItemKind::Busbar { .. }) => {}
                Subjected::Item(id, it) => {
                    items.entry(id).or_insert(*it);
                }
            }
        }
        let rides = |on: Option<PanelItemId>| on.is_some_and(|id| items.contains_key(&id));
        let rail_rides = |rail: Option<PanelItemId>| rides(rail.and_then(|r| doc.panel_items().get(&r)?.plate));
        devices.retain(|_, (f, _)| !(rides(f.place.rail) || rides(f.place.plate) || rail_rides(f.place.rail)));
        let carried: Vec<PanelItemId> = items.iter().filter(|(_, it)| rides(it.plate)).map(|(id, _)| *id).collect();
        items.retain(|id, _| !carried.contains(id));
        Ok(Self { devices: devices.into_values().collect(), items: items.into_iter().collect() })
    }

    /// `-K01, -K02 and 3 more`.
    fn words(&self, doc: &Document) -> String {
        /// As many as are named.
        const NAMED: usize = 3;
        let devices = self.devices.iter().map(|(f, _)| tag(doc, f.device));
        let mut names: Vec<String> = devices.chain(self.items.iter().map(|(id, it)| super::items::item_name(doc, *id, it))).take(NAMED).collect();
        let all = self.devices.len() + self.items.len();
        if all > NAMED {
            return format!("{} and {} more", names.join(", "), all - NAMED);
        }
        match (names.pop(), names.is_empty()) {
            (Some(last), false) => format!("{} and {last}", names.join(", ")),
            (last, _) => last.unwrap_or_default(),
        }
    }
}

/// Moves several things as far, each landing as it would by itself.
fn move_together(p: &PanelMoveParams, cx: &mut Cx<'_>, mode: &Mode) -> Result<Outcome<PanelMoveReply>, CmdError> {
    let doc = cx.doc;
    if p.plate.is_some() {
        return Err(CmdError::refused("`plate` is for one thing: put them on the fitted plate one at a time."));
    }
    let all = Together::of(doc, p)?;
    let faces: BTreeSet<Face> = all.devices.iter().map(|(f, _)| f.place.face).chain(all.items.iter().map(|(_, it)| it.face)).collect();
    if p.face.is_some() && faces.len() > 1 {
        return Err(CmdError::refused("They are on different sides: move them to another side one side at a time."));
    }
    let first = all.devices.first().map(|(_, e)| *e).or_else(|| all.items.first().map(|(_, it)| it.enclosure));
    let cp = first.and_then(|e| doc.enclosures().get(&e)).map_or_else(String::new, |e| code(doc, e));
    let named = all.words(doc);
    let reply = |changed, message, proposed| PanelMoveReply {
        device: all.devices.first().map(|(f, _)| f.device),
        item: all.items.first().filter(|_| all.devices.is_empty()).map(|(id, _)| *id),
        changed,
        message,
        proposed,
    };
    if p.by == [0.0, 0.0] && p.face.is_none_or(|face| faces.contains(&face)) {
        return Ok(Outcome::answer(reply(false, format!("{named} are already there."), None)));
    }
    let mut ops = Vec::new();
    for (id, before) in &all.items {
        ops.extend(move_item(doc, *id, before.clone(), p.by, p.face, None)?.ops);
    }
    let mut message = format!("Moved {named} on {cp}.");
    let mut planned = Planned::default();
    for (f, e) in &all.devices {
        super::has_face(doc, *e, p.face.unwrap_or(f.place.face))?;
        let mut place = landing(doc, *e, f, p.by, p.face);
        if place.rail.is_some_and(|r| all.items.iter().any(|(id, _)| *id == r)) {
            // That rail goes away from under it.
            place = PanelPlacement { at: shifted(doc.middle_of(f.device, &f.place), p.by), rail: None, ..place };
        }
        ops.extend(place_op(doc, f, place));
        let enc = doc.enclosures().get(e).ok_or(CmdError::NotFound(Noun::Object))?;
        let page = doc.representations().get(&f.rep).map(|r| r.page).ok_or(CmdError::NotFound(Noun::Object))?;
        let own = propose(doc, &ops, cx.ids, f.device, page, enc, mode)?;
        ops.extend(own.ops.iter().cloned());
        message = with_proposal(doc, message, f.device, enc, &own);
        planned.set.extend(own.set);
        planned.conflicts.extend(own.conflicts);
        planned.moved += own.moved;
    }
    let proposed = Some(proposals::reply(doc, &planned));
    if ops.is_empty() {
        return Ok(Outcome::answer(reply(false, format!("{named} are already there."), proposed)));
    }
    Ok(Outcome::edit(format!("Move {named} on {cp}"), ops, reply(true, message, proposed)).echo_message())
}

impl Generic for PanelMoveCmd {
    const TITLE: &'static str = "Panel Move";

    fn run(p: PanelMoveParams, cx: &mut Cx<'_>) -> Result<Outcome<PanelMoveReply>, CmdError> {
        let doc = cx.doc;
        let mode = Mode::of(p.location.as_deref(), Aspect::Location)?;
        if !(p.devices.is_empty() && p.items.is_empty()) {
            return move_together(&p, cx, &mode);
        }
        match subject(doc, p.device.as_deref(), p.item)? {
            Subjected::Item(id, before) => {
                let before = *before;
                let m = move_item(doc, id, before, p.by, p.face, p.plate)?;
                let reply = item_reply(id, m.message);
                Ok(Outcome::edit(m.label, m.ops, reply).echo_message())
            }
            Subjected::Footprint(f, e) => {
                let enc = doc.enclosures().get(&e).ok_or(CmdError::NotFound(Noun::Object))?;
                super::has_face(doc, e, p.face.unwrap_or(f.place.face))?;
                let place = on_named_plate(doc, e, f.device, landing(doc, e, &f, p.by, p.face), p.plate)?;
                let now = change_words(doc, f.place.plate, place.plate);
                let page = doc.representations().get(&f.rep).map(|r| r.page).ok_or(CmdError::NotFound(Noun::Object))?;
                let face = place.face;
                let mut ops: Vec<Op> = place_op(doc, &f, place).into_iter().collect();
                let planned = propose(doc, &ops, cx.ids, f.device, page, enc, &mode)?;
                ops.extend(planned.ops.iter().cloned());
                let t = tag(doc, f.device);
                let head = if p.by == [0.0, 0.0] && face == f.place.face && !now.is_empty() {
                    format!("{t} is{}.", now.trim_start_matches(','))
                } else {
                    format!("Moved {t} on {} {}{now}.", code(doc, enc), face.name())
                };
                let message = with_proposal(doc, head, f.device, enc, &planned);
                let proposed = Some(proposals::reply(doc, &planned));
                if ops.is_empty() {
                    let message = format!("{t} is already there.");
                    return Ok(Outcome::answer(PanelMoveReply { device: Some(f.device), item: None, changed: false, message, proposed }));
                }
                let reply = PanelMoveReply { device: Some(f.device), item: None, changed: true, message, proposed };
                Ok(Outcome::edit(format!("Move {t} on {}", code(doc, enc)), ops, reply).echo_message())
            }
        }
    }
}

/// Turns a footprint 90° anticlockwise about its centre, or a rail or trunking run about its start (`{device |
/// item}`). A rail carries its footprints. One transaction.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct PanelRotateParams {
    /// The device whose footprint turns: a tag or an ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    /// The rail or trunking run that turns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<PanelItemId>,
}

/// `panelrotate`: turns a footprint or a run.
pub enum PanelRotateCmd {}
impl Request for PanelRotateCmd {
    const ID: &'static str = "panelrotate";
    type Params = PanelRotateParams;
    type Reply = PanelMoveReply;
}

/// `p` turned a quarter anticlockwise about `o`.
fn turned(p: FacePt, o: FacePt) -> FacePt {
    let (dx, dy) = (p.x.0 - o.x.0, p.y.0 - o.y.0);
    FacePt::new(o.x.0 - dy, o.y.0 + dx)
}

fn other(axis: Axis) -> Axis {
    match axis {
        Axis::Horizontal => Axis::Vertical,
        Axis::Vertical => Axis::Horizontal,
    }
}

impl Generic for PanelRotateCmd {
    const TITLE: &'static str = "Panel Rotate";

    fn run(p: PanelRotateParams, cx: &mut Cx<'_>) -> Result<Outcome<PanelMoveReply>, CmdError> {
        let doc = cx.doc;
        match subject(doc, p.device.as_deref(), p.item)? {
            Subjected::Footprint(f, e) => {
                let mut place = PanelPlacement { at: doc.middle_of(f.device, &f.place), turn: f.place.turn.next(), ..f.place.clone() };
                place.at = doc.clip_of(f.device, &place);
                let ops: Vec<Op> = place_op(doc, &f, place).into_iter().collect();
                let cp = doc.enclosures().get(&e).map_or_else(String::new, |x| code(doc, x));
                let t = tag(doc, f.device);
                let reply =
                    PanelMoveReply { device: Some(f.device), item: None, changed: true, message: format!("Turned {t} on {cp}."), proposed: None };
                Ok(Outcome::edit(format!("Turn {t} on {cp}"), ops, reply).echo_message())
            }
            Subjected::Item(id, before) => {
                let before = *before;
                let mut after = before.clone();
                let origin = match &mut after.kind {
                    PanelItemKind::Rail { from, axis, length, .. } | PanelItemKind::Trunking { from, axis, length, .. } => {
                        // The run turns a quarter anticlockwise about its start, as its devices do. A run is
                        // drawn from `from` in the positive direction, so a vertical run turned horizontal
                        // starts at its turned far end.
                        let origin = *from;
                        if *axis == Axis::Vertical {
                            *from = FacePt::new(from.x.0 - length.0, from.y.0);
                        }
                        *axis = other(*axis);
                        origin
                    }
                    _ => return Err(CmdError::refused("Only a rail or a trunking run turns.")),
                };
                after.plate = plate_after(doc, before.plate, (before.face, middle(&before.kind)), (after.face, middle(&after.kind)));
                let mut ops = Vec::new();
                if before.is_rail() {
                    for f in on_rail(doc, id) {
                        let place =
                            PanelPlacement { at: turned(doc.clip_of(f.device, &f.place), origin), turn: f.place.turn.next(), ..f.place.clone() };
                        ops.extend(place_op(doc, &f, place));
                    }
                }
                let cp = doc.enclosures().get(&before.enclosure).map_or_else(String::new, |x| code(doc, x));
                let name = super::items::item_name(doc, id, &before);
                let now = change_words(doc, before.plate, after.plate);
                ops.push(Op::ModifyPanelItem { id, before, after });
                let reply = item_reply(id, format!("Turned the {name} on {cp}{now}."));
                Ok(Outcome::edit(format!("Turn {name} on {cp}"), ops, reply).echo_message())
            }
        }
    }
}

/// Takes a device off the panel: its footprint goes; its location stays (`{device}`). One transaction.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveFootprintParams {
    /// The device: a tag or an ID.
    pub device: String,
}

/// `removefootprint`: takes a device off the panel.
pub enum RemoveFootprintCmd {}
impl Request for RemoveFootprintCmd {
    const ID: &'static str = "removefootprint";
    type Params = RemoveFootprintParams;
    type Reply = FootprintReply;
}

impl Generic for RemoveFootprintCmd {
    const TITLE: &'static str = "Remove from Panel";

    fn run(p: RemoveFootprintParams, cx: &mut Cx<'_>) -> Result<Outcome<FootprintReply>, CmdError> {
        let doc = cx.doc;
        let d = device_of(doc, &p.device)?;
        let t = tag(doc, d);
        let f = footprint_of(doc, d).ok_or_else(|| CmdError::refused(format!("{t} is not on the panel.")))?;
        let rep = doc.representations().get(&f.rep).cloned().ok_or(CmdError::NotFound(Noun::Object))?;
        let reply = FootprintReply {
            device: d,
            footprint: None,
            changed: true,
            message: format!("Took {t} off the panel."),
            proposed: ProposalReply::default(),
        };
        Ok(Outcome::edit(format!("Remove {t} from panel"), vec![Op::UnlinkRepresentation { id: f.rep, rep }], reply).echo_message())
    }
}

/// Closes up the footprints on a rail: the one nearest the rail's start butts against the start, each next one
/// against the one before it (`{item}`). One transaction.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CloseUpParams {
    /// The rail.
    pub item: PanelItemId,
}

/// `closeup`: butts the footprints on a rail.
pub enum CloseUpCmd {}
impl Request for CloseUpCmd {
    const ID: &'static str = "closeup";
    type Params = CloseUpParams;
    type Reply = PanelMoveReply;
}

/// The ops that butt the footprints on rail `rail` against its start and each other, nearest its start first.
///
/// # Errors
/// No such item, or an item that is not a rail.
pub fn plan_close_up(doc: &Document, rail: PanelItemId) -> Result<Vec<Op>, CmdError> {
    let it = doc.panel_items().get(&rail).ok_or(CmdError::NotFound(Noun::Object))?;
    let PanelItemKind::Rail { axis, .. } = it.kind else { return Err(CmdError::refused("Only a rail closes up.")) };
    let mut on: Vec<(Footprint, crate::panel::geometry::Rect)> = on_rail(doc, rail)
        .into_iter()
        .map(|f| {
            let area = crate::panel::footprint_area(doc, &f);
            (f, area)
        })
        .collect();
    on.sort_by(|a, b| a.1.along(axis).0.total_cmp(&b.1.along(axis).0));
    let mut ops = Vec::new();
    let mut end: Option<f64> = item_rect(&it.kind).map(|r| r.along(axis).0);
    for (f, r) in on {
        let (lo, hi) = r.along(axis);
        let shift = end.map_or(0.0, |e| e - lo);
        end = Some(hi + shift);
        let at = match axis {
            Axis::Horizontal => FacePt::new(f.place.at.x.0 + shift, f.place.at.y.0),
            Axis::Vertical => FacePt::new(f.place.at.x.0, f.place.at.y.0 + shift),
        };
        ops.extend(place_op(doc, &f, PanelPlacement { at, ..f.place.clone() }));
    }
    Ok(ops)
}

impl Generic for CloseUpCmd {
    const TITLE: &'static str = "Close Up";

    fn run(p: CloseUpParams, cx: &mut Cx<'_>) -> Result<Outcome<PanelMoveReply>, CmdError> {
        let doc = cx.doc;
        let ops = plan_close_up(doc, p.item)?;
        let it = doc.panel_items().get(&p.item).ok_or(CmdError::NotFound(Noun::Object))?;
        let cp = doc.enclosures().get(&it.enclosure).map_or_else(String::new, |e| code(doc, e));
        let name = super::items::item_name(doc, p.item, it);
        if ops.is_empty() {
            return Ok(Outcome::answer(PanelMoveReply {
                device: None,
                item: Some(p.item),
                changed: false,
                message: format!("The {name} on {cp} is already closed up."),
                proposed: None,
            }));
        }
        Ok(Outcome::edit(format!("Close up {name} on {cp}"), ops, item_reply(p.item, format!("Closed up the {name} on {cp}."))).echo_message())
    }
}
