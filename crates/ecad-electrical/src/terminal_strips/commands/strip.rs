//! `strippart` and `strip`: a strip's part slots and its own settings (the terminals it offers, its jumper bar length and
//! marker card size), on a strip or as the project's default. The slots are [`crate::terminal_strips::parts`]; each
//! command is generic ([`crate::commands::run`]).

use crate::commands::input::TextOrNumber;
use crate::reports::commands::parts::web_address;
use ecad_model::naming::text::Text;
use ecad_model::objects::devices::{BAR_LENGTHS, CARD_SIZES, TerminalStrip};
use ecad_model::objects::fields::FieldId;
use ecad_model::objects::loose_part::Qty;
use ecad_model::objects::parts::PartLine;
use ecad_model::objects::parts::{DATASHEET, LINK};
use ecad_model::{DeviceId, Document, Op};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::nullable;
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::terminal_strips::parts::{self, Owner, Slot};

/// Sets what one of a strip's things is bought as: an accessory (end stop, end plate, PE end plate, partition, marker,
/// strip label, jumper), a terminal type, or one jumper bar's own part; on a strip, or as the project's default for
/// every strip (`project: true`). Each field given replaces the own one (null clears it); a blank field takes the
/// default's, field by field. `clear: true` clears the whole own line first. Feed-through's part is the strip's main
/// part. One transaction.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StrippartParams {
    /// The strip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strip: Option<DeviceId>,
    /// The project's default for every strip, in place of a strip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<bool>,
    /// The accessory (end_stop, end_plate, end_plate_pe, partition, marker, strip_label, jumper_bar, test_plug,
    /// shield_clamp, or custom: and its name) or terminal type (PE, x2, x3, …).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
    /// A jumper bar's number, for that bar's own part (over the strip's jumper part).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jumper_bar: Option<u32>,
    /// A terminal's position label, for that one terminal's own part (over its type's part).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    /// The manufacturer (null: none of its own).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<Option<String>>,
    /// The manufacturer's part number.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub manufacturer_part_no: Option<Option<String>>,
    /// The supplier.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub supplier: Option<Option<String>>,
    /// The supplier's part number.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub supplier_part_no: Option<Option<String>>,
    /// What it is, in words.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub description: Option<Option<String>>,
    /// The web address of the manufacturer's page or document about it, http:// or https:// (null: none of its own).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub datasheet: Option<Option<String>>,
    /// The web address of the company's own place for it, http:// or https:// (null: none of its own).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub link: Option<Option<String>>,
    /// How many of it each terminal, accessory, marker card or bar takes, 1 when none is given (null: none of its own).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub qty: Option<Option<TextOrNumber>>,
    /// The sizes it is sold in, `10` or `1, 5, 10` (null: none of its own).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub pack_size: Option<Option<String>>,
    /// Where the BOM lists it (null: as its default says, else with the parts).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub on_bom: Option<Option<ecad_model::objects::parts::OnBom>>,
    /// The sizes of wire a terminal's clamp takes, `0.14-4`, `26-12 AWG` or both with a comma between (null: none of its own).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub wire_sizes: Option<Option<String>>,
    /// Clear the whole own line before the fields given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clear: Option<bool>,
}

impl StrippartParams {
    /// The slot it names.
    fn slot(&self, doc: &Document) -> Result<Slot<'_>, CmdError> {
        Slot::read(doc, self.item.as_deref(), self.jumper_bar, self.at.as_deref())
    }
}

/// `strippart`'s answer: the slot's line as the BOM reads it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StrippartReply {
    /// The strip (none: the project's default).
    pub strip: Option<DeviceId>,
    /// The slot, in words.
    pub item: String,
    pub manufacturer: Option<String>,
    pub manufacturer_part_no: Option<String>,
    pub supplier: Option<String>,
    pub supplier_part_no: Option<String>,
    pub description: Option<String>,
    /// The web address of the manufacturer's page or document about it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub datasheet: Option<String>,
    /// The web address of the company's own place for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// How many of it each terminal, accessory, marker card or bar takes, when that was chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qty: Option<String>,
    /// The sizes it is sold in.
    pub pack_size: Option<String>,
    /// Where the BOM lists it, when that was chosen.
    pub on_bom: Option<ecad_model::objects::parts::OnBom>,
    /// The sizes of wire a terminal's clamp takes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire_sizes: Option<String>,
    /// The fields taken from the default (the project's; a jumper bar's: the strip's jumper part; a terminal's: its type's).
    pub inherited: Vec<String>,
    pub changed: bool,
    /// What to tell the person.
    pub message: String,
}
impl Reply for StrippartReply {}

/// `strippart`: what a strip's accessory, terminal type, jumper bar or one terminal is bought as.
pub enum Strippart {}
impl Request for Strippart {
    const ID: &'static str = "strippart";
    type Params = StrippartParams;
    type Reply = StrippartReply;
}

/// The strip a call names, or the project.
fn owner_of(doc: &Document, strip: Option<DeviceId>, project: Option<bool>) -> Result<Owner, CmdError> {
    match (strip, project.unwrap_or(false)) {
        (Some(_), true) => Err(CmdError::input("Give `strip` or `project: true`, not both.")),
        (None, false) => Err(CmdError::input("`strip` (hex id) or `project: true` is required.")),
        (None, true) => Ok(Owner::Project),
        (Some(c), false) => {
            if !doc.devices().contains_key(&c) {
                return Err(CmdError::NotFound(ecad_model::Noun::Strip));
            }
            if crate::terminal_strips::strip_of(doc, c).is_none() {
                return Err(CmdError::refused(format!("{} is not a terminal strip.", crate::devices::tags::tag_words(doc, c))));
            }
            Ok(Owner::Strip(c))
        }
    }
}

/// `who`: `-X01` or `The project`.
fn owner_words(doc: &Document, o: Owner) -> String {
    match o {
        Owner::Strip(c) => crate::devices::tags::tag_words(doc, c),
        Owner::Project => "The project".into(),
    }
}

/// One text field: `None` kept, `Some(None)` cleared, `Some(Some)` set.
fn text<const N: usize>(field: &str, v: Option<Option<String>>, now: Option<Text<N>>) -> Result<Option<Text<N>>, CmdError> {
    match v {
        None => Ok(now),
        Some(None) => Ok(None),
        Some(Some(t)) if t.trim().is_empty() => Ok(None),
        Some(Some(t)) => t
            .trim()
            .parse::<Text<N>>()
            .map(Some)
            .map_err(|_| CmdError::refused(format!("The {field} can be at most {N} characters, with no control characters."))),
    }
}

/// The own line `p` makes of `own`.
pub(super) fn edited(p: &StrippartParams, own: PartLine) -> Result<PartLine, CmdError> {
    let mut line = if p.clear.unwrap_or(false) { PartLine::default() } else { own };
    line.manufacturer = text(FieldId::StripMaker.label(), p.manufacturer.clone(), line.manufacturer)?;
    line.manufacturer_part_no = text(FieldId::StripNumber.label(), p.manufacturer_part_no.clone(), line.manufacturer_part_no)?;
    line.supplier = text(FieldId::StripSupplier.label(), p.supplier.clone(), line.supplier)?;
    line.supplier_part_no = text(FieldId::StripOrderCode.label(), p.supplier_part_no.clone(), line.supplier_part_no)?;
    line.description = text("description", p.description.clone(), line.description)?;
    if let Some(v) = &p.datasheet {
        line.datasheet = web_address(DATASHEET, v.as_deref())?;
    }
    if let Some(v) = &p.link {
        line.link = web_address(LINK, v.as_deref())?;
    }
    if let Some(v) = &p.qty {
        let typed = v.as_ref().map(TextOrNumber::text).filter(|t| !t.trim().is_empty());
        line.qty = typed.map(|t| crate::reports::bom::parse_qty(&t, false)).transpose()?.map(|q| Qty(q.0));
    }
    if let Some(v) = &p.pack_size {
        line.pack_size = crate::reports::bom::parse_packs(v.as_deref().unwrap_or_default())?;
    }
    if let Some(v) = p.on_bom {
        line.on_bom = v;
    }
    if let Some(v) = &p.wire_sizes {
        line.wire_sizes = crate::reports::bom::parse_wire_sizes(v.as_deref().unwrap_or_default())?;
    }
    Ok(line)
}

/// The reply's line and inherited fields, read in `doc`.
fn read(doc: &Document, owner: Owner, slot: &Slot<'_>) -> (PartLine, Vec<String>) {
    use ecad_model::naming::words::Word;
    match owner {
        Owner::Strip(c) => (parts::resolved(doc, c, slot), parts::inherited(doc, c, slot).into_iter().map(|f| f.word().to_string()).collect()),
        Owner::Project => (parts::own(doc, owner, slot), Vec::new()),
    }
}

fn reply(doc: &Document, owner: Owner, slot: &Slot<'_>, changed: bool) -> StrippartReply {
    let (line, inherited) = read(doc, owner, slot);
    let who = owner_words(doc, owner);
    let item = slot.words();
    let s = |v: Option<&str>| v.map(str::to_string);
    let shown = match (line.manufacturer(), line.manufacturer_part_no()) {
        (Some(m), Some(n)) => format!("{m} {n}"),
        (None, Some(n)) => n.to_string(),
        (Some(m), None) => m.to_string(),
        (None, None) => "no part".to_string(),
    };
    let from = if inherited.is_empty() { String::new() } else { format!(" ({} from the default)", inherited.join(", ").replace('_', " ")) };
    let message = match changed {
        true => format!("{who}: {item} is {shown}{from}."),
        false => format!("{who}: {item} is already {shown}{from}."),
    };
    StrippartReply {
        strip: match owner {
            Owner::Strip(c) => Some(c),
            Owner::Project => None,
        },
        item,
        manufacturer: s(line.manufacturer()),
        manufacturer_part_no: s(line.manufacturer_part_no()),
        supplier: s(line.supplier()),
        supplier_part_no: s(line.supplier_part_no()),
        description: line.description.as_ref().map(|d| d.as_str().to_string()),
        datasheet: s(line.datasheet()),
        link: s(line.link()),
        qty: line.qty.map(|q| q.to_string()),
        pack_size: (!line.pack_size.is_empty()).then(|| line.pack_size.to_string()),
        on_bom: line.on_bom,
        wire_sizes: line.wire_sizes.map(|r| r.to_string()),
        inherited,
        changed,
        message,
    }
}

impl Generic for Strippart {
    const TITLE: &'static str = "Strip Part";

    fn run(p: StrippartParams, cx: &mut Cx<'_>) -> Result<Outcome<StrippartReply>, CmdError> {
        let doc = cx.doc;
        let owner = owner_of(doc, p.strip, p.project)?;
        let slot = p.slot(doc)?;
        let line = edited(&p, parts::own(doc, owner, &slot))?;
        let Some(op) = parts::set_op(doc, owner, slot.clone(), line)? else {
            return Ok(Outcome::answer(reply(doc, owner, &slot, false)).echo_message());
        };
        Ok(Outcome::edit_then_try("Strip part", vec![op], move |doc| Ok(reply(doc, owner, &p.slot(doc)?, true))).echo_message())
    }
}

/// Sets a strip's own settings: the terminals it offers (`offer`, as `12+2PE+4x3`; null: none), its jumper bars' length
/// in positions (`bar_length`, 2–50) and its markers per card (`marker_card`, 1–100); null clears. With
/// `project: true`, the bar length and card size every strip without its own takes. One transaction.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StripParams {
    /// The strip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strip: Option<DeviceId>,
    /// The project's default for every strip, in place of a strip (not for `offer`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<bool>,
    /// The terminals offered, by type (`12+2PE+4x3`); null: none.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub offer: Option<Option<String>>,
    /// A jumper bar's length, in positions.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub bar_length: Option<Option<u32>>,
    /// Markers per card.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub marker_card: Option<Option<u32>>,
}

/// `strip`'s answer: the settings now (a strip's: as read, with the project's where it has none).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StripReply {
    /// The strip (none: the project's default).
    pub strip: Option<DeviceId>,
    /// The terminals offered, as written (none: no offer).
    pub offer: Option<String>,
    pub bar_length: Option<u32>,
    pub marker_card: Option<u32>,
    /// The settings taken from the project (`bar_length`, `marker_card`).
    pub inherited: Vec<String>,
    pub changed: bool,
    /// What to tell the person.
    pub message: String,
}
impl Reply for StripReply {}

/// `strip`: a strip's offer, jumper bar length and marker card size.
pub enum Strip {}
impl Request for Strip {
    const ID: &'static str = "strip";
    type Params = StripParams;
    type Reply = StripReply;
}

fn size(what: &str, v: Option<u32>, range: &std::ops::RangeInclusive<u32>) -> Result<Option<u32>, CmdError> {
    match v {
        Some(n) if !range.contains(&n) => Err(CmdError::refused(format!("The {what} is {} to {}.", range.start(), range.end()))),
        v => Ok(v),
    }
}

fn strip_reply(doc: &Document, owner: Owner, changed: bool) -> StripReply {
    let defaults = &doc.settings().strips;
    let (strip, offer, bar, card, inherited) = match owner {
        Owner::Strip(c) => {
            let s = crate::terminal_strips::strip_of(doc, c);
            let own_bar = s.and_then(|s| s.bar_length);
            let own_card = s.and_then(|s| s.marker_card);
            let mut inherited = Vec::new();
            if own_bar.is_none() && defaults.bar_length.is_some() {
                inherited.push("bar_length".to_string());
            }
            if own_card.is_none() && defaults.marker_card.is_some() {
                inherited.push("marker_card".to_string());
            }
            let offer = crate::terminal_strips::offer_of(doc, c).map(|o| crate::terminal_strips::terminal_blocks::counts_text(&o.counts));
            (Some(c), offer, own_bar.or(defaults.bar_length), own_card.or(defaults.marker_card), inherited)
        }
        Owner::Project => (None, None, defaults.bar_length, defaults.marker_card, Vec::new()),
    };
    let who = owner_words(doc, owner);
    let mut said = Vec::new();
    if let Some(o) = &offer {
        said.push(format!("offers {o}"));
    }
    if let Some(b) = bar {
        said.push(format!("jumper bars of {b}"));
    }
    if let Some(k) = card {
        said.push(format!("{k} markers per card"));
    }
    let now = if said.is_empty() { "no settings of its own".to_string() } else { said.join(", ") };
    let message = if changed { format!("{who}: {now}.") } else { format!("{who} already has {now}.") };
    StripReply { strip, offer, bar_length: bar, marker_card: card, inherited, changed, message }
}

impl Generic for Strip {
    const TITLE: &'static str = "Strip Settings";

    fn run(p: StripParams, cx: &mut Cx<'_>) -> Result<Outcome<StripReply>, CmdError> {
        let doc = cx.doc;
        let owner = owner_of(doc, p.strip, p.project)?;
        let bar = p.bar_length.map(|v| size("jumper bar length", v, &BAR_LENGTHS)).transpose()?;
        let card = p.marker_card.map(|v| size("marker card size", v, &CARD_SIZES)).transpose()?;
        let op: Option<Op> = match owner {
            Owner::Strip(c) => {
                let mut s: TerminalStrip = crate::terminal_strips::strip_of(doc, c).cloned().unwrap_or_default();
                if let Some(o) = &p.offer {
                    s.offer = match o.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
                        None => Vec::new(),
                        Some(t) => crate::terminal_strips::parse_offer(doc, t)?.entries(),
                    };
                }
                if let Some(b) = bar {
                    s.bar_length = b;
                }
                if let Some(k) = card {
                    s.marker_card = k;
                }
                if let Some(why) = s.problem() {
                    return Err(CmdError::refused(format!("{}: {why}.", owner_words(doc, owner))));
                }
                crate::terminal_strips::commands::accessories::strip_op(doc, c, s)
            }
            Owner::Project => {
                if p.offer.is_some() {
                    return Err(CmdError::refused("A strip's offer is its own; give the strip."));
                }
                let before = doc.settings().clone();
                let mut after = before.clone();
                if let Some(b) = bar {
                    after.strips.bar_length = b;
                }
                if let Some(k) = card {
                    after.strips.marker_card = k;
                }
                (after != before).then_some(Op::SetProjectSettings { before, after })
            }
        };
        let Some(op) = op else {
            return Ok(Outcome::answer(strip_reply(doc, owner, false)).echo_message());
        };
        Ok(Outcome::edit_then("Strip settings", vec![op], move |doc| strip_reply(doc, owner, true)).echo_message())
    }
}
