// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! What a frame of the drawing area shows, from the page up to the notes beside the cursor.

use egui::{Color32, Pos2, Rect, Shape, Stroke, vec2};

use super::beside::{self, Note};
use super::cursor::{draw_crosshair, draw_snap_mark, draw_tracking};
use super::draw::{self, Dragged, Highlight, Look, draw_drag_gpu, draw_highlight, draw_highlight_gpu, draw_list, draw_list_gpu};
use super::list::{ensure_list, preview};
use super::theme::Colours;
use super::xf::Xf;
use super::{CadApp, grid, grip_values, grips, i18n, pictures, state::CanvasState, typing, value_boxes};
use crate::own::doc::color::Rgb;
use crate::own::doc::{Drawing, Entity, EntityKind, entity_bounds};
use crate::own::geom::{Bounds2, Mat3, Vec2};
use crate::own::render::DisplayList;

use crate::own::session::{Drag, Mark, MarkShape, SelectKind, Session};

/// Where the pointer is.
pub(super) struct At {
    pub(super) pointer: Option<Pos2>,
    /// It is on the page, with nothing over it.
    pub(super) inside: bool,
    /// Where that is on the page, without snaps.
    pub(super) raw: Option<Vec2>,
}

pub(super) fn page(app: &mut CadApp, ui: &egui::Ui, xf: &Xf, at: &At) {
    let t = Colours::get();
    let p = &ui.painter_at(xf.rect);
    let bg = Rgb(t.sheet.r(), t.sheet.g(), t.sheet.b());
    p.rect_filled(xf.rect, 0.0, t.sheet);
    app.canvas.ground = Some(p.add(Shape::Noop));
    ensure_list(app, xf, ui.ctx());
    grid::draw_grid(app, p, xf);
    let lineweights = app.session.settings.lwdisplay;
    app.canvas.pictures.begin();
    if let Some(list) = &app.canvas.list {
        pictures::draw(&mut app.canvas.pictures, p, xf, &pictures::of(list), &Mat3::IDENTITY);
    }
    if app.canvas.gpu.is_some() {
        draw_list_gpu(&mut app.canvas, p, xf, bg, lineweights);
    } else if let Some(list) = &app.canvas.list {
        draw_list(p, xf, list, bg, lineweights);
    }
    highlights(app, p, xf, &t);
    p.extend(marks(&app.session.owner_overlay(), xf));
    grips::draw(app, p, xf, xf.rect, at.pointer);
    let dragged = commands_drawing(app, p, xf, bg);
    super::measured::draw(app, p, xf);
    selection_band(app, p, xf, at.raw, &t);

    let mut notes = Vec::new();
    if let Some(c) = app.canvas.cursor {
        notes.extend(app.session.says(c).map(|s| Note { text: s.text, refused: s.refused }));
        // A distance is read off its line.
        if app.session.measured_line(c).len() != 2 {
            notes.extend(super::measured::words(app).map(Note::new));
        }
        if let Some(hit) = app.canvas.snap {
            draw_snap_mark(p, xf.to_screen(hit.point), &hit);
            notes.push(Note::new(i18n::t(hit.name)));
        }
        let far = xf.world_bounds().height() * 4.0;
        notes.extend(draw_tracking(p, xf, &app.session.tracker.taken, app.canvas.track.as_ref(), (far, app.session.read_in().scale)).map(Note::new));
    }
    if app.session.prompting() || app.cmd.options.is_some() {
        typing::keyboard(app, ui.ctx());
    }
    let Some(pointer) = at.pointer.filter(|_| at.inside) else { return };
    // The computer's own pointer shows on the options list.
    if app.cmd.option_at(pointer).is_none() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::None);
        draw_crosshair(app, p, xf.rect, pointer, t.ink);
    }
    // A distance keeps its prompt and options beside its one field.
    let fields = grip_values::draw(app, p);
    let asks = !fields || app.session.current_prompt().is_some_and(|p| p.distance);
    value_boxes::draw(app, &beside::painter(ui.ctx(), xf.rect), pointer, &notes, &dragged, asks.then_some(fields));
}

/// How strongly the sheet covers an object the click takes out of the selection.
const LEAVING: f32 = 0.7;
/// How strong the wide band under the part of an object at the pointer is.
const BAND: f32 = 0.45;

/// The object under the pointer, or the part of it a click changes, and the selected ones.
fn highlights(app: &mut CadApp, p: &egui::Painter, xf: &Xf, t: &Colours) {
    let mut selected = app.session.selection();
    let leaves = app.session.leaves();
    selected.retain(|h| !leaves.contains(h));
    let (hover, cursor) = (app.canvas.hover, app.canvas.cursor);
    app.canvas.hover_part.update(&app.session, hover, cursor, xf.scale);
    let CanvasState { list: Some(list), list_gen, index, hover_part, gpu, highlight, .. } = &mut app.canvas else { return };
    if !leaves.is_empty() {
        // The sheet's own colour over it.
        draw_highlight(p, xf, list, &index.marks(*list_gen, list, &leaves), t.sheet.gamma_multiply(LEAVING), Look::SELECTED);
    }
    if let Some(part) = &hover_part.list {
        // A wide band as well: the dashed line alone is hard to see on part of an object.
        let all: Vec<usize> = (0..part.marks.len()).collect();
        draw_highlight(p, xf, part, &all, t.selection.gamma_multiply(BAND), Look { width: 6.0, dashed: false });
        draw_highlight(p, xf, part, &all, t.selection, Look::HOVERED);
    } else if let Some(h) = hover.filter(|h| !selected.contains(h)) {
        draw_highlight(p, xf, list, &index.marks(*list_gen, list, &[h]), t.selection, Look::HOVERED);
    }
    if selected.is_empty() {
        return;
    }
    if gpu.is_some() {
        let what = Highlight { handles: &selected, color: t.selection, look: Look::SELECTED };
        draw_highlight_gpu(highlight, p, xf, (list, *list_gen), &what, || index.marks(*list_gen, list, &selected));
    } else {
        draw_highlight(p, xf, list, &index.marks(*list_gen, list, &selected), t.selection, Look::SELECTED);
    }
}

/// What the running command is about to draw, or what it drags. Where that is on the screen, while the button holds it.
fn commands_drawing(app: &mut CadApp, p: &egui::Painter, xf: &Xf, bg: Rgb) -> Vec<Rect> {
    if !app.session.prompting() {
        return Vec::new();
    }
    // Where no click answers, what is about to be drawn stays in view while the pointer is off the page.
    let waits = || app.session.current_prompt().is_some_and(|p| !p.accept.point);
    let Some(c) = app.canvas.cursor.or_else(|| waits().then_some(app.session.cursor)) else { return Vec::new() };
    let Ok(st) = app.session.state() else { return Vec::new() };
    let held = app.session.current_prompt().is_some_and(|p| p.dragged);
    let mut dragged = Vec::new();
    let shapes = match app.canvas.gpu.and_then(|_| app.session.drag(c)) {
        Some((drag, others)) => {
            let copied = app.session.clipboard.as_deref().filter(|_| drag.clipboard).map(|clip| &clip.drawing);
            let transparency = app.session.settings.transparency_display;
            if held {
                dragged = places_of(&st.doc, &drag, xf);
            }
            draw_drag_gpu(&mut app.canvas, p, xf, &Dragged { doc: copied.unwrap_or(&st.doc), drag: &drag, bg, transparency });
            others
        }
        None => {
            if held && let Some((drag, _)) = app.session.drag(c) {
                dragged = places_of(&st.doc, &drag, xf);
            }
            app.session.preview(c)
        }
    };
    if held {
        shapes.iter().for_each(|e| dragged.extend(boxes_of(&st.doc, e, xf)));
    }
    let list: DisplayList = preview(&st.doc, &shapes, xf.scale);
    pictures::draw(&mut app.canvas.pictures, p, xf, &pictures::of(&list), &Mat3::IDENTITY);
    draw_list(p, xf, &list, bg, false);
    dragged
}

/// Where the shapes that follow the pointer are on the screen.
fn places_of(d: &Drawing, drag: &Drag, xf: &Xf) -> Vec<Rect> {
    let bounds = drag.handles.iter().filter_map(|h| d.entity(*h)).map(|e| entity_bounds(d, e, 0)).filter(|b| !b.is_empty());
    let corners = |b: Bounds2| [b.min, Vec2::new(b.max.x, b.min.y), b.max, Vec2::new(b.min.x, b.max.y)].map(|c| xf.to_screen(drag.matrix.apply(c)));
    bounds.map(|b| Rect::from_points(&corners(b))).collect()
}

/// The boxes `e` takes on the screen: a line's follow it, so what lies beside it is free.
fn boxes_of(d: &Drawing, e: &Entity, xf: &Xf) -> Vec<Rect> {
    /// The longest piece of a slanted line that gets one box.
    const PIECE: f32 = 24.0;
    let points: Vec<Pos2> = match &e.kind {
        EntityKind::Line(l) => vec![xf.to_screen(l.a.xy()), xf.to_screen(l.b.xy())],
        EntityKind::LwPolyline(l) => l.vertices.iter().map(|v| xf.to_screen(v.p)).collect(),
        _ => {
            let b = entity_bounds(d, e, 0);
            return if b.is_empty() { Vec::new() } else { vec![Rect::from_two_pos(xf.to_screen(b.min), xf.to_screen(b.max))] };
        }
    };
    let pieces = |w: &[Pos2]| {
        let (a, by) = (w[0], w[1] - w[0]);
        let n = (by.x.abs().min(by.y.abs()) / PIECE).ceil().clamp(1.0, 100.0) as usize;
        (0..n).map(move |i| Rect::from_two_pos(a + by * (i as f32 / n as f32), a + by * ((i + 1) as f32 / n as f32)))
    };
    points.windows(2).flat_map(pieces).collect()
}

/// The rectangle that selects: its first corner, and whether it also takes what it only touches. `to`: its other corner.
fn band(session: &Session, to: Vec2) -> Option<(Vec2, bool)> {
    if let Some(w) = session.pending_window {
        return Some((w.corner, to.x < w.corner.x));
    }
    let mode = session.select_mode.as_ref()?;
    let corner = *mode.points.first()?;
    match mode.kind {
        SelectKind::Window => Some((corner, false)),
        SelectKind::Crossing => Some((corner, true)),
        SelectKind::Box => Some((corner, to.x < corner.x)),
        SelectKind::Fence | SelectKind::Polygon | SelectKind::CrossingPolygon | SelectKind::Group => None,
    }
}

/// Drawn to where the closing click selects: a window clicked in empty space to the pointer itself, a typed one to the
/// cursor on its snap.
fn selection_band(app: &CadApp, p: &egui::Painter, xf: &Xf, raw: Option<Vec2>, t: &Colours) {
    let to = if app.session.pending_window.is_some() { raw } else { app.canvas.cursor };
    let Some((to, (corner, crossing))) = to.and_then(|to| Some((to, band(&app.session, to)?))) else { return };
    let r = Rect::from_two_pos(xf.to_screen(corner), xf.to_screen(to));
    p.rect_filled(r, 0.0, (if crossing { t.attached } else { t.selection }).gamma_multiply(draw::AREA));
    if crossing {
        p.extend(draw::dashed_rect(p.clip_rect(), r, Stroke::new(1.0, t.attached), 5.0, 3.0));
    } else {
        p.rect_stroke(r, 0.0, Stroke::new(1.0, t.selection), egui::StrokeKind::Middle);
    }
}

/// The marks the drawing's owner puts over it, each its own size on the screen at any zoom. Those out of sight are left
/// out.
fn marks(marks: &[Mark], xf: &Xf) -> Vec<Shape> {
    let shape = |m: &Mark| {
        let c = xf.to_screen(m.at);
        let r = m.size / 2.0;
        if !(c.x.is_finite() && c.y.is_finite()) || !xf.rect.expand(r + m.stroke).contains(c) {
            return None;
        }
        let color = Color32::from_rgb(m.color.0, m.color.1, m.color.2);
        let stroke = Stroke::new(m.stroke, color);
        Some(match m.shape {
            MarkShape::Ring => Shape::circle_stroke(c, r, stroke),
            MarkShape::Dot => Shape::circle_filled(c, r, color),
            MarkShape::Square => Shape::rect_stroke(Rect::from_center_size(c, vec2(m.size, m.size)), 0.0, stroke, egui::StrokeKind::Middle),
        })
    };
    marks.iter().filter_map(shape).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_drawn_leftwards_also_takes_what_it_touches() {
        let mut session = Session::new();
        session.begin_window(Vec2::new(5.0, 5.0));
        assert_eq!(band(&session, Vec2::new(9.0, 0.0)).map(|b| b.1), Some(false));
        assert_eq!(band(&session, Vec2::new(1.0, 9.0)).map(|b| b.1), Some(true));
    }

    #[test]
    fn marks_keep_their_size_and_those_out_of_sight_are_left_out() {
        let mark = |x: f64| Mark { at: Vec2::new(x, 0.0), shape: MarkShape::Ring, size: 10.0, stroke: 1.0, color: Rgb(1, 2, 3) };
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(400.0, 400.0));
        for scale in [1.0, 100.0] {
            let xf = Xf { rect, center: Vec2::ZERO, scale };
            let shown = marks(&[mark(0.0), mark(1e6), mark(f64::NAN)], &xf);
            assert_eq!(shown.len(), 1);
            assert!((shown[0].visual_bounding_rect().width() - 11.0).abs() < 1.1, "{:?}", shown[0]);
        }
    }
}
