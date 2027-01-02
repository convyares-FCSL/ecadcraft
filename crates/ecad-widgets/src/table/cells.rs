//! Drawing one cell from its [`Cell`]: set values look like fields, read values are grey text
//! (a go-to when they have a target), provisional values use the provisional look.

use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{Color32, Galley, Rect, Stroke, StrokeKind, Ui, pos2, vec2};
use std::sync::Arc;
use {crate::tokens::line, crate::tokens::radius, crate::tokens::space, crate::tokens::ui_type};

use crate::style::corner;
use crate::table::source::{Align, Cell, LaneCell};
use {crate::color, crate::fonts, crate::prim};

/// Distance between two link lanes.
pub const LANE_STEP: f32 = 8.0;

/// `text` on one line, cut with an ellipsis to `width`.
pub fn fitted(ui: &Ui, text: &str, style: crate::tokens::ui_type::TypeStyle, ink: Color32, width: f32) -> Arc<Galley> {
    let font_id = fonts::font(ui.ctx(), style);
    let mut job = LayoutJob::single_section(text.to_string(), TextFormat { font_id, color: ink, ..Default::default() });
    job.wrap = TextWrapping { max_width: width.max(0.0), max_rows: 1, break_anywhere: true, overflow_character: Some('\u{2026}') };
    ui.painter().layout_job(job)
}

/// Where a galley of `size` sits in `rect` (padded) for `align`, centred vertically.
pub(crate) fn place(rect: Rect, size: egui::Vec2, align: Align) -> egui::Pos2 {
    let y = rect.center().y - size.y / 2.0;
    match align {
        Align::Left => pos2(rect.left() + space::M, y),
        Align::Right => pos2(rect.right() - space::M - size.x, y),
        Align::Center => pos2(rect.center().x - size.x / 2.0, y),
    }
}

/// Paint plain text in a cell.
pub fn text(ui: &Ui, rect: Rect, t: &str, ink: Color32, align: Align) {
    let g = fitted(ui, t, ui_type::BODY, ink, rect.width() - 2.0 * space::M);
    ui.painter().galley(place(rect, g.size(), align), g, ink);
}

/// The field look of a set value that is not being edited (the field primitive's frame, without
/// an editor, so a table of thousands of rows registers no text editors).
pub fn input_draw(ui: &Ui, rect: Rect, t: &str, align: Align, focused: bool) {
    let s = crate::SHELL;
    let frame = input_frame(ui, rect, focused);
    let g = fitted(ui, t, ui_type::BODY, color(s.text), frame.width() - 2.0 * space::M);
    let at = place(frame.shrink2(vec2(space::XS, 0.0)), g.size(), align);
    ui.painter().galley(at, g, color(s.text));
}

/// The box that says a cell can be set, ringed when `focused`; where it is.
pub(crate) fn input_frame(ui: &Ui, rect: Rect, focused: bool) -> Rect {
    let s = crate::SHELL;
    let frame = rect.shrink2(vec2(space::XS, space::XXS));
    let stroke = if focused { Stroke::new(line::FOCUS_RING_PX, color(s.accent_text)) } else { Stroke::new(line::HAIRLINE_PX, color(s.line)) };
    ui.painter().rect(frame, corner(radius::FIELD), color(s.raised), stroke, StrokeKind::Inside);
    frame
}

/// A terminal's body width and its ring's radius, px.
const TERMINAL_W: f32 = 44.0;
const RING: f32 = 3.5;

/// A terminal of a strip in `rect`: the body (its label in bold, its level's number at its left), a
/// ring each side or, for PE, a green and yellow bar each side, and the rail above the strip's first
/// terminal and below its last. The levels of one position join into one block.
pub fn terminal(ui: &Ui, rect: Rect, t: &crate::table::TerminalCell) {
    let s = crate::SHELL;
    let p = ui.painter();
    let x = rect.center().x;
    // The strip runs as one column through its rows, from the rail above its first terminal to the
    // rail below its last; each position is a box in it with its label.
    let top = if t.first { rect.top() + space::S } else { rect.top() };
    let bottom = if t.last { rect.bottom() - space::S } else { rect.bottom() };
    let band = Rect::from_min_max(pos2(x - TERMINAL_W / 2.0, top), pos2(x + TERMINAL_W / 2.0, bottom));
    p.rect_filled(band, 0.0, color(s.bg));
    p.vline(band.left(), band.y_range(), Stroke::new(line::HAIRLINE_PX, color(s.line_strong)));
    p.vline(band.right(), band.y_range(), Stroke::new(line::HAIRLINE_PX, color(s.line_strong)));
    let rail = |y: f32| Rect::from_center_size(pos2(x, y), vec2(TERMINAL_W + 2.0 * space::L, space::XS));
    if t.first {
        p.rect_filled(rail(rect.top() + space::XS), corner(1.0), color(s.line_strong));
    }
    if t.last {
        p.rect_filled(rail(rect.bottom() - space::XS), corner(1.0), color(s.line_strong));
    }
    let c = rect.center().y;
    let boxed = Rect::from_center_size(pos2(x, c), vec2(TERMINAL_W - 2.0 * space::S, (rect.height() - space::M).max(space::L)));
    let edge = if t.faint { s.line } else { s.line_strong };
    p.rect(boxed, corner(radius::CHIP / 2.0), color(s.raised), Stroke::new(line::HAIRLINE_PX, color(edge)), StrokeKind::Inside);
    // A ring each side, or for PE a green and yellow bar each side.
    for side in [-1.0f32, 1.0] {
        let at = pos2(x + side * (TERMINAL_W / 2.0 + space::M), c);
        if let Some((a, b)) = t.pe {
            let bar = Rect::from_center_size(at, vec2(space::XS, rect.height() * 0.6));
            p.rect_filled(bar.with_max_y(bar.center().y), 0.0, color(a));
            p.rect_filled(bar.with_min_y(bar.center().y), 0.0, color(b));
        } else {
            p.circle_stroke(at, RING, Stroke::new(line::HAIRLINE_PX, color(if t.faint { s.text_3 } else { s.text_2 })));
        }
    }
    let ink = if t.faint { s.text_3 } else { s.text };
    let g = fitted(ui, &t.label, ui_type::BODY_EMPHASIS, color(ink), boxed.width() - space::XS);
    p.galley(pos2(x - g.size().x / 2.0, c - g.size().y / 2.0), g, color(ink));
    if let Some(level) = &t.level {
        let g = fitted(ui, level, ui_type::SMALL, color(s.text_3), rect.width() / 2.0 - TERMINAL_W / 2.0 - space::L);
        p.galley(pos2(band.left() - space::L - space::M - g.size().x, c - g.size().y / 2.0), g, color(s.text_3));
    }
}

/// Link lanes: a vertical line per lane through the rows it spans, a dot on the rows it joins.
pub fn lanes(ui: &Ui, rect: Rect, l: &LaneCell) {
    let ink = color(crate::SHELL.connect);
    let p = ui.painter();
    let stroke = Stroke::new(line::FOCUS_RING_PX, ink);
    for (i, lane) in l.lanes.iter().enumerate() {
        let Some(lane) = lane else { continue };
        let x = rect.left() + space::M + LANE_STEP * i as f32;
        let c = rect.center().y;
        if lane.up {
            p.line_segment([pos2(x, rect.top()), pos2(x, c)], stroke);
        }
        if lane.down {
            p.line_segment([pos2(x, c), pos2(x, rect.bottom())], stroke);
        }
        if lane.on {
            p.circle_filled(pos2(x, c), space::XS * 0.75, ink);
        }
    }
    if !l.text.is_empty() {
        let left = rect.left() + space::M + LANE_STEP * l.lanes.len() as f32;
        let r = Rect::from_min_max(pos2(left, rect.top()), rect.max);
        text(ui, r, &l.text, color(crate::SHELL.text_2), Align::Left);
    }
}

/// A meter in `rect`: a bar `bar_h` high filled to `value` (capped at 1, with an over-end in the
/// error tone above it), a tick at `mark`, the percent after it. The fill is the accent up to the
/// mark, the warning tone above it and the error tone above 1. Used by [`Cell::Meter`] and, larger,
/// by cards that compare a value with its limit.
pub fn meter(ui: &Ui, rect: Rect, value: f64, mark: f64, bar_h: f32) {
    let s = crate::SHELL;
    let p = ui.painter();
    let label = crate::table::source::percent_text(value, mark);
    let g = fitted(ui, &label, ui_type::SMALL, color(s.text_2), rect.width());
    let bar_w = (rect.width() - g.size().x - space::S).max(0.0);
    let bar = Rect::from_min_size(pos2(rect.left(), rect.center().y - bar_h / 2.0), vec2(bar_w, bar_h));
    p.rect_filled(bar, corner(bar_h / 2.0), color(s.line));
    let v = if value.is_finite() { value.max(0.0) } else { 0.0 };
    let tone = if v > 1.0 {
        s.error
    } else if v > mark {
        s.warning
    } else {
        s.accent
    };
    let fill = Rect::from_min_size(bar.min, vec2(bar.width() * v.min(1.0) as f32, bar_h));
    p.rect_filled(fill, corner(bar_h / 2.0), color(tone));
    if v > 1.0 {
        let cap = Rect::from_min_max(pos2(bar.right() - bar_h, bar.top()), bar.max);
        p.rect_filled(cap, corner(bar_h / 2.0), color(s.error));
    }
    if mark.is_finite() && (0.0..=1.0).contains(&mark) {
        let x = bar.left() + bar.width() * mark as f32;
        p.vline(x, bar.y_range().expand(space::XXS), Stroke::new(line::HAIRLINE_PX, color(s.text_2)));
    }
    p.galley(pos2(bar.right() + space::S, rect.center().y - g.size().y / 2.0), g, color(s.text_2));
}

/// The least width a tree row's text keeps: deeper levels stop indenting there.
const TREE_TEXT_MIN: f32 = 72.0;

/// Where a tree row's chevron starts.
fn tree_left(rect: Rect, depth: u16) -> f32 {
    let most = rect.right() - TREE_TEXT_MIN - crate::tokens::size::ICON;
    (rect.left() + space::M + crate::tokens::size::CHEVRON * f32::from(depth)).min(most.max(rect.left()))
}

/// The part of a tree row's cell its field takes, after the chevron.
pub(crate) fn tree_field(rect: Rect, depth: u16) -> Rect {
    rect.with_min_x(tree_left(rect, depth) + crate::tokens::size::ICON)
}

/// A tree row's indent and, when it folds (`open`), its chevron. Returns where the chevron is, and whether it was clicked.
fn chevron(ui: &mut Ui, rect: Rect, depth: u16, open: Option<bool>, id: egui::Id, ringed: bool) -> (Rect, bool) {
    let s = crate::SHELL;
    let left = tree_left(rect, depth);
    let chevron = Rect::from_min_size(
        pos2(left, rect.center().y - crate::tokens::size::ICON / 2.0),
        vec2(crate::tokens::size::ICON, crate::tokens::size::ICON),
    );
    let mut clicked = false;
    if let Some(open) = open {
        let r = ui.interact(chevron, id.with("tree"), egui::Sense::click());
        let name = if open { crate::i18n::t(ui.ctx(), "Fold") } else { crate::i18n::t(ui.ctx(), "Unfold") };
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        let icon = if open { crate::tokens::Icon::ChevronDown } else { crate::tokens::Icon::ChevronRight };
        crate::icons::paint(ui.painter(), chevron, icon, color(if r.hovered() || ringed { s.text } else { s.text_3 }));
        if ringed {
            let ring = chevron.expand(space::XXS);
            ui.painter().rect_stroke(ring, corner(radius::FIELD), Stroke::new(line::FOCUS_RING_PX, color(s.accent_text)), StrokeKind::Outside);
        }
        clicked = r.clicked();
    }
    (chevron, clicked)
}

/// `picture` in the middle of `rect`, whole and in its own shape, on the sheet's paper, so that a see-through one is
/// seen as it is printed.
pub fn paint_picture(ui: &Ui, rect: Rect, picture: &crate::table::Picture) {
    let [w, h] = picture.size.map(|v| v.max(1) as f32);
    let k = (rect.width() / w).min(rect.height() / h);
    let at = Rect::from_center_size(rect.center(), vec2(w * k, h * k));
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter().rect_filled(at, 0.0, color(ecad_model::palette::sheet::PAPER.sheet));
    ui.painter().image(picture.texture, at, whole, crate::style::NO_TINT);
}

/// What a click in a cell asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    /// The go-to of a read cell or a mark.
    Go,
    /// Button `i` of a [`Cell::Buttons`] cell, or colour `i` of a [`Cell::Swatches`] one.
    Button(usize),
}

/// Draw `cell` in `rect` of `ui` (the cell's own ui). Returns what was clicked in it, if anything.
pub fn draw(ui: &mut Ui, rect: Rect, cell: &Cell, align: Align, focused: bool) -> Option<Hit> {
    let id = ui.scope_id().with(("cell", rect.min.x as i32, rect.min.y as i32));
    draw_with_id(ui, rect, cell, align, focused, id)
}

/// Where the go-to mark of a cell stands: at its right.
pub(crate) fn go_mark(rect: Rect) -> Rect {
    let side = crate::tokens::size::ICON - 2.0;
    Rect::from_center_size(pos2(rect.right() - space::M - crate::tokens::size::ICON / 2.0, rect.center().y), vec2(side, side))
}

/// The go-to mark of a cell, which says the value takes you to where it is set. Whether it was clicked.
pub(crate) fn go_link(ui: &mut Ui, rect: Rect, id: egui::Id) -> bool {
    let s = crate::SHELL;
    let mark = go_mark(rect);
    let go = ui.interact(mark, id.with("go"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    crate::icons::paint(ui.painter(), mark, crate::tokens::Icon::GoTo, color(if go.hovered() { s.text } else { s.text_3 }));
    go.clicked()
}

/// [`draw`] with the id its controls take (the table's: from the row's key, so a control keeps its
/// id when rows scroll or move).
pub(crate) fn draw_with_id(ui: &mut Ui, rect: Rect, cell: &Cell, align: Align, focused: bool, id: egui::Id) -> Option<Hit> {
    let s = crate::SHELL;
    match cell {
        Cell::Text(t) => text(ui, rect, t, color(s.text), align),
        Cell::Number(v, unit) => text(ui, rect, &crate::table::source::number_text(*v, unit), color(s.text), Align::Right),
        Cell::Quantity { text: t, .. } => text(ui, rect, t, color(s.text), Align::Right),
        Cell::Input(t) => input_draw(ui, rect, t, align, focused),
        Cell::Read { text: t, go: false } => text(ui, rect, t, color(s.text_2), align),
        Cell::Read { text: t, go: true } => {
            if t.is_empty() {
                return None;
            }
            let room = rect.with_max_x(go_mark(rect).left() - space::XS);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(room.shrink2(vec2(space::M, 0.0))).layout(layout(align)));
            child.set_clip_rect(room.intersect(ui.clip_rect()));
            let value = prim::read_value(&mut child, t).clicked();
            // The mark is the same link; the value is the one a screen reader is told of.
            let go = go_link(ui, rect, id);
            return (value || go).then_some(Hit::Go);
        }
        Cell::Provisional(t) => {
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(space::M, 0.0))).layout(layout(align)));
            child.set_clip_rect(rect.intersect(ui.clip_rect()));
            prim::provisional(&mut child, t);
        }
        Cell::Badge(t, tone) => {
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(space::M, 0.0))).layout(layout(align)));
            let room = child.available_width();
            prim::label::badge_within(&mut child, t, *tone, room);
        }
        Cell::Mark { text: t, tone, tip } => {
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(space::M, 0.0))).layout(layout(align)));
            let badge = prim::badge(&mut child, t, *tone).rect;
            let go = ui.interact(badge, id.with("mark"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            go.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{t}: {tip}")));
            return go.on_hover_text(tip).clicked().then_some(Hit::Go);
        }
        Cell::Swatch(colours) => {
            let side = space::L;
            let mut x = rect.left() + space::M;
            for c in colours {
                let r = Rect::from_min_size(pos2(x, rect.center().y - side / 2.0), vec2(side, side));
                ui.painter().rect(r, corner(radius::CHIP / 2.0), color(*c), Stroke::new(line::HAIRLINE_PX, color(s.line_strong)), StrokeKind::Inside);
                x += side + space::XXS;
            }
        }
        Cell::Swatches(all) => return swatches(ui, rect, all, id),
        Cell::Colour(colours, code) => {
            // A short bar per colour (side by side), then the code.
            let (w, h) = (space::XL, space::XS + 1.0);
            let x = rect.left() + space::M;
            let bar = Rect::from_min_size(pos2(x, rect.center().y - h / 2.0), vec2(w, h));
            let n = colours.len().max(1) as f32;
            for (i, c) in colours.iter().enumerate() {
                let part = Rect::from_min_size(pos2(bar.left() + bar.width() * i as f32 / n, bar.top()), vec2(bar.width() / n, h));
                ui.painter().rect_filled(part, corner(1.0), color(*c));
            }
            if !colours.is_empty() {
                ui.painter().rect_stroke(bar, corner(1.0), Stroke::new(line::HAIRLINE_PX, color(s.line_strong)), StrokeKind::Inside);
            }
            let r = Rect::from_min_max(pos2(bar.right(), rect.top()), rect.max);
            text(ui, r, code, color(s.text), Align::Left);
        }
        Cell::Toggle(on) => {
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(space::M, 0.0))).layout(layout(align)));
            let mut v = *on;
            if crate::control::Toggle::new(&mut v, crate::i18n::t(ui.ctx(), "Toggle")).show(&mut child).changed() {
                return Some(Hit::Button(0));
            }
        }
        Cell::Check(on) => {
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(space::M, 0.0))).layout(layout(align)));
            let mut v = *on;
            // The box alone is drawn; its name for a screen reader is given here.
            let r = prim::Checkbox::new(&mut v, "").show(&mut child);
            let name = crate::i18n::t(ui.ctx(), "Tick").to_string();
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, *on, &name));
            if r.changed() {
                return Some(Hit::Button(0));
            }
        }
        Cell::Lanes(l) => lanes(ui, rect, l),
        Cell::Terminal(t) => terminal(ui, rect, t),
        Cell::Picture(p) => paint_picture(ui, rect.shrink2(vec2(space::S, space::XXS)), p),
        Cell::Tree { depth, open, text: t, set } => {
            let (mark, clicked) = chevron(ui, rect, *depth, *open, id, focused && !set);
            if *set {
                input_draw(ui, tree_field(rect, *depth), t, Align::Left, focused);
            } else {
                let x = mark.right() + space::XS;
                let g = fitted(ui, t, ui_type::BODY_EMPHASIS, color(s.text), (rect.right() - x - space::M).max(0.0));
                ui.painter().galley(pos2(x, rect.center().y - g.size().y / 2.0), g, color(s.text));
            }
            if clicked {
                return Some(Hit::Button(0));
            }
        }
        Cell::Meter { value, mark } => meter(ui, rect.shrink2(vec2(space::M, 0.0)), *value, *mark, space::XS),
        Cell::Buttons(names) => {
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(space::XS, 0.0))).layout(layout(align)));
            child.spacing_mut().item_spacing.x = space::XS;
            let mut hit = None;
            for (i, n) in names.iter().enumerate() {
                if child.add(prim::Button::new(n).small()).clicked() {
                    hit = Some(Hit::Button(i));
                }
            }
            return hit;
        }
        Cell::Help(name) => {
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(layout(Align::Center)));
            if child.add(prim::IconButton::new(crate::Icon::Help, name)).clicked() {
                return Some(Hit::Button(0));
            }
        }
        Cell::NotApplicable => text(ui, rect, ecad_model::objects::report::NOT_APPLICABLE, color(s.text_3), align),
        Cell::Empty => {}
    }
    None
}

/// The width of one of a row of swatches.
const SWATCH_W: f32 = 18.0;

/// The colours of a cell side by side: a ticked one whole with a ring round it, the rest faint. The one clicked.
fn swatches(ui: &mut Ui, rect: Rect, all: &[crate::table::Swatch], id: egui::Id) -> Option<Hit> {
    let s = crate::SHELL;
    let mut hit = None;
    let mut x = rect.left() + space::M;
    for (i, swatch) in all.iter().enumerate() {
        let at = Rect::from_min_size(pos2(x, rect.center().y - space::L / 2.0), vec2(SWATCH_W, space::L));
        x += SWATCH_W + space::S;
        if at.right() > rect.right() {
            break;
        }
        let r = ui.interact(at.expand(space::XXS), id.with(("swatch", i)), egui::Sense::click());
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, swatch.on, &swatch.name));
        let strength = if swatch.on || r.hovered() { 1.0 } else { FAINT };
        let n = swatch.colours.len().max(1) as f32;
        for (part, c) in swatch.colours.iter().enumerate() {
            let left = at.left() + at.width() * part as f32 / n;
            let bar = Rect::from_min_size(pos2(left, at.top()), vec2(at.width() / n, at.height()));
            ui.painter().rect_filled(bar, corner(1.0), color(*c).gamma_multiply(strength));
        }
        let (ring, width) = if swatch.on || r.has_focus() { (s.accent_text, line::FOCUS_RING_PX) } else { (s.line_strong, line::HAIRLINE_PX) };
        ui.painter().rect_stroke(at.expand(1.0), corner(radius::CHIP / 2.0), Stroke::new(width, color(ring)), StrokeKind::Outside);
        if r.on_hover_text(&swatch.name).clicked() {
            hit = Some(Hit::Button(i));
        }
    }
    hit
}

/// How strong a colour that is not ticked is drawn.
const FAINT: f32 = 0.25;

fn layout(align: Align) -> egui::Layout {
    match align {
        Align::Left => egui::Layout::left_to_right(egui::Align::Center),
        Align::Right => egui::Layout::right_to_left(egui::Align::Center),
        Align::Center => egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
    }
}
