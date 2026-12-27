// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! Lengths and angles typed for the grip that is dragged. While one grip is stretched, what that changes shows as fields
//! on the object: a line's length and how much longer it gets, a circle's radius. What is typed goes into the active
//! field; Tab locks it and goes on to the next; locked values hold the grip, and Enter puts it there. Text that is no
//! value (an option such as `C` for Copy) goes to the command as typed.
//!
//! Each length is measured from an anchor that stays where it is: the line's other end, the corner next to it, the
//! circle's centre. One locked value holds the grip on a circle or a ray around its anchor, two where those cross.
//!
//! A prompt that asks for a distance from its base (a circle's radius) shows as one such field, and Enter sends the
//! number to the command.

use egui::{Pos2, Rect, Shape, Stroke, vec2};

use super::cursor::{degrees, distance};
use super::theme::{self, Tokens};
use super::{CadApp, typing, value_boxes};
use crate::own::doc::{EntityKind, Handle};
use crate::own::geom::Vec2;
use crate::own::session::{Input, parse_angle, parse_distance};

/// The fields of the dragged grip.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct GripValues {
    /// The grip they are for; another one starts anew.
    grip: Option<(Handle, usize)>,
    /// The base of the prompt they are for; another one starts anew.
    base: Option<Vec2>,
    active: usize,
    /// Locked fields, as typed.
    locked: Vec<(usize, String)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Measure {
    Length,
    /// How much longer.
    Longer,
    Angle,
    /// How far turned.
    Turned,
}

impl Measure {
    fn is_angle(self) -> bool {
        matches!(self, Measure::Angle | Measure::Turned)
    }
}

/// Something the dragged grip changes.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Dimension {
    measure: Measure,
    /// Where it is measured from; the drag leaves that alone.
    anchor: Vec2,
    /// The length or angle before the drag.
    before: f64,
    /// How long the thing drawn is for each unit of the drawing: lengths are typed and shown so.
    scale: f64,
}

/// Where a locked value leaves the grip.
#[derive(Clone, Copy, Debug)]
enum Locus {
    Circle(Vec2, f64),
    Ray(Vec2, Vec2),
}

impl Dimension {
    fn new(measure: Measure, anchor: Vec2, grip: Vec2) -> Self {
        let before = if measure.is_angle() { anchor.angle_to(grip) } else { anchor.dist(grip) };
        Dimension { measure, anchor, before, scale: 1.0 }
    }

    /// What it is with the grip at `p`.
    fn value(&self, p: Vec2) -> f64 {
        match self.measure {
            Measure::Length => self.anchor.dist(p),
            Measure::Longer => self.anchor.dist(p) - self.before,
            Measure::Angle => self.anchor.angle_to(p),
            Measure::Turned => half_turn(self.anchor.angle_to(p) - self.before),
        }
    }

    /// `None`: no length can be that.
    fn locus(&self, v: f64) -> Option<Locus> {
        let circle = |r: f64| (r.is_finite() && r > 1e-12).then_some(Locus::Circle(self.anchor, r));
        let ray = |a: f64| a.is_finite().then(|| Locus::Ray(self.anchor, Vec2::from_angle(a)));
        match self.measure {
            Measure::Length => circle(v),
            Measure::Longer => circle(self.before + v),
            Measure::Angle => ray(v),
            Measure::Turned => ray(self.before + v),
        }
    }

    fn parse(&self, text: &str) -> Option<f64> {
        if self.measure.is_angle() { parse_angle(text) } else { parse_distance(text).map(|d| d / self.scale) }
    }
}

/// `angle` between half a turn one way and half a turn the other.
fn half_turn(angle: f64) -> f64 {
    use std::f64::consts::{PI, TAU};
    let a = angle.rem_euclid(TAU);
    if a > PI { a - TAU } else { a }
}

impl Locus {
    fn nearest(self, p: Vec2) -> Vec2 {
        match self {
            Locus::Circle(c, r) => {
                let d = p - c;
                let l = d.len();
                c + if l > 1e-12 { d * (r / l) } else { Vec2::X * r }
            }
            Locus::Ray(o, dir) => o + dir * (p - o).dot(dir).max(0.0),
        }
    }

    fn crossings(self, other: Locus) -> Vec<Vec2> {
        match (self, other) {
            (Locus::Circle(c, r), Locus::Ray(o, d)) | (Locus::Ray(o, d), Locus::Circle(c, r)) => {
                let f = o - c;
                let b = f.dot(d);
                let under_root = b * b - (f.dot(f) - r * r);
                if under_root < 0.0 {
                    return Vec::new();
                }
                let s = under_root.sqrt();
                [-b - s, -b + s].into_iter().filter(|t| *t >= -1e-9).map(|t| o + d * t).collect()
            }
            (Locus::Circle(c1, r1), Locus::Circle(c2, r2)) => {
                let d = c2 - c1;
                let l = d.len();
                if l < 1e-12 || l > r1 + r2 + 1e-9 || l < (r1 - r2).abs() - 1e-9 {
                    return Vec::new();
                }
                let a = (r1 * r1 - r2 * r2 + l * l) / (2.0 * l);
                let h = (r1 * r1 - a * a).max(0.0).sqrt();
                let m = c1 + d * (a / l);
                let n = d.perp() * (h / l);
                vec![m + n, m - n]
            }
            (Locus::Ray(o1, d1), Locus::Ray(o2, d2)) => {
                let den = d1.cross(d2);
                if den.abs() < 1e-12 {
                    return Vec::new();
                }
                let w = o2 - o1;
                let (t, u) = (w.cross(d2) / den, w.cross(d1) / den);
                if t >= -1e-9 && u >= -1e-9 { vec![o1 + d1 * t] } else { Vec::new() }
            }
        }
    }
}

/// The first two things dragging grip `grip` of `kind` changes.
fn dimensions_of(kind: &EntityKind, grip: usize) -> Vec<Dimension> {
    let Some(g) = kind.grips().get(grip).copied() else { return Vec::new() };
    let mut anchors: Vec<Vec2> = Vec::new();
    match kind {
        // The middle grip moves the whole line.
        EntityKind::Line(l) => match grip {
            0 => anchors.push(l.b.xy()),
            2 => anchors.push(l.a.xy()),
            _ => {}
        },
        EntityKind::Circle(c) if grip > 0 => anchors.push(c.center.xy()),
        // A corner: the straight pieces on either side of it.
        EntityKind::LwPolyline(p) if grip.is_multiple_of(2) => {
            let n = p.vertices.len();
            let k = grip / 2;
            let straight = |i: &usize| p.vertices.get(*i).is_some_and(|v| v.bulge.abs() < 1e-12);
            let round = p.closed && n > 2;
            let before = if k > 0 { Some(k - 1) } else { round.then_some(n.saturating_sub(1)) };
            let after = if k + 1 < n { Some(k + 1) } else { round.then_some(0) };
            let ends = [before.filter(straight), after.filter(|_| straight(&k))];
            anchors.extend(ends.into_iter().flatten().filter_map(|i| p.vertices.get(i)).map(|v| v.p));
        }
        _ => {}
    }
    anchors.retain(|a| a.is_finite() && a.dist(g) > 1e-12);
    let each = |m: Measure| anchors.iter().map(move |a| Dimension::new(m, *a, g));
    let angles = anchors.first().into_iter().flat_map(|a| [Measure::Angle, Measure::Turned].map(|m| Dimension::new(m, *a, g)));
    each(Measure::Length).chain(each(Measure::Longer)).chain(angles).take(2).collect()
}

/// Where the `locked` values (field, value) leave the grip, with the cursor at `cursor`.
fn resolve(dims: &[Dimension], locked: &[(usize, f64)], cursor: Vec2) -> Vec2 {
    let loci: Vec<Locus> = locked.iter().filter_map(|(i, v)| dims.get(*i)?.locus(*v)).take(2).collect();
    match loci.as_slice() {
        [] => cursor,
        [a] => a.nearest(cursor),
        [a, b, ..] => {
            let crossings = a.crossings(*b).into_iter().filter(|p| p.is_finite());
            crossings.min_by(|p, q| p.dist(cursor).total_cmp(&q.dist(cursor))).unwrap_or_else(|| a.nearest(cursor))
        }
    }
}

/// The fields to show now. A new grip or prompt starts them anew.
fn fields(app: &mut CadApp) -> Vec<Dimension> {
    let prompt = app.session.current_prompt().filter(|_| typing::frame(app).is_some());
    let grip = prompt.as_ref().and_then(|p| p.grip);
    let base = prompt.filter(|p| p.distance).and_then(|p| p.base);
    let st = &mut app.canvas.grip_values;
    if st.grip != grip || st.base != base {
        *st = GripValues { grip, base, ..GripValues::default() };
    }
    let scale = app.session.read_in().scale;
    if let Some(b) = base {
        return vec![Dimension { measure: Measure::Length, anchor: b, before: 0.0, scale }];
    }
    let shape = grip.and_then(|(h, i)| Some((app.session.doc().ok()?.entity(h)?, i)));
    let dims = shape.map(|(e, i)| dimensions_of(&e.kind, i)).unwrap_or_default();
    let dims: Vec<_> = dims.into_iter().map(|d| Dimension { scale, ..d }).collect();
    if st.active >= dims.len() {
        st.active = 0;
    }
    dims
}

/// The values that hold the grip: the locked ones and what is typed in the active field.
fn values(app: &CadApp, dims: &[Dimension]) -> Vec<(usize, f64)> {
    let st = &app.canvas.grip_values;
    let typed = app.cmd.buffer.trim();
    let locked = st.locked.iter().filter(|(i, _)| *i != st.active || typed.is_empty()).map(|(i, t)| (*i, t.as_str()));
    locked.chain(Some((st.active, typed))).filter_map(|(i, t)| Some((i, dims.get(i)?.parse(t)?))).collect()
}

/// `p` with the values that hold the grip; `None` when none does.
pub(super) fn held(app: &mut CadApp, p: Vec2) -> Option<Vec2> {
    let dims = fields(app);
    let values = values(app, &dims);
    (!values.is_empty()).then(|| resolve(&dims, &values, p)).filter(|q| q.is_finite())
}

/// Tab: locks what is typed and goes on to the next field. `false`: there are no fields.
pub(super) fn tab(app: &mut CadApp) -> bool {
    let dims = fields(app);
    if dims.is_empty() {
        return false;
    }
    let st = &mut app.canvas.grip_values;
    let typed = app.cmd.buffer.trim().to_owned();
    if dims.get(st.active).and_then(|d| d.parse(&typed)).is_some() {
        st.locked.retain(|(i, _)| *i != st.active);
        st.locked.push((st.active, typed));
        app.cmd.buffer.clear();
    }
    st.active = (st.active + 1) % dims.len();
    true
}

/// Enter: puts the grip where the values say. `false`: there are none, so what is typed goes to the command.
pub(super) fn submit(app: &mut CadApp) -> bool {
    let dims = fields(app);
    let typed = app.cmd.buffer.trim();
    let st = &app.canvas.grip_values;
    if dims.is_empty() || (!typed.is_empty() && dims.get(st.active).and_then(|d| d.parse(typed)).is_none()) {
        return false;
    }
    // The command reads a distance itself, and refuses a radius of zero.
    if st.base.is_some() {
        if typed.is_empty()
            && let Some((_, locked)) = st.locked.first()
        {
            app.cmd.buffer = locked.clone();
        }
        app.canvas.grip_values = GripValues::default();
        return false;
    }
    let values = values(app, &dims);
    if values.is_empty() {
        return false;
    }
    let p = resolve(&dims, &values, app.canvas.cursor.unwrap_or(app.session.cursor));
    app.cmd.clear();
    app.canvas.grip_values = GripValues::default();
    app.give(Input::Point(p));
    true
}

/// Draws the fields; `false`: there are none.
pub(super) fn draw(app: &mut CadApp, p: &egui::Painter) -> bool {
    let dims = fields(app);
    let (Some(xf), Some(c)) = (app.canvas.xf, app.canvas.cursor) else { return false };
    let t = Tokens::get();
    let line = Stroke::new(1.0, t.text_dim);
    let st = &app.canvas.grip_values;
    let end = xf.to_screen(c);
    let mut lengths = 0.0;
    for (i, d) in dims.iter().enumerate() {
        let a = xf.to_screen(d.anchor);
        let active = i == st.active;
        let typed = Some(app.cmd.buffer.as_str()).filter(|b| active && !b.is_empty());
        let locked = st.locked.iter().find(|(j, _)| *j == i).map(|(_, s)| s.as_str());
        let given = typed.or(locked);
        let live = d.value(c);
        let live = match d.measure {
            // `degrees` goes round from 0 to 360; how far something turned has a sign.
            Measure::Turned if live < 0.0 => format!("-{}", degrees(-live)),
            m if m.is_angle() => degrees(live),
            _ => distance(live * d.scale),
        };
        let text = p.layout_no_wrap(given.map_or(live, str::to_owned), theme::small(), if given.is_some() { t.text } else { t.text_faint });
        let at = if d.measure.is_angle() {
            let turned = d.measure == Measure::Turned;
            let r = a.distance(end).clamp(24.0, 70.0) * if turned { 1.3 } else { 0.6 };
            // Up is down on the screen.
            let from = if turned { -d.before as f32 } else { 0.0 };
            let sweep = -half_turn(d.anchor.angle_to(c) + f64::from(from)) as f32;
            let arc: Vec<Pos2> = (0..=24).map(|k| a + egui::Vec2::angled(from + sweep * k as f32 / 24.0) * r).collect();
            p.add(Shape::line(arc, line));
            a + egui::Vec2::angled(from + sweep / 2.0) * (r + 24.0)
        } else {
            // Each length farther out than the one before.
            lengths += 1.0;
            let along = end - a;
            let away = if along.length() > 1e-3 { vec2(-along.y, along.x) / along.length() } else { vec2(0.0, -1.0) } * (24.0 * lengths);
            p.line_segment([a + away, end + away], line);
            for from in [a, end] {
                p.line_segment([from + away * 0.2, from + away * 1.1], Stroke::new(1.0, t.text_faint));
            }
            a + away + along * (0.25 + 0.25 * f32::min(lengths, 2.0))
        };
        let lock_w = if locked.is_some() { 11.0 } else { 0.0 };
        let r = Rect::from_center_size(at, vec2((text.size().x + 10.0 + lock_w).max(40.0), text.size().y + 6.0));
        value_boxes::field(p, r, text, active, locked.is_some());
    }
    !dims.is_empty()
}

#[cfg(test)]
mod tests {
    use super::super::testing::{Page, line_end};
    use super::*;

    #[test]
    fn locked_values_hold_the_grip() {
        let (o, g, c) = (Vec2::ZERO, Vec2::new(10.0, 0.0), Vec2::new(3.0, 4.0));
        let up = std::f64::consts::FRAC_PI_2;
        let d = [Dimension::new(Measure::Length, o, g), Dimension::new(Measure::Angle, o, g)];
        let is = |locked: &[(usize, f64)], p: Vec2| resolve(&d, locked, c).dist(p) < 1e-9;
        assert!(is(&[], c));
        assert!(is(&[(0, 20.0)], Vec2::new(12.0, 16.0)), "on the circle, towards the cursor");
        assert!(is(&[(1, up)], Vec2::new(0.0, 4.0)), "on the ray");
        assert!(is(&[(0, 20.0), (1, up)], Vec2::new(0.0, 20.0)));
        assert!(is(&[(0, -1.0)], c), "no length is negative");
        let two = [Dimension::new(Measure::Length, o, Vec2::X), Dimension::new(Measure::Length, g, Vec2::X)];
        let r = 5f64.hypot(5.0);
        let below = resolve(&two, &[(0, r), (1, r)], Vec2::new(5.0, -1.0));
        assert!(below.dist(Vec2::new(5.0, -5.0)) < 1e-9, "the crossing nearest the cursor: {below:?}");
    }

    #[test]
    fn a_typed_length_puts_the_grip_there_and_an_option_goes_to_the_command() {
        let mut page = Page::new();
        page.app.cmdline("line 0,0 10,0 ");
        let line = page.app.session.doc().unwrap().model.iter().next().unwrap().handle;
        page.app.session.start_grip_edit(&[(line, 2)]).unwrap();
        page.point_at(Vec2::new(30.0, 40.0));
        page.keys(&["2", "0", "Tab"]);
        assert_eq!(page.app.canvas.grip_values.locked, [(0, "20".to_owned())]);
        page.point_at(Vec2::new(40.0, 30.0));
        page.keys(&["Enter"]);
        assert!(line_end(&page.app).dist(Vec2::new(16.0, 12.0)) < 1e-6, "{:?}", line_end(&page.app));

        page.app.session.start_grip_edit(&[(line, 2)]).unwrap();
        page.keys(&["c", "Enter"]);
        assert!(page.app.session.prompting());
        page.click(Vec2::new(50.0, 50.0));
        assert_eq!(page.app.session.doc().unwrap().model.iter().count(), 2, "the copy was stretched");
    }

    #[test]
    fn a_typed_radius_is_the_radius_and_a_corner_asks_for_x_and_y() {
        let mut page = Page::new();
        page.app.cmdline("circle 0,0");
        page.point_at(Vec2::new(30.0, 40.0));
        assert_eq!(fields(&mut page.app).len(), 1, "a radius is one distance");
        page.keys(&["7", "Enter"]);
        let doc = page.app.session.doc().unwrap();
        assert!(doc.model.iter().any(|e| matches!(&e.kind, EntityKind::Circle(c) if (c.radius - 7.0).abs() < 1e-9)));
        page.app.cmdline("rectang 0,0");
        page.point_at(Vec2::new(30.0, 40.0));
        assert!(fields(&mut page.app).is_empty());
        page.keys(&["4", "0", "Tab"]);
        assert_eq!(page.app.cmd.buffer, "40,");
    }
}
