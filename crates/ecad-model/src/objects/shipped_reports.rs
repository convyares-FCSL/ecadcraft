//! The ready-made reports as a library writes them: a text file for each, in `library/base/reports`.
//!
//! # Semantics
//! - A file says what the report lists, its columns, how the rows are sorted and grouped, and whether a release writes it ([`read`]). It is the
//!   one reader of such a file, for the reader of libraries too, and says what is wrong and where.
//! - A project stores a ready-made report's number, so each key of the program has its own ([`KEYS`]). A file with another key is a report the
//!   program does not offer.
//! - The files of the base library are part of the program ([`TEXTS`]) and read once ([`shipped`]), in the order they are offered. One that
//!   does not read (not reachable in a tested build) is not there.
//!
//! Excluded: what a report is, and the reports a project has of its own (`crate::objects::report`).

use std::ops::Range;
use std::sync::OnceLock;

use serde::Deserialize;
use toml::Spanned;

use crate::naming::id::ReportId;
use crate::naming::words::Word;
use crate::objects::report::{
    BETWEEN_CABINETS, CABLE_LIST, CABLE_TYPES, CONNECTOR_PLAN, Choices, ColumnWord, DEVICE_LIST, FUSES, Form, GroupLine, IO_LIST, Lists, MAX_SORT,
    PARTS_LIST, PURCHASE_LIST, Place, Report, ReportColumn, ReportName, RollUp, SortLine, TERMINAL_LIST, WIRE_LIST, WIRE_TYPES,
};

/// How a file is written.
const FORMAT: u32 = 1;

/// The word of a report of the wires from one cabinet to another.
const BETWEEN: &str = "between_cabinets";

/// The key of each ready-made report, with the number a project stores.
pub const KEYS: [(&str, ReportId); 12] = [
    ("parts_list", PARTS_LIST),
    ("purchase_list", PURCHASE_LIST),
    ("device_list", DEVICE_LIST),
    ("cable_list", CABLE_LIST),
    ("cable_types", CABLE_TYPES),
    ("terminal_list", TERMINAL_LIST),
    ("connector_plan", CONNECTOR_PLAN),
    ("wire_list", WIRE_LIST),
    ("wires_between_cabinets", BETWEEN_CABINETS),
    ("wire_types", WIRE_TYPES),
    ("fuses", FUSES),
    ("io_list", IO_LIST),
];

/// The files of the base library.
const TEXTS: [&str; 12] = [
    include_str!("../../../../library/base/reports/parts_list.toml"),
    include_str!("../../../../library/base/reports/purchase_list.toml"),
    include_str!("../../../../library/base/reports/device_list.toml"),
    include_str!("../../../../library/base/reports/cable_list.toml"),
    include_str!("../../../../library/base/reports/cable_types.toml"),
    include_str!("../../../../library/base/reports/terminal_list.toml"),
    include_str!("../../../../library/base/reports/connector_plan.toml"),
    include_str!("../../../../library/base/reports/wire_list.toml"),
    include_str!("../../../../library/base/reports/wires_between_cabinets.toml"),
    include_str!("../../../../library/base/reports/wire_types.toml"),
    include_str!("../../../../library/base/reports/fuses.toml"),
    include_str!("../../../../library/base/reports/io_list.toml"),
];

/// A report of a library.
#[derive(Debug, Clone, PartialEq)]
pub struct Shipped {
    pub key: String,
    /// The number it is stored by; `None` for a key that is not in [`KEYS`].
    pub id: Option<ReportId>,
    /// Its place among those that are offered.
    pub order: u16,
    /// Whether a release writes it until its tick is taken off.
    pub in_release: bool,
    pub report: Report,
}

/// What is wrong in a report's file.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{what}. {write}")]
pub struct WrongReport {
    /// The bytes of the text it is about.
    pub at: Range<usize>,
    pub what: String,
    /// What to write instead; empty where `what` says it.
    pub write: String,
}

/// A file, word by word.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Says {
    format: Spanned<u32>,
    key: Spanned<String>,
    name: Spanned<String>,
    order: u16,
    in_release: bool,
    lists: Spanned<String>,
    place: Option<Spanned<String>>,
    form: Option<Spanned<String>>,
    columns: Spanned<Vec<Spanned<ColumnWord>>>,
    #[serde(default)]
    sort: Vec<Spanned<ColumnWord>>,
    group: Option<Spanned<ColumnWord>>,
}

/// What a report can list, by its word, with nothing chosen.
fn list(word: &str) -> Option<Lists> {
    let nothing = toml::Table::from_iter([("columns".to_string(), toml::Value::Array(Vec::new()))]);
    toml::Table::from_iter([(word.to_string(), toml::Value::Table(nothing))]).try_into().ok()
}

/// The words of what a report can list.
const LISTS: &str = "wires, cable_types, wire_types, fuses, cables, parts, connector_pins, devices, terminals, plc_channels";

/// The report that the file `text` says.
///
/// # Errors
/// What is wrong in it first, and where.
pub fn read(text: &str) -> Result<Shipped, WrongReport> {
    let wrong = |at: Range<usize>, what: String, write: String| Err(WrongReport { at, what, write });
    let says: Says = match toml::from_str(text) {
        Ok(says) => says,
        Err(e) => return wrong(e.span().unwrap_or(0..0), e.message().to_string(), String::new()),
    };
    if *says.format.get_ref() != FORMAT {
        return wrong(says.format.span(), format!("only format {FORMAT} is known"), "Open it with a newer ECADCraft".into());
    }
    let name = match ReportName::new(says.name.get_ref()) {
        Ok(name) => name,
        Err(e) => return wrong(says.name.span(), format!("`name`: {e}"), "Write another".into()),
    };
    let Some(lists) = list(says.lists.get_ref()) else {
        return wrong(says.lists.span(), format!("`{}` is nothing a report can list", says.lists.get_ref()), format!("Write one of {LISTS}"));
    };
    let place = match &says.place {
        None => Place::Project,
        Some(p) if p.get_ref() == BETWEEN && matches!(lists, Lists::Wires(_)) => Place::BetweenCabinets,
        Some(p) => {
            return wrong(p.span(), format!("`{}` is no place of this report", p.get_ref()), format!("Write {BETWEEN} for wires, or leave it out"));
        }
    };
    let form = match &says.form {
        None => Form::List,
        Some(f) => match Form::parse(f.get_ref()) {
            Some(form) => form,
            None => return wrong(f.span(), format!("`{}` is not a form", f.get_ref()), format!("Write one of {}", Form::WORDS.join(", "))),
        },
    };
    if says.columns.get_ref().is_empty() {
        return wrong(says.columns.span(), "it has no columns".into(), "Write one at least".into());
    }
    if let Some(more) = says.sort.get(MAX_SORT) {
        return wrong(more.span(), format!("it is sorted by more than {MAX_SORT} columns"), "Take this out".into());
    }
    // Each column by itself, so that the one that is wrong is the one named.
    for column in says.columns.get_ref().iter().chain(&says.sort).chain(&says.group) {
        let one =
            Choices { columns: vec![ReportColumn { field: column.get_ref().clone(), heading: None }], filter: vec![], sort: vec![], group: None };
        if let Err(no) = lists.with(&one) {
            let what = format!("`{}` is no column of a report of {}", no.word.as_str(), says.lists.get_ref());
            return wrong(column.span(), what, format!("Write one of {}", no.columns.join(", ")));
        }
    }
    let columns = says.columns.get_ref();
    if let Some((_, twice)) = columns.iter().enumerate().find(|(i, c)| columns.iter().take(*i).any(|o| o.get_ref() == c.get_ref())) {
        return wrong(twice.span(), format!("the column `{}` is there twice", twice.get_ref().as_str()), "Take one out".into());
    }
    let choices = Choices {
        columns: columns.iter().map(|c| ReportColumn { field: c.get_ref().clone(), heading: None }).collect(),
        filter: Vec::new(),
        sort: says.sort.iter().map(|c| SortLine { field: c.get_ref().clone(), descending: false }).collect(),
        group: says.group.as_ref().map(|c| GroupLine { field: c.get_ref().clone(), new_sheet: false }),
    };
    let Ok(lists) = lists.with(&choices) else { return wrong(0..0, "its columns can't be read".into(), String::new()) };
    let key = says.key.get_ref().clone();
    Ok(Shipped {
        id: KEYS.iter().find(|(k, _)| *k == key).map(|(_, id)| *id),
        key,
        order: says.order,
        in_release: says.in_release,
        report: Report { name, lists, place, roll_up: RollUp::All, form, release: None, join: false, origin: None },
    })
}

/// The ready-made reports of the program, in the order they are offered, each with its number.
pub fn shipped() -> &'static [(ReportId, Shipped)] {
    static REPORTS: OnceLock<Vec<(ReportId, Shipped)>> = OnceLock::new();
    REPORTS.get_or_init(|| {
        let mut all: Vec<_> = TEXTS.iter().filter_map(|t| read(t).ok()).filter_map(|s| Some((s.id?, s))).collect();
        all.sort_by_key(|(_, s)| s.order);
        all
    })
}
