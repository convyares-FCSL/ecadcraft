// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! What is drawn at the cursor: the crosshair, snap marks and the tracking paths. And where the cursor is, once snaps
//! and typed values have had their say.

use egui::{Color32, Pos2, Rect, Shape, Stroke, pos2, vec2};

use super::theme::{self, Tokens};
use super::xf::Xf;
use super::{CadApp, grip_values, i18n, typing};
use crate::own::geom::Vec2;
use crate::own::session::{Prompt, to_degrees};
use crate::own::snap::tracking::{DWELL, PathShape, Taken, Track};
use crate::own::snap::{Look, SnapHit, mode, osnap_all};

/// Half the size of a snap mark, in points.
const MARK: f32 = 5.5;

/// Tab going through the snaps under the cursor: where that began, and which one is shown. It ends when the cursor
/// leaves the place.
#[derive(Clone, Copy, Debug)]
pub(super) struct SnapCycle {
    anchor: Vec2,
    index: usize,
}

pub(super) fn draw_snap_mark(p: &egui::Painter, at: Pos2, hit: &SnapHit) {
    let t = Tokens::get();
    let s = MARK;
    let st = Stroke::new(2.0, t.snap);
    let line = |pts: &[(f32, f32)]| {
        p.line(pts.iter().map(|(x, y)| at + vec2(*x, *y) * s).collect(), st);
    };
    let square = || {
        p.rect_stroke(Rect::from_center_size(at, vec2(2.0 * s, 2.0 * s)), 0.0, st, egui::StrokeKind::Middle);
    };
    let cross = || {
        line(&[(-1.0, -1.0), (1.0, 1.0)]);
        line(&[(1.0, -1.0), (-1.0, 1.0)]);
    };
    match hit.mode {
        mode::END => square(),
        mode::MID => line(&[(0.0, -1.0), (1.0, 0.8), (-1.0, 0.8), (0.0, -1.0)]),
        mode::CEN | mode::GCEN => {
            p.circle_stroke(at, s, st);
        }
        mode::QUA => line(&[(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)]),
        mode::INT => cross(),
        mode::APP => {
            cross();
            square();
        }
        mode::PER => {
            line(&[(-1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]);
            line(&[(-1.0, 0.0), (0.0, 0.0), (0.0, 1.0)]);
        }
        mode::TAN => {
            p.circle_stroke(at, s * 0.8, st);
            line(&[(-1.0, -1.0), (1.0, -1.0)]);
        }
        mode::NOD => {
            p.circle_stroke(at, s, st);
            cross();
        }
        mode::INS => line(&[(-1.0, -1.0), (0.0, -1.0), (0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)]),
        _ => line(&[(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0), (-1.0, -1.0)]),
    }
    note(p, at + vec2(10.0, 10.0), i18n::t(hit.name));
}

/// A line of words at `at`.
fn note(p: &egui::Painter, at: Pos2, text: &str) {
    let t = Tokens::get();
    let words = p.layout_no_wrap(text.to_string(), theme::small(), t.tip_text);
    p.rect_filled(Rect::from_min_size(at, words.size() + vec2(8.0, 4.0)), 2.0, t.tip);
    p.galley(at + vec2(4.0, 2.0), words, t.tip_text);
}

/// The direction from one point to another in whole degrees, 0 to 359.
fn whole_degrees(from: Vec2, to: Vec2) -> i64 {
    (to_degrees(from.angle_to(to)).round() as i64).rem_euclid(360)
}

/// A length for people to read.
pub(super) fn distance(v: f64) -> String {
    let v = (v * 10_000.0).round() / 10_000.0;
    // No "-0".
    format!("{}", if v == 0.0 { 0.0 } else { v })
}

/// An angle in degrees for people to read.
pub(super) fn degrees(angle: f64) -> String {
    format!("{}°", (to_degrees(angle) * 10.0).round() / 10.0)
}

/// The points taken for tracking, the dotted paths the cursor is on, and what they are ("Endpoint: 5 < 90°"). `far` is how
/// far a path is drawn each way, on the page.
pub(super) fn draw_tracking(p: &egui::Painter, xf: &Xf, taken: &[Taken], track: Option<&Track>, far: f64) {
    let t = Tokens::get();
    let st = Stroke::new(1.0, t.snap);
    for a in taken {
        let c = xf.to_screen(a.at());
        if let Taken::Parallel { .. } = a {
            p.line_segment([c + vec2(-5.0, 3.0), c + vec2(-1.0, -5.0)], st);
            p.line_segment([c + vec2(1.0, 3.0), c + vec2(5.0, -5.0)], st);
        } else {
            p.line_segment([c + vec2(-4.0, 0.0), c + vec2(4.0, 0.0)], st);
            p.line_segment([c + vec2(0.0, -4.0), c + vec2(0.0, 4.0)], st);
        }
    }
    let Some(track) = track else { return };
    let mut words = Vec::new();
    for path in &track.paths {
        // Around the cursor only: where a path starts may be far off the screen.
        let pts: Vec<Pos2> = match path.shape {
            PathShape::Ray { origin, dir } => {
                let back = (track.point - origin).dot(dir).clamp(0.0, far);
                vec![xf.to_screen(track.point - dir * back), xf.to_screen(track.point + dir * far)]
            }
            PathShape::Line { dir, .. } => vec![xf.to_screen(track.point - dir * far), xf.to_screen(track.point + dir * far)],
            PathShape::Circle { center, radius, .. } => {
                let (middle, span) = (center.angle_to(track.point), (far / radius).min(std::f64::consts::PI));
                (0..=96).map(|i| xf.to_screen(Vec2::polar(center, radius, middle - span + span * f64::from(i) / 48.0))).collect()
            }
        };
        p.extend(Shape::dotted_line(&pts, t.snap, 6.0, 1.0));
        let (length, angle) = (distance(path.from.dist(track.point)), whole_degrees(path.from, track.point).to_string());
        words.push(i18n::fill("{name}: {distance} < {angle}°", &[("name", i18n::t(path.name)), ("distance", &length), ("angle", &angle)]));
    }
    words.extend(track.crossing.map(|c| i18n::t(c).to_string()));
    let at = xf.to_screen(track.point);
    if track.paths.len() > 1 || track.crossing.is_some() {
        p.line_segment([at + vec2(-4.0, -4.0), at + vec2(4.0, 4.0)], st);
        p.line_segment([at + vec2(4.0, -4.0), at + vec2(-4.0, 4.0)], st);
    }
    note(p, at + vec2(16.0, 18.0), &words.join(", "));
}

/// Puts the cursor at `raw` on the page, or where snaps, tracking and typed values hold it. `None`: the pointer is not on
/// the page.
pub(super) fn track(app: &mut CadApp, xf: &Xf, ctx: &egui::Context, raw: Option<Vec2>) {
    let Some(raw) = raw else {
        app.canvas.cursor = None;
        app.canvas.snap = None;
        app.canvas.track = None;
        app.session.cursor_deferred = None;
        return;
    };
    let (now, shift) = ctx.input(|i| (i.time, i.modifiers.shift));
    let to = app.session.move_cursor(raw, now, shift);
    if to.wait {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(DWELL / 4.0));
    }
    app.canvas.snap = to.snap;
    app.canvas.track = to.track;
    let mut at = to.point;
    if let Some(hit) = cycled_snap(app, raw, xf) {
        at = hit.point;
        app.canvas.snap = Some(hit);
        app.canvas.track = None;
    }
    // What was typed wins over a snap.
    if let Some(held) = typing::held(app, at) {
        at = held;
        app.canvas.snap = None;
        app.canvas.track = None;
    }
    if let Some(held) = grip_values::held(app, at) {
        at = held;
        app.canvas.snap = None;
        app.canvas.track = None;
    }
    app.canvas.cursor = Some(at);
    app.session.cursor = at;
    app.session.cursor_deferred = app.canvas.snap.and_then(|h| h.deferred);
}

/// The snap Tab has gone on to, if it has.
fn cycled_snap(app: &mut CadApp, raw: Vec2, xf: &Xf) -> Option<SnapHit> {
    let reach = app.session.settings.aperture / xf.scale;
    let tab = std::mem::take(&mut app.canvas.snap_tab);
    let prompt = app.session.current_prompt().filter(Prompt::asks_place).filter(|_| app.session.pending_window.is_none());
    let cycle = &mut app.canvas.snap_cycle;
    if prompt.is_none() || cycle.is_some_and(|c| c.anchor.dist(raw) > reach) {
        *cycle = None;
    }
    let prompt = prompt?;
    if tab {
        *cycle = Some(cycle.map_or(SnapCycle { anchor: raw, index: 1 }, |c| SnapCycle { index: c.index.wrapping_add(1), ..c }));
    }
    let index = (*cycle)?.index;
    let osmode = app.session.typed_snap().unwrap_or(app.session.settings.osmode);
    let look = Look { cursor: raw, aperture: reach, osmode, base: prompt.base, deferred: prompt.deferred };
    let hits = osnap_all(app.session.doc().ok()?, &look);
    hits.get(index % hits.len().max(1)).copied()
}

/// The crosshair at `at`: whole with no command running, without the pick box where a point is asked for, and the pick
/// box alone where a command asks for shapes.
pub(super) fn draw_crosshair(app: &CadApp, p: &egui::Painter, rect: Rect, at: Pos2, ink: Color32) {
    let st = Stroke::new(1.0, ink);
    let prompt = app.session.current_prompt();
    let picking = app.session.pending_window.is_none() && prompt.as_ref().is_none_or(Prompt::picks_objects);
    let only_box = picking && prompt.is_some();
    let half = (app.session.settings.pickbox * 1.5) as f32;
    let half = if half.is_finite() && half >= 1.0 { Some(half) } else { only_box.then_some(1.5) };
    let half = half.filter(|_| picking);
    if !only_box {
        let (len, gap) = ((rect.height() * 0.05).max(12.0), half.unwrap_or(0.0));
        for dir in [vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, 1.0), vec2(0.0, -1.0)] {
            p.line_segment([at + dir * gap, at + dir * len], st);
        }
    }
    if let Some(half) = half {
        p.rect_stroke(Rect::from_center_size(pos2(at.x, at.y), vec2(half, half) * 2.0), 0.0, st, egui::StrokeKind::Middle);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_and_angles_read_plainly() {
        assert_eq!([distance(12.5), distance(1.0 / 3.0), distance(-0.000_001)], ["12.5", "0.3333", "0"]);
        assert_eq!(degrees(Vec2::ZERO.angle_to(Vec2::new(0.0, -2.0))), "270°");
        assert_eq!(whole_degrees(Vec2::ZERO, Vec2::new(5.0, -0.001)), 0, "just under a whole turn is 0, not 360");
    }
}
