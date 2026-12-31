//! The themes as a strip of pictures: one for each theme there is, drawn from the theme's own colours, with two buttons under
//! it that make it the light or the dark theme of the person.
//!
//! # Semantics
//! - The pictures come from [`Theme::all`]: a theme added to that list has its picture and its place here with no other change.
//! - A click on a picture draws the window in that theme and leaves the light and the dark theme as they are.
//! - Any theme can be the light one, the dark one or both.

use ecad_text_macros::tr;
use ecad_widgets::prim::{Button, author_id};
use ecad_widgets::table::strip;
use ecad_widgets::tokens::{Icon, line, radius, size, space, ui_type};
use ecad_widgets::{Theme, color, style::corner};
use eframe::egui::{self, Rect, Stroke, StrokeKind, Vec2, pos2, vec2};

use crate::shell::app::App;
use crate::shell::bar;
use crate::shell::theme::{Choice, name};

/// The stable id of a theme's picture is this and the theme's word; its two buttons add `.light` and `.dark`.
const THEMES: &str = "ecad.settings.themes.";

/// A picture, and its card round it with the name and the two buttons, px.
const PICTURE: Vec2 = vec2(194.0, 114.0);
const CARD: Vec2 = vec2(PICTURE.x + 2.0 * space::M, PICTURE.y + size::ROW_LIST + size::CONTROL + 2.0 * space::M);

/// The mark on the picture of the theme in use; the coil and the tag of the circuit on a picture's page, px.
const BADGE_H: f32 = 18.0;
const COIL: Vec2 = vec2(12.0, 12.0);
const TAG: Vec2 = vec2(12.0, 2.0);

/// Draw the strip.
pub(super) fn strip(t: &mut App, ui: &mut egui::Ui) {
    let shown = t.shell.state.theme_shown(t.computer_dark);
    let arrows = strip::Arrows { earlier: tr!("settings.look.earlier_themes"), later: tr!("settings.look.later_themes") };
    let (mut tried, mut made) = (None, None);
    strip::paged(ui, egui::Id::unique("ecad.settings.themes"), CARD.y, arrows, |ui| {
        // From the top of the strip, not in the middle of a row.
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing = vec2(space::M, 0.0);
            for theme in Theme::all() {
                let (rect, _) = ui.allocate_exact_size(CARD, egui::Sense::hover());
                let inner = egui::UiBuilder::new().id_salt(theme.word()).max_rect(rect.shrink(space::M));
                ui.scope_builder(inner.layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
                    frame(ui, rect, theme == shown);
                    if picture(ui, theme, theme == shown) {
                        tried = Some(theme);
                    }
                    title(ui, name(theme));
                    ui.horizontal(|ui| {
                        for dark in [false, true] {
                            if side(ui, theme, dark, t.shell.state.default_theme(dark) == theme) {
                                made = Some((theme, dark));
                            }
                        }
                    });
                });
                // What is laid out in a card ends inside it.
                ui.add_space(space::M);
            }
        });
    });
    if let Some(theme) = tried {
        t.shell.state.theme = Choice::One(theme);
    }
    if let Some((theme, dark)) = made {
        t.shell.state.make_default(theme, dark, t.computer_dark);
    }
}

/// The card's edge: the accent's while its theme is in use.
fn frame(ui: &egui::Ui, rect: Rect, in_use: bool) {
    let s = ecad_widgets::SHELL;
    let edge = if in_use { Stroke::new(line::FOCUS_RING_PX, color(s.accent)) } else { Stroke::new(line::HAIRLINE_PX, color(s.line)) };
    ui.painter().rect(rect, corner(radius::CARD), color(s.bg), edge, StrokeKind::Inside);
}

fn title(ui: &mut egui::Ui, words: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(PICTURE.x, size::ROW_LIST), egui::Sense::hover());
    bar::text_at(ui, r.left() + space::XXS, r.center().y, words, ui_type::BODY_EMPHASIS, color(ecad_widgets::SHELL.text));
}

/// The button that makes `theme` the person's light theme, or the dark one. Whether it was clicked.
fn side(ui: &mut egui::Ui, theme: Theme, dark: bool, on: bool) -> bool {
    let of = name(theme).to_string();
    let (words, tip, icon, id) = if dark {
        (tr!("settings.display.dark"), tr!("settings.look.make_dark", theme = of), Icon::Moon, "dark")
    } else {
        (tr!("settings.display.light"), tr!("settings.look.make_light", theme = of), Icon::Sun, "light")
    };
    let r = ui.add(Button::new(words).icon(icon).selected(on).width((PICTURE.x - space::M) / 2.0)).on_hover_text(&tip);
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &tip));
    author_id(&r, &format!("{THEMES}{}.{id}", theme.word()));
    r.clicked()
}

/// The window in small, in `theme`'s colours: its bars, a panel at each side and a page with a circuit. Whether it was clicked.
fn picture(ui: &mut egui::Ui, theme: Theme, in_use: bool) -> bool {
    let (r, response) = ui.allocate_exact_size(PICTURE, egui::Sense::click());
    let response = response.on_hover_text(tr!("settings.look.try", theme = name(theme).to_string()));
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, in_use, name(theme)));
    author_id(&response, &format!("{THEMES}{}", theme.word()));
    if !ui.is_rect_visible(r) {
        return response.clicked();
    }
    let of = theme.shell();
    let p = ui.painter();
    // A part of the window, from its place in the picture.
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(r.min + vec2(x, y), vec2(w, h));
    let block = |rect: Rect, c| p.rect_filled(rect, corner(2.0), color(c));
    p.rect_filled(r, corner(radius::CHIP), color(of.backdrop));
    let (w, h) = (r.width(), r.height());
    block(at(4.0, 3.0, w - 8.0, 8.0), of.panel);
    block(at(4.0, 13.0, w - 8.0, 16.0), of.panel);
    block(at(8.0, 16.0, 22.0, 10.0), of.accent);
    for i in 0..6 {
        block(at(37.0 + 18.0 * i as f32, 18.5, 12.0, 5.0), of.text_2);
    }
    let body = h - 32.0 - 13.0;
    block(at(4.0, 32.0, 34.0, body), of.panel);
    for (i, long) in [24.0, 18.0, 14.0, 24.0, 18.0, 14.0].into_iter().enumerate() {
        block(at(8.0, 37.0 + 9.0 * i as f32, long, 3.0), of.text_2);
    }
    block(at(w - 38.0, 32.0, 34.0, body), of.panel);
    for i in 0..5 {
        block(at(w - 34.0, 37.0 + 9.0 * i as f32, 26.0, 3.0), of.text_3);
    }
    block(at(4.0, h - 10.0, w - 8.0, 7.0), of.panel);
    page(p, at(44.0, 34.0, w - 88.0, body - 4.0), of);
    if in_use {
        let words = bar::text_width(ui, tr!("settings.look.in_use_now"), ui_type::SMALL);
        let badge = Rect::from_min_size(pos2(r.left() + space::S, r.bottom() - space::S - BADGE_H), vec2(words + 2.0 * space::S, BADGE_H));
        p.rect_filled(badge, corner(radius::BADGE), color(of.accent));
        bar::text_at(ui, badge.left() + space::S, badge.center().y, tr!("settings.look.in_use_now"), ui_type::SMALL, color(of.on_accent));
    }
    let s = ecad_widgets::SHELL;
    let edge = if response.has_focus() {
        Stroke::new(line::FOCUS_RING_PX, color(s.accent_text))
    } else {
        Stroke::new(line::HAIRLINE_PX, color(if response.hovered() { s.accent_text } else { s.line }))
    };
    p.rect_stroke(r, corner(radius::CHIP), edge, StrokeKind::Outside);
    response.clicked()
}

/// The theme's page with a contact, a coil and a tag on it.
fn page(p: &egui::Painter, r: Rect, of: &ecad_widgets::tokens::Shell) {
    let sheet = of.page;
    p.rect(r, 0.0, color(sheet.sheet), Stroke::new(line::HAIRLINE_PX, color(of.line_strong)), StrokeKind::Inside);
    let ink = Stroke::new(line::HAIRLINE_PX, color(sheet.ink));
    let (left, right, top, bottom) = (r.left() + 16.0, r.right() - 24.0, r.top() + 11.0, r.bottom() - 9.0);
    p.hline(left..=right, top, ink);
    p.hline(left - 6.0..=right + 12.0, bottom, ink);
    // The contact, open.
    p.vline(left, top..=top + 9.0, ink);
    p.line_segment([pos2(left - 5.0, top + 11.0), pos2(left, top + 20.0)], ink);
    p.vline(left, top + 20.0..=bottom, ink);
    // The coil.
    let coil = Rect::from_center_size(pos2(right, (top + bottom) / 2.0), COIL);
    p.vline(right, top..=coil.top(), ink);
    p.rect_stroke(coil, 0.0, ink, StrokeKind::Inside);
    p.vline(right, coil.bottom()..=bottom, ink);
    p.rect_filled(Rect::from_min_size(pos2(left + 5.0, coil.center().y - 1.0), TAG), 0.0, color(sheet.error));
}
