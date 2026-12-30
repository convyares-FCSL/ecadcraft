//! The one table: every manager is a column set and a
//! data source on this table, never a panel of its own.
//!
//! - [`source`]: [`TableSource`], [`Column`], [`Cell`], [`Changed`].
//! - [`view_model`]: the visible order (filter → group → sort), patched in place.
//! - [`selection`], [`tint`], [`edit`]: multi-select, the change tint, inline edit.
//! - [`cells`]: drawing a cell; [`export`]: CSV.
//! - [`read`]: the same look for a table in a page of text.
//!
//! The table draws and reports [`TableEvent`]s; it never runs a command. Its owner turns a commit
//! into the same command the page runs (`ecad-app`'s `lists`), and reports changes back through
//! [`Table::update`] with the keys its update map names. A source may give rows a right-click menu
//! ([`TableSource::row_menu`]; the Menu key or Shift+F10 opens it on the cursor's row); the item picked is read with
//! [`Table::take_menu`]. Rows can be dropped on each other ([`Table::row_drop`], [`TableSource::drop_onto`]). Each person's
//! column choices (which show, their order and widths) are kept for them. A table wider than its room scrolls sideways, with its
//! first columns staying in view; a frame lays out only the rows and columns that are seen.
//!
//! Excluded: anything about projects or commands; the proposal row state; how a workbook is written.

mod body;
pub mod cells;
mod columns;
pub(crate) mod edit;
pub mod export;
mod layout;
pub mod read;
pub(crate) mod selection;
pub(crate) mod source;
pub mod strip;
pub(crate) mod tint;
pub(crate) mod view_model;

pub use cells::paint_picture;
pub use edit::{CellEdit, Refusal};
pub use selection::Selection;
pub use source::{
    Align, Cell, Changed, Column, ColumnId, ColumnKind, Editor, GroupHead, Holds, Landing, Lane, LaneCell, MenuItem, Picture, Swatch, TableSource,
    TerminalCell, Width, Words,
};
pub use tint::{TINT_SECONDS, TintMap};
pub use view_model::{Dir, Row, ViewModel, natural_cmp};

use egui::{Id, Key, Modifiers, Rect, Response, Role, Sense, Stroke, Ui, WidgetInfo, pos2, vec2};
use {crate::tokens::line, crate::tokens::size, crate::tokens::space, crate::tokens::ui_type};

use crate::color;
use crate::prim::{self, Chip, Field, FieldKind, Kind};

/// The editor of a [`Editor::Choice`] cell: a pick from the list commits at once; Up and Down step
/// through the words; Enter commits, Esc reverts, Tab commits and moves on. The keys come to the table
/// (`table`, which keeps focus while a cell is edited); the edit ends unchanged when the table loses
/// focus with the list closed. Returns how the edit ended.
fn choice_editor<K>(
    ui: &mut Ui, e: &mut CellEdit<K>, words: &'static [&'static str], label: &str, width: f32, table: Id,
) -> Option<(bool, bool, bool)> {
    let none = crate::i18n::t(ui.ctx(), "none");
    let shown: Vec<&str> = words.iter().map(|w| if w.is_empty() { none } else { crate::i18n::t(ui.ctx(), w) }).collect();
    let mut at = words.iter().position(|w| w.eq_ignore_ascii_case(e.text.trim())).unwrap_or(0);
    let resp = crate::control::Select::new(&mut at, &shown, label).width(width).show(ui);
    if std::mem::take(&mut e.focus) {
        ui.memory_mut(|m| m.request_focus(table));
        return None;
    }
    if resp.changed() {
        e.text = words.get(at).copied().unwrap_or_default().to_string();
        return Some((true, false, true));
    }
    if !ui.memory(|m| m.has_focus(table)) {
        return (!egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp))).then_some((false, false, false));
    }
    let (up, down, enter, esc, tab) = ui.input_mut(|i| {
        (
            i.consume_key(Modifiers::NONE, Key::ArrowUp),
            i.consume_key(Modifiers::NONE, Key::ArrowDown),
            i.consume_key(Modifiers::NONE, Key::Enter),
            i.consume_key(Modifiers::NONE, Key::Escape),
            i.consume_key(Modifiers::NONE, Key::Tab),
        )
    });
    if up || down {
        let n = words.len().max(1);
        let next = if down { (at + 1) % n } else { (at + n - 1) % n };
        e.text = words.get(next).copied().unwrap_or_default().to_string();
    }
    (enter || esc || tab).then_some((!esc, tab, true))
}

/// The editor of an [`Editor::Pick`] cell: its list opens with the edit; a pick commits, closing it does not.
fn pick_editor<S: TableSource>(ui: &mut Ui, e: &mut CellEdit<S::Key>, src: &S, label: &str, width: f32) -> Option<(bool, bool, bool)> {
    let list = src.picks(e.key, e.col);
    let opened = std::mem::take(&mut e.focus);
    // Keys typed on the cell open its list with them in the field.
    let query = if opened && e.typed { std::mem::replace(&mut e.text, e.original.clone()) } else { String::new() };
    let of_text = || list.items.iter().find(|i| i.value == e.text || i.text == e.text).map_or(e.text.as_str(), |i| i.value.as_str());
    let current = list.typed.as_deref().unwrap_or_else(of_text);
    let shown = crate::pick::PickSelect::new(&list, current, &e.text, label).width(width).open(opened).query(query).show(ui);
    match shown.picked {
        Some(p) => {
            e.text = match p {
                crate::pick::Picked::Item(v) => v,
                crate::pick::Picked::Own(v) => src.own_value(e.col, &v),
            };
            e.typed = true;
            Some((true, false, true))
        }
        None => (!shown.open).then_some((false, false, true)),
    }
}

/// What an empty table says unless its owner gives its own words.
const NOTHING: &str = "Nothing to list.";
/// What a table says when it has rows and the search and the chips hide them all.
pub const NO_MATCH: &str = "No rows match.";

/// What a table reports to its owner.
#[derive(Clone, Debug, PartialEq)]
pub enum TableEvent<K> {
    /// The user changed the selection (in the shown order): select these objects on the page.
    Selected(Vec<K>),
    /// Go to where a read value is set (a read cell with a target, or Enter on one).
    GoTo { key: K, col: ColumnId },
    /// An inline edit was committed: run the column's command with `value`.
    Commit { key: K, col: ColumnId, value: String },
    /// A row was double-clicked outside a set cell, or Enter pressed on a cell with no target.
    Open(K),
    /// Copy as CSV or Save as Excel was pressed, or Ctrl+C on the rows picked.
    Export(export::Export),
    /// Button `index` of a [`Cell::Buttons`] cell was pressed.
    Button { key: K, col: ColumnId, index: usize },
}

/// One table's state: the view, the selection, tints and the edit. The values stay in the source.
#[derive(Debug)]
pub struct Table<K: Ord> {
    id: Id,
    /// Its accessible name ("Devices"): the search field is "Search Devices".
    pub name: &'static str,
    pub view: ViewModel<K>,
    pub selection: Selection<K>,
    pub tint: TintMap<K>,
    pub edit: Option<CellEdit<K>>,
    pub refusal: Option<Refusal<K>>,
    /// Why no cell can be edited now ([`lock_all`]), read as each frame starts.
    locked: Option<String>,
    /// A refusal to announce at the end of the frame (the live region).
    announce: Option<String>,
    /// The column the keyboard is on.
    pub cursor_col: Option<ColumnId>,
    /// The search text (the field in the toolbar edits it).
    pub query: String,
    /// Show the toolbar (search, chips, group, export).
    pub toolbar: bool,
    /// The toolbar has Copy as CSV and Save as Excel. Off where the ribbon's Export does both.
    pub export_buttons: bool,
    /// What an empty table says.
    pub empty: &'static str,
    scroll_to: Option<K>,
    /// The rows in view, from the top of the first, when the list was last drawn as one scrolling column.
    in_view: Option<egui::Rangef>,
    built: bool,
    /// egui's time at the last frame drawn: changes reported between frames are tinted from it.
    now: f64,
    /// Rows laid out on the last frame (tests: virtualised).
    pub rows_drawn: usize,
    /// Captions over runs of columns (the terminal plan: inside | the strip | outside),
    /// drawn in a band above the column titles: the caption and its first and last column.
    pub bands: Vec<Band>,
    /// The column chooser is open: a tick per column, which ones the table shows. Opened from the
    /// ribbon's Columns or a right-click on a column title; what is hidden is remembered per person.
    pub columns_open: bool,
    /// What the person chose for the columns, read as each frame starts.
    kept: columns::Kept,
    /// The column whose heading is being dragged to another place.
    moving: Option<ColumnId>,
    /// How far the columns are scrolled sideways, and by how much a drag at the edge moves them next.
    scrolled: f32,
    nudge: f32,
    /// The width the columns had to show in, as last drawn.
    across: f32,
    /// A column to bring into view.
    col_to: Option<ColumnId>,
    /// The keyboard went to the cell it is on: the cell is ringed.
    by_keys: bool,
    /// The Columns button at the header row's right end, as last drawn: the chooser drops from it.
    chooser_button: Option<Rect>,
    /// The row menu item last picked (the row and the item's index), until [`Table::take_menu`] takes it.
    menu: Option<(K, usize)>,
    /// Rows can be dragged out of the table (a device onto the page beside it).
    pub row_drag: bool,
    /// The row a drag started on, until [`Table::take_dragged`] takes it.
    dragged: Option<K>,
    /// Rows can be dragged onto each other ([`Table::take_dropped`]); the source says what a drop does.
    pub row_drop: bool,
    /// The row being dragged onto another.
    dropping: Option<K>,
    /// The row last dropped and the one it was dropped on, until [`Table::take_dropped`] takes them.
    dropped: Option<(K, Option<K>)>,
    /// The row last dropped on a group's heading, until [`Table::take_dropped_into`] takes it.
    dropped_into: Option<(K, String)>,
    /// The item last picked in the menu of a group's heading, until [`Table::take_heading_menu`] takes it.
    heading_menu: Option<(String, usize)>,
    /// The item last picked in the menu of a column's title, until [`Table::take_column_menu`] takes it.
    column_menu: Option<(ColumnId, usize)>,
    /// The row whose menu the keyboard opened, and whether it is still to be opened.
    key_menu: Option<(K, bool)>,
    /// The rows picked are to be copied at the next frame.
    copying: bool,
}

/// A caption over the columns from `first` to `last`.
#[derive(Clone, Debug, PartialEq)]
pub struct Band {
    pub caption: &'static str,
    pub first: ColumnId,
    pub last: ColumnId,
}

/// The text an edit of `key`'s cell in column `c` starts with; `None` when the cell is not set here.
pub(super) fn set_text<S: TableSource>(src: &S, key: S::Key, c: &Column) -> Option<String> {
    let picks = c.kind == ColumnKind::Set(Editor::Pick);
    match src.cell(key, c.id) {
        _ if !c.is_set() => None,
        Cell::Input(v) | Cell::Tree { text: v, set: true, .. } => Some(v),
        Cell::Terminal(t) if t.editable => Some(t.typed.unwrap_or(t.label)),
        Cell::Colour(_, v) if picks && src.is_picked_here(key, c.id) => Some(v),
        Cell::Provisional(v) | Cell::Badge(v, _) if src.is_marked_set(key, c.id) => Some(v),
        _ => None,
    }
}

impl<K: Copy + Ord + std::hash::Hash + std::fmt::Debug> Table<K> {
    /// A table; `salt` keeps its id apart from other tables'.
    pub fn new(salt: &'static str, name: &'static str) -> Self {
        Self {
            id: Id::unique(("ecad.table", salt)),
            name,
            view: ViewModel::default(),
            selection: Selection::default(),
            tint: TintMap::default(),
            edit: None,
            refusal: None,
            locked: None,
            announce: None,
            cursor_col: None,
            query: String::new(),
            toolbar: true,
            export_buttons: true,
            empty: NOTHING,
            scroll_to: None,
            in_view: None,
            built: false,
            now: 0.0,
            rows_drawn: 0,
            bands: Vec::new(),
            columns_open: false,
            kept: columns::Kept::default(),
            moving: None,
            scrolled: 0.0,
            across: 0.0,
            nudge: 0.0,
            col_to: None,
            by_keys: false,
            chooser_button: None,
            menu: None,
            row_drag: false,
            dragged: None,
            row_drop: false,
            dropping: None,
            dropped: None,
            dropped_into: None,
            heading_menu: None,
            column_menu: None,
            key_menu: None,
            copying: false,
        }
    }

    /// The row menu item picked since the last call: the row and the index in [`TableSource::row_menu`].
    pub fn take_menu(&mut self) -> Option<(K, usize)> {
        self.menu.take()
    }

    /// The item picked in the menu of a group's heading since the last call: the group and the index in
    /// [`TableSource::heading_menu`].
    pub fn take_heading_menu(&mut self) -> Option<(String, usize)> {
        self.heading_menu.take()
    }

    /// The item picked in the menu of a column's title since this was last asked: the column, and the item's place in its
    /// [`TableSource::column_menu`].
    pub fn take_column_menu(&mut self) -> Option<(ColumnId, usize)> {
        self.column_menu.take()
    }

    /// The row dropped on a group's heading since the last call, and the group, where [`TableSource::drop_into`] allows it.
    pub fn take_dropped_into(&mut self) -> Option<(K, String)> {
        self.dropped_into.take()
    }

    /// The row a drag has started on since the last call, in a table whose rows can be dragged ([`Table::row_drag`]).
    pub fn take_dragged(&mut self) -> Option<K> {
        self.dragged.take()
    }

    /// The row dropped since the last call and the row it was dropped on (`None`: above or below them all), in a table whose
    /// rows can be dropped on each other ([`Table::row_drop`]), where [`TableSource::drop_onto`] allows it.
    pub fn take_dropped(&mut self) -> Option<(K, Option<K>)> {
        self.dropped.take()
    }

    pub fn id(&self) -> Id {
        self.id
    }

    /// Whether the view has been built since it was created or [`Table::reset`].
    pub fn built(&self) -> bool {
        self.built
    }

    /// Forget the view: the next [`Table::update`] builds it whole (shown again, reload).
    pub fn reset(&mut self) {
        self.built = false;
    }

    /// The update map's entry point: rebuild on [`Changed::All`] or before the first build, patch
    /// the keys of [`Changed::Keys`] (tinting the cells whose look changed), nothing for
    /// [`Changed::Nothing`]. The tint starts at the last frame's time.
    pub fn update<S: TableSource<Key = K>>(&mut self, src: &S, changed: Changed<K>) {
        let now = self.now;
        self.update_at(src, changed, now);
    }

    /// [`Table::update`] with the tint starting at `now` (egui's time, seconds).
    pub fn update_at<S: TableSource<Key = K>>(&mut self, src: &S, changed: Changed<K>, now: f64) {
        match changed {
            _ if !self.built => {
                self.view.rebuild(src);
                self.tint.clear();
                self.built = true;
            }
            Changed::All => {
                self.view.rebuild(src);
                self.tint.clear();
            }
            Changed::Keys(keys) => {
                let cells = self.view.patch(src, &keys);
                self.tint.mark(cells, now);
            }
            Changed::Nothing => return,
        }
        let view = &self.view;
        self.selection.retain(|k| view.has(k));
        if self.edit.as_ref().is_some_and(|e| !view.has(e.key)) {
            self.edit = None;
        }
    }

    /// Select `keys` (they were selected on the page) and scroll to the first shown one. Reports
    /// nothing back.
    pub fn reveal(&mut self, keys: &[K]) {
        let shown: Vec<K> = keys.iter().copied().filter(|k| self.view.has(*k)).collect();
        if shown.iter().copied().collect::<std::collections::BTreeSet<_>>() == *self.selection.keys() {
            return;
        }
        self.selection.set(shown.iter().copied());
        self.scroll_to = shown.first().copied();
    }

    /// Go to the rows `keys`: they are picked and the first of them scrolled to, picked before or not. When the search, a
    /// chip or a folded group hides one, all rows are shown.
    pub fn go_to<S: TableSource<Key = K>>(&mut self, src: &S, keys: &[K]) {
        let there: Vec<K> = keys.iter().copied().filter(|k| self.view.has(*k)).collect();
        if there.iter().any(|k| self.view.row_of(*k).is_none()) {
            self.query.clear();
            self.view.uncover(src, &there);
        }
        self.scroll_to = there.iter().copied().min_by_key(|k| self.view.row_of(*k));
        self.selection.set(there);
    }

    /// The owner refused a commit: show `message` under the cell; the cell shows the source's
    /// value again.
    pub fn refuse(&mut self, key: K, col: ColumnId, message: impl Into<String>) {
        self.refusal = Some(Refusal { key, col, message: message.into() });
    }

    /// Start editing `key`'s cell in `col` when it is a set cell. Returns whether it started. While every table is
    /// locked ([`lock_all`]) an edit of a set column is refused under its cell, with the reason, and announced.
    pub fn start_edit<S: TableSource<Key = K>>(&mut self, src: &S, key: K, col: ColumnId) -> bool {
        let set = src.columns().iter().any(|c| c.id == col && c.is_set());
        if set && let Some(why) = self.locked.clone() {
            self.refusal = Some(Refusal { key, col, message: why.clone() });
            self.announce = Some(why);
            return false;
        }
        let text = src.columns().iter().find(|c| c.id == col).and_then(|c| set_text(src, key, c));
        let Some(text) = text else { return false };
        self.edit = Some(CellEdit::new(key, col, text));
        self.refusal = None;
        self.on_column(col);
        true
    }

    /// The keyboard goes to column `col`, which is brought into view.
    fn on_column(&mut self, col: ColumnId) {
        self.cursor_col = Some(col);
        self.col_to = Some(col);
    }

    /// The next set cell after (`key`, `col`) in the shown order: later in the row, then the
    /// following rows.
    pub fn next_set_cell<S: TableSource<Key = K>>(&self, src: &S, key: K, col: ColumnId) -> Option<(K, ColumnId)> {
        let shown = self.view.visible_keys();
        let start = shown.iter().position(|k| *k == key)?;
        let cols = self.standing(src.columns()).cols;
        let after = cols.iter().position(|c| c.id == col).unwrap_or(0);
        for (n, k) in shown.iter().enumerate().skip(start) {
            for (pos, c) in cols.iter().enumerate().filter(|(_, c)| c.is_set()) {
                if n == start && pos <= after {
                    continue;
                }
                if set_text(src, *k, c).is_some() {
                    return Some((*k, c.id));
                }
            }
        }
        None
    }

    /// The keyboard while the table has focus and no cell is being edited.
    fn keys<S: TableSource<Key = K>>(&mut self, ui: &Ui, src: &S, out: &mut Vec<TableEvent<K>>) {
        let (left, right) =
            ui.input(|i| (i.modifiers.is_none() && i.key_pressed(Key::ArrowLeft), i.modifiers.is_none() && i.key_pressed(Key::ArrowRight)));
        let menu = ui.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::F10) || i.consume_key(Modifiers::NONE, Key::Menu));
        let (up, down, enter, f2, tab, all, shift, esc) = ui.input(|i| {
            (
                i.key_pressed(Key::ArrowUp),
                i.key_pressed(Key::ArrowDown),
                i.key_pressed(Key::Enter),
                i.key_pressed(Key::F2),
                i.key_pressed(Key::Tab),
                i.modifiers.command && i.key_pressed(Key::A),
                i.modifiers.shift,
                i.key_pressed(Key::Escape),
            )
        });
        // The shown keys are listed only when a key needs them, never every frame.
        let shown = if up || down || all { self.view.visible_keys() } else { Vec::new() };
        if up || down {
            self.refusal = None;
            if let Some(k) = self.selection.step(&shown, if up { -1 } else { 1 }, shift) {
                self.scroll_to = Some(k);
                out.push(TableEvent::Selected(self.selection.in_order(&shown)));
            }
        }
        if all {
            self.selection.all(&shown);
            out.push(TableEvent::Selected(self.selection.in_order(&shown)));
        }
        if esc {
            self.refusal = None;
        }
        let Some(k) = self.selection.cursor() else { return };
        // The Menu key, or Shift+F10, opens the row's menu as a right-click does.
        if menu && src.has_row_menu() {
            self.key_menu = Some((k, true));
            self.scroll_to = Some(k);
            return;
        }
        // On a tree row, Right unfolds a folded row (as a click on its chevron), then goes to its first
        // row under it; Left folds an open row, then goes to the row it is under.
        if left || right {
            let tree = |k: K| {
                src.columns().iter().find_map(|c| match src.cell(k, c.id) {
                    Cell::Tree { depth, open, .. } => Some((c.id, depth, open)),
                    _ => None,
                })
            };
            if let Some((col, depth, open)) = tree(k) {
                if open == Some(left) {
                    out.push(TableEvent::Button { key: k, col, index: 0 });
                } else {
                    let shown = self.view.visible_keys();
                    let at = shown.iter().position(|x| *x == k);
                    let to = match at {
                        Some(at) if right && open == Some(true) => shown.get(at + 1).copied().filter(|n| tree(*n).is_some_and(|(_, d, _)| d > depth)),
                        Some(at) if left && depth > 0 => shown[..at].iter().rev().copied().find(|p| tree(*p).is_some_and(|(_, d, _)| d < depth)),
                        _ => None,
                    };
                    if let Some(to) = to {
                        self.selection.click(to);
                        self.scroll_to = Some(to);
                        out.push(TableEvent::Selected(vec![to]));
                    }
                }
            } else {
                // On any other row they go to the column beside.
                let cols: Vec<ColumnId> = self.standing(src.columns()).cols.iter().map(|c| c.id).collect();
                let at = self.cursor_col.and_then(|c| cols.iter().position(|x| *x == c));
                let to = at.map_or(0, |i| if left { i.saturating_sub(1) } else { (i + 1).min(cols.len().saturating_sub(1)) });
                if let Some(c) = cols.get(to) {
                    self.on_column(*c);
                    self.by_keys = true;
                }
            }
        }
        let col = self.cursor_col.or_else(|| self.standing(src.columns()).cols.first().map(|c| c.id));
        // Typing on a picked cell that is set here starts its edit with what is typed, as Enter would with the
        // value (the typed text replaces it).
        let typed: String = ui.input(|i| {
            if i.modifiers.command || i.modifiers.alt {
                return String::new();
            }
            i.events.iter().filter_map(|e| if let egui::Event::Text(t) = e { Some(t.as_str()) } else { None }).collect()
        });
        if !typed.trim().is_empty()
            && let Some(c) = col
            && self.start_edit(src, k, c)
            && let Some(e) = self.edit.as_mut()
        {
            e.text = typed;
            e.typed = true;
            return;
        }
        if tab {
            let from = col.unwrap_or(ColumnId(0));
            if let Some((nk, nc)) = self.next_set_cell(src, k, from) {
                self.selection.click(nk);
                self.on_column(nc);
                self.by_keys = true;
                self.scroll_to = Some(nk);
            }
        }
        if (enter || f2)
            && let Some(col) = col
        {
            if self.start_edit(src, k, col) {
                // The Enter that opens a cell's list picks nothing from it.
                ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
                return;
            }
            if !enter {
                return;
            }
            match src.cell(k, col) {
                Cell::Read { go: true, .. } | Cell::Mark { .. } => out.push(TableEvent::GoTo { key: k, col }),
                Cell::Colour(..) if src.leads(k, col) => out.push(TableEvent::GoTo { key: k, col }),
                _ => out.push(TableEvent::Open(k)),
            }
        }
    }

    /// The search field (`width` px), as the toolbar draws it. The Project workspace puts
    /// it in the workspace's head instead.
    pub fn search_field(&mut self, ui: &mut Ui, width: f32) -> Response {
        let label = crate::i18n::format(ui.ctx(), "Search {table}", &[("table", self.name.to_string())]);
        let search = crate::i18n::t(ui.ctx(), "Search");
        Field::new(&mut self.query, FieldKind::Search, &label).placeholder(search).width(width).show(ui)
    }

    /// The source's filter chips, as the toolbar draws them, and the switch that joins two or more.
    pub fn chip_row<S: TableSource<Key = K>>(&mut self, ui: &mut Ui, src: &S) {
        if src.chips().is_empty() {
            return;
        }
        // All first: on while no chip filters, and a click takes every chip off.
        let all = format!("{} {}", crate::i18n::t(ui.ctx(), "All"), self.view.plain_count());
        if Chip::new(&all).selected(!self.view.any_chip()).show(ui).response.clicked() {
            for i in 0..src.chips().len() {
                self.view.set_chip(src, i, false);
            }
        }
        // Each chip says how many rows it holds.
        for (i, chip) in src.chips().iter().enumerate() {
            let on = self.view.chip_on(i);
            let words = format!("{} {}", crate::i18n::t(ui.ctx(), chip), self.view.chip_count(i));
            if Chip::new(&words).selected(on).show(ui).response.clicked() {
                self.view.set_chip(src, i, !on);
            }
        }
        if self.view.joined() {
            let words = [crate::i18n::t(ui.ctx(), "All of these"), crate::i18n::t(ui.ctx(), "Any of these")];
            let mut any = usize::from(self.view.any_of());
            prim::segmented(ui, &mut any, &words);
            self.view.set_any_of(src, any == 1);
        }
    }

    /// The Group menu over the source's groupable columns, as the toolbar draws it (nothing when
    /// no column groups).
    pub fn group_menu<S: TableSource<Key = K>>(&mut self, ui: &mut Ui, src: &S) {
        let groupable: Vec<&Column> = src.columns().iter().filter(|c| c.groupable).collect();
        if groupable.is_empty() {
            return;
        }
        let now = match self.view.group_by().and_then(|g| groupable.iter().find(|c| c.id == g)) {
            Some(c) => crate::i18n::t(ui.ctx(), &c.title),
            None => crate::i18n::t(ui.ctx(), "None"),
        };
        let mut pick = None;
        let group = crate::i18n::format(ui.ctx(), "Group {table}", &[("table", self.name.to_string())]);
        ui.menu_button(crate::i18n::format(ui.ctx(), "Group: {now}", &[("now", now.to_string())]), |ui| {
            if ui.button(crate::i18n::t(ui.ctx(), "None")).clicked() {
                pick = Some(None);
            }
            for c in &groupable {
                if ui.button(crate::i18n::t(ui.ctx(), &c.title)).clicked() {
                    pick = Some(Some(c.id));
                }
            }
        })
        .response
        .widget_info(|| WidgetInfo::labeled(Role::Button, true, &group));
        if let Some(g) = pick {
            self.view.set_group(src, g);
        }
    }

    /// The rows listed, as CSV (the toolbar's Copy as CSV).
    pub fn csv<S: TableSource<Key = K>>(&self, src: &S) -> String {
        export::csv(src, &self.exported(src), &self.view.listed_keys(), self.view.words())
    }

    /// The rows listed, for a workbook (the toolbar's Save as Excel).
    pub fn grid<S: TableSource<Key = K>>(&self, src: &S) -> export::Grid {
        export::grid(self.name, src, &self.exported(src), &self.view.listed_keys(), self.view.words())
    }

    /// Copy the rows picked at the next frame, as Ctrl+C does while the table has the keys.
    pub fn copy_picked(&mut self) {
        self.copying = true;
    }

    /// The rows picked and shown, as cells for the clipboard; `None` with none picked.
    fn cells<S: TableSource<Key = K>>(&self, ctx: &egui::Context, src: &S) -> Option<export::Export> {
        let keys = self.selection.in_order(&self.view.visible_keys());
        let columns: Vec<Column> = self.exported(src).into_iter().filter(|c| !c.title.is_empty()).collect();
        let headings: Vec<&str> = columns.iter().map(|c| crate::i18n::t(ctx, if c.long.is_empty() { &c.title } else { c.long })).collect();
        (!keys.is_empty()).then(|| export::Export::Cells(export::cells(src, &columns, &headings, &keys, self.view.words()), keys.len()))
    }

    /// The toolbar: search, chips, group, export, the row count. The row count and the export buttons, where it has them, keep the right end of the
    /// first line; the search, chips and group take the room left of them and wrap onto more lines when it is short, so
    /// nothing draws over another.
    fn show_toolbar<S: TableSource<Key = K>>(&mut self, ui: &mut Ui, src: &S, out: &mut Vec<TableEvent<K>>) {
        let n = self.view.item_count();
        let count = crate::i18n::count(ui.ctx(), n as u64, "{n} row", "{n} rows");
        let copy = crate::i18n::t(ui.ctx(), "Copy as CSV");
        let excel = crate::i18n::t(ui.ctx(), "Save as Excel\u{2026}");
        let width_of = |ui: &Ui, text: &str, style: ui_type::TypeStyle| {
            ui.painter().layout_no_wrap(text.to_string(), crate::fonts::font(ui.ctx(), style), egui::Color32::PLACEHOLDER).size().x
        };
        // What the right end takes: the count (at most 200 px), the buttons and the gaps.
        let mut right_w = width_of(ui, &count, ui_type::SMALL).min(200.0) + 2.0 * space::M + ui.spacing().item_spacing.x;
        if self.export_buttons {
            let words = width_of(ui, copy, ui_type::SMALL) + width_of(ui, excel, ui_type::SMALL);
            right_w += words + 4.0 * space::M + 2.0 * ui.spacing().item_spacing.x;
        }
        let full = ui.available_width();
        let left_w = (full - right_w).max(120.0);
        let top = ui.cursor().min;
        // The right end first: the left part, which may be taller, then sets where the table starts.
        let first = Rect::from_min_max(pos2(top.x + full - right_w, top.y), pos2(top.x + full, top.y + size::CONTROL));
        ui.scope_builder(egui::UiBuilder::new().max_rect(first).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
            if self.export_buttons && ui.add(prim::Button::new(copy).kind(Kind::Quiet).small()).clicked() {
                out.push(TableEvent::Export(export::Export::Copy(self.csv(src))));
            }
            if self.export_buttons && ui.add(prim::Button::new(excel).kind(Kind::Quiet).small()).clicked() {
                out.push(TableEvent::Export(export::Export::Excel(self.grid(src))));
            }
            let g = cells::fitted(ui, &count, ui_type::SMALL, color(crate::SHELL.text_3), 200.0);
            let (r, _) = ui.allocate_exact_size(g.size(), Sense::hover());
            ui.painter().galley(r.min, g, color(crate::SHELL.text_3));
        });
        ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(top, vec2(left_w, 4000.0))), |ui| {
            ui.horizontal_wrapped(|ui| {
                self.search_field(ui, 220.0f32.min(left_w));
                self.chip_row(ui, src);
                self.group_menu(ui, src);
            });
        });
    }

    /// Draw the table. Returns what happened.
    pub fn show<S: TableSource<Key = K>>(&mut self, ui: &mut Ui, src: &S) -> Vec<TableEvent<K>> {
        let mut out = Vec::new();
        self.now = ui.input(|i| i.time);
        self.locked = locked(ui.ctx());
        self.read_columns(ui.ctx());
        if !self.built {
            self.update(src, Changed::All);
        }
        self.view.set_words(src, Words::shown(ui.ctx()));
        if self.toolbar {
            self.show_toolbar(ui, src, &mut out);
        }
        let query = self.query.clone();
        self.view.set_query(src, &query);
        let now = ui.input(|i| i.time);
        if self.tint.live(now) {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
        } else {
            self.tint.prune(now);
        }

        // The table keeps keyboard focus between clicks (Tab and the arrows stay with it).
        let area = ui.available_rect_before_wrap();
        if self.columns_open {
            self.chooser(ui, src, area);
        }
        let focus = ui.interact(area, self.id, Sense::focusable_noninteractive());
        let focused = focus.has_focus();
        if focused {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(self.id, egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true })
            });
            if self.edit.is_none() {
                self.keys(ui, src, &mut out);
                self.copying |= ui.input(|i| i.events.contains(&egui::Event::Copy));
            }
        }
        if std::mem::take(&mut self.copying) {
            out.extend(self.cells(ui.ctx(), src).map(TableEvent::Export));
        }

        if self.view.rows().is_empty() {
            let words = if self.view.plain_count() > 0 || self.view.any_chip() {
                crate::i18n::t(ui.ctx(), NO_MATCH)
            } else {
                crate::i18n::t(ui.ctx(), self.empty)
            };
            let g = cells::fitted(ui, words, ui_type::BODY, color(crate::SHELL.text_2), ui.available_width());
            let (r, resp) = ui.allocate_exact_size(g.size() + vec2(0.0, space::M), Sense::hover());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
            ui.painter().galley(r.min + vec2(space::M, space::XS), g, color(crate::SHELL.text_2));
            self.rows_drawn = 0;
            return out;
        }
        // A window's first sizing pass has no real width yet. Lay out nothing then; the next pass draws.
        if ui.is_sizing_pass() {
            ui.allocate_space(vec2(ui.available_width(), size::ROW_TABLE * 4.0));
            self.rows_drawn = 0;
            return out;
        }
        self.body(ui, src, focused, now, &mut out);
        if let Some(said) = self.announce.take() {
            crate::live::announce(ui.ctx(), &said);
        }
        out
    }

    /// Row `k`'s menu while it is open: by a right-click (`right_clicked`: anywhere on the row) at the pointer, by the keyboard
    /// under the row. The item picked.
    /// `key_menu`: [`Table::key_menu`]; `table`: the table's id, which has the keyboard again after it.
    fn row_menu<S: TableSource<Key = K>>(
        key_menu: &mut Option<(K, bool)>, table: Id, resp: &Response, right_clicked: bool, src: &S, k: K,
    ) -> Option<usize> {
        let ctx = &resp.ctx;
        if right_clicked {
            *key_menu = None;
        }
        let by_key = key_menu.filter(|(x, _)| *x == k).map(|(_, opening)| opening);
        // A row that offers nothing opens nothing.
        if (right_clicked || by_key == Some(true)) && src.row_menu(k).is_empty() {
            *key_menu = None;
            return None;
        }
        let mut popup = egui::Popup::context_menu(resp);
        if right_clicked {
            popup = popup.open_memory(Some(egui::SetOpenCommand::Bool(true)));
        }
        if let Some(opening) = by_key {
            if opening {
                egui::Popup::open_id(ctx, egui::Popup::default_response_id(resp));
            }
            popup = popup.at_position(resp.rect.left_bottom() + vec2(space::XL, 0.0));
        }
        let mut picked = None;
        let shown = popup.show(|ui| {
            let (enabled, chosen) = menu_items(ui, &src.row_menu(k));
            if chosen.is_some() {
                picked = chosen;
                ui.close();
            }
            if let Some(opening) = by_key {
                walk_menu(ui, &enabled, opening);
            }
        });
        if by_key.is_some() {
            if shown.is_some() && picked.is_none() {
                *key_menu = Some((k, false));
            } else {
                // Closed: the table has the keyboard again.
                *key_menu = None;
                ctx.memory_mut(|m| m.request_focus(table));
            }
        }
        picked
    }

    /// While row `k` is dragged: the row or the heading it would land on is ringed (`over`; anywhere else in `area`, the whole table) and the
    /// pointer says what letting go does, or why it does nothing. Esc drops it nowhere.
    fn drag_over<S: TableSource<Key = K>>(&mut self, ui: &Ui, src: &S, k: K, over: Option<(Over<K>, Rect)>, area: Rect) {
        let s = crate::SHELL;
        let (at, released, down) = ui.input(|i| (i.pointer.interact_pos(), i.pointer.primary_released(), i.pointer.primary_down()));
        if crate::keys::escape_pressed(ui.ctx()) || !(down || released) {
            self.dropping = None;
            ui.ctx().stop_dragging();
            return;
        }
        if released {
            self.dropping = None;
        }
        let Some(p) = at.filter(|p| area.contains(*p)) else {
            ui.ctx().set_cursor_icon(egui::CursorIcon::NoDrop);
            return;
        };
        let into = if let Some((Over::Heading(g), _)) = &over { src.drop_into(k, g) } else { None };
        let over = over.filter(|(o, _)| into.is_some() || matches!(o, Over::Row(_)));
        let landing = into.unwrap_or_else(|| src.drop_onto(k, if let Some((Over::Row(x), _)) = &over { Some(*x) } else { None }));
        let (words, ok) = match landing {
            Landing::There(w) => (w, true),
            Landing::Nowhere(w) => (w, false),
        };
        if released {
            match over {
                _ if !ok => {}
                Some((Over::Heading(g), _)) => self.dropped_into = Some((k, g)),
                Some((Over::Row(x), _)) => self.dropped = Some((k, Some(x))),
                None => self.dropped = Some((k, None)),
            }
            return;
        }
        ui.ctx().set_cursor_icon(if ok { egui::CursorIcon::Grabbing } else { egui::CursorIcon::NoDrop });
        if ok {
            let ring = over.map_or(area, |(_, r)| r.intersect(area)).shrink(line::FOCUS_RING_PX);
            ui.painter().rect_stroke(
                ring,
                crate::style::corner(crate::tokens::radius::FIELD),
                Stroke::new(line::FOCUS_RING_PX, color(s.accent_text)),
                egui::StrokeKind::Inside,
            );
        }
        drop_words(ui, self.id, p, &words, ok);
    }
}

/// What letting go of a dragged row does, beside the pointer at `at`; when it does nothing (`ok` false), why. No words, nothing
/// is shown. `list`: the list's id.
pub fn drop_words(ui: &Ui, list: Id, at: egui::Pos2, words: &str, ok: bool) {
    if words.is_empty() {
        return;
    }
    let s = crate::SHELL;
    let ink = color(if ok { s.text } else { s.warning });
    egui::Area::new(list.with("drop")).order(egui::Order::Tooltip).interactable(false).fixed_pos(at + vec2(space::L, space::L)).show(
        ui.ctx(),
        |ui| {
            let edge = Stroke::new(line::HAIRLINE_PX, color(s.line_strong));
            egui::Frame::NONE.fill(color(s.raised)).stroke(edge).inner_margin(space::S).show(ui, |ui| {
                let g = cells::fitted(ui, words, ui_type::SMALL, ink, 420.0);
                let (r, _) = ui.allocate_exact_size(g.size(), Sense::hover());
                ui.painter().galley(r.min, g, ink);
            });
        },
    );
}

/// The items of a menu, each a button with its key beside it: the ids of those that can be picked, and the one picked.
fn menu_items(ui: &mut Ui, items: &[MenuItem]) -> (Vec<Id>, Option<usize>) {
    let (mut enabled, mut picked) = (Vec::new(), None);
    // The keys stand in one column after the longest words.
    let keys_at = ui.min_rect().left() + items.iter().filter(|i| i.key.is_some()).map(|i| label_width(ui, &i.label)).fold(0.0, f32::max);
    for (i, item) in items.iter().enumerate() {
        let b = ui
            .horizontal(|ui| {
                let b = ui.add_enabled(item.greyed.is_none(), prim::Button::new(&item.label).kind(Kind::Quiet).small());
                if let Some(key) = &item.key {
                    ui.add_space((keys_at - ui.cursor().left()).max(0.0));
                    prim::keycap(ui, key);
                }
                b
            })
            .inner;
        let b = match &item.greyed {
            Some(why) => b.on_disabled_hover_text(why),
            None => {
                enabled.push(b.id);
                b
            }
        };
        if b.clicked() {
            picked = Some(i);
        }
    }
    (enabled, picked)
}

/// The menu of group `label`'s heading, while a right-click has it open: the item picked.
fn group_menu<S: TableSource>(resp: &Response, src: &S, label: &str) -> Option<usize> {
    title_menu(resp, &src.heading_menu(label))
}

/// The menu `items` of a heading, while a right-click has it open: the item picked. With none it does not open.
fn title_menu(resp: &Response, items: &[MenuItem]) -> Option<usize> {
    if items.is_empty() {
        return None;
    }
    let shown = egui::Popup::context_menu(resp).show(|ui| {
        let (_, picked) = menu_items(ui, items);
        if picked.is_some() {
            ui.close();
        }
        picked
    });
    shown.and_then(|r| r.inner)
}

/// What a dragged row is over.
enum Over<K> {
    Row(K),
    /// The heading of a group.
    Heading(String),
}

/// How wide a menu item saying `label` is, with room after it.
fn label_width(ui: &Ui, label: &str) -> f32 {
    let g = ui.painter().layout_no_wrap(label.to_string(), crate::fonts::font(ui.ctx(), ui_type::BODY), color(crate::SHELL.text));
    g.size().x + 4.0 * space::L
}

/// Up and Down move along the enabled items of a menu the keyboard opened, round from the last to the first; `opening`: the
/// first takes the keyboard.
fn walk_menu(ui: &Ui, items: &[Id], opening: bool) {
    let Some(first) = items.first().copied() else { return };
    if opening {
        ui.memory_mut(|m| m.request_focus(first));
        return;
    }
    let Some(at) = items.iter().position(|id| ui.memory(|m| m.has_focus(*id))) else { return };
    let filter = egui::EventFilter { vertical_arrows: true, ..Default::default() };
    ui.memory_mut(|m| items.iter().for_each(|id| m.set_focus_lock_filter(*id, filter)));
    let (up, down) = ui.input_mut(|i| (i.consume_key(Modifiers::NONE, Key::ArrowUp), i.consume_key(Modifiers::NONE, Key::ArrowDown)));
    if up || down {
        let n = items.len();
        let to = if down { (at + 1) % n } else { (at + n - 1) % n };
        ui.memory_mut(|m| m.request_focus(items.get(to).copied().unwrap_or(first)));
    }
}

fn lock_id() -> Id {
    Id::unique("ecad_widgets::table::locked")
}

/// Lock every table drawn in `ctx` from this frame on (`Some(why)`: an edit is refused with `why`, under its cell and
/// announced), or unlock them (`None`). The app sets it each frame, for example while a past revision is open
/// read-only.
pub fn lock_all(ctx: &egui::Context, why: Option<&str>) {
    ctx.data_mut(|d| {
        if let Some(w) = why {
            d.insert_temp(lock_id(), w.to_string());
        } else {
            d.remove::<String>(lock_id());
        }
    });
}

fn editing_id() -> Id {
    Id::unique("ecad_widgets::table::editing")
}

/// Whether a cell of any table drawn in `ctx` is being edited, in this frame or the last.
pub fn cell_being_edited(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<u64>(editing_id())).is_some_and(|at| at.saturating_add(1) >= ctx.cumulative_pass_nr())
}

/// Why every table is locked, if it is ([`lock_all`]).
pub fn locked(ctx: &egui::Context) -> Option<String> {
    ctx.data(|d| d.get_temp::<String>(lock_id()))
}

/// A refusal under its cell (where the attempt was made), in the error colour, whole: wrapped, never cut off.
fn refusal_note(ui: &Ui, rect: Rect, message: &str, id: Id) {
    let s = crate::SHELL;
    egui::Area::new(id.with("refusal")).order(egui::Order::Foreground).fade_in(false).fixed_pos(rect.left_bottom()).interactable(false).show(
        ui.ctx(),
        |ui| {
            egui::Frame::NONE.fill(color(s.raised)).stroke(Stroke::new(line::HAIRLINE_PX, color(s.error))).inner_margin(space::S).show(ui, |ui| {
                // Whole, wrapped at the note's width: a reason is never cut off.
                let font = crate::fonts::font(ui.ctx(), ui_type::SMALL);
                let g = ui.fonts_mut(|f| f.layout(message.to_string(), font, color(s.error), 420.0));
                let (r, resp) = ui.allocate_exact_size(g.size(), Sense::hover());
                resp.widget_info(|| WidgetInfo::labeled(Role::Label, true, message));
                ui.painter().galley(r.min, g, color(s.error));
            });
        },
    );
}
