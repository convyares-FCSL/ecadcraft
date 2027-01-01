//! Project revisions: the project's
//! revision rows ([`ecad_model::Revision`]), `n` = 1, 2… in issue order, changed through
//! `ModifyProject`.
//!
//! # Semantics
//! - Fields: [`FIELDS`] and `issued` (set only by issuing). The rev is an [`ecad_model::Rev`] in the
//!   project's [`ecad_model::RevScheme`], the date a calendar date; text typed at the edge
//!   (`with_field`) is parsed there and refused with the problem named.
//! - The row with the highest `n` and no `issued` is the **pending** revision; issued rows never
//!   change (the commands refuse it), except that undoing an issue removes its `issued` key.
//! - Issuing writes the pending row's remaining fields, `issued = true` (`ModifyProject`) and
//!   `NameVersion { Revision(rev), head }` in one transaction (with Finalise, when asked), so
//!   `Ledger::state_at(at)` reopens the project as it was before the issue.
//!
//! This module reads and plans; the commands commit (`ecad_engine::pages::commands::sheets`).

use crate::CmdError;
use crate::checks::Sentence;
use crate::language::{Language, Prints};
use ecad_model::document::book::MAX_FOLDER_DEPTH;
use ecad_model::objects::report::{Report, ready_made};
use ecad_model::{Document, FolderId, ObjectRef, Op, PointName, Project, Rev, RevField, RevValue, Word};

pub(crate) use crate::releases::columns::{A3_TABLE_MM, ISSUED, is_custom_field};
pub use crate::releases::columns::{
    COLUMNS_KEY, Column, ColumnEdit, ColumnSpec, FIELDS, MAX_FIELD_CHARS, MAX_WIDTH_MM, MIN_DESCRIPTION_MM, MIN_WIDTH_MM, NARROWED, PAGE_COLUMNS_KEY,
    PENDING_KEY, PendingStyle, RELEASED, SAME, columns, edit_columns, page_columns, parse_columns, widths,
};

/// The six fields the Revisions dialog always shows, before the project's own columns
/// (`ecr` is one of those columns when the project shows it).
pub const SIX: [&str; 6] = ["rev", "date", "description", "drawn", "checked", "approved"];
/// Who drew, checked and approved a revision: each name's field and its date's.
pub const SIGNED: [(&str, &str); 3] = [("drawn", "drawn_date"), ("checked", "checked_date"), ("approved", "approved_date")];
/// The key prefix of revision properties (reserved on the project).
pub const PREFIX: &str = ecad_model::document::project::REVISIONS_KEY;
/// Most revisions a project may hold (a bound on hostile files).
pub const MAX_REVISIONS: usize = ecad_model::document::project::MAX_REVISIONS;
/// The fields issuing needs.
pub(crate) const NEEDED: [&str; 2] = ["rev", "description"];
/// Said when a needed field is empty.
pub const FILL_FIRST: &str = "Fill in Rev and Description first.";

/// One revision row as the title block, the revision list and the commands read it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Revision {
    pub n: u32,
    /// Its rev, typed (`None` while the pending row has none yet).
    pub rev_value: Option<Rev>,
    /// The fields of [`FIELDS`], in that order, as shown (the rev as the scheme writes it, a date
    /// `YYYY-MM-DD`; empty when unset).
    pub fields: [String; 10],
    /// The project's own columns (`rev.<n>.<name>`), by field name.
    pub extra: std::collections::BTreeMap<String, String>,
    /// Whether it was issued.
    pub issued: bool,
    /// The release folder, when it was issued by a release.
    pub released: Option<String>,
    /// What its release's checks left out: rows ignored, checks off.
    pub left_out: Option<ecad_model::document::project::ChecksLeftOut>,
}

impl Revision {
    /// The value of field `name`, built-in or custom (empty when unset or unknown).
    pub fn get(&self, name: &str) -> &str {
        match FIELDS.iter().position(|f| *f == name) {
            Some(i) => self.fields.get(i).map_or("", String::as_str),
            None => self.extra.get(name).map_or("", String::as_str),
        }
    }

    /// The rev as the scheme writes it.
    pub fn rev(&self) -> &str {
        self.get("rev")
    }

    /// Field `name` as `doc` prints it: a date as the project prints dates (`print.date_format`).
    pub fn printed(&self, doc: &Document, name: &str) -> String {
        let v = self.get(name);
        if RevField::parse(name).is_some_and(RevField::is_date) { crate::defaults::print::date_text(doc, v) } else { v.to_string() }
    }

    /// The view of model row `r`, row number `n`.
    fn of(n: u32, r: &ecad_model::Revision, scheme: &ecad_model::RevScheme) -> Revision {
        let mut fields: [String; 10] = Default::default();
        for (slot, f) in fields.iter_mut().zip(RevField::ALL) {
            *slot = r.text(*f, scheme).unwrap_or_default();
        }
        Revision {
            n,
            rev_value: r.rev,
            fields,
            extra: r.custom.iter().map(|(k, v)| (k.as_str().to_string(), v.to_string())).collect(),
            issued: r.issued,
            released: r.released.as_ref().map(ToString::to_string),
            left_out: r.left_out.clone(),
        }
    }
}

/// `project` with field `field` of row `n` (from 1) set to `value` (`None` clears it); row
/// `len + 1` is made by its first field. `field` is a built-in field, a custom one or `released`.
/// This is the input edge: the rev is read in the project's scheme and the date as `YYYY-MM-DD`.
///
/// # Errors
/// No such row, a field name that is none, or a value the field cannot hold, naming the problem.
pub fn with_field(project: &Project, n: u32, field: &str, value: Option<&str>) -> Result<Project, CmdError> {
    let mut p = project.clone();
    let scheme = p.rev_scheme.clone();
    let i = usize::try_from(n).ok().and_then(|n| n.checked_sub(1)).ok_or_else(|| CmdError::refused("Revision rows start at 1."))?;
    if i == p.revisions.len() {
        if p.revisions.len() >= MAX_REVISIONS {
            return Err(CmdError::refused(format!("A project holds at most {MAX_REVISIONS} revisions.")));
        }
        p.revisions.push(ecad_model::Revision::default());
    }
    let row = p.revisions.get_mut(i).ok_or_else(|| CmdError::not_found("revision", format!("There is no revision row {n}.")))?;
    let text = |v: &str| RevValue::new(v).map_err(|e| CmdError::refused(format!("\"{v}\" is refused: {e}.")));
    let value = value.map(str::trim).filter(|v| !v.is_empty());
    if field == RELEASED {
        row.released = value
            .map(|v| ecad_model::naming::text::Text::new(v).map_err(|e| CmdError::refused(format!("That folder is refused: {e}."))))
            .transpose()?;
    } else if field == "rev" {
        row.rev = value.map(|v| scheme.parse(v).map_err(|e| CmdError::refused(e.to_string()))).transpose()?;
    } else if let Some(f) = RevField::parse(field).filter(|f| f.is_date()) {
        row.set_date(f, value.map(|v| ecad_model::document::project::parse_date(v).map_err(|e| CmdError::refused(e.to_string()))).transpose()?);
    } else if let Some(f) = RevField::parse(field) {
        row.set_text(f, value.map(text).transpose()?);
    } else {
        let name = ecad_model::CustomField::new(field)
            .ok_or_else(|| CmdError::refused(format!("\"{field}\" is not a field name. Use 1 to 20 letters, digits or _.")))?;
        match value {
            Some(v) => {
                row.custom.insert(name, text(v)?);
            }
            None => {
                row.custom.remove(&name);
            }
        }
    }
    // A row emptied by clearing its last field is no row (the pending row only).
    if i + 1 == p.revisions.len() && p.revisions.last().is_some_and(ecad_model::Revision::is_empty) {
        p.revisions.pop();
    }
    Ok(p)
}

/// `project` with row `n` marked issued.
///
/// # Errors
/// No such row.
pub fn with_issued(project: &Project, n: u32) -> Result<Project, CmdError> {
    let mut p = project.clone();
    let row = usize::try_from(n).ok().and_then(|n| n.checked_sub(1)).and_then(|i| p.revisions.get_mut(i));
    row.ok_or_else(|| CmdError::not_found("revision", format!("There is no revision row {n}.")))?.issued = true;
    Ok(p)
}

/// Whether a `ModifyProject` from `before` to `after` issued a row or took an issue back (what the
/// title block's Rev box and the issued-revision lists show).
pub(crate) fn issue_changed(before: &Project, after: &Project) -> bool {
    let issued = |p: &Project| p.revisions.iter().map(|r| (r.issued, r.rev)).collect::<Vec<_>>();
    issued(before) != issued(after)
}

/// The `ModifyProject` from `before` to `after`, if they differ.
pub fn modify(before: &Project, after: Project) -> Option<Op> {
    (*before != after).then(|| Op::ModifyProject { before: before.clone(), after })
}

/// Set the release folder of row `n` in the last `ModifyProject` of `ops` (the issue's) to
/// `folder`, and what the release's checks `left_out`. Nothing when `ops` hold none.
pub fn set_released(ops: &mut [Op], n: u32, folder: &str, left_out: &ecad_model::document::project::ChecksLeftOut) {
    let Some(Op::ModifyProject { after, .. }) = ops.iter_mut().rev().find(|o| matches!(o, Op::ModifyProject { .. })) else { return };
    let i = usize::try_from(n).ok().and_then(|n| n.checked_sub(1));
    if let (Some(row), Ok(t)) = (i.and_then(|i| after.revisions.get_mut(i)), ecad_model::naming::text::Text::new(folder)) {
        row.released = Some(t);
        row.left_out = (!left_out.is_empty()).then(|| left_out.clone());
    }
}

/// Most undo-stack entries the pending walk reads; more count as pending.
pub(crate) const MAX_PENDING_WALK: usize = 10_000;

/// Whether `op` changes only whether a release writes a report: nothing that is drawn or listed.
pub(crate) fn only_ticks_a_report(op: &Op) -> bool {
    let alike = |a: &Report, b: &Report| a.says_what(&Report { release: a.release, ..b.clone() });
    match op {
        Op::ModifyReport { before, after, .. } => alike(before, after),
        // A ready-made report has a record only while it is not as shipped.
        Op::CreateReport { id, report } | Op::DeleteReport { id, report } => ready_made(*id).is_some_and(|r| alike(report, &r)),
        _ => false,
    }
}

/// Whether `ops` only fill in the pending row `pending`, set the revision table's own
/// settings, tick reports for a release or change output sets: not a drawing change.
fn fills_pending_row(ops: &[Op], pending: u32) -> bool {
    let at = usize::try_from(pending).ok().and_then(|n| n.checked_sub(1));
    ops.iter().all(|op| match op {
        Op::SetProperty { object: ObjectRef::Project, key, .. } => key == COLUMNS_KEY || key == PAGE_COLUMNS_KEY || key == PENDING_KEY,
        Op::ModifyProject { before, after } => {
            let rows = |p: &Project| -> Vec<ecad_model::Revision> {
                p.revisions.iter().enumerate().filter(|(i, _)| Some(*i) != at).map(|(_, r)| r.clone()).collect()
            };
            Project { revisions: Vec::new(), ..before.clone() } == Project { revisions: Vec::new(), ..after.clone() } && rows(before) == rows(after)
        }
        Op::CreateOutputSet { .. } | Op::DeleteOutputSet { .. } | Op::ModifyOutputSet { .. } | Op::SetOutputPage { .. } => true,
        op => only_ticks_a_report(op),
    })
}

/// Whether the project holds a change still in effect after its newest issued revision:
/// the undo stack is walked from the top; an issue ends it (not
/// pending); any other edit or merge ends it (pending), except one that only fills in the
/// pending row. With no issued revision there is no marker. A transaction the ledger cannot
/// read, or a walk longer than [`MAX_PENDING_WALK`], counts as pending.
pub fn is_pending(ledger: &ecad_model::Ledger) -> bool {
    let doc = ledger.document();
    if issued(doc).is_empty() {
        return false;
    }
    let pending = pending_n(doc);
    let (undo, _) = ledger.stacks();
    for (i, (seq, _)) in undo.iter().rev().enumerate() {
        if i >= MAX_PENDING_WALK {
            return true;
        }
        let Some(tx) = ledger.transaction(*seq) else { return true };
        if issue_in(&tx.ops).is_some() {
            return false;
        }
        if tx.kind.is_edit() && !fills_pending_row(&tx.ops, pending) {
            return true;
        }
    }
    false
}

/// The Rev box's text: the newest issued rev (`-` with none), marked when
/// `pending`: `D*`, `E (draft)` (the pending row's rev, else the suggested next), or plain.
pub fn rev_box(doc: &Document, pending: bool) -> String {
    let Some(newest) = issued(doc).into_iter().next() else { return "-".into() };
    match (pending, PendingStyle::of(doc)) {
        (true, PendingStyle::Star) => format!("{}*", newest.rev()),
        (true, PendingStyle::Draft) => Language::of(doc).said(&Sentence::new("{rev} (draft)").with("rev", pending_rev(doc))),
        _ => newest.rev().to_string(),
    }
}

/// The value of `field` (built-in, custom or `released`) on row `n` of `project`, if set.
pub fn field_of(project: &Project, n: u32, field: &str) -> Option<String> {
    let r = rows(project).into_iter().find(|r| r.n == n)?;
    match field {
        RELEASED => r.released,
        f => Some(r.get(f).to_string()).filter(|v| !v.is_empty()),
    }
}

/// Every revision row of `project`, by `n` ascending.
pub fn rows(project: &Project) -> Vec<Revision> {
    project.revisions.iter().zip(1u32..).map(|(r, n)| Revision::of(n, r, &project.rev_scheme)).collect()
}

/// Every revision row, by `n` ascending.
pub fn list(doc: &Document) -> Vec<Revision> {
    rows(doc.project())
}

/// The issued revisions, newest first.
pub fn issued(doc: &Document) -> Vec<Revision> {
    let mut v: Vec<Revision> = list(doc).into_iter().filter(|r| r.issued).collect();
    v.reverse();
    v
}

/// The pending revision: the highest row when it is not issued.
pub fn pending(doc: &Document) -> Option<Revision> {
    list(doc).into_iter().last().filter(|r| !r.issued)
}

/// The `n` the pending row has or would get.
pub(crate) fn pending_n(doc: &Document) -> u32 {
    let all = list(doc);
    match all.last() {
        Some(r) if !r.issued => r.n,
        Some(r) => r.n.saturating_add(1),
        None => 1,
    }
}

/// The rev the pending row shows: its own, else the scheme's next after the newest issued one.
pub fn pending_rev(doc: &Document) -> String {
    let scheme = &doc.project().rev_scheme;
    match pending(doc) {
        Some(p) if !p.rev().is_empty() => p.rev().to_string(),
        _ => scheme.show(scheme.next(issued(doc).first().and_then(|r| r.rev_value), false)),
    }
}

/// Print Book's note for a project whose drawing changed since its newest issue
/// unless the marker is off.
pub fn pending_note(doc: &Document, pending: bool) -> Option<String> {
    let newest = issued(doc).into_iter().next()?;
    if !pending || PendingStyle::of(doc) == PendingStyle::Off {
        return None;
    }
    let shown = rev_box(doc, true);
    Some(format!("The drawing has changed since Rev {}; the title block shows {shown}.", newest.rev()))
}

/// Read a rev typed for the pending row: in the project's scheme, and not issued before.
///
/// # Errors
/// In words: what the scheme does not have, or that it was issued before.
pub(crate) fn check_rev(doc: &Document, text: &str) -> Result<Rev, CmdError> {
    let scheme = &doc.project().rev_scheme;
    let rev = scheme.parse(text).map_err(|e| CmdError::refused(e.to_string()))?;
    if doc.versions().contains_key(&PointName::Revision(rev)) || issued(doc).iter().any(|r| r.rev_value == Some(rev)) {
        return Err(CmdError::refused(format!("Rev {} was issued before; choose another.", scheme.show(rev))));
    }
    // Revs run forward: after the newest issue, in its stage or a later one.
    if let Some(newest) = issued(doc).first().and_then(|r| r.rev_value)
        && rev <= newest
    {
        return Err(CmdError::refused(format!(
            "Rev {} does not come after Rev {}, the newest issued; the next is {}.",
            scheme.show(rev),
            scheme.show(newest),
            scheme.show(scheme.next(Some(newest), false))
        )));
    }
    Ok(rev)
}

/// The first rev of the scheme's next stage after the newest issue's (the second stage when nothing is issued),
/// spelled: what the pending row takes to start that stage at its issue.
///
/// # Errors
/// In words, when the scheme has no stage after.
pub fn next_stage_rev(doc: &Document) -> Result<String, CmdError> {
    let scheme = &doc.project().rev_scheme;
    let newest = issued(doc).first().and_then(|r| r.rev_value);
    let from = newest.unwrap_or_else(|| scheme.first());
    if !scheme.has_stage_after(from) {
        return Err(CmdError::refused(format!("The revision scheme has no stage after Rev {}'s.", scheme.show(from))));
    }
    Ok(scheme.show(scheme.next(Some(from), true)))
}

/// The ops that undo `ops`.
pub fn inverse(ops: &[Op]) -> Vec<Op> {
    ops.iter().rev().map(Op::inverse).collect()
}

/// When the transaction `ops` issues a revision, or re-issues one: the rev and its row number. An issue is a
/// `ModifyProject` marking a row issued; a re-issue names the newest revision's point again (`UnnameVersion` then
/// `NameVersion` of one rev; its row number is the row the re-issue dates, else 0).
pub fn issue_in(ops: &[Op]) -> Option<(Rev, u32)> {
    issued_in(ops).or_else(|| reissued_in(ops))
}

/// The history's words for a change of the pending revision: its number and its description, or the one other field typed
/// (`Rev B: For approval`, `Rev B, checked: JS`). `typed` are the fields given, `ops` the change made of them.
pub(crate) fn step_words(doc: &Document, typed: &[(&'static str, Option<String>)], ops: &[Op]) -> String {
    let after = ops.iter().rev().find_map(|op| match op {
        Op::ModifyProject { after, .. } => Some(after),
        _ => None,
    });
    let project = after.unwrap_or_else(|| doc.project());
    let row = rows(project).pop().unwrap_or_default();
    let rev = if row.rev().is_empty() { pending_rev(doc) } else { row.rev().to_string() };
    match typed {
        [(field, value)] if !matches!(*field, "rev" | "description") => {
            let field = field.replace('_', " ");
            match value.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
                Some(v) => cut(format!("Rev {rev}, {field}: {v}")),
                None => format!("Rev {rev}, {field} cleared"),
            }
        }
        _ if row.get("description").is_empty() => format!("Rev {rev} edited"),
        _ => cut(format!("Rev {rev}: {}", row.get("description"))),
    }
}

/// The history's words for the issue of `rev` that `ops` record: its number and its description.
pub fn issue_words(rev: &str, ops: &[Op]) -> String {
    let description = issue_in(ops).and_then(|(_, n)| {
        ops.iter().rev().find_map(|op| match op {
            Op::ModifyProject { after, .. } => rows(after).into_iter().find(|r| r.n == n).map(|r| r.get("description").to_string()),
            _ => None,
        })
    });
    match description.filter(|d| !d.is_empty()) {
        Some(d) => cut(format!("Issue Rev {rev}: {d}")),
        None => format!("Issue Rev {rev}"),
    }
}

/// `label` as long as a step's label may be.
fn cut(label: String) -> String {
    if label.chars().count() <= ecad_model::MAX_TX_LABEL {
        return label;
    }
    label.chars().take(ecad_model::MAX_TX_LABEL - 1).chain(['\u{2026}']).collect()
}

/// The rev a re-issue in `ops` names again, with the row it dates (0 when it dates none).
fn reissued_in(ops: &[Op]) -> Option<(Rev, u32)> {
    let again = |r: Rev| ops.iter().any(|op| matches!(op, Op::UnnameVersion { name: PointName::Revision(x), .. } if *x == r));
    let rev = ops.iter().find_map(|op| match op {
        Op::NameVersion { name: PointName::Revision(r), .. } if again(*r) => Some(*r),
        _ => None,
    })?;
    let n = ops
        .iter()
        .find_map(|op| match op {
            Op::ModifyProject { after, .. } => after.revisions.iter().zip(1u32..).find(|(x, _)| x.rev == Some(rev)).map(|(_, n)| n),
            _ => None,
        })
        .unwrap_or(0);
    Some((rev, n))
}

/// The rev a `ModifyProject` in `ops` marks issued, with its row number.
fn issued_in(ops: &[Op]) -> Option<(Rev, u32)> {
    ops.iter().find_map(|op| {
        let Op::ModifyProject { before, after } = op else { return None };
        after.revisions.iter().zip(1u32..).find_map(|(r, n)| {
            let was = usize::try_from(n).ok().and_then(|n| before.revisions.get(n - 1)).is_some_and(|b| b.issued);
            (r.issued && !was).then_some(r.rev).flatten().map(|rev| (rev, n))
        })
    })
}

/// The UTC date `YYYY-MM-DD` of `ms` milliseconds since 1970-01-01, through `chrono` (house rule);
/// `None` beyond what it represents.
pub fn date_of_ms(ms: u64) -> Option<String> {
    let t = chrono::DateTime::from_timestamp_millis(i64::try_from(ms).ok()?)?;
    Some(t.format("%Y-%m-%d").to_string())
}

/// `Schematic layouts / Spare circuits` (empty at the top level).
pub fn folder_path(doc: &Document, folder: Option<FolderId>) -> String {
    let mut names = Vec::new();
    let mut at = folder;
    while let Some(f) = at {
        let Some(x) = doc.folders().get(&f) else { break };
        names.push(x.name.to_string());
        if names.len() > MAX_FOLDER_DEPTH {
            break;
        }
        at = x.parent;
    }
    names.reverse();
    names.join(" / ")
}
