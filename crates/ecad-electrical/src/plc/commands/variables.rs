//! `plcmakevariables`: make the PLC variables of the channels. The rules are
//! [`crate::plc::signals`]; the command is generic ([`crate::commands::run`]), one definition ([`Plcmakevariables`]).

use ecad_model::DeviceId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::variable_slots;
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::plc::signals::make_variables_ops;

/// Fills the empty PLC variables of a slot's (or a node's slots') used and reserved channels from their descriptions, in
/// one transaction.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlcmakevariablesParams {
    /// The slot: an ID or a tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<String>,
    /// Every slot of this node: an ID or a tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
}

/// `plcmakevariables`' answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlcmakevariablesReply {
    /// How many PLC variables were made.
    pub made: usize,
    /// The slots that got PLC variables, with how many each.
    pub slots: Vec<SlotVariables>,
    /// Whether anything changed.
    pub changed: bool,
    /// What to tell the person.
    pub message: String,
}
impl Reply for PlcmakevariablesReply {}

/// How many PLC variables a slot got.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SlotVariables {
    /// The slot.
    pub slot: DeviceId,
    /// How many PLC variables it got.
    pub made: usize,
}

/// `plcmakevariables`: make the PLC variables of the channels.
pub enum Plcmakevariables {}
impl Request for Plcmakevariables {
    const ID: &'static str = "plcmakevariables";
    type Params = PlcmakevariablesParams;
    type Reply = PlcmakevariablesReply;
}

impl Generic for Plcmakevariables {
    const TITLE: &'static str = "Make PLC Variables";

    fn run(p: PlcmakevariablesParams, cx: &mut Cx<'_>) -> Result<Outcome<PlcmakevariablesReply>, CmdError> {
        let doc = cx.doc;
        let (slots, who) = variable_slots(doc, p.slot.as_deref(), p.node.as_deref())?;
        let (ops, counts) = make_variables_ops(doc, &slots);
        let made: usize = counts.iter().map(|(_, n)| *n).sum();
        if made == 0 {
            let message = format!("Every used channel of {who} has a PLC variable or no description to make one from.");
            return Ok(Outcome::answer(PlcmakevariablesReply { made: 0, slots: Vec::new(), changed: false, message }).echo_message());
        }
        let slots: Vec<SlotVariables> = counts.iter().filter(|(_, n)| *n > 0).map(|(c, n)| SlotVariables { slot: *c, made: *n }).collect();
        let t = if made == 1 { "PLC variable" } else { "PLC variables" };
        let message = format!("Made {made} {t} on {who}.");
        Ok(Outcome::edit("Make PLC variables", ops, PlcmakevariablesReply { made, slots, changed: true, message }).echo_message())
    }
}
