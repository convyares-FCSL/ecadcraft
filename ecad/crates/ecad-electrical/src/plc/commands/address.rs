//! `plcaddress`: a rack's address style and starts, a card's pinned
//! start. The rules are [`crate::plc::address`] and [`super::plan_address`]; the command is
//! generic ([`crate::commands::run`]), one definition ([`Plcaddress`]).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize, Serializer};

use super::{AddressInput, plan_address};
use crate::commands::input::{Said, TextOrNumber, nullable};
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::plc::address::*;

/// A PLC rack's addressing (`{rack, style?, input_start?, output_start?, fix?, clear?}`) or one card's (`{card, style?,
/// start?, size?}`). One transaction.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlcaddressParams {
    /// The rack: an ID or a tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rack: Option<String>,
    /// The card (without `rack`): an ID or a tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<String>,
    /// The rack's address style (null: the project's), or with `card` the card's own, over its rack's (null: the rack's).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none", serialize_with = "style_word")]
    pub style: Option<Option<Said<Style>>>,
    /// The rack's first input byte; null: the default.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub input_start: Option<Option<TextOrNumber>>,
    /// The rack's first output byte; null: the default.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub output_start: Option<Option<TextOrNumber>>,
    /// The card's pinned start byte; null unpins it.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub start: Option<Option<TextOrNumber>>,
    /// The card's size in bytes; null: by its type.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub size: Option<Option<TextOrNumber>>,
    /// Pin every card of the rack at its current start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fix: Option<bool>,
    /// Unpin every card of the rack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clear: Option<bool>,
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
    /// Whether anything changed.
    pub changed: bool,
    /// How many cards' addresses change.
    pub moved: usize,
    /// What to tell the person.
    pub message: String,
}
impl Reply for PlcaddressReply {}

/// `plcaddress`: a rack's or a card's addressing.
pub enum Plcaddress {}
impl Request for Plcaddress {
    const ID: &'static str = "plcaddress";
    type Params = PlcaddressParams;
    type Reply = PlcaddressReply;
}

impl Generic for Plcaddress {
    const TITLE: &'static str = "PLC Addresses";

    fn run(p: PlcaddressParams, cx: &mut Cx<'_>) -> Result<Outcome<PlcaddressReply>, CmdError> {
        let text = |v: Option<Option<TextOrNumber>>| v.map(|v| v.map(|t| t.text()));
        let input = AddressInput {
            rack: p.rack,
            card: p.card,
            style: p.style.map(|s| s.map(|s| s.0)),
            input_start: text(p.input_start),
            output_start: text(p.output_start),
            start: text(p.start),
            size: text(p.size),
            fix: p.fix.unwrap_or(false),
            clear: p.clear.unwrap_or(false),
        };
        let doc = cx.doc;
        let plan = plan_address(doc, &input)?;
        let who = plan.who;
        if plan.ops.is_empty() {
            return Ok(Outcome::answer(PlcaddressReply { changed: false, moved: 0, message: format!("{who}: nothing to change.") }).echo_message());
        }
        let rack = plan.rack;
        let before = rack.map(|r| snapshot(doc, r)).unwrap_or_default();
        let tail = plan.tail;
        Ok(Outcome::edit_then("Addresses", plan.ops, move |doc| {
            let after = rack.map(|r| snapshot(doc, r)).unwrap_or_default();
            let moved = after.iter().filter(|(c, b)| before.get(c).is_some_and(|x| x.input != b.input || x.output != b.output)).count();
            let mut parts = Vec::new();
            if !tail.is_empty() {
                parts.push(tail);
            }
            parts.push(format!("addresses of {moved} card{} change", if moved == 1 { "" } else { "s" }));
            let message = format!("{who}: {}.", parts.join("; "));
            PlcaddressReply { changed: true, moved, message }
        })
        .echo_message())
    }
}
