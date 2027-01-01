//! A report worked out ([`ecad_model::objects::report`]): its columns, its rows in order and what it covers. The page, the
//! file its page is exported to, the file a release writes and `wirelist` all read this.
//!
//! # Semantics
//! - Each list says what its rows are, what a column shows of them and how its page is drawn ([`ListRows`]); the filter, the
//!   order, the headings and the counts are worked out alike for all.
//! - On a wire list a value that is not known is blank and an end that lands nowhere is a loose end. Another list keeps its `?`,
//!   which a filter and a sort take as blank.
//! - A filter compares text without case, and two numbers as numbers. A blank is only `is_blank`, and is not anything else.
//!   A line of any column looks in every column of the list.
//! - Rows are put in order as every list is ([`ecad_model::naming::order`]), blanks last, then as the list has them (wires by
//!   number). Under headings by page, a heading is the page's number.
//! - The list on screen reads the same: its search looks in the same words, and it is sorted by the same values ([`wire_rank`]).
//! - A wire is in a place when both its ends are, a cable when one is, a connector's pin when either half is, a fuse and a
//!   device by their own location, a terminal by its strip's and a PLC channel by its node's. A wire between cabinets has each
//!   end in a cabinet, not the same one, and is no core of a cable; an end in no cabinet is not judged
//!   ([`crate::panel::enclosure_of`]).
//!
//! - With its rows joined, those that say the same are one line ([`super::join`]). The lists on screen have every row.
//!
//! One pass over the list's rows, and one sort of those listed. Kept until the models are worked out again.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

use ecad_model::naming::order::{self, Rank, RowRank};
use ecad_model::objects::report::{
    self, CableColumn, ChannelColumn, Choices, ConnectorColumn, DeviceColumn, FilterLine, Form, ListColumn, Lists, PartColumn, Place, READY_MADE,
    Report, RollUp, TerminalColumn, Test, WireColumn, WireTypeColumn,
};
use ecad_model::{DeviceId, EnclosureId, ReportId};

use super::join::{self, Adds, Line, STANDS_W, Shown};
use super::*;
use crate::language::{Language, Prints as _};
use crate::locations::designations::{self, Aspect};
use crate::pages::generated::Goes;
use crate::reports::{NO_TYPE, ReportColumn, Table};

/// The heading of the rows whose group value is blank.
const BLANK: &str = "(blank)";

/// A report's rows.
#[derive(Debug, Clone, PartialEq)]
pub struct Listed {
    /// Its columns and their cells.
    pub table: Table,
    /// Which list it is of, and what each of its rows is, line by line of the table.
    pub of: RowsOf,
    /// Where the rows of each line of the table begin in `of`, then how many rows there are; `None` while each row is a line.
    pub joined: Option<Vec<usize>>,
    /// The headings: the row each stands over, and its words. None without a group.
    pub headings: Vec<(usize, Cell)>,
    /// What its headings say, for a file: the column it is grouped by and those the heading says beside it, but the
    /// report's own columns.
    pub grouped: Table,
    /// What its page says by a mark, for a file: the columns after the report's own.
    pub marked: Table,
    /// Each heading starts a sheet of its own.
    pub new_sheets: bool,
    /// What it covers, for under the title of its page: the place, each line of the filter and how many of the project's rows.
    pub covers: Vec<Sentence>,
    /// How its page draws it.
    pub(crate) drawn: Drawn,
}

impl Listed {
    /// The rows of [`Listed::of`] that line `line` of the table stands for, the first first.
    pub fn rows_of(&self, line: usize) -> std::ops::Range<usize> {
        let Some(starts) = &self.joined else { return line..line + 1 };
        let at = |i: usize| starts.get(i).or(starts.last()).copied().unwrap_or(0);
        at(line)..at(line + 1)
    }

    /// How many rows it lists and in how many lines, while alike rows are joined.
    pub fn joined_into(&self) -> Option<(usize, usize)> {
        Some((self.joined.as_ref()?.last().copied().unwrap_or(0), self.table.rows.len()))
    }

    /// The columns of the table: `own`, those of its list, and the Qty of joined rows where it has one.
    pub(crate) fn columns<C: Copy>(&self, own: &[C]) -> Vec<Shown<C>> {
        let stands = (self.table.headers.len() > own.len()).then_some(Shown::Stands);
        own.iter().map(|c| Shown::Own(*c)).chain(stands).collect()
    }

    /// The table for a file, which has no headings: what the headings and the marks of the page say is in columns of its own,
    /// before and after the report's.
    pub fn file_table(&self) -> Table {
        let mut t = self.table.clone();
        for (beside, first) in [(&self.grouped, true), (&self.marked, false)] {
            let at = if first { 0 } else { t.headers.len() };
            t.names.resize(t.headers.len(), None);
            t.units.resize(t.headers.len(), None);
            t.headers.splice(at..at, beside.headers.iter().copied());
            t.names.splice(at..at, (0..beside.headers.len()).map(|i| beside.names.get(i).cloned().flatten()));
            t.units.splice(at..at, (0..beside.headers.len()).map(|i| beside.units.get(i).copied().flatten()));
            for (row, cells) in t.rows.iter_mut().zip(&beside.rows) {
                row.splice(at..at, cells.iter().cloned());
            }
        }
        if t.names.iter().all(Option::is_none) {
            t.names.clear();
        }
        t
    }
}

/// The columns of a report and what each of its rows is, by the list it is of.
#[derive(Debug, Clone, PartialEq)]
pub enum RowsOf {
    Wires(Vec<WireColumn>, Vec<WireId>),
    /// The cables of each row's type.
    CableTypes(Vec<Vec<ecad_model::CableId>>),
    /// The wires of each row's type.
    WireTypes(Vec<WireTypeColumn>, Vec<Vec<WireId>>),
    /// The device each row's fuse is of.
    Fuses(Vec<ecad_model::DeviceId>),
    Cables(Vec<CableColumn>, Vec<ecad_model::CableId>),
    Parts(Vec<PartColumn>, Vec<BomRow>),
    ConnectorPins(Vec<ConnectorColumn>, Vec<crate::reports::connector_plan::ConnectorPin>),
    Devices(Vec<DeviceColumn>, Vec<crate::reports::device_list::DeviceRow>),
    Terminals(Vec<TerminalColumn>, Vec<crate::reports::terminal_list::TerminalRow>),
    PlcChannels(Vec<ChannelColumn>, Vec<crate::plc::iolist::ChannelRow>),
}

/// How a report's page draws its table.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Drawn {
    /// Each column's width on A3 in millimetres; `None` takes what the others leave.
    pub widths: Vec<Option<f64>>,
    /// Whether each column's text goes on in more lines when it is too long.
    pub wraps: Vec<bool>,
    /// Boxed by column rules, with a header row under each heading.
    pub ruled: bool,
    /// Whether each column's text is broken at its commas.
    pub lists: Vec<bool>,
    /// The columns drawn at their right edge in a list that is not ruled.
    pub right: Vec<usize>,
    /// Its headings are ruled off with the frame's line.
    pub strong_headings: bool,
    /// What a row says under itself: the row, the column it goes on in, and the words, broken at their commas.
    pub more: Vec<(usize, usize, String)>,
    /// Where a cell goes when it is clicked in a PDF: the row and the column.
    pub goes: Vec<(usize, usize, Goes)>,
    /// What the page says in a cell in place of its text: the row and the column.
    pub instead: Vec<(usize, usize, Cell)>,
    /// The rows with several things read across ([`ListRows::across`]), by row.
    pub across: Vec<(usize, Vec<Across>)>,
    /// Rows for the page alone, last, under a heading of their own.
    pub after: Option<(Cell, Vec<Vec<Cell>>)>,
    /// What the page says when there are no rows.
    pub none: &'static str,
}

/// One thing of a row that has several, read across the page: what each column says of it, `None` in a column that says one
/// thing for the whole row.
pub(crate) type Across = Vec<Option<Cell>>;

/// Which heading a row is under.
pub(crate) struct Under {
    /// Which part of the list, in order: all of one part is before the next.
    pub part: usize,
    /// The heading; `None`: the row is under none.
    pub words: Option<Cell>,
}

/// What a column's cell is read from.
pub(crate) struct Read<'a> {
    pub m: &'a ReportModels,
    pub doc: &'a Document,
    /// The level the report's locations are rolled up to.
    pub level: RollUp,
    pub form: Form,
    /// It has no filter and no order of its own.
    pub plain: bool,
    /// A column of it shows the unit.
    pub shows_unit: bool,
}

impl<'a> Read<'a> {
    /// For the list as the project has it, with no report's choices.
    pub(crate) fn whole(m: &'a ReportModels, doc: &'a Document) -> Read<'a> {
        Read { m, doc, level: RollUp::All, form: Form::List, plain: true, shows_unit: false }
    }
}

/// A list a report can be of: its rows, what each column shows of them, and how its page is drawn.
pub(crate) trait ListRows: ListColumn + ReportColumn {
    /// One row, as the list reads it.
    type Row<'a>;
    /// How many rows, in words: `{n} wires`, and `{n} of {total} wires`.
    const COUNT: [&'static str; 2];
    /// What the page says when the project has none to list, and when the report leaves every one out.
    const NONE: [&'static str; 2];

    /// The rows of the place `judge` is of, in the list's own order, and how many the whole project has; grouped by `by`.
    fn rows<'a>(x: &Read<'a>, judge: &mut Judge<'a>, by: Option<Self>) -> (Vec<Self::Row<'a>>, usize);
    /// The cell of row `r`.
    fn cell(self, x: &Read<'_>, r: &Self::Row<'_>) -> Cell;
    /// Whether it shows the row's number in the list, once the rows are in order.
    fn is_item(self) -> bool {
        false
    }
    /// The number row `r` has of its own, however the list is grouped and sorted; `None`: its place in the list.
    fn number_of(_: &Self::Row<'_>) -> Option<String> {
        None
    }
    /// The heading row `r` is under in a report grouped by this column.
    fn heading(self, x: &Read<'_>, r: &Self::Row<'_>) -> Cell {
        self.cell(x, r)
    }
    /// The heading row `r` is under in a report grouped by `by`.
    fn under(by: Option<Self>, x: &Read<'_>, r: &Self::Row<'_>) -> Under {
        Under { part: 0, words: by.map(|c| c.heading(x, r)) }
    }
    /// Rows for the page alone, last, under a heading of their own, when it is of the whole project and has no filter: the cells they have.
    fn after(_: &Read<'_>, _columns: &[Self]) -> Option<(Cell, Vec<Vec<(Self, Cell)>>)> {
        None
    }
    /// What the column says under row `r`, on lines of its own on the page.
    fn more(self, _: &Self::Row<'_>) -> Option<String> {
        None
    }
    /// Where its cell of row `r` goes when it is clicked in a PDF.
    fn goes(self, _: &Self::Row<'_>) -> Option<Goes> {
        None
    }
    /// What the page says in its cell of row `r` in place of the cell's text, which a file and a filter have.
    fn on_page(self, _: &Read<'_>, _: &Self::Row<'_>) -> Option<Cell> {
        None
    }
    /// The things of row `r` that `columns` read across from each other (a terminal, its wire and where that goes), each on
    /// lines of its own on the page; none when the row has one line of them.
    fn across(_columns: &[Self], _: &Read<'_>, _: &Self::Row<'_>) -> Vec<Across> {
        Vec::new()
    }
    /// What a file has in columns of its own, as the page of a report grouped by `by` says it in a heading (before the
    /// report's columns) or by a mark (after them).
    fn beside(by: Option<Self>) -> [Vec<Self>; 2] {
        [by.into_iter().collect(), Vec::new()]
    }
    /// How its cells become one when rows are joined.
    fn adds(self, _: &Read<'_>, _: &Self::Row<'_>) -> Adds {
        Adds::Says
    }
    /// Its cell for `rows` joined into one line, the first first, of a column that is added up.
    fn sum(self, x: &Read<'_>, rows: &[&Self::Row<'_>]) -> Cell {
        rows.first().map_or_else(Cell::default, |r| self.cell(x, r))
    }
    /// The column that says how many a row stands for; none in a list whose rows are one thing each.
    const COUNTED_BY: Option<Self> = None;
    /// Whether it is drawn at its right edge.
    fn to_the_right(self) -> bool {
        false
    }
    /// Whether its text is broken at its commas.
    fn is_list(self) -> bool {
        false
    }
    /// What rows that are otherwise alike are sorted by; empty: the list's own order.
    fn last(_: &Self::Row<'_>) -> String {
        String::new()
    }
    fn rows_of(columns: Vec<Self>, rows: Vec<Self::Row<'_>>) -> RowsOf;
    /// Its width on A3 in millimetres; `None` takes what the others leave.
    fn width(self) -> Option<f64>;
    /// Whether its text goes on in more lines when it is wider than the column.
    fn wraps(self) -> bool {
        true
    }
}

/// The columns of `report` a page has, by their place in the report, each with its width on A3 in millimetres; `None` takes
/// what the others leave. And the width of the column that says how many rows a line stands for, where it is put last.
pub(crate) fn own_widths(doc: &Document, report: &Report) -> (Vec<(usize, Option<f64>)>, f64) {
    fn of<C: ListRows>(c: &Choices<C>, (names, join): (&BTreeMap<FieldId, String>, bool)) -> (Vec<(usize, Option<f64>)>, f64) {
        let shown = c.columns.iter().enumerate().filter(|(_, c)| crate::user_fields::has_column(c.field, names));
        let more = match C::COUNTED_BY {
            _ if !join => 0.0,
            Some(by) if c.columns.iter().any(|c| c.field == by) => 0.0,
            Some(by) => by.width().unwrap_or(STANDS_W),
            None => STANDS_W,
        };
        (shown.map(|(i, c)| (i, c.field.width())).collect(), more)
    }
    let names = (&crate::required_fields::renamed(doc), report.join);
    match &report.lists {
        Lists::Wires(c) => of(c, names),
        Lists::CableTypes(c) => of(c, names),
        Lists::WireTypes(c) => of(c, names),
        Lists::Fuses(c) => of(c, names),
        Lists::Cables(c) => of(c, names),
        Lists::Parts(c) => of(c, names),
        Lists::ConnectorPins(c) => of(c, names),
        Lists::Devices(c) => of(c, names),
        Lists::Terminals(c) => of(c, names),
        Lists::PlcChannels(c) => of(c, names),
    }
}

/// The reports worked out so far, and the pages laid out from them.
#[derive(Debug, Default)]
pub(crate) struct Kept {
    listed: Mutex<HashMap<ReportId, Option<Arc<Listed>>>>,
    laid: Mutex<HashMap<PageId, Arc<crate::pages::generated::Laid>>>,
    own_rows: Mutex<HashMap<(), Arc<Vec<BomRow>>>>,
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

/// The text of `cell` a report compares, sorts and groups by: blank where the value is not known, the column does not apply, or there is no type.
fn value(cell: &Cell) -> &str {
    if cell.flag.is_some() || cell.text == NO_TYPE { "" } else { cell.value() }
}

/// What `cell` of a column is sorted by: a size and a length as numbers.
pub fn rank_of<C: ReportColumn>(c: C, cell: &Cell) -> Rank {
    let text = value(cell);
    let number = c.sorts_as_number().then(|| text.trim().parse().ok()).flatten();
    number.map_or_else(|| Rank::Text(text.to_string()), Rank::Number)
}

/// What `cell` of the wire list's column `c` is sorted by, on screen and in a report.
pub fn wire_rank(c: WireColumn, cell: &Cell) -> Rank {
    rank_of(c, &known(c, cell.clone()))
}

/// `cell` of column `c` as a report has it: a value that is not known is blank, and an end that lands nowhere a loose end.
fn known(c: WireColumn, cell: Cell) -> Cell {
    match c {
        WireColumn::From | WireColumn::To if cell.flag.is_some() => Cell::said(Sentence::new("loose end")),
        _ if cell.flag.is_some() => Cell::default(),
        _ => cell,
    }
}

/// The length of wire `r` in metres: its own, else its cable's.
fn metres_of(r: &WireRow) -> Option<Qty> {
    r.length.or_else(|| crate::cables::length_of(r.as_core.length.as_deref()?).map(join::metres))
}

impl ListRows for WireColumn {
    type Row<'a> = &'a WireRow;
    const COUNT: [&'static str; 2] = ["{n} wires", "{n} of {total} wires"];
    const NONE: [&'static str; 2] = ["No wires to list.", "No wires to list."];

    /// A busbar's runs are no wires to connect. A wire is in a place when both its ends are.
    fn rows<'a>(x: &Read<'a>, judge: &mut Judge<'a>, _: Option<Self>) -> (Vec<&'a WireRow>, usize) {
        let all = || x.m.wires.values().filter(|r| r.busbar.is_none());
        (all().filter(|r| judge.wire(r)).collect(), all().count())
    }

    fn cell(self, x: &Read<'_>, r: &&WireRow) -> Cell {
        let cell = known(self, wire_cell(self, x.m, r));
        match self {
            WireColumn::FromLocation | WireColumn::ToLocation if !x.level.is_all() => Cell::ok(crate::defaults::bom::place(x.level, &cell.text)),
            _ => cell,
        }
    }

    /// For the page, its number alone.
    fn heading(self, x: &Read<'_>, r: &&WireRow) -> Cell {
        match self {
            WireColumn::Page => Cell::ok(r.page.as_ref().map(|p| p.page.clone()).unwrap_or_default()),
            _ => self.cell(x, r),
        }
    }

    fn adds(self, x: &Read<'_>, r: &&WireRow) -> Adds {
        if self == WireColumn::Length { Adds::metres(&self.cell(x, r), metres_of(r)) } else { Adds::Says }
    }

    fn sum(self, _: &Read<'_>, rows: &[&&WireRow]) -> Cell {
        join::total(rows.iter().map(|r| metres_of(r)))
    }

    fn last(r: &&WireRow) -> String {
        r.wire_number.clone().unwrap_or_default()
    }

    fn rows_of(columns: Vec<Self>, rows: Vec<&WireRow>) -> RowsOf {
        RowsOf::Wires(columns, rows.into_iter().map(|r| r.conductor).collect())
    }

    /// Those of the ready-made wire list fill the page.
    fn width(self) -> Option<f64> {
        Some(match self {
            WireColumn::WireNumber => 26.0,
            WireColumn::Potential => 24.0,
            WireColumn::From | WireColumn::To => 40.0,
            WireColumn::FromLocation | WireColumn::ToLocation => 28.0,
            WireColumn::FromDevice | WireColumn::ToDevice => 34.0,
            WireColumn::CrossSection => 14.0,
            WireColumn::Colour => 20.0,
            WireColumn::WireType => 36.0,
            WireColumn::Length => 26.0,
            WireColumn::Cable => 24.0,
            WireColumn::Core => 14.0,
            WireColumn::Ferrule => 44.0,
            WireColumn::Page => 22.0,
            WireColumn::User(_) => USER_W,
        })
    }
}

/// The width of a user field's column on A3, in millimetres.
pub(crate) const USER_W: f64 = 30.0;

/// What a filter line of no field is of.
pub const ANY_COLUMN: &str = "Any column";

/// A line of a filter in words: `Size is 0.75`, its column as `name` says it (none: [`ANY_COLUMN`]).
pub fn filter_words<C>(l: &FilterLine<C>, name: impl Fn(Option<&C>) -> String) -> Sentence {
    let field = name(l.field.as_ref());
    let (words, value) = match &l.test {
        Test::Is(v) => ("{field} is {value}", v.as_str()),
        Test::IsNot(v) => ("{field} is not {value}", v.as_str()),
        Test::Contains(v) => ("{field} contains {value}", v.as_str()),
        Test::IsBlank => ("{field} is blank", ""),
        Test::IsNotBlank => ("{field} is not blank", ""),
    };
    let said = Sentence::new(words).with("field", field);
    if value.is_empty() { said } else { said.with("value", value) }
}

/// What is in a place.
enum Within {
    All,
    /// In the location of this full designation, or in one under it; none where the location is gone.
    Location(Option<String>),
    BetweenCabinets,
}

/// What is in one place, each location and device looked up once.
pub(crate) struct Judge<'d> {
    doc: &'d Document,
    within: Within,
    locations: HashMap<&'d str, bool>,
    cabinets: HashMap<DeviceId, Option<EnclosureId>>,
}

/// Whether location `l` is `top` or under it; none is under a location that is gone.
fn under(top: Option<&str>, l: &str) -> bool {
    top.is_some_and(|top| designations::levels(l).contains(&top))
}

impl<'d> Judge<'d> {
    fn of(doc: &'d Document, place: Place) -> Judge<'d> {
        let within = match place {
            Place::Project => Within::All,
            Place::Location(l) => Within::Location(designations::designation_of(doc, Aspect::Location, &l.hex())),
            Place::BetweenCabinets => Within::BetweenCabinets,
        };
        Judge { doc, within, locations: HashMap::new(), cabinets: HashMap::new() }
    }

    /// Whether it is the whole project.
    pub(crate) fn is_all(&self) -> bool {
        matches!(self.within, Within::All)
    }

    /// Whether location `l` is the place's or one under it.
    fn location(&mut self, l: &'d str) -> bool {
        match &self.within {
            Within::All => true,
            Within::Location(top) => *self.locations.entry(l).or_insert_with(|| under(top.as_deref(), l)),
            Within::BetweenCabinets => false,
        }
    }

    /// [`Judge::location`] of an `l` that is not kept, looked up each time.
    pub(crate) fn location_once(&self, l: &str) -> bool {
        match &self.within {
            Within::All => true,
            Within::Location(top) => under(top.as_deref(), l),
            Within::BetweenCabinets => false,
        }
    }

    /// Whether cable `r` is in the place: one of its ends is, where it is drawn, else where it is planned.
    pub(crate) fn cable(&mut self, r: &'d CableRow) -> bool {
        // An end may name several locations, a planned one a function too.
        let words = |ends: [&'d Option<String>; 2]| ends.into_iter().flatten().flat_map(|e| e.split([',', ' '])).filter(|w| !w.is_empty());
        match (&self.within, r.is_planned()) {
            (Within::All, _) => true,
            (_, true) => words(r.planned.each_ref()).any(|l| self.location(l)),
            (_, false) => words([&r.from_location, &r.to_location]).any(|l| self.location(l)),
        }
    }

    /// Whether wire `r` is in the place: both its ends are.
    pub(crate) fn wire(&mut self, r: &'d WireRow) -> bool {
        match &self.within {
            Within::All => true,
            Within::Location(_) => [&r.from, &r.to].into_iter().all(|e| e.location.as_deref().is_some_and(|l| self.location(l))),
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

/// The reports there are: the ready-made ones, then the project's own by name.
pub fn in_order(doc: &Document) -> Vec<(ReportId, Cow<'_, Report>)> {
    let mut own: Vec<_> = doc.reports().iter().filter(|(id, _)| !READY_MADE.contains(id)).map(|(id, r)| (*id, Cow::Borrowed(r))).collect();
    own.sort_by_cached_key(|(id, r)| (r.name.to_string().to_lowercase(), *id));
    READY_MADE.into_iter().filter_map(|id| Some((id, report::report(doc, id)?))).chain(own).collect()
}

impl ReportModels {
    /// Report `id` of `doc`, the document these models are of: `None` when there is no such report.
    pub fn listed(&self, doc: &Document, id: ReportId) -> Option<Arc<Listed>> {
        once(&self.kept_reports.listed, id, || report::report(doc, id).map(|r| Arc::new(self.list(doc, &r))))
    }

    /// The parts list `id` as it is shown on screen: every part of the project in the report's columns, under the headings of
    /// `by` (`None`: the report's own). An Item number is the one the ready-made parts list has.
    pub fn parts_on_screen(&self, doc: &Document, id: ReportId, by: Option<Option<PartColumn>>) -> Option<Listed> {
        let mut r = report::report(doc, id)?.into_owned();
        let Lists::Parts(c) = &mut r.lists else { return None };
        c.filter.clear();
        c.sort.clear();
        // The list on screen has what a part is bought by, which its page need not.
        let bought = [PartColumn::Unit, PartColumn::PackSize];
        let supplied = [PartColumn::Supplier, PartColumn::SupplierPartNo].into_iter().filter(|_| id == report::PARTS_LIST);
        for field in supplied.chain(bought) {
            if !c.columns.iter().any(|c| c.field == field) {
                c.columns.push(report::ReportColumn { field, heading: None });
            }
        }
        if let Some(by) = by {
            c.group = by.map(|field| report::GroupLine { field, new_sheet: false });
        }
        r.place = Place::Project;
        r.join = false;
        let mut l = self.list(doc, &r);
        if let (report::PARTS_LIST, RowsOf::Parts(columns, rows)) = (id, &mut l.of)
            && let Some(item) = columns.iter().position(|c| *c == PartColumn::Item)
        {
            self.number(doc, by == Some(Some(PartColumn::ItemGroup)) || self.has_own_order(), rows.iter_mut());
            for (cells, row) in l.table.rows.iter_mut().zip(rows) {
                if let Some(cell) = cells.get_mut(item) {
                    *cell = self.bom_cell(BomColumn::Field(BomField::Item), row);
                }
            }
        }
        Some(l)
    }

    /// The rows in a person's own order, one per part ([`ReportModels::in_own_order`]).
    pub(super) fn own_rows(&self) -> Arc<Vec<BomRow>> {
        once(&self.kept_reports.own_rows, (), || Arc::new(self.in_own_order().into_iter().map(|(.., r)| r).collect()))
    }

    /// The list report `id` is of, as it is shown on screen: every row of the project with every column the list has, in the list's
    /// own order and under no headings.
    pub fn on_screen(&self, doc: &Document, id: ReportId) -> Option<Listed> {
        let r = report::report(doc, id)?;
        let mut lists = r.lists.whole();
        // One column for a name, where several types of object are listed.
        match &mut lists {
            Lists::Devices(c) => self.one_for_a_name(c),
            Lists::Parts(c) => self.one_for_a_name(c),
            _ => {}
        }
        Some(self.list(doc, &Report { lists, place: Place::Project, roll_up: RollUp::All, join: false, ..r.into_owned() }))
    }

    /// Leave of `c`, which has every column of its list, those the list offers.
    fn one_for_a_name<C: ListRows>(&self, c: &mut Choices<C>) {
        let offered = crate::user_fields::offered::<C>(&self.field_names, &[]);
        c.columns.retain(|c| offered.contains(&c.field));
    }

    /// Page `page` as laid out, worked out by `make` the first time.
    pub(crate) fn laid_page(&self, page: PageId, make: impl FnOnce() -> crate::pages::generated::Laid) -> Arc<crate::pages::generated::Laid> {
        once(&self.kept_reports.laid, page, || Arc::new(make()))
    }

    /// The reports to choose from: every one there is, but the wires between cabinets only while there are any.
    pub fn offered(&self, doc: &Document) -> Vec<(ReportId, String)> {
        let has_rows = |id| self.listed(doc, id).is_some_and(|l| !l.table.rows.is_empty());
        let all = in_order(doc).into_iter();
        all.filter(|(id, _)| *id != report::BETWEEN_CABINETS || has_rows(*id)).map(|(id, r)| (id, r.name.to_string())).collect()
    }

    /// The words of wire row `r` a search looks in: every column's, in lower case.
    pub fn wire_words(&self, doc: &Document, r: &WireRow) -> String {
        words::<WireColumn>(&Read::whole(self, doc), &r)
    }

    /// The words of cable row `r` a search looks in: every column's, in lower case.
    pub fn cable_words(&self, doc: &Document, r: &CableRow) -> String {
        words::<CableColumn>(&Read::whole(self, doc), &r)
    }

    /// How many rows report `id` lists, and in how many lines once alike rows are joined, whether its own are or not.
    pub fn joins_into(&self, doc: &Document, id: ReportId) -> Option<(usize, usize)> {
        let r = report::report(doc, id)?;
        if r.join { self.listed(doc, id)?.joined_into() } else { self.list(doc, &Report { join: true, ..r.into_owned() }).joined_into() }
    }

    /// The rows of `report`, worked out.
    fn list(&self, doc: &Document, report: &Report) -> Listed {
        match &report.lists {
            Lists::Wires(c) => self.list_of(doc, report, c),
            Lists::CableTypes(c) => self.list_of(doc, report, c),
            Lists::WireTypes(c) => self.list_of(doc, report, c),
            Lists::Fuses(c) => self.list_of(doc, report, c),
            Lists::Cables(c) => self.list_of(doc, report, c),
            Lists::Parts(c) => self.list_of(doc, report, c),
            Lists::ConnectorPins(c) => self.list_of(doc, report, c),
            Lists::Devices(c) => self.list_of(doc, report, c),
            Lists::Terminals(c) => self.list_of(doc, report, c),
            Lists::PlcChannels(c) => self.list_of(doc, report, c),
        }
    }

    /// The rows of `report`, whose choices are `choices`.
    fn list_of<C: ListRows>(&self, doc: &Document, report: &Report, choices: &Choices<C>) -> Listed {
        let x = Read {
            m: self,
            doc,
            level: report.roll_up,
            form: report.form,
            plain: choices.filter.is_empty() && choices.sort.is_empty(),
            shows_unit: choices.columns.iter().any(|c| c.field.word() == ecad_model::Word::word(PartColumn::Unit)),
        };
        let by = choices.group.as_ref().map(|g| g.field);
        let (of_place, total) = C::rows(&x, &mut Judge::of(x.doc, report.place), by);
        let mut rows: Vec<Line<C::Row<'_>>> = Vec::new();
        for r in of_place {
            if !choices.filter.iter().all(|l| holds(&x, l, &r)) {
                continue;
            }
            let under = C::under(by, &x, &r);
            let under = (under.part, under.words.iter().map(|w| value(w).to_string()).collect());
            let mut sorts: Vec<Rank> = choices.sort.iter().map(|s| rank_of(s.field, &s.field.cell(&x, &r))).collect();
            sorts.push(Rank::Text(C::last(&r)));
            rows.push(Line { row: r, under, sorts, rest: Vec::new() });
        }
        let descending: Vec<bool> = choices.sort.iter().map(|s| s.descending).chain([false]).collect();
        // Rows alike in all of it keep the list's own order.
        rows.sort_by(|a, b| {
            fn rank<R>(l: &Line<R>) -> RowRank<'_> {
                RowRank { headings: &l.under.1, sorts: &l.sorts, at: 0 }
            }
            a.under.0.cmp(&b.under.0).then_with(|| order::rows(rank(a), rank(b), &descending))
        });
        let shown = || choices.columns.iter().filter(|c| crate::user_fields::has_column(c.field, &self.field_names));
        let mut columns: Vec<C> = shown().map(|c| c.field).collect();
        let listed = rows.len();
        let mut beside = C::beside(by);
        let mut stands = false;
        if report.join {
            match C::COUNTED_BY {
                Some(c) if columns.contains(&c) => {}
                Some(c) => columns.push(c),
                None => stands = true,
            }
            beside.iter_mut().for_each(|b| b.retain(|c| !columns.contains(c)));
            let compared: Vec<C> = columns.iter().chain(beside.iter().flatten().filter(|c| by != Some(**c))).copied().collect();
            rows = join::alike(&compared, &x, rows);
        }
        let joined = report.join.then(|| {
            let ends = rows.iter().scan(0, |at, l| {
                *at += l.stands();
                Some(*at)
            });
            std::iter::once(0).chain(ends).collect::<Vec<usize>>()
        });
        let mut headings: Vec<(usize, Cell)> = Vec::new();
        let mut last = None;
        for (i, l) in rows.iter().enumerate().filter(|(_, l)| !l.under.1.is_empty()) {
            if last != Some(&l.under) {
                let words = C::under(by, &x, &l.row).words.unwrap_or_default();
                headings.push((i, if words.flag.is_some() || words.value().is_empty() { Cell::said(Sentence::new(BLANK)) } else { words }));
                last = Some(&l.under);
            }
        }
        let all: Vec<Shown<C>> = columns.iter().map(|c| Shown::Own(*c)).chain(stands.then_some(Shown::Stands)).collect();
        let mut table = Table::of_columns(&all, rows.iter().enumerate(), |c, (i, l)| match c {
            Shown::Own(c) if c.is_item() => Cell::ok(C::number_of(&l.row).unwrap_or_else(|| (i + 1).to_string())),
            Shown::Own(c) => l.cell(c, &x),
            Shown::Stands => Cell::ok(l.stands().to_string()),
        })
        .with_names(&all, &self.field_names);
        let own: Vec<_> = shown().map(|c| c.heading.as_ref().map(ToString::to_string)).collect();
        if own.iter().any(Option::is_some) {
            table.names.resize(all.len(), None);
            for (name, own) in table.names.iter_mut().zip(own).filter(|(_, own)| own.is_some()) {
                *name = own;
            }
        }
        let [no_rows, none_left] = C::NONE;
        // For each row and column with something of the kind.
        fn some<C: ListRows, T>(columns: &[C], rows: &[Line<C::Row<'_>>], of: impl Fn(C, &C::Row<'_>) -> Option<T>) -> Vec<(usize, usize, T)> {
            let mut out = Vec::new();
            for (i, l) in rows.iter().enumerate() {
                out.extend(columns.iter().enumerate().filter_map(|(c, column)| Some((i, c, of(*column, &l.row)?))));
            }
            out
        }
        let whole = choices.filter.is_empty() && report.place == Place::Project;
        let after = whole.then(|| C::after(&x, &columns)).flatten();
        let after = after.map(|(heading, rows)| {
            let cell = |row: &Vec<(C, Cell)>, c: &C| row.iter().find(|(of, _)| of == c).map(|(_, cell)| cell.clone()).unwrap_or_default();
            let blank = stands.then(Cell::default);
            (heading, rows.iter().map(|row| columns.iter().map(|c| cell(row, c)).chain(blank.clone()).collect()).collect())
        });
        let [grouped, marked] = beside.map(|mut beside| {
            beside.retain(|c| !columns.contains(c));
            Table::of_columns(&beside, &rows, |c, l| l.group_cell(c, &x)).with_names(&beside, &self.field_names)
        });
        Listed {
            headings,
            grouped,
            marked,
            new_sheets: choices.group.as_ref().is_some_and(|g| g.new_sheet),
            covers: {
                let alike = (rows.len() < listed).then(|| {
                    Sentence::new("{n} rows joined into {lines}, quantities and lengths added up").with("n", listed).with("lines", rows.len())
                });
                self.covers(doc, report, &choices.filter, (listed, total)).into_iter().chain(alike).collect()
            },
            drawn: Drawn {
                widths: columns.iter().map(|c| c.width()).chain(stands.then_some(Some(STANDS_W))).collect(),
                wraps: columns.iter().map(|c| c.wraps()).chain(stands.then_some(false)).collect(),
                ruled: report.form == Form::Ruled,
                lists: columns.iter().map(|c| c.is_list()).chain(stands.then_some(false)).collect(),
                right: columns.iter().enumerate().filter(|(_, c)| c.to_the_right()).map(|(i, _)| i).chain(stands.then_some(columns.len())).collect(),
                strong_headings: matches!(report.lists, Lists::Parts(_)),
                more: some(&columns, &rows, C::more),
                goes: some(&columns, &rows, C::goes),
                instead: some(&columns, &rows, |c, r| c.on_page(&x, r)),
                across: rows.iter().map(|l| C::across(&columns, &x, &l.row)).enumerate().filter(|(_, a)| !a.is_empty()).collect(),
                after,
                none: if total == 0 { no_rows } else { none_left },
            },
            of: C::rows_of(columns, rows.into_iter().flat_map(|l| std::iter::once(l.row).chain(l.rest)).collect()),
            joined,
            table,
        }
    }

    /// What `report` covers, `n` of `total` wires: `+CP1 and all in it`, `Size is 0.75`, `64 of 212 wires`.
    fn covers<C: ListRows>(&self, doc: &Document, report: &Report, filter: &[FilterLine<C>], (n, total): (usize, usize)) -> Vec<Sentence> {
        let place = match report.place {
            Place::Project => Sentence::new("The whole project"),
            Place::BetweenCabinets => Sentence::new("From one cabinet to another, in no cable"),
            Place::Location(l) => match designations::designation_of(doc, Aspect::Location, &l.hex()) {
                Some(code) => Sentence::new("{location} and all in it").with("location", code),
                None => Sentence::new("The location it is of is no longer in the project"),
            },
        };
        let lang = Language::of(doc);
        let name = |c: Option<&C>| match c {
            Some(c) => c.field().and_then(|f| self.field_names.get(&f).cloned()).unwrap_or_else(|| lang.say(c.header()).to_string()),
            None => lang.say(ANY_COLUMN).to_string(),
        };
        let line = |l: &FilterLine<C>| filter_words(l, name);
        let [all, some] = C::COUNT;
        let count = if n == total { Sentence::new(all).with("n", n) } else { Sentence::new(some).with("n", n).with("total", total) };
        std::iter::once(place).chain(filter.iter().map(line)).chain([count]).collect()
    }
}

/// The words of row `r` a search looks in: every column's, in lower case.
fn words<C: ListRows>(x: &Read<'_>, r: &C::Row<'_>) -> String {
    let mut words = String::new();
    for c in C::ALL {
        words.push_str(&value(&c.cell(x, r)).to_lowercase());
        words.push('\u{1f}');
    }
    words
}

/// Whether row `r` passes `line`.
fn holds<C: ListRows>(x: &Read<'_>, line: &FilterLine<C>, r: &C::Row<'_>) -> bool {
    let cell = |c: C| passes(&line.test, value(&c.cell(x, r)));
    match (line.field, &line.test) {
        (Some(c), _) => cell(c),
        (None, Test::Contains(v)) => words::<C>(x, r).contains(&v.trim().to_lowercase()),
        (None, Test::IsNot(_)) => C::ALL.iter().all(|c| cell(*c)),
        (None, _) => C::ALL.iter().any(|c| cell(*c)),
    }
}
