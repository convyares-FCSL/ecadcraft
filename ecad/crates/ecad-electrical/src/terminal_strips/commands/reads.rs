//! The reads of the terminal strips: `stripplan` and `cablecores`. Both are generic ([`crate::commands::run`]),
//! one definition each ([`Stripplan`], [`Cablecores`]): they read the report models, answer with the plan types
//! ([`super::plan`]) and record nothing.

use ecad_model::{CableId, DeviceId, Noun, WireId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::plan::{self, CablecoresReply, CoreRow, CoreState, StripplanReply};
use crate::commands::run::{Access, Cx, Generic, Outcome, Pages, Request};
use crate::error::CmdError;
use crate::terminal_strips::commands::terminal_strips as rules;
use crate::terminal_strips::strip_model::StripData;

/// Every strip's terminal blocks, drawn and spare, in tag order, paged by rows: `after` rows are skipped and at
/// most `limit` returned; a strip split across pages carries `first_row`, `total` counts the rows and `next` is
/// the next `after`. Read only.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StripplanParams {
    /// Only this strip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strip: Option<DeviceId>,
    /// At most this many rows (500, at most 5000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
    /// Skip this many rows (the `next` of the last call).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<u64>,
    /// Gap rows, markers and jumper bars (default true).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accessories: Option<bool>,
}

/// `stripplan`: the terminal plan.
pub enum Stripplan {}
impl Request for Stripplan {
    const ID: &'static str = "stripplan";
    type Params = StripplanParams;
    type Reply = StripplanReply;
}

impl Generic for Stripplan {
    const TITLE: &'static str = "Terminal Plan";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn run(p: StripplanParams, cx: &mut Cx<'_>) -> Result<Outcome<StripplanReply>, CmdError> {
        let limit = p.limit.map_or(crate::reports::DEFAULT_LIMIT, |n| usize::try_from(n).unwrap_or(usize::MAX)).clamp(1, crate::reports::MAX_LIMIT);
        let after = p.after.map_or(0, |n| usize::try_from(n).unwrap_or(usize::MAX));
        let accessories = p.accessories.unwrap_or(true);
        let doc = cx.doc;
        let style = doc.settings().reference_style();
        let o = cx.derived.reports(doc);
        let shown: Vec<&StripData> = match p.strip {
            Some(c) => vec![o.strips.get(c).ok_or(CmdError::NotFound(Noun::TerminalStrip))?],
            None => o.sorted_strips(),
        };
        let lens: Vec<usize> = shown.iter().map(|d| if accessories { d.rows.len() + d.acc.gap_rows() } else { d.rows.len() }).collect();
        let page = rules::plan_page(&lens, after, limit);
        let strips =
            page.parts.iter().filter_map(|(i, first, end)| shown.get(*i).map(|d| plan::strip_plan(d, style, *first, *end, accessories))).collect();
        Ok(Outcome::answer(StripplanReply { strips, total: page.total, fields: plan::plan_fields(), next: page.next }))
    }
}

/// A cable's offered cores: used, spare and over. Read only.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CablecoresParams {
    /// The cable.
    pub cable: CableId,
}

/// `cablecores`: a cable's cores.
pub enum Cablecores {}
impl Request for Cablecores {
    const ID: &'static str = "cablecores";
    type Params = CablecoresParams;
    type Reply = CablecoresReply;
}

impl Generic for Cablecores {
    const TITLE: &'static str = "Cable Cores";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn run(p: CablecoresParams, cx: &mut Cx<'_>) -> Result<Outcome<CablecoresReply>, CmdError> {
        let k = p.cable;
        let doc = cx.doc;
        let o = cx.derived.reports(doc);
        let row = o.cable_row(k).cloned().ok_or(CmdError::NotFound(ecad_model::Noun::Cable))?;
        let style = doc.settings().reference_style();
        let count = &row.count;
        let member = |i: usize, label: Option<String>, state: CoreState| {
            let w: Option<WireId> = row.members.get(i).copied();
            let wire = w.and_then(|w| o.wire(w)).and_then(|r| r.wire_number.clone());
            // A core is a chain of members through continuations, From to To.
            let (from, to) = o.chain_ends(&row, i, style);
            CoreRow { label, state, wire: w, wire_number: wire, from, to }
        };
        // The rows are the cable's core chains, each with its stored label.
        let stored = |i: usize| row.member_cores.get(i).cloned().flatten();
        let cores = match &count.offer {
            Some(offer) => offer
                .iter()
                .map(|label| match count.matched.iter().position(|m| m.as_deref() == Some(label.as_str())) {
                    Some(i) => member(i, Some(label.clone()), CoreState::Used),
                    // A spare core has no ends.
                    None => CoreRow { label: Some(label.clone()), state: CoreState::Spare, wire: None, wire_number: None, from: None, to: None },
                })
                .collect(),
            None => (0..row.members.len()).map(|i| member(i, stored(i), CoreState::Used)).collect(),
        };
        let over = count.over.iter().map(|i| member(*i, stored(*i), CoreState::Over)).collect();
        Ok(Outcome::answer(CablecoresReply {
            cable: k,
            tag: row.tag.clone(),
            offer: count.offer_text.clone(),
            source: count.source,
            used: count.used(),
            spare: count.offer.as_ref().map(|_| count.spare.clone()),
            cores,
            over,
        }))
    }
}
