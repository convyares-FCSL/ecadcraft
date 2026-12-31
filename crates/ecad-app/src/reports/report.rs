//! A column set over one of the kept report models' tables (`ecad_electrical::reports::Table`):
//! the Wires and Cables tabs. Each column
//! names the report header it reads, or is worked out by its view.
//!
//! **Update map.** The rows are a copy of the report table, taken again only when the report
//! models' revision changed (`ReportModels::revision`, kept from each change's ops); every other commit reads nothing. The copy is the
//! whole table (`Changed::All`): the models do not say which rows a change touched.

use ecad_model::Word;
use ecad_widgets::prim::Tone;
use ecad_widgets::table::{Cell, ColumnId};

/// What a column shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum From {
    /// The report's column with this header.
    Header(&'static str),
    /// Worked out by the view (status, page group).
    Derived,
}

/// A dash, for a value there is none of.
pub const DASH: &str = "\u{2014}";

/// The chip of the rows with a value marked `?`.
pub(crate) const MARKED: &[&str] = &["Marked ?"];

/// The fields the project shows by another name (Settings ▸ Checks), with that name.
pub type Names = std::collections::BTreeMap<ecad_model::objects::fields::FieldId, String>;

/// `cols` with each column `fields` pairs with a field the project renamed headed by that name, as typed; the
/// others keep their own titles.
pub fn named_columns(
    mut cols: Vec<ecad_widgets::table::Column>, fields: &[(ColumnId, ecad_model::objects::fields::FieldId)], names: &Names,
) -> Vec<ecad_widgets::table::Column> {
    for c in &mut cols {
        if let Some(n) = fields.iter().find(|(id, _)| *id == c.id).and_then(|(_, f)| names.get(f)) {
            c.title = std::borrow::Cow::Owned(n.clone());
        }
    }
    cols
}

/// The first column id of a table's user fields: `USER` is number 1's.
const USER: u16 = 1000;

/// The column of each user field of `object` that has a name in `names`, off until it is ticked in the table's columns.
/// `set`: typed in its cells.
pub(crate) fn user_columns(object: ecad_model::objects::fields::Object, names: &Names, set: bool) -> Vec<ecad_widgets::table::Column> {
    use ecad_widgets::table::{Column, Width};
    let column = |(id, n): (u16, &ecad_model::UserFieldNo)| {
        let name = names.get(&n.field(object)?)?.clone();
        let c = if set { Column::set(id, name, Width::Initial(120.0)) } else { Column::read(id, name, Width::Initial(120.0)) };
        Some(c.off_until_ticked())
    };
    (USER..).zip(ecad_model::UserFieldNo::ALL).filter_map(column).collect()
}

/// The user field column `col` shows, if it is one's.
pub(crate) fn user_field(col: ColumnId) -> Option<ecad_model::UserFieldNo> {
    ecad_model::UserFieldNo::ALL.get(usize::from(col.0.checked_sub(USER)?)).copied()
}

/// The cell of column `col`, if it is a user field's, with what `said` has of that field; `set`: typed there.
pub(crate) fn user_cell(col: ColumnId, set: bool, said: impl FnOnce(ecad_model::UserFieldNo) -> String) -> Option<Cell> {
    let said = said(user_field(col)?);
    Some(if set { Cell::Input(said) } else { Cell::read(said) })
}

/// A label for `field`: the name the project gives it, as typed, else `own` (already in the language shown).
pub fn field_label<'a>(names: &'a Names, field: ecad_model::objects::fields::FieldId, own: &'a str) -> &'a str {
    names.get(&field).map_or(own, String::as_str)
}

/// The name `field` is shown by: the one the project gives it, as typed, else its own in the language shown.
pub fn field_name(names: &Names, field: ecad_model::objects::fields::FieldId) -> String {
    field_label(names, field, crate::text::label(field.label())).to_string()
}

/// The rows of one report table, keyed by their index in it.
#[derive(Debug, Default)]
pub struct ReportRows {
    pub headers: Vec<&'static str>,
    pub rows: Vec<Vec<ecad_electrical::reports::Cell>>,
    pub keys: Vec<usize>,
}

impl ReportRows {
    /// Copy `t`.
    pub fn take(&mut self, t: ecad_electrical::reports::Table) {
        self.keys = (0..t.rows.len()).collect();
        self.headers = t.headers;
        self.rows = t.rows;
    }

    /// The cell of row `k` under `header` (`None`: no such row or column).
    pub fn get(&self, k: usize, header: &str) -> Option<&ecad_electrical::reports::Cell> {
        let i = self.headers.iter().position(|h| *h == header)?;
        self.rows.get(k)?.get(i)
    }

    /// Its text; empty with no such cell, or where the column does not apply.
    pub fn text(&self, k: usize, header: &str) -> String {
        self.get(k, header).map(|c| c.value().to_string()).unwrap_or_default()
    }

    /// Whether row `k` has a value the report marks `?`: the [`MARKED`] chip's rows.
    pub(crate) fn is_marked(&self, k: usize) -> bool {
        self.rows.get(k).is_some_and(|r| r.iter().any(|c| c.flag.is_some()))
    }

    /// Row `k`'s cell under `header` as the table shows it: a flagged value in the warning tone.
    pub fn cell(&self, k: usize, header: &str) -> Cell {
        match self.get(k, header) {
            Some(c) if c.not_applicable => Cell::NotApplicable,
            Some(c) if c.flag.is_some() => Cell::Badge(c.text.clone(), Tone::Warning),
            Some(c) => Cell::Text(c.text.clone()),
            None => Cell::Empty,
        }
    }
}

/// The table source: the columns, each with what it shows.
pub(crate) trait ReportColumns {
    fn rows(&self) -> &ReportRows;
    fn from(&self, col: ColumnId) -> From;
    /// A [`From::Derived`] column's cell.
    fn derived(&self, k: usize, col: ColumnId) -> Cell;
}

/// A report table's cell for column `col`.
pub(crate) fn cell<S: ReportColumns + ?Sized>(s: &S, k: usize, col: ColumnId) -> Cell {
    match s.from(col) {
        From::Header(h) => s.rows().cell(k, h),
        From::Derived => s.derived(k, col),
    }
}
