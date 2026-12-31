//! The rules behind `linkdevices` and `unlinkdevices`.
//!
//! # Semantics
//! - A link says two different devices belong together, with a kind; the same two devices with the same kind are
//!   linked once. Deleting a device removes its links in the same transaction ([`unlink_ops`]),
//!   so undo restores them.
//!
//! The commands are generic ([`crate::commands::run`]). This module excludes any check that
//! reads a link (the interlock checks).

use ecad_model::naming::id::LinkId;
use ecad_model::objects::user::{DeviceLink, LinkKind};
use ecad_model::{DeviceId, Document, IdAllocator, Op};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;

/// Link devices `a` and `b` with `kind`: one `AddDeviceLink`.
///
/// # Errors
/// A device that is not there, a device linked to itself, or the same link already there.
pub(crate) fn plan_link(doc: &Document, ids: &mut IdAllocator, kind: LinkKind, a: DeviceId, b: DeviceId) -> Result<(LinkId, Vec<Op>), CmdError> {
    for d in [a, b] {
        if !doc.devices().contains_key(&d) {
            return Err(CmdError::not_found("device", format!("There is no device {d}.")));
        }
    }
    if a == b {
        return Err(CmdError::refused("A device cannot be linked to itself."));
    }
    let link = DeviceLink { kind, a, b };
    if doc.links_of(a).any(|(_, l)| l.same_as(&link)) {
        return Err(CmdError::refused(format!(
            "{} and {} are already linked ({}).",
            crate::devices::tags::tag_words(doc, a),
            crate::devices::tags::tag_words(doc, b),
            kind.label()
        )));
    }
    let id: LinkId = ids.fresh();
    Ok((id, vec![Op::AddDeviceLink { id, link }]))
}

/// Remove link `id`: one `RemoveDeviceLink`.
///
/// # Errors
/// No such link.
pub(crate) fn plan_unlink(doc: &Document, id: LinkId) -> Result<Vec<Op>, CmdError> {
    let link = doc.device_links().get(&id).ok_or_else(|| CmdError::not_found("device link", format!("There is no device link {id}.")))?;
    Ok(vec![Op::RemoveDeviceLink { id, link: *link }])
}

/// The `RemoveDeviceLink`s of every link naming one of the devices `ds`: deleting them goes after them.
pub(crate) fn unlink_ops(doc: &Document, ds: &std::collections::BTreeSet<DeviceId>) -> Vec<Op> {
    // A link between two of them is found from both.
    let links: std::collections::BTreeMap<_, _> = ds.iter().flat_map(|d| doc.links_of(*d)).collect();
    links.into_iter().map(|(id, l)| Op::RemoveDeviceLink { id, link: *l }).collect()
}

/// Links naming device `from` re-pointed at `into` (a merge of two devices): each is removed and
/// added again with the same id, or only removed when it would join `into` to itself or repeat a
/// link `into` already has.
pub(crate) fn repoint_ops(doc: &Document, from: DeviceId, into: DeviceId) -> Vec<Op> {
    let mut ops = Vec::new();
    let mut kept: Vec<DeviceLink> = doc.links_of(into).map(|(_, l)| *l).filter(|l| !l.names(from)).collect();
    for (id, l) in doc.links_of(from) {
        ops.push(Op::RemoveDeviceLink { id, link: *l });
        let swap = |d: DeviceId| if d == from { into } else { d };
        let moved = DeviceLink { kind: l.kind, a: swap(l.a), b: swap(l.b) };
        if moved.a != moved.b && !kept.iter().any(|k| k.same_as(&moved)) {
            kept.push(moved);
            ops.push(Op::AddDeviceLink { id, link: moved });
        }
    }
    ops
}

// ---------------------------------------------------------------------------------------------
// The commands (generic: crate::commands::run)

/// What joins the two devices.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Default, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum KindParam {
    /// They belong together: a breaker and the motor it protects, a drive and its brake resistor.
    #[default]
    BelongTogether,
    /// Two contactors that must not close together.
    MechanicalInterlock,
    /// An auxiliary contact block fitted to a device.
    AuxiliaryBlock,
}

impl From<KindParam> for LinkKind {
    fn from(k: KindParam) -> Self {
        match k {
            KindParam::BelongTogether => LinkKind::BelongTogether,
            KindParam::MechanicalInterlock => LinkKind::MechanicalInterlock,
            KindParam::AuxiliaryBlock => LinkKind::AuxiliaryBlock,
        }
    }
}

/// Links two devices and answers with the link's id.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LinkParams {
    /// What joins them; left out, they belong together.
    #[serde(default)]
    pub kind: KindParam,
    /// The two devices, each by tag or ID (`-Q01`).
    pub devices: [String; 2],
}

/// `linkdevices`' answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LinkReply {
    /// The new link.
    pub link: LinkId,
}
impl Reply for LinkReply {}

/// `linkdevices`: link two devices.
pub enum Link {}
impl Request for Link {
    const ID: &'static str = "linkdevices";
    type Params = LinkParams;
    type Reply = LinkReply;
}

impl Generic for Link {
    const TITLE: &'static str = "Link Devices";

    fn run(p: LinkParams, cx: &mut Cx<'_>) -> Result<Outcome<LinkReply>, CmdError> {
        let [a, b] = p.devices;
        let (a, b) = (crate::devices::tags::device_named(cx.doc, &a)?, crate::devices::tags::device_named(cx.doc, &b)?);
        let (link, ops) = plan_link(cx.doc, cx.ids, p.kind.into(), a, b)?;
        Ok(Outcome::edit("Link Devices", ops, LinkReply { link }))
    }
}

/// Removes a device link.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UnlinkParams {
    /// The link.
    pub link: LinkId,
}

/// `unlinkdevices`' answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct UnlinkReply {
    /// Whether the link was removed (always, when not refused).
    pub unlinked: bool,
}
impl Reply for UnlinkReply {}

/// `unlinkdevices`: remove a device link.
pub enum Unlink {}
impl Request for Unlink {
    const ID: &'static str = "unlinkdevices";
    type Params = UnlinkParams;
    type Reply = UnlinkReply;
}

impl Generic for Unlink {
    const TITLE: &'static str = "Unlink Devices";

    fn run(p: UnlinkParams, cx: &mut Cx<'_>) -> Result<Outcome<UnlinkReply>, CmdError> {
        let ops = plan_unlink(cx.doc, p.link)?;
        Ok(Outcome::edit("Unlink Devices", ops, UnlinkReply { unlinked: true }))
    }
}
