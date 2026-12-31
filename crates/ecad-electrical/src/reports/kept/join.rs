//! Rows of a report that say the same as one line ([`ecad_model::objects::report::Report::join`]), for every list a report can be of.
//!
//! # Semantics
//! - Rows are joined when every column shown says the same of them, under one heading. A value that is not known says the same
//!   only as another that is not known. Columns that are not shown do not count, but what the page says by a mark, and a file in a
//!   column of its own, does.
//! - A column that is a quantity ([`Adds::In`]) is added up in its unit: another unit, or no value, is another line.
//! - Every line says how many it stands for: in the list's own column of that ([`ListRows::COUNTED_BY`]), put last where the report
//!   does not show it, else in a Qty of its own ([`Shown::Stands`]).
//! - The lines keep the order of their first rows. A number that is only a row's place in the list is given after the joining.
//!
//! One pass over the rows, by a map of what they say.

use std::borrow::Cow;
use std::collections::HashMap;

use ecad_model::naming::order::Rank;

use super::report::{ListRows, Read};
use super::*;
use crate::reports::ReportColumn;

/// How a column's cells become one cell when rows are joined.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Adds {
    /// They must all say the same.
    Says,
    /// They are added up, where all are in this unit.
    In(Cow<'static, str>),
    /// The row stays a line of its own.
    Never,
}

/// What a row with no quantity counts in.
pub(crate) const NO_QUANTITY: Adds = Adds::In(Cow::Borrowed("none"));

impl Adds {
    /// How lengths add up: `read` is the cell's in metres, `None` for one that cannot be read, which is on a line of its own.
    pub(crate) fn metres(cell: &Cell, read: Option<Qty>) -> Adds {
        match read {
            _ if cell.value().is_empty() => NO_QUANTITY,
            Some(_) => Adds::In("m".into()),
            None => Adds::Never,
        }
    }
}

/// The sum of `lengths` in metres; blank where none is known.
pub(crate) fn total(lengths: impl Iterator<Item = Option<Qty>>) -> Cell {
    lengths.flatten().reduce(|sum, q| Qty(sum.0.saturating_add(q.0))).map_or_else(Cell::default, |q| Cell::ok(q.to_string()))
}

/// Metres as a quantity.
pub(crate) fn metres(m: f64) -> Qty {
    Qty((m.max(0.0) * 1000.0).round() as u64)
}

/// A column of a report's table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shown<C> {
    /// One of its list's.
    Own(C),
    /// How many rows each line stands for.
    Stands,
}

impl<C: ReportColumn> ReportColumn for Shown<C> {
    fn header(self) -> &'static str {
        match self {
            Shown::Own(c) => c.header(),
            Shown::Stands => "Qty",
        }
    }
    fn field(self) -> Option<FieldId> {
        match self {
            Shown::Own(c) => c.field(),
            Shown::Stands => None,
        }
    }
    fn key(self) -> Cow<'static, str> {
        match self {
            Shown::Own(c) => c.key(),
            Shown::Stands => "qty".into(),
        }
    }
    fn number(self) -> bool {
        match self {
            Shown::Own(c) => c.number(),
            Shown::Stands => true,
        }
    }
    fn unit(self) -> Option<&'static str> {
        match self {
            Shown::Own(c) => c.unit(),
            Shown::Stands => Some(""),
        }
    }
    fn sorts_as_number(self) -> bool {
        match self {
            Shown::Own(c) => c.sorts_as_number(),
            Shown::Stands => true,
        }
    }
}

/// The width of a [`Shown::Stands`] column on A3, in millimetres.
pub(crate) const STANDS_W: f64 = 16.0;

/// A line of a report: a row, and the rows joined into it.
pub(super) struct Line<R> {
    pub row: R,
    /// The part of the list it is in, and its heading.
    pub under: (usize, Vec<String>),
    pub sorts: Vec<Rank>,
    pub rest: Vec<R>,
}

impl<R> Line<R> {
    /// How many rows it stands for.
    pub(super) fn stands(&self) -> usize {
        1 + self.rest.len()
    }

    /// What column `c` says of it.
    pub(super) fn cell<'a, C: ListRows<Row<'a> = R>>(&self, c: C, x: &Read<'a>) -> Cell {
        if self.rest.is_empty() || !matches!(c.adds(x, &self.row), Adds::In(_)) {
            return c.cell(x, &self.row);
        }
        c.sum(x, &std::iter::once(&self.row).chain(&self.rest).collect::<Vec<_>>())
    }

    /// What the column `c` its report is grouped by says of it, in a file: its heading where the rows say different things.
    pub(super) fn group_cell<'a, C: ListRows<Row<'a> = R>>(&self, c: C, x: &Read<'a>) -> Cell {
        let own = c.cell(x, &self.row);
        if self.rest.iter().all(|r| c.cell(x, r) == own) { own } else { c.heading(x, &self.row) }
    }
}

/// What one column says of a row, as rows are compared.
#[derive(PartialEq, Eq, Hash)]
enum Said {
    Text {
        text: String,
        unknown: bool,
        not_applicable: bool,
    },
    Adds(Adds),
    /// What the page says in the cell's place, and what the row says under it.
    OnPage(Option<String>, Option<String>),
}

/// What `columns` say of `r`; `None` for a row that is joined with no other.
fn says<C: ListRows>(columns: &[C], x: &Read<'_>, r: &C::Row<'_>) -> Option<Vec<Said>> {
    let mut out = Vec::with_capacity(columns.len());
    for c in columns {
        match c.adds(x, r) {
            Adds::Never => return None,
            Adds::Says => {
                let cell = if c.is_item() { Cell::ok(C::number_of(r).unwrap_or_default()) } else { c.cell(x, r) };
                out.push(Said::Text { text: cell.text, unknown: cell.flag.is_some(), not_applicable: cell.not_applicable });
            }
            adds => out.push(Said::Adds(adds)),
        }
        let on_page = (c.on_page(x, r).map(|c| c.text), c.more(r));
        if on_page != (None, None) {
            out.push(Said::OnPage(on_page.0, on_page.1));
        }
    }
    Some(out)
}

/// `rows`, in order, with those that say the same in `columns` under one heading as one line.
pub(super) fn alike<'a, C: ListRows>(columns: &[C], x: &Read<'a>, rows: Vec<Line<C::Row<'a>>>) -> Vec<Line<C::Row<'a>>> {
    let mut out: Vec<Line<C::Row<'a>>> = Vec::new();
    let mut at: HashMap<Vec<Said>, usize> = HashMap::new();
    for l in rows {
        if out.last().is_some_and(|before| before.under != l.under) {
            at.clear();
        }
        let Some(said) = says(columns, x, &l.row) else {
            out.push(l);
            continue;
        };
        let line = *at.entry(said).or_insert(out.len());
        match out.get_mut(line) {
            Some(first) => first.rest.push(l.row),
            None => out.push(l),
        }
    }
    out
}
