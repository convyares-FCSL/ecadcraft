//! Long lists: the one place that decides how a list longer than its room is shown.
//!
//! The program setting [`LongLists`] says it for every list at once: **Pages** (the default) shows as many
//! rows as fit and a page bar under them (`‹ 1 2 3 ›`, "Page 2 of 5"); **Scroll** shows one scrolling column.
//! A list is drawn through [`list`] (rows of one height) or, for the [`table`](crate::table), through [`Pager`]
//! and [`bar`]. No screen builds a scrolling list of its own: `cargo test -p ecad-app` walks the source for it.
//!
//! In Pages mode PageDown and PageUp turn the page while the pointer is over the list, the arrows still move
//! the selection a row at a time, and a selection or search that lands on a row in another page turns to it.

use egui::{Context, Id, Key, Modifiers, Sense, Ui, vec2};

use crate::prim::{self, Kind};
use crate::tokens::{size, space};

/// How a list longer than its room is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LongLists {
    /// Pages with a page bar.
    #[default]
    Pages,
    /// One scrolling column.
    Scroll,
}

impl LongLists {
    /// The setting this context shows.
    pub fn shown(ctx: &Context) -> Self {
        ctx.data(|d| d.get_temp::<Self>(setting_id())).unwrap_or_default()
    }

    /// Show `self` from now on, in every list.
    pub fn install(self, ctx: &Context) {
        ctx.data_mut(|d| d.insert_temp(setting_id(), self));
    }
}

fn setting_id() -> Id {
    Id::unique("ecad_widgets::paging::setting")
}

/// Where a list stands: how many rows a page holds, how many pages there are, and the one shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pager {
    /// Rows to a page (at least 1).
    pub per: usize,
    /// Pages in all (at least 1).
    pub pages: usize,
    /// The page shown, from 0.
    pub page: usize,
}

impl Pager {
    /// The pager for `count` rows, `per` to a page, showing `page` (held to the last page).
    pub fn new(count: usize, per: usize, page: usize) -> Self {
        let per = per.max(1);
        let pages = count.div_ceil(per).max(1);
        Self { per, pages, page: page.min(pages - 1) }
    }

    /// The rows of the page shown, as a range of row numbers out of `count`.
    pub fn rows(&self, count: usize) -> std::ops::Range<usize> {
        let start = (self.page * self.per).min(count);
        start..(start + self.per).min(count)
    }

    /// The page row number `row` is on.
    pub fn page_of(&self, row: usize) -> usize {
        (row / self.per.max(1)).min(self.pages - 1)
    }

    /// The page numbers the bar names (from 0): the first, the last and the ones next to the page shown;
    /// `None` is a gap.
    pub fn window(&self) -> Vec<Option<usize>> {
        let mut shown = Vec::new();
        let mut last: Option<usize> = None;
        for p in 0..self.pages {
            if p == 0 || p + 1 == self.pages || p.abs_diff(self.page) <= 1 {
                if let Some(l) = last
                    && p > l + 1
                {
                    shown.push(None);
                }
                shown.push(Some(p));
                last = Some(p);
            }
        }
        shown
    }
}

/// How many rows of `row_h` fit in `height` px once the page bar has its row; at least 1.
pub fn rows_that_fit(height: f32, row_h: f32) -> usize {
    (((height - size::ROW_TABLE) / row_h.max(1.0)).floor().max(1.0)) as usize
}

/// How many of `count` rows of `row_h` a page holds in `height` px: all of them where they fit in the page bar's room too.
pub(crate) fn rows_to_a_page(count: usize, height: f32, row_h: f32) -> usize {
    let per = rows_that_fit(height, row_h);
    // Half a pixel is rounding, not a row cut off.
    if count > per && count as f32 * row_h <= height + 0.5 { count } else { per }
}

/// The room the bar that scrolls a table sideways has under its rows.
pub(crate) const SIDE_BAR: f32 = 12.0;

/// The height a table of `count` rows needs to show them, `most` at a time: its head, the rows, the bar it scrolls sideways
/// by, and the page bar's row where there are more and lists show pages (one row more has that row, and needs no page bar).
pub fn table_height(ctx: &Context, count: usize, most: usize) -> f32 {
    let page_bar = count > most && LongLists::shown(ctx) == LongLists::Pages;
    (1 + count.clamp(1, most.max(1)) + usize::from(page_bar)) as f32 * size::ROW_TABLE + SIDE_BAR
}

fn page_id(id: Id) -> Id {
    id.with("page")
}

/// The page a list shows, as kept for `id`.
pub fn page(ctx: &Context, id: Id) -> usize {
    ctx.data(|d| d.get_temp::<usize>(page_id(id))).unwrap_or(0)
}

/// Turn list `id` to `page`.
pub fn set_page(ctx: &Context, id: Id, page: usize) {
    ctx.data_mut(|d| d.insert_temp(page_id(id), page));
}

/// Turn list `id` by `delta` pages, at most once in `every` seconds (a drag held at the list's edge): the page it
/// turned to, if it turned.
pub fn turn(ctx: &Context, id: Id, delta: isize, pages: usize, every: f64) -> Option<usize> {
    let now = ctx.input(|i| i.time);
    let at = id.with("turned");
    if ctx.data(|d| d.get_temp::<f64>(at)).is_some_and(|t| now - t < every) {
        return None;
    }
    let to = page(ctx, id).saturating_add_signed(delta).min(pages.saturating_sub(1));
    if to == page(ctx, id) {
        return None;
    }
    ctx.data_mut(|d| d.insert_temp(at, now));
    set_page(ctx, id, to);
    Some(to)
}

/// PageDown and PageUp while the pointer is over `over` (or `focused`): +1, -1 or 0. Consumed, so nothing else turns a page.
pub fn page_keys(ui: &Ui, over: egui::Rect, focused: bool) -> isize {
    if !(focused || ui.rect_contains_pointer(over)) || ui.ctx().egui_wants_keyboard_input() {
        return 0;
    }
    ui.input_mut(|i| {
        if i.consume_key(Modifiers::NONE, Key::PageDown) {
            1
        } else if i.consume_key(Modifiers::NONE, Key::PageUp) {
            -1
        } else {
            0
        }
    })
}

/// The page bar for list `id`: previous, the page numbers, next, and "Page 2 of 5" at the right where it fits. Returns the
/// page the person chose, if they chose one.
pub fn bar(ui: &mut Ui, id: Id, pager: Pager) -> Option<usize> {
    let ctx = ui.ctx().clone();
    let mut chosen = None;
    ui.horizontal(|ui| {
        ui.set_min_height(size::ROW_TABLE);
        ui.spacing_mut().item_spacing = vec2(space::XS, 0.0);
        let previous = crate::i18n::t(&ctx, "Previous page");
        let next = crate::i18n::t(&ctx, "Next page");
        let back = prim::Button::new("\u{2039}").kind(Kind::Quiet).small();
        let r = ui.add_enabled(pager.page > 0, back);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, pager.page > 0, previous));
        if r.on_hover_text(previous).clicked() {
            chosen = Some(pager.page - 1);
        }
        for p in pager.window() {
            match p {
                None => {
                    ui.label("\u{2026}");
                }
                Some(p) => {
                    let name = crate::i18n::format(&ctx, "Page {n}", &[("n", (p + 1).to_string())]);
                    let kind = if p == pager.page { Kind::Primary } else { Kind::Quiet };
                    let r = ui.add(prim::Button::new(&(p + 1).to_string()).kind(kind).small());
                    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, p == pager.page, &name));
                    if r.on_hover_text(&name).clicked() {
                        chosen = Some(p);
                    }
                }
            }
        }
        let forward = prim::Button::new("\u{203a}").kind(Kind::Quiet).small();
        let r = ui.add_enabled(pager.page + 1 < pager.pages, forward);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, pager.page + 1 < pager.pages, next));
        if r.on_hover_text(next).clicked() {
            chosen = Some(pager.page + 1);
        }
        let of = crate::i18n::format(&ctx, "Page {page} of {pages}", &[("page", (pager.page + 1).to_string()), ("pages", pager.pages.to_string())]);
        let text = egui::RichText::new(&of).color(crate::color(crate::SHELL.text_3));
        let words = egui::WidgetText::from(text).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body);
        // A narrow list has the numbers, not half the words.
        let past = (ui.max_rect().right() - ui.clip_rect().right() + space::XS).max(0.0);
        if words.size().x + past <= ui.available_width() {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(past);
                let r = ui.label(words);
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &of));
            });
        }
    });
    if let Some(p) = chosen {
        set_page(&ctx, id, p);
        crate::live::announce(
            &ctx,
            &crate::i18n::format(&ctx, "Page {page} of {pages}", &[("page", (p + 1).to_string()), ("pages", pager.pages.to_string())]),
        );
    }
    chosen
}

/// A list of `count` rows of `row_h` px each, drawn through `draw(ui, row)`; the setting [`LongLists`] says
/// whether it pages or scrolls. `jump` is a row to bring into view (a selection or a search hit): Pages turns
/// to its page, Scroll scrolls to it. Returns the pager (one page holding every row in Scroll mode).
pub fn list(ui: &mut Ui, id: Id, count: usize, row_h: f32, jump: Option<usize>, mut draw: impl FnMut(&mut Ui, usize)) -> Pager {
    let ctx = ui.ctx().clone();
    match LongLists::shown(&ctx) {
        LongLists::Scroll => {
            let mut area = egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]);
            if let Some(row) = jump {
                area = area.vertical_scroll_offset((row as f32 * row_h - 2.0 * row_h).max(0.0));
            }
            area.show_rows(ui, row_h, count, |ui, range| {
                for row in range {
                    draw(ui, row);
                }
            });
            Pager::new(count, count.max(1), 0)
        }
        LongLists::Pages => {
            let mut pager = turned(ui, id, count, row_h, jump);
            for row in pager.rows(count) {
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::hover());
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)));
                child.set_clip_rect(rect.intersect(ui.clip_rect()));
                draw(&mut child, row);
            }
            if pager.pages > 1
                && let Some(p) = bar(ui, id, pager)
            {
                pager.page = p;
            }
            pager
        }
    }
}

/// Like [`list`], for a list that draws its rows itself: `draw(ui, rows)` is given the rows to show (each
/// `row_h` px tall) and lays them out one under the other, as `ScrollArea::show_rows` gives them.
pub fn rows<R>(
    ui: &mut Ui, id: Id, count: usize, row_h: f32, jump: Option<usize>, mut draw: impl FnMut(&mut Ui, std::ops::Range<usize>) -> R,
) -> Shown<R> {
    let ctx = ui.ctx().clone();
    match LongLists::shown(&ctx) {
        LongLists::Scroll => {
            let mut area = egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]);
            if let Some(row) = jump {
                area = area.vertical_scroll_offset((row as f32 * row_h - 2.0 * row_h).max(0.0));
            }
            let out = area.show_rows(ui, row_h, count, |ui, range| draw(ui, range));
            Shown { pager: Pager::new(count, count.max(1), 0), inner: out.inner, rect: out.inner_rect }
        }
        LongLists::Pages => {
            let mut pager = turned(ui, id, count, row_h, jump);
            let height = pager.per as f32 * row_h;
            let rect = egui::Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), height));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)));
            child.set_clip_rect(rect.intersect(ui.clip_rect()));
            let inner = draw(&mut child, pager.rows(count));
            ui.advance_cursor_after_rect(rect);
            if pager.pages > 1
                && let Some(p) = bar(ui, id, pager)
            {
                pager.page = p;
            }
            Shown { pager, inner, rect }
        }
    }
}

/// Like [`list`], for rows that are not all of one height, in `height` px of room: `heights` has the height of each, and a page
/// takes the rows that fit in it whole. `draw(ui, row)` takes the height its row has now, which may be another while it is typed.
pub fn uneven(ui: &mut Ui, id: Id, heights: &[f32], height: f32, jump: Option<usize>, mut draw: impl FnMut(&mut Ui, usize)) -> Pager {
    let ctx = ui.ctx().clone();
    let count = heights.len();
    if LongLists::shown(&ctx) == LongLists::Scroll {
        egui::ScrollArea::vertical().id_salt(id).max_height(height).auto_shrink([false, true]).show(ui, |ui| {
            for row in 0..count {
                let r = ui.scope(|ui| draw(ui, row)).response;
                if jump == Some(row) {
                    r.scroll_to_me(Some(egui::Align::Center));
                }
            }
        });
        return Pager::new(count, count, 0);
    }
    let firsts = first_rows(heights, height);
    let page = jump.map_or_else(|| page(&ctx, id), |row| firsts.partition_point(|f| *f <= row).saturating_sub(1));
    let mut pager = Pager { per: firsts.get(1).copied().unwrap_or(count).max(1), pages: firsts.len(), page: page.min(firsts.len() - 1) };
    let over = egui::Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), height));
    pager.page = pager.page.saturating_add_signed(page_keys(ui, over, false)).min(pager.pages - 1);
    set_page(&ctx, id, pager.page);
    let first = firsts.get(pager.page).copied().unwrap_or(0);
    let top = ui.cursor().top();
    for row in first..firsts.get(pager.page + 1).copied().unwrap_or(count) {
        draw(ui, row);
    }
    if pager.pages > 1 {
        // The page bar stands in one place, however few rows the last page has.
        ui.add_space((top + height - size::ROW_TABLE - ui.cursor().top()).max(0.0));
        if let Some(p) = bar(ui, id, pager) {
            pager.page = p;
        }
    }
    pager
}

/// The first row of each page of rows `heights` high in `height` px, with the page bar's row where there is more than one.
fn first_rows(heights: &[f32], height: f32) -> Vec<usize> {
    let mut firsts = vec![0];
    // Half a pixel is rounding, not a row cut off.
    if heights.iter().sum::<f32>() <= height + 0.5 {
        return firsts;
    }
    let mut used = 0.0;
    for (row, h) in heights.iter().enumerate() {
        if used > 0.0 && used + h > height - size::ROW_TABLE + 0.5 {
            firsts.push(row);
            used = 0.0;
        }
        used += h;
    }
    firsts
}

/// What [`rows`] drew: where the list stands, what the closure returned, and the rectangle the rows are in.
pub struct Shown<R> {
    pub pager: Pager,
    pub inner: R,
    pub rect: egui::Rect,
}

/// The pager for a list in Pages mode: the page kept for `id`, moved by a jump or by PageDown and PageUp, and kept.
fn turned(ui: &Ui, id: Id, count: usize, row_h: f32, jump: Option<usize>) -> Pager {
    let ctx = ui.ctx();
    // A list inside a scrolling form has no height of its own: it takes no more than most of the window.
    let height = ui.available_height().min(ctx.content_rect().height() * 0.7);
    let mut pager = Pager::new(count, rows_to_a_page(count, height, row_h), page(ctx, id));
    if let Some(row) = jump {
        pager.page = pager.page_of(row);
    }
    match page_keys(ui, ui.available_rect_before_wrap(), false) {
        1 => pager.page = (pager.page + 1).min(pager.pages - 1),
        -1 => pager.page = pager.page.saturating_sub(1),
        _ => {}
    }
    set_page(ctx, id, pager.page);
    pager
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pager_holds_every_row_once_and_names_its_neighbours() {
        let p = Pager::new(23, 10, 1);
        assert_eq!(p.pages, 3);
        assert_eq!(p.rows(23), 10..20);
        assert_eq!(Pager::new(23, 10, 9).rows(23), 20..23, "a page past the end is held to the last");
        assert_eq!(p.page_of(22), 2);
        let long = Pager::new(1000, 10, 50);
        let w = long.window();
        assert_eq!(w.first(), Some(&Some(0)));
        assert_eq!(w.last(), Some(&Some(99)));
        assert!(w.contains(&Some(50)) && w.contains(&None), "the page shown and a gap");
    }

    #[test]
    fn an_empty_list_is_one_empty_page() {
        let p = Pager::new(0, 10, 0);
        assert_eq!((p.pages, p.rows(0)), (1, 0..0));
    }

    /// Rows of several heights: a page takes those that fit in it whole, and each row is on one page.
    #[test]
    fn rows_of_several_heights_fill_their_pages() {
        let bar = size::ROW_TABLE;
        assert_eq!(first_rows(&[30.0, 40.0, 30.0], 100.0), [0], "all fit: no page bar");
        assert_eq!(first_rows(&[30.0, 40.0, 30.0, 30.0], 70.0 + bar), [0, 2]);
        assert_eq!(first_rows(&[30.0, 500.0, 30.0], 60.0 + bar), [0, 1, 2], "one higher than the page has its own");
        assert_eq!(first_rows(&[], 60.0), [0]);
    }
}
