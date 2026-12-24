//! `pointrole`: which side of its device a connection point is on (`supply` or `output`), for a
//! device that passes power through, and whether it is the + or the - of a DC device. The load tree reads
//! only the stored role, and Checks only the stored polarity.
//!
//! Excludes: seeding the role when a point is made ([`crate::symbols::seeds_role`]) and its polarity (its symbol's).

use ecad_model::{ConnectionPoint, ConnectionPointId, DeviceId, Document, Op, PointRole, Polarity};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;

/// The role a point may be given.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RoleWord {
    /// Where power comes in: a power supply's mains, a transformer's primary.
    Supply,
    /// Where power goes out to what it feeds.
    Output,
    /// Neither, or not known.
    None,
}

impl RoleWord {
    /// The word for `role`.
    pub fn of(role: Option<PointRole>) -> Self {
        match role {
            Some(PointRole::Supply) => RoleWord::Supply,
            Some(PointRole::Output) => RoleWord::Output,
            None => RoleWord::None,
        }
    }

    fn role(self) -> Option<PointRole> {
        match self {
            RoleWord::Supply => Some(PointRole::Supply),
            RoleWord::Output => Some(PointRole::Output),
            RoleWord::None => None,
        }
    }
}

/// The polarity a point may be given.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PolarityWord {
    /// The + of a DC device.
    Plus,
    /// The - of a DC device.
    Minus,
    /// Neither, or not known.
    None,
}

impl PolarityWord {
    /// The word for `polarity`.
    pub fn of(polarity: Option<Polarity>) -> Self {
        match polarity {
            Some(Polarity::Plus) => PolarityWord::Plus,
            Some(Polarity::Minus) => PolarityWord::Minus,
            None => PolarityWord::None,
        }
    }

    fn polarity(self) -> Option<Polarity> {
        match self {
            PolarityWord::Plus => Some(Polarity::Plus),
            PolarityWord::Minus => Some(Polarity::Minus),
            PolarityWord::None => None,
        }
    }
}

/// Sets which side of its device a connection point is on (`role`), and whether it is the + or the - of a DC
/// device (`polarity`). A power supply's or transformer's points start with the role their marking gives (`L`,
/// `L1`–`L3`, `N`, `PE` and a transformer's `1…` are its supply side, the rest its outputs), and every point with the
/// polarity its symbol gives it; a connector pin or a point added later starts with none. What is left out stays as it is;
/// `none` clears it. Checks lists a DC device whose + is on 0V or whose - is on 24V.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct PointroleParams {
    /// The device, by tag or ID (`-G01`).
    pub device: String,
    /// The connection point, by its label (`L1`, `+`).
    pub point: String,
    /// Its side: `supply`, `output` or `none`; left out, it stays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<RoleWord>,
    /// Its pole: `plus`, `minus` or `none`; left out, it stays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub polarity: Option<PolarityWord>,
}

/// What `pointrole` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct PointroleReply {
    /// Whether anything changed.
    pub changed: bool,
    /// The point as people write it (`-G01:L1`).
    pub point: String,
    /// Its role now.
    pub role: RoleWord,
    /// Its polarity now.
    pub polarity: PolarityWord,
}
impl Reply for PointroleReply {}

/// `pointrole`: set or clear a connection point's role and polarity.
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

impl Generic for Pointrole {
    const TITLE: &'static str = "Point Role";

    fn run(p: PointroleParams, cx: &mut Cx<'_>) -> Result<Outcome<PointroleReply>, CmdError> {
        let c = crate::devices::tags::device_named(cx.doc, &p.device)?;
        let t = point_named(cx.doc, c, &p.point)?;
        if p.role.is_none() && p.polarity.is_none() {
            return Err(CmdError::input("Give a `role`, a `polarity` or both."));
        }
        let shown = format!("{}:{}", crate::devices::tags::tag_words(cx.doc, c), p.point.trim());
        let before = cx.doc.connection_points().get(&t).ok_or(CmdError::refused("That connection point is gone."))?;
        let after = ConnectionPoint {
            role: p.role.map_or(before.role, RoleWord::role),
            polarity: p.polarity.map_or(before.polarity, PolarityWord::polarity),
            ..before.clone()
        };
        let mut said = Vec::new();
        if after.role != before.role {
            said.push(after.role.map_or("no side", |r| ecad_model::Word::word(r)));
        }
        if after.polarity != before.polarity {
            said.push(after.polarity.map_or("no polarity", Polarity::sign));
        }
        let label = format!("Set {shown} to {}", said.join(", "));
        let reply =
            PointroleReply { changed: !said.is_empty(), point: shown, role: RoleWord::of(after.role), polarity: PolarityWord::of(after.polarity) };
        let ops: Vec<Op> = (after != *before).then(|| Op::ModifyConnectionPoint { id: t, before: before.clone(), after }).into_iter().collect();
        Ok(Outcome::edit_if_any(label, ops, reply))
    }
}
