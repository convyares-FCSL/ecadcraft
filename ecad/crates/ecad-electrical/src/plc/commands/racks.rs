//! `plcslot`, `plcadd`, `plcracks` and `plccardtype`: cards in racks. The rules are [`crate::plc::rack`] and [`super`]; each
//! command is generic ([`crate::commands::run`]), one definition each ([`Plcslot`], [`Plcadd`], [`Plcracks`], [`Plccardtype`]).

use ecad_model::DeviceId;
use ecad_model::Word;
use ecad_model::objects::plc::Signal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize, Serializer};

use super::{RackChoice, plan_card_type, slot_given, slot_plan};
use crate::commands::input::{Said, TextOrNumber, nullable};
use crate::commands::run::{Access, Cx, Generic, Outcome, Pages, Reply, Request};
use crate::error::CmdError;
use crate::plc::rack::*;

/// Puts a PLC card in a slot or moves it, swaps it with the card there (`swap: true`), or takes it out of its
/// rack (`rack: null`). One transaction.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlcslotParams {
    /// The card: an ID or a tag.
    pub card: String,
    /// The rack: an ID or a tag; null takes the card out of its rack; absent: its own rack, else
    /// the only one.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub rack: Option<Option<String>>,
    /// The slot, 0–999 (absent: the next free slot).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<TextOrNumber>,
    /// Swap with the card in that slot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swap: Option<bool>,
}

/// `plcslot`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlcslotReply {
    /// The card.
    pub card: DeviceId,
    /// Its rack now (none: in no rack).
    pub rack: Option<DeviceId>,
    /// Its slot now.
    pub slot: Option<u32>,
    /// Whether it moved.
    pub changed: bool,
    /// How many cards' addresses change.
    pub moved: usize,
    /// What to tell the person.
    pub message: String,
}
impl Reply for PlcslotReply {}

/// `plcslot`: put a card in a slot.
pub enum Plcslot {}
impl Request for Plcslot {
    const ID: &'static str = "plcslot";
    type Params = PlcslotParams;
    type Reply = PlcslotReply;
}

impl Generic for Plcslot {
    const TITLE: &'static str = "Card Slot";

    fn run(p: PlcslotParams, cx: &mut Cx<'_>) -> Result<Outcome<PlcslotReply>, CmdError> {
        let swap = p.swap.unwrap_or(false);
        let out = matches!(p.rack, Some(None));
        let slot = slot_given(out, p.slot.map(|t| t.text()).as_deref())?;
        let rack = match &p.rack {
            None => RackChoice::Default,
            Some(None) => RackChoice::Out,
            Some(Some(t)) => RackChoice::Named(t),
        };
        let doc = cx.doc;
        let (card, ops) = slot_plan(doc, &p.card, rack, slot, swap)?;
        let who = crate::devices::tags::tag_words(doc, card);
        let was = place_words(doc, card);
        let before = crate::plc::moved_blocks_before(doc, card);
        let place = move |doc: &ecad_model::Document| match (rack_ref(doc, card), slot_of(doc, card)) {
            (RackRef::Rack(r), s) => (Some(r), s),
            _ => (None, None),
        };
        if ops.is_empty() {
            let (rack, slot) = place(doc);
            let message = format!("{who} is already in {was}.");
            return Ok(Outcome::answer(PlcslotReply { card, rack, slot, changed: false, moved: 0, message }).echo_message());
        }
        Ok(Outcome::edit_then("Move card", ops, move |doc| {
            let now = place_words(doc, card);
            let moved = crate::plc::moved_cards(doc, card, &before);
            let tail = if moved > 0 { format!(" (addresses of {moved} card{} change)", if moved == 1 { "" } else { "s" }) } else { String::new() };
            let message = format!("{who}: {was} → {now}{tail}.");
            let (rack, slot) = place(doc);
            PlcslotReply { card, rack, slot, changed: true, moved, message }
        })
        .echo_message())
    }
}

/// Adds a PLC node, by its CPU or bus coupler, or a slot, by its PLC type, on no page: it is listed under "Not on a page
/// yet", and Make its page (`plcpage`) draws it. Give `plc_type` or `symbol`. A slot goes in `rack`'s `slot`; absent, the next free slot of the rack of the last card
/// placed, else of the only rack; `rack: null` puts it in no rack. One transaction.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlcaddParams {
    /// What it is: `CPU` or `IM` (a bus coupler) adds a node, any other a slot of that type.
    #[serde(default, skip_serializing_if = "Option::is_none", serialize_with = "plc_type_code")]
    pub plc_type: Option<Said<PlcType>>,
    /// The PLC symbol it is made from instead: a CPU, a bus coupler or a card (see `symbols`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    /// A card's rack: an ID or a tag; null for no rack. Not for a node.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub rack: Option<Option<String>>,
    /// A card's slot, 0–999 (absent: the next free slot). Not for a node.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<TextOrNumber>,
    /// A card's channel count, 1–256 (absent: the project's `plc.<type>.channels`). Not for a node.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channels: Option<u32>,
    /// The signal a card's channels carry, one its type's data lists (`thermocouple` on `plcrtd`, which then takes
    /// `chtc` cells). Not for a node.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signal: Option<String>,
}

/// A PLC type written as its code, which reads back as the same type.
fn plc_type_code<S: Serializer>(ty: &Option<Said<PlcType>>, s: S) -> Result<S::Ok, S::Error> {
    match ty {
        Some(t) => s.serialize_str(t.0.0.code()),
        None => s.serialize_none(),
    }
}

/// `plcadd`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlcaddReply {
    /// The new device.
    pub device: DeviceId,
    /// Its tag.
    pub tag: String,
    /// A card's rack (none: a node, or in no rack).
    pub rack: Option<DeviceId>,
    /// A card's slot.
    pub slot: Option<u32>,
    /// What to tell the person.
    pub message: String,
}
impl Reply for PlcaddReply {}

/// `plcadd`: a PLC node or card on no page.
pub enum Plcadd {}
impl Request for Plcadd {
    const ID: &'static str = "plcadd";
    type Params = PlcaddParams;
    type Reply = PlcaddReply;
}

impl Generic for Plcadd {
    const TITLE: &'static str = "Add PLC Node or Card";

    fn run(p: PlcaddParams, cx: &mut Cx<'_>) -> Result<Outcome<PlcaddReply>, CmdError> {
        let (starter, ty) = match (&p.plc_type, &p.symbol) {
            (Some(t), None) => {
                let ty = t.0.0;
                (ty.body().map(crate::symbols::catalogue::starter).ok_or(CmdError::refused("No symbol for that type."))?, ty)
            }
            (None, Some(symbol)) => {
                let starter = crate::devices::json::starter(symbol)?;
                let ty = CardType::of_symbol(starter).ok_or_else(|| {
                    CmdError::refused(format!("{symbol} is not a PLC symbol: give a CPU, a bus coupler or a card (see `symbols`)."))
                })?;
                (starter, ty)
            }
            _ => return Err(CmdError::input("say what to add with `plc_type` (such as \"CPU\" or \"DQ\") or with `symbol`, one of them")),
        };
        if ty.is_rack() && (p.rack.is_some() || p.slot.is_some() || p.channels.is_some() || p.signal.is_some()) {
            return Err(CmdError::input("a node goes in no rack and has no channels: leave out `rack`, `slot`, `channels` and `signal`"));
        }
        let signal = match p.signal.as_deref() {
            Some(w) => Some(Signal::parse(w).ok_or_else(|| CmdError::refused(format!("`{w}` is not a signal (`thermocouple`, `rtd`).")))?),
            None => None,
        };
        let (device, tag, mut ops) = crate::devices::placing::plan_unplaced(cx.ledger, cx.ids, cx.tag_high, starter)?;
        crate::plc::types::shape_new_card(&mut ops, device, crate::plc::types::NewCard { channels: p.channels, signal })?;
        let at = if ty.is_rack() {
            None
        } else {
            let slot = p.slot.map(|t| t.text());
            let at = place_target(cx.doc, p.rack.as_ref().map(Option::as_deref), slot.as_deref(), None)?;
            if let Some((r, s)) = at {
                put_new_card(cx.doc, &mut ops, device, r, s);
            }
            at
        };
        let doc = cx.doc;
        let message = match at {
            Some((r, s)) => format!("Added {tag} ({}) in {} slot {s}. It is not on a page yet.", ty.noun(), crate::devices::tags::tag_words(doc, r)),
            None => format!("Added {tag} ({}). It is not on a page yet.", ty.noun()),
        };
        let label = if ty.is_rack() { "Add PLC node" } else { "Add PLC card" };
        let reply = PlcaddReply { device, tag, rack: at.map(|x| x.0), slot: at.map(|x| x.1), message };
        Ok(Outcome::edit(label, ops, reply).echo_message())
    }
}

/// Each PLC rack with its slots in order, and the cards in no rack. Read only.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlcracksParams {
    /// Only this rack: an ID or a tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rack: Option<String>,
}

/// `plcracks`' answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlcracksReply {
    /// The racks, by tag.
    pub racks: Vec<RackPlan>,
    /// The cards in no rack, by tag (empty when one rack was asked for).
    pub unracked: Vec<CardPlan>,
}
impl Reply for PlcracksReply {}

/// A rack with its slots in order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RackPlan {
    /// The rack.
    pub rack: DeviceId,
    /// Its tag.
    pub tag: String,
    /// Its body's word, when it has one.
    pub body: Option<String>,
    /// Its type's code.
    #[serde(rename = "type")]
    pub kind: String,
    /// Its first slot.
    pub first: u32,
    /// How many slots it has.
    pub slots: u32,
    /// Its slots, free ones too, then the cards outside its slots.
    pub cards: Vec<RackEntry>,
}

/// One entry of a rack: `entry` says which.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "entry", rename_all = "lowercase")]
pub enum RackEntry {
    /// A free slot.
    Free {
        /// The slot.
        slot: u32,
    },
    /// A card in a slot of the rack.
    Card(Box<CardPlan>),
    /// A card of the rack outside its slots, or in none (a Checks row).
    Outside(Box<CardPlan>),
}

/// A card as `plcracks` lists it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CardPlan {
    /// The card.
    pub card: DeviceId,
    /// Its tag.
    pub tag: String,
    /// Its type's code.
    #[serde(rename = "type")]
    pub kind: String,
    /// Its rack's tag, `missing` when its rack is gone (none: in no rack).
    pub rack: Option<String>,
    /// Its slot.
    pub slot: Option<u32>,
    /// How many channels it has.
    pub channels: u32,
    /// Channels used.
    pub used: u32,
    /// Channels reserved.
    pub reserved: u32,
    /// Channels spare.
    pub spare: u32,
    /// What the card is, in words (`16 inputs`).
    pub kind_words: String,
    /// Its input bytes, first and last.
    pub inputs: Option<[u32; 2]>,
    /// Its output bytes, first and last.
    pub outputs: Option<[u32; 2]>,
    /// Whether its start is pinned.
    pub pinned: bool,
    /// Its part number.
    pub part_number: Option<String>,
    /// Its maker.
    pub maker: Option<String>,
    /// The pages it is drawn on, by number.
    pub pages: Vec<String>,
    /// Its Checks rows.
    pub checks: usize,
    /// Its address ranges, in words.
    pub range: AddressRange,
}

/// A card's address ranges, in words.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AddressRange {
    /// Its inputs (`I 0.0–1.7`).
    pub inputs: Option<String>,
    /// Its outputs.
    pub outputs: Option<String>,
}

/// `plcracks`: the racks and their slots.
pub enum Plcracks {}
impl Request for Plcracks {
    const ID: &'static str = "plcracks";
    type Params = PlcracksParams;
    type Reply = PlcracksReply;
}

impl Generic for Plcracks {
    const TITLE: &'static str = "PLC Racks";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn run(p: PlcracksParams, cx: &mut Cx<'_>) -> Result<Outcome<PlcracksReply>, CmdError> {
        let doc = cx.doc;
        let only = match &p.rack {
            Some(t) => Some(rack_named(doc, t)?),
            None => None,
        };
        let plc = &cx.derived.reports(doc).plc;
        let racks = plc.racks_by_tag().into_iter().filter(|r| only.is_none_or(|x| x == r.id)).map(|r| plc.rack_plan(doc, r)).collect();
        let unracked = if only.is_some() { Vec::new() } else { plc.unracked_by_tag().into_iter().filter_map(|c| plc.card_plan(doc, c)).collect() };
        Ok(Outcome::answer(PlcracksReply { racks, unracked }))
    }
}

/// Changes a slot's PLC type (and so its body symbol), in one transaction. Once drawn, only among the I/O types; not
/// drawn yet, to any slot type, and it keeps its channel count where the new type has channels. Refused when a signal
/// (a channel in use, named or drawn) sits at or past the new type's channel count.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlccardtypeParams {
    /// The card: an ID or a tag.
    pub card: String,
    /// The new type (`DO` reads as DQ).
    #[serde(rename = "type", serialize_with = "slot_type_code")]
    pub ty: Said<SlotType>,
}

/// A type written as its code, which reads back as the same type.
fn slot_type_code<S: Serializer>(ty: &Said<SlotType>, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(ty.0.0.code())
}

/// `plccardtype`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlccardtypeReply {
    /// The card.
    pub card: DeviceId,
    /// Whether its type changed.
    pub changed: bool,
    /// Its new type's code, when it changed.
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// What to tell the person.
    pub message: String,
}
impl Reply for PlccardtypeReply {}

/// `plccardtype`: change an I/O card's type.
pub enum Plccardtype {}
impl Request for Plccardtype {
    const ID: &'static str = "plccardtype";
    type Params = PlccardtypeParams;
    type Reply = PlccardtypeReply;
}

impl Generic for Plccardtype {
    const TITLE: &'static str = "Card Type";

    fn run(p: PlccardtypeParams, cx: &mut Cx<'_>) -> Result<Outcome<PlccardtypeReply>, CmdError> {
        let to = p.ty.0.0;
        let plan = plan_card_type(cx.doc, cx.ids, &p.card, to)?;
        let (card, message) = (plan.card, plan.message);
        if plan.ops.is_empty() {
            return Ok(Outcome::answer(PlccardtypeReply { card, changed: false, kind: None, message }).echo_message());
        }
        let answer = PlccardtypeReply { card, changed: true, kind: Some(to.code().to_string()), message };
        Ok(Outcome::edit("Card type", plan.ops, answer).echo_message())
    }
}
