//! `busbar`: make drawn wires the runs of a busbar, join them to one, or turn them back into wires.
//!
//! A busbar is a device of type busbar (its tag, poles, rated current and part); a run is a wire whose
//! `busbar` names it. A run carries no wire number: the numbering pass skips it, and it gets its number
//! back when it is a wire again.
//!
//! Excludes: how a run is drawn and listed (the wire drawing and the wire list read the link).

use ecad_model::objects::devices::Busbar as BusbarData;
use ecad_model::{Device, DeviceId, DeviceType, Noun, Op, WireId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::{Bounded, nullable};
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;

/// Most wires one `busbar` call takes.
pub const MAX_RUNS: usize = 256;

/// Makes the given wires the runs of a busbar: a new one (the next `-WB` tag, or `tag`), or the busbar
/// `device`. With `device` null they are wires again. One transaction.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BusbarParams {
    /// The wires (IDs, as `wire` and the wire list give them): 1 to 256.
    pub wires: Bounded<WireId, 1, MAX_RUNS>,
    /// A new busbar's tag (`-WB3`); left out: the next free one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    /// The busbar to join (its device ID); null: turn the wires back into wires; left out: a new busbar.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub device: Option<Option<DeviceId>>,
}

/// What `busbar` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct BusbarReply {
    /// The busbar the wires are runs of now (none: they are wires again).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<DeviceId>,
    /// Its tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    /// Whether the busbar was made by this call.
    pub created: bool,
    /// How many wires changed.
    pub changed: usize,
}
impl Reply for BusbarReply {}

/// `busbar`: busbar runs.
pub enum Busbar {}
impl Request for Busbar {
    const ID: &'static str = "busbar";
    type Params = BusbarParams;
    type Reply = BusbarReply;
}

/// A new busbar tagged `tag`, or the next free one, and its tag as shown.
///
/// # Errors
/// A tag that does not read, or that something else has.
pub(crate) fn new_busbar(cx: &mut Cx<'_>, tag: Option<&str>) -> Result<(DeviceId, Device, String), CmdError> {
    let doc = cx.doc;
    let style = crate::defaults::print::tag_style(doc);
    let typed = match tag.map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => Some(ecad_model::naming::tag::enter(t, style)?),
        None => None,
    };
    let given = cx.tag_high.given(cx.ledger, typed, &crate::devices::tags::busbar_prefix(doc))?;
    if let Some(h) = crate::devices::tags::variable_holder(doc, &given.key(), None) {
        return Err(CmdError::refused(format!(
            "Tag {} is already used by {}. Choose another tag.",
            given.shown(),
            crate::devices::tags::holder_words_of(doc, h)
        )));
    }
    let device = crate::devices::with_given(Device { device_type: DeviceType::Busbar(BusbarData::default()), ..Device::default() }, &given)?;
    Ok((cx.ids.fresh(), device, given.shown()))
}

impl Generic for Busbar {
    const TITLE: &'static str = "Busbar";

    fn run(p: BusbarParams, cx: &mut Cx<'_>) -> Result<Outcome<BusbarReply>, CmdError> {
        let doc = cx.doc;
        let mut wires: Vec<WireId> = p.wires.0;
        wires.sort();
        wires.dedup();
        for w in &wires {
            doc.wires().get(w).ok_or(CmdError::NotFound(Noun::Wire))?;
            if let Some(k) = doc.cables_of(*w).first() {
                let tag = crate::devices::tags::cable_tag_shown_of(doc, *k).unwrap_or_else(|| "a cable".into());
                return Err(CmdError::refused(format!("That wire is a core of {tag}: a busbar run is a wire of its own.")));
            }
        }
        let mut ops = Vec::new();
        let (target, new_tag) = match p.device {
            Some(None) => (None, None),
            Some(Some(d)) => {
                if p.tag.is_some() {
                    return Err(CmdError::refused("Give `tag` for a new busbar only; an existing busbar keeps its tag."));
                }
                let dev = doc.devices().get(&d).ok_or(CmdError::NotFound(Noun::Device))?;
                if !matches!(dev.device_type, DeviceType::Busbar(_)) {
                    return Err(CmdError::refused(format!("{} is not a busbar.", crate::devices::tags::tag_words(doc, d))));
                }
                (Some(d), None)
            }
            None => {
                let (id, device, shown) = new_busbar(cx, p.tag.as_deref())?;
                ops.push(Op::CreateDevice { id, device });
                (Some(id), Some(shown))
            }
        };
        for w in &wires {
            let Some(before) = doc.wires().get(w) else { continue };
            if before.busbar == target {
                continue;
            }
            let mut after = before.clone();
            after.busbar = target;
            // A run carries no number; a wire again gets one from the numbering pass.
            after.number = None;
            ops.push(Op::ModifyWire { id: *w, before: before.clone(), after });
        }
        let changed = ops.iter().filter(|o| matches!(o, Op::ModifyWire { .. })).count();
        let created = new_tag.is_some();
        let tag = new_tag.or_else(|| target.map(|d| crate::devices::tags::tag_words(doc, d)));
        let label = match &tag {
            Some(t) => format!("Busbar {t}"),
            None => "Busbar runs back to wires".to_string(),
        };
        Ok(Outcome::edit_if_any(label, ops, BusbarReply { device: target, tag, created, changed }))
    }
}
