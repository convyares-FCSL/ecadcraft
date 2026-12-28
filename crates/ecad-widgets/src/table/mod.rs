//! The one table: every manager is a column set and a
//! data source on this table, never a panel of its own.
//!
//! - [`source`]: [`TableSource`], [`Column`], [`Cell`], [`Changed`].
//! - [`view_model`]: the visible order (filter → group → sort), patched in place.
//! - [`selection`], [`tint`], [`edit`]: multi-select, the change tint, inline edit.
//! - [`cells`]: drawing a cell; [`export`]: CSV.
//!
//! The table draws and reports [`TableEvent`]s; it never runs a command. Its owner turns a commit
//! into the same command the page runs (`ecad-app`'s `lists`), and reports changes back through
//! [`Table::update`] with the keys its update map names. A source may give rows a right-click menu
//! ([`TableSource::row_menu`]; the Menu key or Shift+F10 opens it on the cursor's row); the item picked is read with
//! [`Table::take_menu`]. Rows can be dropped on each other ([`Table::row_drop`], [`TableSource::drop_onto`]). Rows are virtualised
//! (`egui_extras::TableBuilder`, heterogeneous rows): a frame lays out only the visible ones.
//!
//! Excluded: anything about projects or commands; the proposal row state; how a workbook is written.

pub mod cells;
pub(crate) mod edit;
pub mod export;
pub(crate) mod selection;
pub(crate) mod source;
pub mod strip;
pub(crate) mod tint;
pub(crate) mod view_model;

pub use cells::paint_picture;
pub use edit::{CellEdit, Refusal};
pub use selection::Selection;
pub use source::{
    Align, Cell, Changed, Column, ColumnId, ColumnKind, Editor, GroupHead, Landing, Lane, LaneCell, MenuItem, Picture, TableSource, TerminalCell,
    Width, Words,
};
pub use tint::{TINT_SECONDS, TintMap};
pub use view_model::{Dir, Row, ViewModel, natural_cmp};

use egui::{Id, Key, Modifiers, Rect, Response, Role, Sense, Stroke, Ui, WidgetInfo, pos2, vec2};
use {crate::tokens::Icon, crate::tokens::line, crate::tokens::size, crate::tokens::space, crate::tokens::ui_type};

use crate::prim::{self, Chip, Field, FieldKind, Kind};
use {crate::color, crate::icons};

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
/// What a table says when it has rows and the filter hides them all.
pub const NO_MATCH: &str = "Nothing matches the filter.";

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
    /// Its accessible name ("Devices"): the search field is "Filter Devices".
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
    /// What an empty table says.
    pub empty: &'static str,
    scroll_to: Option<K>,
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
    /// The columns ticked on among those hidden until then ([`Column::off`]), read as each frame starts.
    ticked: Vec<u16>,
    /// The columns the person hid, read as each frame starts.
    unticked: Vec<u16>,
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

impl<K: Copy + Ord + std::hash::Hash + std::fmt::Debug> Table<K> {
    /// The columns of `cols` not shown: those the person hid, and those off until ticked that are not ticked. Both
    /// choices are kept per table across sessions.
    fn hidden(&mut self, ctx: &egui::Context, cols: &[Column]) -> Vec<u16> {
        let kept = |key: &str| ctx.data_mut(|d| d.get_persisted::<Vec<u16>>(self.id.with(key))).unwrap_or_default();
        (self.unticked, self.ticked) = (kept("hidden"), kept("ticked"));
        cols.iter().filter(|c| !self.shows(c)).map(|c| c.id.0).collect()
    }

    /// Whether the table shows column `c`, as last drawn.
    fn shows(&self, c: &Column) -> bool {
        if c.off { self.ticked.contains(&c.id.0) } else { !self.unticked.contains(&c.id.0) }
    }

    /// Show or hide column `c`, for this person.
    fn show_column(&self, ctx: &egui::Context, c: &Column, on: bool) {
        let key = self.id.with(if c.off { "ticked" } else { "hidden" });
        ctx.data_mut(|d| {
            let mut kept = d.get_persisted::<Vec<u16>>(key).unwrap_or_default();
            kept.retain(|x| *x != c.id.0);
            if on == c.off {
                kept.push(c.id.0);
            }
            d.insert_persisted(key, kept);
        });
    }

    /// The column chooser, dropping from the Columns button at the header row's right end: a tick
    /// per titled column; at least one stays shown. Closes with Esc, a click outside, Done or the
    /// button again.
    fn chooser<S: TableSource<Key = K>>(&mut self, ui: &mut Ui, src: &S, area: Rect) {
        let s = crate::SHELL;
        let hidden = self.hidden(ui.ctx(), src.columns());
        let titled: Vec<&Column> = src.columns().iter().filter(|c| !c.title.is_empty()).collect();
        let shown = titled.iter().filter(|c| !hidden.contains(&c.id.0)).count();
        let name = crate::i18n::t(ui.ctx(), "Columns");
        let resp = egui::Area::new(self.id.with("chooser"))
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::RIGHT_TOP)
            .fixed_pos(self.chooser_button.map_or(pos2(area.right() - space::S, area.top() + space::S), |b| pos2(b.right(), b.bottom() + space::XS)))
            .show(ui.ctx(), |ui| {
                egui::Frame::NONE
                    .fill(color(s.panel))
                    .stroke(Stroke::new(line::HAIRLINE_PX, color(s.line_strong)))
                    .corner_radius(crate::style::corner(crate::tokens::radius::TILE))
                    .inner_margin(space::M)
                    .show(ui, |ui| {
                        ui.set_min_width(space::XXL * 5.0);
                        ui.label(egui::RichText::new(name).strong().color(color(s.text)));
                        ui.add_space(space::XS);
                        for c in &titled {
                            let mut on = !hidden.contains(&c.id.0);
                            let last = on && shown <= 1;
                            let title = crate::i18n::t(ui.ctx(), if c.long.is_empty() { &c.title } else { c.long });
                            if ui.add_enabled_ui(!last, |ui| prim::Checkbox::new(&mut on, title).show(ui)).inner.changed() {
                                self.show_column(ui.ctx(), c, on);
                            }
                        }
                        ui.add_space(space::XS);
                        if ui.add(prim::Button::new(crate::i18n::t(ui.ctx(), "Done")).small()).clicked() {
                            self.columns_open = false;
                        }
                    });
            })
            .response;
        resp.widget_info(|| WidgetInfo::labeled(Role::Dialog, true, name));
        // A press outside it closes it (not one on its own Columns button, which toggles it).
        let on_button = |p: egui::Pos2| self.chooser_button.is_some_and(|b| b.contains(p));
        let clicked_out =
            ui.input(|i| i.pointer.any_pressed()) && ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| !resp.rect.contains(p) && !on_button(p));
        if clicked_out || ui.input(|i| i.key_pressed(Key::Escape)) {
            self.columns_open = false;
        }
    }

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
            empty: NOTHING,
            scroll_to: None,
            built: false,
            now: 0.0,
            rows_drawn: 0,
            bands: Vec::new(),
            columns_open: false,
            ticked: Vec::new(),
            unticked: Vec::new(),
            chooser_button: None,
            menu: None,
            row_drag: false,
            dragged: None,
            row_drop: false,
            dropping: None,
            dropped: None,
            key_menu: None,
            copying: false,
        }
    }

    /// The row menu item picked since the last call: the row and the index in [`TableSource::row_menu`].
    pub fn take_menu(&mut self) -> Option<(K, usize)> {
        self.menu.take()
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
        let picks = src.columns().iter().any(|c| c.id == col && c.kind == ColumnKind::Set(Editor::Pick));
        match src.cell(key, col) {
            Cell::Colour(_, v) if picks => {
                self.edit = Some(CellEdit::new(key, col, v));
                self.refusal = None;
                self.cursor_col = Some(col);
                true
            }
            Cell::Terminal(t) if set && t.editable => {
                self.edit = Some(CellEdit::new(key, col, t.label));
                self.refusal = None;
                self.cursor_col = Some(col);
                true
            }
            Cell::Input(v) | Cell::Tree { text: v, set: true, .. } if set => {
                self.edit = Some(CellEdit::new(key, col, v));
                self.refusal = None;
                self.cursor_col = Some(col);
                true
            }
            _ => false,
        }
    }

    /// The next set cell after (`key`, `col`) in the shown order: later in the row, then the
    /// following rows.
    pub fn next_set_cell<S: TableSource<Key = K>>(&self, src: &S, key: K, col: ColumnId) -> Option<(K, ColumnId)> {
        let shown = self.view.visible_keys();
        let set: Vec<ColumnId> = src.columns().iter().filter(|c| c.is_set()).map(|c| c.id).collect();
        let start = shown.iter().position(|k| *k == key)?;
        let cols = src.columns();
        let after = cols.iter().position(|c| c.id == col).unwrap_or(0);
        for (n, k) in shown.iter().enumerate().skip(start) {
            for c in cols.iter().filter(|c| set.contains(&c.id)) {
                let pos = cols.iter().position(|x| x.id == c.id).unwrap_or(0);
                if n == start && pos <= after {
                    continue;
                }
                let picks = c.kind == ColumnKind::Set(Editor::Pick);
                if matches!(src.cell(*k, c.id), Cell::Colour(..) if picks)
                    || matches!(src.cell(*k, c.id), Cell::Input(_) | Cell::Tree { set: true, .. })
                    || matches!(src.cell(*k, c.id), Cell::Terminal(t) if t.editable)
                {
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
            }
        }
        let col = self.cursor_col.or_else(|| src.columns().first().map(|c| c.id));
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
                self.cursor_col = Some(nc);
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
                Cell::Read { go: true, .. } => out.push(TableEvent::GoTo { key: k, col }),
                _ => out.push(TableEvent::Open(k)),
            }
        }
    }

    /// The search field (`width` px), as the toolbar draws it. The Project workspace puts
    /// it in the workspace's head instead.
    pub fn filter_field(&mut self, ui: &mut Ui, placeholder: &str, width: f32) -> Response {
        let label = crate::i18n::format(ui.ctx(), "Filter {table}", &[("table", self.name.to_string())]);
        Field::new(&mut self.query, FieldKind::Search, &label).placeholder(placeholder).width(width).show(ui)
    }

    /// The source's filter chips, as the toolbar draws them.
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

    /// The rows shown, as CSV (the toolbar's Copy as CSV).
    pub fn csv<S: TableSource<Key = K>>(&self, src: &S) -> String {
        export::csv(src, &self.exported(src), &self.view.visible_keys(), self.view.words())
    }

    /// The rows shown, for a workbook (the toolbar's Save as Excel).
    pub fn grid<S: TableSource<Key = K>>(&self, src: &S) -> export::Grid {
        export::grid(self.name, src, &self.exported(src), &self.view.visible_keys(), self.view.words())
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

    /// The ids of the columns the table shows, as last drawn, in order.
    pub fn columns_shown<S: TableSource<Key = K>>(&self, src: &S) -> Vec<ColumnId> {
        src.columns().iter().filter(|c| self.shows(c)).map(|c| c.id).collect()
    }

    /// The columns an export has: those the table shows.
    fn exported<S: TableSource<Key = K>>(&self, src: &S) -> Vec<Column> {
        src.columns().iter().filter(|c| self.shows(c)).cloned().collect()
    }

    /// The toolbar: search, chips, group, export, the row count. The row count and the export buttons keep the right end of the
    /// first line; the filter, chips and group take the room left of them and wrap onto more lines when it is short, so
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
        let words = width_of(ui, &count, ui_type::SMALL).min(200.0) + width_of(ui, copy, ui_type::SMALL) + width_of(ui, excel, ui_type::SMALL);
        let right_w = words + 6.0 * space::M + 3.0 * ui.spacing().item_spacing.x;
        let full = ui.available_width();
        let left_w = (full - right_w).max(120.0);
        let top = ui.cursor().min;
        // The right end first: the left part, which may be taller, then sets where the table starts.
        let first = Rect::from_min_max(pos2(top.x + full - right_w, top.y), pos2(top.x + full, top.y + size::CONTROL));
        ui.scope_builder(egui::UiBuilder::new().max_rect(first).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
            if ui.add(prim::Button::new(copy).kind(Kind::Quiet).small()).clicked() {
                out.push(TableEvent::Export(export::Export::Copy(self.csv(src))));
            }
            if ui.add(prim::Button::new(excel).kind(Kind::Quiet).small()).clicked() {
                out.push(TableEvent::Export(export::Export::Excel(self.grid(src))));
            }
            let g = cells::fitted(ui, &count, ui_type::SMALL, color(crate::SHELL.text_3), 200.0);
            let (r, _) = ui.allocate_exact_size(g.size(), Sense::hover());
            ui.painter().galley(r.min, g, color(crate::SHELL.text_3));
        });
        ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(top, vec2(left_w, 4000.0))), |ui| {
            ui.horizontal_wrapped(|ui| {
                let filter = crate::i18n::t(ui.ctx(), "Filter");
                self.filter_field(ui, filter, 220.0f32.min(left_w));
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
        // A window's first sizing pass has no real width yet: egui_extras would keep the column
        // widths it squeezes into it. Lay out nothing then; the next pass draws.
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

    /// Row `k`'s menu while it is open: by a right-click at the pointer, by the keyboard under the row. The item picked.
    /// `key_menu`: [`Table::key_menu`]; `table`: the table's id, which has the keyboard again after it.
    fn row_menu<S: TableSource<Key = K>>(key_menu: &mut Option<(K, bool)>, table: Id, resp: &Response, src: &S, k: K) -> Option<usize> {
        let ctx = &resp.ctx;
        if resp.secondary_clicked() {
            *key_menu = None;
        }
        let by_key = key_menu.filter(|(x, _)| *x == k).map(|(_, opening)| opening);
        // A row that offers nothing opens nothing.
        if (resp.secondary_clicked() || by_key == Some(true)) && src.row_menu(k).is_empty() {
            *key_menu = None;
            return None;
        }
        let mut popup = egui::Popup::context_menu(resp);
        if let Some(opening) = by_key {
            if opening {
                egui::Popup::open_id(ctx, egui::Popup::default_response_id(resp));
            }
            popup = popup.at_position(resp.rect.left_bottom() + vec2(space::XL, 0.0));
        }
        let mut picked = None;
        let shown = popup.show(|ui| {
            let mut enabled = Vec::new();
            let items = src.row_menu(k);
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
                    ui.close();
                }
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

    /// While row `k` is dragged: the row it would land on is ringed (`over`; anywhere else in `area`, the whole table) and the
    /// pointer says what letting go does, or why it does nothing. Esc drops it nowhere.
    fn drag_over<S: TableSource<Key = K>>(&mut self, ui: &Ui, src: &S, k: K, over: Option<(K, Rect)>, area: Rect) {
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
        let onto = over.map(|(x, _)| x);
        let (words, ok) = match src.drop_onto(k, onto) {
            Landing::There(w) => (w, true),
            Landing::Nowhere(w) => (w, false),
        };
        if released {
            if ok {
                self.dropped = Some((k, onto));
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
        if words.is_empty() {
            return;
        }
        let ink = color(if ok { s.text } else { s.warning });
        egui::Area::new(self.id.with("drop")).order(egui::Order::Tooltip).interactable(false).fixed_pos(p + vec2(space::L, space::L)).show(
            ui.ctx(),
            |ui| {
                let edge = Stroke::new(line::HAIRLINE_PX, color(s.line_strong));
                egui::Frame::NONE.fill(color(s.raised)).stroke(edge).inner_margin(space::S).show(ui, |ui| {
                    let g = cells::fitted(ui, &words, ui_type::SMALL, ink, 420.0);
                    let (r, _) = ui.allocate_exact_size(g.size(), Sense::hover());
                    ui.painter().galley(r.min, g, ink);
                });
            },
        );
    }

    fn body<S: TableSource<Key = K>>(&mut self, ui: &mut Ui, src: &S, focused: bool, now: f64, out: &mut Vec<TableEvent<K>>) {
        let s = crate::SHELL;
        let area = ui.available_rect_before_wrap();
        let pointer = ui.input(|i| i.pointer.interact_pos()).filter(|_| self.dropping.is_some());
        let mut over: Option<(K, Rect)> = None;
        // The columns the person shows (the chooser hides the others); widths are kept per set shown.
        let hidden = self.hidden(ui.ctx(), src.columns());
        let cols: Vec<Column> = src.columns().iter().filter(|c| !hidden.contains(&c.id.0)).cloned().collect();
        // A column starts at least as wide as its heading (with its padding and the sort arrow's room),
        // so a longer heading in another language is not cut off.
        let heading = |c: &Column| {
            let title = crate::i18n::t(ui.ctx(), &c.title);
            let g = ui.painter().layout_no_wrap(title.to_string(), crate::fonts::font(ui.ctx(), ui_type::CAPTION), color(s.text_2));
            (g.size().x + 2.0 * space::M + size::ICON).ceil()
        };
        let starts: Vec<f32> = cols.iter().map(|c| if let Width::Initial(w) = c.width { w.max(heading(c)) } else { 0.0 }).collect();
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        // Long lists: Pages shows the rows that fit and a page bar under them; Scroll one scrolling column.
        let paging = crate::paging::LongLists::shown(ui.ctx()) == crate::paging::LongLists::Pages;
        let all_rows = self.view.rows().len();
        // A page is the rows that fit whichever they are: a group's line is the taller.
        let row_h = if self.view.group_by().is_some() { size::ROW_GROUP.max(size::ROW_TABLE) } else { size::ROW_TABLE };
        let head_guess = if self.bands.is_empty() { size::ROW_TABLE } else { 2.0 * size::ROW_TABLE - space::M };
        let jump = self.scroll_to.take().and_then(|k| self.view.row_of(k));
        let mut pager = crate::paging::Pager::new(
            all_rows,
            crate::paging::rows_that_fit(ui.available_height() - head_guess, row_h),
            crate::paging::page(ui.ctx(), self.id),
        );
        if paging {
            if let Some(i) = jump {
                pager.page = pager.page_of(i);
            }
            match crate::paging::page_keys(ui, ui.available_rect_before_wrap(), focused) {
                1 => pager.page = (pager.page + 1).min(pager.pages - 1),
                -1 => pager.page = pager.page.saturating_sub(1),
                _ => {}
            }
            crate::paging::set_page(ui.ctx(), self.id, pager.page);
        }
        // Pages: the table has the room of its rows and the page bar keeps its place under it, whatever the last page holds.
        let room = paging.then(|| Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), head_guess + pager.per as f32 * row_h)));
        let mut child = room.map(|r| {
            let mut c = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::top_down(egui::Align::Min)));
            c.set_clip_rect(r.intersect(ui.clip_rect()));
            c.spacing_mut().item_spacing = vec2(0.0, 0.0);
            c
        });
        let table_ui: &mut Ui = match child.as_mut() {
            Some(c) => c,
            None => &mut *ui,
        };
        let mut builder = egui_extras::TableBuilder::new(table_ui)
            .id_salt((self.id, &hidden))
            .striped(false)
            .resizable(true)
            .auto_shrink([false, !paging])
            .vscroll(!paging)
            .min_scrolled_height(0.0)
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center));
        for (c, start) in cols.iter().zip(&starts) {
            builder = builder.column(match c.width {
                Width::Fixed(w) => egui_extras::Column::exact(w),
                Width::Initial(_) => egui_extras::Column::initial(*start).at_least(space::XXL).resizable(true).clip(true),
                // The room left, whatever it is now: a width kept from a wider window would run it past the table.
                Width::Remainder => egui_extras::Column::remainder().at_least(space::XXL).resizable(false).clip(true),
            });
        }
        if !paging && let Some(i) = jump {
            builder = builder.scroll_to_row(i, Some(egui::Align::Center));
        }
        let sort = self.view.sort();
        let mut sort_click = None;
        let mut open_chooser = false;
        let mut close_chooser = false;
        let mut button_at: Option<Rect> = None;
        let open_now = self.columns_open;
        let last_col = cols.len().saturating_sub(1);
        // Band captions over runs of columns, in a row above the titles.
        let pos = |id: ColumnId| cols.iter().position(|c| c.id == id);
        let bands: Vec<(&'static str, usize, usize)> =
            self.bands.iter().filter_map(|b| Some((b.caption, pos(b.first)?, pos(b.last)?))).filter(|(_, a, b)| a <= b).collect();
        let mut band_rects: Vec<Option<Rect>> = vec![None; bands.len()];
        let head_h = if bands.is_empty() { size::ROW_TABLE } else { 2.0 * size::ROW_TABLE - space::M };
        let table = builder.header(head_h, |mut header| {
            for (ci, c) in cols.iter().enumerate() {
                header.col(|ui| {
                    let full = ui.max_rect();
                    let band_h = full.height() - size::ROW_TABLE;
                    for (bi, (caption, a, b)) in bands.iter().enumerate() {
                        if ci < *a || ci > *b {
                            continue;
                        }
                        let top = Rect::from_min_size(full.min, vec2(full.width(), band_h));
                        let u = band_rects.get(bi).copied().flatten().map_or(top, |r| r.union(top));
                        if let Some(slot) = band_rects.get_mut(bi) {
                            *slot = Some(u);
                        }
                        if ci == *b {
                            let g = cells::fitted(ui, crate::i18n::t(ui.ctx(), caption), ui_type::SMALL, color(s.text_3), u.width() - space::M);
                            let p = ui.ctx().layer_painter(ui.layer_id()).with_clip_rect(u);
                            let x = u.left() + space::M;
                            p.galley(pos2(x, u.bottom() - g.size().y), g, color(s.text_3));
                        }
                    }
                    let rect = Rect::from_min_max(pos2(full.left(), full.bottom() - size::ROW_TABLE), full.max);
                    let title = crate::i18n::t(ui.ctx(), &c.title);
                    let r = ui.interact(rect, self.id.with(("head", c.id)), Sense::click());
                    if r.secondary_clicked() {
                        open_chooser = true;
                    }
                    r.widget_info(|| WidgetInfo::labeled(Role::ColumnHeader, true, title));
                    let ink = if r.hovered() && c.sortable { s.text } else { s.text_2 };
                    let arrow = sort.filter(|(id, _)| *id == c.id).map(|(_, d)| d);
                    let room = rect.width() - 2.0 * space::M - if arrow.is_some() { size::ICON } else { 0.0 };
                    let g = cells::fitted(ui, title, ui_type::CAPTION, color(ink), room);
                    let x = match c.align {
                        Align::Right => rect.right() - space::M - g.size().x - if arrow.is_some() { size::ICON } else { 0.0 },
                        _ => rect.left() + space::M,
                    };
                    let gx = g.size();
                    ui.painter().galley(pos2(x, rect.center().y - gx.y / 2.0), g, color(ink));
                    if let Some(d) = arrow {
                        let icon = if d == Dir::Asc { Icon::ChevronUp } else { Icon::ChevronDown };
                        let at =
                            Rect::from_center_size(pos2(x + gx.x + size::ICON / 2.0 + space::XXS, rect.center().y), vec2(size::ICON, size::ICON));
                        icons::paint(ui.painter(), at, icon, color(s.text_2));
                    }
                    ui.painter().line_segment(
                        [pos2(rect.left(), rect.bottom() - 0.5), pos2(rect.right(), rect.bottom() - 0.5)],
                        Stroke::new(line::HAIRLINE_PX, color(s.line_strong)),
                    );
                    if r.clicked() {
                        sort_click = Some(c.id);
                    }
                    // The Columns button in the header row's free end (the last column's right).
                    if ci == last_col {
                        let b = Rect::from_center_size(
                            pos2(rect.right() - space::M - size::ICON / 2.0, rect.center().y),
                            vec2(size::ICON + space::S, size::ICON + space::S),
                        );
                        let name = crate::i18n::t(ui.ctx(), "Columns");
                        let br = ui.interact(b, self.id.with("columns.button"), Sense::click());
                        br.widget_info(|| WidgetInfo::selected(Role::Button, true, open_now, name));
                        if br.hovered() || open_now {
                            ui.painter().rect_filled(
                                b,
                                crate::style::corner(crate::tokens::radius::BUTTON),
                                color(if open_now { s.active } else { s.hover }),
                            );
                        }
                        icons::paint(ui.painter(), b.shrink(space::XS), Icon::Table, color(if br.hovered() || open_now { s.text } else { s.text_3 }));
                        let br = br.on_hover_text(name);
                        if br.clicked() {
                            open_chooser = !open_now;
                            if open_now {
                                close_chooser = true;
                            }
                        }
                        button_at = Some(b);
                    }
                });
            }
        });
        self.chooser_button = button_at;
        let shown = if paging { pager.rows(all_rows) } else { 0..all_rows };
        let rows = &self.view.rows()[shown];
        let grouped = self.view.group_by().is_some();
        let mut drawn = 0usize;
        let mut clicked: Option<(K, Option<ColumnId>, bool, Modifiers)> = None;
        let mut menu: Option<(K, usize)> = None;
        let mut toggle: Option<String> = None;
        let mut goto: Option<(K, ColumnId)> = None;
        let mut button: Option<(K, ColumnId, usize)> = None;
        let mut edit_end: Option<(bool, bool, bool)> = None; // (commit, tab, keep focus)
        table.body(|mut body| {
            let widths = body.widths().to_vec();
            // Row hit areas span every column: registered under the body's clip, not the cell's.
            let body_clip = body.ui_mut().clip_rect();
            let total: f32 = widths.iter().sum();
            let draw_row = |mut row: egui_extras::TableRow<'_, '_>| {
                drawn += 1;
                let Some(r) = rows.get(row.index()) else { return };
                match r {
                    Row::Group { label, count, open, depth } => {
                        let name = if label.is_empty() { "(none)" } else { label.as_str() };
                        // A source that says more about its group gives a title, words and a summary.
                        let head = src.group_head(label);
                        let text = match &head {
                            Some(h) => [h.title.as_str(), h.words.as_str(), h.right.as_str()]
                                .iter()
                                .filter(|t| !t.is_empty())
                                .copied()
                                .collect::<Vec<_>>()
                                .join(" \u{b7} "),
                            None => format!("{name} \u{b7} {count}"),
                        };
                        // Each column paints its own slice of the one header line (a column cannot paint
                        // past its own clip), so a long header runs across the row.
                        let mut start: Option<f32> = None;
                        for (i, _) in cols.iter().enumerate() {
                            row.col(|ui| {
                                let rect = ui.max_rect();
                                ui.painter().rect_filled(rect, 0.0, color(s.raised));
                                let x0 = *start.get_or_insert(rect.left());
                                // The line ends where the table does, though its columns may run past it.
                                let total = total.min((body_clip.right() - x0).max(0.0));
                                let full = Rect::from_min_size(pos2(x0, rect.top()), vec2(total, rect.height()));
                                let icon = Rect::from_center_size(
                                    pos2(full.left() + space::M + size::ICON / 2.0 + *depth as f32 * space::L, rect.center().y),
                                    vec2(size::ICON, size::ICON),
                                );
                                if i == 0 {
                                    let resp = interact_unclipped(ui, full, body_clip, self.id.with(("group", label.as_str())));
                                    let o = *open;
                                    resp.widget_info(|| WidgetInfo::selected(Role::Button, true, o, &text));
                                    icons::paint(ui.painter(), icon, if *open { Icon::ChevronDown } else { Icon::ChevronRight }, color(s.text_2));
                                    if resp.clicked() {
                                        toggle = Some(label.clone());
                                    }
                                }
                                let painter = ui.painter();
                                match &head {
                                    Some(h) => {
                                        // The title in bold, its words after it, the summary at the right.
                                        let mut x = icon.right() + space::S;
                                        for (t, style, ink) in [(&h.title, ui_type::BODY_EMPHASIS, s.text), (&h.words, ui_type::BODY, s.text_2)] {
                                            if t.is_empty() {
                                                continue;
                                            }
                                            let g = cells::fitted(ui, t, style, color(ink), (full.right() - x - space::M).max(0.0));
                                            let w = g.size().x;
                                            painter.galley(pos2(x, rect.center().y - g.size().y / 2.0), g, color(ink));
                                            x += w + space::L;
                                        }
                                        if !h.right.is_empty() {
                                            let g =
                                                cells::fitted(ui, &h.right, ui_type::SMALL, color(s.text_3), (full.right() - x - space::L).max(0.0));
                                            painter.galley(
                                                pos2(full.right() - space::L - g.size().x, rect.center().y - g.size().y / 2.0),
                                                g,
                                                color(s.text_3),
                                            );
                                        }
                                    }
                                    None => {
                                        let g = cells::fitted(ui, &text, ui_type::CAPTION, color(s.text_2), total - size::ICON - 3.0 * space::M);
                                        let gy = g.size().y;
                                        painter.galley(pos2(icon.right() + space::S, rect.center().y - gy / 2.0), g, color(s.text_2));
                                    }
                                }
                            });
                        }
                    }
                    Row::Item(k) => {
                        let k = *k;
                        let selected = self.selection.contains(k);
                        let mut row_resp: Option<Response> = None;
                        let mut col_rects: Vec<(ColumnId, Rect)> = Vec::with_capacity(cols.len());
                        for (i, c) in cols.iter().enumerate() {
                            row.col(|ui| {
                                let rect = ui.max_rect();
                                col_rects.push((c.id, rect));
                                if i == 0 {
                                    // Registered before the cells' own widgets, so they take their
                                    // own clicks; anywhere else selects the row.
                                    let full = Rect::from_min_size(rect.min, vec2(total, rect.height()));
                                    let resp = interact_unclipped(ui, full, body_clip, self.id.with(("row", k)));
                                    let resp = if self.row_drag || self.row_drop { resp.interact(Sense::drag()) } else { resp };
                                    if pointer.is_some_and(|p| full.intersect(body_clip).contains(p)) {
                                        over = Some((k, full));
                                    }
                                    // The label is made only when accessibility asks for it.
                                    resp.widget_info(|| WidgetInfo::selected(Role::Row, true, selected, src.row_label(k, self.view.words())));
                                    row_resp = Some(resp);
                                }
                                let hovered = row_resp.as_ref().is_some_and(Response::contains_pointer);
                                let p = ui.painter();
                                if selected {
                                    p.rect_filled(rect, 0.0, color(s.accent_soft));
                                    if i == 0 {
                                        prim::picked_bar(p, rect);
                                    }
                                } else if hovered {
                                    p.rect_filled(rect, 0.0, color(s.hover));
                                }
                                let tint = self.tint.level(k, c.id, now);
                                if tint > 0.0 {
                                    let a = (f32::from(s.accent_soft.a) * tint).round().clamp(0.0, 255.0) as u8;
                                    p.rect_filled(rect, 0.0, color(ecad_model::palette::Color { a, ..s.accent_soft }));
                                }
                                p.line_segment(
                                    [pos2(rect.left(), rect.bottom() - 0.5), pos2(rect.right(), rect.bottom() - 0.5)],
                                    Stroke::new(line::HAIRLINE_PX, color(s.line)),
                                );
                                let editing = self.edit.as_ref().is_some_and(|e| e.key == k && e.col == c.id);
                                if editing {
                                    let pass = ui.ctx().cumulative_pass_nr();
                                    ui.ctx().data_mut(|d| d.insert_temp(editing_id(), pass));
                                    let rect = match src.cell(k, c.id) {
                                        Cell::Tree { depth, .. } => cells::tree_field(rect, depth),
                                        _ => rect,
                                    };
                                    if let Some(e) = self.edit.as_mut() {
                                        let label = crate::i18n::format(
                                            ui.ctx(),
                                            "Edit {column}",
                                            &[("column", crate::i18n::t(ui.ctx(), &c.title).to_string())],
                                        );
                                        let mut child = ui.new_child(
                                            egui::UiBuilder::new()
                                                .max_rect(rect.shrink2(vec2(space::XXS, 0.0)))
                                                .layout(egui::Layout::left_to_right(egui::Align::Center)),
                                        );
                                        if let ColumnKind::Set(Editor::Choice(words)) = c.kind {
                                            edit_end = choice_editor(&mut child, e, words, &label, rect.width() - 2.0 * space::XXS, self.id);
                                        } else if let ColumnKind::Set(Editor::Pick) = c.kind {
                                            edit_end = pick_editor(&mut child, e, src, &label, rect.width() - 2.0 * space::XXS);
                                        } else {
                                            let resp = Field::new(&mut e.text, FieldKind::Text, &label)
                                                .width(rect.width() - 2.0 * space::XXS)
                                                .show(&mut child);
                                            e.typed |= resp.changed();
                                            if std::mem::take(&mut e.focus) {
                                                resp.request_focus();
                                            } else if resp.lost_focus() || !resp.has_focus() && !resp.gained_focus() {
                                                let (enter, esc, tab) =
                                                    ui.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Escape), i.key_pressed(Key::Tab)));
                                                ui.input_mut(|i| {
                                                    i.consume_key(Modifiers::NONE, Key::Enter);
                                                    i.consume_key(Modifiers::NONE, Key::Escape);
                                                    i.consume_key(Modifiers::NONE, Key::Tab);
                                                });
                                                edit_end = Some((!esc, tab, enter || esc || tab));
                                            }
                                        }
                                    }
                                } else {
                                    let mut cell = src.cell(k, c.id);
                                    // A choice's stored word is English; it is shown in the language shown.
                                    if let (ColumnKind::Set(Editor::Choice(_)), Cell::Input(t)) = (&c.kind, &mut cell) {
                                        *t = crate::i18n::t(ui.ctx(), t).to_string();
                                    }
                                    let at_cursor = focused && selected && self.selection.cursor() == Some(k) && self.cursor_col == Some(c.id);
                                    let id = self.id.with(("cell", k, c.id));
                                    if c.kind == ColumnKind::Set(Editor::Pick) && matches!(cell, Cell::Colour(..)) {
                                        cells::input_frame(ui, rect, at_cursor);
                                    }
                                    match cells::draw_with_id(ui, rect, &cell, c.align, at_cursor, id) {
                                        Some(cells::Hit::Go) => goto = Some((k, c.id)),
                                        Some(cells::Hit::Button(index)) => button = Some((k, c.id, index)),
                                        None => {}
                                    }
                                }
                                if let Some(f) = self.refusal.as_ref().filter(|f| f.key == k && f.col == c.id) {
                                    refusal_note(ui, rect, &f.message, self.id);
                                }
                            });
                        }
                        if let Some(resp) = row_resp {
                            let over = resp.hover_pos().and_then(|p| col_rects.iter().find(|(_, r)| r.x_range().contains(p.x)));
                            if let Some(tip) = over.and_then(|(c, _)| src.tip(k, *c)) {
                                resp.clone().on_hover_text_at_pointer(tip);
                            }
                            let col =
                                resp.interact_pointer_pos().and_then(|p| col_rects.iter().find(|(_, r)| r.x_range().contains(p.x)).map(|(c, _)| *c));
                            if resp.drag_started_by(egui::PointerButton::Primary) {
                                if self.row_drop {
                                    self.dropping = Some(k);
                                } else {
                                    self.dragged = Some(k);
                                }
                            }
                            if resp.double_clicked() {
                                clicked = Some((k, col, true, Modifiers::NONE));
                            } else if resp.clicked() {
                                clicked = Some((k, col, false, resp.ctx.input(|i| i.modifiers)));
                            } else if resp.secondary_clicked() && !selected {
                                clicked = Some((k, col, false, Modifiers::NONE));
                            }
                            // A right-click opens the row's menu, when the source gives rows one.
                            if src.has_row_menu()
                                && let Some(i) = Self::row_menu(&mut self.key_menu, self.id, &resp, src, k)
                            {
                                menu = Some((k, i));
                            }
                        }
                    }
                }
            };
            // Without groups every row is 30 px: egui_extras then visits only the visible rows.
            // With groups the heights differ, and it sums one height per row (no cell is read).
            if grouped {
                let heights = rows.iter().map(|r| match r {
                    Row::Group { .. } => size::ROW_GROUP,
                    Row::Item(_) => size::ROW_TABLE,
                });
                body.heterogeneous_rows(heights, draw_row);
            } else {
                body.rows(size::ROW_TABLE, rows.len(), draw_row);
            }
        });
        self.rows_drawn = drawn;
        if let Some(r) = room {
            ui.advance_cursor_after_rect(r);
        }
        if paging && pager.pages > 1 {
            crate::paging::bar(ui, self.id, pager);
        }
        if menu.is_some() {
            self.menu = menu;
        }
        if let Some(k) = self.dropping {
            self.drag_over(ui, src, k, over, area);
        }

        if open_chooser {
            self.columns_open = true;
        }
        if close_chooser {
            self.columns_open = false;
        }
        if let Some(c) = sort_click {
            let next = match sort {
                Some((id, Dir::Asc)) if id == c => Some((c, Dir::Desc)),
                Some((id, Dir::Desc)) if id == c => None,
                _ => Some((c, Dir::Asc)),
            };
            self.view.set_sort(src, next);
        }
        if let Some(g) = toggle {
            self.view.toggle_group(src, &g);
        }
        if let Some((commit, tab, keep)) = edit_end
            && let Some(e) = self.edit.take()
        {
            let retyped = || e.typed && src.columns().iter().any(|c| c.id == e.col && c.retyped);
            if commit && (e.changed() || retyped()) {
                out.push(TableEvent::Commit { key: e.key, col: e.col, value: e.text.trim().to_string() });
            }
            if tab && let Some((nk, nc)) = self.next_set_cell(src, e.key, e.col) {
                self.selection.click(nk);
                self.scroll_to = Some(nk);
                self.start_edit(src, nk, nc);
            } else if keep {
                ui.memory_mut(|m| m.request_focus(self.id));
            }
        }
        if let Some((key, col, index)) = button {
            out.push(TableEvent::Button { key, col, index });
        } else if let Some((k, col)) = goto {
            self.selection.click(k);
            self.cursor_col = Some(col);
            out.push(TableEvent::Selected(vec![k]));
            out.push(TableEvent::GoTo { key: k, col });
        } else if let Some((k, col, double, m)) = clicked {
            self.refusal = None;
            ui.memory_mut(|mem| mem.request_focus(self.id));
            if double {
                let started = col.is_some_and(|c| self.start_edit(src, k, c));
                if !started {
                    out.push(TableEvent::Open(k));
                }
            } else {
                let shown = self.view.visible_keys();
                // A list opened on one of several rows picked is for all of them: they stay picked.
                let picks = |c: ColumnId| src.columns().iter().any(|x| x.id == c && x.kind == ColumnKind::Set(Editor::Pick));
                let several = self.selection.contains(k) && self.selection.in_order(&shown).len() > 1;
                if several
                    && !m.shift
                    && !m.command
                    && let Some(c) = col.filter(|c| picks(*c))
                {
                    self.start_edit(src, k, c);
                } else if m.shift {
                    self.selection.extend_to(k, &shown);
                } else if m.command {
                    self.selection.toggle(k);
                } else {
                    self.selection.click(k);
                }
                self.cursor_col = col.or(self.cursor_col);
                out.push(TableEvent::Selected(self.selection.in_order(&shown)));
            }
        }
    }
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

/// A click area over `rect` hit-tested within `clip` rather than the cell's own clip (a row's
/// area spans every column but is registered in the first cell).
fn interact_unclipped(ui: &mut Ui, rect: Rect, clip: Rect, id: Id) -> Response {
    let saved = ui.clip_rect();
    ui.set_clip_rect(rect.intersect(clip));
    let r = ui.interact(rect, id, Sense::click());
    ui.set_clip_rect(saved);
    r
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
