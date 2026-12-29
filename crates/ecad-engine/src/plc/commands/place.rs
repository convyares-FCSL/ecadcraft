//! `plcplace`: a slot put down on the open page, its channels side by side with the terminals that go with them. All of
//! them that no page draws yet, or those from one to another: the rest can go down later, here or on another page.
//!
//! What stands where in the row is [`ecad_electrical::plc::commands::page`], as on a page of the slot's own (`plcpage`).

use std::collections::BTreeSet;

use ecad_canvas::Session;
use ecad_electrical::CmdError;
use ecad_electrical::commands::input::{MAX_COORD, OUT_OF_RANGE, Point, TextOrNumber};
use ecad_electrical::commands::run::{Reply, Request};
use ecad_electrical::plc::channels::{channels_words, first_number};
use ecad_electrical::plc::commands::{channel_number, page as rules};
use ecad_electrical::plc::draw::Stand;
use ecad_electrical::wires::{cut_words, dropped};
use ecad_model::{ConnectionPointId, DeviceId, Op, RouteId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::Command;
use crate::commands::{in_project, plain_style};

/// The edge of a slot its terminals stand on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Edge {
    Top,
    Bottom,
}

impl Edge {
    pub(crate) fn stand(self) -> Stand {
        match self {
            Edge::Top => Stand::TOP,
            Edge::Bottom => Stand::BOTTOM,
        }
    }

    pub(crate) fn of(stand: Stand) -> Edge {
        if stand == Stand::BOTTOM { Edge::Bottom } else { Edge::Top }
    }
}

/// Puts a PLC slot down on the open page: its channels not drawn yet side by side, with the terminals and supplies that go
/// with them. With `from` and `to`, only those channels; the others stay to be placed. A terminal on the end of a wire, or
/// on a wire, is joined to it. One transaction.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlcplaceParams {
    /// The slot: an ID or a tag.
    pub slot: String,
    /// Where its first terminal goes, on the sheet.
    pub at: Point,
    /// The first channel to put down, by its number as shown (absent: the slot's first).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<TextOrNumber>,
    /// The last channel to put down (absent: the slot's last).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<TextOrNumber>,
    /// The edge its terminals stand on (absent: as the channels drawn already, else as the project's settings say).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terminals: Option<Edge>,
}

/// `plcplace`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlcplaceReply {
    /// The slot.
    pub slot: DeviceId,
    /// Its tag.
    pub tag: String,
    /// The channels put down, by number as shown.
    pub channels: Vec<u32>,
    /// The channels still to place.
    pub left: Vec<u32>,
    /// What to tell the person.
    pub message: String,
}
impl Reply for PlcplaceReply {}

/// `plcplace`: a slot put down on the open page.
pub enum Plcplace {}
impl Request for Plcplace {
    const ID: &'static str = "plcplace";
    type Params = PlcplaceParams;
    type Reply = PlcplaceReply;
}

impl Command for Plcplace {
    fn run(params: PlcplaceParams, s: &mut Session) -> Result<PlcplaceReply, CmdError> {
        let at = params.at.0;
        if !(at.x.abs() <= MAX_COORD && at.y.abs() <= MAX_COORD) {
            return Err(CmdError::refused(OUT_OF_RANGE));
        }
        let number = |t: &Option<TextOrNumber>| t.as_ref().map(|t| channel_number(&t.text())).transpose();
        let (from, to) = (number(&params.from)?, number(&params.to)?);
        let reply = in_project(s, |p, pg, page| {
            let doc = p.ledger.document();
            let pc = rules::page_slot(doc, &params.slot)?;
            let first = first_number(doc, pc.slot);
            let index = |n: u32| {
                n.checked_sub(first).filter(|i| *i < pc.n).ok_or_else(|| match pc.n {
                    0 => CmdError::refused(format!("{} has no channels.", pc.tag)),
                    all => CmdError::refused(format!("{} has no channel {n}: its channels are {first} to {}.", pc.tag, first + all - 1)),
                })
            };
            let range = (from.map_or(Ok(0), index)?, to.map_or(Ok(u32::MAX), index)?);
            let (row, left) = rules::part(doc, &pc, range)?;
            let stand = match params.terminals {
                Some(Edge::Bottom) if pc.n == 0 => {
                    return Err(CmdError::refused(format!("{} has terminals on both edges: it stands one way up.", pc.tag)));
                }
                Some(e) => e.stand(),
                None => rules::stand_now(doc, &pc),
            };
            let style = plain_style(p);
            let mut used = ecad_electrical::devices::placing::labels_of(doc, pc.slot);
            let mut ops = Vec::new();
            let place = rules::RowAt { at, stand };
            rules::plan_row(&p.ledger, &mut p.ids, &mut p.indexes.tag_high, page, &style, &pc, &row, place, &mut used, &mut ops)?;
            let channels = row.channels;
            let joined = dropped::join(&mut p.ledger, &mut p.ids, page, &ops)?;
            let not_joined = cut_words::not_cut(&joined);
            ops.extend(joined.ops);
            ecad_electrical::pages::erase::merge_route_edits(&mut ops);
            let points: Vec<ConnectionPointId> =
                ops.iter().filter_map(|op| if let Op::AddConnectionPoint { id, .. } = op { Some(*id) } else { None }).collect();
            p.apply_edit(pg, Self::ID, "Place PLC slot", ops)?;
            let doc = p.ledger.document();
            let wires: BTreeSet<RouteId> = points.into_iter().flat_map(|t| doc.routes_at(t)).collect();
            let wires = match wires.len() {
                0 => String::new(),
                1 => " Joined to 1 wire.".to_string(),
                n => format!(" Joined to {n} wires."),
            };
            let not_joined = not_joined.map(|why| format!(" {why}")).unwrap_or_default();
            let still = if left.is_empty() { String::new() } else { format!(" Still to place: {}.", channels_words(first, &left)) };
            let what = if channels.is_empty() { String::new() } else { format!(" {}", channels_words(first, &channels)) };
            let message = format!("Placed {}{what}.{wires}{not_joined}{still}", pc.tag);
            let shown = |v: &[u32]| v.iter().map(|i| i + first).collect();
            Ok(PlcplaceReply { slot: pc.slot, tag: pc.tag, channels: shown(&channels), left: shown(&left), message })
        })?;
        s.echo(reply.message.clone());
        Ok(reply)
    }
}
