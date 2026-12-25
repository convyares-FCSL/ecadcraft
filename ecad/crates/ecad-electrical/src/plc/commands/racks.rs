//! `plcslot`, `plcadd`, `plcracks` and `plccardtype`: slots in nodes. The rules are [`crate::plc::rack`] and [`super`]; each
//! command is generic ([`crate::commands::run`]), one definition each ([`Plcslot`], [`Plcadd`], [`Plcracks`], [`Plccardtype`]).

use ecad_model::DeviceId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize, Serializer};

use super::{RackChoice, plan_card_type, slot_given, slot_plan};
use crate::commands::input::{Said, TextOrNumber, nullable};
use crate::commands::run::{Access, Cx, Generic, Outcome, Pages, Reply, Request};
use crate::error::CmdError;
use crate::plc::rack::*;

/// Puts a PLC slot in a place of a node or moves it, swaps it with the slot there (`swap: true`), or takes it out of its
/// node (`rack: null`). One transaction.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlcslotParams {
    /// The slot: an ID or a tag.
    pub card: String,
    /// The node: an ID or a tag; null takes the slot out of its node; absent: its own node, else
    /// the only one.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub rack: Option<Option<String>>,
    /// The slot, 0–999 (absent: the next free slot).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<TextOrNumber>,
    /// Swap with the slot in that place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swap: Option<bool>,
}

/// `plcslot`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlcslotReply {
    /// The slot.
    pub card: DeviceId,
    /// Its node now (none: in no node).
    pub rack: Option<DeviceId>,
    /// Its slot now.
    pub slot: Option<u32>,
    /// Whether it moved.
    pub changed: bool,
    /// How many slots' addresses change.
    pub moved: usize,
    /// What to tell the person.
    pub message: String,
}
impl Reply for PlcslotReply {}

/// `plcslot`: put a slot in a place of a node.
pub enum Plcslot {}
impl Request for Plcslot {
    const ID: &'static str = "plcslot";
    type Params = PlcslotParams;
    type Reply = PlcslotReply;
}

impl Generic for Plcslot {
    const TITLE: &'static str = "PLC Slot";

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
        Ok(Outcome::edit_then("Move slot", ops, move |doc| {
            let now = place_words(doc, card);
            let moved = crate::plc::moved_cards(doc, card, &before);
            let tail = if moved > 0 { format!(" (addresses of {moved} slot{} change)", if moved == 1 { "" } else { "s" }) } else { String::new() };
            let message = format!("{who}: {was} → {now}{tail}.");
            let (rack, slot) = place(doc);
            PlcslotReply { card, rack, slot, changed: true, moved, message }
        })
        .echo_message())
    }
}

/// Adds a PLC node, by its CPU or bus coupler, or a slot, by its PLC type, on no page: it is listed under "Not on a page
/// yet", and Make its page (`plcpage`) draws it. Give `plc_type` or `symbol`. A slot goes in `rack`'s `slot`; absent, the next free slot of the node of the last slot
/// placed, else of the only node; `rack: null` puts it in no node. One transaction.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlcaddParams {
    /// What it is: `CPU` or `IM` (a bus coupler) adds a node, any other a slot of that type, `custom:` and a name one of
    /// your own.
    #[serde(default, skip_serializing_if = "Option::is_none", serialize_with = "plc_type_code")]
    pub plc_type: Option<Said<PlcType>>,
    /// The PLC symbol it is made from instead: a CPU, a bus coupler or a slot (see `symbols`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    /// A slot's node: an ID or a tag; null for no node. Not for a node.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub rack: Option<Option<String>>,
    /// A slot's number, 0–999 (absent: the next free one). Not for a node.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<TextOrNumber>,
    /// A slot's channels, 1–256: how many (`16`), or how many of each kind (`4 DI, 2 DQ, 2 AI`) (absent: the project's
    /// `plc.<type>.channels`). Not for a node.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channels: Option<TextOrNumber>,
    /// The signal a slot's channels carry, of its type, by its word or its exact name (`pt100`, `4..20 mA`), or `custom:` and
    /// a name of your own. Not for a node.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signal: Option<String>,
}

/// A PLC type written as its code, which reads back as the same type.
fn plc_type_code<S: Serializer>(ty: &Option<Said<PlcType>>, s: S) -> Result<S::Ok, S::Error> {
    match ty {
        Some(t) => s.serialize_str(&t.0.text()),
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
    /// A slot's node (none: a node, or in no node).
    pub rack: Option<DeviceId>,
    /// A slot's number.
    pub slot: Option<u32>,
    /// What to tell the person.
    pub message: String,
}
impl Reply for PlcaddReply {}

/// `plcadd`: a PLC node or slot on no page.
pub enum Plcadd {}
impl Request for Plcadd {
    const ID: &'static str = "plcadd";
    type Params = PlcaddParams;
    type Reply = PlcaddReply;
}

impl Generic for Plcadd {
    const TITLE: &'static str = "Add PLC Node or Slot";

    fn run(p: PlcaddParams, cx: &mut Cx<'_>) -> Result<Outcome<PlcaddReply>, CmdError> {
        let (starter, ty) = match (&p.plc_type, &p.symbol) {
            (Some(t), None) => {
                let ty = match &t.0 {
                    PlcType::Head(t) => *t,
                    PlcType::Slot(t) => CardType::of_stated(&t.0),
                };
                (ty.drawn_as().map(crate::symbols::catalogue::starter).ok_or(CmdError::refused("No symbol for that type."))?, ty)
            }
            (None, Some(symbol)) => {
                let starter = crate::devices::json::starter(symbol)?;
                let ty = CardType::of_symbol(starter).ok_or_else(|| {
                    CmdError::refused(format!("{symbol} is not a PLC symbol: give a CPU, a bus coupler or a slot (see `symbols`)."))
                })?;
                (starter, ty)
            }
            _ => return Err(CmdError::input("say what to add with `plc_type` (such as \"CPU\" or \"DQ\") or with `symbol`, one of them")),
        };
        if ty.is_rack() && (p.rack.is_some() || p.slot.is_some() || p.channels.is_some() || p.signal.is_some()) {
            return Err(CmdError::input("a node goes in no other node and has no channels: leave out `rack`, `slot`, `channels` and `signal`"));
        }
        let (device, tag, mut ops) = crate::devices::placing::plan_unplaced(cx.ledger, cx.ids, cx.tag_high, starter)?;
        let stated = match p.plc_type {
            Some(Said(PlcType::Slot(t))) => Some(t.0),
            _ => None,
        };
        let noun = stated.as_ref().filter(|_| matches!(ty, CardType::Drive | CardType::Custom)).map(stated_name);
        let noun = noun.unwrap_or_else(|| ty.noun().to_string());
        let channels = p.channels.map(|n| crate::plc::types::ChannelsSaid::read(&n.text())).transpose()?;
        crate::plc::types::shape_new_card(cx.doc, &mut ops, device, crate::plc::types::NewCard { plc_type: stated, channels, signal: p.signal })?;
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
        let label = if ty.is_rack() { "Add PLC node" } else { "Add PLC slot" };
        // Its tag is read once it is in its slot, which may name it.
        Ok(Outcome::edit_then(label, ops, move |doc| {
            let tag = crate::devices::tags::tag_shown_of(doc, device).unwrap_or(tag);
            let message = match at {
                Some((r, s)) => format!("Added {tag} ({noun}) in {} slot {s}. It is not on a page yet.", crate::devices::tags::tag_words(doc, r)),
                None => format!("Added {tag} ({noun}). It is not on a page yet."),
            };
            PlcaddReply { device, tag, rack: at.map(|x| x.0), slot: at.map(|x| x.1), message }
        })
        .echo_message())
    }
}

/// Each PLC node with its slots in order, and the slots in no node. Read only.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlcracksParams {
    /// Only this node: an ID or a tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rack: Option<String>,
}

/// `plcracks`' answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlcracksReply {
    /// The nodes, by tag.
    pub racks: Vec<RackPlan>,
    /// The slots in no node, by tag (empty when one node was asked for).
    pub unracked: Vec<CardPlan>,
}
impl Reply for PlcracksReply {}

/// A node with its slots in order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RackPlan {
    /// The node.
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
    /// Its slots, free ones too, then those outside its range.
    pub cards: Vec<RackEntry>,
}

/// One entry of a node: `entry` says which.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "entry", rename_all = "lowercase")]
pub enum RackEntry {
    /// A free slot.
    Free {
        /// The slot.
        slot: u32,
    },
    /// A slot in one of the node's places.
    Card(Box<CardPlan>),
    /// A slot of the node outside its range, or with no number (a Checks row).
    Outside(Box<CardPlan>),
}

/// A slot as `plcracks` lists it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CardPlan {
    /// The slot.
    pub card: DeviceId,
    /// Its tag.
    pub tag: String,
    /// Its type's code.
    #[serde(rename = "type")]
    pub kind: String,
    /// Its node's tag, `missing` when its node is gone (none: in no node).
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
    /// Channels marked not used, with nothing wired to them or said of them.
    pub not_used: u32,
    /// What the slot is, in words (`16 inputs`).
    pub kind_words: String,
    /// Its input bytes, first and last.
    pub inputs: Option<[u32; 2]>,
    /// Its output bytes, first and last.
    pub outputs: Option<[u32; 2]>,
    /// Whether its inputs or its outputs are pinned at a byte.
    pub pinned: bool,
    /// Its part number.
    pub manufacturer_part_no: Option<String>,
    /// Its manufacturer.
    pub manufacturer: Option<String>,
    /// The pages it is drawn on, by number.
    pub pages: Vec<String>,
    /// Its Checks rows.
    pub checks: usize,
    /// Its address ranges, in words.
    pub range: AddressRange,
}

/// A slot's address ranges, in words.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AddressRange {
    /// Its inputs (`I 0.0–1.7`).
    pub inputs: Option<String>,
    /// Its outputs.
    pub outputs: Option<String>,
}

/// `plcracks`: the nodes and their slots.
pub enum Plcracks {}
impl Request for Plcracks {
    const ID: &'static str = "plcracks";
    type Params = PlcracksParams;
    type Reply = PlcracksReply;
}

impl Generic for Plcracks {
    const TITLE: &'static str = "PLC Nodes";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn run(p: PlcracksParams, cx: &mut Cx<'_>) -> Result<Outcome<PlcracksReply>, CmdError> {
        let doc = cx.doc;
        let only = match &p.rack {
            Some(t) => Some(rack_named(doc, t)?),
            None => None,
        };
        let plc = cx.derived.plc(doc);
        let racks = plc.racks_by_tag().into_iter().filter(|r| only.is_none_or(|x| x == r.id)).map(|r| plc.rack_plan(doc, r)).collect();
        let unracked = if only.is_some() { Vec::new() } else { plc.unracked_by_tag().into_iter().filter_map(|c| plc.card_plan(doc, c)).collect() };
        Ok(Outcome::answer(PlcracksReply { racks, unracked }))
    }
}

/// Changes a slot's PLC type (and so its body symbol), in one transaction. Once drawn, only among the types whose symbol
/// has the terminals of an I/O slot's; not drawn yet, to any slot type. A mixed slot, a drive, safety logic and a type of
/// your own keep the slot's channels as they are; a type of one kind keeps how many there are. Refused when a signal
/// (a channel in use, named or drawn) sits at or past the new type's channel count.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlccardtypeParams {
    /// The slot: an ID or a tag.
    pub card: String,
    /// The new type (`DO` reads as DQ), or `custom:` and a name of your own.
    #[serde(rename = "type", serialize_with = "slot_type_code")]
    pub ty: Said<SlotType>,
}

/// A type written as its code, which reads back as the same type.
fn slot_type_code<S: Serializer>(ty: &Said<SlotType>, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&ty.0.text())
}

/// `plccardtype`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlccardtypeReply {
    /// The slot.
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

/// `plccardtype`: change an I/O slot's type.
pub enum Plccardtype {}
impl Request for Plccardtype {
    const ID: &'static str = "plccardtype";
    type Params = PlccardtypeParams;
    type Reply = PlccardtypeReply;
}

impl Generic for Plccardtype {
    const TITLE: &'static str = "PLC Type";

    fn run(p: PlccardtypeParams, cx: &mut Cx<'_>) -> Result<Outcome<PlccardtypeReply>, CmdError> {
        let to = p.ty.0;
        let plan = plan_card_type(cx.doc, cx.ids, &p.card, &to.0)?;
        let (card, message) = (plan.card, plan.message);
        if plan.ops.is_empty() {
            return Ok(Outcome::answer(PlccardtypeReply { card, changed: false, kind: None, message }).echo_message());
        }
        let answer = PlccardtypeReply { card, changed: true, kind: Some(to.text()), message };
        Ok(Outcome::edit("PLC type", plan.ops, answer).echo_message())
    }
}
