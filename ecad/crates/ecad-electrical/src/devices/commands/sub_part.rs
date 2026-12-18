//! `subpart`: make a device a sub-part of another device, named by it (`-B07 X01`), or make it a
//! device of its own again ([`ecad_model::objects::sub_part`]).
//!
//! Excludes: how the full name prints ([`crate::devices::tags::tag_shown_of`]) and deleting a parent
//! with its sub-parts ([`crate::devices::commands::devices`]).

use ecad_model::objects::sub_part::{PartOf, name_key, sub_name};
use ecad_model::{DeviceId, Document, Op};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::devices::tags::{device_named, tag_words};
use crate::error::CmdError;

/// Makes a device a sub-part of another device: a connector on a sensor, a card in a rack, a
/// part that belongs to its device and prints with it (`-B07 X01`). A sub-part has no tag of its own:
/// a tag it had is dropped, and Renumber leaves it alone. Leave `of` out to make it a device of its
/// own again (it then has no tag until one is given). One name names one sub-part of a device; a
/// sub-part has no sub-parts of its own.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct SubpartParams {
    /// The device that belongs to another, by tag, by its printed name (`-B07 X01`) or by ID.
    pub device: String,
    /// The device it belongs to, by tag or ID (`-B07`); left out, it belongs to none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<String>,
    /// Its name there: 1 to 16 characters with no spaces, dots or colons (`X01`, `Slot02`). Needed with `of`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// What `subpart` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct SubpartReply {
    /// Whether anything changed.
    pub changed: bool,
    /// The device as it prints now (`-B07 X01`; `(no tag)` once it belongs to none).
    pub device: String,
    /// How it printed before.
    pub was: String,
}
impl Reply for SubpartReply {}

/// `subpart`: set or clear the device a device belongs to.
pub enum Subpart {}
impl Request for Subpart {
    const ID: &'static str = "subpart";
    type Params = SubpartParams;
    type Reply = SubpartReply;
}

/// Refusal of a sub-part's own tag.
pub const SUB_PART_TAG: &str = "A sub-part is named by its device and has no tag of its own: change its name with subpart.";

/// The `part_of` device `c` would get from `of` and `name`, every rule checked.
///
/// # Errors
/// A missing name, a bad name, a device of itself, a parent that is a sub-part, a device with
/// sub-parts of its own, or a name the parent already uses.
pub fn part_of(doc: &Document, c: DeviceId, of: Option<&str>, name: Option<&str>) -> Result<Option<PartOf>, CmdError> {
    let Some(of) = of.map(str::trim).filter(|o| !o.is_empty()) else { return Ok(None) };
    let parent = device_named(doc, of)?;
    let name = sub_name(name.unwrap_or_default()).map_err(CmdError::refused)?;
    if parent == c {
        return Err(CmdError::refused(format!("{} cannot be a sub-part of itself.", tag_words(doc, c))));
    }
    if doc.devices().get(&parent).is_some_and(|p| p.part_of.is_some()) {
        return Err(CmdError::refused(format!("{} is itself a sub-part: a sub-part belongs to a device of its own.", tag_words(doc, parent))));
    }
    if doc.sub_parts_of(c).next().is_some() {
        return Err(CmdError::refused(format!("{} has sub-parts of its own, so it cannot be a sub-part.", tag_words(doc, c))));
    }
    let taken = doc
        .sub_parts_of(parent)
        .filter(|s| *s != c)
        .find(|s| doc.devices().get(s).and_then(|d| d.part_of.as_ref()).is_some_and(|p| name_key(p.name.as_str()) == name_key(name.as_str())));
    if let Some(s) = taken {
        return Err(CmdError::refused(format!("{} already has a sub-part {name}: {}.", tag_words(doc, parent), tag_words(doc, s))));
    }
    Ok(Some(PartOf { device: parent, name }))
}

/// The op making device `c` a sub-part of `of` named `name` (a tag it had is dropped), or a device of
/// its own when `of` is `None`; `None` when nothing changes.
///
/// # Errors
/// As [`part_of`]; no such device.
pub fn plan(doc: &Document, c: DeviceId, of: Option<&str>, name: Option<&str>) -> Result<Option<Op>, CmdError> {
    let before = doc.devices().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
    let part_of = part_of(doc, c, of, name)?;
    // A sub-part's tag is its parent's: one it had is dropped.
    let tag = if part_of.is_some() { ecad_model::naming::tag::TagSlot::None } else { before.tag.clone() };
    let after = ecad_model::Device { part_of: part_of.map(Box::new), tag, ..before.clone() };
    Ok((after != *before).then(|| Op::ModifyDevice { id: c, before: before.clone(), after }))
}

/// The `setprop` keys of a device's sub-part relation: its device (by tag or ID, empty for none) and its name there.
pub const PART_OF_KEY: &str = "part_of";
/// See [`PART_OF_KEY`].
pub const PART_NAME_KEY: &str = "part_name";

/// The `setprop` form of [`plan`] for [`PART_OF_KEY`] and [`PART_NAME_KEY`]: setting its device keeps
/// its name, or names it by its own tag (`-X03` is `X03`) when it had none; setting its name needs its device.
///
/// # Errors
/// As [`plan`]; a name on a device that belongs to none; a device with no name and no tag.
pub(crate) fn setprop_plan(doc: &Document, c: DeviceId, key: &str, typed: Option<&str>) -> Result<Option<Op>, CmdError> {
    let d = doc.devices().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
    let typed = typed.map(str::trim).filter(|t| !t.is_empty());
    if key == PART_OF_KEY {
        let name = match (&d.part_of, d.tag()) {
            (Some(p), _) => p.name.to_string(),
            (None, Some(t)) => t.trim_start_matches('-').to_string(),
            (None, None) if typed.is_none() => String::new(),
            (None, None) => return Err(CmdError::refused("Give it a name with subpart: it has no tag to name it by.")),
        };
        return plan(doc, c, typed, Some(&name));
    }
    let Some(p) = &d.part_of else {
        return Err(CmdError::refused("Set the device it belongs to (Part of) first."));
    };
    if typed.is_none() {
        return Err(CmdError::refused("A sub-part has a name: clear Part of to make it a device of its own."));
    }
    plan(doc, c, Some(&p.device.hex()), typed)
}

impl Generic for Subpart {
    const TITLE: &'static str = "Sub-part";

    fn run(p: SubpartParams, cx: &mut Cx<'_>) -> Result<Outcome<SubpartReply>, CmdError> {
        let c = device_named(cx.doc, &p.device)?;
        let before = cx.doc.devices().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
        if p.of.is_none() && p.name.is_some() {
            return Err(CmdError::refused("A name needs the device it belongs to (`of`)."));
        }
        let part_of = part_of(cx.doc, c, p.of.as_deref(), p.name.as_deref())?;
        let was = tag_words(cx.doc, c);
        let ops: Vec<Op> = plan(cx.doc, c, p.of.as_deref(), p.name.as_deref())?.into_iter().collect();
        let now = match &part_of {
            Some(po) => format!("{}{}{}", tag_words(cx.doc, po.device), crate::defaults::print::sub_separator(cx.doc), po.name),
            None if before.part_of.is_some() => "(no tag)".to_string(),
            None => was.clone(),
        };
        let label = match &part_of {
            Some(_) => format!("Sub-part {now}"),
            None => format!("{was} belongs to no device"),
        };
        let reply = SubpartReply { changed: !ops.is_empty(), device: now, was };
        Ok(Outcome::edit_if_any(label, ops, reply))
    }
}
