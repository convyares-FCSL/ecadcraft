//! The box in which the words of a text are typed, where the text stands on the page.
//!
//! # Semantics
//! - It is open while a command asks for the words of a text ([`crate::own::session::Session::writing`]), and holds what the
//!   text says now.
//! - Enter starts a new line. Ctrl+Enter, or a click beside the box, takes the words and ends the command; Esc leaves the
//!   text as it was.
//! - A text whose lines are broken at a width is typed at that width. The letters are the interface's, as high as the text
//!   is on the page but never too small to read.

use egui::{Align, Color32, FontId, Id, Key, Modifiers, Order, Pos2, Stroke, TextEdit, Vec2, pos2, vec2};

use super::theme::Colours;
use super::{CadApp, framework};
use crate::own::doc::{EntityKind, HAlign, LINE_STEP, Text, VAlign};
use crate::own::session::Input;

/// The box's name for tests and screen readers.
pub const ID: &str = "ecad.page.words";

/// The words being typed.
#[derive(Clone, Debug, Default)]
pub struct Words {
    pub typed: String,
    /// It has the keyboard: the click that opened it is over.
    asked: bool,
}

/// How high the interface's capital letters are, as a share of the font's size.
const CAP: f32 = 0.7;
/// Between the words and the edge of the box.
const PAD: f32 = 4.0;
/// The least width of a box for a text with no width of its own.
const LEAST: f32 = 120.0;

/// Shows the box, or puts it away when nothing asks for words any more.
pub(super) fn show(app: &mut CadApp, ctx: &egui::Context) {
    let Some(kind) = app.session.writing() else {
        app.canvas.words = None;
        return;
    };
    let (Some(text), Some(xf)) = (kind.text(), app.canvas.xf) else { return };
    let words = app.canvas.words.get_or_insert_with(|| Words { typed: text.value.clone(), asked: false });
    if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter)) {
        finish(app);
        return;
    }
    if framework::window_cancel_pending(ctx) || ctx.input(|i| i.key_pressed(Key::Escape)) {
        app.canvas.words = None;
        app.session.cancel();
        return;
    }
    let t = Colours::get();
    let cap = ((text.height * xf.scale) as f32).clamp(9.0, 60.0);
    let font = FontId::proportional(cap / CAP);
    let set = match &kind {
        EntityKind::Paragraph(p) => Some(((p.width * xf.scale) as f32).max(LEAST / 2.0)),
        _ => None,
    };
    let size = ctx.fonts_mut(|f| f.layout(words.typed.clone(), font.clone(), Color32::PLACEHOLDER, set.unwrap_or(f32::INFINITY)).size());
    let width = set.unwrap_or_else(|| (size.x + 2.0 * font.size).max(LEAST));
    let align = match text.halign {
        HAlign::Center | HAlign::Middle => Align::Center,
        HAlign::Right => Align::Max,
        _ => Align::Min,
    };
    let at = corner(text, xf.to_screen(text.justify_point()), vec2(width, size.y), cap, align);
    let id = Id::unique(ID);
    egui::Area::new(id.with("area")).order(Order::Middle).fixed_pos(at - Vec2::splat(PAD)).constrain_to(xf.rect).show(ctx, |ui| {
        // As wide as the words are now: the area would keep the width it had.
        ui.set_max_width(width + 2.0 * PAD + 2.0);
        let edge = Stroke::new(1.5, t.accent);
        egui::Frame::new().fill(t.field).stroke(edge).inner_margin(PAD).show(ui, |ui| {
            let edit = TextEdit::multiline(&mut words.typed).id(id).font(font).text_color(t.text).frame(egui::Frame::NONE);
            let r = ui.add(edit.margin(Vec2::ZERO).desired_width(width).desired_rows(1).align(egui::Align2([align, Align::Min])).lock_focus(true));
            // The click that opened the box takes the keyboard from it again as its button comes up.
            if !words.asked {
                r.request_focus();
                words.asked = ui.input(|i| !i.pointer.any_down() && !i.pointer.any_released());
            }
        });
    });
}

/// The top left corner of words `size` large that stand where `text` does, placed by its point `at`.
fn corner(text: &Text, at: Pos2, size: Vec2, cap: f32, align: Align) -> Pos2 {
    let x = match align {
        Align::Min => at.x,
        Align::Center => at.x - size.x / 2.0,
        Align::Max => at.x - size.x,
    };
    // The room above the capitals of the first line.
    let above = (LINE_STEP as f32 - 1.0) * cap / 2.0;
    let y = match (text.halign, text.valign) {
        (HAlign::Middle, _) | (_, VAlign::Middle) => at.y - size.y / 2.0,
        (_, VAlign::Baseline) => at.y - cap - above,
        (_, VAlign::Bottom) => at.y - size.y,
        (_, VAlign::Top) => at.y - above,
    };
    pos2(x, y)
}

/// Gives the command the words typed and ends it. `false`: no words are being typed.
pub(super) fn finish(app: &mut CadApp) -> bool {
    let Some(words) = app.canvas.words.take() else { return false };
    let was = app.session.writing().and_then(|k| k.text().map(|t| t.value.clone())).unwrap_or_default();
    if words.typed.trim_end() != was.trim_end() {
        app.give(Input::Text(words.typed.trim_end().to_string()));
    }
    // What is asked for next: more words, or another text.
    for _ in 0..2 {
        if app.session.prompting() {
            app.give(Input::Enter);
        }
    }
    true
}
