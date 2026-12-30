//! `iolist`: the I/O list rows, read only. The rows are [`crate::plc::iolist`]; the command is generic
//! ([`crate::commands::run`]), one definition ([`Iolist`]).

use ecad_model::{ChannelRole, DeviceId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::run::{Access, Cx, Generic, Outcome, Pages, Reply, Request};
use crate::error::CmdError;
use crate::plc::ChannelState;
use crate::plc::iolist::*;
use crate::plc::node::{NodeRef, node_named, slot_named};
use crate::plc::signals::TestState;

/// One row per channel of every PLC slot, drawn or not. Read only.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IolistParams {
    /// Only the slots of this node: an ID or a tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
    /// Only this slot: an ID or a tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<String>,
    /// Only rows in this state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<ChannelState>,
    /// At most this many rows (default 200, at most 2000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
    /// The row index to start at (`next` of the previous page).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<u64>,
}

/// `iolist`'s answer: the slots shown and a page of their rows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct IolistReply {
    /// The slots, in node and slot order.
    pub slots: Vec<IoSlot>,
    /// The rows of this page.
    pub rows: Vec<IoRow>,
    /// Every row that matches.
    pub total: usize,
    /// The `after` of the next page, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<usize>,
}
impl Reply for IolistReply {}

/// A slot of the I/O list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct IoSlot {
    /// The slot.
    pub slot: DeviceId,
    /// Its tag.
    pub tag: String,
    /// Its PLC type's code.
    pub plc_type: String,
    /// Its node's tag.
    pub node: Option<String>,
    /// Its slot.
    pub slot_number: Option<u32>,
    /// Its part number.
    pub manufacturer_part_no: Option<String>,
    /// Its manufacturer.
    pub manufacturer: Option<String>,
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
    /// Its input bytes, first and last.
    pub inputs: Option<[u32; 2]>,
    /// Its output bytes, first and last.
    pub outputs: Option<[u32; 2]>,
}

/// One channel's row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct IoRow {
    /// The slot's node's tag.
    pub node: Option<String>,
    /// The slot's number.
    pub slot_number: Option<u32>,
    /// The slot.
    pub slot: DeviceId,
    /// The slot's tag.
    pub tag: String,
    /// The slot's PLC type's code.
    pub plc_type: String,
    /// The channel number, as shown.
    pub channel: u32,
    /// The 0-based channel index.
    pub index: u32,
    /// Its address.
    pub address: Option<String>,
    /// Its output address, for a channel with both.
    pub address_out: Option<String>,
    /// Whether the address was typed, not worked out.
    pub address_typed: bool,
    /// Its pins.
    pub pins: Vec<PinRow>,
    /// Where they come from: `counted` from the channel number, `slot` (set on it) or `part`.
    pub terminals_from: crate::plc::terminals::Source,
    /// The slot's other terminals that serve the channel: a common, a supply, a shield.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beside: Vec<BesideRow>,
    /// Its description.
    pub text: Option<String>,
    /// What the channel is, in its own right: `DI`, `DQ`, `AI`, `AO`, `IOL`, `Position` or `Measurement`.
    pub channel_type: Option<String>,
    /// What it carries, by its exact name (`4..20 mA`).
    pub signal: Option<String>,
    /// What its value stands for, in one text (`0..10 bar`), and its parts.
    pub range: Option<String>,
    /// The value at the low end of the range.
    pub min: Option<f64>,
    /// The value at its high end.
    pub max: Option<f64>,
    /// Its unit, by its symbol.
    pub unit: Option<String>,
    /// Whether it is stated not to be used.
    pub not_used: bool,
    /// Used, reserved, spare or not used.
    pub state: ChannelState,
    /// Whether it is drawn.
    pub drawn: bool,
    /// Where it is drawn.
    pub place: Option<String>,
    /// What it is wired to.
    pub targets: Vec<TargetRow>,
    /// Its wire number.
    pub wire: Option<String>,
    /// The channel's PLC variable.
    pub plc_variable: Option<String>,
    /// The safe state shown (its own, or the slot's default).
    pub safe: Option<String>,
    /// Whether `safe` is the slot's default.
    pub safe_default: bool,
    /// Whether the slot's part fixes `safe` (a digital output that is a safety channel): it cannot be set.
    pub safe_fixed: bool,
    /// Whether it is a safety channel, its own or its slot's: `safety` or `standard` (none: nobody says).
    pub safety: Option<String>,
    /// The test pulse it gives or expects, in words (`expects T1 of -K3`; none: nothing is said).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test_pulse: Option<String>,
    /// What it drives: its targets, leaving out terminals and connector halves it passes through.
    pub drives: Vec<TargetRow>,
    /// Its test result (none: not tested yet).
    pub test: Option<TestResult>,
    /// The fields a command changes.
    pub editable: Vec<EditableField>,
}

/// A channel's pin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PinRow {
    /// Its role.
    pub role: ChannelRole,
    /// The pin.
    pub pin: String,
}

/// A terminal of the slot that serves a channel beside its points.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BesideRow {
    /// What it is for.
    pub role: ecad_model::objects::slot_terminals::TerminalRole,
    /// Its printed text.
    pub terminal: String,
}

/// What a channel is wired to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TargetRow {
    /// The device's tag.
    pub device: String,
    /// The connection point.
    pub point: String,
    /// Where it is drawn.
    pub place: String,
}

/// A channel's test result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum TestResult {
    /// Passed at a revision.
    Passed {
        /// The revision.
        revision: String,
    },
    /// Passed, then something it depends on changed.
    Retest,
    /// The last result failed.
    Failed,
    /// Cannot run yet.
    Blocked,
}

/// A field a command changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct EditableField {
    /// The row's field.
    pub field: String,
    /// The command.
    pub command: String,
}

/// `iolist`: the I/O list.
pub enum Iolist {}
impl Request for Iolist {
    const ID: &'static str = "iolist";
    type Params = IolistParams;
    type Reply = IolistReply;
}

fn target(t: &Target) -> TargetRow {
    TargetRow { device: t.device.clone(), point: t.point.clone(), place: t.place.clone() }
}

/// A row as `iolist` returns it.
pub fn io_row(r: &Row) -> IoRow {
    let test = match &r.test {
        TestState::None => None,
        TestState::Passed(revision) => Some(TestResult::Passed { revision: revision.clone() }),
        TestState::Retest => Some(TestResult::Retest),
        TestState::Failed => Some(TestResult::Failed),
        TestState::Blocked => Some(TestResult::Blocked),
    };
    IoRow {
        node: r.node.clone(),
        slot_number: r.slot_number,
        slot: r.slot,
        tag: r.slot_tag.clone(),
        plc_type: r.ty.clone(),
        channel: r.channel,
        index: r.index,
        address: r.address.clone(),
        address_out: r.address_out.clone(),
        address_typed: r.typed,
        pins: r.pins.iter().map(|(role, pin)| PinRow { role: *role, pin: pin.clone() }).collect(),
        terminals_from: r.terminals_from,
        beside: r.beside.iter().map(|(role, terminal)| BesideRow { role: *role, terminal: terminal.clone() }).collect(),
        text: r.text.clone(),
        channel_type: r.signal.as_ref().map(|s| crate::plc::signals::kind_code(s.kind()).to_string()),
        signal: r.signal.as_ref().map(|s| s.label().to_string()),
        range: r.range.as_ref().map(ToString::to_string),
        min: r.range.as_ref().and_then(|x| x.min).map(|v| v.value()),
        max: r.range.as_ref().and_then(|x| x.max).map(|v| v.value()),
        unit: r.range.as_ref().and_then(|x| x.unit.as_ref()).map(|u| u.label().to_string()),
        not_used: r.not_used,
        state: r.state,
        drawn: r.drawn,
        place: r.place.clone(),
        targets: r.targets.iter().map(target).collect(),
        wire: r.wire.clone(),
        plc_variable: r.plc_variable.clone(),
        safe: r.safe_shown().map(|(s, _)| s.to_string()),
        safe_default: r.safe_shown().is_some_and(|(_, d)| d),
        safe_fixed: r.safe_fixed.is_some(),
        safety: r.safety.map(|s| ecad_model::Word::word(s).to_string()),
        test_pulse: r.test_pulse.as_ref().map(|p| p.said().english()),
        drives: crate::plc::signals::drives(&r.targets).0.into_iter().map(target).collect(),
        test,
        editable: EDITABLE.iter().map(|(f, c)| EditableField { field: (*f).to_string(), command: (*c).to_string() }).collect(),
    }
}

impl Generic for Iolist {
    const TITLE: &'static str = "I/O List";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn run(p: IolistParams, cx: &mut Cx<'_>) -> Result<Outcome<IolistReply>, CmdError> {
        let limit = p.limit.map_or(crate::reports::DEFAULT_LIMIT, |n| usize::try_from(n).unwrap_or(usize::MAX)).clamp(1, crate::reports::MAX_LIMIT);
        let after = p.after.map_or(0, |n| usize::try_from(n).unwrap_or(usize::MAX));
        let doc = cx.doc;
        let plc = cx.derived.plc(doc);
        let only_node = p.node.as_deref().map(|t| node_named(doc, t)).transpose()?;
        let only_slot = p.slot.as_deref().map(|t| slot_named(doc, t)).transpose()?;
        let mut slots = Vec::new();
        let mut rows = Vec::new();
        let mut total = 0usize;
        for slot in slots_in_order(plc) {
            if only_slot.is_some_and(|c| c != slot.id) || only_node.is_some_and(|r| slot.node != NodeRef::Node(r)) {
                continue;
            }
            let all = rows_of(doc, plc, slot);
            let crate::plc::ChannelCounts { used, reserved, spare, not_used } = slot.counts();
            let b = plc.blocks.get(&slot.id);
            let span = |x: Option<(u32, u32)>| x.map(|(s, n)| [s, s.saturating_add(n).saturating_sub(1)]);
            slots.push(IoSlot {
                slot: slot.id,
                tag: slot.tag.clone(),
                plc_type: slot.type_code(),
                node: all.first().and_then(|x| x.node.clone()),
                slot_number: slot.slot_number,
                manufacturer_part_no: slot.manufacturer_part_no.clone(),
                manufacturer: slot.manufacturer.clone(),
                channels: slot.channels,
                used,
                reserved,
                spare,
                not_used,
                inputs: span(b.and_then(|b| b.input)),
                outputs: span(b.and_then(|b| b.output)),
            });
            for row in all.iter().filter(|x| p.state.is_none_or(|s| x.state == s)) {
                if total >= after && rows.len() < limit {
                    rows.push(io_row(row));
                }
                total += 1;
            }
        }
        let next = (after.saturating_add(rows.len()) < total).then(|| after + rows.len());
        Ok(Outcome::answer(IolistReply { slots, rows, total, next }))
    }
}
