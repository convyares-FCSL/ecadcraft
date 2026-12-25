// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! What is drawn beside the cursor while a command asks for something: the prompt, the value boxes (`value_entry`) and
//! the list of options.

use egui::{Pos2, Rect, Shape, Stroke, pos2, vec2};

use super::cursor::{degrees, distance};
use super::theme::{self, Tokens};
use super::value_entry::{self, Entry, Format, Frame};
use super::{CadApp, i18n, typing};
use crate::own::geom::Vec2;

const PAD: f32 = 6.0;

/// Draws them at the pointer. `fields`: values are shown on the object already (`grip_values`), so only the prompt and
/// its options are.
pub(super) fn draw(app: &mut CadApp, p: &egui::Painter, pointer: Pos2, fields: bool) {
    app.cmd.option_rows.clear();
    // It stays where it is while the options are listed, so they can be reached.
    let at = match app.cmd.options {
        Some(_) => *app.cmd.options_at.get_or_insert(pointer),
        None => {
            app.cmd.options_at = None;
            pointer
        }
    };
    let Some(prompt) = app.session.current_prompt() else { return };
    let show_prompt = app.session.settings.dynprompt;
    let options = show_prompt && !prompt.keywords.is_empty();
    let message = if show_prompt { i18n::t(&prompt.message) } else { "" };
    let frame = typing::frame(app).filter(|_| !fields);
    let boxes = frame.zip(app.canvas.cursor).and_then(|(f, c)| {
        // An angle round the base has one box.
        if prompt.angle {
            let live = app.session.live_value(c).unwrap_or_default();
            return Some((false, vec![value_box("", &app.cmd.buffer, live, false, true)]));
        }
        let entry = value_entry::parse(&app.cmd.buffer, &f)?;
        Some((f.relative(), value_boxes(app, &f, &entry, c)))
    });
    let note = if let Some((relative, boxes)) = boxes {
        draw_boxes(p, at, message, relative, &boxes, options)
    } else if show_prompt {
        let typed = format!("{}{}", app.cmd.buffer, app.cmd.unfinished);
        let text = match (prompt.base, app.canvas.cursor) {
            _ if fields => message.to_string(),
            _ if !typed.is_empty() => format!("{message}: {typed}"),
            (Some(base), Some(c)) => format!("{message}   {}  <  {}", distance(base.dist(c)), degrees(base.angle_to(c))),
            (None, Some(c)) => format!("{message}   {}, {}", distance(c.x), distance(c.y)),
            (_, None) => message.to_string(),
        };
        let t = Tokens::get();
        let words = p.layout_no_wrap(text, theme::small(), t.text);
        let r = ground(p, at, words.size() + vec2(2.0 * PAD, 8.0), options);
        p.galley(r.min + vec2(PAD, 4.0), words, t.text);
        r
    } else {
        return;
    };
    list_options(app, p, note, pointer);
}

/// A value box: what is typed in it, or the cursor's own value.
struct ValueBox {
    label: &'static str,
    text: String,
    typed: bool,
    locked: bool,
    active: bool,
}

fn value_box(label: &'static str, typed: &str, live: String, locked: bool, active: bool) -> ValueBox {
    let text = if typed.is_empty() { live } else { typed.to_owned() };
    ValueBox { label, text, typed: !typed.is_empty(), locked, active }
}

/// X and Y, or distance and angle.
fn value_boxes(app: &CadApp, f: &Frame, e: &Entry<'_>, cursor: Vec2) -> Vec<ValueBox> {
    let (first, second) = f.live(e.format, cursor);
    let (labels, second) = match e.format {
        Format::Cartesian => (["X", "Y"], distance(second)),
        Format::Polar => (["", "<"], degrees(second)),
    };
    let in_first = !e.split || app.cmd.in_first();
    vec![
        value_box(labels[0], e.first, distance(first), e.first_locked().is_some(), in_first),
        value_box(labels[1], e.second, second, app.cmd.second_locked(), !in_first),
    ]
}

/// The prompt and the boxes in a row. `relative`: they are measured from the last point, which `@` says.
fn draw_boxes(p: &egui::Painter, at: Pos2, message: &str, relative: bool, boxes: &[ValueBox], options: bool) -> Rect {
    let t = Tokens::get();
    let font = theme::small();
    let words = |s: &str, color| p.layout_no_wrap(s.to_owned(), font.clone(), color);
    let laid: Vec<_> = boxes
        .iter()
        .map(|b| {
            let value = words(&b.text, if b.typed { t.text } else { t.text_faint });
            let w = (value.size().x + 10.0 + if b.locked { 10.0 } else { 0.0 }).max(48.0);
            (words(b.label, t.text_faint), value, w, b)
        })
        .collect();
    let (message, mark) = (words(message, t.text_dim), words(if relative { "@" } else { "" }, t.text_faint));
    let box_h = message.size().y + 6.0;
    let width: f32 = laid.iter().map(|(label, _, w, _)| PAD + label.size().x + 3.0 + w).sum();
    let r = ground(p, at, vec2(3.0 * PAD + message.size().x + mark.size().x + width, box_h + 2.0 * PAD - 2.0), options);
    let cy = r.center().y;
    let mut x = r.left() + PAD;
    for (g, gap) in [(message, PAD), (mark, 0.0)] {
        let size = g.size();
        p.galley(pos2(x, cy - size.y / 2.0), g, t.text_dim);
        x += size.x + gap;
    }
    for (label, value, w, b) in laid {
        x += PAD;
        let size = label.size();
        p.galley(pos2(x, cy - size.y / 2.0), label, t.text_faint);
        x += size.x + 3.0;
        field(p, Rect::from_min_size(pos2(x, cy - box_h / 2.0), vec2(w, box_h)), value, b.active, b.locked);
        x += w;
    }
    r
}

/// A box with a value in it: the active one has a text cursor, a locked one a padlock.
pub(super) fn field(p: &egui::Painter, r: Rect, value: std::sync::Arc<egui::Galley>, active: bool, locked: bool) {
    let t = Tokens::get();
    let (size, cy) = (value.size(), r.center().y);
    p.rect_filled(r, 2.0, t.field);
    let edge = if active { Stroke::new(1.5, t.accent) } else { Stroke::new(1.0, t.text_faint) };
    p.rect_stroke(r, 2.0, edge, egui::StrokeKind::Inside);
    p.galley(pos2(r.left() + 5.0, cy - size.y / 2.0), value, t.text);
    if active {
        let x = r.left() + PAD + size.x;
        p.line_segment([pos2(x, r.top() + 3.0), pos2(x, r.bottom() - 3.0)], Stroke::new(1.0, t.text));
    }
    if locked {
        let c = pos2(r.right() - 8.0, cy);
        p.rect_filled(Rect::from_center_size(c + vec2(0.0, 1.5), vec2(7.0, 5.0)), 1.0, t.accent);
        let shackle = [(-2.0, -1.0), (-2.0, -4.0), (2.0, -4.0), (2.0, -1.0)].map(|(x, y)| c + vec2(x, y));
        p.add(Shape::line(shackle.to_vec(), Stroke::new(1.2, t.accent)));
    }
}

/// The ground of the note beside the cursor. `options`: with the arrow that says Arrow Down lists options.
fn ground(p: &egui::Painter, at: Pos2, size: egui::Vec2, options: bool) -> Rect {
    const ARROW: f32 = 14.0;
    let t = Tokens::get();
    let r = Rect::from_min_size(at + vec2(18.0, -size.y - 14.0), size + vec2(if options { ARROW } else { 0.0 }, 0.0));
    p.rect_filled(r, 3.0, t.prompt);
    p.rect_stroke(r, 3.0, Stroke::new(1.0, t.prompt_border), egui::StrokeKind::Inside);
    if options {
        let c = pos2(r.right() - ARROW / 2.0 - 2.0, r.center().y + 1.0);
        let arrow = [(-4.0, -2.5), (4.0, -2.5), (0.0, 2.5)].map(|(x, y)| c + vec2(x, y));
        p.add(Shape::convex_polygon(arrow.to_vec(), t.text_dim, Stroke::NONE));
    }
    r
}

/// The list of options under the note, when it is open. Its rows are kept for clicks.
fn list_options(app: &mut CadApp, p: &egui::Painter, note: Rect, pointer: Pos2) {
    let Some(menu) = &mut app.cmd.options else { return };
    let t = Tokens::get();
    let words: Vec<_> = menu.keywords.iter().map(|k| p.layout_no_wrap(k.clone(), theme::small(), t.text)).collect();
    let row_h = words.iter().map(|g| g.size().y).fold(12.0, f32::max) + 6.0;
    let w = words.iter().map(|g| g.size().x).fold(60.0, f32::max) + 28.0;
    let list = Rect::from_min_size(pos2(note.left(), note.bottom() + 2.0), vec2(w, row_h * words.len() as f32 + 4.0));
    p.rect_filled(list, 3.0, t.prompt);
    p.rect_stroke(list, 3.0, Stroke::new(1.0, t.prompt_border), egui::StrokeKind::Inside);
    let row = |i: usize| Rect::from_min_size(list.min + vec2(2.0, 2.0 + row_h * i as f32), vec2(w - 4.0, row_h));
    if let Some(i) = (0..words.len()).find(|i| row(*i).contains(pointer)) {
        menu.index = i;
    }
    for (i, (g, option)) in words.into_iter().zip(&menu.keywords).enumerate() {
        let r = row(i);
        if i == menu.index {
            p.rect_filled(r, 2.0, t.prompt_row);
            p.circle_filled(pos2(r.left() + 9.0, r.center().y), 2.5, t.accent);
        }
        p.galley(pos2(r.left() + 20.0, r.center().y - g.size().y / 2.0), g, t.text);
        app.cmd.option_rows.push((r, option.clone()));
    }
}
