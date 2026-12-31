//! A list on screen that is a report's rows and nothing more: every row of the project, each column its report can have (those
//! the ready-made report leaves out are hidden until ticked), read only but for the PLC variables while a PLC is connected. Search, sort, group and hide columns are the person's
//! own; [`PlainList::chosen`] says them as a page has them.
//!
//! What is one list's own is its [`PlainRows`]; whatever shows or exports the list on a tab asks for it as a [`PlainView`].
//!
//! **Update map.** The rows are taken again when the report models were worked out again, whole; the pages that show the list
//! when the project changed. Any other frame reads nothing.

use crate::checks::column::Checked as _;
use ecad_electrical::checks::About;
use ecad_electrical::checks::marks::{Marks, Row};
use std::collections::BTreeMap;
use std::sync::Arc;

use ecad_electrical::reports::ReportColumn;
use ecad_electrical::reports::kept::{Listed as ListOf, ReportModels, RowsOf, rank_of};
use ecad_model::naming::order::Rank;
use ecad_model::objects::report::{self, ListColumn, SortLine};
use ecad_model::{ConnectionPointId, DeviceId, Document, PageId, Pt};
use ecad_widgets::pick::PickList;
use ecad_widgets::prim::Tone;
use ecad_widgets::table::export::Grid;
use ecad_widgets::table::{Cell, Changed, Column, ColumnId, ColumnKind, Dir, Editor, Holds, Table, TableEvent, TableSource, Width};
use eframe::egui;

use crate::plc_link::listed::{Key, Listed};
use crate::plc_link::offers::{ARROW, OneClick, follow_open};
use crate::reports::panel::Reports;
use crate::reports::report::{Names, ReportRows};
use crate::reports::to_page::{Asked, Aspect, Head, ListPage, OnScreen, Pages, ToPage};
use crate::shell::ListsView;

/// The rows as a table source; a column's id is its place among the list's columns.
#[derive(Debug)]
pub struct PlainSource<C> {
    cols: Vec<Column>,
    /// The columns the rows have, in order: a user field without a name has none.
    fields: Vec<C>,
    rows: ReportRows,
    /// What each row is.
    are: Vec<Row>,
    checks: crate::checks::column::RowChecks,
    /// Which channel each row is, in the list of them.
    channels: Vec<Key>,
    /// The names of the PLC that is connected, while the project can be written.
    plc: Option<Arc<Listed>>,
    /// The row whose list of them is open, and what that offers.
    list: Option<(usize, PickList)>,
}

/// The arrow that opens the list of the names of the PLC, beside the variable. It is there while a PLC is connected.
const LIST: ColumnId = ColumnId(901);
const LIST_W: f32 = 42.0;

impl<C: PlainRows> crate::checks::column::Checked for PlainSource<C> {
    crate::checks::column::kept!();
    fn row_of(&self, key: usize) -> Row {
        self.are.get(key).cloned().unwrap_or_default()
    }
}

impl<C: ListColumn + ReportColumn> PlainSource<C> {
    fn field(col: ColumnId) -> Option<C> {
        C::ALL.get(usize::from(col.0)).copied()
    }

    fn read(&self, key: usize, c: C) -> Option<&ecad_electrical::reports::Cell> {
        self.rows.rows.get(key)?.get(self.fields.iter().position(|f| *f == c)?)
    }
}

impl<C: PlainRows> PlainSource<C> {
    /// Whether `col` has the variables of channels, while a PLC is connected.
    fn is_variable(&self, col: ColumnId) -> bool {
        self.plc.is_some() && C::VARIABLE.is_some() && Self::field(col) == C::VARIABLE
    }

    fn wrong(&self, key: usize) -> Option<&str> {
        self.plc.as_ref()?.wrong(*self.channels.get(key)?)
    }

    /// The variable of a row. `None`: it has none.
    fn variable(&self, key: usize) -> Option<String> {
        Some(self.read(key, C::VARIABLE?)?.text.clone()).filter(|name| !name.is_empty())
    }

    /// Has the variables picked while a PLC is connected, and read while none is.
    fn offer_variables(&mut self) {
        let id = C::VARIABLE.and_then(PlainList::<C>::id);
        let kind = if self.plc.is_some() { ColumnKind::Set(Editor::Pick) } else { ColumnKind::Read };
        self.cols.retain(|c| c.id != LIST);
        let Some(at) = self.cols.iter().position(|c| Some(c.id) == id) else { return };
        let Some(col) = self.cols.get_mut(at) else { return };
        col.kind = kind;
        let is_off = col.off;
        if self.plc.is_some() {
            let arrow = Column::read(LIST.0, "", Width::Fixed(LIST_W)).unsorted();
            self.cols.insert(at + 1, if is_off { arrow.off_until_ticked() } else { arrow });
        }
    }
}

impl<C: PlainRows> TableSource for PlainSource<C> {
    type Key = usize;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[usize] {
        &self.rows.keys
    }
    fn cell(&self, key: usize, col: ColumnId) -> Cell {
        if col == crate::checks::column::CHECKS {
            return self.checks_cell(key);
        }
        if col == LIST {
            // The open list has an arrow of its own.
            let is_open = self.list.as_ref().is_some_and(|(open, _)| *open == key);
            return if is_open { Cell::Empty } else { Cell::Buttons(vec![ARROW.to_owned()]) };
        }
        if self.is_variable(col) {
            let name = self.variable(key).unwrap_or_default();
            return if self.wrong(key).is_some() { Cell::Badge(name, Tone::Warning) } else { Cell::Input(name) };
        }
        match Self::field(col).and_then(|c| self.read(key, c)) {
            Some(c) if c.not_applicable => Cell::NotApplicable,
            Some(c) => Cell::Text(c.said.as_ref().map_or_else(|| c.text.clone(), crate::text::said)),
            None => Cell::Empty,
        }
    }
    fn tip(&self, key: usize, col: ColumnId) -> Option<String> {
        self.wrong(key).filter(|_| self.is_variable(col)).map(str::to_owned)
    }
    fn is_marked_set(&self, _: usize, col: ColumnId) -> bool {
        self.is_variable(col)
    }
    fn picks(&self, key: usize, _: ColumnId) -> PickList {
        self.list.as_ref().filter(|(open, _)| *open == key).map(|(_, list)| list.clone()).unwrap_or_default()
    }
    fn own_words(&self) -> bool {
        true
    }
    /// Every column's, shown or not, as a report's search reads them.
    fn words(&self, key: usize) -> String {
        let cells = self.rows.rows.get(key).into_iter().flatten();
        cells.map(|c| c.value().to_lowercase()).collect::<Vec<_>>().join("\u{1f}")
    }
    fn rank(&self, key: usize, col: ColumnId) -> Option<Rank> {
        let c = Self::field(col)?;
        Some(self.read(key, c).map_or(Rank::Text(String::new()), |cell| rank_of(c, cell)))
    }
}

/// What the tab of a plain list says, in the language shown.
#[derive(Debug, Clone, Copy)]
pub struct Words {
    /// The table with no rows.
    pub empty: &'static str,
    /// Why Its page is greyed: no row picked, and one drawn nowhere.
    pub pick_first: &'static str,
    pub not_drawn: &'static str,
    /// Why a row is not added, copied or deleted here.
    pub read_only: &'static str,
    /// How many rows.
    pub count: fn(u64) -> String,
}

/// What is a plain list's own, by its columns.
pub trait PlainRows: ListColumn + ReportColumn {
    /// Its table's id, and what the table is called.
    const TABLE: (&'static str, &'static str);
    /// The columns that name a row: they stay in view.
    const NAMES: &'static [Self];
    /// The column with the PLC variable of a channel, which is picked here while a PLC is connected.
    const VARIABLE: Option<Self> = None;
    /// Which channel each row is, in the list of them.
    fn channels(_: &RowsOf) -> Vec<Key> {
        Vec::new()
    }
    fn words() -> Words;
    /// What each row of the list worked out is.
    fn at(of: &RowsOf) -> Vec<RowAt>;
    /// The columns it opens with besides those of the ready-made report, by what the list has.
    fn also_opens(_: &RowsOf) -> &'static [Self] {
        &[]
    }
    /// How wide the column is at first.
    fn wide(self) -> f32;
    /// What the column holds, by which it stands. A list that reads across, clamp to clamp or socket to plug, keeps its
    /// report's order.
    fn holds(self) -> Holds {
        Holds::Own
    }
}

/// What a row of the list is.
#[derive(Debug, Clone, PartialEq)]
pub struct RowAt {
    /// The device it is of, and which part of it (a pin's name).
    pub device: DeviceId,
    pub part: String,
    /// What it is, as its checks are looked for.
    pub is: Row,
    /// Its points, where it is drawn.
    pub points: Vec<ConnectionPointId>,
    /// Where it is drawn.
    pub go: Option<(PageId, Pt)>,
}

impl RowAt {
    /// A row that is its `points`.
    pub(crate) fn drawn(device: DeviceId, part: String, points: Vec<ConnectionPointId>, go: Option<(PageId, Pt)>) -> Self {
        RowAt { device, part, is: points.iter().map(|t| About::ConnectionPoint(*t).into()).collect(), points, go }
    }
}

/// The list whose columns are `C`.
#[derive(Debug)]
pub struct PlainList<C: PlainRows> {
    pub source: PlainSource<C>,
    pub table: Table<usize>,
    /// The pages that show it.
    pub pages: Pages<C>,
    /// What each row is.
    pub at: Vec<RowAt>,
    /// The columns it opens with, and what it is grouped by then: the ready-made report's.
    opens: Vec<C>,
    also_opens: &'static [C],
    opens_by: Option<C>,
    seen: Option<(u64, u64)>,
    /// It is shown: kept in step only then.
    pub shown: bool,
    /// The row to pick and scroll to once the rows are read.
    wanted: Option<RowAt>,
    /// The variable that was picked or typed for a channel, and its row.
    named: Option<Named>,
}

/// A variable that was picked or typed for the channel of a row.
#[derive(Debug, Clone, PartialEq)]
pub struct Named {
    pub row: usize,
    pub(crate) channel: Key,
    pub(crate) variable: String,
}

impl<C: PlainRows> Default for PlainList<C> {
    fn default() -> Self {
        let mut table = Table::new(C::TABLE.0, C::TABLE.1);
        table.toolbar = false;
        table.empty = C::words().empty;
        let ready_made = report::ready_made(C::READY_MADE).and_then(|r| C::choices(&r.lists).cloned());
        Self {
            source: PlainSource {
                cols: Vec::new(),
                fields: Vec::new(),
                rows: ReportRows::default(),
                are: Vec::new(),
                checks: Default::default(),
                channels: Vec::new(),
                plc: None,
                list: None,
            },
            table,
            pages: Pages::default(),
            at: Vec::new(),
            opens_by: ready_made.as_ref().and_then(|c| c.group.as_ref()).map(|g| g.field),
            opens: ready_made.into_iter().flat_map(|c| c.columns).map(|c| c.field).collect(),
            also_opens: &[],
            seen: None,
            shown: false,
            wanted: None,
            named: None,
        }
    }
}

impl<C: PlainRows> PlainList<C> {
    fn id(c: C) -> Option<ColumnId> {
        C::ALL.iter().position(|x| *x == c).and_then(|i| u16::try_from(i).ok()).map(ColumnId)
    }

    /// Take the rows again when the models were worked out again, then go to the row asked for.
    pub fn sync(&mut self, serial: u64, doc: &Document, o: &ReportModels) {
        self.read(serial, doc, o);
        if let Some(k) = self.wanted.take().and_then(|w| self.at.iter().position(|r| *r == w)) {
            self.table.go_to(&self.source, &[k]);
        }
    }

    /// Take the rows again when the models were worked out again. What is picked stays picked where its row went.
    fn read(&mut self, serial: u64, doc: &Document, o: &ReportModels) {
        let key = (serial, o.build_id);
        if self.seen == Some(key) {
            return;
        }
        let first = self.seen.is_none();
        let Some(ListOf { table, of, .. }) = o.on_screen(doc, C::READY_MADE) else { return };
        self.seen = Some(key);
        let names = o.field_names();
        let named = |c: &C| c.field().is_none_or(|f| f.user_no().is_none() || names.contains_key(&f));
        self.source.fields = C::ALL.iter().copied().filter(named).collect();
        self.also_opens = C::also_opens(&of);
        let last = self.source.fields.iter().rev().copied().find(|c| self.opens.contains(c));
        self.source.cols = self
            .source
            .fields
            .iter()
            .filter_map(|c| {
                let title = c.field().and_then(|f| names.get(&f).cloned()).map_or(c.header().into(), std::borrow::Cow::Owned);
                let wide = if Some(*c) == last { Width::Remainder } else { Width::Initial(c.wide()) };
                let column = Column::read(Self::id(*c)?.0, title, wide).groupable().holds(c.holds());
                let column = if C::NAMES.contains(c) { column.stays() } else { column };
                Some(if self.opens_with(*c) { column } else { column.off_until_ticked() })
            })
            .collect();
        // Before its page, the last of what is its own.
        let at = self.source.cols.iter().position(|c| c.holds == Holds::Page).unwrap_or(self.source.cols.len());
        self.source.cols.insert(at, crate::checks::column::column());
        self.source.channels = C::channels(&of);
        self.source.list = None;
        self.source.offer_variables();
        self.source.rows.take(table);
        let was = std::mem::replace(&mut self.at, C::at(&of));
        self.source.are = self.at.iter().map(|r| r.is.clone()).collect();
        self.source.checks.copied();
        if !self.table.selection.is_empty() {
            let now: BTreeMap<_, _> = self.at.iter().enumerate().map(|(k, r)| ((r.device, r.part.as_str()), k)).collect();
            self.table.selection.remap(|k| was.get(k).and_then(|r| now.get(&(r.device, r.part.as_str()))).copied());
        }
        self.table.update(&self.source, Changed::All);
        if first {
            let by = self.opens_by.and_then(Self::id);
            self.table.view.set_group(&self.source, by);
        }
    }

    fn opens_with(&self, c: C) -> bool {
        self.opens.contains(&c) || self.also_opens.contains(&c)
    }

    /// What it is grouped by.
    pub fn grouped(&self) -> Option<C> {
        self.table.view.group_by().and_then(PlainSource::<C>::field)
    }

    /// Whether the grouping is the one it opens with.
    fn group_is_its_own(&self) -> bool {
        self.grouped() == self.opens_by
    }

    /// What is chosen on the list now, as a report has it.
    pub fn chosen(&self) -> OnScreen<C> {
        let sort = self.table.view.sort();
        let sort = sort.and_then(|(col, dir)| Some(SortLine { field: PlainSource::<C>::field(col)?, descending: dir == Dir::Desc }));
        // The columns it opens with are no choice: the page then has the ready-made list's own.
        let shown: Vec<C> = self.table.columns_shown(&self.source).into_iter().filter_map(PlainSource::<C>::field).collect();
        let own = self.source.fields.iter().copied().filter(|c| self.opens_with(*c));
        let as_it_opens = shown.iter().copied().eq(own);
        OnScreen {
            search: self.table.query.trim().to_string(),
            filter: Vec::new(),
            sort,
            group: (!self.group_is_its_own()).then(|| self.grouped()),
            columns: (!as_it_opens && !shown.is_empty()).then_some(shown),
        }
    }

    /// The page whose choices are nearest to the list's, and how they differ; `None` when a page shows the list as it is, or no
    /// page does. The grouping the list opens with is no choice of the person's.
    pub fn differs(&self) -> Option<(&ListPage<C>, Vec<Aspect>)> {
        let (page, how) = self.pages.nearest(&self.chosen(), |a| *a != Aspect::Group || !self.group_is_its_own())?;
        (!how.is_empty()).then_some((page, how))
    }
}

/// A plain list on its tab, whatever its columns are.
pub trait PlainView {
    fn words(&self) -> Words;
    fn table(&self) -> &Table<usize>;
    fn table_mut(&mut self) -> &mut Table<usize>;
    /// What each row is.
    fn rows(&self) -> &[RowAt];
    /// It is shown: kept in step only then.
    fn is_shown(&self) -> bool;
    fn set_shown(&mut self, on: bool);
    /// Bring the pages that show it up to date (`at`: which project, and its change count).
    fn sync_pages(&mut self, at: (u64, u64), doc: &Document);
    /// Bring the rows up to date.
    fn sync_rows(&mut self, serial: u64, doc: &Document, o: &ReportModels);
    /// Go to the row that row `i` of `of` is, once the rows are read: `of` is another report of the same list.
    fn want(&mut self, of: &RowsOf, i: usize);
    /// Forget the copy.
    fn invalidate(&mut self);
    /// Whether a page shows it.
    fn has_page(&self) -> bool;
    fn group_menu(&mut self, ui: &mut egui::Ui);
    fn csv(&self) -> String;
    fn grid(&self) -> Grid;
    /// The box that puts it on a page, and what its head has for that.
    fn dialog(&self, asked: Asked, names: &Names) -> ToPage;
    fn head(&self, writable: bool) -> Head;
    /// Bring the marks of its rows up to date; the row whose checks were asked for.
    fn follow_marks(&mut self, doc: &Document, marks: Option<&Marks>) -> Option<crate::checks::column::Asked>;
    /// Has the names of the PLC that is connected beside the channels, in a list of them.
    fn follow_plc(&mut self, now: Option<&Arc<Listed>>);
    /// The variable that was picked or typed since the last call.
    fn take_named(&mut self) -> Option<Named>;
    /// Says under the cell why that was not taken.
    fn refuse_named(&mut self, row: usize, why: String);
    /// Draw the table. Returns where the row opened is drawn (a double-click or Enter).
    fn show(&mut self, ui: &mut egui::Ui) -> Option<(PageId, Pt)>;

    /// The row picked.
    fn selected(&self) -> Option<&RowAt> {
        let picked = &self.table().selection;
        let k = picked.cursor().or_else(|| picked.keys().iter().next().copied())?;
        self.rows().get(k)
    }
}

impl<C: PlainRows> PlainView for PlainList<C> {
    fn words(&self) -> Words {
        C::words()
    }
    fn table(&self) -> &Table<usize> {
        &self.table
    }
    fn table_mut(&mut self) -> &mut Table<usize> {
        &mut self.table
    }
    fn rows(&self) -> &[RowAt] {
        &self.at
    }
    fn is_shown(&self) -> bool {
        self.shown
    }
    fn set_shown(&mut self, on: bool) {
        self.shown = on;
    }
    fn sync_pages(&mut self, at: (u64, u64), doc: &Document) {
        self.pages.sync(at, doc);
    }
    fn sync_rows(&mut self, serial: u64, doc: &Document, o: &ReportModels) {
        self.sync(serial, doc, o);
    }
    fn want(&mut self, of: &RowsOf, i: usize) {
        self.wanted = C::at(of).into_iter().nth(i);
    }
    fn invalidate(&mut self) {
        self.seen = None;
        self.table.reset();
    }
    fn has_page(&self) -> bool {
        self.pages.any()
    }
    fn group_menu(&mut self, ui: &mut egui::Ui) {
        self.table.group_menu(ui, &self.source);
    }
    fn csv(&self) -> String {
        self.table.csv(&self.source)
    }
    fn grid(&self) -> Grid {
        self.table.grid(&self.source)
    }
    fn dialog(&self, asked: Asked, names: &Names) -> ToPage {
        asked.dialog(&self.pages, &self.chosen(), Vec::new(), names)
    }
    fn head(&self, writable: bool) -> Head {
        Head::of(&self.pages, self.differs(), writable)
    }
    fn follow_marks(&mut self, doc: &Document, marks: Option<&Marks>) -> Option<crate::checks::column::Asked> {
        crate::checks::column::follow(&mut self.table, &mut self.source, doc, marks)
    }
    fn follow_plc(&mut self, now: Option<&Arc<Listed>>) {
        if C::VARIABLE.is_none() || self.source.plc.as_ref().map(Arc::as_ptr) == now.map(Arc::as_ptr) {
            return;
        }
        self.source.plc = now.cloned();
        self.source.list = None;
        self.source.offer_variables();
        self.table.update(&self.source, Changed::All);
    }
    fn take_named(&mut self) -> Option<Named> {
        self.named.take()
    }
    fn refuse_named(&mut self, row: usize, why: String) {
        if let Some(col) = C::VARIABLE.and_then(Self::id) {
            self.table.refuse(row, col, why);
        }
    }
    fn show(&mut self, ui: &mut egui::Ui) -> Option<(PageId, Pt)> {
        let mut go = None;
        let variable = C::VARIABLE.and_then(Self::id).filter(|_| self.source.plc.is_some());
        if let Some(col) = variable {
            let mut open = self.source.list.take();
            follow_open(&mut self.table, col, &mut open, |key| {
                let now = self.source.variable(key);
                Some((self.source.plc.as_ref()?.offers(*self.source.channels.get(key)?, now.as_deref().unwrap_or_default()), now))
            });
            self.source.list = open;
        }
        let click = OneClick::before(ui, &self.table);
        let mut events = self.table.show(ui, &self.source);
        // The names of the PLC open with one click.
        if let Some(col) = variable
            && let Some(key) = click.opens(&self.table, &mut events, col, LIST)
        {
            self.table.start_edit(&self.source, key, col);
        }
        for e in events {
            if self.source.asks_checks(&e) {
                continue;
            }
            match e {
                TableEvent::GoTo { key, .. } | TableEvent::Open(key) => go = self.at.get(key).and_then(|r| r.go),
                TableEvent::Export(what) => crate::workspace::export(ui, what),
                TableEvent::Commit { key, value, .. } => {
                    self.named = self.source.channels.get(key).map(|channel| Named { row: key, channel: *channel, variable: value });
                }
                _ => {}
            }
        }
        go
    }
}

impl Reports {
    /// The plain list on tab `v`, if it has one.
    pub fn plain(&self, v: ListsView) -> Option<&dyn PlainView> {
        Some(match v {
            ListsView::Connectors => &self.connectors,
            ListsView::TerminalList => &self.terminal_list,
            ListsView::IoList => &self.io_list,
            _ => return None,
        })
    }

    pub fn plain_mut(&mut self, v: ListsView) -> Option<&mut dyn PlainView> {
        Some(match v {
            ListsView::Connectors => &mut self.connectors,
            ListsView::TerminalList => &mut self.terminal_list,
            ListsView::IoList => &mut self.io_list,
            _ => return None,
        })
    }

    pub(crate) fn plains_mut(&mut self) -> [&mut dyn PlainView; 3] {
        [&mut self.connectors, &mut self.terminal_list, &mut self.io_list]
    }

    /// Tab `v` is shown: the plain list on it is kept in step, and no other.
    pub(crate) fn show_plain(&mut self, v: ListsView) {
        self.plains_mut().into_iter().for_each(|l| l.set_shown(false));
        if let Some(l) = self.plain_mut(v) {
            l.set_shown(true);
        }
    }
}
