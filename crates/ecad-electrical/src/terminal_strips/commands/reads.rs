//! The reads of the terminal strips: `stripplan` and `cablecores`. Both are generic ([`crate::commands::run`]),
//! one definition each ([`Stripplan`], [`crate::cables::commands::cores::Cablecores`]): they read the report models, answer with the plan types
//! ([`super::plan`]) and record nothing.

use ecad_model::{DeviceId, Noun};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::plan::{self, StripplanReply};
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
        let strips = page
            .parts
            .iter()
            .filter_map(|(i, first, end)| shown.get(*i).map(|d| plan::strip_plan(doc, d, style, *first, *end, accessories)))
            .collect();
        Ok(Outcome::answer(StripplanReply { strips, total: page.total, fields: plan::plan_fields(), next: page.next }))
    }
}
