//! `pointwires`: how many wires a connection point of a device takes. Checks counts the wires on it against this, and
//! a wire joins at the point itself (a star) only while it takes more than two.
//!
//! Excludes: what a symbol's points start with ([`crate::symbols::builder`]).

use ecad_model::{Accepts, ConnectionPoint, ConnectionPointId, DeviceId, Document, Op};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;

/// Sets how many wires a connection point takes: two unless its symbol or this says otherwise. Checks lists a point with
/// more wires than it takes.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct PointwiresParams {
    /// The device, by tag or ID (`-X01`).
    pub device: String,
    /// The connection point, by its label (`L1`, `+`).
    pub point: String,
    /// How many wires it takes, 1 to 64.
    pub wires: u64,
}

/// What `pointwires` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct PointwiresReply {
    /// Whether anything changed.
    pub changed: bool,
    /// The point as people write it (`-G01:+`).
    pub point: String,
    /// How many wires it takes now.
    pub wires: usize,
}
impl Reply for PointwiresReply {}

/// `pointwires`: set how many wires a connection point takes.
pub enum Pointwires {}
impl Request for Pointwires {
    const ID: &'static str = "pointwires";
    type Params = PointwiresParams;
    type Reply = PointwiresReply;
}

/// A typed number of wires for the point called `point`.
///
/// # Errors
/// Fewer than one, or more than a point may take.
pub fn wires_taken(point: &str, n: u64) -> Result<Accepts, CmdError> {
    Accepts::new(n).ok_or_else(|| CmdError::refused(format!("{point} can take 1 to {} wires, not {n}.", Accepts::MAX)))
}

/// The ops making the points `ts` take `accepts` wires; none for a point that does already. Each is taken off and put
/// back under its own id in the same transaction, as a new label is, so its wires stay on it.
pub(crate) fn set_accepts(doc: &Document, ts: &[ConnectionPointId], accepts: Accepts) -> Vec<Op> {
    ts.iter()
        .filter_map(|t| Some((*t, doc.connection_points().get(t).filter(|x| x.accepts != accepts)?)))
        .flat_map(|(id, x)| {
            [
                Op::RemoveConnectionPoint { id, connection_point: x.clone() },
                Op::AddConnectionPoint { id, connection_point: ConnectionPoint { accepts, ..x.clone() } },
            ]
        })
        .collect()
}

/// The points of device `c` called `point`: more than one where a terminal shows one point on several sides.
pub(super) fn points_named(doc: &Document, c: DeviceId, point: &str) -> Result<Vec<ConnectionPointId>, CmdError> {
    super::point_role::point_named(doc, c, point)?;
    let called = |t: &ConnectionPointId| crate::devices::merge::label_of(doc, *t) == point.trim();
    Ok(doc.connection_points_of(c).map(|(t, _)| t).filter(called).collect())
}

impl Generic for Pointwires {
    const TITLE: &'static str = "Point Wires";

    fn run(p: PointwiresParams, cx: &mut Cx<'_>) -> Result<Outcome<PointwiresReply>, CmdError> {
        let c = crate::devices::tags::device_named(cx.doc, &p.device)?;
        let ts = points_named(cx.doc, c, &p.point)?;
        let shown = format!("{}:{}", crate::devices::tags::tag_words(cx.doc, c), p.point.trim());
        let accepts = wires_taken(&shown, p.wires)?;
        let ops = set_accepts(cx.doc, &ts, accepts);
        let label = format!("Set {shown} to take {}", crate::cables::slash::wires(accepts.get()));
        let reply = PointwiresReply { changed: !ops.is_empty(), point: shown, wires: accepts.get() };
        Ok(Outcome::edit_if_any(label, ops, reply))
    }
}
