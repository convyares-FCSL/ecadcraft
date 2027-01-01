//! The columns of the revision table: which there are, their headers and widths, and how a revision that is not issued yet shows.

use crate::CmdError;
use crate::language::{Language, Prints};
use ecad_model::Document;

// ---------------------------------------------------------------- columns

/// The project property of the revision table's columns.
pub const COLUMNS_KEY: &str = "revisions.columns";

/// The project property of the pending-revision marker: `star`, `draft` or `off`.
pub const PENDING_KEY: &str = "revisions.pending";

/// Most columns.
pub(crate) const MAX_COLUMNS: usize = 10;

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
    let specs = parse_columns(&stored).ok().filter(|c| !c.is_empty()).unwrap_or_else(|| builtin_specs(doc));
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
    let standard = doc.company().map(|s| s.values.get(COLUMNS_KEY).map_or_else(|| Ok(builtin_specs(doc)), |t| parse_columns(t))).transpose()?;
    let mut lists: Vec<(Level, Vec<ColumnSpec>)> = Vec::new();
    lists.extend(standard.map(|l| (Level::Standard, l)));
    if own.is_some() || lists.is_empty() {
        lists.push((Level::Project, own.unwrap_or_else(|| builtin_specs(doc))));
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

/// The column list the project's libraries give.
fn builtin_specs(doc: &Document) -> Vec<ColumnSpec> {
    match ecad_model::registry::default_of(doc, &crate::defaults::print::REVISION_COLUMNS) {
        ecad_model::registry::Value::Text(t) => parse_columns(t).unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// `specs` as drawn columns: each with its header and width (the built-in list's for a built-in
/// field, `revisions.custom_width` for a custom one).
fn columns_of(doc: &Document, specs: Vec<ColumnSpec>) -> Vec<Column> {
    use ecad_model::registry::{Scope, resolve};
    let builtin = builtin_specs(doc);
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

/// The editable fields of a revision, in table order.
pub const FIELDS: [&str; 10] = ["rev", "date", "description", "drawn", "checked", "approved", "ecr", "drawn_date", "checked_date", "approved_date"];

/// The field set by issuing.
pub(crate) const ISSUED: &str = "issued";

/// The field set by issuing through a release: the release folder, relative to
/// the project file's folder (absolute on another drive).
pub const RELEASED: &str = "released";

/// Most characters of a custom field name and of a header.
pub const MAX_FIELD_CHARS: usize = 20;
