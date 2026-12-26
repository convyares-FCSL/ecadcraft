//! A report worked out ([`ecad_model::objects::report`]): its columns, its rows in order and what it covers. The page, the
//! file its page is exported to, the file a release writes and `wirelist` all read this.
//!
//! # Semantics
//! - A row's values are what the wire list shows ([`super::columns`]), but a value that is not known is blank and an end that
//!   lands nowhere is a loose end.
//! - A filter compares text without case, and two numbers as numbers. A blank is only `is_blank`, and is not anything else.
//! - Rows are put in order as every list is ([`ecad_model::naming::order`]), blanks last, then by wire number.
//! - A wire is in a place when both its ends are. A wire between cabinets has each end in a cabinet, not the same one, and is
//!   no core of a cable; an end in no cabinet is not judged ([`crate::panel::enclosure_of`]).
//!
//! One pass over the wires, and one sort of those listed. Kept until the models are worked out again.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use ecad_model::naming::order::{self, By, Rank, RowRank};
use ecad_model::objects::report::{self, FilterLine, Lists, Place, Report, RollUp, Test, WireColumn};
use ecad_model::{DeviceId, EnclosureId, ReportId};

use super::columns::wire_cell;
use super::*;
use crate::language::{Language, Prints as _};
use crate::locations::designations::{self, Aspect};
use crate::reports::{ReportColumn as _, Table};

/// The heading of the rows whose group value is blank.
const BLANK: &str = "(blank)";

/// A report's rows.
#[derive(Debug, Clone, PartialEq)]
pub struct Listed {
    /// Its columns and their cells, a row for each wire.
    pub table: Table,
    pub columns: Vec<WireColumn>,
    /// The wire of each row.
    pub wires: Vec<WireId>,
    /// The headings: the row each stands over, and its words. None without a group.
    pub headings: Vec<(usize, Cell)>,
    /// Each heading starts a sheet of its own.
    pub new_sheets: bool,
    /// What it covers, for under the title of its page: the place, each line of the filter and how many of the project's wires.
    pub covers: Vec<Sentence>,
}

/// The reports worked out so far, and the pages laid out from them.
#[derive(Debug, Default)]
pub(crate) struct Kept {
    listed: Mutex<HashMap<ReportId, Option<Arc<Listed>>>>,
    laid: Mutex<HashMap<PageId, Arc<crate::pages::generated::Laid>>>,
}

/// `kept`'s value of `key`, worked out by `make` the first time.
fn once<K: std::hash::Hash + Eq, V: Clone>(kept: &Mutex<HashMap<K, V>>, key: K, make: impl FnOnce() -> V) -> V {
    let read = |kept: &HashMap<K, V>| kept.get(&key).cloned();
    if let Some(v) = read(&kept.lock().unwrap_or_else(PoisonError::into_inner)) {
        return v;
    }
    let v = make();
    kept.lock().unwrap_or_else(PoisonError::into_inner).insert(key, v.clone());
    v
}

/// Whether text `shown` passes `test`.
fn passes(test: &Test, shown: &str) -> bool {
    let shown = shown.trim();
    let is = |v: &str| {
        let number = |t: &str| t.parse::<f64>().ok();
        shown.to_lowercase() == v.trim().to_lowercase() || number(shown).is_some_and(|a| number(v.trim()) == Some(a))
    };
    match test {
        Test::Is(v) => is(v.as_str()),
        Test::IsNot(v) => !is(v.as_str()),
        Test::Contains(v) => shown.to_lowercase().contains(&v.trim().to_lowercase()),
        Test::IsBlank => shown.is_empty(),
        Test::IsNotBlank => !shown.is_empty(),
    }
}

/// What a cell of column `c` that shows `text` is sorted by: a size and a length as numbers.
fn rank(c: WireColumn, text: &str) -> Rank {
    let number = matches!(c, WireColumn::CrossSection | WireColumn::Length).then(|| text.trim().parse().ok()).flatten();
    number.map_or_else(|| Rank::Text(text.to_string()), Rank::Number)
}

/// Which wires are in a place.
enum Within {
    All,
    /// In the location of this full designation, or in one under it; none where the location is gone.
    Location(Option<String>),
    BetweenCabinets,
}

/// The wires of one place, each location and device looked up once.
struct Judge<'d> {
    doc: &'d Document,
    within: Within,
    locations: HashMap<&'d str, bool>,
    cabinets: HashMap<DeviceId, Option<EnclosureId>>,
}

impl<'d> Judge<'d> {
    fn of(doc: &'d Document, place: Place) -> Judge<'d> {
        let within = match place {
            Place::Project => Within::All,
            Place::Location(l) => Within::Location(designations::code_of(doc, Aspect::Location, &l.hex())),
            Place::BetweenCabinets => Within::BetweenCabinets,
        };
        Judge { doc, within, locations: HashMap::new(), cabinets: HashMap::new() }
    }

    fn holds(&mut self, r: &'d WireRow) -> bool {
        match &self.within {
            Within::All => true,
            Within::Location(None) => false,
            Within::Location(Some(top)) => [&r.from, &r.to].into_iter().all(|e| {
                let Some(l) = e.location.as_deref() else { return false };
                *self.locations.entry(l).or_insert_with(|| designations::levels(l).contains(&top.as_str()))
            }),
            Within::BetweenCabinets => {
                if !self.doc.cables_of(r.conductor).is_empty() {
                    return false;
                }
                let mut cabinet = |e: &crate::reports::EndCell| {
                    let d = e.device?;
                    *self.cabinets.entry(d).or_insert_with(|| crate::panel::enclosure_of(self.doc, d))
                };
                matches!((cabinet(&r.from), cabinet(&r.to)), (Some(a), Some(b)) if a != b)
            }
        }
    }
}

impl ReportModels {
    /// Report `id` of `doc`, the document these models are of: `None` when there is no such report.
    pub fn listed(&self, doc: &Document, id: ReportId) -> Option<Arc<Listed>> {
        once(&self.kept_reports.listed, id, || report::report(doc, id).map(|r| Arc::new(self.list(doc, &r))))
    }

    /// Page `page` as laid out, worked out by `make` the first time.
    pub(crate) fn laid_page(&self, page: PageId, make: impl FnOnce() -> crate::pages::generated::Laid) -> Arc<crate::pages::generated::Laid> {
        once(&self.kept_reports.laid, page, || Arc::new(make()))
    }

    /// The reports to choose from: every one there is, but the wires between cabinets only while there are any.
    pub fn offered(&self, doc: &Document) -> Vec<(ReportId, String)> {
        let has_rows = |id| self.listed(doc, id).is_some_and(|l| !l.wires.is_empty());
        let all = crate::reports::commands::report::in_order(doc).into_iter();
        all.filter(|(id, _)| *id != report::BETWEEN_CABINETS || has_rows(*id)).map(|(id, r)| (id, r.name.to_string())).collect()
    }

    /// The cell of column `c` for wire row `r` in a report rolled up to `level`.
    fn report_cell(&self, c: WireColumn, r: &WireRow, level: RollUp) -> Cell {
        let cell = wire_cell(c, self, r);
        match c {
            WireColumn::From | WireColumn::To if cell.flag.is_some() => Cell::said(Sentence::new("loose end")),
            _ if cell.flag.is_some() => Cell::default(),
            WireColumn::FromLocation | WireColumn::ToLocation if !level.is_all() => Cell::ok(crate::defaults::bom::place(level, &cell.text)),
            _ => cell,
        }
    }

    /// The rows of `report`, worked out.
    fn list(&self, doc: &Document, report: &Report) -> Listed {
        let Lists::Wires(choices) = &report.lists;
        let cell = |c: WireColumn, r: &WireRow| self.report_cell(c, r, report.roll_up);
        let mut judge = Judge::of(doc, report.place);
        let mut total = 0;
        // What is listed: a busbar's runs are no wires to connect.
        let mut rows: Vec<(&WireRow, Vec<String>, Vec<Rank>)> = Vec::new();
        for r in self.wires.values().filter(|r| r.busbar.is_none()) {
            total += 1;
            if !judge.holds(r) || !choices.filter.iter().all(|l| passes(&l.test, &cell(l.field, r).text)) {
                continue;
            }
            let headings = choices.group.iter().map(|g| cell(g.field, r).text).collect();
            let sorts = choices.sort.iter().map(|s| (s.field, cell(s.field, r)));
            let mut sorts: Vec<Rank> = sorts.map(|(c, cell)| rank(c, &cell.text)).collect();
            sorts.push(Rank::Text(r.wire_number.clone().unwrap_or_default()));
            rows.push((r, headings, sorts));
        }
        // A blank heading is the last.
        let blank_group = |headings: &[String]| headings.first().is_some_and(String::is_empty);
        let by: Vec<By> = choices.sort.iter().map(|s| s.descending).chain([false]).map(|descending| By { descending, blanks_last: true }).collect();
        rows.sort_by(|(a, ha, sa), (b, hb, sb)| {
            let rank = |headings, sorts| RowRank { headings, sorts, at: 0 };
            blank_group(ha).cmp(&blank_group(hb)).then_with(|| order::rows(rank(ha, sa), rank(hb, sb), &by)).then(a.conductor.cmp(&b.conductor))
        });
        let columns: Vec<WireColumn> = choices.columns.iter().map(|c| c.field).collect();
        let mut headings: Vec<(usize, Cell)> = Vec::new();
        if let Some(g) = &choices.group {
            let mut last: Option<&str> = None;
            for (i, (r, heading, _)) in rows.iter().enumerate() {
                let now = heading.first().map(String::as_str);
                if now != last {
                    let words = cell(g.field, r);
                    headings.push((i, if words.text.is_empty() { Cell::said(Sentence::new(BLANK)) } else { words }));
                    last = now;
                }
            }
        }
        let mut table = Table::of_columns(&columns, &rows, |c, (r, ..)| cell(c, r)).with_names(&columns, &self.field_names);
        let own: Vec<_> = choices.columns.iter().map(|c| c.heading.as_ref().map(ToString::to_string)).collect();
        if own.iter().any(Option::is_some) {
            table.names.resize(own.len(), None);
            for (name, own) in table.names.iter_mut().zip(own).filter(|(_, own)| own.is_some()) {
                *name = own;
            }
        }
        let wires: Vec<WireId> = rows.iter().map(|(r, ..)| r.conductor).collect();
        let covers = self.covers(doc, report, &choices.filter, (wires.len(), total));
        Listed { table, columns, headings, new_sheets: choices.group.as_ref().is_some_and(|g| g.new_sheet), covers, wires }
    }

    /// What `report` covers, `n` of `total` wires: `+CP1 and all in it`, `Size is 0.75`, `64 of 212 wires`.
    fn covers(&self, doc: &Document, report: &Report, filter: &[FilterLine<WireColumn>], (n, total): (usize, usize)) -> Vec<Sentence> {
        let place = match report.place {
            Place::Project => Sentence::new("The whole project"),
            Place::BetweenCabinets => Sentence::new("From one cabinet to another, in no cable"),
            Place::Location(l) => match designations::code_of(doc, Aspect::Location, &l.hex()) {
                Some(code) => Sentence::new("{location} and all in it").with("location", code),
                None => Sentence::new("The location it is of is no longer in the project"),
            },
        };
        let lang = Language::of(doc);
        let line = |l: &FilterLine<WireColumn>| {
            let field = l.field.field().and_then(|f| self.field_names.get(&f).cloned()).unwrap_or_else(|| lang.say(l.field.header()).to_string());
            let (words, value) = match &l.test {
                Test::Is(v) => ("{field} is {value}", v.as_str()),
                Test::IsNot(v) => ("{field} is not {value}", v.as_str()),
                Test::Contains(v) => ("{field} contains {value}", v.as_str()),
                Test::IsBlank => ("{field} is blank", ""),
                Test::IsNotBlank => ("{field} is not blank", ""),
            };
            let said = Sentence::new(words).with("field", field);
            if value.is_empty() { said } else { said.with("value", value) }
        };
        let count = if n == total {
            Sentence::new("{n} wires").with("n", n)
        } else {
            Sentence::new("{n} of {total} wires").with("n", n).with("total", total)
        };
        std::iter::once(place).chain(filter.iter().map(line)).chain([count]).collect()
    }
}
