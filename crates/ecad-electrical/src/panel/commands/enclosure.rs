//! `enclosure`: makes or changes the enclosure of a location.
//!
//! # Semantics
//! - A new enclosure takes the standard's outer size (`panel.enclosure.size`), a plate that is the plate
//!   margin (`panel.plate.margin`) smaller on each side, and a door of the outer width and height.
//! - Changing the outer size moves a plate or door that still has its size from the old outer size to the
//!   new one's; a plate or door typed otherwise stays. Nothing placed moves: what ends up off a face is
//!   listed by Checks.
//! - A change after which a page's views no longer fit its drawing area at its scale steps the
//!   page down to the first scale at which they do, in the same transaction, and says so. A change that makes
//!   them smaller keeps the page's scale.
//! - Its heat conditions (installation, ambient, inside limit, heat transfer, heater minimums, other loads) are kept
//!   while any is typed; clearing the last leaves the enclosure with none, following the project's `power`
//!   defaults.

use crate::reports::commands::parts::web_address;
use ecad_model::geometry::units::{Celsius, Watts};
use ecad_model::objects::devices::IpCode;
use ecad_model::objects::panel::{Size2, Size3};
use ecad_model::objects::parts::PartLine;
use ecad_model::objects::parts::{DATASHEET, LINK};
use ecad_model::objects::power::{EnclosureHeat, HeatTransfer, HeaterNeed, MAX_LOAD_WORDS, OtherLoad, SideFit, Stand};
use ecad_model::{Document, Enclosure, EnclosureId, LocationId, Op, PageId, PageKind, Word};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::{TextOrNumber, nullable};
use crate::commands::request::{Reply, Request};
use crate::commands::run::{Cx, Generic, Outcome};
use crate::error::CmdError;

/// The refusal of an outer size that does not read.
pub const ENCLOSURE_SIZE_WORDS: &str = "An enclosure's size is width x height x depth in mm, e.g. 600x800x250.";
/// The refusal of a plate or door size that does not read.
pub const FACE_SIZE_WORDS: &str = "A plate or door size is width x height in mm, e.g. 530x730.";
/// The refusal of a plate to door that does not read.
pub const ROOM_WORDS: &str = "Plate to door is one length in mm, e.g. 180: from the front of the plate to the shut door.";
/// The refusal of an IP rating that does not read.
pub const IP_WORDS: &str = "An IP rating is IP and two numerals, e.g. IP65; X stands for one not given (IPX4).";

/// Makes the enclosure of a location, or changes it (`{location, size?, plate?, door?, room?, ip_rating?, manufacturer_part_no?,
/// manufacturer?, supplier?, supplier_part_no?, description?, pack_size?, on_bom?}`). A new enclosure takes the standard's size, a plate the plate margin smaller
/// each side and a door of its outer width and height. One transaction.
///
/// Sizes are typed like `600x800x250` (outer) and `530x730` (plate, door); `door: "none"` takes the door away. `room` is the plate to the shut door in mm; null clears it. `ip_rating` is its degree of protection (`IP65`); null clears it.
/// An empty part field clears it. Its heat conditions: `installation` (`wall`, `free_standing`), `left` and
/// `right` (`free`, `against`), `ambient` and `inside_limit` in °C, `transfer` (a heat-transfer entry by name
/// or ID, or `"11.9 W/K"` for the whole enclosure), `heater` (`{"min_ambient": -10, "min_inside": 5}`) and
/// `other_loads`, heat of what is no device (`[{"what": "Modem", "heat_loss": 40}]`, all of them each time);
/// null clears a value. Temperatures are -60 to 120 °C.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct EnclosureParams {
    /// The location, by its tag (`+CP1`).
    pub location: String,
    /// The outer size, width x height x depth in mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    /// The mounting plate, width x height in mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plate: Option<String>,
    /// The door, width x height in mm, or `none`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub door: Option<String>,
    /// Plate to door: from the front of the plate to the shut door in mm, by the enclosure's datasheet; null clears it. With none
    /// typed, nothing on the plate is judged against the door.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub room: Option<Option<TextOrNumber>>,
    /// Its IP rating, by its datasheet: `IP65`, `IPX4`; null or empty clears it. No check goes by it.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub ip_rating: Option<Option<String>>,
    /// The enclosure's part number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer_part_no: Option<String>,
    /// Its manufacturer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<String>,
    /// Who it is bought from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supplier: Option<String>,
    /// Its supplier part number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supplier_part_no: Option<String>,
    /// Its part in words, as the BOM lists it; with none the BOM says its size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The web address of the manufacturer's page or document about it, http:// or https:// (empty clears it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub datasheet: Option<String>,
    /// The web address of the company's own place for it, http:// or https:// (empty clears it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// The sizes it is sold in, `10` or `1, 5, 10`; null or empty clears them.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub pack_size: Option<Option<TextOrNumber>>,
    /// Where the BOM lists it: `listed`, `consumables` or `left_out` (null: with the parts).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub on_bom: Option<Option<ecad_model::objects::parts::OnBom>>,
    /// Its user fields.
    #[schemars(description = crate::user_fields::given_help("Its user fields"))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<crate::user_fields::Given>,
    /// How it stands: which of its back and floor lose heat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installation: Option<StandWord>,
    /// Whether its left side is in free air.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<SideWord>,
    /// Whether its right side is in free air.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right: Option<SideWord>,
    /// The air around it, °C; null follows the project default.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub ambient: Option<Option<f64>>,
    /// The warmest its inside air may be, °C; null follows the project default.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub inside_limit: Option<Option<f64>>,
    /// Its heat transfer: a heat-transfer entry by name or ID, or W/K for the whole enclosure (`11.9 W/K`);
    /// null chooses none.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub transfer: Option<Option<TextOrNumber>>,
    /// The coldest around it and the least its inside may fall to, when heated; null: not heated.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub heater: Option<Option<HeaterParams>>,
    /// Heat in it that no device of the project gives off, all of it: the list replaces the one it has; null or an empty one
    /// clears it.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub other_loads: Option<Option<Vec<OtherLoadParams>>>,
}

/// One load of an enclosure that is no device.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct OtherLoadParams {
    /// What it is, in a few words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub what: Option<String>,
    /// What it gives off, in watts: 0 to 10 000.
    pub heat_loss: f64,
}

/// How an enclosure stands.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StandWord {
    /// On a wall: its back loses no heat.
    Wall,
    /// On the floor: its floor loses no heat.
    FreeStanding,
}

/// Whether one side of an enclosure is in free air.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SideWord {
    /// In free air.
    Free,
    /// Against a neighbour or a wall: it loses no heat.
    Against,
}

/// What a heater must hold, °C.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct HeaterParams {
    /// The coldest the air around it gets.
    pub min_ambient: f64,
    /// The least its inside may fall to.
    pub min_inside: f64,
}

/// The heat transfer `text` names: W/K typed (`11.9 W/K`), or a heat-transfer entry by name or ID.
///
/// # Errors
/// W/K that does not read; no entry of that name, or more than one.
pub fn transfer_named(doc: &Document, text: &str) -> Result<HeatTransfer, CmdError> {
    let t = text.trim();
    if t.to_lowercase().ends_with("w/k") {
        return ecad_model::objects::power::read_quantity(t, "W/K")
            .map(HeatTransfer::Typed)
            .ok_or_else(|| CmdError::refused(format!("transfer: {t:?} is not a number of W/K.")));
    }
    let cat = &crate::styles::heattransfer::CATALOGUE;
    if let Some(id) = ecad_model::StyleRef::parse(t).filter(|id| ecad_model::registry::styles::exists(doc, cat, id)) {
        return Ok(HeatTransfer::Entry(id));
    }
    match ecad_model::registry::styles::called(doc, cat, t).as_slice() {
        [id] => Ok(HeatTransfer::Entry(id.clone())),
        [] => Err(CmdError::not_found(
            "heat-transfer entry",
            format!("No heat-transfer entry {t:?}. Add it in Settings ▸ Panel and power, or give W/K (11.9 W/K)."),
        )),
        _ => Err(CmdError::refused(format!("More than one heat-transfer entry is called {t:?}: give its ID."))),
    }
}

/// `e` with the heat conditions of `p` applied.
fn with_heat(doc: &Document, e: &mut Enclosure, p: &EnclosureParams) -> Result<(), CmdError> {
    let mut h = e.heat.clone().unwrap_or_default();
    if let Some(s) = p.installation {
        h.installation.stand = match s {
            StandWord::Wall => Stand::Wall,
            StandWord::FreeStanding => Stand::FreeStanding,
        };
    }
    let side = |w: SideWord| match w {
        SideWord::Free => SideFit::Free,
        SideWord::Against => SideFit::Against,
    };
    if let Some(w) = p.left {
        h.installation.left = side(w);
    }
    if let Some(w) = p.right {
        h.installation.right = side(w);
    }
    if let Some(v) = p.ambient {
        h.ambient = v.map(Celsius);
    }
    if let Some(v) = p.inside_limit {
        h.inside_limit = v.map(Celsius);
    }
    if let Some(v) = &p.transfer {
        h.transfer = v.as_ref().map(|t| transfer_named(doc, &t.text())).transpose()?;
    }
    if let Some(v) = p.heater {
        h.heater = v.map(|x| HeaterNeed { min_ambient: Celsius(x.min_ambient), min_inside: Celsius(x.min_inside) });
    }
    if let Some(v) = &p.other_loads {
        let words = |w: &str| {
            let long = |_| CmdError::refused(format!("What an other load is, is one line of at most {MAX_LOAD_WORDS} characters."));
            w.parse().map_err(long)
        };
        let one = |l: &OtherLoadParams| {
            let what = l.what.as_deref().map(str::trim).filter(|w| !w.is_empty()).map(words).transpose()?;
            Ok(OtherLoad { what, heat_loss: Watts(l.heat_loss) })
        };
        h.other_loads = v.iter().flatten().map(one).collect::<Result<_, CmdError>>()?;
    }
    e.heat = (h != EnclosureHeat::default()).then_some(h);
    Ok(())
}

/// What `enclosure` answers.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct EnclosureReply {
    /// The enclosure.
    pub enclosure: EnclosureId,
    /// Whether anything changed.
    pub changed: bool,
    /// Its user fields that have a name or a value.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub user_fields: Vec<crate::user_fields::UserField>,
    /// What was done, in words.
    pub message: String,
}

impl Reply for EnclosureReply {}

/// `enclosure`: the enclosure of a location.
pub enum EnclosureCmd {}
impl Request for EnclosureCmd {
    const ID: &'static str = "enclosure";
    type Params = EnclosureParams;
    type Reply = EnclosureReply;
}

/// The location `code` names: its full designation, or its own tag where no other location has it.
pub fn location_of_code(doc: &Document, code: &str) -> Result<LocationId, CmdError> {
    let code = code.trim();
    use crate::locations::designations::{Aspect, lookup, raw};
    lookup(doc, Aspect::Location, code)?
        .and_then(|e| raw(&e.key))
        .map(LocationId)
        .ok_or_else(|| CmdError::not_found("location", format!("{code} is not in the project's location list.")))
}

/// The plate of an enclosure of outer size `size` with no plate of its own: the plate margin smaller each side.
pub fn default_plate(doc: &Document, size: Size3) -> Size2 {
    let m = crate::defaults::panel::plate_margin(doc);
    Size2::new((size.width.0 - 2.0 * m).max(1.0), (size.height.0 - 2.0 * m).max(1.0))
}

/// A new enclosure at `location`, of the standard's size.
pub fn new_enclosure(doc: &Document, location: LocationId) -> Enclosure {
    let size = crate::defaults::panel::enclosure_size(doc);
    Enclosure { door: Some(size.front()), ..Enclosure::new(location, size, default_plate(doc, size)) }
}

pub(crate) fn part_text<const N: usize>(v: &str) -> Result<Option<ecad_model::naming::text::Text<N>>, CmdError> {
    let v = v.trim();
    if v.is_empty() {
        return Ok(None);
    }
    v.parse().map(Some).map_err(|_| CmdError::refused(format!("A part field is one line of at most {N} characters.")))
}

/// The part fields a command gives, as typed (absent: kept; empty: cleared).
#[derive(Default)]
pub(crate) struct PartTyped<'a> {
    pub(crate) manufacturer_part_no: Option<&'a str>,
    pub(crate) manufacturer: Option<&'a str>,
    pub(crate) supplier: Option<&'a str>,
    pub(crate) supplier_part_no: Option<&'a str>,
    pub(crate) description: Option<&'a str>,
    pub(crate) datasheet: Option<&'a str>,
    pub(crate) link: Option<&'a str>,
    /// Where the BOM lists it; cleared: what the thing is says it.
    pub(crate) on_bom: Option<Option<ecad_model::objects::parts::OnBom>>,
    pub(crate) stock_length: Option<Option<&'a TextOrNumber>>,
}

/// `part` with the fields `typed` gives written.
pub(crate) fn set_part(part: &mut PartLine, typed: &PartTyped<'_>) -> Result<(), CmdError> {
    if let Some(v) = typed.manufacturer_part_no {
        part.manufacturer_part_no = part_text(v)?;
    }
    if let Some(v) = typed.manufacturer {
        part.manufacturer = part_text(v)?;
    }
    if let Some(v) = typed.supplier {
        part.supplier = part_text(v)?;
    }
    if let Some(v) = typed.supplier_part_no {
        part.supplier_part_no = part_text(v)?;
    }
    if let Some(v) = typed.description {
        part.description = part_text(v)?;
    }
    if let Some(v) = typed.datasheet {
        part.datasheet = web_address(DATASHEET, Some(v))?;
    }
    if let Some(v) = typed.link {
        part.link = web_address(LINK, Some(v))?;
    }
    if let Some(v) = typed.on_bom {
        part.on_bom = v;
    }
    if let Some(v) = typed.stock_length {
        let text = v.map(TextOrNumber::text).filter(|t| !t.trim().is_empty());
        let length = text.map(|t| crate::reports::bom::parse_stock_length(&t)).transpose()?;
        part.stock_length = length.map(|l| ecad_model::objects::loose_part::Qty(l.0));
    }
    Ok(())
}

/// The op of `enclosure` on `doc` (none when nothing changes) and the enclosure's id.
///
/// # Errors
/// A location not in the list; a size that does not read or is not well formed.
pub fn plan_enclosure(doc: &Document, ids: &mut ecad_model::IdAllocator, p: &EnclosureParams) -> Result<(EnclosureId, Option<Op>), CmdError> {
    let location = location_of_code(doc, &p.location)?;
    let existing = crate::panel::enclosure_at(doc, location);
    let before = existing.and_then(|id| doc.enclosures().get(&id).cloned());
    let mut e = before.clone().unwrap_or_else(|| new_enclosure(doc, location));
    if let Some(s) = &p.size {
        let size = Size3::read(s).ok_or_else(|| CmdError::refused(ENCLOSURE_SIZE_WORDS))?;
        if e.plate == default_plate(doc, e.size) {
            e.plate = default_plate(doc, size);
        }
        if e.door == Some(e.size.front()) {
            e.door = Some(size.front());
        }
        e.size = size;
    }
    if let Some(s) = &p.plate {
        e.plate = Size2::read(s).ok_or_else(|| CmdError::refused(FACE_SIZE_WORDS))?;
    }
    if let Some(s) = &p.door {
        e.door = if s.trim().eq_ignore_ascii_case("none") { None } else { Some(Size2::read(s).ok_or_else(|| CmdError::refused(FACE_SIZE_WORDS))?) };
    }
    if let Some(v) = &p.room {
        let text = v.as_ref().map(TextOrNumber::text).filter(|t| !t.trim().is_empty());
        let read = |t: String| ecad_model::objects::panel::read_mm(&t, 1).and_then(|v| v.first().copied()).ok_or(CmdError::refused(ROOM_WORDS));
        e.room = text.map(read).transpose()?.map(ecad_model::geometry::units::Mm);
    }
    if let Some(v) = &p.ip_rating {
        let text = v.as_deref().map(str::trim).filter(|t| !t.is_empty());
        e.ip_rating = text.map(|t| IpCode::parse(t).ok_or(CmdError::refused(IP_WORDS))).transpose()?;
    }
    let typed = PartTyped {
        manufacturer_part_no: p.manufacturer_part_no.as_deref(),
        manufacturer: p.manufacturer.as_deref(),
        supplier: p.supplier.as_deref(),
        supplier_part_no: p.supplier_part_no.as_deref(),
        description: p.description.as_deref(),
        datasheet: p.datasheet.as_deref(),
        link: p.link.as_deref(),
        on_bom: p.on_bom,
        ..PartTyped::default()
    };
    set_part(&mut e.part, &typed)?;
    if let Some(given) = &p.user {
        crate::user_fields::set_all(doc, ecad_model::objects::fields::Object::PanelPart, &mut e.user, given)?;
    }
    if let Some(v) = &p.pack_size {
        let text = v.as_ref().map(TextOrNumber::text).unwrap_or_default();
        e.part.pack_size = crate::reports::bom::parse_packs(&text)?;
    }
    with_heat(doc, &mut e, p)?;
    if let Some(why) = e.problem() {
        return Err(CmdError::refused(format!("The enclosure cannot be so: {why}.")));
    }
    Ok(match (existing, before) {
        (Some(id), Some(before)) => (id, (before != e).then_some(Op::ModifyEnclosure { id, before, after: e })),
        _ => {
            let id: EnclosureId = ids.fresh();
            (id, Some(Op::CreateEnclosure { id, enclosure: e }))
        }
    })
}

impl Generic for EnclosureCmd {
    const TITLE: &'static str = "Enclosure";

    fn run(p: EnclosureParams, cx: &mut Cx<'_>) -> Result<Outcome<EnclosureReply>, CmdError> {
        let (enclosure, op) = plan_enclosure(cx.doc, cx.ids, &p)?;
        let code = p.location.trim().to_string();
        let Some(op) = op else {
            let message = format!("{code}'s enclosure is already so.");
            return Ok(Outcome::answer(EnclosureReply { enclosure, changed: false, user_fields: user_fields(cx.doc, enclosure), message }));
        };
        let (label, message) = match &op {
            Op::CreateEnclosure { enclosure: e, .. } => (
                format!("Add enclosure {code}"),
                format!("Added {code}'s enclosure, {}.", crate::panel::enclosure_description(e).english().to_lowercase()),
            ),
            _ => (format!("Change enclosure {code}"), format!("Changed {code}'s enclosure.")),
        };
        let mut ops = vec![op];
        let message = match &ops[0] {
            Op::ModifyEnclosure { id, after, .. } => {
                let mut message = message;
                for (page, said) in step_scales(cx.doc, *id, after) {
                    message = format!("{message} {said}");
                    ops.push(page);
                }
                message
            }
            _ => message,
        };
        let answer = move |doc: &Document| EnclosureReply { enclosure, changed: true, user_fields: user_fields(doc, enclosure), message };
        Ok(Outcome::edit_then(label, ops, answer).echo_message())
    }
}

/// The user fields `enclosure` answers.
fn user_fields(doc: &Document, id: EnclosureId) -> Vec<crate::user_fields::UserField> {
    doc.enclosures().get(&id).map(|e| crate::user_fields::rows(doc, ecad_model::objects::fields::Object::PanelPart, &e.user)).unwrap_or_default()
}

/// The layout pages of enclosure `id` that show whole faces and on which `after` no longer fits, each at the first scale at which it
/// does, with what is said of it.
fn step_scales(doc: &Document, id: EnclosureId, after: &Enclosure) -> Vec<(Op, String)> {
    use crate::panel::layout::{layout, scale_that_fits};
    let book = ecad_model::document::book::Book::of(doc);
    let stepped = |page: PageId| {
        let before = doc.pages().get(&page)?.clone();
        let PageKind::PanelLayout { enclosure, view, .. } = before.kind else { return None };
        if view.views().is_none() || layout(doc, page, after)?.fits {
            return None;
        }
        let scale = scale_that_fits(doc, page, after, view)?;
        let changed = ecad_model::Page { kind: PageKind::PanelLayout { enclosure, scale, view }, ..before.clone() };
        let said = if view.is_overview() {
            format!("Its layout page is now at {} so it fits.", scale.word())
        } else {
            format!("Page {} is now at {} so it fits.", book.number(doc, page), scale.word())
        };
        (changed != before).then_some((Op::ModifyPage { id: page, before, after: changed }, said))
    };
    crate::panel::pages_of(doc, id).filter_map(stepped).collect()
}
