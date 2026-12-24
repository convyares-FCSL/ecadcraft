//! `plcmaketags`: make the PLC variables of the channels. The rules are
//! [`crate::plc::signals`]; the command is generic ([`crate::commands::run`]), one definition ([`Plcmaketags`]).

use ecad_model::DeviceId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::tag_cards;
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::plc::signals::make_tags_ops;

/// Fills the empty PLC variables of a slot's (or a node's slots') used and reserved channels from their descriptions, in
/// one transaction.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlcmaketagsParams {
    /// The slot: an ID or a tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<String>,
    /// Every slot of this node: an ID or a tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rack: Option<String>,
}

/// `plcmaketags`' answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlcmaketagsReply {
    /// How many tags were made.
    pub made: usize,
    /// The slots that got PLC variables, with how many each.
    pub cards: Vec<CardTags>,
    /// Whether anything changed.
    pub changed: bool,
    /// What to tell the person.
    pub message: String,
}
impl Reply for PlcmaketagsReply {}

/// How many PLC variables a slot got.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CardTags {
    /// The slot.
    pub card: DeviceId,
    /// How many tags it got.
    pub made: usize,
}

/// `plcmaketags`: make the PLC variables of the channels.
pub enum Plcmaketags {}
impl Request for Plcmaketags {
    const ID: &'static str = "plcmaketags";
    type Params = PlcmaketagsParams;
    type Reply = PlcmaketagsReply;
}

impl Generic for Plcmaketags {
    const TITLE: &'static str = "Make PLC Variables";

    fn run(p: PlcmaketagsParams, cx: &mut Cx<'_>) -> Result<Outcome<PlcmaketagsReply>, CmdError> {
        let doc = cx.doc;
        let (cards, who) = tag_cards(doc, p.card.as_deref(), p.rack.as_deref())?;
        let (ops, counts) = make_tags_ops(doc, &cards);
        let made: usize = counts.iter().map(|(_, n)| *n).sum();
        if made == 0 {
            let message = format!("Every used channel of {who} has a PLC variable or no description to make one from.");
            return Ok(Outcome::answer(PlcmaketagsReply { made: 0, cards: Vec::new(), changed: false, message }).echo_message());
        }
        let cards: Vec<CardTags> = counts.iter().filter(|(_, n)| *n > 0).map(|(c, n)| CardTags { card: *c, made: *n }).collect();
        let t = if made == 1 { "PLC variable" } else { "PLC variables" };
        let message = format!("Made {made} {t} on {who}.");
        Ok(Outcome::edit("Make PLC variables", ops, PlcmaketagsReply { made, cards, changed: true, message }).echo_message())
    }
}
