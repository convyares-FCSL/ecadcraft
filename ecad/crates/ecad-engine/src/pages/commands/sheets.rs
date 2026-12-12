//! The revision commands that need the session: `issuerevision` (it may
//! Finalise numbering as a transaction of its own first), `openrevision`, `closerevision` and
//! `undoissue`. Page and project properties, folders and the pending revision are generic
//! ([`ecad_electrical::pages::commands`]).
//!
//! Page number, `=`/`+` overrides, sheet and folder are page properties; title, drawing number,
//! customer, status, defaults and revisions are project properties; folders
//! are typed; the sheet and page-number step are project settings.
//!
//! Each command is a thin shim: its params struct reads the JSON, the rules in
//! [`ecad_electrical::pages::commands::sheets`] decide, and the shim commits the ops and answers with its
//! typed reply.

use std::sync::Arc;

use cadcraft_engine::{CommandSpec, Session};
use ecad_electrical::CmdError;
use ecad_electrical::commands::run::{Reply, Request};
use ecad_electrical::pages::commands::sheets::{self as rules, RevisionFields, revision_fields};
use ecad_model::document::book::Book;
use ecad_model::{Document, FolderId, Op, Page, PageId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::{Command, Typed};
use crate::commands::{in_any_page, in_project};
use crate::project::Project;
use ecad_electrical::commands::input::nullable;
use ecad_electrical::pages::commands::sheets::IssuePlan;
use ecad_electrical::releases::revisions;

/// A revision opened read-only: the project as it was when the revision was
/// issued, built once on request. Session only; dropped by `closerevision`.
#[derive(Debug, Clone)]
pub struct RevisionView {
    pub rev: String,
    pub date: String,
    /// The transaction it names.
    pub at: u64,
    pub doc: Arc<Document>,
    /// The point bar's text when this is a point of the history (`showpoint`), not an
    /// issued revision opened from Revisions.
    pub bar: Option<String>,
    /// Distinct for every view opened in this process (the panel re-reads its pages when it moves).
    pub id: u64,
}

impl RevisionView {
    /// The refusal of any write while this view is open: the project shown is a past state, read-only, and an
    /// edit would land in the current project unseen.
    pub fn refusal(&self) -> String {
        let shown = if self.bar.is_some() { self.rev.clone() } else { format!("Revision {}", self.rev) };
        format!("{shown} is open read-only, so nothing was changed. Use Back to current to edit the project.")
    }
}

/// A fresh [`RevisionView::id`].
pub(crate) fn next_view_id() -> u64 {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// The question a plain undo across an issue stops with.
pub fn issue_undo_question(rev: &str, date: &str) -> String {
    let on = if date.is_empty() { String::new() } else { format!(" on {date}") };
    format!("Rev {rev} was issued{on}. Undo the issue? This removes the release mark.")
}

/// The commands of this module with a typed input.
pub const TYPED: &[Typed] = &[Typed::of::<Issuerevision>(), Typed::of::<Openrevision>(), Typed::of::<Closerevision>(), Typed::of::<Undoissue>()];

/// The commands this module adds.
pub fn specs() -> Vec<CommandSpec> {
    use crate::commands::input::typed;
    vec![
        CommandSpec::new(Issuerevision::ID, "Issue Revision", typed::<Issuerevision>).noundo(),
        CommandSpec::new(Openrevision::ID, "Reopen Revision", typed::<Openrevision>).noundo(),
        CommandSpec::new(Closerevision::ID, "Back to Current", typed::<Closerevision>).noundo(),
        CommandSpec::new(Undoissue::ID, "Undo Issue", typed::<Undoissue>).noundo(),
    ]
}

// ---------------------------------------------------------------- page numbers

// ---------------------------------------------------------------- folders

// ---------------------------------------------------------------- pages

/// The ops of `newpage {title, number?, folder?}`, the new page's ID and number.
/// The page is placed right after page `after` in its folder when given (the page well's +),
/// else last in `folder`. The first page of a folder with a start
/// number takes it. The page is planned as if `before` (a new folder, in the same transaction) were applied.
pub(crate) fn new_page_ops_at(
    p: &mut Project, title: String, number: Option<String>, folder: Option<FolderId>, after: Option<PageId>, before: &[Op],
) -> Result<(PageId, String, Vec<Op>), CmdError> {
    if ecad_electrical::pages::generated::has_bom_page(p.ledger.document()) {
        p.reports();
    }
    let mut ahead = None;
    if !before.is_empty() {
        let mut d = p.ledger.document().clone();
        for op in before {
            op.apply(&mut d).map_err(|e| CmdError::refused(e.to_string()))?;
        }
        ahead = Some(d);
    }
    let doc = ahead.as_ref().unwrap_or_else(|| p.ledger.document());
    let reports = p.kept_reports();
    rules::check_folder(doc, folder)?;
    let book = Book::of(doc);
    let (folder, index, place) = rules::new_page_at(doc, &book, folder, after)?;
    let number = match number.map(|n| n.trim().to_string()).filter(|n| !n.is_empty()) {
        Some(n) => {
            rules::check_number(doc, &book, None, &n, reports)?;
            n
        }
        None => rules::next_number(doc, &book, folder, place, reports),
    };
    let mut page = Page::new(rules::page_title(&title)?);
    page.number = Some(ecad_model::PageNo::parse(&number).ok_or(CmdError::refused(rules::NUMBER_WORDS))?);
    page.folder = folder;
    let id: PageId = p.ids.fresh();
    Ok((id, number, vec![Op::AddPage { id, page, index }]))
}

// ---------------------------------------------------------------- revisions

/// Revisions are issued, and the pending one edited, on a release line only:
/// on another branch, the refusal names the way forward.
pub fn release_line_refusal(p: &Project, issuing: bool) -> Option<String> {
    let v = p.storage.file.project()?;
    let off_line = (!v.branch_record().release_line).then(|| v.branch_record().name.as_str());
    rules::release_line_refusal(off_line, issuing)
}

/// Plan issuing the pending revision with the field writes `f` (as `issuerevision`).
///
/// # Errors
/// Off a release line, nothing done yet, Rev, Description or Drawn empty, or a rev used before:
/// in words, each with its way forward.
fn plan_issue_of(p: &Project, before: &[Op], f: &RevisionFields) -> Result<IssuePlan, CmdError> {
    rules::plan_issue(&p.ledger, release_line_refusal(p, true), before, f, today)
}

/// Plan issuing the pending revision with no field writes (Release), on the state the
/// ops `before` (Finalise's, or none) leave.
///
/// # Errors
/// As `issuerevision`, in words.
pub fn plan_issue(p: &Project, before: &[Op]) -> Result<IssuePlan, CmdError> {
    plan_issue_of(p, before, &revision_fields([None, None, None, None, None, None], None, None))
}

/// Issues the pending revision: it needs Rev, Description and Drawn, and names the history point `Rev <rev>`.
/// With provisional tags or wire numbers present, `provisional` says whether to finalise them first or issue them
/// as they are.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct IssuerevisionParams {
    /// The rev (null clears).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub rev: Option<Option<String>>,
    /// The date (null clears; empty: today).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub date: Option<Option<String>>,
    /// The description (null clears).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub description: Option<Option<String>>,
    /// Who drew it (null clears).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub drawn: Option<Option<String>>,
    /// Who checked it (null clears).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub checked: Option<Option<String>>,
    /// Who approved it (null clears).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub approved: Option<Option<String>>,
    /// With provisional tags or wire numbers present: finalise them first, or issue them as they
    /// are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provisional: Option<ecad_electrical::releases::release::Provisional>,
    /// Re-issue the newest issued revision instead (a quick fix, such as a text error): it names the drawing as it is
    /// now, keeps its number and is dated today. Takes no other field; refused when nothing changed since its issue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reissue: Option<bool>,
}

impl IssuerevisionParams {
    /// Set one of the six fields by name; false when `name` is not one.
    pub fn set(&mut self, name: &str, value: Option<String>) -> bool {
        let slot = match name {
            "rev" => &mut self.rev,
            "date" => &mut self.date,
            "description" => &mut self.description,
            "drawn" => &mut self.drawn,
            "checked" => &mut self.checked,
            "approved" => &mut self.approved,
            _ => return false,
        };
        *slot = Some(value);
        true
    }
}

/// The revision `issuerevision` issued.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct IssuerevisionReply {
    /// The rev, as the project's scheme writes it.
    pub rev: String,
    /// Its date.
    pub date: String,
    /// The transaction the history point names: the head before the issue.
    pub at: u64,
    /// The issue's own transaction.
    pub transaction: u64,
    /// What was done, in words.
    pub message: String,
}
impl Reply for IssuerevisionReply {}

/// `issuerevision`: issue the pending revision.
pub enum Issuerevision {}
impl Request for Issuerevision {
    const ID: &'static str = "issuerevision";
    type Params = IssuerevisionParams;
    type Reply = IssuerevisionReply;
}

impl Command for Issuerevision {
    fn run(params: IssuerevisionParams, s: &mut Session) -> Result<IssuerevisionReply, CmdError> {
        if params.reissue == Some(true) {
            let fields = [&params.rev, &params.date, &params.description, &params.drawn, &params.checked, &params.approved];
            if fields.iter().any(|f| f.is_some()) || params.provisional.is_some() {
                return Err(CmdError::refused("A re-issue takes no fields: it keeps the revision's own."));
            }
            return in_project(s, |p, pg, _| {
                let IssuePlan { ops, rev, date, head, .. } = rules::plan_reissue(&p.ledger, release_line_refusal(p, true), today)?;
                let label = format!("Re-issue Rev {rev}");
                p.apply_edit(pg, Issuerevision::ID, &label, ops)?;
                let transaction = p.ledger.head();
                let message = format!("Rev {rev} re-issued (transaction {transaction}). Save to keep it.");
                pg.echo(message.clone());
                Ok(IssuerevisionReply { rev, date, at: head, transaction, message })
            });
        }
        let f = revision_fields([params.rev, params.date, params.description, params.drawn, params.checked, params.approved], None, None);
        in_project(s, |p, pg, _| {
            // Provisional tags and wire numbers are finalised first, or
            // issued as they are, as asked; without an answer the ways forward are named. The
            // Finalise and the issue are planned together, on the state Finalise leaves, and
            // recorded as ONE transaction: one history entry, one undo, nothing to take back.
            let (finalise, note) = crate::releases::release::numbering_seam::plan_before_issue_of(p, params.provisional.map(ecad_model::Word::word))?;
            let IssuePlan { ops, rev, date, head, .. } = plan_issue_of(p, &finalise, &f)?;
            let label = format!("Issue Rev {rev}");
            let all: Vec<Op> = finalise.into_iter().chain(ops).collect();
            p.apply_edit(pg, Issuerevision::ID, &label, all)?;
            let transaction = p.ledger.head();
            let message = match &note {
                Some(n) => format!("Rev {rev} issued (transaction {transaction}) {n}. Save to keep it."),
                None => format!("Rev {rev} issued (transaction {transaction}). Save to keep it."),
            };
            pg.echo(message.clone());
            Ok(IssuerevisionReply { rev, date, at: head, transaction, message })
        })
    }
}

/// The project as issued at a revision. Read only; records nothing.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OpenrevisionParams {
    /// The issued rev (any case).
    pub rev: String,
}

/// A page of the project as issued.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct IssuedPage {
    /// The page.
    pub page: PageId,
    /// Its number then.
    pub number: String,
    /// Its title then.
    pub title: Option<String>,
}

/// The revision `openrevision` opened.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct OpenrevisionReply {
    /// The rev.
    pub rev: String,
    /// Its date.
    pub date: String,
    /// The transaction it names.
    pub at: u64,
    /// Its pages, in book order.
    pub pages: Vec<IssuedPage>,
}
impl Reply for OpenrevisionReply {}

/// `openrevision`: open the project as issued at a revision.
pub enum Openrevision {}
impl Request for Openrevision {
    const ID: &'static str = "openrevision";
    type Params = OpenrevisionParams;
    type Reply = OpenrevisionReply;
}

impl Command for Openrevision {
    fn run(params: OpenrevisionParams, s: &mut Session) -> Result<OpenrevisionReply, CmdError> {
        let rev = params.rev.trim().to_string();
        in_any_page(s, |p, _| {
            let row = rules::issued(p.ledger.document(), &rev)?;
            // The project as issued: the state after the issue transaction, so the
            // title block, the revision table and the generated Revision list read this revision.
            let rev = row.rev_value.ok_or_else(|| CmdError::refused("That row has no rev."))?;
            let (named, _, then) = crate::history::points::issued_state(p, rev).map_err(CmdError::from)?;
            let at = named.seq;
            let book = Book::of(&then);
            let pages = book
                .order
                .iter()
                .map(|pg| IssuedPage { page: *pg, number: book.number(&then, *pg), title: then.pages().get(pg).map(|x| x.title.to_string()) })
                .collect();
            let date = row.get("date").to_string();
            p.display.revision_view =
                Some(RevisionView { rev: row.rev().to_string(), date: date.clone(), at, doc: Arc::new(then), bar: None, id: next_view_id() });
            Ok(OpenrevisionReply { rev: row.rev().to_string(), date, at, pages })
        })
    }
}

/// Back to the current project from an opened revision.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
#[schemars(extend("properties" = {}))]
pub struct CloserevisionParams {}

/// What `closerevision` closed.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct CloserevisionReply {
    /// The rev that was open (none: none was).
    pub closed: Option<String>,
}
impl Reply for CloserevisionReply {}

/// `closerevision`: back to the current project.
pub enum Closerevision {}
impl Request for Closerevision {
    const ID: &'static str = "closerevision";
    type Params = CloserevisionParams;
    type Reply = CloserevisionReply;
}

impl Command for Closerevision {
    fn run(_: CloserevisionParams, s: &mut Session) -> Result<CloserevisionReply, CmdError> {
        in_any_page(s, |p, _| Ok(CloserevisionReply { closed: p.display.revision_view.take().map(|v| v.rev) }))
    }
}

/// Undoes the last step when it issued a revision, removing its release mark.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
#[schemars(extend("properties" = {}))]
pub struct UndoissueParams {}

/// What `undoissue` undid.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct UndoissueReply {
    /// The rev whose issue was undone.
    pub rev: String,
    /// Always true.
    pub undone: bool,
}
impl Reply for UndoissueReply {}

/// `undoissue`: undo a revision's issue.
pub enum Undoissue {}
impl Request for Undoissue {
    const ID: &'static str = "undoissue";
    type Params = UndoissueParams;
    type Reply = UndoissueReply;
}

impl Command for Undoissue {
    fn run(_: UndoissueParams, s: &mut Session) -> Result<UndoissueReply, CmdError> {
        in_project(s, |p, pg, _| {
            let rev = rules::undone_issue(&p.ledger.undo_ops().unwrap_or_default())?;
            p.asks.confirm_issue_undo = true;
            let r = p.undo_step(pg);
            p.asks.confirm_issue_undo = false;
            r.map_err(CmdError::from)?;
            // (An opened revision refuses the undo: Back to current comes first.)
            let rev = p.ledger.document().project().rev_scheme.show(rev);
            Ok(UndoissueReply { rev, undone: true })
        })
    }
}

/// Today's date `YYYY-MM-DD` (UTC; the desktop app fills the local date in the dialog), or `None`
/// where there is no clock.
pub fn today() -> Option<String> {
    revisions::date_of_ms(crate::project::now_ms()?)
}
