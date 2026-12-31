//! The tables every report is shown in: its columns, its cells, and a value its rows agree on or not.

use std::borrow::Cow;
use std::collections::BTreeMap;

use ecad_model::naming::web::WebAddress;
use ecad_model::objects::fields::FieldId;
use ecad_model::objects::report::NOT_APPLICABLE;
use ecad_model::{PageId, Pt};

use crate::checks::Sentence;

/// The rows of a report, as text cells for tables, CSV and generated pages.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Table {
    pub headers: Vec<&'static str>,
    pub rows: Vec<Vec<Cell>>,
    /// Per column, the name the project shows its field by when a level renamed it (Settings ▸ Checks);
    /// shorter than `headers`, or `None`, where the column keeps its own header. Shown in place of the
    /// header by the app and the CSV ([`Table::heading`]); `headers` stays the column's identity.
    pub names: Vec<Option<String>>,
    /// Per column, the unit its cells are numbers of ([`ReportColumn::unit`]); shorter than `headers`, or `None`, where
    /// they are text.
    pub units: Vec<Option<&'static str>>,
}

/// One cell: its text and, when flagged (`?`), why.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Cell {
    pub text: String,
    pub flag: Option<String>,
    /// The words of `text`, when they are ECAD's own: they print in the drawing language ([`crate::language::Language::table`]).
    pub said: Option<Sentence>,
    /// Its column does not apply to its row: `text` is [`NOT_APPLICABLE`], and it is no value to filter, sort, group or search by.
    pub not_applicable: bool,
}

impl Cell {
    pub fn ok(t: impl Into<String>) -> Cell {
        Cell { text: t.into(), ..Cell::default() }
    }
    /// `?`, and why.
    pub(crate) fn unknown(why: String) -> Cell {
        Cell { text: "?".into(), flag: Some(why), ..Cell::default() }
    }
    /// Its column does not apply to its row.
    pub(crate) fn not_applicable() -> Cell {
        Cell { text: NOT_APPLICABLE.into(), not_applicable: true, ..Cell::default() }
    }
    /// This cell, or that its column does not apply when it is blank and `lacks` says so.
    pub(crate) fn or_not_applicable(self, lacks: bool) -> Cell {
        if lacks && self.text.is_empty() { Cell::not_applicable() } else { self }
    }
    /// Its text as a value: empty where its column does not apply.
    pub fn value(&self) -> &str {
        if self.not_applicable { "" } else { &self.text }
    }
    /// The cells of several things in one, in order: `—` for one with nothing among others. All alike blank, or none that the
    /// column applies to, is said once.
    pub(crate) fn joined(mut cells: Vec<Cell>) -> Cell {
        match cells.as_slice() {
            [] => Cell::default(),
            [_] => cells.remove(0),
            all if all.iter().all(|c| c.not_applicable) => Cell::not_applicable(),
            all if all.iter().all(|c| c.value().is_empty()) => Cell::default(),
            all => Cell::ok(all.iter().map(|c| if c.value().is_empty() { "\u{2014}" } else { c.value() }).collect::<Vec<_>>().join(", ")),
        }
    }
    /// Words of ECAD's own.
    pub(crate) fn said(s: Sentence) -> Cell {
        Cell { text: s.english(), said: Some(s), ..Cell::default() }
    }
    /// One word of ECAD's own, or nothing.
    pub(crate) fn word(english: &'static str) -> Cell {
        if english.is_empty() { Cell::default() } else { Cell::said(Sentence::new(english)) }
    }
    /// A value the row's entries must agree on: blank when none has one, `?` and flagged when
    /// they differ.
    pub(super) fn agreed(v: Option<&Agreed>) -> Cell {
        match v {
            Some(Agreed::All(t)) => Cell::ok(t.clone()),
            Some(Agreed::Differ(why)) => Cell::unknown(why.clone()),
            None => Cell::ok(String::new()),
        }
    }
    pub(super) fn opt(v: &Option<String>, why: impl FnOnce() -> String) -> Cell {
        match v {
            Some(t) => Cell::ok(t.clone()),
            None => Cell::unknown(why()),
        }
    }
}

impl Table {
    /// The heading column `i` is shown under: the project's name for its field, else its own header
    /// (an English key, translated where shown).
    pub fn heading(&self, i: usize) -> &str {
        match self.names.get(i) {
            Some(Some(n)) => n,
            _ => self.headers.get(i).copied().unwrap_or_default(),
        }
    }

    /// Whether column `i` shows a name the project gave (shown as typed, never translated).
    pub fn named(&self, i: usize) -> bool {
        matches!(self.names.get(i), Some(Some(_)))
    }

    /// The table with each of `columns`' fields that `names` renames shown by that name.
    pub(crate) fn with_names<C: ReportColumn>(mut self, columns: &[C], names: &BTreeMap<FieldId, String>) -> Table {
        self.names = columns.iter().map(|c| c.field().and_then(|f| names.get(&f).cloned())).collect();
        if self.names.iter().all(Option::is_none) {
            self.names.clear();
        }
        self
    }

    /// How many flagged cells.
    pub fn flagged(&self) -> usize {
        self.rows.iter().flatten().filter(|c| c.flag.is_some()).count()
    }

    /// A report table of `columns`, one row per item of `rows`, each cell from `cell`: the headers are the
    /// columns' and every row has one cell per column, in their order.
    pub(crate) fn of_columns<C: ReportColumn, R>(columns: &[C], rows: impl IntoIterator<Item = R>, mut cell: impl FnMut(C, &R) -> Cell) -> Table {
        Table {
            headers: columns.iter().map(|c| c.header()).collect(),
            rows: rows.into_iter().map(|r| columns.iter().map(|c| cell(*c, &r)).collect()).collect(),
            names: Vec::new(),
            units: columns.iter().map(|c| c.unit()).collect(),
        }
    }

    /// The table with the columns headed `counts` as numbers.
    pub(crate) fn with_counts(mut self, counts: &[&str]) -> Table {
        self.units = self.headers.iter().map(|h| counts.contains(h).then_some("")).collect();
        self
    }

    /// The table as an Excel sheet called `name`.
    pub fn sheet(&self, name: &str) -> crate::lists::xlsx::Sheet {
        use crate::lists::xlsx::{Sheet, Value};
        let value = |i: usize, c: &Cell| {
            let number = number_in(self.units.get(i).copied().flatten(), &c.text);
            number.map_or_else(|| Value::Text(c.text.clone()), |(n, u)| Value::Number(n, u))
        };
        Sheet {
            name: name.to_string(),
            headings: (0..self.headers.len()).map(|i| self.heading(i).to_string()).collect(),
            rows: self.rows.iter().map(|r| r.iter().enumerate().map(|(i, c)| value(i, c)).collect()).collect(),
        }
    }
}

/// The number `text` reads in a column of `unit`, and that unit; none for a column of words, or a value with another unit.
pub fn number_in(unit: Option<&'static str>, text: &str) -> Option<(f64, &'static str)> {
    let unit = unit.filter(|_| text.starts_with(|c: char| c.is_ascii_digit()))?;
    Some((text.strip_suffix(unit).unwrap_or(text).trim_end().parse().ok()?, unit))
}

/// A column of a report table, by what it shows (the wire report's `WireColumn`, the cable report's
/// `CableColumn`, the BOM's `BomColumn`). One list of them makes a table's headers and cells
/// ([`Table::of_columns`]) and its rows' keys for an agent ([`rows`](super::rows)).
pub trait ReportColumn: Copy {
    /// The header: the table, the CSV and the app show it (unless the project renamed its field).
    fn header(self) -> &'static str;
    /// The field the column shows, whose display name (Settings ▸ Checks) it is headed by when one is given.
    fn field(self) -> Option<FieldId> {
        None
    }
    /// The key of its cell in an agent's JSON row.
    fn key(self) -> Cow<'static, str>;
    /// Whether the JSON row gives its cell as a number when the cell reads as one (a count, or metres).
    fn number(self) -> bool {
        false
    }
    /// The unit its cells are numbers of in a spreadsheet, empty for a count; `None` when they are text.
    fn unit(self) -> Option<&'static str> {
        self.number().then_some("")
    }
    /// Whether a list sorts its cells as numbers.
    fn sorts_as_number(self) -> bool {
        self.unit().is_some()
    }
}

/// A value of a BOM row whose entries each give their own: shown only when they all agree.
#[derive(Debug, Clone, PartialEq)]
pub enum Agreed {
    /// Every entry of the row has this value.
    All(String),
    /// The entries differ (another value, or none): which entry has which, in words, such as
    /// `Article numbers differ: A-0110 (-K03, -K04), A-0111 (-K05).`
    Differ(String),
}

impl Agreed {
    /// The cell's text: the shared value, or `?` when the entries differ.
    pub fn text(&self) -> &str {
        match self {
            Agreed::All(v) => v,
            Agreed::Differ(_) => "?",
        }
    }

    /// The value `values` share, each with whose it is; which have which when they differ, `label` naming the field.
    pub(crate) fn of<'v>(values: impl Iterator<Item = (Option<&'v str>, String)>, label: &str) -> Option<Agreed> {
        /// Most names said for one value.
        const NAMED: usize = 4;
        let mut groups: Vec<(Option<&str>, Vec<String>)> = Vec::new();
        for (v, who) in values {
            match groups.iter_mut().find(|(x, _)| *x == v) {
                Some((_, w)) => {
                    if !w.contains(&who) {
                        w.push(who);
                    }
                }
                None => groups.push((v, vec![who])),
            }
        }
        match groups.as_slice() {
            [] | [(None, _)] => None,
            [(Some(v), _)] => Some(Agreed::All((*v).to_string())),
            _ => {
                let parts: Vec<String> = groups
                    .iter()
                    .map(|(v, who)| {
                        let mut names: Vec<&str> = who.iter().take(NAMED).map(String::as_str).collect();
                        if who.len() > NAMED {
                            names.push("…");
                        }
                        format!("{} ({})", v.unwrap_or("none"), names.join(", "))
                    })
                    .collect();
                Some(Agreed::Differ(format!("{label} differs: {}.", parts.join(", "))))
            }
        }
    }

    /// [`Agreed::both`] of a field that may be left blank: a row without it takes the other's.
    pub(super) fn given(a: Option<Agreed>, a_tags: &[String], b: Option<Agreed>, b_tags: &[String], label: &str) -> Option<Agreed> {
        match (a, b) {
            (Some(a), Some(b)) => Agreed::both(Some(a), a_tags, Some(b), b_tags, label),
            (a, b) => a.or(b),
        }
    }

    /// The value two rows of one part share, `a` of the devices `a_tags` and `b` of `b_tags`, or which have which.
    pub(super) fn both(a: Option<Agreed>, a_tags: &[String], b: Option<Agreed>, b_tags: &[String], label: &str) -> Option<Agreed> {
        if a == b && !matches!(a, Some(Agreed::Differ(_))) {
            return a;
        }
        let head = format!("{label} differs: ");
        let of = |tags: &[String]| if tags.is_empty() { UNTAGGED.to_string() } else { tags.join(", ") };
        let words = |v: &Option<Agreed>, tags: &[String]| match v {
            Some(Agreed::Differ(w)) => w.trim_start_matches(&head).trim_end_matches('.').to_string(),
            other => format!("{} ({})", other.as_ref().map_or("none", Agreed::text), of(tags)),
        };
        Some(Agreed::Differ(format!("{head}{}, {}.", words(&a, a_tags), words(&b, b_tags))))
    }
}

/// What the words about a device with no tag call it, as [`crate::devices::tags::tag_words`] does.
pub(crate) const UNTAGGED: &str = "(no tag)";

/// The text of a missing value.
pub const MISSING: &str = "?";

/// Where a printed reference goes when it is clicked in a PDF.
#[derive(Debug, Clone, PartialEq)]
pub enum Goes {
    /// To sheet `sheet` (0-based) of `page`, and to the point `at` on it where that is known.
    Page { page: PageId, sheet: usize, at: Option<Pt> },
    /// To a web address.
    Web(WebAddress),
}

impl Goes {
    /// To the point `at` on `page`.
    pub fn spot((page, at): (PageId, Pt)) -> Goes {
        Goes::Page { page, sheet: 0, at: Some(at) }
    }
}
