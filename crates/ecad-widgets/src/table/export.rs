//! Export: the shown rows and columns, as the table shows them, as CSV or for an Excel workbook.

use crate::table::source::{Cell, Column, TableSource, Words, number_text};

/// What an export button asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Export {
    /// Copy as CSV: the text for the clipboard.
    Copy(String),
    /// Save as Excel: the rows for a workbook.
    Excel(Grid),
}

/// A table's shown rows and columns, for a workbook.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Grid {
    /// The table's name.
    pub name: String,
    pub headings: Vec<String>,
    pub rows: Vec<Vec<Value>>,
}

/// One value of a [`Grid`].
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Text(String),
    /// A number and its unit; no unit is empty.
    Number(f64, &'static str),
}

/// The [`Grid`] of `keys` (in that order) over `columns`: what [`csv`] writes, its numbers as numbers, as the table rounds
/// them.
pub fn grid<S: TableSource>(name: &str, src: &S, columns: &[Column], keys: &[S::Key], words: &Words) -> Grid {
    let value = |k: S::Key, c: &Column| {
        let cell = src.cell(k, c.id);
        let number = if let Cell::Number(v, unit) = &cell { number_text(*v, "").parse().ok().map(|n| Value::Number(n, unit)) } else { None };
        number.unwrap_or_else(|| Value::Text(cell.text(words).into_owned()))
    };
    Grid {
        name: name.to_string(),
        headings: columns.iter().map(|c| c.title.to_string()).collect(),
        rows: keys.iter().map(|k| columns.iter().map(|c| value(*k, c)).collect()).collect(),
    }
}

/// One CSV field, quoted when it holds a comma, a quote or a line break.
fn field(text: &str) -> String {
    if text.contains([',', '"', '\n', '\r']) { format!("\"{}\"", text.replace('"', "\"\"")) } else { text.to_string() }
}

/// The CSV of `keys` (in that order) over `columns`, with a header line; lines end with `\r\n`. Cells
/// are written as shown, a toggle in `words`: the CSV is for people.
pub fn csv<S: TableSource>(src: &S, columns: &[Column], keys: &[S::Key], words: &Words) -> String {
    let mut out = String::new();
    let line = |cells: Vec<String>| cells.join(",") + "\r\n";
    out.push_str(&line(columns.iter().map(|c| field(&c.title)).collect()));
    for k in keys {
        out.push_str(&line(columns.iter().map(|c| field(&src.cell(*k, c.id).text(words))).collect()));
    }
    out
}
