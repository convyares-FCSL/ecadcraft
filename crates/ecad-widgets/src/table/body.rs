//! Drawing the table: its header row, the rows and columns in view, and what is dragged across them.
//!
//! The rows scroll up and down and the columns sideways; the first columns stay at the left edge ([`Layout`]). A frame reads
//! and draws only the cells that can be seen.

use egui::{Id, Key, Modifiers, Rect, Response, Role, Sense, Stroke, Ui, WidgetInfo, pos2, vec2};

use crate::paging::SIDE_BAR;
use crate::prim::{self, Field, FieldKind};
use crate::table::columns::Standing;
use crate::table::layout::{InView, Layout, Placed};
use crate::table::source::{Align, Cell, Column, ColumnId, ColumnKind, Editor, GroupHead, TableSource, Width};
use crate::table::{Dir, Over, Row, Table, TableEvent, cells, choice_editor, drop_words, editing_id, pick_editor, refusal_note};
use crate::tokens::{Icon, line, radius, size, space, ui_type};
use crate::{color, icons};

/// The Columns button's side.
const COLUMNS_BUTTON: f32 = size::ICON + space::S;
/// What the Columns button takes of the last column's heading.
const BUTTON_ROOM: f32 = space::M + (size::ICON + COLUMNS_BUTTON) / 2.0;
/// The least width of a titled column that takes the room left.
const REST_LEAST: f32 = 120.0;
/// A column dragged this near the edge of the columns that scroll moves them along, by [`NUDGE`] a frame.
const NEAR_EDGE: f32 = 24.0;
const NUDGE: f32 = 12.0;

/// What one frame draws in.
struct Frame<'a> {
    cols: &'a [&'a Column],
    /// The columns in view.
    seen: &'a [Placed],
    /// The view's left edge, and how far across it the columns reach.
    left: f32,
    across: f32,
    /// The rows in view: nothing is drawn or clicked past it.
    clip: Rect,
    now: f64,
    focused: bool,
    /// Where the pointer is while a row is dragged onto another.
    pointer: Option<egui::Pos2>,
}

impl Frame<'_> {
    /// Where the part of column `p` that can be seen is, `rows` down.
    fn seen(&self, p: &Placed, rows: egui::Rangef) -> Rect {
        Rect::from_x_y_ranges(self.left + p.seen.0..=self.left + p.seen.1, rows)
    }
}

/// What was clicked or ended in one frame.
struct Hits<K> {
    sort: Option<ColumnId>,
    clicked: Option<(K, Option<ColumnId>, bool, Modifiers)>,
    menu: Option<(K, usize)>,
    toggle: Option<String>,
    goto: Option<(K, ColumnId)>,
    button: Option<(K, ColumnId, usize)>,
    /// How an edit ended: committed, by Tab, and the table keeps the keyboard.
    edit_end: Option<(bool, bool, bool)>,
    /// What is under a dragged row.
    over: Option<(Over<K>, Rect)>,
    /// The item picked in the menu of a group's heading.
    heading_menu: Option<(String, usize)>,
}

impl<K> Default for Hits<K> {
    fn default() -> Self {
        Self { sort: None, clicked: None, menu: None, toggle: None, goto: None, button: None, edit_end: None, over: None, heading_menu: None }
    }
}

fn row_height<K>(r: &Row<K>) -> f32 {
    match r {
        Row::Group { .. } => size::ROW_GROUP,
        Row::Item(_) => size::ROW_TABLE,
    }
}

/// The rows between `from` and `to`, each with its top, and the height of them all. Without group headings only those are
/// looked at.
fn rows_between<K: Clone>(rows: &[Row<K>], grouped: bool, from: f32, to: f32) -> (Vec<(f32, Row<K>)>, f32) {
    if !grouped {
        let first = (from / size::ROW_TABLE).floor().max(0.0) as usize;
        let shown = rows.iter().enumerate().skip(first).map(|(i, r)| (i as f32 * size::ROW_TABLE, r));
        return (shown.take_while(|(top, _)| *top < to).map(|(top, r)| (top, r.clone())).collect(), rows.len() as f32 * size::ROW_TABLE);
    }
    let (mut out, mut top) = (Vec::new(), 0.0);
    for r in rows {
        let bottom = top + row_height(r);
        if bottom > from && top < to {
            out.push((top, r.clone()));
        }
        top = bottom;
    }
    (out, top)
}

impl<K: Copy + Ord + std::hash::Hash + std::fmt::Debug> Table<K> {
    /// The columns' widths in a view `view` wide. One starts at least as wide as its heading (with its padding and the sort
    /// arrow's room, or the Columns button's over the last one), so a longer heading in another language is not cut off; so are the
    /// words of the app's own in its cells ([`Column::words`]).
    fn widths(&self, ui: &Ui, cols: &[&Column], view: f32) -> Vec<f32> {
        let wide = |words: &str, style| {
            ui.painter().layout_no_wrap(words.to_string(), crate::fonts::font(ui.ctx(), style), color(crate::SHELL.text_2)).size().x
        };
        let last = cols.last().map(|c| c.id);
        let heading = |c: &Column| {
            let beside = if last == Some(c.id) && !c.title.is_empty() { BUTTON_ROOM } else { size::ICON };
            (wide(crate::i18n::t(ui.ctx(), &c.title), ui_type::CAPTION) + 2.0 * space::M + beside).ceil()
        };
        let longer = |c: &Column| {
            let widest = |shown: &dyn Fn(&'static str) -> &'static str| c.words.iter().map(|w| wide(shown(w), ui_type::BODY)).fold(0.0, f32::max);
            (widest(&|w| crate::i18n::t(ui.ctx(), w)) - widest(&|w| w)).max(0.0).ceil()
        };
        let mut widths: Vec<f32> = cols
            .iter()
            .map(|c| match c.width {
                Width::Fixed(w) => w,
                Width::Initial(w) => self.kept_width(c.id).unwrap_or_else(|| (w + longer(c)).max(heading(c))).max(space::XXL),
                Width::Remainder => 0.0,
            })
            .collect();
        let rest = cols.iter().filter(|c| c.width == Width::Remainder).count().max(1) as f32;
        let each = (view - widths.iter().sum::<f32>()) / rest;
        for (w, c) in widths.iter_mut().zip(cols).filter(|(_, c)| c.width == Width::Remainder) {
            *w = each.max(if c.title.is_empty() { space::XXL } else { heading(c).max(REST_LEAST + longer(c)) });
        }
        widths
    }

    /// Draw the table under its toolbar.
    pub(crate) fn body<S: TableSource<Key = K>>(&mut self, ui: &mut Ui, src: &S, focused: bool, now: f64, out: &mut Vec<TableEvent<K>>) {
        let area = ui.available_rect_before_wrap();
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        let Standing { cols, stays, fixed } = self.standing(src.columns());
        let layout = Layout::new(self.widths(ui, &cols, area.width()).into_iter().zip(stays), area.width());
        // Long lists: Pages shows the rows that fit and a page bar under them; Scroll one scrolling column.
        let paging = crate::paging::LongLists::shown(ui.ctx()) == crate::paging::LongLists::Pages;
        let all_rows = self.view.rows().len();
        // A page is the rows that fit whichever they are: a group's line is the taller.
        let grouped = self.view.has_headings();
        let row_h = if grouped { size::ROW_GROUP.max(size::ROW_TABLE) } else { size::ROW_TABLE };
        let bands = self.band_runs(src.columns(), &cols);
        let head_h = if bands.is_empty() { size::ROW_TABLE } else { 2.0 * size::ROW_TABLE - space::M };
        let bar_h = if layout.scrolls() { SIDE_BAR } else { 0.0 };
        let asked = self.scroll_to.take().and_then(|k| self.view.row_of(k));
        // Rows picked from elsewhere since the last frame: the first of them is shown.
        let outside = self.selection.take_picked() && asked.is_none();
        let first = || self.view.rows().iter().position(|r| matches!(r, Row::Item(k) if self.selection.contains(*k)));
        let picked = if outside { first() } else { None };
        let jump = asked.or(picked);
        let height = ui.available_height() - head_h;
        // The bar under the rows has the page bar's room where there is no page bar.
        let per = crate::paging::rows_that_fit(height, row_h);
        let per = if all_rows > per { crate::paging::rows_to_a_page(all_rows, height - bar_h, row_h) } else { per };
        let mut pager = crate::paging::Pager::new(all_rows, per, crate::paging::page(ui.ctx(), self.id));
        if paging {
            if let Some(i) = jump {
                pager.page = pager.page_of(i);
            }
            match crate::paging::page_keys(ui, area, focused) {
                1 => pager.page = (pager.page + 1).min(pager.pages - 1),
                -1 => pager.page = pager.page.saturating_sub(1),
                _ => {}
            }
            crate::paging::set_page(ui.ctx(), self.id, pager.page);
        }
        let head = Rect::from_min_size(area.min, vec2(area.width(), head_h));
        // Pages: the table has the room of its rows and the page bar keeps its place under it, whatever the last page holds.
        let room = Rect::from_min_size(head.left_bottom(), vec2(area.width(), if paging { pager.per as f32 * row_h + bar_h } else { height }));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(room).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_clip_rect(room.intersect(ui.clip_rect()));
        let mut scroll = egui::ScrollArea::new([layout.scrolls(), !paging])
            .id_salt((self.id, "rows"))
            .auto_shrink([false, !paging])
            .min_scrolled_height(0.0)
            .min_scrolled_width(0.0);
        if layout.scrolls() {
            // Its bar is seen all the time: it is what says there are more columns.
            let style = &mut child.spacing_mut().scroll;
            style.dormant_handle_opacity = style.active_handle_opacity;
            style.dormant_background_opacity = style.active_background_opacity;
        }
        // The room changed under a cell being edited (a panel opened beside the table): its field stays in view, and with it the keyboard.
        if std::mem::replace(&mut self.across, layout.view) != layout.view
            && let Some(e) = &self.edit
        {
            self.col_to = Some(e.col);
        }
        let to = self.col_to.take().and_then(|c| cols.iter().position(|x| x.id == c));
        let to = to.map_or(self.scrolled, |i| layout.offset_for(i, self.scrolled)) + std::mem::take(&mut self.nudge);
        let to = to.clamp(0.0, layout.furthest());
        if to != self.scrolled {
            scroll = scroll.horizontal_scroll_offset(to);
        }
        let shown = if paging { pager.rows(all_rows) } else { 0..all_rows };
        let row_at = jump.filter(|_| !paging).map(|i| self.view.rows().iter().take(i).map(row_height).sum::<f32>());
        // One that was picked where it can be seen stays there.
        let seen_whole = |top: &f32| self.in_view.is_some_and(|v| v.min <= *top && top + size::ROW_TABLE <= v.max);
        let row_at = row_at.filter(|top| asked.is_some() || !seen_whole(top));
        if let Some(top) = row_at
            && height.is_finite()
        {
            let all: f32 = self.view.rows().iter().map(row_height).sum::<f32>() + bar_h;
            scroll = scroll.vertical_scroll_offset((top + (row_h - height) / 2.0).min(all - height).max(0.0));
        }
        let mut hits = Hits::default();
        let mut group_lines: Vec<GroupLine> = Vec::new();
        let pointer = ui.input(|i| i.pointer.interact_pos()).filter(|_| self.dropping.is_some());
        let across = layout.total.min(layout.view);
        let mut offset = 0.0;
        let drawn = scroll.show_viewport(&mut child, |ui, view| {
            offset = if layout.scrolls() { view.min.x.clamp(0.0, layout.furthest()) } else { 0.0 };
            let top = ui.max_rect().top();
            let clip = ui.clip_rect();
            let (rows, all) = rows_between(self.view.rows().get(shown).unwrap_or_default(), grouped, clip.top() - top, clip.bottom() - top);
            ui.set_min_size(vec2(if layout.scrolls() { layout.total } else { 0.0 }, all + bar_h));
            let clip = clip.with_max_x(clip.right().min(area.right()));
            let seen = layout.in_view(offset).cols;
            let f = Frame { cols: &cols, seen: &seen, left: area.left(), across, clip, now, focused, pointer };
            self.rows_drawn = rows.len();
            self.in_view = (!paging).then(|| egui::Rangef::new(clip.top() - top, clip.bottom() - top - bar_h));
            for (at, r) in &rows {
                let full = Rect::from_min_size(pos2(f.left, top + at), vec2(across, row_height(r)));
                match r {
                    Row::Group { label, count, open, depth } => {
                        // The line itself is painted once the column lines are drawn, so that none runs through it.
                        let line = GroupLine::new(src, label, *count, *open, *depth, full, clip);
                        let resp = interact_within(ui, full, clip, self.id.with(("group", label.as_str())));
                        resp.widget_info(|| WidgetInfo::selected(Role::Button, true, *open, &line.text));
                        if resp.clicked() {
                            hits.toggle = Some(label.clone());
                        }
                        if f.pointer.is_some_and(|p| full.intersect(clip).contains(p)) {
                            hits.over = Some((Over::Heading(label.clone()), full));
                        }
                        if let Some(i) = super::group_menu(&resp, src, label) {
                            hits.heading_menu = Some((label.clone(), i));
                        }
                        group_lines.push(line);
                    }
                    Row::Item(k) => self.item(ui, src, &f, *k, full, &mut hits),
                }
            }
            if let Some(top_of) = row_at.filter(|_| !height.is_finite()) {
                ui.scroll_to_rect(Rect::from_min_size(pos2(f.left, top + top_of), vec2(1.0, row_h)), Some(egui::Align::Center));
            }
        });
        self.scrolled = offset;
        let rows_bottom = drawn.inner_rect.bottom() - bar_h;
        let table = head.with_max_y(rows_bottom.max(head.bottom()));
        let InView { cols: seen, edge } = layout.in_view(offset);
        let clip = head.intersect(ui.clip_rect());
        let f = Frame { cols: &cols, seen: &seen, left: area.left(), across, clip, now, focused, pointer };
        self.head(ui, src, &f, fixed, head, &bands, &mut hits);
        self.resize(ui, &f, table);
        // Past the columns that stay, the others go under them.
        if edge > 0.0 {
            let x = f.left + edge;
            ui.painter().vline(x, table.y_range(), Stroke::new(line::HAIRLINE_PX, color(crate::SHELL.line_strong)));
        }
        for line in &group_lines {
            line.paint(ui);
        }
        self.drag_column(ui, src, &f, &layout, fixed, table);
        ui.advance_cursor_after_rect(head.union(if paging { room } else { drawn.inner_rect }));
        if paging && pager.pages > 1 {
            crate::paging::bar(ui, self.id, pager);
        }
        if hits.heading_menu.is_some() {
            self.heading_menu = hits.heading_menu.take();
        }
        if hits.menu.is_some() {
            self.menu = hits.menu.take();
        }
        if let Some(k) = self.dropping {
            self.drag_over(ui, src, k, hits.over.take(), area);
        }
        self.act(ui, src, hits, out);
        // What was picked in the list itself is in view.
        self.selection.take_picked();
    }

    /// The runs of shown columns each caption stands over (its columns may have been moved apart): the caption, and the
    /// first and last column's number.
    fn band_runs(&self, all: &[Column], cols: &[&Column]) -> Vec<(&'static str, usize, usize)> {
        let mut out: Vec<(&'static str, usize, usize)> = Vec::new();
        for b in &self.bands {
            let at = |id: ColumnId| all.iter().position(|c| c.id == id);
            let (Some(first), Some(last)) = (at(b.first), at(b.last)) else { continue };
            let within: Vec<ColumnId> = all.iter().take(last + 1).skip(first).map(|c| c.id).collect();
            let mut run: Option<usize> = None;
            for (i, c) in cols.iter().enumerate() {
                match run.filter(|_| within.contains(&c.id)).and_then(|n| out.get_mut(n)) {
                    Some(r) => r.2 = i,
                    None if within.contains(&c.id) => {
                        run = Some(out.len());
                        out.push((b.caption, i, i));
                    }
                    None => run = None,
                }
            }
        }
        out
    }

    /// The header row: the captions over runs of columns, each column's heading, and the Columns button at the right end.
    #[allow(clippy::too_many_arguments)]
    fn head<S: TableSource<Key = K>>(
        &mut self, ui: &mut Ui, src: &S, f: &Frame<'_>, fixed: usize, head: Rect, bands: &[(&'static str, usize, usize)], hits: &mut Hits<K>,
    ) {
        let s = crate::SHELL;
        let titles = head.with_min_y(head.bottom() - size::ROW_TABLE);
        for (caption, a, b) in bands {
            let run = f.seen.iter().filter(|p| (*a..=*b).contains(&p.i)).map(|p| f.seen(p, egui::Rangef::new(head.top(), titles.top())));
            let Some(r) = run.reduce(|a, b| a.union(b)) else { continue };
            let g = cells::fitted(ui, crate::i18n::t(ui.ctx(), caption), ui_type::SMALL, color(s.text_3), r.width() - space::M);
            ui.painter().galley(pos2(r.left() + space::M, r.bottom() - g.size().y), g, color(s.text_3));
        }
        // The Columns button stands at the header row's right end, over whichever column is there.
        let button =
            Rect::from_center_size(pos2(f.left + f.across - space::M - size::ICON / 2.0, titles.center().y), vec2(COLUMNS_BUTTON, COLUMNS_BUTTON));
        for p in f.seen {
            let Some(c) = f.cols.get(p.i) else { continue };
            let seen = f.seen(p, titles.y_range());
            let rect = Rect::from_x_y_ranges(f.left + p.left..=f.left + p.right(), titles.y_range());
            let title = crate::i18n::t(ui.ctx(), &c.title);
            let sense = if p.i < fixed { Sense::click() } else { Sense::click_and_drag() };
            let r = ui.interact(seen, self.id.with(("head", c.id)), sense);
            let menu = src.column_menu(c.id);
            if let Some(item) = super::title_menu(&r, &menu) {
                self.column_menu = Some((c.id, item));
            } else if r.secondary_clicked() && menu.is_empty() {
                self.columns_open = true;
            }
            if r.drag_started_by(egui::PointerButton::Primary) {
                self.moving = Some(c.id);
            }
            r.widget_info(|| WidgetInfo::labeled(Role::ColumnHeader, true, title));
            let ink = if r.hovered() && c.sortable { s.text } else { s.text_2 };
            let arrow = self.view.sort().filter(|(id, _)| *id == c.id).map(|(_, d)| d);
            let mark = if arrow.is_some() { size::ICON } else { 0.0 };
            // The words end before the button; those of a column that runs past the table have all the room up to it, and are not
            // drawn where not even a letter fits.
            let runs_past = rect.right() > seen.right() + 0.5;
            let end = rect.right().min(button.left()) - if runs_past { space::XXS } else { space::M };
            let room = end - rect.left() - space::M - mark;
            let g = cells::fitted(ui, title, ui_type::CAPTION, color(ink), room);
            let x = match c.align {
                Align::Right => end - g.size().x - mark,
                _ => rect.left() + space::M,
            };
            let gx = g.size();
            let painter = ui.painter().with_clip_rect(seen.intersect(f.clip));
            if gx.x <= room {
                painter.galley(pos2(x, rect.center().y - gx.y / 2.0), g, color(ink));
            }
            if let Some(d) = arrow {
                let icon = if d == Dir::Asc { Icon::ChevronUp } else { Icon::ChevronDown };
                let at = Rect::from_center_size(pos2(x + gx.x + size::ICON / 2.0 + space::XXS, rect.center().y), vec2(size::ICON, size::ICON));
                icons::paint(&painter, at, icon, color(s.text_2));
            }
            super::read::head_line(&painter, seen.x_range(), rect.bottom());
            if r.clicked() {
                hits.sort = Some(c.id);
            }
        }
        let (open, name) = (self.columns_open, crate::i18n::t(ui.ctx(), "Columns"));
        let br = ui.interact(button, self.id.with("columns.button"), Sense::click());
        br.widget_info(|| WidgetInfo::selected(Role::Button, true, open, name));
        if br.hovered() || open {
            ui.painter().rect_filled(button, crate::style::corner(radius::BUTTON), color(if open { s.active } else { s.hover }));
        }
        icons::paint(ui.painter(), button.shrink(space::XS), Icon::Table, color(if br.hovered() || open { s.text } else { s.text_3 }));
        if br.on_hover_text(name).clicked() {
            self.columns_open = !open;
        }
        self.chooser_button = Some(button);
    }

    /// The line at each column's right edge, dragged to make it wider or narrower.
    fn resize(&mut self, ui: &mut Ui, f: &Frame<'_>, table: Rect) {
        for p in f.seen {
            let Some(c) = f.cols.get(p.i).filter(|c| matches!(c.width, Width::Initial(_))) else { continue };
            let id = self.id.with(("resize", c.id));
            if p.seen.1 < p.right() && !ui.ctx().is_being_dragged(id) {
                continue;
            }
            let x = f.left + p.right();
            let grab = Rect::from_x_y_ranges(x..=x, table.y_range()).expand(ui.style().interaction.resize_grab_radius_side);
            let r = ui.interact(grab, id, Sense::click_and_drag());
            if r.dragged()
                && let Some(at) = ui.ctx().pointer_latest_pos()
            {
                self.keep_width(ui.ctx(), c.id, (at.x - f.left - p.left).max(space::XXL));
            }
            let hovered = r.hovered() && !ui.input(|i| i.pointer.any_down() || i.pointer.any_pressed());
            if hovered || r.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeColumn);
            }
            let looks = &ui.visuals().widgets;
            let stroke = if r.dragged() {
                looks.active.bg_stroke
            } else if hovered {
                looks.hovered.bg_stroke
            } else {
                looks.noninteractive.bg_stroke
            };
            ui.painter().line_segment([pos2(x, table.top()), pos2(x, table.bottom())], stroke);
        }
    }

    /// While a heading is dragged: a line where its column lands, and its name at the pointer. Near an edge the columns
    /// move along. Esc, or letting go off the table, leaves it where it was.
    fn drag_column<S: TableSource<Key = K>>(&mut self, ui: &Ui, src: &S, f: &Frame<'_>, layout: &Layout, fixed: usize, table: Rect) {
        let Some(id) = self.moving else { return };
        let (at, released, down) = ui.input(|i| (i.pointer.interact_pos(), i.pointer.primary_released(), i.pointer.primary_down()));
        let from = f.cols.iter().position(|c| c.id == id);
        let (Some(from), false) = (from, crate::keys::escape_pressed(ui.ctx()) || !(down || released)) else {
            self.moving = None;
            ui.ctx().stop_dragging();
            return;
        };
        if released {
            self.moving = None;
        }
        let Some(at) = at.filter(|p| table.contains(*p)) else {
            ui.ctx().set_cursor_icon(egui::CursorIcon::NoDrop);
            return;
        };
        let (to, mark) = layout.landing(at.x - f.left, self.scrolled, fixed);
        let stays = to == from || to == from + 1;
        if released {
            if !stays {
                self.move_column(ui.ctx(), src, id, f.cols.get(to).map(|c| c.id));
            }
            return;
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        if layout.scrolls() {
            let x = at.x - f.left;
            self.nudge = match x {
                x if x < layout.in_view(self.scrolled).edge + NEAR_EDGE && self.scrolled > 0.0 => -NUDGE,
                x if x > layout.view - NEAR_EDGE && self.scrolled < layout.furthest() => NUDGE,
                _ => 0.0,
            };
            if self.nudge != 0.0 {
                ui.ctx().request_repaint();
            }
        }
        if !stays {
            let x = (f.left + mark).clamp(table.left() + line::EMPHASIS_PX, table.right() - line::EMPHASIS_PX);
            ui.painter().vline(x, table.y_range(), Stroke::new(line::EMPHASIS_PX, color(crate::SHELL.accent_text)));
        }
        if let Some(c) = f.cols.get(from) {
            drop_words(ui, self.id, at, crate::i18n::t(ui.ctx(), &c.title), true);
        }
    }

    /// One row: its click area across the table, then its cells in view.
    fn item<S: TableSource<Key = K>>(&mut self, ui: &mut Ui, src: &S, f: &Frame<'_>, k: K, full: Rect, hits: &mut Hits<K>) {
        let s = crate::SHELL;
        let selected = self.selection.contains(k);
        // Registered before the cells' own widgets, so they take their own clicks; anywhere else selects the row.
        let resp = interact_within(ui, full, f.clip, self.id.with(("row", k)));
        let resp = if self.row_drag || self.row_drop { resp.interact(Sense::drag()) } else { resp };
        if f.pointer.is_some_and(|p| full.intersect(f.clip).contains(p)) {
            hits.over = Some((Over::Row(k), full));
        }
        // The label is made only when accessibility asks for it.
        resp.widget_info(|| WidgetInfo::selected(Role::Row, true, selected, src.row_label(k, self.view.words())));
        let hovered = resp.contains_pointer();
        // A link, a button or a tick box in a cell takes the primary click alone: a right-click over one is the row's.
        let right_click = (hovered && ui.input(|i| i.pointer.secondary_clicked())).then(|| ui.input(|i| i.pointer.interact_pos())).flatten();
        let mut right_clicked = resp.secondary_clicked() || right_click.is_some();
        for (n, p) in f.seen.iter().enumerate() {
            let Some(c) = f.cols.get(p.i) else { continue };
            let rect = Rect::from_x_y_ranges(f.left + p.left..=f.left + p.right(), full.y_range());
            let seen = f.seen(p, full.y_range());
            let ui = &mut ui
                .new_child(egui::UiBuilder::new().id_salt(("cell", k, c.id)).max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
            ui.set_clip_rect(seen.intersect(f.clip));
            // A text too long for its column is cut on its one line.
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
            let painter = ui.painter();
            if selected {
                painter.rect_filled(rect, 0.0, color(s.accent_soft));
                if n == 0 {
                    prim::picked_bar(painter, seen);
                }
            } else if hovered {
                painter.rect_filled(rect, 0.0, color(s.hover));
            }
            let tint = self.tint.level(k, c.id, f.now);
            if tint > 0.0 {
                let a = (f32::from(s.accent_soft.a) * tint).round().clamp(0.0, 255.0) as u8;
                painter.rect_filled(rect, 0.0, color(ecad_model::palette::Color { a, ..s.accent_soft }));
            }
            super::read::row_line(painter, rect.x_range(), rect.bottom());
            let editing = self.edit.as_ref().is_some_and(|e| e.key == k && e.col == c.id);
            if editing {
                let pass = ui.ctx().cumulative_pass_nr();
                ui.ctx().data_mut(|d| d.insert_temp(editing_id(), pass));
                // A field being typed in keeps its own.
                right_clicked &= right_click.is_none_or(|p| !seen.contains(p));
                let rect = match src.cell(k, c.id) {
                    Cell::Tree { depth, .. } => cells::tree_field(rect, depth),
                    _ => rect,
                };
                if let Some(e) = self.edit.as_mut() {
                    let label = crate::i18n::format(ui.ctx(), "Edit {column}", &[("column", crate::i18n::t(ui.ctx(), &c.title).to_string())]);
                    // An id of its own: what changes around the table does not take the keyboard from the field.
                    let mut child = ui.new_child(
                        egui::UiBuilder::new()
                            .scope_id(self.id.with(("edit", k, c.id)))
                            .max_rect(rect.shrink2(vec2(space::XXS, 0.0)))
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    );
                    if let ColumnKind::Set(Editor::Choice(words)) = c.kind {
                        hits.edit_end = choice_editor(&mut child, e, words, &label, rect.width() - 2.0 * space::XXS, self.id);
                    } else if let ColumnKind::Set(Editor::Pick) = c.kind {
                        hits.edit_end = pick_editor(&mut child, e, src, &label, rect.width() - 2.0 * space::XXS);
                    } else {
                        let resp = Field::new(&mut e.text, FieldKind::Text, &label).width(rect.width() - 2.0 * space::XXS).show(&mut child);
                        e.typed |= resp.changed();
                        if std::mem::take(&mut e.focus) {
                            resp.request_focus();
                        } else if resp.lost_focus() || !resp.has_focus() && !resp.gained_focus() {
                            let (enter, esc, tab) = ui.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Escape), i.key_pressed(Key::Tab)));
                            ui.input_mut(|i| {
                                i.consume_key(Modifiers::NONE, Key::Enter);
                                i.consume_key(Modifiers::NONE, Key::Escape);
                                i.consume_key(Modifiers::NONE, Key::Tab);
                            });
                            hits.edit_end = Some((!esc, tab, enter || esc || tab));
                        }
                    }
                }
            } else {
                let mut cell = src.cell(k, c.id);
                // A choice's stored word is English; it is shown in the language shown.
                if let (ColumnKind::Set(Editor::Choice(_)), Cell::Input(t)) = (&c.kind, &mut cell) {
                    *t = crate::i18n::t(ui.ctx(), t).to_string();
                }
                let at_cursor = f.focused && selected && self.selection.cursor() == Some(k) && self.cursor_col == Some(c.id);
                let id = self.id.with(("cell", k, c.id));
                let framed = matches!(cell, Cell::Colour(..) | Cell::Provisional(_) | Cell::Badge(..));
                if framed && super::set_text(src, k, c).is_some() {
                    cells::input_frame(ui, rect, at_cursor);
                }
                let leads = matches!(cell, Cell::Colour(..)) && src.leads(k, c.id);
                let room = if leads { rect.with_max_x(cells::go_mark(rect).left() - space::XS) } else { rect };
                let hit = cells::draw_with_id(ui, room, &cell, c.align, at_cursor, id);
                let hit = hit.or_else(|| (leads && cells::go_link(ui, rect, id)).then_some(cells::Hit::Go));
                match hit {
                    Some(cells::Hit::Go) => hits.goto = Some((k, c.id)),
                    Some(cells::Hit::Button(index)) => hits.button = Some((k, c.id, index)),
                    None => {}
                }
                // A field and a chevron have their own ring.
                if at_cursor && self.by_keys && !matches!(cell, Cell::Input(_) | Cell::Tree { .. }) {
                    let ring = Stroke::new(line::FOCUS_RING_PX, color(s.accent_text));
                    ui.painter().rect_stroke(seen.shrink(1.0), crate::style::corner(radius::FIELD), ring, egui::StrokeKind::Inside);
                }
            }
            if let Some(refusal) = self.refusal.as_ref().filter(|r| r.key == k && r.col == c.id) {
                refusal_note(ui, seen, &refusal.message, self.id);
            }
        }
        let col_at = |x: f32| f.seen.iter().find(|p| f.seen(p, full.y_range()).x_range().contains(x)).and_then(|p| f.cols.get(p.i)).map(|c| c.id);
        if let Some(tip) = resp.hover_pos().and_then(|p| col_at(p.x)).and_then(|c| src.tip(k, c)) {
            resp.clone().on_hover_text_at_pointer(tip);
        }
        let col = resp.interact_pointer_pos().or(right_click).and_then(|p| col_at(p.x));
        if resp.drag_started_by(egui::PointerButton::Primary) {
            if self.row_drop {
                self.dropping = Some(k);
            } else {
                self.dragged = Some(k);
            }
        }
        if resp.double_clicked() {
            hits.clicked = Some((k, col, true, Modifiers::NONE));
        } else if resp.clicked() {
            hits.clicked = Some((k, col, false, resp.ctx.input(|i| i.modifiers)));
        } else if right_clicked && !selected {
            hits.clicked = Some((k, col, false, Modifiers::NONE));
        }
        // A right-click opens the row's menu, when the source gives rows one.
        if src.has_row_menu()
            && let Some(i) = Self::row_menu(&mut self.key_menu, self.id, &resp, right_clicked, src, k)
        {
            hits.menu = Some((k, i));
        }
    }

    /// Do what was clicked, and report it.
    fn act<S: TableSource<Key = K>>(&mut self, ui: &Ui, src: &S, hits: Hits<K>, out: &mut Vec<TableEvent<K>>) {
        if let Some(c) = hits.sort {
            let next = match self.view.sort() {
                Some((id, Dir::Asc)) if id == c => Some((c, Dir::Desc)),
                Some((id, Dir::Desc)) if id == c => None,
                _ => Some((c, Dir::Asc)),
            };
            self.view.set_sort(src, next);
        }
        if let Some(g) = hits.toggle {
            self.view.toggle_group(src, &g);
        }
        if let Some((commit, tab, keep)) = hits.edit_end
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
        if let Some((key, col, index)) = hits.button {
            out.push(TableEvent::Button { key, col, index });
        } else if let Some((k, col)) = hits.goto {
            self.selection.click(k);
            self.cursor_col = Some(col);
            out.push(TableEvent::Selected(vec![k]));
            out.push(TableEvent::GoTo { key: k, col });
        } else if let Some((k, col, double, m)) = hits.clicked {
            self.refusal = None;
            self.by_keys = false;
            ui.memory_mut(|mem| mem.request_focus(self.id));
            if double {
                let started = col.is_some_and(|c| self.start_edit(src, k, c));
                if !started {
                    out.push(TableEvent::Open(k));
                }
            } else {
                let shown = self.view.visible_keys();
                // A list opened on one of several rows picked is for all of them: they stay picked.
                let picks = |c: ColumnId| {
                    let of = |x: &Column| x.id == c && (x.kind == ColumnKind::Set(Editor::Pick) || x.is_set() && src.is_for_all_picked(c));
                    src.columns().iter().any(of)
                };
                let several = self.selection.contains(k) && self.selection.in_order(&shown).len() > 1;
                if several
                    && !m.shift
                    && !m.command
                    && let Some(c) = col.filter(|c| picks(*c))
                {
                    self.start_edit(src, k, c);
                } else {
                    self.selection.press(k, m, &shown);
                }
                self.cursor_col = col.or(self.cursor_col);
                out.push(TableEvent::Selected(self.selection.in_order(&shown)));
            }
        }
    }
}

/// A group's heading in view: one line across the whole table.
struct GroupLine {
    full: Rect,
    /// The rows in view: a heading scrolled half out is cut off there.
    clip: Rect,
    open: bool,
    depth: usize,
    head: Option<GroupHead>,
    text: String,
}

impl GroupLine {
    /// The heading of group `label` with `count` rows in it. A source that says more about its group gives a title, words and
    /// a summary.
    fn new<S: TableSource>(src: &S, label: &str, count: usize, open: bool, depth: usize, full: Rect, clip: Rect) -> Self {
        let head = src.group_head(label, count);
        let text = match &head {
            Some(h) => {
                [h.title.as_str(), h.words.as_str(), h.right.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" \u{b7} ")
            }
            None => format!("{} \u{b7} {count}", if label.is_empty() { "(none)" } else { label }),
        };
        Self { full, clip, open, depth, head, text }
    }

    fn paint(&self, ui: &Ui) {
        let s = &crate::SHELL;
        let full = self.full;
        let painter = ui.painter().with_clip_rect(self.clip.intersect(ui.clip_rect()));
        painter.rect_filled(full, 0.0, color(s.raised));
        let icon = Rect::from_center_size(
            pos2(full.left() + space::M + size::ICON / 2.0 + self.depth as f32 * space::L, full.center().y),
            vec2(size::ICON, size::ICON),
        );
        icons::paint(&painter, icon, if self.open { Icon::ChevronDown } else { Icon::ChevronRight }, color(s.text_2));
        let mut x = icon.right() + space::S;
        let put = |x: f32, g: std::sync::Arc<egui::Galley>, ink| painter.galley(pos2(x, full.center().y - g.size().y / 2.0), g, color(ink));
        let Some(h) = &self.head else {
            let g = cells::fitted(ui, &self.text, ui_type::CAPTION, color(s.text_2), (full.right() - x - space::M).max(0.0));
            put(x, g, s.text_2);
            return;
        };
        // The title in bold, its words after it, the summary at the right.
        for (t, style, ink) in [(&h.title, ui_type::BODY_EMPHASIS, s.text), (&h.words, ui_type::BODY, s.text_2)] {
            if t.is_empty() {
                continue;
            }
            let g = cells::fitted(ui, t, style, color(ink), (full.right() - x - space::M).max(0.0));
            let w = g.size().x;
            put(x, g, ink);
            x += w + space::L;
        }
        if !h.right.is_empty() {
            let g = cells::fitted(ui, &h.right, ui_type::SMALL, color(s.text_3), (full.right() - x - space::L).max(0.0));
            put(full.right() - space::L - g.size().x, g, s.text_3);
        }
    }
}

/// A click area over `rect` hit-tested within `clip` : a row's area spans every column in view.
fn interact_within(ui: &mut Ui, rect: Rect, clip: Rect, id: Id) -> Response {
    let saved = ui.clip_rect();
    ui.set_clip_rect(rect.intersect(clip));
    let r = ui.interact(rect, id, Sense::click());
    ui.set_clip_rect(saved);
    r
}
