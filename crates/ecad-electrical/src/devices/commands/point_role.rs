//! `pointrole`: which side of its device a connection point is on (`supply` or `output`), for a
//! device that passes power through; `poles`: every pole of a protective device in one step.
//!
//! Excludes: seeding the role when a point is made ([`crate::symbols::seeds_role`]).

use ecad_model::{ConnectionPoint, ConnectionPointId, DeviceId, Document, Op, PointRole};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::Bounded;
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;

/// The most points of a side one call names.
const MAX_POINTS: usize = 128;

/// The role a point may be given, or none.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RoleWord {
    /// Where power comes in: a power supply's mains, a transformer's primary, a breaker's line side.
    Supply,
    /// Where power goes out to what it feeds: a power supply's +, a breaker's load side.
    Output,
}

impl From<RoleWord> for PointRole {
    fn from(r: RoleWord) -> PointRole {
        match r {
            RoleWord::Supply => PointRole::Supply,
            RoleWord::Output => PointRole::Output,
        }
    }
}

/// Sets which side of its device a connection point is on. A power supply's or transformer's points
/// start with the role their marking gives (`L`, `L1`–`L3`, `N`, `PE` and a transformer's `1…` are its
/// supply side, the rest its outputs), and so do a protective device's poles (`1`, `L1` the supply
/// side, `2`, `T1` an output). An auxiliary contact, a connector pin or a point added later starts with none. Leave
/// `role` out to clear it.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct PointroleParams {
    /// The device, by tag or ID (`-G01`).
    pub device: String,
    /// The connection point, by its label (`L1`, `+`).
    pub point: String,
    /// Its side: `supply` or `output`; left out, it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<RoleWord>,
}

/// What `pointrole` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct PointroleReply {
    /// Whether anything changed.
    pub changed: bool,
    /// The point as people write it (`-G01:L1`).
    pub point: String,
    /// Its role now: `supply`, `output`, or none.
    pub role: Option<RoleWord>,
}
impl Reply for PointroleReply {}

/// `pointrole`: set or clear a connection point's role.
pub enum Pointrole {}
impl Request for Pointrole {
    const ID: &'static str = "pointrole";
    type Params = PointroleParams;
    type Reply = PointroleReply;
}

/// The connection point of device `c` labelled `point` (its key when it has no label).
///
/// # Errors
/// The device has no such point.
pub(crate) fn point_named(doc: &Document, c: DeviceId, point: &str) -> Result<ConnectionPointId, CmdError> {
    let point = point.trim();
    doc.connection_points_of(c)
        .map(|(t, _)| t)
        .find(|t| crate::devices::merge::label_of(doc, *t) == point)
        .ok_or_else(|| CmdError::refused(format!("{} has no connection point {point}.", crate::devices::tags::tag_words(doc, c))))
}

/// The op setting point `t`'s role to `role`; none when it already has it.
pub(crate) fn set_role(doc: &Document, t: ConnectionPointId, role: Option<PointRole>) -> Option<Op> {
    let before = doc.connection_points().get(&t)?;
    (before.role != role).then(|| Op::ModifyConnectionPoint { id: t, before: before.clone(), after: ConnectionPoint { role, ..before.clone() } })
}

impl Generic for Pointrole {
    const TITLE: &'static str = "Point Role";

    fn run(p: PointroleParams, cx: &mut Cx<'_>) -> Result<Outcome<PointroleReply>, CmdError> {
        let c = crate::devices::tags::device_named(cx.doc, &p.device)?;
        let t = point_named(cx.doc, c, &p.point)?;
        let role = p.role.map(PointRole::from);
        let shown = format!("{}:{}", crate::devices::tags::tag_words(cx.doc, c), p.point.trim());
        let ops: Vec<Op> = set_role(cx.doc, t, role).into_iter().collect();
        let reply = PointroleReply { changed: !ops.is_empty(), point: shown.clone(), role: p.role };
        let label = match role {
            Some(r) => format!("Set {shown} to {}", ecad_model::Word::word(r)),
            None => format!("Clear the role of {shown}"),
        };
        Ok(Outcome::edit_if_any(label, ops, reply))
    }
}

/// Marks the poles of a protective device: the points it is fed at, and those that feed what it protects, in one step. The
/// first of one goes with the first of the other. A point named in neither keeps its side.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PolesParams {
    /// The device, by tag or ID (`-F01`).
    pub device: String,
    /// The points it is fed at, by their labels (`1`, `3`, `5`).
    pub fed_at: Bounded<String, 1, MAX_POINTS>,
    /// The points on its load side (`2`, `4`, `6`).
    pub feeds: Bounded<String, 1, MAX_POINTS>,
}

/// What `poles` answers.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct PolesReply {
    /// Whether anything changed.
    pub changed: bool,
}
impl Reply for PolesReply {}

/// `poles`: mark the poles of a protective device.
pub enum Poles {}
impl Request for Poles {
    const ID: &'static str = "poles";
    type Params = PolesParams;
    type Reply = PolesReply;
}

impl Generic for Poles {
    const TITLE: &'static str = "Mark Poles";

    fn run(p: PolesParams, cx: &mut Cx<'_>) -> Result<Outcome<PolesReply>, CmdError> {
        let c = crate::devices::tags::device_named(cx.doc, &p.device)?;
        let shown = crate::devices::tags::tag_words(cx.doc, c);
        if !crate::circuits::trace::is_protective_component(cx.doc, c) {
            return Err(CmdError::refused(format!("{shown} is not a protective device.")));
        }
        let mut sides = std::collections::BTreeMap::new();
        for (labels, role) in [(&p.fed_at.0, PointRole::Supply), (&p.feeds.0, PointRole::Output)] {
            for label in labels {
                point_named(cx.doc, c, label)?;
                if sides.insert(label.trim().to_string(), role).is_some_and(|before| before != role) {
                    return Err(CmdError::refused(format!("{shown}:{} is on one side only.", label.trim())));
                }
            }
        }
        // A point drawn again elsewhere has the same label.
        let points = cx.doc.connection_points_of(c).filter_map(|(t, _)| Some((t, *sides.get(&crate::devices::merge::label_of(cx.doc, t))?)));
        let ops: Vec<Op> = points.filter_map(|(t, role)| set_role(cx.doc, t, Some(role))).collect();
        let reply = PolesReply { changed: !ops.is_empty() };
        Ok(Outcome::edit_if_any(format!("Mark the poles of {shown}"), ops, reply))
    }
}
