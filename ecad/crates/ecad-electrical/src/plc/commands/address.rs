//! `plcaddress`: a node's address style and starts, a slot's pinned
//! start. The rules are [`crate::plc::address`] and [`super::plan_address`]; the command is
//! generic ([`crate::commands::run`]), one definition ([`Plcaddress`]).

use crate::checks::Sentence;
use crate::plc::addressing::{Change, SlotChange, compare, rows};
use crate::plc::commands::AddressPlan;
use ecad_model::{Document, Op};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize, Serializer};

use super::{AddressInput, plan_address};
use crate::commands::input::{Said, TextOrNumber, nullable};
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::plc::address::*;

/// A PLC node's addressing (`{rack, style?, input_start?, output_start?, fix?, clear?}`) or one slot's (`{card, style?,
/// start?, size?}`). One transaction.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlcaddressParams {
    /// The node: an ID or a tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rack: Option<String>,
    /// The slot (without `rack`): an ID or a tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<String>,
    /// The node's address style (null: the project's), or with `card` the slot's own, over its node's (null: the node's).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none", serialize_with = "style_word")]
    pub style: Option<Option<Said<Style>>>,
    /// The node's first input byte; null: after the CPU's other nodes, or the default.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub input_start: Option<Option<TextOrNumber>>,
    /// The node's first output byte; null: after the CPU's other nodes, or the default.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub output_start: Option<Option<TextOrNumber>>,
    /// The slot's pinned start byte; null unpins it.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub start: Option<Option<TextOrNumber>>,
    /// The slot's size in bytes; null: by its type.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub size: Option<Option<TextOrNumber>>,
    /// Pin every slot of the node at its current start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fix: Option<bool>,
    /// Unpin every slot of the node.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clear: Option<bool>,
    /// Clear the addresses typed by hand too (the node's, or with `card` the slot's), so that those channels follow.
    /// Without it they stay.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clear_typed: Option<bool>,
    /// Say what would change; write nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dry_run: Option<bool>,
}

/// A style written as its word (null: the project's), which reads back as the same style.
fn style_word<S: Serializer>(style: &Option<Option<Said<Style>>>, s: S) -> Result<S::Ok, S::Error> {
    match style {
        Some(Some(x)) => s.serialize_str(x.0.word()),
        _ => s.serialize_none(),
    }
}

/// `plcaddress`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlcaddressReply {
    /// Whether anything was written.
    pub changed: bool,
    /// How many slots' addresses change.
    pub moved: usize,
    /// The slots whose channels' addresses change, before and after, in slot order, on every node of the CPU.
    pub slots: Vec<SlotChange>,
    /// How many addresses typed by hand stay on what was addressed: the node, or with `card` the slot.
    pub typed: usize,
    /// The addresses more than one channel of the node's CPU then has, each in words.
    pub twice: Vec<String>,
    /// What to tell the person.
    pub message: String,
}
impl Reply for PlcaddressReply {}

/// `plcaddress`: a node's or a slot's addressing.
pub enum Plcaddress {}
impl Request for Plcaddress {
    const ID: &'static str = "plcaddress";
    type Params = PlcaddressParams;
    type Reply = PlcaddressReply;
}

impl Generic for Plcaddress {
    const TITLE: &'static str = "PLC Addresses";

    fn run(p: PlcaddressParams, cx: &mut Cx<'_>) -> Result<Outcome<PlcaddressReply>, CmdError> {
        let dry = p.dry_run.unwrap_or(false);
        let doc = cx.doc;
        let AddressPlan { who, rack, card, tail, ops } = plan_address(doc, &input_of(&p))?;
        let rows_now = rack.map(|r| rows(doc, r)).unwrap_or_default();
        if ops.is_empty() {
            let reply = reply(false, 0, compare(&rows_now, &rows_now, card.or(rack)), format!("{who}: nothing to change."));
            return Ok(Outcome::answer(reply).echo_message());
        }
        let before = rack.map(|r| snapshot(doc, r)).unwrap_or_default();
        let said = move |doc: &Document, changed: bool| {
            let after = rack.map(|r| snapshot(doc, r)).unwrap_or_default();
            let moved = after.iter().filter(|(c, b)| before.get(c).is_some_and(|x| x.input != b.input || x.output != b.output)).count();
            let change = compare(&rows_now, &rack.map(|r| rows(doc, r)).unwrap_or_default(), card.or(rack));
            let mut parts = Vec::new();
            if !tail.is_empty() {
                parts.push(tail);
            }
            parts.push(format!("addresses of {moved} slot{} change", if moved == 1 { "" } else { "s" }));
            let mut message = format!("{who}: {}.", parts.join("; "));
            // What stays and what is shared after it, so that neither passes unsaid.
            for s in change.typed_said().iter().chain(change.twice.iter().take(MOST_SAID)) {
                message.push_str(&format!(" {}.", s.english()));
            }
            reply(changed, moved, change, message)
        };
        if dry {
            let after = applied(doc, &ops)?;
            return Ok(Outcome::answer(said(&after, false)).echo_message());
        }
        Ok(Outcome::edit_then("Addresses", ops, move |doc| said(doc, true)).echo_message())
    }
}

/// Most shared addresses the message names; the answer has them all.
const MOST_SAID: usize = 4;

fn reply(changed: bool, moved: usize, change: Change, message: String) -> PlcaddressReply {
    PlcaddressReply { changed, moved, typed: change.typed, twice: change.twice.iter().map(Sentence::english).collect(), slots: change.slots, message }
}

fn input_of(p: &PlcaddressParams) -> AddressInput {
    let text = |v: &Option<Option<TextOrNumber>>| v.clone().map(|v| v.map(|t| t.text()));
    AddressInput {
        rack: p.rack.clone(),
        card: p.card.clone(),
        style: p.style.map(|s| s.map(|s| s.0)),
        input_start: text(&p.input_start),
        output_start: text(&p.output_start),
        start: text(&p.start),
        size: text(&p.size),
        fix: p.fix.unwrap_or(false),
        clear: p.clear.unwrap_or(false),
        clear_typed: p.clear_typed.unwrap_or(false),
    }
}

/// `doc` with `ops` applied: a copy, for saying what they would do.
fn applied(doc: &Document, ops: &[Op]) -> Result<Document, CmdError> {
    let mut after = doc.clone();
    for op in ops {
        op.apply(&mut after)?;
    }
    Ok(after)
}

/// What `p` would do to its node's addresses; nothing is written.
///
/// # Errors
/// What the command refuses.
pub fn preview(doc: &Document, p: &PlcaddressParams) -> Result<Change, CmdError> {
    let plan = plan_address(doc, &input_of(p))?;
    let Some(node) = plan.rack else { return Ok(Change::default()) };
    Ok(compare(&rows(doc, node), &rows(&applied(doc, &plan.ops)?, node), plan.card.or(plan.rack)))
}
