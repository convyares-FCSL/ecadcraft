//! `labels`: the labels to print for the wires, cable cores, cables, terminals, strips and devices, as rows
//! ([`crate::reports::labels`]). It writes no file: the files are the person's, written in **Report ▸ Labels**.

use ecad_model::Word;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::lists::Paging;
use crate::commands::request::{Reply, Request};
use crate::commands::run::{Access, Cx, Generic, Outcome, Pages};
use crate::error::CmdError;
use crate::reports::Row;
use crate::reports::labels::{LabelKind, LabelOf, Scope, WireLabel};

/// The most of one label that are printed.
pub const MAX_QUANTITY: u32 = 99;

/// The labels to print, one row for each: how many there are of every kind and, with `kind`, a page of that kind's rows.
/// Changes nothing in the project.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct LabelsParams {
    /// What the labels go on. Absent: only how many there are of each kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<LabelKind>,
    /// Only the labels in this location and the locations inside it (its designation or id). Absent: the whole project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// What the label of a wire's or core's end says: `number` (default), or `number_and_target`, its number and the
    /// connection point this end goes on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire_label: Option<WireLabel>,
    /// How many of each label to print, 1 to 99 (default 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quantity: Option<u32>,
    /// At most this many rows (default 500, at most 5000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
    /// Skip this many rows (the `next` a previous call gave).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<u64>,
}

/// How many labels of one kind there are.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct LabelCount {
    /// What they go on.
    pub kind: LabelKind,
    /// The labels, one for each row.
    pub labels: usize,
    /// The wires, cores, cables, terminals, strips or devices with no number or tag, and so no label.
    pub unnamed: usize,
}

/// The answer of `labels`.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct LabelsReply {
    /// How many there are of each kind.
    pub counts: Vec<LabelCount>,
    /// The rows of this page (of `kind`).
    pub rows: Vec<Row<LabelOf>>,
    /// How many rows `kind` has.
    pub total: usize,
    /// The `after` of the next page (absent: this is the last).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<usize>,
}
impl Reply for LabelsReply {}

/// `labels`: the labels to print.
pub enum LabelsCmd {}
impl Request for LabelsCmd {
    const ID: &'static str = "labels";
    type Params = LabelsParams;
    type Reply = LabelsReply;
}

impl Generic for LabelsCmd {
    const TITLE: &'static str = "Labels";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn run(p: LabelsParams, cx: &mut Cx<'_>) -> Result<Outcome<LabelsReply>, CmdError> {
        let quantity = p.quantity.unwrap_or(1);
        if !(1..=MAX_QUANTITY).contains(&quantity) {
            return Err(CmdError::refused(format!("`quantity` is 1 to {MAX_QUANTITY}: how many of each label to print.")));
        }
        let scope = Scope::of(cx.doc, p.location.as_deref(), p.wire_label.unwrap_or_default())?;
        let pg = Paging::of(p.limit, p.after, None, None);
        let o = cx.derived.reports(cx.doc);
        let mut out = LabelsReply { counts: Vec::new(), rows: Vec::new(), total: 0, next: None };
        for kind in LabelKind::ALL {
            let labels = o.labels(cx.doc, *kind, &scope);
            out.counts.push(LabelCount { kind: *kind, labels: labels.rows.len(), unnamed: labels.unnamed });
            if p.kind == Some(*kind) {
                out.total = labels.rows.len();
                out.next = (pg.after.saturating_add(pg.limit) < out.total).then(|| pg.after + pg.limit);
                let page = labels.rows.get(pg.after..).unwrap_or_default();
                let page = page.get(..pg.limit).unwrap_or(page);
                let ids = page.iter().map(|r| r.of.clone()).collect();
                out.rows = crate::reports::rows(&o.label_table(*kind, page, quantity), kind.columns(), ids)?;
            }
        }
        Ok(Outcome::answer(out))
    }
}
