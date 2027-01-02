//! The editor's main view: the block as it prints on its sheet ([`super::on_sheet`]), with 20 mm of the paper around it; fields as dashed
//! boxes; the tools. It opens fitted, and stays fitted as the window changes until it is zoomed or moved; the mouse and the zoom
//! are the page's own ([`ecad_canvas::view::navigate`], [`crate::title_blocks::head`]).
//!
//! Coordinates: millimetres on the sheet, from the block's bottom-left corner, y up ([`View`]).

use std::borrow::Cow;

use ecad_canvas::view::navigate::{Ask, Mouse};
use ecad_electrical::pages::frames;
use ecad_electrical::title_blocks::bind;
use ecad_model::objects::title_block::{Align, Axis, BlockItem, Ink, LineWeight, Newest, Rect as BRect, RevRows, TextDraw, TitleBlockLayout};
use ecad_model::{Primitive, Pt};
use ecad_text_macros::tr;
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Shape, Stroke, pos2, vec2};

use crate::shell::bar;
use crate::shell::status_bar::{ZOOM_STEPS, ZoomAsk, percent_of};
use crate::sketch::{Board, Grid, Inks, Place, paint_shape};
use crate::title_blocks::draft;
use crate::title_blocks::fields::{self, Drops, PALETTE};
use crate::title_blocks::on_sheet::OnSheet;
use crate::title_blocks::{Act, DxfAsk, Editor, Sample, Tool, head, rulers};

/// The words at the footer's right, and how far above centre the paper sits.
const USED_BY_W: f32 = 160.0;
const PAPER_RISE: f32 = 10.0;
/// The paper shown below the block and at its right, mm.
const BELOW_MM: f64 = 10.0;
/// The tag above a chosen field, and the popover that edits it.
const TAG_H: f32 = 26.0;
const FIELD_POPOVER: egui::Vec2 = egui::vec2(360.0, 92.0);

/// Stable ids (author ids) that tests and the control channel find controls by.
pub(crate) const LOGO_PATH: &str = "library.tb.logo.path";
pub(crate) const LOGO_GO: &str = "library.tb.logo.go";
/// The footer's height.
pub(crate) const FOOTER_H: f32 = 32.0;
/// The frame shown around the block (mm).
pub(crate) const AROUND_MM: f64 = 20.0;

fn c32(c: ecad_model::palette::Color) -> Color32 {
    ecad_widgets::color(c)
}

/// Block millimetres to the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// The screen point of the block's (0, 0).
    pub o: Pos2,
    /// Pixels per millimetre.
    pub k: f32,
}

impl View {
    fn place(self) -> Place {
        Place { origin: self.o, scale: self.k }
    }
    pub fn at(&self, x: f64, y: f64) -> Pos2 {
        pos2(self.o.x + x as f32 * self.k, self.o.y - y as f32 * self.k)
    }
    pub fn mm(&self, p: Pos2) -> (f64, f64) {
        (f64::from((p.x - self.o.x) / self.k), f64::from((self.o.y - p.y) / self.k))
    }
    pub fn rect(&self, r: &BRect) -> Rect {
        Rect::from_two_pos(self.at(r.x, r.y), self.at(r.right(), r.top()))
    }
}

impl View {
    /// All of a block of `size` in `area`, with the paper round it and the rulers beside that.
    fn fitted(area: Rect, size: (f64, f64)) -> View {
        let span = paper_of(size);
        let area = Rect::from_min_max(area.min + vec2(rulers::WIDTH, rulers::HEIGHT), area.max);
        let room = area.shrink(24.0);
        let k = (room.width() / span.0 as f32).min((room.height() - 30.0).max(10.0) / span.1 as f32).max(0.1);
        let middle = area.center() - vec2(0.0, PAPER_RISE);
        View { o: middle + vec2(-span.0 as f32 / 2.0 + AROUND_MM as f32, span.1 as f32 / 2.0 - BELOW_MM as f32) * k, k }
    }

    /// `by` times as large, with what is at `at` staying there.
    fn zoomed(self, by: f64, at: Pos2) -> View {
        let steps = (ZOOM_STEPS[0], ZOOM_STEPS[ZOOM_STEPS.len() - 1]);
        let now = percent_of(f64::from(self.k));
        // A block fitted beyond the steps can still come back to them.
        let by = ((now * by).clamp(steps.0.min(now), steps.1.max(now)) / now) as f32;
        if by.is_finite() && by > 0.0 { View { o: at + (self.o - at) * by, k: self.k * by } } else { self }
    }
}

/// The paper shown for a block of `size`, mm: the frame round it at the left and above, and a little below and at the right.
fn paper_of(size: (f64, f64)) -> (f64, f64) {
    (size.0 + AROUND_MM + BELOW_MM, size.1 + AROUND_MM + BELOW_MM)
}

/// Where the block was zoomed or moved to.
#[derive(Debug, Clone, Copy)]
struct Look {
    /// The block's point (mm) in the middle of the view.
    middle: (f64, f64),
    k: f32,
}

/// The canvas's state between frames.
#[derive(Debug, Default)]
pub struct CanvasState {
    /// A palette row being dragged.
    pub palette: Option<usize>,
    /// A palette row to drop at the next free place.
    pub drop_free: Option<usize>,
    /// The page's tools, on the block.
    pub board: Board,
    /// The corner the Field or the Logo tool's box starts at.
    pub box_from: Option<Pt>,
    pub frame_button: Option<Rect>,
    /// The Field tool's box waiting for a binding, and where its menu opens.
    pub field_menu: Option<(BRect, Pos2)>,
    pub view: Option<View>,
    /// Where it was zoomed or moved to; `None`: fitted.
    look: Option<Look>,
    mouse: Mouse,
    /// The zoom being typed over.
    pub(crate) zoom_typed: Option<String>,
    /// Where the block is drawn: its keys are taken while the pointer is over it.
    pub area: Option<Rect>,
    /// A key changed the block.
    changed: bool,
    /// The column or the row picked on a ruler, and the edge of one that is dragged.
    pub track: Option<(Axis, usize)>,
    pub(super) edge: Option<rulers::Edge>,
    /// A text item whose text the inspector should focus.
    pub edit_text: Option<usize>,
}

impl CanvasState {
    /// Show the whole block, and go on doing so.
    pub fn fit(&mut self) {
        self.look = None;
    }

    /// Where the block lies in `area` now.
    fn view_in(&self, area: Rect, size: (f64, f64)) -> View {
        match self.look {
            None => View::fitted(area, size),
            Some(Look { middle: (x, y), k }) => View { o: area.center() + vec2(-x as f32, y as f32) * k, k },
        }
    }

    fn look_at(&mut self, area: Rect, view: View) {
        self.look = Some(Look { middle: view.mm(area.center()), k: view.k });
    }

    /// Fill `area` with `r` (block mm), for what is selected.
    fn show_all_of(&mut self, area: Rect, r: Rect) {
        let k = ((area.width() * 0.6) / r.width().max(5.0)).min((area.height() * 0.6) / r.height().max(5.0));
        let k = k.min((ZOOM_STEPS[ZOOM_STEPS.len() - 1] / percent_of(1.0)) as f32);
        self.look = Some(Look { middle: (f64::from(r.center().x), f64::from(r.center().y)), k });
    }
}

/// The next free place in the block's top-left for a box of `size` (its top-left corner).
pub(crate) fn free_place(l: &TitleBlockLayout, size: (f64, f64)) -> (f64, f64) {
    let (w, h) = l.size;
    let taken: Vec<BRect> = l.items.iter().filter_map(|i| i.bounds()).collect();
    let mut y = h - 1.0;
    while y - size.1 >= 0.0 {
        let mut x = 1.0;
        while x + size.0 <= w {
            let r = BRect::new(x, y - size.1, size.0, size.1);
            if !taken.iter().any(|t| t.x < r.right() && r.x < t.right() && t.y < r.top() && r.y < t.top()) {
                return (x, y);
            }
            x += 2.0;
        }
        y -= 2.0;
    }
    (1.0, h - 1.0)
}

/// The text shown for a field: the sample value, or its binding's name in grey.
pub(crate) fn field_text(
    sample: Option<&Sample>, on: bool, b: &ecad_model::objects::title_block::Binding, if_empty: &ecad_model::objects::title_block::IfEmpty,
) -> (String, bool) {
    match sample.filter(|_| on) {
        Some(s) => (bind::shown(s.value(b), if_empty), false),
        None => (bind::name(b), true),
    }
}

/// A caption's height with no sample page to read it from (mm).
const CAPTION_MM: f64 = 1.8;

/// The size of the UI's font whose capitals are `cap` px high.
pub(crate) fn font_size(cap: f32) -> f32 {
    (cap / 0.72).max(4.0)
}

/// Paint `text` with its capitals, `cap` px high, hung from, centred on or standing on `at`, as the page places them.
pub(crate) fn paint_caps(p: &egui::Painter, at: Pos2, align: Align2, text: String, font: egui::FontId, cap: f32, ink: Color32) {
    let galley = p.layout_no_wrap(text, font, ink);
    let base = galley.rows.first().map_or(cap, |r| r.pos.y + r.glyphs.first().map_or(cap, |g| g.pos.y));
    let x = align.x().align_size_within_range(galley.size().x, at.x..=at.x).min;
    let y = match align.y() {
        egui::Align::Min => at.y + cap,
        egui::Align::Center => at.y + cap / 2.0,
        egui::Align::Max => at.y,
    };
    p.galley(pos2(x, y - base), galley, ink);
}

/// `item` as it prints, where the sheet or the project gives something of it: the height of a text style, a field's own caption, the rows of
/// a table.
fn as_printed<'a>(item: &'a BlockItem, sample: Option<&Sample>) -> Cow<'a, BlockItem> {
    let (styled, own, rows) = match item {
        BlockItem::Field { draw, own_caption, .. } => (draw.style.is_some(), *own_caption, false),
        BlockItem::Text { draw, .. } => (draw.style.is_some(), false, false),
        BlockItem::RevTable { rows, .. } => (false, false, *rows == RevRows::Settings),
        BlockItem::Line { .. } | BlockItem::Shape { .. } | BlockItem::Logo { .. } => (false, false, false),
    };
    if !(styled || own || rows) {
        return Cow::Borrowed(item);
    }
    let mut now = item.clone();
    match &mut now {
        BlockItem::Field { draw, label, bind, .. } => {
            *draw = own_height(*draw, sample);
            if own {
                *label = Some(frames::caption(bind, sample.map(|s| s.language).unwrap_or_default()));
            }
        }
        BlockItem::Text { draw, .. } => *draw = own_height(*draw, sample),
        BlockItem::RevTable { rows, .. } => *rows = RevRows::Count(rows.count(sample.map_or(REVISION_ROWS, |s| s.revision_rows))),
        BlockItem::Line { .. } | BlockItem::Shape { .. } | BlockItem::Logo { .. } => {}
    }
    Cow::Owned(now)
}

/// The rows of a table that has them from Settings, while no page is there to read them from.
const REVISION_ROWS: u8 = 4;

/// `draw` with the height and the weight its text style has in the project, in place of the style.
pub(crate) fn own_height(mut draw: TextDraw, sample: Option<&Sample>) -> TextDraw {
    match sample {
        Some(s) => draw.settle(|of| (s.input.text.of_block(of).mm, s.input.text.of_block(of).bold())),
        None => draw.style = None,
    }
    draw
}

/// Paint the text `value` in box `r` (screen) with `draw`.
fn paint_text(p: &egui::Painter, v: View, r: &BRect, top_gap: f64, value: &str, draw: &TextDraw, ink: Color32) {
    if value.is_empty() {
        return;
    }
    let room = r.w - 2.0;
    let y = r.y + (r.h - top_gap).max(0.0) / 2.0;
    let font_width = &ecad_engine::cables::draw::font_width;
    if let Some(f) = frames::fold(value, draw.size, draw.lines, (room, r.h - top_gap), font_width) {
        for (up, line) in f.placed() {
            paint_line(p, v, r, (y + up, f.mm, f.squeeze), line.to_string(), draw, ink);
        }
        return;
    }
    let (shown, wf) = frames::fit(value, draw.size, Some(room));
    paint_line(p, v, r, (y, draw.size, wf), shown, draw, ink);
}

/// Paint one line of a text in box `r`: its middle at `y`, its capitals `mm` high and made narrower by `wf`.
fn paint_line(p: &egui::Painter, v: View, r: &BRect, (y, mm, wf): (f64, f64, f64), shown: String, draw: &TextDraw, ink: Color32) {
    let px = font_size(mm as f32 * v.k);
    let (x, align) = match draw.align {
        Align::Left => (r.x + 1.0, Align2::LEFT_CENTER),
        Align::Centre => (r.x + r.w / 2.0, Align2::CENTER_CENTER),
        Align::Right => (r.right() - 1.0, Align2::RIGHT_CENTER),
    };
    // Bold in the UI's emphasis face, at the drawing's size (fonts come through ecad-widgets).
    let font = if draw.bold {
        let mut f = ecad_widgets::fonts::font(p.ctx(), ui_type::BODY_EMPHASIS);
        f.size = px * wf as f32;
        f
    } else {
        ecad_widgets::style::ui_font(px * wf as f32)
    };
    paint_caps(p, v.at(x, y), align, shown, font, mm as f32 * v.k, ink);
}

fn dashed_rect(p: &egui::Painter, r: Rect, stroke: Stroke) {
    let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    p.extend(Shape::dashed_line(&pts, stroke, 5.0, 3.0));
}

/// Paint the items of block `l` in `v`: a small picture of it, or one with no page to fill it from.
pub(crate) fn paint_items(
    ui: &egui::Ui, v: View, l: &TitleBlockLayout, logos: &super::Logos, sample: Option<&Sample>, sample_on: bool, sheet: &ecad_model::palette::Sheet,
) {
    let p = ui.painter();
    let ink = c32(sheet.ink);
    let ink2 = c32(sheet.ink_2);
    let red = c32(sheet.error);
    let thin = Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ink);
    let thick = Stroke::new(ecad_widgets::tokens::line::EMPHASIS_PX, ink);
    for item in &l.items {
        let colour = |draw: &TextDraw| if draw.colour == Ink::Red { red } else { ink };
        let item = as_printed(item, sample);
        match item.as_ref() {
            BlockItem::Line { a, b, weight } => {
                p.line_segment([v.at(a.0, a.1), v.at(b.0, b.1)], if *weight == LineWeight::Thick { thick } else { thin });
            }
            BlockItem::Shape { shape, weight } => paint_shape(p, v.place(), shape, if *weight == LineWeight::Thick { thick } else { thin }, false),
            BlockItem::Text { at, text, draw } => {
                paint_text(p, v, at, 0.0, text, draw, colour(draw));
            }
            BlockItem::Field { at, bind: b, label, draw, if_empty, .. } => {
                let mut gap = 0.0;
                if let Some(l) = label.as_deref().filter(|l| !l.is_empty()) {
                    let mm = sample.map_or(CAPTION_MM, |s| s.input.text.caption.mm);
                    let (cap, font) = (mm as f32 * v.k, ecad_widgets::style::ui_font((mm as f32 * v.k / 0.72).max(4.0)));
                    paint_caps(p, v.at(at.x + 1.0, at.top() - 1.0), Align2::LEFT_TOP, l.to_string(), font, cap, ink2);
                    gap = mm + ecad_electrical::title_blocks::CAPTION_GAP_MM;
                }
                let (value, name) = field_text(sample, sample_on, b, if_empty);
                let c = if name { ink2 } else { colour(draw) };
                paint_text(p, v, at, gap, &value, draw, c);
            }
            BlockItem::RevTable { at, rows, header, newest } => {
                paint_table(p, v, at, rows.count(REVISION_ROWS), *header, *newest, sample.filter(|_| sample_on), ink, ink2)
            }
            BlockItem::Logo { at, prims, image, .. } => match logos.of(*image, prims) {
                Some((_, Some(picture))) => ecad_widgets::table::paint_picture(ui, v.rect(at), picture),
                _ if image.is_none() => paint_logo(p, v, at, prims, ink),
                _ => {}
            },
        }
    }
}

/// Mark the items of the block `l` in `v`: the boxes of the fields and the logos, the texts of `cut`, which did not go in whole, and what is
/// outside the block.
fn paint_marks(p: &egui::Painter, v: View, l: &TitleBlockLayout, logos: &super::Logos, cut: &[usize], sheet: &ecad_model::palette::Sheet) {
    let accent = c32(ecad_widgets::SHELL.accent);
    let dashes = Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, accent);
    let outside = draft::outside(l);
    for (i, item) in l.items.iter().enumerate() {
        match item {
            BlockItem::Field { at, .. } => dashed_rect(p, v.rect(at).shrink(1.0), dashes),
            BlockItem::Logo { at, prims, image, .. } => {
                let r = v.rect(at);
                dashed_rect(p, r.shrink(1.0), dashes);
                if logos.of(*image, prims).is_none() && (prims.is_empty() || image.is_some()) {
                    p.text(r.center(), Align2::CENTER_CENTER, tr!("title_blocks.canvas.logo"), ecad_widgets::style::ui_font(13.0), accent);
                }
            }
            BlockItem::Text { .. } | BlockItem::Line { .. } | BlockItem::Shape { .. } | BlockItem::RevTable { .. } => {}
        }
        if let Some(b) = item.bounds().filter(|_| cut.contains(&i)) {
            cut_mark(p, v.rect(&b), sheet);
        }
        if outside.contains(&i)
            && let Some(b) = item.bounds()
        {
            p.rect_stroke(
                v.rect(&b).expand(2.0),
                2.0,
                Stroke::new(ecad_widgets::tokens::line::SELECTED_PX, c32(sheet.warning)),
                egui::StrokeKind::Outside,
            );
        }
    }
}

fn cut_mark(p: &egui::Painter, r: Rect, sheet: &ecad_model::palette::Sheet) {
    let c = r.right_top();
    p.add(Shape::convex_polygon(
        vec![c, c + vec2(-ecad_widgets::tokens::space::M, 0.0), c + vec2(0.0, ecad_widgets::tokens::space::M)],
        c32(sheet.warning),
        Stroke::NONE,
    ));
}

#[allow(clippy::too_many_arguments)]
fn paint_table(p: &egui::Painter, v: View, at: &BRect, rows: u8, header: bool, newest: Newest, sample: Option<&Sample>, ink: Color32, ink2: Color32) {
    let thin = Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ink);
    let r = v.rect(at);
    p.rect_stroke(r, 0.0, thin, egui::StrokeKind::Middle);
    let n = usize::from(rows) + usize::from(header);
    if n == 0 {
        return;
    }
    let rh = at.h / n as f64;
    for i in 1..n {
        let y = at.top() - rh * i as f64;
        p.line_segment([v.at(at.x, y), v.at(at.right(), y)], thin);
    }
    let cols = sample.map(|s| s.input.rev_columns.clone()).unwrap_or_default();
    let (widths, _) = ecad_electrical::releases::revisions::widths(&cols, at.w);
    let mut x = at.x;
    let px = (1.8 * v.k / 0.72).max(4.0);
    let vpx = ((rh * 0.55).min(2.5) as f32 * v.k / 0.72).max(4.0);
    for (i, (c, w)) in cols.iter().zip(&widths).enumerate() {
        if i > 0 {
            p.line_segment([v.at(x, at.y), v.at(x, at.top())], thin);
        }
        if header {
            p.text(v.at(x + 1.0, at.top() - 1.0), Align2::LEFT_TOP, &c.header, ecad_widgets::style::ui_font(px), ink2);
        }
        if let Some(s) = sample {
            for (k, rev) in s.input.revisions.iter().take(usize::from(rows)).enumerate() {
                let row = match newest {
                    Newest::Top => k,
                    Newest::Bottom => usize::from(rows) - 1 - k,
                };
                let y = at.top() - rh * (row + usize::from(header)) as f64 - rh / 2.0;
                if let Some(val) = rev.get(i) {
                    let (shown, _) = frames::fit(val, 2.5, Some(w - 2.0));
                    p.text(v.at(x + 1.0, y), Align2::LEFT_CENTER, shown, ecad_widgets::style::ui_font(vpx), ink);
                }
            }
        }
        x += w;
    }
}

fn paint_logo(p: &egui::Painter, v: View, at: &BRect, prims: &[Primitive], ink: Color32) {
    let Some((lo, hi)) = ecad_model::geometry::geom::extents(prims) else { return };
    let (w, h) = (hi.x - lo.x, hi.y - lo.y);
    let s = match (w > 1e-9, h > 1e-9) {
        (true, true) => (at.w / w).min(at.h / h),
        (true, false) => at.w / w,
        (false, true) => at.h / h,
        _ => 1.0,
    };
    let ox = at.x + (at.w - w * s) / 2.0;
    let oy = at.y + (at.h - h * s) / 2.0;
    let place = Place { origin: v.at(ox - lo.x * s, oy - lo.y * s), scale: v.k * s as f32 };
    for prim in prims.iter().take(ecad_model::objects::title_block::MAX_LOGO_PRIMS).filter(|p| !matches!(p, Primitive::Point { .. })) {
        paint_shape(p, place, prim, Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ink), false);
    }
}

/// What a drawn shape is called.
pub(crate) fn shape_word(shape: &Primitive) -> &'static str {
    match shape {
        Primitive::Circle { .. } => tr!("commands.actions.circle"),
        Primitive::Arc { .. } => tr!("commands.actions.arc"),
        Primitive::Polyline { closed: true, vertices, .. } if vertices.len() == 4 => tr!("commands.actions.rectangle"),
        _ => tr!("commands.actions.polyline"),
    }
}

/// The name tag above a selected item: `Drawing number · project`.
fn tag_of(item: &BlockItem) -> String {
    match item {
        BlockItem::Field { bind: b, .. } => format!("{} · {}", bind::name(b), bind::chip(b)),
        BlockItem::RevTable { .. } => tr!("title_blocks.canvas.revision_table_revision").to_string(),
        BlockItem::Logo { .. } => tr!("title_blocks.canvas.logo_image").to_string(),
        BlockItem::Text { .. } => tr!("commands.actions.text").to_string(),
        BlockItem::Line { .. } => tr!("commands.actions.line").to_string(),
        BlockItem::Shape { shape, .. } => shape_word(shape).to_string(),
    }
}

/// How clicks go to the grid of a block of `size`.
fn grid_of(snap: bool, size: (f64, f64)) -> Grid {
    Grid { mm: if snap { draft::SNAP_MM } else { draft::FREE_MM }, shapes: snap, level: true, sheet: Some(Pt::new(size.0, size.1)) }
}

impl Editor {
    /// Whether `at` is on the open block.
    pub(crate) fn is_at(&self, at: egui::Pos2) -> bool {
        self.canvas.area.is_some_and(|a| a.contains(at))
    }

    /// The editor's keys while the block was clicked last and nothing is typed. Taken before the page view's, as the
    /// symbol builder's are.
    pub(crate) fn keys(&mut self, ctx: &egui::Context) {
        let Some(d) = self.draft.as_mut() else { return };
        let (before, edit) = (d.now.layout.clone(), !d.builtin);
        let board = &mut self.canvas.board;
        let grid = grid_of(self.snap, self.lay.fitted(&before).layout.size);
        board.keys(ctx, &mut OnSheet::new(d, &self.lay), &mut self.tool, grid, edit);
        self.canvas.changed |= before != d.now.layout;
        if !board.is_busy() {
            for (t, key) in super::TOOL_KEYS {
                if (edit || t == Tool::Select) && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key)) {
                    self.tool = t;
                }
            }
        }
    }

    /// The page's keys for the view, wherever the pointer is.
    pub(crate) fn view_keys(&mut self, ctx: &egui::Context) {
        let (Some(d), Some(area)) = (&self.draft, self.canvas.area) else { return };
        if crate::shell::keymap::take(ctx, "fit") {
            self.canvas.fit();
        }
        if crate::shell::keymap::take(ctx, "zoom_selection") {
            let fitted = self.lay.fitted(&d.now.layout);
            let picked = d.selected.iter().filter_map(|i| fitted.layout.items.get(fitted.place_of(*i)?)?.bounds());
            let mm = |r: BRect| Rect::from_min_max(pos2(r.x as f32, r.y as f32), pos2(r.right() as f32, r.top() as f32));
            if let Some(all) = picked.map(mm).reduce(|a, b| a.union(b)) {
                self.canvas.show_all_of(area, all);
            }
        }
    }
}

/// Draw the open block in `body`, the head over it and the fields under it, and handle the tools; returns what the window
/// must do. `animate`: the window shows animations.
pub(crate) fn show(ui: &mut egui::Ui, body: Rect, ed: &mut Editor, sheet: &ecad_model::palette::Sheet, writable: bool, animate: bool) -> Vec<Act> {
    let s = ecad_widgets::SHELL;
    let mut acts = Vec::new();
    let top = Rect::from_min_size(body.min, vec2(body.width(), head::HEIGHT));
    let footer = Rect::from_min_max(pos2(body.left(), body.bottom() - FOOTER_H), body.max);
    // A built-in block takes no fields.
    let takes_fields = ed.draft.as_ref().is_some_and(|d| !d.builtin);
    let strip_h = if takes_fields { fields::height(ui, ed, body.width()) } else { 0.0 };
    let strip = Rect::from_min_max(pos2(body.left(), footer.top() - strip_h), footer.right_top());
    let area = Rect::from_min_max(top.left_bottom(), pos2(body.right(), strip.top()));
    ui.painter().rect_filled(footer, 0.0, c32(s.panel));
    ui.painter().hline(footer.x_range(), footer.top() + 0.5, Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, c32(s.line)));
    // Why the last action did nothing; else what the block is.
    let (words, ink) = match &ed.notice {
        Some(n) => (n.clone(), s.warning),
        None => (crate::text::label(crate::title_blocks::FOOTER).to_string(), s.text_3),
    };
    let at = Rect::from_min_max(footer.min + vec2(space::M, 0.0), footer.max - vec2(USED_BY_W + space::M, 0.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(at).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
        ui.add(egui::Label::new(egui::RichText::new(words).font(bar::font(ui, ui_type::SMALL)).color(c32(ink))).truncate());
    });
    let used = ed.open_row().map_or(0, |r| r.pages);
    let used = if used == 1 {
        tr!("title_blocks.canvas.used_by_1_page").to_string()
    } else {
        tr!("title_blocks.canvas.used_by_used_pages", used = used.to_string())
    };
    let f = bar::font(ui, ui_type::SMALL);
    let resp = ui.interact(
        Rect::from_min_size(footer.right_top() - vec2(USED_BY_W, 0.0), vec2(USED_BY_W, FOOTER_H)),
        egui::Id::unique(crate::title_blocks::USED_BY),
        Sense::hover(),
    );
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &used));
    ecad_widgets::prim::author_id(&resp, crate::title_blocks::USED_BY);
    ui.painter().text(pos2(footer.right() - space::M, footer.center().y), Align2::RIGHT_CENTER, used, f, c32(s.text_3));

    if takes_fields {
        fields::show(ui, strip, ed, &mut acts);
    }
    let sample_data = ed.sample_data.clone();
    let Some(d) = ed.draft.as_ref() else {
        ui.painter().text(
            area.center(),
            Align2::CENTER_CENTER,
            tr!("title_blocks.canvas.no_title_block_open"),
            bar::font(ui, ui_type::BODY),
            c32(s.text_3),
        );
        return acts;
    };
    let (w, h) = ed.lay.fitted(&d.now.layout).layout.size;
    let (w, h) = (if w.is_finite() { w.max(1.0) } else { 180.0 }, if h.is_finite() { h.max(1.0) } else { 40.0 });
    // The mouse moves and zooms the block as it does a page.
    let inside = ui.input(|i| i.pointer.hover_pos()).is_some_and(|q| area.contains(q) && ui.ctx().layer_id_at(q) == Some(ui.layer_id()));
    for ask in ed.canvas.mouse.asks(ui.ctx(), area.height(), inside, animate) {
        let v = ed.canvas.view_in(area, (w, h));
        match ask {
            Ask::Pan(by) => ed.canvas.look_at(area, View { o: v.o + by, k: v.k }),
            Ask::Zoom { by, at } => ed.canvas.look_at(area, v.zoomed(by, at)),
            Ask::All => ed.canvas.fit(),
        }
    }
    let shown = ed.canvas.view_in(area, (w, h));
    match head::show(ui, top, ed, shown.k, writable, &mut acts) {
        Some(ZoomAsk::Fit) => ed.canvas.fit(),
        Some(ZoomAsk::To(z)) if z > 0.0 => {
            ed.canvas.look_at(area, shown.zoomed(z / percent_of(f64::from(shown.k)), area.center()));
        }
        _ => {}
    }
    let Some(d) = ed.draft.as_mut() else { return acts };
    let fitted = ed.lay.fitted(&d.now.layout);
    let v = ed.canvas.view_in(area, (w, h));
    let k = v.k;
    let (paper_w, paper_h) = paper_of((w, h));
    let paper = Rect::from_min_size(v.at(-AROUND_MM, h + AROUND_MM), vec2(paper_w as f32, paper_h as f32) * k);
    ed.canvas.view = Some(v);
    ed.canvas.area = Some(area);
    let p = ui.painter_at(area);
    p.rect_filled(paper, 0.0, c32(sheet.sheet));
    let ink2 = Stroke::new(ecad_widgets::tokens::line::ICON_STROKE_PX, c32(sheet.ink_2));
    // The frame beyond the block: over its right end, and over its left one where it fills the frame; else its foot goes on.
    p.line_segment([v.at(w, h), v.at(w, h + AROUND_MM)], ink2);
    let fills = w > ed.lay.width - 0.5;
    p.line_segment(if fills { [v.at(0.0, h), v.at(0.0, h + AROUND_MM)] } else { [v.at(-AROUND_MM, 0.0), v.at(0.0, 0.0)] }, ink2);
    for x in [w * 0.15, w * 0.55] {
        p.line_segment([v.at(x, -4.0), v.at(x + 6.0, -4.0)], Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, c32(sheet.ink_2)));
    }
    // The Frame button is there only for a block that can be changed.
    if !d.builtin {
        p.text(
            pos2(paper.center().x, paper.bottom() + 14.0),
            Align2::CENTER_CENTER,
            crate::text::label(crate::title_blocks::CAPTION),
            bar::font(ui, ui_type::SMALL),
            c32(s.text_3),
        );
    }
    ui.scope(|ui| {
        ui.set_clip_rect(area.intersect(ui.clip_rect()));
        // What was changed in this frame is drawn in the next.
        let cut = match &mut ed.picture {
            Some(picture) => {
                picture.paint(ui, v, area);
                picture.picture.cut.as_slice()
            }
            None => {
                paint_items(ui, v, &fitted.layout, &ed.logos, sample_data.as_ref(), ed.sample, sheet);
                &[]
            }
        };
        rulers::tint(ui.painter(), ed.canvas.track, v, &fitted);
        paint_marks(ui.painter(), v, &fitted.layout, &ed.logos, cut, sheet);
    });
    if d.block().items.is_empty() {
        p.text(
            v.at(w / 2.0, h / 2.0),
            Align2::CENTER_CENTER,
            crate::text::label(crate::title_blocks::EMPTY_HINT),
            bar::font(ui, ui_type::BODY),
            c32(s.text_3),
        );
    }
    // Selection: solid outline and handles; one item's name tag above it.
    let accent = c32(s.accent);
    for i in d.selected.iter().copied() {
        let Some(item) = fitted.place_of(i).and_then(|i| fitted.layout.items.get(i)) else { continue };
        match item {
            BlockItem::Line { .. } | BlockItem::Shape { .. } => {
                paint_shape(&p, v.place(), &draft::piece(item).shape, Stroke::new(ecad_widgets::tokens::line::EMPHASIS_PX, accent), false);
            }
            _ => {
                if let Some(b) = item.bounds() {
                    let on = Stroke::new(ecad_widgets::tokens::line::EMPHASIS_PX, accent);
                    p.rect_stroke(v.rect(&b), 0.0, on, egui::StrokeKind::Middle);
                }
            }
        }
        if d.selected.len() == 1
            && let Some(b) = item.bounds()
        {
            let text = tag_of(item);
            let font = bar::font(ui, ui_type::BODY_EMPHASIS);
            let tw = bar::text_width(ui, &text, ui_type::BODY_EMPHASIS) + 2.0 * space::M;
            let r = v.rect(&b);
            let tag = Rect::from_min_size(pos2(r.left(), r.top() - TAG_H - space::S), vec2(tw, TAG_H));
            p.rect_filled(tag, 4.0, accent);
            p.text(tag.center(), Align2::CENTER_CENTER, text, font, c32(s.on_accent));
        }
    }
    ed.canvas.board.paint(ui, &p, &mut OnSheet::new(d, &ed.lay), v.place(), Inks { preview: accent, selected: accent, going: c32(sheet.error) });

    // Banners.
    if ed.meanwhile {
        let name = d.now.name.clone();
        let banner =
            Rect::from_min_size(area.min + vec2(space::M, space::M), vec2(area.width() - 2.0 * space::M, ecad_widgets::tokens::size::PANEL_HEADER));
        p.rect_filled(banner, 4.0, c32(s.raised));
        ui.scope_builder(egui::UiBuilder::new().max_rect(banner.shrink2(vec2(space::M, ecad_widgets::tokens::space::XS))), |ui| {
            ui.horizontal_centered(|ui| {
                ui.label(egui::RichText::new(tr!("title_blocks.canvas.name_was_changed_meanwhile", name = name.to_string())).color(c32(s.warning)));
                let r = ui.small_button(tr!("title_blocks.canvas.reload"));
                ecad_widgets::prim::author_id(&r, crate::title_blocks::RELOAD);
                if r.clicked() {
                    acts.push(Act::Discard);
                }
                let k = ui.small_button(tr!("title_blocks.canvas.keep_mine"));
                ecad_widgets::prim::author_id(&k, crate::title_blocks::KEEP);
                if k.clicked() {
                    ed.meanwhile = false;
                }
            });
        });
    }

    // The Logo tool's prompt.
    let mut logo_go = None;
    let mut logo_cancel = false;
    if let Some(ask) = ed.dxf.as_mut().filter(|a| a.logo_at.is_some()) {
        let at = ask.logo_at.map(|r| v.rect(&r)).unwrap_or(area);
        let pop = Rect::from_min_size(pos2(at.left(), at.bottom() + ecad_widgets::tokens::space::M), FIELD_POPOVER);
        // In a layer of its own over the canvas, so its buttons get their clicks (the canvas under it takes none).
        let frame = egui::Frame::new()
            .fill(c32(s.raised))
            .stroke(Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, c32(s.line)))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::same(space::S.round().clamp(0.0, 127.0) as i8));
        egui::Area::new(egui::Id::unique("ecad.tb.logo_prompt")).order(egui::Order::Foreground).fixed_pos(pop.min).show(ui.ctx(), |ui| {
            frame.show(ui, |ui| {
                ui.set_width(pop.width() - 2.0 * space::S);
                ui.label(egui::RichText::new(tr!("title_blocks.canvas.a_picture_or_drawing_for_the_logo")).small().color(c32(s.text_2)));
                crate::shell::pick::path_field(ui, &mut ask.path, LOGO_PATH, crate::shell::pick::LOGO_FILE, None);
                if let Some(e) = &ask.error {
                    ui.label(egui::RichText::new(e).small().color(c32(s.error)));
                }
                ui.horizontal(|ui| {
                    let b = ui.small_button(tr!("title_blocks.canvas.insert"));
                    ecad_widgets::prim::author_id(&b, LOGO_GO);
                    if b.clicked() {
                        logo_go = Some((ask.logo_at, ask.path.trim().to_string()));
                    }
                    let cancel = ui.small_button(tr!("agent.undo_session.cancel"));
                    ecad_widgets::prim::author_id(&cancel, super::LOGO_CANCEL);
                    logo_cancel = cancel.clicked();
                });
            });
        });
    }
    // Cancel closes the prompt whatever it holds (a path typed, a refusal shown): nothing is placed.
    if logo_cancel {
        ed.dxf = None;
    }
    if let Some((at, path)) = logo_go {
        acts.push(Act::Logo { at, path });
    }
    if ed.dxf.as_ref().is_some_and(|a| a.logo_at.is_none() && a.path.is_empty() && a.sheet.is_empty()) {
        ed.dxf = None;
    }

    // The Field tool's menu.
    if let Some((r, at)) = ed.canvas.field_menu {
        let mut pick: Option<Option<&str>> = None;
        egui::Area::new(egui::Id::unique("library.tb.field.menu")).fixed_pos(at).show(ui.ctx(), |ui| {
            egui::Frame::menu(ui.style()).show(ui, |ui| {
                for row in PALETTE.iter() {
                    if let Drops::Fields(f) = row.drops {
                        for (b, label) in f {
                            if ui.button(format!("{} ({label})", row.label)).clicked() {
                                pick = Some(Some(*b));
                            }
                        }
                    }
                }
                if ui.button(tr!("agent.undo_session.cancel")).clicked() {
                    pick = Some(None);
                }
            });
        });
        if let Some(choice) = pick {
            ed.canvas.field_menu = None;
            if let (Some(b), Some(d)) = (choice, ed.draft.as_mut())
                && let Ok(bind) = ecad_model::objects::title_block::Binding::parse(b)
            {
                OnSheet::new(d, &ed.lay).add(BlockItem::Field {
                    at: r,
                    bind,
                    label: None,
                    own_caption: true,
                    draw: TextDraw::default(),
                    if_empty: Default::default(),
                });
                acts.push(Act::Resample);
            }
        }
    }

    // Input.
    let Some(d) = ed.draft.as_mut() else { return acts };
    let read_only = d.builtin;
    let resp = ui.interact(area, egui::Id::unique(crate::title_blocks::CANVAS).with("input"), Sense::click_and_drag());
    // The canvas carries a stable id for the UI tests.
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, tr!("inspector.page.title_block")));
    ecad_widgets::prim::author_id(&resp, crate::title_blocks::CANVAS);
    rulers::show(ui, ed, v, area, paper, &fitted);
    let pointer = ui.input(|i| i.pointer.interact_pos().or(i.pointer.hover_pos()));
    let mm = pointer.map(|p| v.mm(p));
    let block = BRect::new(0.0, 0.0, w, h);
    let inside = |q: (f64, f64)| q.0 >= 0.0 && q.1 >= 0.0 && q.0 <= w && q.1 <= h;

    // A palette row dragged from the left.
    if let Some(i) = ed.canvas.palette {
        if let (Some(pt), Some(row)) = (pointer, PALETTE.get(i)) {
            let (sw, sh) = row.size();
            let ghost = Rect::from_min_size(pt, vec2(sw as f32 * k, sh as f32 * k));
            let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("tb.ghost")));
            dashed_rect(&p, ghost, Stroke::new(ecad_widgets::tokens::line::SELECTED_PX, accent));
            p.text(
                ghost.left_top() + egui::Vec2::splat(ecad_widgets::tokens::space::XS),
                Align2::LEFT_TOP,
                row.label,
                ecad_widgets::style::ui_font(12.0),
                accent,
            );
        }
        if ui.input(|i| i.pointer.primary_released()) {
            ed.canvas.palette = None;
            if let (Some(q), Some(row)) = (mm, PALETTE.get(i)) {
                if inside(q) && area.contains(pointer.unwrap_or_default()) {
                    let top_left = (draft::snap(q.0, ed.snap), draft::snap(q.1, ed.snap));
                    drop_row(ed, row, top_left, &mut acts);
                } else {
                    ed.notice = Some(crate::text::label(crate::title_blocks::DROP_ON_BLOCK).into());
                }
            }
        }
        return acts;
    }
    if let Some(i) = ed.canvas.drop_free.take()
        && let Some(row) = PALETTE.get(i)
        && let Some(at) = ed.draft.as_ref().map(|d| free_place(&ed.lay.fitted(&d.now.layout).layout, row.size()))
    {
        drop_row(ed, row, at, &mut acts);
        return acts;
    }
    let Some(d) = ed.draft.as_mut() else { return acts };

    let grid = grid_of(ed.snap, (w, h));
    if read_only && !matches!(ed.tool, Tool::Select) {
        ed.tool = Tool::Select;
    }
    let before = d.now.layout.clone();
    let board = &mut ed.canvas.board;
    if resp.clicked() || resp.drag_started_by(egui::PointerButton::Primary) {
        ed.notice = None;
        ed.canvas.track = None;
    }
    let mut on = OnSheet::new(d, &ed.lay);
    board.pointer(ui, &resp, &mut on, &mut ed.tool, v.place(), grid, !read_only);
    let own = match ed.tool {
        Tool::Select => None,
        Tool::Field | Tool::Logo => Some(Some(drag_a_box(ed.tool))),
        Tool::Text => Some(Some(tr!("library.builder.text_click_where_it_starts_then").to_string())),
        _ => Some(None),
    };
    if let Some(own) = own {
        board.ask(ui, area, v.place(), &mut on, &mut ed.tool, own);
    }
    drop(on);
    if let Some((why, _)) = board.take_said() {
        ed.notice = Some(why);
    }
    // The values shown are read again for what changed.
    if std::mem::take(&mut ed.canvas.changed) || before != d.now.layout {
        acts.push(Act::Resample);
        ui.ctx().request_repaint();
    }
    let Some((at, _)) = board.cursor else { return acts };
    if ed.tool == Tool::Text && resp.clicked() && inside((at.x, at.y)) {
        let i = OnSheet::new(d, &ed.lay).add(BlockItem::Text {
            at: BRect::new(at.x, (at.y - 6.0).max(0.0), 30.0, 6.0),
            text: tr!("commands.actions.text").into(),
            draw: TextDraw::default(),
        });
        ed.canvas.edit_text = Some(i);
        ed.tool = Tool::Select;
    }
    // The Field and Logo tools place by a dragged box: a plain click says so.
    if !matches!(ed.tool, Tool::Field | Tool::Logo) {
        ed.canvas.box_from = None;
        return acts;
    }
    if resp.clicked() {
        ed.notice = Some(drag_a_box(ed.tool));
    }
    if resp.drag_started_by(egui::PointerButton::Primary) {
        // From where it was pressed, not from where it was seen to be a drag.
        let press = ui.input(|i| i.pointer.press_origin()).map(|p| ed.canvas.board.snap(v.place().to_mm(p), grid, false).0);
        ed.canvas.box_from = press.or(Some(at));
    }
    let Some(from) = ed.canvas.box_from else { return acts };
    let r = BRect::new(from.x.min(at.x), from.y.min(at.y), (at.x - from.x).abs().max(0.5), (at.y - from.y).abs().max(0.5));
    dashed_rect(&ui.painter_at(area), v.rect(&r), Stroke::new(ecad_widgets::tokens::line::SELECTED_PX, accent));
    if ui.input(|i| i.pointer.primary_released()) {
        ed.canvas.box_from = None;
        if r.w < 2.0 || r.h < 2.0 {
            ed.notice = Some(drag_a_box(ed.tool));
        } else if !inside((r.x, r.y)) || !inside((r.right(), r.top())) {
            ed.notice = Some(tr!("title_blocks.canvas.keep_it_inside_the_block_w", w = fmt(block.w).to_string(), h = fmt(block.h).to_string()));
        } else if ed.tool == Tool::Field {
            ed.canvas.field_menu = pointer.map(|p| (r, p));
        } else {
            ed.dxf = Some(DxfAsk { logo_at: Some(r), ..DxfAsk::default() });
        }
    }
    acts
}

fn fmt(v: f64) -> String {
    if v.fract() == 0.0 { format!("{v:.0}") } else { format!("{v:.1}") }
}

/// Drop palette row `row` with its top-left at `at` (mm).
fn drop_row(ed_state: &mut Editor, row: &fields::PaletteRow, at: (f64, f64), acts: &mut Vec<Act>) {
    match row.drops {
        Drops::ProjectField => ed_state.project_key = Some(String::new()),
        Drops::Logo => ed_state.tool = Tool::Logo,
        _ => {
            let Some(d) = ed_state.draft.as_mut() else { return };
            let items = row.items(at);
            if items.is_empty() {
                return;
            }
            d.step();
            let fitted = ed_state.lay.fitted(&d.now.layout);
            let all = &mut d.block_mut().items;
            let start = all.len();
            all.extend(items.into_iter().map(|i| fitted.stored(i, None)));
            d.selected = (start..d.block().items.len()).collect();
            // Its words are typed next.
            ed_state.canvas.edit_text = (row.drops == Drops::Notice).then_some(start);
            acts.push(Act::Resample);
        }
    }
}

/// What a Field or Logo click without a box says.
fn drag_a_box(tool: Tool) -> String {
    tr!("title_blocks.canvas.drag_a_box_where_it_goes", tool = tool.label().to_string()).to_string()
}
