// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! Grips: the squares on selected objects that are dragged to change them. An object on a locked layer has none, as nothing
//! can be dragged there.

use egui::{Pos2, Rect, Stroke, vec2};

use super::CadApp;
use super::theme::Tokens;
use super::xf::Xf;
use crate::own::doc::{Entity, EntityKind, Handle};
use crate::own::geom::Vec2;

/// Half the side of a grip, in points.
const SIZE: f32 = 5.0;
/// Only this many of the selected objects show grips.
const MOST: usize = 200;

/// A grip on the screen.
struct Shown {
    of: Handle,
    index: usize,
    rect: Rect,
}

/// The grips of the selected objects.
fn shown(app: &CadApp, xf: &Xf) -> Vec<Shown> {
    let Ok(st) = app.session.state() else { return Vec::new() };
    let limit = app.session.settings.gripobjlimit;
    if limit != 0 && u32::try_from(st.selection.len()).is_ok_and(|n| n > limit) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let locked = |e: &Entity| st.doc.layer(&e.common.layer).is_some_and(|l| l.locked);
    for e in st.selection.iter().take(MOST).filter_map(|h| st.doc.entity(*h)).filter(|e| st.shows(e) && !locked(e)) {
        let grips: Vec<Vec2> = e.kind.grips();
        let count = grips.len();
        out.extend(grips.into_iter().enumerate().map(|(index, g)| {
            let rect = grip_rect(&e.kind, count, index, xf.to_screen(g));
            Shown { of: e.handle, index, rect }
        }));
    }
    out
}

/// A grip in the middle of a polyline's segment is lower than one at a corner. They alternate, for as long as there are
/// segments; corners follow.
fn grip_rect(kind: &EntityKind, count: usize, index: usize, center: Pos2) -> Rect {
    let middle = matches!(kind, EntityKind::LwPolyline(p) if index % 2 == 1 && index / 2 < count.saturating_sub(p.vertices.len()));
    Rect::from_center_size(center, vec2(SIZE * 2.0, if middle { SIZE } else { SIZE * 2.0 }))
}

/// Draws the grips, with no command running or while grips are dragged. Hot ones go cold when that ends.
pub(super) fn draw(app: &mut CadApp, p: &egui::Painter, xf: &Xf, rect: Rect, pointer: Option<Pos2>) {
    let dragging = app.session.running.as_ref().is_some_and(|r| r.id == "grip");
    let idle = !app.session.prompting();
    if (!dragging && (app.canvas.grip_editing || !idle)) || app.session.selection().is_empty() {
        app.canvas.hot_grips.clear();
    }
    app.canvas.grip_editing = dragging;
    if !idle && !dragging {
        return;
    }
    let t = Tokens::get();
    for g in shown(app, xf).into_iter().filter(|g| rect.contains(g.rect.center())) {
        let fill = if app.canvas.hot_grips.contains(&(g.of, g.index)) {
            t.grip_hot
        } else if pointer.is_some_and(|at| g.rect.expand(2.0).contains(at)) {
            t.grip_warm
        } else {
            t.grip
        };
        p.rect_filled(g.rect, 0.0, fill);
        p.rect_stroke(g.rect, 0.0, Stroke::new(1.0, t.grip_outline), egui::StrokeKind::Middle);
    }
}

/// The grip at `at`.
pub(super) fn at(app: &CadApp, xf: &Xf, at: Pos2) -> Option<(Handle, usize)> {
    shown(app, xf).into_iter().find(|g| g.rect.expand(3.0).contains(at)).map(|g| (g.of, g.index))
}

/// A click on a grip with no command running: with Shift it becomes hot or cold; without, it is dragged, and the other
/// hot ones with it when it is one of them.
pub(super) fn click(app: &mut CadApp, grip: (Handle, usize), shift: bool) {
    // One whose object was hidden since is not seen, so it must not move along.
    let Ok(st) = app.session.state() else { return };
    let hot = &mut app.canvas.hot_grips;
    hot.retain(|(h, _)| st.doc.entity(*h).is_some_and(|e| st.shows(e)));
    let was_hot = hot.contains(&grip);
    if shift {
        if was_hot {
            hot.retain(|g| *g != grip);
        } else {
            hot.push(grip);
        }
        return;
    }
    if !was_hot {
        hot.clear();
    }
    hot.retain(|g| *g != grip);
    hot.insert(0, grip);
    let hot = hot.clone();
    if let Err(e) = app.session.start_grip_edit(&hot) {
        app.canvas.hot_grips.clear();
        app.session.echo(e.to_string());
    }
}
