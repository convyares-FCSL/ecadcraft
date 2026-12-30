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

/// The editable fields of a revision, in table order.
pub const FIELDS: [&str; 10] = ["rev", "date", "description", "drawn", "checked", "approved", "ecr", "drawn_date", "checked_date", "approved_date"];
/// The six fields the Revisions dialog always shows, before the project's own columns
/// (`ecr` is one of those columns when the project shows it).
pub const SIX: [&str; 6] = ["rev", "date", "description", "drawn", "checked", "approved"];
/// Who drew, checked and approved a revision: each name's field and its date's.
pub const SIGNED: [(&str, &str); 3] = [("drawn", "drawn_date"), ("checked", "checked_date"), ("approved", "approved_date")];
/// The key prefix of revision properties (reserved on the project).
pub const PREFIX: &str = ecad_model::document::project::REVISIONS_KEY;
/// The field set by issuing.
pub(crate) const ISSUED: &str = "issued";
/// The field set by issuing through a release: the release folder, relative to
/// the project file's folder (absolute on another drive).
pub const RELEASED: &str = "released";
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

// ---------------------------------------------------------------- columns

/// The project property of the revision table's columns.
pub const COLUMNS_KEY: &str = "revisions.columns";
/// The project property of the pending-revision marker: `star`, `draft` or `off`.
pub const PENDING_KEY: &str = "revisions.pending";
/// Most columns.
pub(crate) const MAX_COLUMNS: usize = 10;
/// Most characters of a custom field name and of a header.
pub const MAX_FIELD_CHARS: usize = 20;
/// Column widths a project may set, millimetres on A3 (a bound on hostile values).
pub const MIN_WIDTH_MM: f64 = 6.0;
pub const MAX_WIDTH_MM: f64 = 200.0;
/// Most characters of a stored column list (a bound on hostile values).
pub(crate) const MAX_COLUMNS_CHARS: usize = 600;
/// Description is never narrowed below this before the other columns are.
pub const MIN_DESCRIPTION_MM: f64 = 30.0;
/// The revision table's width on A3, millimetres.
pub(crate) const A3_TABLE_MM: f64 = 200.0;
/// Said when the fixed widths leave Description too narrow.
pub const NARROWED: &str = "Columns are narrowed to fit the 200 mm revision table on A3.";

/// The headers of the built-in fields, in [`FIELDS`] order.
const BUILTIN_HEADERS: [&str; 10] =
    ["Rev", "Date", "Description", "Drawn", "Checked", "Approved", "ECR", "Drawn date", "Checked date", "Approved date"];

/// Whether `field` may name a custom revision field: 1 to [`MAX_FIELD_CHARS`] of `a-z 0-9 _`,
/// not a built-in, not `issued` or `released`.
pub(crate) fn is_custom_field(field: &str) -> bool {
    (1..=MAX_FIELD_CHARS).contains(&field.len())
        && field.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_'))
        && !FIELDS.contains(&field)
        && field != ISSUED
        && field != RELEASED
}

/// One column as written: its field, and its header and width when the list gives them.
#[derive(Debug, Clone, PartialEq)]
pub struct ColumnSpec {
    pub field: String,
    pub header: Option<String>,
    pub width: Option<f64>,
}

/// Read a column list `field[:Header][@width], …`. Empty: no columns (the
/// caller uses the built-in six).
///
/// # Errors
/// In the design's words: a bad field name, `issued`/`released`, a bad header or width, a field
/// twice, Rev or Description missing, more than [`MAX_COLUMNS`].
pub fn parse_columns(text: &str) -> Result<Vec<ColumnSpec>, CmdError> {
    if text.chars().count() > MAX_COLUMNS_CHARS {
        return Err(CmdError::refused(format!("A column list is at most {MAX_COLUMNS_CHARS} characters.")));
    }
    let mut out: Vec<ColumnSpec> = Vec::new();
    for item in text.split(',').map(str::trim).filter(|t| !t.is_empty()) {
        if out.len() >= MAX_COLUMNS {
            return Err(CmdError::refused("At most 10 columns."));
        }
        let (rest, width) = match item.rsplit_once('@') {
            Some((r, w)) => {
                let x = w.trim().parse::<f64>().ok().filter(|x| x.is_finite() && (MIN_WIDTH_MM..=MAX_WIDTH_MM).contains(x));
                (r, Some(x.ok_or_else(|| CmdError::refused(format!("\"{}\" is not a width. Use 6 to 200 (millimetres).", w.trim())))?))
            }
            None => (item, None),
        };
        let (field, header) = match rest.split_once(':') {
            Some((f, h)) => {
                let h = h.trim();
                if !(1..=MAX_FIELD_CHARS).contains(&h.chars().count()) || h.chars().any(char::is_control) {
                    return Err(CmdError::refused(format!("\"{h}\" is not a header. Use 1 to 20 characters.")));
                }
                (f.trim(), Some(h.to_string()))
            }
            None => (rest.trim(), None),
        };
        if field == ISSUED || field == RELEASED {
            return Err(CmdError::refused(format!("\"{field}\" is set by issuing.")));
        }
        if !FIELDS.contains(&field) && !is_custom_field(field) {
            return Err(CmdError::refused(format!("\"{field}\" is not a field name. Use 1 to 20 letters, digits or _.")));
        }
        if out.iter().any(|c| c.field == field) {
            return Err(CmdError::refused(format!("\"{field}\" is a column twice.")));
        }
        out.push(ColumnSpec { field: field.to_string(), header, width });
    }
    if out.is_empty() {
        return Ok(Vec::new());
    }
    if !out.iter().any(|c| c.field == "rev") || !out.iter().any(|c| c.field == "description") {
        return Err(CmdError::refused("Rev and Description must be columns."));
    }
    Ok(out)
}

/// Whether `text` is a column list [`parse_columns`] accepts (the registry's parser).
pub(crate) fn columns_ok(text: &str) -> bool {
    parse_columns(text).is_ok()
}

/// A column as the tables draw it.
#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    pub field: String,
    pub header: String,
    /// Whether `header` is ECAD's word, which prints in the drawing language.
    pub ecads: bool,
    /// Millimetres on A3; `None` for Description, which takes what is left.
    pub width: Option<f64>,
}

/// The project's revision columns (registry `revisions.columns`; absent, empty or unreadable:
/// the built-in six), each with its header and width (the built-in list's for a built-in
/// field, `revisions.custom_width` for a custom one).
pub fn columns(doc: &Document) -> Vec<Column> {
    use crate::defaults::print;
    use ecad_model::registry::{Scope, resolve};
    let stored = resolve(doc, &print::REVISION_COLUMNS, Scope::project()).text();
    let specs = parse_columns(&stored).ok().filter(|c| !c.is_empty()).unwrap_or_else(builtin_specs);
    columns_of(doc, specs)
}

/// A change to one of a person's own columns of the revision table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnEdit<'a> {
    /// A new last column with this header.
    Add(&'a str),
    /// Another header for the column of `field`.
    Rename { field: &'a str, header: &'a str },
    /// The column of `field` goes from the table. What the revisions say in it stays, and shows again with the column.
    TakeOut(&'a str),
}

/// The column lists that `edit` writes, each with its level. A column belongs to the project's standard; the project's own list is
/// changed too when it has one, as that is the one in use, and is the only one when the project has no standard.
///
/// # Errors
/// A header that is empty, too long, already a column's or holds `,` or `@`; too many columns; Rev or Description taken out.
pub fn edit_columns(doc: &Document, edit: ColumnEdit<'_>) -> Result<Vec<(ecad_model::registry::Level, String)>, CmdError> {
    use ecad_model::registry::Level;
    let own = doc.display().get(COLUMNS_KEY).map(|t| parse_columns(t)).transpose()?;
    let standard = doc.standard().map(|s| s.values.get(COLUMNS_KEY).map_or_else(|| Ok(builtin_specs()), |t| parse_columns(t))).transpose()?;
    let mut lists: Vec<(Level, Vec<ColumnSpec>)> = Vec::new();
    lists.extend(standard.map(|l| (Level::Standard, l)));
    if own.is_some() || lists.is_empty() {
        lists.push((Level::Project, own.unwrap_or_else(builtin_specs)));
    }
    let shown = columns(doc);
    let header = match edit {
        ColumnEdit::Add(h) | ColumnEdit::Rename { header: h, .. } => h.trim(),
        ColumnEdit::TakeOut(_) => "",
    };
    let renamed = match edit {
        ColumnEdit::Rename { field, .. } => Some(field),
        _ => None,
    };
    if !matches!(edit, ColumnEdit::TakeOut(_)) {
        if !(1..=MAX_FIELD_CHARS).contains(&header.chars().count()) || header.chars().any(|c| c.is_control() || matches!(c, ',' | '@')) {
            return Err(CmdError::refused(format!("A column's name is 1 to {MAX_FIELD_CHARS} characters, without a comma or @.")));
        }
        if shown.iter().any(|c| Some(c.field.as_str()) != renamed && c.header.to_lowercase() == header.to_lowercase()) {
            return Err(CmdError::refused(format!("There is a column {header} already.")));
        }
    }
    let field = match edit {
        ColumnEdit::Add(_) => new_field(header, |f| lists.iter().any(|(_, l)| l.iter().any(|c| c.field == f))),
        ColumnEdit::Rename { field, .. } | ColumnEdit::TakeOut(field) => field.to_string(),
    };
    let mut out = Vec::new();
    for (level, mut list) in lists {
        match edit {
            ColumnEdit::Add(_) => list.push(ColumnSpec { field: field.clone(), header: Some(header.to_string()), width: None }),
            ColumnEdit::Rename { .. } => {
                if let Some(c) = list.iter_mut().find(|c| c.field == field) {
                    c.header = Some(header.to_string());
                }
            }
            ColumnEdit::TakeOut(_) => list.retain(|c| c.field != field),
        }
        let text = columns_text(&list);
        parse_columns(&text)?;
        out.push((level, text));
    }
    Ok(out)
}

/// A field name for a column headed `header` that `taken` does not have: the built-in field of that header, else the header's
/// letters and digits, with a number behind them when a column has that name.
fn new_field(header: &str, taken: impl Fn(&str) -> bool) -> String {
    let builtin = BUILTIN_HEADERS.iter().zip(FIELDS).find(|(h, _)| h.to_lowercase() == header.to_lowercase()).map(|(_, f)| f);
    if let Some(f) = builtin.filter(|f| !taken(f)) {
        return f.to_string();
    }
    let plain: String = header.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    let plain = plain.trim_matches('_');
    let stem = if plain.is_empty() { "column" } else { plain };
    let numbered =
        |n: usize| if n == 1 { stem.to_string() } else { format!("{}_{n}", stem.get(..stem.len().min(MAX_FIELD_CHARS - 3)).unwrap_or(stem)) };
    // The list has at most `MAX_COLUMNS` names, so one of these is free.
    (1..=MAX_COLUMNS + 2).map(numbered).find(|f| is_custom_field(f) && !taken(f)).unwrap_or_else(|| numbered(1))
}

/// `specs` as [`parse_columns`] reads them.
fn columns_text(specs: &[ColumnSpec]) -> String {
    let one = |c: &ColumnSpec| {
        let header = c.header.as_ref().map(|h| format!(":{h}")).unwrap_or_default();
        let width = c.width.map(|w| format!("@{w}")).unwrap_or_default();
        format!("{}{header}{width}", c.field)
    };
    specs.iter().map(one).collect::<Vec<_>>().join(", ")
}

/// The word of [`PAGE_COLUMNS_KEY`] that uses the title block's columns.
pub const SAME: &str = "same";

/// The project property of the revisions page's own columns ([`SAME`]: the title block's).
pub const PAGE_COLUMNS_KEY: &str = "revisions.page.columns";

/// Whether `text` is [`SAME`] or a column list [`parse_columns`] accepts (the registry's parser).
pub(crate) fn page_columns_ok(text: &str) -> bool {
    text.trim() == SAME || columns_ok(text)
}

/// The revisions page's columns: its own list (registry `revisions.page.columns`), or the title
/// block's ([`columns`]) when it says `same`, is empty or does not read.
pub fn page_columns(doc: &Document) -> Vec<Column> {
    use ecad_model::registry::{Scope, resolve};
    let stored = resolve(doc, &crate::defaults::print::REVISION_PAGE_COLUMNS, Scope::project()).text();
    match parse_columns(&stored).ok().filter(|c| !c.is_empty()) {
        Some(specs) => columns_of(doc, specs),
        None => columns(doc),
    }
}

/// The built-in column list.
fn builtin_specs() -> Vec<ColumnSpec> {
    match crate::defaults::print::REVISION_COLUMNS.builtin() {
        ecad_model::registry::Value::Text(t) => parse_columns(t).unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// `specs` as drawn columns: each with its header and width (the built-in list's for a built-in
/// field, `revisions.custom_width` for a custom one).
fn columns_of(doc: &Document, specs: Vec<ColumnSpec>) -> Vec<Column> {
    use ecad_model::registry::{Scope, resolve};
    let builtin = builtin_specs();
    let custom = resolve(doc, &crate::defaults::print::REVISION_CUSTOM_WIDTH, Scope::project()).number();
    specs
        .into_iter()
        .map(|c| {
            let at = FIELDS.iter().position(|f| *f == c.field);
            // A header a person gave, and a field of their own, are their words.
            let ecads = at.is_some() && c.header.is_none();
            let header = c.header.clone().unwrap_or_else(|| match at.and_then(|i| BUILTIN_HEADERS.get(i)) {
                Some(h) => (*h).to_string(),
                None => c.field.to_uppercase(),
            });
            let width = if c.field == "description" {
                None
            } else {
                c.width.or_else(|| builtin.iter().find(|b| b.field == c.field).and_then(|b| b.width)).or(Some(custom))
            };
            Column { field: c.field, header, ecads, width }
        })
        .collect()
}

impl Column {
    /// Its header as a page in `lang` heads it.
    pub fn shown(&self, lang: Language) -> &str {
        if self.ecads { lang.say(&self.header) } else { &self.header }
    }
}

/// The widths of `cols` across `total` millimetres: fixed widths as given,
/// Description the rest; when that leaves Description under [`MIN_DESCRIPTION_MM`], every fixed
/// width scales down. Also whether they were narrowed.
pub fn widths(cols: &[Column], total: f64) -> (Vec<f64>, bool) {
    let total = if total.is_finite() && total > 0.0 { total } else { 0.0 };
    let fixed: f64 = cols.iter().filter_map(|c| c.width).sum();
    let narrowed = total - fixed < MIN_DESCRIPTION_MM;
    let scale = if narrowed && fixed > 0.0 { ((total - MIN_DESCRIPTION_MM).max(0.0) / fixed).min(1.0) } else { 1.0 };
    let rest = (total - fixed * scale).max(0.0);
    (cols.iter().map(|c| c.width.map_or(rest, |w| w * scale)).collect(), narrowed)
}

// ---------------------------------------------------------------- pending marker

ecad_model::word_enum! {
    /// How the title block marks a pending revision ([`PENDING_KEY`]).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum PendingStyle {
        /// `D*` (the default).
        #[default]
        Star,
        /// `E (draft)`.
        Draft,
        Off,
    }
}

impl PendingStyle {
    /// The project's style (registry `revisions.pending`).
    pub fn of(doc: &Document) -> PendingStyle {
        let word = ecad_model::registry::resolve(doc, &crate::defaults::print::REVISION_PENDING, ecad_model::registry::Scope::project()).word();
        <PendingStyle as ecad_model::Word>::parse(word).unwrap_or_default()
    }
}

/// Most undo-stack entries the pending walk reads; more count as pending.
pub(crate) const MAX_PENDING_WALK: usize = 10_000;

/// Whether `op` changes only whether a release writes a report: nothing that is drawn or listed.
pub(crate) fn only_ticks_a_report(op: &Op) -> bool {
    let alike = |a: &Report, b: &Report| *a == Report { release: a.release, ..b.clone() };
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
