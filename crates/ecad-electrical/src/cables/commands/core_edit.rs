//! `coreedit`: cores of one cable put in a pair or a group together, or taken out of theirs.

use std::collections::BTreeSet;

use ecad_model::{Cable, CableId, Core, Op};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::cables::cable_title;
use crate::cables::slash::MAX_CABLE_MEMBERS;
use crate::commands::input::Bounded;
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::styles::cable::{MAX_GROUP, core_at};

/// Puts cores of a cable in a pair or a group together, or takes them out of theirs, in one step.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CoreeditParams {
    /// The cable: an ID or a tag.
    pub cable: String,
    /// The cores, by label.
    pub cores: Bounded<String, 1, MAX_CABLE_MEMBERS>,
    /// Pair or group them under the next free number, or take them out of theirs.
    pub group: Grouping,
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
    /// The number of their pair or group now; none when they are in none.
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
        let group = match p.group {
            Grouping::None => None,
            Grouping::Pair if at.len() != 2 => {
                return Err(CmdError::refused(format!("A pair is two cores of {}. Group takes more.", cable_title(cx.doc, k))));
            }
            Grouping::Group if at.len() < 2 => {
                return Err(CmdError::refused(format!("A group is two or more cores of {}.", cable_title(cx.doc, k))));
            }
            Grouping::Pair | Grouping::Group => Some(
                next_group(cab, &at)
                    .ok_or_else(|| CmdError::refused(format!("{} has no pair or group number left, 1 to {MAX_GROUP}.", cable_title(cx.doc, k))))?,
            ),
        };
        let mut after = cab.clone();
        for (_, core) in after.cores.iter_mut().enumerate().filter(|(i, _)| at.contains(i)) {
            core.group = group;
        }
        let ops: Vec<Op> = Op::modify_cable(k, cab, after).into_iter().collect();
        let answer = CoreeditReply { cable: k, group, changed: !ops.is_empty() };
        Ok(if ops.is_empty() { Outcome::answer(answer) } else { Outcome::edit(p.group.title(), ops, answer) })
    }
}

/// The lowest number no core of `cab` but those at `at` has.
fn next_group(cab: &Cable, at: &BTreeSet<usize>) -> Option<u16> {
    let taken: BTreeSet<u16> = cab.cores.iter().enumerate().filter(|(i, _)| !at.contains(i)).filter_map(|(_, c): (_, &Core)| c.group).collect();
    (1..=MAX_GROUP).find(|n| !taken.contains(n))
}
