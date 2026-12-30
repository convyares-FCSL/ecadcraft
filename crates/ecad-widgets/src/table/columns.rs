//! What a person chose for a table's columns: which show, their order and their widths, kept for them per table across
//! sessions; and the chooser that changes and resets it.

use egui::{Key, Rect, Role, Stroke, Ui, WidgetInfo, pos2};

use crate::color;
use crate::prim;
use crate::table::Table;
use crate::table::layout;
use crate::table::source::{Column, ColumnId, TableSource};
use crate::tokens::{line, space};

/// The person's choices for one table's columns, by column id.
#[derive(Clone, Debug, Default)]
pub(crate) struct Kept {
    /// The columns they hid.
    hidden: Vec<u16>,
    /// The columns ticked on among those hidden until then ([`Column::off`]).
    ticked: Vec<u16>,
    /// The order they gave them (empty: the source's).
    order: Vec<u16>,
    /// The widths they dragged.
    widths: Vec<(u16, f32)>,
}

const HIDDEN: &str = "hidden";
const TICKED: &str = "ticked";
const ORDER: &str = "order";
const WIDTHS: &str = "widths";

/// `cols` as a list starts with them: by what each one [holds](crate::table::Holds), then as the source gives them.
fn at_first(cols: &[Column]) -> Vec<&Column> {
    let mut cols: Vec<&Column> = cols.iter().collect();
    cols.sort_by_key(|c| c.holds);
    cols
}

/// Which of `cols`, as the list starts with them, stay in view when the table is scrolled sideways: those that say so
/// ([`Column::stays`]), else the first one with a title and what stands before it.
fn staying(cols: &[&Column]) -> Vec<ColumnId> {
    let named: Vec<ColumnId> = cols.iter().filter(|c| c.stays).map(|c| c.id).collect();
    if !named.is_empty() {
        return named;
    }
    let first = cols.iter().position(|c| !c.title.is_empty()).unwrap_or(0);
    cols.iter().take(first + 1).map(|c| c.id).collect()
}

/// The columns shown, as they stand on the screen.
pub(crate) struct Standing<'a> {
    pub(crate) cols: Vec<&'a Column>,
    /// Which of them stay in view.
    pub(crate) stays: Vec<bool>,
    /// How many of the first ones keep their places: they name the row.
    pub(crate) fixed: usize,
}

impl<K: Copy + Ord + std::hash::Hash + std::fmt::Debug> Table<K> {
    /// Read what the person chose, as each frame starts.
    pub(crate) fn read_columns(&mut self, ctx: &egui::Context) {
        let id = self.id;
        self.kept = ctx.data_mut(|d| Kept {
            hidden: d.get_persisted(id.with(HIDDEN)).unwrap_or_default(),
            ticked: d.get_persisted(id.with(TICKED)).unwrap_or_default(),
            order: d.get_persisted(id.with(ORDER)).unwrap_or_default(),
            widths: d.get_persisted(id.with(WIDTHS)).unwrap_or_default(),
        });
    }

    /// Whether the table shows column `c`, as last drawn.
    fn shows(&self, c: &Column) -> bool {
        if c.off { self.kept.ticked.contains(&c.id.0) } else { !self.kept.hidden.contains(&c.id.0) }
    }

    /// Show or hide column `c`, for this person.
    fn show_column(&mut self, ctx: &egui::Context, c: &Column, on: bool) {
        let (key, kept) = if c.off { (TICKED, &mut self.kept.ticked) } else { (HIDDEN, &mut self.kept.hidden) };
        kept.retain(|x| *x != c.id.0);
        if on == c.off {
            kept.push(c.id.0);
        }
        ctx.data_mut(|d| d.insert_persisted(self.id.with(key), kept.clone()));
    }

    /// The width the person gave column `id`.
    pub(crate) fn kept_width(&self, id: ColumnId) -> Option<f32> {
        self.kept.widths.iter().find(|(x, _)| *x == id.0).map(|(_, w)| *w)
    }

    /// Keep column `id` `width` wide, for this person.
    pub(crate) fn keep_width(&mut self, ctx: &egui::Context, id: ColumnId, width: f32) {
        self.kept.widths.retain(|(x, _)| *x != id.0);
        self.kept.widths.push((id.0, width));
        ctx.data_mut(|d| d.insert_persisted(self.id.with(WIDTHS), self.kept.widths.clone()));
    }

    /// Put column `id` before column `before` (`None`: last), for this person.
    pub(crate) fn move_column<S: TableSource<Key = K>>(&mut self, ctx: &egui::Context, src: &S, id: ColumnId, before: Option<ColumnId>) {
        let own: Vec<u16> = at_first(src.columns()).iter().map(|c| c.id.0).collect();
        self.kept.order = layout::moved(&layout::arranged(&self.kept.order, &own), id.0, before.map(|b| b.0));
        ctx.data_mut(|d| d.insert_persisted(self.id.with(ORDER), self.kept.order.clone()));
    }

    /// Give the columns their own order, widths and ticks again.
    pub fn reset_columns(&mut self, ctx: &egui::Context) {
        self.kept = Kept::default();
        ctx.data_mut(|d| {
            for key in [HIDDEN, TICKED, ORDER] {
                d.remove::<Vec<u16>>(self.id.with(key));
            }
            d.remove::<Vec<(u16, f32)>>(self.id.with(WIDTHS));
        });
    }

    /// Every column of `cols`, as the list starts with them, in the person's order. The first ones that stay in view keep
    /// their places.
    fn in_order<'a>(&self, cols: &[&'a Column], stays: &[ColumnId]) -> Vec<&'a Column> {
        let own: Vec<u16> = cols.iter().map(|c| c.id.0).collect();
        let fixed: Vec<&Column> = cols.iter().copied().take_while(|c| stays.contains(&c.id)).collect();
        let rest = |id: &u16| cols.iter().copied().skip(fixed.len()).find(|c| c.id.0 == *id);
        let order = layout::arranged(&self.kept.order, &own);
        let moved: Vec<&Column> = order.iter().filter_map(rest).collect();
        fixed.into_iter().chain(moved).collect()
    }

    /// The columns shown, as they stand on the screen.
    pub(crate) fn standing<'a>(&self, cols: &'a [Column]) -> Standing<'a> {
        let cols = at_first(cols);
        let stays = staying(&cols);
        let fixed = cols.iter().take_while(|c| stays.contains(&c.id)).filter(|c| self.shows(c)).count();
        let shown: Vec<&Column> = self.in_order(&cols, &stays).into_iter().filter(|c| self.shows(c)).collect();
        Standing { stays: shown.iter().map(|c| stays.contains(&c.id)).collect(), cols: shown, fixed }
    }

    /// The ids of the columns the table shows, as last drawn, in the source's order: the order a person gives them is the
    /// screen's alone.
    pub fn columns_shown<S: TableSource<Key = K>>(&self, src: &S) -> Vec<ColumnId> {
        src.columns().iter().filter(|c| self.shows(c)).map(|c| c.id).collect()
    }

    /// The columns an export has: those the table shows, in the order it shows them. One with no title has buttons or marks, and nothing to read.
    pub(crate) fn exported<S: TableSource<Key = K>>(&self, src: &S) -> Vec<Column> {
        self.standing(src.columns()).cols.into_iter().filter(|c| !c.title.is_empty()).cloned().collect()
    }

    /// The column chooser, dropping from the Columns button at the header row's right end: a tick
    /// per titled column; at least one stays shown. **Reset columns** gives back the table's own columns, order and widths.
    /// Closes with Esc, a click outside, Done or the button again.
    pub(crate) fn chooser<S: TableSource<Key = K>>(&mut self, ui: &mut Ui, src: &S, area: Rect) {
        let s = crate::SHELL;
        let cols = at_first(src.columns());
        let every = self.in_order(&cols, &staying(&cols));
        let titled: Vec<(&Column, bool)> = every.into_iter().filter(|c| !c.title.is_empty()).map(|c| (c, self.shows(c))).collect();
        let shown = titled.iter().filter(|(_, on)| *on).count();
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
                        for (c, on) in &titled {
                            let mut on = *on;
                            let last = on && shown <= 1;
                            let title = crate::i18n::t(ui.ctx(), if c.long.is_empty() { &c.title } else { c.long });
                            if ui.add_enabled_ui(!last, |ui| prim::Checkbox::new(&mut on, title).show(ui)).inner.changed() {
                                self.show_column(ui.ctx(), c, on);
                            }
                        }
                        ui.add_space(space::XS);
                        ui.horizontal(|ui| {
                            if ui.add(prim::Button::new(crate::i18n::t(ui.ctx(), "Reset columns")).small()).clicked() {
                                self.reset_columns(ui.ctx());
                            }
                            if ui.add(prim::Button::new(crate::i18n::t(ui.ctx(), "Done")).small()).clicked() {
                                self.columns_open = false;
                            }
                        });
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
}
