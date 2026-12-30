// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! What is drawn beside the cursor while a command asks for something: the prompt, the value boxes (`value_entry`) and
//! the list of options. `beside` says where it goes.

use std::sync::Arc;

use egui::{Galley, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};

use super::beside::{self, Note};
use super::cursor::{degrees, distance};
use super::theme::{self, Colours};
use super::value_entry::{self, Entry, Format, Frame};
use super::{CadApp, i18n, typing};
use crate::own::geom;

const PAD: f32 = 6.0;

/// Draws them at the pointer, with the `notes` under it. While shapes are dragged, only their distance and angle, clear of `dragged`,
/// where the shapes and what is joined to them are. `asked`: what the command asks is shown, and whether its values are
/// shown on the object already (`grip_values`), so that only the prompt and its options are.
pub(super) fn draw(app: &mut CadApp, p: &egui::Painter, pointer: Pos2, notes: &[Note], dragged: &[Rect], asked: Option<bool>) {
    app.cmd.option_rows.clear();
    // It stays where it is while the options are listed, so they can be reached, and nothing else shows there.
    let (at, notes) = match app.cmd.options {
        Some(_) => (*app.cmd.options_at.get_or_insert(pointer), &[][..]),
        None => {
            app.cmd.options_at = None;
            (pointer, notes)
        }
    };
    let asked = asked.and_then(|fields| ask(app, p, fields));
    let list = list_size(app, p).filter(|_| asked.is_some());
    let size = asked.as_ref().map(|a| {
        let size = a.size();
        list.map_or(size, |l| vec2(size.x.max(l.x), size.y + LIST_GAP + l.y))
    });
    let Some(asked) = asked else {
        beside::lay_out(p, at, None, notes);
        return;
    };
    let r = if app.session.current_prompt().is_some_and(|p| p.dragged) {
        let mut taken = beside::lay_out(p, at, None, notes).1;
        taken.extend(dragged);
        Some(beside::clear_of(p.clip_rect(), at, asked.size(), &taken))
    } else {
        beside::lay_out(p, at, size, notes).0
    };
    let Some(r) = r else { return };
    let note = Rect::from_min_size(r.min, asked.size());
    asked.paint(p, note);
    list_options(app, p, note, pointer);
}

/// What the note above the pointer holds.
enum Content {
    Words(Arc<Galley>),
    Boxes { message: Arc<Galley>, mark: Arc<Galley>, boxes: Vec<LaidBox> },
}

/// A value box with its words laid out, and how wide it is.
struct LaidBox {
    label: Arc<Galley>,
    value: Arc<Galley>,
    width: f32,
    locked: bool,
    active: bool,
}

/// The note above the pointer. `options`: with the arrow that says Arrow Down lists options.
struct Asked {
    content: Content,
    options: bool,
}

/// What the running command asks, laid out; `None` when nothing is shown.
fn ask(app: &CadApp, p: &egui::Painter, fields: bool) -> Option<Asked> {
    let prompt = app.session.current_prompt()?;
    let show_prompt = app.session.settings.dynprompt;
    let options = show_prompt && !prompt.keywords.is_empty();
    let message = if show_prompt && !prompt.dragged { i18n::t(&prompt.message) } else { "" };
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
    let content = if let Some((relative, boxes)) = boxes {
        lay_boxes(p, message, relative && !prompt.dragged, &boxes)
    } else if show_prompt {
        let typed = format!("{}{}", app.cmd.buffer, app.cmd.unfinished);
        let real = |v: f64| distance(v * app.session.read_in().scale);
        let text = match (prompt.base, app.canvas.cursor) {
            _ if fields => message.to_string(),
            _ if !typed.is_empty() => format!("{message}: {typed}"),
            (Some(base), Some(c)) => format!("{message}   {}  <  {}", real(base.dist(c)), degrees(base.angle_to(c))),
            (None, Some(c)) => {
                let at = app.session.typed_from().to_typed(c);
                format!("{message}   {}, {}", distance(at.x), distance(at.y))
            }
            (_, None) => message.to_string(),
        };
        Content::Words(p.layout_no_wrap(text, theme::small(), Colours::get().text))
    } else {
        return None;
    };
    Some(Asked { content, options })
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
fn value_boxes(app: &CadApp, f: &Frame, e: &Entry<'_>, cursor: geom::Vec2) -> Vec<ValueBox> {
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
fn lay_boxes(p: &egui::Painter, message: &str, relative: bool, boxes: &[ValueBox]) -> Content {
    let t = Colours::get();
    let font = theme::small();
    let words = |s: &str, color| p.layout_no_wrap(s.to_owned(), font.clone(), color);
    let lay = |b: &ValueBox| {
        let value = words(&b.text, if b.typed { t.text } else { t.text_3 });
        let width = (value.size().x + 10.0 + if b.locked { 10.0 } else { 0.0 }).max(48.0);
        LaidBox { label: words(b.label, t.text_3), value, width, locked: b.locked, active: b.active }
    };
    Content::Boxes {
        message: words(message, t.text_2),
        mark: words(if relative { "@" } else { "" }, t.text_3),
        boxes: boxes.iter().map(lay).collect(),
    }
}

/// How high a value box is beside a prompt that high.
fn box_height(message: &Galley) -> f32 {
    message.size().y + 6.0
}

impl Asked {
    /// The width of the arrow.
    const ARROW: f32 = 14.0;

    fn size(&self) -> Vec2 {
        let arrow = vec2(if self.options { Self::ARROW } else { 0.0 }, 0.0);
        arrow
            + match &self.content {
                Content::Words(words) => words.size() + vec2(2.0 * PAD, 8.0),
                Content::Boxes { message, mark, boxes } => {
                    let width: f32 = boxes.iter().map(|b| PAD + b.label.size().x + 3.0 + b.width).sum();
                    let words = if message.text().is_empty() { 0.0 } else { PAD + message.size().x };
                    vec2(2.0 * PAD + words + mark.size().x + width, box_height(message) + 2.0 * PAD - 2.0)
                }
            }
    }

    fn paint(self, p: &egui::Painter, r: Rect) {
        let t = Colours::get();
        p.rect_filled(r, 3.0, t.ground);
        p.rect_stroke(r, 3.0, Stroke::new(1.0, t.edge), egui::StrokeKind::Inside);
        if self.options {
            let c = pos2(r.right() - Self::ARROW / 2.0 - 2.0, r.center().y + 1.0);
            let arrow = [(-4.0, -2.5), (4.0, -2.5), (0.0, 2.5)].map(|(x, y)| c + vec2(x, y));
            p.add(Shape::convex_polygon(arrow.to_vec(), t.text_2, Stroke::NONE));
        }
        let (message, mark, boxes) = match self.content {
            Content::Words(words) => {
                p.galley(r.min + vec2(PAD, 4.0), words, t.text);
                return;
            }
            Content::Boxes { message, mark, boxes } => (message, mark, boxes),
        };
        let (cy, box_h) = (r.center().y, box_height(&message));
        let mut x = r.left() + PAD;
        for (g, gap) in [(message, PAD), (mark, 0.0)].into_iter().filter(|(g, _)| !g.text().is_empty()) {
            let size = g.size();
            p.galley(pos2(x, cy - size.y / 2.0), g, t.text_2);
            x += size.x + gap;
        }
        for b in boxes {
            x += PAD;
            let size = b.label.size();
            p.galley(pos2(x, cy - size.y / 2.0), b.label, t.text_3);
            x += size.x + 3.0;
            field(p, Rect::from_min_size(pos2(x, cy - box_h / 2.0), vec2(b.width, box_h)), b.value, b.active, b.locked);
            x += b.width;
        }
    }
}

/// A box with a value in it: the active one has a text cursor, a locked one a padlock.
pub(super) fn field(p: &egui::Painter, r: Rect, value: Arc<Galley>, active: bool, locked: bool) {
    let t = Colours::get();
    let (size, cy) = (value.size(), r.center().y);
    p.rect_filled(r, 2.0, t.field);
    let edge = if active { Stroke::new(1.5, t.accent) } else { Stroke::new(1.0, t.text_3) };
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

/// Between the note and the list of options under it.
const LIST_GAP: f32 = 2.0;

/// The words of the options listed, and how high a row is.
fn option_words(app: &CadApp, p: &egui::Painter) -> Option<(Vec<Arc<Galley>>, f32)> {
    let ink = Colours::get().text;
    let prompt = app.session.current_prompt()?;
    let options = &app.cmd.options.as_ref()?.keywords;
    let words: Vec<_> = options.iter().map(|k| p.layout_no_wrap(prompt.name_of(k).to_string(), theme::small(), ink)).collect();
    let row = words.iter().map(|g| g.size().y).fold(12.0, f32::max) + 6.0;
    Some((words, row))
}

/// How big the list of options is, when it is open.
fn list_size(app: &CadApp, p: &egui::Painter) -> Option<Vec2> {
    let (words, row) = option_words(app, p)?;
    Some(vec2(words.iter().map(|g| g.size().x).fold(60.0, f32::max) + 28.0, row * words.len() as f32 + 4.0))
}

/// The list of options under the note, when it is open. Its rows are kept for clicks.
fn list_options(app: &mut CadApp, p: &egui::Painter, note: Rect, pointer: Pos2) {
    let (Some(size), Some((words, row_h))) = (list_size(app, p), option_words(app, p)) else { return };
    let Some(menu) = &mut app.cmd.options else { return };
    let t = Colours::get();
    let list = Rect::from_min_size(pos2(note.left(), note.bottom() + LIST_GAP), size);
    p.rect_filled(list, 3.0, t.ground);
    p.rect_stroke(list, 3.0, Stroke::new(1.0, t.edge), egui::StrokeKind::Inside);
    let row = |i: usize| Rect::from_min_size(list.min + vec2(2.0, 2.0 + row_h * i as f32), vec2(size.x - 4.0, row_h));
    if let Some(i) = (0..words.len()).find(|i| row(*i).contains(pointer)) {
        menu.index = i;
    }
    for (i, (g, option)) in words.into_iter().zip(&menu.keywords).enumerate() {
        let r = row(i);
        if i == menu.index {
            p.rect_filled(r, 2.0, t.chosen);
            p.circle_filled(pos2(r.left() + 9.0, r.center().y), 2.5, t.accent);
        }
        p.galley(pos2(r.left() + 20.0, r.center().y - g.size().y / 2.0), g, t.text);
        app.cmd.option_rows.push((r, option.clone()));
    }
}
