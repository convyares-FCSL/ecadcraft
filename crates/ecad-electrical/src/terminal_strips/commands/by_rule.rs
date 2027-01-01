//! `placebyrule`: places the end stops, end plates and partitions the strips' rule asks for ([`crate::terminal_strips::rule`]).

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::devices::{GapItem, TerminalStrip};
use ecad_model::{DeviceId, StripItemId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::checks::Sentence;
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::terminal_strips::accessories::Acc;
use crate::terminal_strips::rule::{Rule, counted, due, said};

/// Places the end stops, end plates and partitions the strips' rule asks for. What the rule placed before goes where it
/// belongs now or is taken off; what a person placed stays. The rule is set in Settings (`setdefault` with
/// `terminal_block.rule.end_stops`, `.end_plates`, `.between_potentials` or `.between_types`). One transaction.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlacebyruleParams {
    /// The strips.
    pub strips: Vec<DeviceId>,
}

/// What `placebyrule` did to one strip.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Followed {
    pub strip: DeviceId,
    /// The accessories put on, each by its word (`end_stop`).
    pub placed: BTreeMap<String, usize>,
    /// Those of the rule taken off.
    pub removed: BTreeMap<String, usize>,
}

/// `placebyrule`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlacebyruleReply {
    /// One entry per strip, in the order asked.
    pub strips: Vec<Followed>,
    /// What to tell the person.
    pub message: String,
}

impl Reply for PlacebyruleReply {}

/// `placebyrule`: the strips' end stops, end plates and partitions, as their rule says.
pub enum Placebyrule {}

impl Request for Placebyrule {
    const ID: &'static str = "placebyrule";
    type Params = PlacebyruleParams;
    type Reply = PlacebyruleReply;
}

impl Generic for Placebyrule {
    const TITLE: &'static str = "Place End Stops, End Plates and Partitions by Rule";

    fn run(p: PlacebyruleParams, cx: &mut Cx<'_>) -> Result<Outcome<PlacebyruleReply>, CmdError> {
        let doc = cx.doc;
        if p.strips.is_empty() {
            return Err(CmdError::input("Name the strips with `strips`."));
        }
        let pages = crate::reports::PageCx::of(doc);
        let (mut ops, mut out, mut lines, mut seen) = (Vec::new(), Vec::new(), Vec::new(), BTreeSet::new());
        for c in p.strips.into_iter().filter(|c| seen.insert(*c)) {
            let tag = crate::devices::tags::tag_words(doc, c);
            let strip = crate::terminal_strips::strip_of(doc, c).ok_or_else(|| CmdError::refused(format!("{tag} is not a terminal strip.")))?;
            let rule = Rule::of(doc, c);
            let has = strip.items.iter().any(|i| i.as_accessory().is_some_and(|a| a.by_rule));
            if !rule.is_set() && !has {
                return Err(CmdError::refused(format!(
                    "No rule is set for {tag}. Tick what a strip gets in Settings, Terminals and connectors, first."
                )));
            }
            let data = crate::terminal_strips::strip_model::strip_data(doc, c, &crate::reports::kept::ReportModels::default(), &pages);
            let after = due(rule, &data.rows, &data.acc.jumper_bars).placed(strip, cx.ids);
            let by_rule = |s: &TerminalStrip| -> BTreeMap<StripItemId, GapItem> {
                s.items.iter().filter_map(|i| Some((i.id, i.as_accessory().filter(|a| a.by_rule)?.item.clone()))).collect()
            };
            let (was, now) = (by_rule(strip), by_rule(&after));
            let placed = counted(now.iter().filter(|(id, _)| !was.contains_key(id)).map(|(_, i)| i.clone()));
            let removed = counted(was.iter().filter(|(id, _)| !now.contains_key(id)).map(|(_, i)| i.clone()));
            let words = |of: &BTreeMap<Acc, usize>| said(of).iter().map(Sentence::english).collect::<Vec<_>>().join(", ");
            lines.push(match (placed.is_empty(), removed.is_empty()) {
                (true, true) => format!("{tag} has all its rule asks for."),
                (false, true) => format!("Placed on {tag}: {}.", words(&placed)),
                (true, false) => format!("Taken off {tag}: {}.", words(&removed)),
                (false, false) => format!("Placed on {tag}: {}. Taken off: {}.", words(&placed), words(&removed)),
            });
            let keyed = |of: BTreeMap<Acc, usize>| of.into_iter().map(|(a, n)| (a.to_string(), n)).collect();
            out.push(Followed { strip: c, placed: keyed(placed), removed: keyed(removed) });
            ops.extend(super::accessories::strip_op(doc, c, after));
        }
        let message = lines.join(" ");
        Ok(Outcome::edit_if_any(
            "Place end stops, end plates and partitions by rule",
            ops,
            PlacebyruleReply { strips: out, message: message.clone() },
        )
        .echo(Some(message)))
    }
}
