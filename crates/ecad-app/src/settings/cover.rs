//! Settings ▸ Sheets ▸ Cover: the heading, the customer line, the side of the logo and the order of the blocks, beside a picture of the cover
//! as it prints.
//!
//! The blocks are a list, a box for each line of the cover. A block is moved up or down, put beside the one above it, and given its share of
//! the line; each change writes the whole order as one default ([`COVER_BLOCKS`]). Which are shown are defaults of their own. What a click
//! picks, in the list or in the picture, is lit in both.

use std::collections::BTreeMap;

use ecad_electrical::defaults::cover::Block;
use ecad_electrical::defaults::cover::{MAX_SHARE, Order, Placed};
use ecad_electrical::defaults::pages::{COVER_BLOCKS, COVER_LOGO_SIDE, CUSTOMER_SITE, HEADING};
use ecad_engine::pages::preview::{CoverPicture, cover_picture, sheet_view};
use ecad_model::LengthUnit;
use ecad_model::Word as _;
use ecad_model::naming::words::flag;
use ecad_model::registry::{Entry, Kind, Source};
use ecad_text_macros::tr;
use ecad_widgets::control::{TextEntry, Toggle};
use ecad_widgets::prim::{self, Checkbox, IconButton, Segmented, Tone};
use ecad_widgets::tokens::{Icon, line as line_px, radius, size, space, ui_type};
use eframe::egui::{self, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

use crate::settings::page::{Do, PageView, Shown, VALUE, named_row, short_name, source};
use crate::settings::sheet_picture::SheetPicture;
use crate::settings::standards_list::choice_shown;
use crate::shell::app::App;
use crate::shell::bar;

/// Stable ids (author ids), each but the picture followed by `.<block>`.
pub const PICTURE: &str = "ecad.cover.picture";
pub const ROW: &str = "ecad.cover.block";
pub const BESIDE: &str = "ecad.cover.beside";
pub const SHARE: &str = "ecad.cover.share";
pub const UP: &str = "ecad.cover.up";
pub const DOWN: &str = "ecad.cover.down";

/// The width of the settings, and the narrowest the picture is beside them: on a narrower page it stands over them.
const LIST_W: f32 = 612.0;
const BESIDE_W: f32 = 260.0;
const PICTURE_MAX_H: f32 = 560.0;
/// The names of the settings over the list, and the room of a value.
const NAMES_W: f32 = 140.0;
const VALUE_W: f32 = 240.0;
/// The columns of the list: shown, the block, beside, its share, move; where each starts and the last ends.
const COLUMNS: [f32; 6] = [0.0, 66.0, 208.0, 374.0, 510.0, 590.0];
const SHARE_W: f32 = 44.0;
const ROW_H: f32 = size::ROW_GROUP;
/// The defaults that the list sets, and puts back together.
const OF_LIST: [&Entry; 6] = [
    &COVER_BLOCKS,
    &ecad_electrical::defaults::pages::NOTES,
    &ecad_electrical::defaults::pages::WIRE_COLOURS,
    &ecad_electrical::defaults::pages::SYMBOL_LEGEND,
    &ecad_electrical::defaults::pages::REVISIONS,
    &ecad_electrical::defaults::pages::STRUCTURE_TAGS,
];

/// The state of the page.
#[derive(Default)]
pub(super) struct CoverView {
    /// The project and its change count that `cover` was read at.
    seen: Option<(u64, u64)>,
    cover: Option<(CoverPicture, LengthUnit)>,
    picture: SheetPicture<(u64, u64)>,
    picked: Option<Block>,
    /// The share being typed, and of which block; whether what was typed last was none.
    share: Option<(Block, String)>,
    refused: bool,
}

impl std::fmt::Debug for CoverView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CoverView").field("picked", &self.picked).field("share", &self.share).finish_non_exhaustive()
    }
}

/// What the program calls `block`.
fn name(block: Block) -> String {
    short_name(block.entry())
}

/// An order as a person reads it: `Notes 1, Wire colours 1; Symbol legend`.
pub(super) fn order_words(text: &str) -> Option<String> {
    let order = Order::parse(text)?;
    let of = |p: &Placed| if p.block == Block::SymbolLegend { name(p.block) } else { format!("{} {}", name(p.block), p.share) };
    let lines = order.lines().iter().map(|l| l.iter().map(of).collect::<Vec<_>>().join(", "));
    Some(lines.collect::<Vec<_>>().join("; "))
}

/// Draw the tab: `settings` beside the picture, or under it where the page is narrow.
pub(super) fn beside_picture(t: &mut App, ui: &mut egui::Ui, view: &mut PageView, settings: impl FnOnce(&mut App, &mut egui::Ui, &mut PageView)) {
    if ui.available_width() - LIST_W - space::XL >= BESIDE_W {
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(LIST_W);
                settings(t, ui, view);
            });
            ui.add_space(space::XL);
            ui.vertical(|ui| view.cover.picture(t, ui));
        });
    } else {
        view.cover.picture(t, ui);
        ui.add_space(space::S);
        settings(t, ui, view);
    }
}

/// The share that is typed and was not left: a change for the order.
pub(super) fn left(view: &mut CoverView, stored: &str) -> Option<String> {
    let (block, typed) = view.share.take()?;
    let order = Order::parse(stored)?;
    let to = order.shared(block, typed.trim().parse().ok()?)?;
    (to != order).then(|| to.to_string())
}

impl CoverView {
    /// The cover as it prints, as large as the room is wide, with the block picked lit. A click on a block picks it.
    fn picture(&mut self, t: &mut App, ui: &mut egui::Ui) {
        let now = (t.seen.project_serial, t.change_count());
        if self.seen != Some(now) {
            // A project that is busy is asked again in the next frame.
            let read = t.project.clone().and_then(|p| {
                let of = |p: &ecad_engine::project::Project| Some((cover_picture(p)?, p.ledger.document().settings().length_unit));
                p.read(&mut t.cad.session, |p, _| of(p)).ok()
            });
            match read {
                Some(cover) => (self.cover, self.seen) = (cover, Some(now)),
                None => ui.ctx().request_repaint(),
            }
        }
        let Some((cover, unit)) = &self.cover else { return };
        let (w, h) = (cover.sheet.width.max(1) as f32, cover.sheet.height.max(1) as f32);
        let width = (ui.available_width() - space::XS).min(PICTURE_MAX_H * w / h);
        let (room, r) = ui.allocate_exact_size(vec2(width, width * h / w), Sense::click());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, tr!("settings.cover.picture")));
        prim::author_id(&r, PICTURE);
        if !ui.is_rect_visible(room) {
            return;
        }
        let mut may_draw = true;
        let drawn =
            |_: &mut App, _: &(u64, u64), on: &crate::settings::sheet_picture::On| Some(on.image(&cover.drawing, sheet_view(&cover.sheet, *unit)));
        let at = self.picture.paint(t, ui, room, &cover.sheet, self.seen.unwrap_or_default(), &mut may_draw, drawn);
        let s = ecad_widgets::SHELL;
        let k = at.width() / w;
        let on_screen = |[l, b, r, t]: [f64; 4]| {
            Rect::from_min_max(pos2(at.left() + l as f32 * k, at.bottom() - t as f32 * k), pos2(at.left() + r as f32 * k, at.bottom() - b as f32 * k))
        };
        if let Some(click) = r.interact_pointer_pos().filter(|_| r.clicked()) {
            self.picked = cover.blocks.iter().find(|(_, of)| on_screen(*of).contains(click)).map(|(b, _)| *b);
        }
        if let Some((_, of)) = cover.blocks.iter().find(|(b, _)| Some(*b) == self.picked) {
            ui.painter().rect_stroke(on_screen(*of), 0.0, Stroke::new(line_px::FOCUS_RING_PX, ecad_widgets::color(s.accent)), StrokeKind::Middle);
        }
        ui.painter().rect_stroke(at, 0.0, Stroke::new(line_px::HAIRLINE_PX, ecad_widgets::color(s.line_strong)), StrokeKind::Outside);
    }
}

impl PageView {
    /// The settings of the cover, over its sizes.
    pub(super) fn cover(&mut self, t: &mut App, ui: &mut egui::Ui, todo: &mut Option<Do>) {
        let on = t.writable();
        for e in [&HEADING, &CUSTOMER_SITE, &COVER_LOGO_SIDE] {
            let Some(Shown { text: current, from }) = self.value(t, e) else { continue };
            let label = if e.key == COVER_LOGO_SIDE.key { tr!("title_blocks.canvas.logo").to_string() } else { short_name(e) };
            named_row(ui, &label, NAMES_W, |ui| {
                let start = ui.cursor().left();
                match e.kind {
                    Kind::Choice(words) => {
                        let mut at = words.iter().position(|w| *w == current).unwrap_or(usize::MAX);
                        let shown: Vec<&str> = words.iter().map(|w| choice_shown(e, w)).collect();
                        let set = Segmented::new(&mut at, &shown).name(&format!("{VALUE}.{}", e.key)).read_only(!on).show(ui);
                        if set.response.changed()
                            && let Some(w) = words.get(at)
                        {
                            *todo = Some(Do::Apply(e, (*w).to_string()));
                        }
                        if self.goes_to(e.key) {
                            set.response.request_focus();
                        }
                    }
                    _ => self.control(ui, e, &current, &label, on, VALUE_W, todo),
                }
                let used = ui.cursor().left() - ui.spacing().item_spacing.x - start;
                ui.add_space((VALUE_W - used).max(0.0) + space::S);
                source(ui, e, from, &label, on, todo);
            });
            self.refusal(ui, e);
        }
        let all: BTreeMap<&str, Shown> = OF_LIST.into_iter().filter_map(|e| Some((e.key, self.value(t, e)?))).collect();
        let Some(order) = all.get(COVER_BLOCKS.key).and_then(|v| Order::parse(&v.text)) else { return };
        ui.add_space(space::S);
        ui.horizontal(|ui| {
            prim::heading(ui, tr!("settings.cover.order"));
            ui.add_space(space::S);
            // The list is put back as one.
            let from = all.values().map(|v| v.from).max().unwrap_or(Source::Builtin);
            let mut asked = None;
            source(ui, &COVER_BLOCKS, from, tr!("settings.cover.order"), on, &mut asked);
            match asked {
                Some(Do::Reset(_)) => *todo = Some(Do::ResetAll(&OF_LIST)),
                Some(other) => *todo = Some(other),
                None => {}
            }
        });
        headings(ui);
        let mut to: Option<Order> = None;
        for line in order.lines() {
            let (card, _) = ui.allocate_exact_size(vec2(COLUMNS[5], ROW_H * line.len() as f32), Sense::hover());
            let s = ecad_widgets::SHELL;
            ui.painter().rect_filled(card, radius::ROW, ecad_widgets::color(s.panel));
            for (i, placed) in line.iter().enumerate() {
                let row = Rect::from_min_size(card.min + vec2(0.0, ROW_H * i as f32), vec2(card.width(), ROW_H));
                let shown = all.get(placed.block.entry().key).is_none_or(|v| flag(&v.text) != Some(false));
                if i > 0 {
                    let edge = Stroke::new(line_px::HAIRLINE_PX, ecad_widgets::color(s.line));
                    ui.painter().hline(row.shrink2(vec2(space::S, 0.0)).x_range(), row.top(), edge);
                }
                to = self.block_row(ui, row, &order, *placed, shown, on, todo).or(to);
            }
            let edge = Stroke::new(line_px::HAIRLINE_PX, ecad_widgets::color(s.line_strong));
            ui.painter().rect_stroke(card, radius::ROW, edge, StrokeKind::Inside);
        }
        if self.cover.refused {
            prim::note(ui, &tr!("settings.cover.share_range", most = u64::from(MAX_SHARE)), Tone::Error);
        }
        self.refusal(ui, &COVER_BLOCKS);
        if let Some(to) = to.filter(|to| *to != order) {
            self.cover.refused = false;
            *todo = Some(Do::Apply(&COVER_BLOCKS, to.to_string()));
        }
    }

    /// The row of one block in `row`; the order it asks for.
    fn block_row(
        &mut self, ui: &mut egui::Ui, row: Rect, order: &Order, Placed { block, share }: Placed, shown: bool, on: bool, todo: &mut Option<Do>,
    ) -> Option<Order> {
        let s = ecad_widgets::SHELL;
        let (word, name) = (block.word(), name(block));
        let id = |of: &str| format!("{of}.{word}");
        let picked = self.cover.picked == Some(block);
        let r = ui.interact(row, ui.scope_id().with((ROW, word)), Sense::click());
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, picked, &name));
        prim::author_id(&r, &id(ROW));
        if r.clicked() {
            self.cover.picked = (!picked).then_some(block);
        }
        if picked || r.hovered() || r.has_focus() {
            let ground = if picked { s.accent_soft } else { s.hover };
            ui.painter().rect_filled(row.shrink(1.0), radius::ROW, ecad_widgets::color(ground));
        }
        let mut to = None;
        let cell = |ui: &mut egui::Ui, column: usize, add: &mut dyn FnMut(&mut egui::Ui)| {
            let (from, until) = (COLUMNS.get(column).copied().unwrap_or_default(), COLUMNS.get(column + 1).copied().unwrap_or_default());
            let at = Rect::from_x_y_ranges(row.left() + from + space::M..=row.left() + until, row.y_range());
            let at = egui::UiBuilder::new().id_salt((ROW, word, column)).max_rect(at).layout(egui::Layout::left_to_right(egui::Align::Center));
            ui.scope_builder(at, |ui| add(ui));
        };
        let e = block.entry();
        cell(ui, 0, &mut |ui| {
            let mut now = shown;
            let r = Toggle::new(&mut now, &name).author_id(&format!("{VALUE}.{}", e.key)).read_only(!on).show(ui);
            if r.clicked() && on {
                *todo = Some(Do::Apply(e, ecad_model::naming::words::flag_word(!shown).to_string()));
            }
            if self.goes_to(e.key) {
                r.request_focus();
            }
        });
        let ink = ecad_widgets::color(if shown { s.text } else { s.text_3 });
        bar::text_at(ui, row.left() + COLUMNS[1], row.center().y, &name, ui_type::BODY_EMPHASIS, ink);
        let legend = block == Block::SymbolLegend;
        let first = order.blocks().next().is_some_and(|p| p.block == block);
        if legend {
            let words = tr!("settings.cover.own_line");
            bar::text_at(ui, row.left() + COLUMNS[2], row.center().y, words, ui_type::SMALL, ecad_widgets::color(s.text_3));
        } else {
            if !first {
                let (was, can) = (order.is_beside(block), order.beside(block, true).is_some());
                cell(ui, 2, &mut |ui| {
                    ui.add_space((COLUMNS[3] - COLUMNS[2]) / 2.0 - 2.0 * space::L);
                    let mut beside = was;
                    let words = tr!("settings.cover.beside_name", name = name.clone());
                    let add = |ui: &mut egui::Ui| Checkbox::new(&mut beside, "").name(&words).show(ui);
                    let r = ui.add_enabled_ui(on && can, add).inner;
                    prim::author_id(&r, &id(BESIDE));
                    if !can {
                        r.on_hover_text(tr!("settings.cover.legend_alone"));
                    } else if beside != was {
                        to = order.beside(block, beside);
                    }
                });
            }
            cell(ui, 3, &mut |ui| {
                let mut typed = self.cover.share.as_ref().filter(|(b, _)| *b == block).map_or_else(|| share.to_string(), |(_, t)| t.clone());
                let words = tr!("settings.cover.share_name", name = name.clone());
                let of = id(SHARE);
                let entry = TextEntry::new(&mut typed, &words).author_id(&of).width(SHARE_W);
                let r = ui.add_enabled_ui(on, |ui| entry.show(ui)).inner;
                if r.changed() {
                    self.cover.share = Some((block, typed.clone()));
                }
                if r.lost_focus() && self.cover.share.take_if(|(b, _)| *b == block).is_some() {
                    let kept = ecad_widgets::keys::take_escape(ui.ctx()) || typed.trim() == share.to_string();
                    let asked = typed.trim().parse().ok().and_then(|n| order.shared(block, n));
                    self.cover.refused = !kept && asked.is_none();
                    to = asked.filter(|_| !kept).or(to.take());
                }
                prim::body(ui, &tr!("settings.cover.of_shares", all = u64::from(order.of_line(block))), true);
            });
        }
        cell(ui, 4, &mut |ui| {
            ui.spacing_mut().item_spacing.x = space::XXS;
            for (down, icon, of) in [(false, Icon::ChevronUp, UP), (true, Icon::ChevronDown, DOWN)] {
                let moved = order.moved(block, down);
                let words = match down {
                    false => tr!("settings.cover.up_name", name = name.clone()),
                    true => tr!("settings.cover.down_name", name = name.clone()),
                };
                let r = ui.add_enabled(on && moved.is_some(), IconButton::new(icon, &words));
                prim::author_id(&r, &id(of));
                if r.clicked() {
                    self.cover.picked = Some(block);
                    to = moved;
                }
            }
        });
        to
    }
}

/// The names of the list's columns.
fn headings(ui: &mut egui::Ui) {
    let ink = ecad_widgets::color(ecad_widgets::SHELL.text_2);
    let words = [
        tr!("settings.text_styles.shown"),
        tr!("settings.cover.block"),
        tr!("settings.cover.beside"),
        tr!("settings.cover.share"),
        tr!("commands.actions.move"),
    ];
    let wide = |i: usize| COLUMNS.get(i + 1).copied().unwrap_or_default() - COLUMNS.get(i).copied().unwrap_or_default() - space::S;
    let font = bar::font(ui, ui_type::SMALL);
    let laid: Vec<_> = words.iter().enumerate().map(|(i, w)| ui.painter().layout(w.to_string(), font.clone(), ink, wide(i))).collect();
    let high = laid.iter().map(|g| g.size().y).fold(0.0, f32::max);
    let (at, _) = ui.allocate_exact_size(vec2(COLUMNS[5], high), Sense::hover());
    for (x, g) in COLUMNS.iter().zip(laid) {
        ui.painter().galley(pos2(at.left() + x, at.bottom() - g.size().y), g, ink);
    }
}
