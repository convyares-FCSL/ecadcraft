//! Blocks on the screen. Where each block stands is worked out once for a width ([`Laid`]); a frame then lays out and
//! draws only the blocks in view, however long the guide is.

use ecad_widgets::table::read;
use ecad_widgets::tokens::ui_type::{self, TypeStyle};
use ecad_widgets::tokens::{line, radius, space};
use eframe::egui::{self, Rect, Stroke, pos2, vec2};

use super::pictures::Pictures;
use super::text::{Block, Faces, Inks, Kind, Words, link, parts};
use crate::shell::bar;

/// How strongly a found word's ground shows, in percent of the accent.
const FOUND: u8 = 35;
/// The widest a guide's text runs: longer lines are hard to read.
pub(crate) const TEXT_W: f32 = 860.0;
/// How far in a list's words stand, its marks in that room.
const ITEM: f32 = 24.0;

/// The style of a heading, and the room over and under it.
fn heading(depth: usize) -> (TypeStyle, f32, f32) {
    match depth {
        1 => (ui_type::DISPLAY, 0.0, space::L),
        2 => (ui_type::OBJECT, space::XXL, space::L),
        3 => (ui_type::TITLE, space::XL, space::S),
        _ => (TypeStyle { weight: 600, ..ui_type::BODY }, space::M, space::XS),
    }
}

/// The room between a second heading's words and the line under them.
const UNDER: f32 = space::XS;

fn inks() -> Inks {
    let (s, col) = (ecad_widgets::SHELL, ecad_widgets::color);
    Inks { text: col(s.text_2), strong: col(s.text), code: col(s.accent_text), link: col(s.accent_text) }
}

/// `text` with its marks read, in `style`, to run `wide`.
fn words(ui: &egui::Ui, text: &str, style: TypeStyle, inks: Inks, wide: f32) -> Words {
    let faces = Faces { plain: bar::font(ui, style), bold: bar::font(ui, TypeStyle { weight: style.weight.max(600), ..style }) };
    let mut words = Words::default();
    words.add(text, &faces, inks, false);
    words.job.wrap.max_width = wide;
    words
}

fn height(ui: &egui::Ui, text: &str, style: TypeStyle, wide: f32) -> f32 {
    ui.painter().layout_job(words(ui, text, style, inks(), wide).job).size().y
}

/// Where a block stands: its top, and how high it is without the room round it.
#[derive(Debug, Clone, Copy)]
struct Place {
    top: f32,
    height: f32,
    /// Its table, by its place in [`Laid::tables`].
    table: usize,
}

/// Blocks laid out for a width.
#[derive(Default)]
pub(crate) struct Laid {
    wide: f32,
    /// How many pixels a point had: a letter's width goes by it.
    scale: f32,
    /// How much less deep each heading is drawn: a part of a guide has its own heading as its title.
    lift: usize,
    places: Vec<Place>,
    /// The widths of each table's columns.
    tables: Vec<Vec<f32>>,
    pub(crate) height: f32,
}

impl Laid {
    /// Whether these are still the places in text `wide` wide.
    pub(crate) fn fits(&self, ui: &egui::Ui, wide: f32) -> bool {
        self.wide == wide && self.scale == ui.ctx().pixels_per_point()
    }

    pub(crate) fn new(ui: &egui::Ui, blocks: &[Block], wide: f32, lift: usize) -> Laid {
        let mut laid = Laid { wide, scale: ui.ctx().pixels_per_point(), lift, ..Laid::default() };
        let mut y = 0.0;
        for (i, b) in blocks.iter().enumerate() {
            let next = blocks.get(i + 1).map(|b| &b.kind);
            let first = b.texts.first().map_or("", String::as_str);
            let (above, height, below) = match &b.kind {
                Kind::Heading(depth) => {
                    let depth = depth.saturating_sub(lift).max(1);
                    let (style, above, below) = heading(depth);
                    let line = if depth == 2 { UNDER } else { 0.0 };
                    (if i == 0 { 0.0 } else { above }, height(ui, first, style, wide) + line, below)
                }
                Kind::Para => (0.0, height(ui, first, ui_type::BODY, wide), space::M),
                Kind::Item(_, deep) => {
                    let below = if matches!(next, Some(Kind::Item(..))) { space::XS } else { space::M };
                    (0.0, height(ui, first, ui_type::BODY, wide - ITEM * *deep as f32), below)
                }
                Kind::Code => {
                    let lines: f32 = b.texts.iter().map(|t| code_height(ui, t, wide - 2.0 * space::M)).sum();
                    (0.0, lines + 2.0 * space::S, space::M)
                }
                Kind::Picture(path) => {
                    let under = ui.painter().layout(first.to_string(), bar::font(ui, ui_type::SMALL), egui::Color32::PLACEHOLDER, wide).size().y;
                    (space::XS, Pictures::size(path, wide).y + space::XS + under, space::L)
                }
                Kind::Head | Kind::Row => {
                    let starts = b.kind == Kind::Head
                        || !matches!(i.checked_sub(1).and_then(|i| blocks.get(i)).map(|b| &b.kind), Some(Kind::Head | Kind::Row));
                    if starts {
                        let rest = blocks.get(i + 1..).unwrap_or_default().iter().take_while(|b| b.kind == Kind::Row);
                        laid.tables.push(columns(ui, std::iter::once(b).chain(rest), wide));
                    }
                    let widths = laid.tables.last().map_or(&[][..], Vec::as_slice);
                    let cells = b.texts.iter().zip(widths).map(|(t, w)| height(ui, t, ui_type::BODY, w - 2.0 * read::PAD.x));
                    let below = if matches!(next, Some(Kind::Row)) { 0.0 } else { space::XL };
                    let high = if b.kind == Kind::Head { 0.0 } else { cells.fold(0.0, f32::max) };
                    (0.0, high.max(ui_type::BODY.line) + 2.0 * read::PAD.y, below)
                }
            };
            laid.places.push(Place { top: y + above, height, table: laid.tables.len().saturating_sub(1) });
            y += above + height + below;
        }
        laid.height = y;
        laid
    }

    /// How far down block `i` starts.
    pub(crate) fn top(&self, i: usize) -> f32 {
        self.places.get(i).map_or(0.0, |p| p.top)
    }

    /// The last of the blocks `of` that starts at or above `y`.
    pub(super) fn last_over(&self, of: impl Iterator<Item = usize>, y: f32) -> Option<usize> {
        of.take_while(|i| self.top(*i) <= y).last()
    }

    /// Draw those of `blocks` that are in view, the first at `at`, with the places of `find` (small letters; empty: none)
    /// marked. Adds how many were drawn to `drawn`. Returns the link clicked.
    pub(crate) fn draw(
        &self, ui: &mut egui::Ui, blocks: &[Block], at: egui::Pos2, find: &str, pictures: &mut Pictures, drawn: &mut usize,
    ) -> Option<String> {
        let clip = ui.clip_rect();
        let first = self.places.partition_point(|p| at.y + p.top + p.height < clip.top());
        let mut page = Page { inks: inks(), find, clicked: None };
        for (i, (b, p)) in blocks.iter().zip(&self.places).enumerate().skip(first) {
            let rect = Rect::from_min_size(at + vec2(0.0, p.top), vec2(self.wide, p.height));
            if rect.top() > clip.bottom() {
                break;
            }
            *drawn += 1;
            let mut ui =
                ui.new_child(egui::UiBuilder::new().id_salt(("ecad.help.block", i)).max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)));
            page.block(&mut ui, b, rect, self.lift, self.tables.get(p.table).map_or(&[], Vec::as_slice), pictures);
        }
        page.clicked
    }
}

/// A line of code as it is laid out: an empty one is as high as the others.
fn code_line(text: &str) -> &str {
    if text.is_empty() { " " } else { text }
}

fn code_height(ui: &egui::Ui, text: &str, wide: f32) -> f32 {
    ui.painter().layout(code_line(text).to_string(), bar::font(ui, ui_type::SMALL), egui::Color32::PLACEHOLDER, wide).size().y
}

/// How wide the columns of a table with these rows are.
fn columns<'a>(ui: &egui::Ui, rows: impl Iterator<Item = &'a Block>, wide: f32) -> Vec<f32> {
    let mut natural: Vec<f32> = Vec::new();
    for b in rows {
        for (i, t) in b.texts.iter().enumerate() {
            let one = if b.kind == Kind::Head {
                bar::text_width(ui, t, ui_type::CAPTION)
            } else {
                ui.painter().layout_job(words(ui, t, ui_type::BODY, inks(), f32::INFINITY).job).size().x
            };
            let one = one.ceil() + 2.0 * read::PAD.x + 1.0;
            match natural.get_mut(i) {
                Some(w) => *w = w.max(one),
                None => natural.push(one),
            }
        }
    }
    read::widths(&natural, wide)
}

/// What the blocks of one frame are drawn with, and the link clicked in them.
struct Page<'a> {
    inks: Inks,
    find: &'a str,
    clicked: Option<String>,
}

impl Page<'_> {
    fn block(&mut self, ui: &mut egui::Ui, b: &Block, rect: Rect, lift: usize, widths: &[f32], pictures: &mut Pictures) {
        let first = b.texts.first().map_or("", String::as_str);
        let s = ecad_widgets::SHELL;
        match &b.kind {
            Kind::Heading(depth) => {
                let depth = depth.saturating_sub(lift).max(1);
                self.words(ui, first, heading(depth).0, rect, Inks { text: self.inks.strong, ..self.inks });
                if depth == 2 {
                    ui.painter().hline(rect.x_range(), rect.bottom(), Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line)));
                }
            }
            Kind::Para => self.words(ui, first, ui_type::BODY, rect, self.inks),
            Kind::Item(mark, deep) => {
                let rect = rect.with_min_x(rect.left() + ITEM * *deep as f32);
                let mark = ui.painter().layout_no_wrap(mark.clone(), bar::font(ui, ui_type::BODY), self.inks.text);
                ui.painter().galley(pos2(rect.left() - space::S - mark.size().x, rect.top()), mark, self.inks.text);
                self.words(ui, first, ui_type::BODY, rect, self.inks);
            }
            Kind::Code => {
                ui.painter().rect_filled(rect, ecad_widgets::style::corner(radius::FIELD), ecad_widgets::color(s.raised));
                let inner = rect.shrink2(vec2(space::M, space::S));
                let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
                ui.spacing_mut().item_spacing.y = 0.0;
                for t in &b.texts {
                    // As it is written: a star or a bracket in it is no mark.
                    let mut line = Words::default();
                    line.job.append(code_line(t), 0.0, egui::TextFormat::simple(bar::font(&ui, ui_type::SMALL), self.inks.code));
                    self.put(&mut ui, line);
                }
            }
            Kind::Picture(path) => pictures.show(ui, path, first, rect.width()),
            Kind::Head => {
                let titles: Vec<&str> = b.plain.split('\n').collect();
                read::head(ui, rect, widths, &titles);
            }
            Kind::Row => {
                read::ground(ui, rect, false);
                for (cell, t) in read::cells_of(rect, widths).zip(&b.texts) {
                    self.words(ui, t, ui_type::BODY, cell.shrink2(read::PAD), self.inks);
                }
            }
        }
    }

    /// `text` in `rect`, its links to click.
    fn words(&mut self, ui: &mut egui::Ui, text: &str, style: TypeStyle, rect: Rect, inks: Inks) {
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)));
        let words = words(&ui, text, style, inks, rect.width());
        self.put(&mut ui, words);
    }

    fn put(&mut self, ui: &mut egui::Ui, mut words: Words) {
        words.mark(self.find, ecad_widgets::color(ecad_widgets::SHELL.accent.at_percent(FOUND)));
        let label = egui::Label::new(words.job).wrap();
        if words.links.is_empty() {
            ui.add(label);
            return;
        }
        let (at, galley, r) = label.layout_in_ui(ui);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, galley.text()));
        egui::text_selection::LabelSelectionState::label_text_selection(ui, &r, at, galley.clone(), self.inks.text, Stroke::NONE);
        for (i, (chars, to)) in words.links.iter().enumerate() {
            let said: String = galley.text().chars().skip(chars.start).take(chars.len()).collect();
            if link(ui, r.id.with(i), &parts(&galley, at, chars), &said, to) {
                self.clicked = Some(to.clone());
            }
        }
    }
}
