//! A list on screen that is a report's rows and nothing more: every row of the project, each column its report can have (those
//! the ready-made report leaves out are hidden until ticked), read only. Search, sort, group and hide columns are the person's
//! own; [`PlainList::chosen`] says them as a page has them.
//!
//! **Update map.** The rows are taken again when the report models were worked out again, whole; the pages that show the list
//! when the project changed. Any other frame reads nothing.

use std::collections::BTreeMap;

use ecad_electrical::reports::ReportColumn;
use ecad_electrical::reports::kept::{Listed, ReportModels, RowsOf, rank_of};
use ecad_model::naming::order::Rank;
use ecad_model::objects::report::{self, ListColumn, SortLine};
use ecad_model::{DeviceId, Document, PageId, Pt};
use ecad_widgets::table::{Cell, Changed, Column, ColumnId, Dir, Table, TableEvent, TableSource, Width};
use eframe::egui;

use crate::reports::report::ReportRows;
use crate::reports::to_page::{Aspect, ListPage, OnScreen, Pages};

/// The rows as a table source; a column's id is its place among the list's columns.
#[derive(Debug)]
pub struct PlainSource<C> {
    cols: Vec<Column>,
    /// The columns the rows have, in order: a user field without a name has none.
    fields: Vec<C>,
    rows: ReportRows,
}

impl<C: ListColumn + ReportColumn> PlainSource<C> {
    fn field(col: ColumnId) -> Option<C> {
        C::ALL.get(usize::from(col.0)).copied()
    }

    fn read(&self, key: usize, c: C) -> Option<&ecad_electrical::reports::Cell> {
        self.rows.rows.get(key)?.get(self.fields.iter().position(|f| *f == c)?)
    }
}

impl<C: ListColumn + ReportColumn> TableSource for PlainSource<C> {
    type Key = usize;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[usize] {
        &self.rows.keys
    }
    fn cell(&self, key: usize, col: ColumnId) -> Cell {
        match Self::field(col).and_then(|c| self.read(key, c)) {
            Some(c) => Cell::Text(c.said.as_ref().map_or_else(|| c.text.clone(), crate::text::said)),
            None => Cell::Empty,
        }
    }
    fn own_words(&self) -> bool {
        true
    }
    /// Every column's, shown or not, as a report's search reads them.
    fn words(&self, key: usize) -> String {
        let cells = self.rows.rows.get(key).into_iter().flatten();
        cells.map(|c| c.text.to_lowercase()).collect::<Vec<_>>().join("\u{1f}")
    }
    fn rank(&self, key: usize, col: ColumnId) -> Option<Rank> {
        let c = Self::field(col)?;
        Some(self.read(key, c).map_or(Rank::Text(String::new()), |cell| rank_of(c, cell)))
    }
}

/// What a row of the list is.
#[derive(Debug, Clone, PartialEq)]
pub struct RowAt {
    /// The device it is of, and which part of it (a pin's name).
    pub device: DeviceId,
    pub part: String,
    /// Where it is drawn.
    pub go: Option<(PageId, Pt)>,
}

/// The list whose columns are `C`.
#[derive(Debug)]
pub struct PlainList<C: ListColumn + ReportColumn> {
    pub source: PlainSource<C>,
    pub table: Table<usize>,
    /// The pages that show it.
    pub pages: Pages<C>,
    /// What each row is.
    pub at: Vec<RowAt>,
    /// The columns it opens with, and what it is grouped by then: the ready-made report's.
    opens: Vec<C>,
    opens_by: Option<C>,
    seen: Option<(u64, u64)>,
    /// It is shown: kept in step only then.
    pub shown: bool,
}

impl<C: ListColumn + ReportColumn> PlainList<C> {
    /// An empty list; `salt` is its table's id, `name` what the table is called.
    pub fn new(salt: &'static str, name: &'static str, empty: &'static str) -> Self {
        let mut table = Table::new(salt, name);
        table.toolbar = false;
        table.empty = empty;
        let ready_made = report::ready_made(C::READY_MADE).and_then(|r| C::choices(&r.lists).cloned());
        Self {
            source: PlainSource { cols: Vec::new(), fields: Vec::new(), rows: ReportRows::default() },
            table,
            pages: Pages::default(),
            at: Vec::new(),
            opens_by: ready_made.as_ref().and_then(|c| c.group.as_ref()).map(|g| g.field),
            opens: ready_made.into_iter().flat_map(|c| c.columns).map(|c| c.field).collect(),
            seen: None,
            shown: false,
        }
    }

    fn id(c: C) -> Option<ColumnId> {
        C::ALL.iter().position(|x| *x == c).and_then(|i| u16::try_from(i).ok()).map(ColumnId)
    }

    /// Take the rows again when the models were worked out again: `at` says what each is, and `width` how wide a column is at
    /// first. What is picked stays picked where its row went.
    pub fn sync(&mut self, serial: u64, doc: &Document, o: &ReportModels, at: impl Fn(&RowsOf) -> Vec<RowAt>, width: impl Fn(C) -> f32) {
        let key = (serial, o.build_id);
        if self.seen == Some(key) {
            return;
        }
        let first = self.seen.is_none();
        let Some(Listed { table, of, .. }) = o.on_screen(doc, C::READY_MADE) else { return };
        self.seen = Some(key);
        let names = o.field_names();
        let named = |c: &C| c.field().is_none_or(|f| f.user_no().is_none() || names.contains_key(&f));
        self.source.fields = C::ALL.iter().copied().filter(named).collect();
        let last = self.source.fields.iter().rev().copied().find(|c| self.opens.contains(c));
        self.source.cols = self
            .source
            .fields
            .iter()
            .filter_map(|c| {
                let title = c.field().and_then(|f| names.get(&f).cloned()).map_or(c.header().into(), std::borrow::Cow::Owned);
                let wide = if Some(*c) == last { Width::Remainder } else { Width::Initial(width(*c)) };
                let column = Column::read(Self::id(*c)?.0, title, wide).groupable();
                Some(if self.opens.contains(c) { column } else { column.off_until_ticked() })
            })
            .collect();
        self.source.rows.take(table);
        let was = std::mem::replace(&mut self.at, at(&of));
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

    /// Forget the copy.
    pub fn invalidate(&mut self) {
        self.seen = None;
        self.table.reset();
    }

    /// The row picked.
    pub fn selected(&self) -> Option<&RowAt> {
        let k = self.table.selection.cursor().or_else(|| self.table.selection.keys().iter().next().copied())?;
        self.at.get(k)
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
        let own = self.source.fields.iter().copied().filter(|c| self.opens.contains(c));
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

    /// Draw the table. Returns where the row opened is drawn (a double-click or Enter).
    pub fn show(&mut self, ui: &mut egui::Ui) -> Option<(PageId, Pt)> {
        let mut go = None;
        for e in self.table.show(ui, &self.source) {
            match e {
                TableEvent::GoTo { key, .. } | TableEvent::Open(key) => go = self.at.get(key).and_then(|r| r.go),
                TableEvent::Export(what) => crate::workspace::export(ui, what),
                _ => {}
            }
        }
        go
    }
}
