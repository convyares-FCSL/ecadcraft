//! `plcoverview`: a PLC node put down on a drawn page as its overview. What it shows is [`crate::plc::drawn_overview`].

use ecad_model::{AidId, DeviceId, ItemId, PageId, RepresentationId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::{MAX_COORD, OUT_OF_RANGE, Point};
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::devices::tags::tag_words;
use crate::error::CmdError;
use crate::plc::{drawn_overview, node};

/// Puts a PLC node down on a drawn page as its overview: its slots side by side, each with its type, its tag and the page it
/// is drawn on. The overview follows the node, and joins no wire. One transaction.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlcoverviewParams {
    /// The node: an ID or a tag.
    pub node: String,
    /// Where the top left corner of its first slot goes, on the sheet. The node's heading is above it.
    pub at: Point,
    /// The page (default: the active page).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
}

/// `plcoverview`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlcoverviewReply {
    /// The node.
    pub node: DeviceId,
    /// Its tag.
    pub tag: String,
    /// The overview's aid.
    pub aid: AidId,
    /// Its representation.
    pub representation: RepresentationId,
    /// The item at that corner, which moves and erases the whole.
    pub item: ItemId,
    /// What to tell the person.
    pub message: String,
}
impl Reply for PlcoverviewReply {}

/// `plcoverview`: a node's overview on a drawn page.
pub enum Plcoverview {}
impl Request for Plcoverview {
    const ID: &'static str = "plcoverview";
    type Params = PlcoverviewParams;
    type Reply = PlcoverviewReply;
}

impl Generic for Plcoverview {
    const TITLE: &'static str = "Place PLC Node Overview";

    fn run(p: PlcoverviewParams, cx: &mut Cx<'_>) -> Result<Outcome<PlcoverviewReply>, CmdError> {
        let at = p.at.0;
        if !(at.x.abs() <= MAX_COORD && at.y.abs() <= MAX_COORD) {
            return Err(CmdError::refused(OUT_OF_RANGE));
        }
        let node = node::node_named(cx.doc, &p.node)?;
        let page = p.page.or(cx.page).ok_or(CmdError::refused("no active page"))?;
        if !cx.doc.pages().contains_key(&page) {
            return Err(CmdError::NotFound(ecad_model::Noun::Page));
        }
        let planned = drawn_overview::plan(cx.ids, page, cx.plain.clone(), node, at);
        let tag = tag_words(cx.doc, node);
        let message = format!("Placed the overview of {tag}.");
        let reply = PlcoverviewReply { node, tag, aid: planned.aid, representation: planned.rep, item: planned.item, message };
        Ok(Outcome::edit("Place PLC node overview", planned.ops, reply).echo_message())
    }
}
