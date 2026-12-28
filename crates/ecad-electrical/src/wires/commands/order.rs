//! `wireorder`: the order a net is wired in, changed by a person. A connection point is put after another one, a T is
//! turned to its next way, or the order goes back to the one the lines give. Generic ([`crate::commands::run`]).
//!
//! It refuses nothing for the number of wires a point then has: the checks say that.

use ecad_model::connectivity::wire_order::{Order, reorder};
use ecad_model::connectivity::wire_run::Run;
use ecad_model::naming::id::NetId;
use ecad_model::{ConnectionPointId, Document, IdAllocator, Noun, RouteId, WireId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::connect::EndParam;
use super::wires::{NetChoice, chosen_net};
use crate::commands::input::nullable;
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::wires::words::point_words;

/// Changes the order a net is wired in, one of three ways: `connection_point` with `after` moves that point,
/// `line` with `end` turns the T there to its next way, `automatic` clears a chosen order.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct WireorderParams {
    /// The connection point to move; with `automatic`, a point of the net.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_point: Option<ConnectionPointId>,
    /// The connection point of the same net it is wired after, or null to put it first.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub after: Option<Option<ConnectionPointId>>,
    /// The drawn line that ends on another line at the T to turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<RouteId>,
    /// Which end of `line` is the T.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<EndParam>,
    /// True puts the order back to the one the lines give.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub automatic: Option<bool>,
    /// With `automatic`: a wire of the net.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire: Option<WireId>,
    /// With `automatic`: the net's wire number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<String>,
}

/// One connection point of a run.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct RunPoint {
    /// The connection point.
    pub connection_point: ConnectionPointId,
    /// It in words (`-K01:A1`).
    pub label: String,
    /// The connection point it is wired from (none: the first).
    pub from: Option<ConnectionPointId>,
}

/// The order wires are run in, point by point.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct WireRun {
    /// The points in order, each wired from an earlier one.
    pub points: Vec<RunPoint>,
    /// Whether a person chose the order; otherwise it follows the lines.
    pub chosen: bool,
}

impl WireRun {
    /// The run of net `net` as shown.
    pub fn of(doc: &Document, net: NetId) -> WireRun {
        let run = Run::of(doc, net);
        let points = run.stops.iter().map(|s| RunPoint { connection_point: s.point, label: point_words(doc, s.point), from: s.from }).collect();
        WireRun { points, chosen: run.chosen }
    }
}

/// What `wireorder` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct WireorderReply {
    /// The order now.
    pub run: WireRun,
    /// Whether it changed.
    pub changed: bool,
}
impl Reply for WireorderReply {}

/// `wireorder`: change the order a net is wired in.
pub enum Wireorder {}
impl Request for Wireorder {
    const ID: &'static str = "wireorder";
    type Params = WireorderParams;
    type Reply = WireorderReply;
}

impl Generic for Wireorder {
    const TITLE: &'static str = "Wire Order";

    fn run(p: WireorderParams, cx: &mut Cx<'_>) -> Result<Outcome<WireorderReply>, CmdError> {
        let doc = cx.doc;
        let (net, order, label) = match (p.connection_point, p.after, p.line, p.end, p.automatic) {
            (Some(point), Some(after), None, None, None) => {
                let net = net_at(doc, point)?;
                let run = Run::of(doc, net);
                if after.is_some_and(|a| !run.stops.iter().any(|s| s.point == a)) {
                    return Err(CmdError::refused("The two connection points are not on one net."));
                }
                let Some(moved) = run.moved(point, after) else {
                    return Ok(Outcome::answer(WireorderReply { run: WireRun::of(doc, net), changed: false }));
                };
                (net, Order::Chosen { first: moved.first().unwrap_or(point), pairs: moved.pairs() }, "Change wire order")
            }
            (None, None, Some(line), Some(end), None) => {
                let (net, pairs) = crate::wires::tee_marks::turned(
                    doc,
                    line,
                    match end {
                        EndParam::A => 0,
                        EndParam::B => 1,
                    },
                )?;
                let first = Run::of(doc, net).first().ok_or(CmdError::NotFound(Noun::Net))?;
                (net, Order::Chosen { first, pairs }, "Turn T")
            }
            (point, None, None, None, Some(true)) => {
                let net = match (p.wire, point) {
                    (Some(w), _) => doc.wires().get(&w).ok_or(CmdError::NotFound(Noun::Wire))?.net,
                    (None, Some(t)) => net_at(doc, t)?,
                    (None, None) => {
                        let key = chosen_net(doc, &NetChoice { conductor: None, connection_point: None, number: p.number })?;
                        let wire = doc.connectivity().net(key).and_then(|n| n.first_conductor()).and_then(|w| doc.wires().get(&w));
                        wire.ok_or(CmdError::NotFound(Noun::Net))?.net
                    }
                };
                (net, Order::Automatic, "Automatic wire order")
            }
            _ => return Err(CmdError::input("Give `connection_point` and `after`, or `line` and `end`, or `automatic`: true with a net.")),
        };
        let ops = reorder(doc, net, order, IdAllocator::seeded(cx.ids.fresh::<WireId>().0 as u64));
        let changed = !ops.is_empty();
        Ok(Outcome::edit_then(label, ops, move |doc| WireorderReply { run: WireRun::of(doc, net), changed }))
    }
}

/// The net of the wires at `t`.
fn net_at(doc: &Document, t: ConnectionPointId) -> Result<NetId, CmdError> {
    let wire = doc.ends_at(t).first().and_then(|(w, _)| doc.wires().get(w));
    wire.map(|w| w.net).ok_or(CmdError::refused("No wire ends on that connection point."))
}
