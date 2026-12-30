//! `coreedit`: cores of one cable put in a pair or a group together or taken out of theirs, and given a size of their own.

use std::collections::BTreeSet;

use ecad_model::objects::wire::Wire;
use ecad_model::{Cable, CableId, Core, Document, Op};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::cables::cable_title;
use crate::cables::slash::MAX_CABLE_MEMBERS;
use crate::commands::input::{Bounded, TextOrNumber, nullable};
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::styles::cable::{MAX_GROUP, core_at};

/// Puts cores of a cable in a pair or a group together, or takes them out of theirs, and gives them a size of their own, in one
/// step.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CoreeditParams {
    /// The cable: an ID or a tag.
    pub cable: String,
    /// The cores, by label.
    pub cores: Bounded<String, 1, MAX_CABLE_MEMBERS>,
    /// Pair or group them under the next free number, or take them out of theirs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<Grouping>,
    /// The size of each, such as `2.5` or `14 AWG`; null: as the cable type.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub size: Option<Option<TextOrNumber>>,
}

/// What becomes of the cores' pair or group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Grouping {
    /// These two cores are a pair.
    Pair,
    /// These cores, two or more, are a group.
    Group,
    /// They are in no pair or group.
    None,
}

impl Grouping {
    /// Its step in History.
    fn title(self) -> &'static str {
        match self {
            Grouping::Pair => "Pair cores",
            Grouping::Group => "Group cores",
            Grouping::None => "Ungroup cores",
        }
    }
}

/// `coreedit`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CoreeditReply {
    /// The cable.
    pub cable: CableId,
    /// The number their pair or group was given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<u16>,
    /// Whether anything changed.
    pub changed: bool,
}
impl Reply for CoreeditReply {}

/// `coreedit`: change several cores of a cable at once.
pub enum Coreedit {}
impl Request for Coreedit {
    const ID: &'static str = "coreedit";
    type Params = CoreeditParams;
    type Reply = CoreeditReply;
}

impl Generic for Coreedit {
    const TITLE: &'static str = "Edit Cores";

    fn run(p: CoreeditParams, cx: &mut Cx<'_>) -> Result<Outcome<CoreeditReply>, CmdError> {
        let k = super::cables::cable_named(cx.doc, &p.cable)?;
        let cab = cx.doc.cables().get(&k).ok_or(CmdError::NotFound(ecad_model::Noun::Cable))?;
        let at = p.cores.0.iter().map(|label| core_at(cx.doc, k, cab, label)).collect::<Result<BTreeSet<usize>, _>>()?;
        let title = match (p.group, &p.size) {
            (Some(how), None) => how.title(),
            (None, Some(_)) => "Core size",
            (Some(_), Some(_)) => Self::TITLE,
            (None, None) => return Err(CmdError::input("`group` or `size` is required")),
        };
        let group = p.group.map(|how| number_for(cx.doc, k, cab, &at, how)).transpose()?;
        let size = TextOrNumber::nullable_text(p.size).map(|s| s.map(|s| crate::wires::by_hand::size(&s)).transpose()).transpose()?;
        let mut after = cab.clone();
        let mut ops: Vec<Op> = Vec::new();
        for (_, core) in after.cores.iter_mut().enumerate().filter(|(i, _)| at.contains(i)) {
            if let Some(group) = group {
                core.group = group;
            }
            let Some(size) = size else { continue };
            core.size = size;
            // A size typed on the core's wire would stand over the core's own.
            if let Some((id, before)) = core.wire().and_then(|w| Some((w, cx.doc.wires().get(&w)?))).filter(|(_, w)| w.size.is_some()) {
                ops.push(Op::ModifyWire { id, before: before.clone(), after: Wire { size: None, ..before.clone() } });
            }
        }
        ops.extend(Op::modify_cable(k, cab, after));
        let answer = CoreeditReply { cable: k, group: group.flatten(), changed: !ops.is_empty() };
        Ok(if ops.is_empty() { Outcome::answer(answer) } else { Outcome::edit(title, ops, answer) })
    }
}

/// The number the cores at `at` of cable `k` get when they are put together `how`; `None` for none.
///
/// # Errors
/// A pair that is not two cores, a group of fewer than two, or no number left.
fn number_for(doc: &Document, k: CableId, cab: &Cable, at: &BTreeSet<usize>, how: Grouping) -> Result<Option<u16>, CmdError> {
    let tag = || cable_title(doc, k);
    match how {
        Grouping::None => Ok(None),
        Grouping::Pair if at.len() != 2 => Err(CmdError::refused(format!("A pair is two cores of {}. Group takes more.", tag()))),
        Grouping::Group if at.len() < 2 => Err(CmdError::refused(format!("A group is two or more cores of {}.", tag()))),
        Grouping::Pair | Grouping::Group => {
            let none_left = || CmdError::refused(format!("{} has no pair or group number left, 1 to {MAX_GROUP}.", tag()));
            next_group(cab, at).map(Some).ok_or_else(none_left)
        }
    }
}

/// The lowest number no core of `cab` but those at `at` has.
fn next_group(cab: &Cable, at: &BTreeSet<usize>) -> Option<u16> {
    let taken: BTreeSet<u16> = cab.cores.iter().enumerate().filter(|(i, _)| !at.contains(i)).filter_map(|(_, c): (_, &Core)| c.group).collect();
    (1..=MAX_GROUP).find(|n| !taken.contains(n))
}
