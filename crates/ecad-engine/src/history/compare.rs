//! Compare: what changed between two issued revisions, or between one and the project as it stands.
//!
//! # Semantics
//! - `comparerevisions` reads the states asked for, each from its nearest snapshot and the few steps after it
//!   ([`super::points::issued_state`]), never the whole history, and keeps them for the session: an edit made while Compare
//!   is open is compared without reading them again. `closecompare` drops them.
//! - The changes are worked out when asked for ([`Project::compared_rows`]) and never stored
//!   ([`ecad_electrical::releases::compare`]).

use std::collections::BTreeSet;
use std::sync::Arc;

use ecad_canvas::{CommandSpec, Session};
use ecad_electrical::CmdError;
use ecad_electrical::commands::run::{Reply, Request};
use ecad_electrical::releases::compare::{Kind, Row, rows};
use ecad_electrical::releases::revisions;
use ecad_electrical::reports::kept::ReportModels;
use ecad_model::{Document, PageId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::in_any_page;
use crate::commands::input::{Command, Typed, typed};
use crate::pages::commands::sheets::next_view_id;
use crate::project::Project;

/// Most changes a reply lists when it does not say how many.
const DEFAULT_LIMIT: usize = 500;

/// The commands of this module with a typed input.
pub(crate) const TYPED: &[Typed] = &[Typed::of::<Comparerevisions>(), Typed::of::<Closecompare>()];

/// The commands this module adds.
pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new(Comparerevisions::ID, "Compare Revisions", typed::<Comparerevisions>).noundo(),
        CommandSpec::new(Closecompare::ID, "Close Compare", typed::<Closecompare>).noundo(),
    ]
}

/// An issued revision as Compare holds it.
#[derive(Debug, Clone)]
pub struct Compared {
    /// The revision, as the project writes it.
    pub rev: String,
    /// The project as it was issued.
    pub doc: Arc<Document>,
}

/// The two states compared. Session only.
#[derive(Debug, Clone)]
pub struct Comparison {
    pub from: Compared,
    /// The later revision; `None`: the project as it stands.
    pub to: Option<Compared>,
    /// Distinct for every comparison opened in this process.
    pub id: u64,
}

impl Project {
    /// The changes between the two states Compare holds; `None` while it is closed.
    pub fn compared_rows(&self) -> Option<Vec<Row>> {
        let c = self.display.comparison.as_ref()?;
        Some(rows(&c.from.doc, c.to.as_ref().map_or(self.ledger.document(), |t| &t.doc)))
    }
}

impl Project {
    /// The pages that are not as they were in the newest issued revision, with that revision: those with a change on them,
    /// those added since, and each report whose content now differs. `None` when none is issued.
    ///
    /// # Errors
    /// The revision's state could not be read.
    pub fn pages_changed_since_issue(&self) -> Result<Option<(String, BTreeSet<PageId>)>, CmdError> {
        use ecad_electrical::pages::generated::{LAYER, kind_of};
        let doc = self.ledger.document();
        let Some(newest) = revisions::issued(doc).into_iter().next() else { return Ok(None) };
        let from = issued(self, newest.rev())?;
        let mut changed: BTreeSet<PageId> = rows(&from.doc, doc).into_iter().filter_map(|r| r.page).collect();
        let was = self.derived().report_models(&from.doc);
        let now = self.derived().page_reports(doc);
        let content = |doc: &Document, page: PageId, reports: Option<&ReportModels>| -> Vec<_> {
            let parts = crate::pages::generated::parts_of(doc, page, reports);
            parts.into_iter().filter(|p| p.layer == LAYER).map(|p| p.kind).collect()
        };
        for page in doc.pages().keys().copied() {
            let new = !from.doc.pages().contains_key(&page);
            if new || kind_of(doc, page).is_some() && content(&from.doc, page, was.as_ref()) != content(doc, page, now) {
                changed.insert(page);
            }
        }
        Ok(Some((from.rev, changed)))
    }
}

/// Lists what changed between two issued revisions, or between one and the project as it stands: what was added, removed or
/// moved, and each field with what it was and is. Read only; records nothing.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ComparerevisionsParams {
    /// The issued revision to compare from (any case).
    pub from: String,
    /// The issued revision to compare with; left out: the project as it stands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// Most changes to list (default 500); `total` counts them all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<usize>,
}

/// One change.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ComparedChange {
    /// The page it is drawn on; none for something drawn nowhere.
    pub page: Option<PageId>,
    /// That page's number.
    pub page_number: String,
    /// What changed, in words: `Wire 24V-05`.
    pub thing: String,
    /// Added, removed, moved or changed.
    pub change: Kind,
    /// Which field; blank when the whole thing was added, removed or moved.
    pub field: String,
    /// What it was; blank when it was not set.
    pub was: String,
    /// What it is; blank when it is not set.
    pub now: String,
}

/// What changed.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ComparerevisionsReply {
    /// The revision compared from.
    pub from: String,
    /// The revision compared with; none: the project as it stands.
    pub to: Option<String>,
    /// How many changes there are.
    pub total: usize,
    /// The changes, in book order.
    pub changes: Vec<ComparedChange>,
}
impl Reply for ComparerevisionsReply {}

/// `comparerevisions`: what changed between two revisions.
pub enum Comparerevisions {}
impl Request for Comparerevisions {
    const ID: &'static str = "comparerevisions";
    type Params = ComparerevisionsParams;
    type Reply = ComparerevisionsReply;
}

/// The project as issued at `rev`: the state Compare or a revision opened read-only holds already, else read.
pub(super) fn issued(p: &Project, rev: &str) -> Result<Compared, CmdError> {
    let row = revisions::issued(p.ledger.document()).into_iter().find(|r| r.rev().eq_ignore_ascii_case(rev.trim()));
    let row = row.ok_or_else(|| CmdError::refused(format!("Rev {} has not been issued.", rev.trim())))?;
    let name = row.rev().to_string();
    let held = p.display.comparison.as_ref().and_then(|c| [Some(&c.from), c.to.as_ref()].into_iter().flatten().find(|x| x.rev == name));
    if let Some(held) = held {
        return Ok(held.clone());
    }
    let value = row.rev_value.ok_or_else(|| CmdError::refused("That row has no rev."))?;
    let (_, _, doc) = super::points::issued_state(p, value).map_err(CmdError::from)?;
    Ok(Compared { rev: name, doc: Arc::new(doc) })
}

impl Command for Comparerevisions {
    fn run(params: ComparerevisionsParams, s: &mut Session) -> Result<ComparerevisionsReply, CmdError> {
        in_any_page(s, |p, _| {
            let from = issued(p, &params.from)?;
            let to = params.to.as_deref().map(|t| issued(p, t)).transpose()?;
            let (from_rev, to_rev) = (from.rev.clone(), to.as_ref().map(|t| t.rev.clone()));
            p.display.comparison = Some(Comparison { from, to, id: next_view_id() });
            let all = p.compared_rows().unwrap_or_default();
            let total = all.len();
            let changes = all
                .into_iter()
                .take(params.limit.unwrap_or(DEFAULT_LIMIT))
                .map(|r| ComparedChange {
                    page: r.page,
                    page_number: r.page_shown,
                    thing: r.thing.english(),
                    change: r.kind,
                    field: r.field,
                    was: r.was,
                    now: r.now,
                })
                .collect();
            Ok(ComparerevisionsReply { from: from_rev, to: to_rev, total, changes })
        })
    }
}

/// Closes Compare, dropping the revisions it holds.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
#[schemars(extend("properties" = {}))]
pub struct ClosecompareParams {}

/// What `closecompare` closed.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ClosecompareReply {
    /// The revision compared from (none: Compare was closed).
    pub closed: Option<String>,
}
impl Reply for ClosecompareReply {}

/// `closecompare`: drop the comparison.
pub enum Closecompare {}
impl Request for Closecompare {
    const ID: &'static str = "closecompare";
    type Params = ClosecompareParams;
    type Reply = ClosecompareReply;
}

impl Command for Closecompare {
    fn run(_: ClosecompareParams, s: &mut Session) -> Result<ClosecompareReply, CmdError> {
        in_any_page(s, |p, _| Ok(ClosecompareReply { closed: p.display.comparison.take().map(|c| c.from.rev) }))
    }
}
