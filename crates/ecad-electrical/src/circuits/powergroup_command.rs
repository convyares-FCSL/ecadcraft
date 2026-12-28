//! `powergroup`: the project's diversity groups and their members, each change in one transaction.
//!
//! Excludes: the sums that apply the groups ([`super::budget`]).

use ecad_model::geometry::units::Percent;
use ecad_model::objects::power::{DiversityGroup, GroupName, OnAtOnce, PowerSettings};
use ecad_model::{DeviceId, Document, Op, ProjectSettings};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;

/// Sets the project's diversity groups: loads that are not all on at once. One form per call:
/// `{"name": "Valves", "on_at_once": 4}` or `{"name": "Valves", "factor": 70}` makes or changes a group;
/// `{"rename": "Valves", "to": "Solenoids"}` renames it and its members follow; `{"remove": "Valves"}`
/// removes it and its members leave it; `{"devices": ["-Y01", "-Y02"], "group": "Valves"}` puts devices
/// in a group (`"group": null` takes them out). Each is one transaction, undone by one undo.
///
/// A group needs `on_at_once` or `factor`, not both. Refused: a group that does not exist, a new name
/// already used, a device that does not exist, a count or factor out of range.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct PowergroupParams {
    /// The group to make or change (`Valves`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// At most this many members on at once, 1 to 10 000: the largest ones count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_at_once: Option<u32>,
    /// The members' sum times this share, in % (more than 0, at most 100).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub factor: Option<f64>,
    /// The group to rename (with `to`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rename: Option<String>,
    /// Its new name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// The group to remove; its members leave it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remove: Option<String>,
    /// Devices (tags or IDs) to put in `group`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub devices: Option<Vec<String>>,
    /// The group the `devices` join; null takes them out of any group.
    #[serde(default, deserialize_with = "crate::commands::input::nullable", skip_serializing_if = "Option::is_none")]
    #[schemars(with = "crate::commands::input::OrNull<String>")]
    pub group: Option<Option<String>>,
}

/// What `powergroup` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct PowergroupReply {
    /// Whether anything changed.
    pub changed: bool,
    /// The group's name now (none: removed, or devices taken out of their group).
    pub group: Option<String>,
    /// How it counts now: `4` or `70 %`.
    pub on_at_once: Option<String>,
    /// How many devices changed group.
    pub members: usize,
}
impl Reply for PowergroupReply {}

/// `powergroup`: make, change, rename or remove a diversity group, or set its members.
pub enum Powergroup {}
impl Request for Powergroup {
    const ID: &'static str = "powergroup";
    type Params = PowergroupParams;
    type Reply = PowergroupReply;
}

fn group_name(s: &str) -> Result<GroupName, CmdError> {
    let t = s.trim();
    if t.is_empty() {
        return Err(CmdError::refused("A diversity group needs a name."));
    }
    GroupName::new(t).map_err(|e| CmdError::refused(format!("Group name: {e}")))
}

/// The settings op, when they changed.
fn settings_op(doc: &Document, power: PowerSettings) -> Result<Option<Op>, CmdError> {
    if let Some(p) = power.problem() {
        return Err(CmdError::refused(format!("{}{}.", p.get(..1).unwrap_or_default().to_uppercase(), p.get(1..).unwrap_or_default())));
    }
    let before = doc.settings();
    if before.power == power {
        return Ok(None);
    }
    Ok(Some(Op::SetProjectSettings { before: before.clone(), after: ProjectSettings { power, ..before.clone() } }))
}

/// The ops moving device `c` into group `to` (none: out of any group), if it changes.
fn member_op(doc: &Document, c: DeviceId, to: Option<&GroupName>) -> Option<Op> {
    let before = doc.devices().get(&c)?;
    if before.datasheet.power.diversity_group.as_ref() == to {
        return None;
    }
    let mut after = before.clone();
    after.datasheet.power.diversity_group = to.cloned();
    Some(Op::ModifyDevice { id: c, before: before.clone(), after })
}

/// The devices in group `name` (case does not matter).
fn members_of(doc: &Document, name: &str) -> Vec<DeviceId> {
    doc.devices()
        .iter()
        .filter(|(_, d)| d.datasheet.power.diversity_group.as_ref().is_some_and(|g| g.as_str().eq_ignore_ascii_case(name.trim())))
        .map(|(c, _)| *c)
        .collect()
}

fn existing(doc: &Document, name: &str) -> Result<DiversityGroup, CmdError> {
    doc.settings().power.group(name).cloned().ok_or_else(|| CmdError::not_found("diversity group", format!("No diversity group {}.", name.trim())))
}

/// The ops and reply of one call.
fn plan(doc: &Document, p: &PowergroupParams) -> Result<(String, Vec<Op>, PowergroupReply), CmdError> {
    let forms = [p.name.is_some(), p.rename.is_some(), p.remove.is_some(), p.devices.is_some()].into_iter().filter(|x| *x).count();
    if forms != 1 {
        return Err(CmdError::input(
            "Give one of `name` (with `on_at_once` or `factor`), `rename` (with `to`), `remove`, or `devices` (with `group`).",
        ));
    }
    let mut power = doc.settings().power.clone();
    if let Some(name) = &p.name {
        let on = match (p.on_at_once, p.factor) {
            (Some(n), None) => OnAtOnce::Count(n),
            (None, Some(f)) => OnAtOnce::Factor(Percent(f)),
            _ => return Err(CmdError::input("Give `on_at_once` or `factor`, not both.")),
        };
        let name = group_name(name)?;
        match power.groups.iter_mut().find(|g| g.name.as_str().eq_ignore_ascii_case(name.as_str())) {
            Some(g) => g.on = on,
            None => power.groups.push(DiversityGroup { name: name.clone(), on }),
        }
        let ops: Vec<Op> = settings_op(doc, power)?.into_iter().collect();
        let reply = PowergroupReply { changed: !ops.is_empty(), group: Some(name.to_string()), on_at_once: Some(on.shown()), members: 0 };
        return Ok((format!("Set diversity group {name}"), ops, reply));
    }
    if let Some(from) = &p.rename {
        let old = existing(doc, from)?;
        let to = group_name(p.to.as_deref().ok_or(CmdError::input("Give the new name in `to`."))?)?;
        if !to.as_str().eq_ignore_ascii_case(old.name.as_str()) && power.group(to.as_str()).is_some() {
            return Err(CmdError::refused(format!("{to} is a diversity group already.")));
        }
        if let Some(g) = power.groups.iter_mut().find(|g| g.name == old.name) {
            g.name = to.clone();
        }
        let mut ops: Vec<Op> = settings_op(doc, power)?.into_iter().collect();
        let moved: Vec<Op> = members_of(doc, old.name.as_str()).into_iter().filter_map(|c| member_op(doc, c, Some(&to))).collect();
        let members = moved.len();
        ops.extend(moved);
        let reply = PowergroupReply { changed: !ops.is_empty(), group: Some(to.to_string()), on_at_once: Some(old.on.shown()), members };
        return Ok((format!("Rename diversity group {} to {to}", old.name), ops, reply));
    }
    if let Some(name) = &p.remove {
        let old = existing(doc, name)?;
        power.groups.retain(|g| g.name != old.name);
        let mut ops: Vec<Op> = settings_op(doc, power)?.into_iter().collect();
        let left: Vec<Op> = members_of(doc, old.name.as_str()).into_iter().filter_map(|c| member_op(doc, c, None)).collect();
        let members = left.len();
        ops.extend(left);
        let reply = PowergroupReply { changed: !ops.is_empty(), group: None, on_at_once: None, members };
        return Ok((format!("Remove diversity group {}", old.name), ops, reply));
    }
    let devices = p.devices.as_deref().unwrap_or_default();
    let group = match &p.group {
        Some(Some(g)) => Some(existing(doc, g)?),
        Some(None) => None,
        None => return Err(CmdError::input("Give the `group` the devices join, or null to take them out.")),
    };
    let mut ids = Vec::new();
    for d in devices {
        let c = crate::devices::tags::device_named(doc, d)?;
        if !ids.contains(&c) {
            ids.push(c);
        }
    }
    let ops: Vec<Op> = ids.iter().filter_map(|c| member_op(doc, *c, group.as_ref().map(|g| &g.name))).collect();
    let members = ops.len();
    let label = match &group {
        Some(g) => format!("Put {members} devices in diversity group {}", g.name),
        None => format!("Take {members} devices out of their diversity group"),
    };
    let reply = PowergroupReply {
        changed: !ops.is_empty(),
        group: group.as_ref().map(|g| g.name.to_string()),
        on_at_once: group.as_ref().map(|g| g.on.shown()),
        members,
    };
    Ok((label, ops, reply))
}

impl Generic for Powergroup {
    const TITLE: &'static str = "Diversity Group";

    fn run(p: PowergroupParams, cx: &mut Cx<'_>) -> Result<Outcome<PowergroupReply>, CmdError> {
        let (label, ops, reply) = plan(cx.doc, &p)?;
        Ok(Outcome::edit_if_any(label, ops, reply))
    }
}
