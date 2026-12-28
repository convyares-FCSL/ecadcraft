//! Choice cards: a radio group drawn as cards, each a title and one line under it.
//!
//! # Semantics
//! - [`choice_cards`] draws the cards side by side, or stacked when the width is less than
//!   [`CARD_MIN`] per card; [`choice_cards_stacked`] always stacks them (a panel whose layout
//!   stays the same at every width); the chosen card has the `line.selected` outline in `accent` and a
//!   filled radio dot (a shape as well as a colour).
//! - A click or Space chooses a card; Left/Up and Right/Down move to the next card and choose it
//!   (the radio-group pattern). Each card is a radio button named by its title and line, `checked`
//!   when chosen.
//! - Disabled with a reason (hover text), every card keeps its look but none can be chosen.
//!
//! Excluded: multi-choice and cards with more than one line.

use egui::{Key, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2};

use crate::prim::accessible;
use crate::style::corner;
use crate::tokens::{line, radius, space, ui_type};
use crate::{color, fonts};

/// The narrowest a card is before the cards stack, px.
pub const CARD_MIN: f32 = 180.0;
/// The radio dot's diameter, px.
const DOT: f32 = 14.0;

/// One card: its title and its line (together its accessible name), and its stable id (its author id).
#[derive(Clone, Copy, Debug)]
pub struct ChoiceCard<'a> {
    pub title: &'a str,
    pub line: &'a str,
    pub name: &'a str,
}

/// Draw `cards`; `chosen` is the chosen index. `disabled`: the reason none can be chosen. Returns
/// the index chosen this frame.
pub fn choice_cards(ui: &mut Ui, chosen: usize, cards: &[ChoiceCard<'_>], disabled: Option<&str>) -> Option<usize> {
    let n = cards.len().max(1);
    let side = ui.available_width() >= CARD_MIN * n as f32 + space::M * (n as f32 - 1.0);
    draw_cards(ui, chosen, cards, disabled, side)
}

/// [`choice_cards`], one above the other at every width.
pub fn choice_cards_stacked(ui: &mut Ui, chosen: usize, cards: &[ChoiceCard<'_>], disabled: Option<&str>) -> Option<usize> {
    draw_cards(ui, chosen, cards, disabled, false)
}

fn draw_cards(ui: &mut Ui, chosen: usize, cards: &[ChoiceCard<'_>], disabled: Option<&str>, side: bool) -> Option<usize> {
    let n = cards.len().max(1);
    let gap = space::M;
    let full = ui.available_width();
    let w = if side { (full - gap * (n as f32 - 1.0)) / n as f32 } else { full };
    let mut out = None;
    let mut responses = Vec::new();
    let mut draw = |ui: &mut Ui| {
        for (i, c) in cards.iter().enumerate() {
            let r = card(ui, w, c, i == chosen, disabled);
            // The cards answer the arrow keys themselves; egui's own arrow navigation would move
            // focus a second time.
            if r.has_focus() {
                let arrows = egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
                ui.memory_mut(|m| m.set_focus_lock_filter(r.id, arrows));
            }
            if r.clicked() && disabled.is_none() {
                out = Some(i);
            }
            responses.push(r);
        }
    };
    if side {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            draw(ui);
        });
    } else {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = gap;
            draw(ui);
        });
    }
    // Arrow keys move among the cards and choose.
    if disabled.is_none()
        && let Some(at) = responses.iter().position(Response::has_focus)
    {
        let (next, prev) = ui.input(|i| {
            (i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::ArrowDown), i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::ArrowUp))
        });
        let to = if next {
            Some((at + 1) % responses.len())
        } else if prev {
            Some((at + responses.len() - 1) % responses.len())
        } else {
            None
        };
        if let Some(to) = to {
            if let Some(r) = responses.get(to) {
                r.request_focus();
            }
            out = Some(to);
        }
        if ui.input(|i| i.key_pressed(Key::Space)) {
            out = Some(at);
        }
    }
    out.filter(|i| *i != chosen)
}

fn card(ui: &mut Ui, w: f32, c: &ChoiceCard<'_>, on: bool, disabled: Option<&str>) -> Response {
    let s = crate::SHELL;
    let title = ui.painter().layout(c.title.to_string(), fonts::font(ui.ctx(), ui_type::BODY_EMPHASIS), color(s.text), w - DOT - 3.0 * space::M);
    let sub = ui.painter().layout(c.line.to_string(), fonts::font(ui.ctx(), ui_type::CAPTION), color(s.text_2), w - DOT - 3.0 * space::M);
    let h = space::M + title.size().y + space::XS + sub.size().y + space::M;
    let sense = if disabled.is_some() { Sense::hover() } else { Sense::click() };
    let (rect, r) = ui.allocate_exact_size(vec2(w, h), sense);
    let enabled = disabled.is_none();
    let words = format!("{}: {}", c.title, c.line);
    accessible(&r, || WidgetInfo::selected(Role::RadioButton, enabled, on, &words), disabled);
    crate::prim::author_id(&r, c.name);
    let r = match disabled {
        Some(why) => r.on_hover_text(why),
        None => r,
    };
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let (edge, width) = if on { (s.accent, line::SELECTED_PX) } else { (s.line, line::HAIRLINE_PX) };
        p.rect(rect, corner(radius::CARD), color(s.raised), Stroke::new(width, color(edge)), StrokeKind::Inside);
        if enabled && r.has_focus() {
            p.rect_stroke(
                rect.expand(line::FOCUS_RING_PX),
                corner(radius::CARD),
                Stroke::new(line::FOCUS_RING_PX, color(s.accent_text)),
                StrokeKind::Outside,
            );
        }
        let dot = Rect::from_min_size(pos2(rect.left() + space::M, rect.top() + space::M), vec2(DOT, DOT));
        let ring = if on { s.accent } else { s.line_strong };
        p.circle(dot.center(), DOT / 2.0 - line::HAIRLINE_PX, color(s.raised), Stroke::new(line::HAIRLINE_PX, color(ring)));
        if on {
            p.circle_filled(dot.center(), DOT / 4.0, color(if enabled { s.accent } else { s.text_3 }));
        }
        let x = dot.right() + space::M;
        let ty = rect.top() + space::M;
        let sub_y = ty + title.size().y + space::XS;
        p.galley(pos2(x, ty), title, color(if enabled { s.text } else { s.text_2 }));
        p.galley(pos2(x, sub_y), sub, color(s.text_2));
    }
    r
}
