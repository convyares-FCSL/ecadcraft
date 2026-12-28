//! The status mark: a small shape that carries a state beside its colour, so a state never
//! reads by colour alone (the agent icon, its popup heading and the Agent panel's pill).
//!
//! # Semantics
//! - [`Mark`] names the shape; [`paint`] draws it centred on a point, [`size::STATUS_MARK`]
//!   across, in the colour given; [`mark`] allocates one and gives it an accessible name.
//! - [`paint_pulsing`] draws a dot in a ring whose dot grows and shrinks with a phase from
//!   [`pulse`] (at work, right now). The caller decides whether it pulses: with reduced motion it
//!   passes [`STEADY`], so the mark stands still. Only the dot's size changes, never the colour, so
//!   the mark keeps its contrast at every phase.

use egui::{Color32, Painter, Pos2, Response, Role, Sense, Shape, Stroke, Ui, WidgetInfo, pos2, vec2};

use crate::color;
use crate::prim::accessible;
use crate::tokens::{line, size};
use ecad_model::palette::Color;

/// The shape of a status mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// A slash: something is off.
    Slash,
    /// A hollow ring: ready, nothing going on.
    Ring,
    /// A filled dot: present, quiet.
    Dot,
    /// A filled dot inside a ring: at work.
    DotInRing,
    /// Three small dots: waiting.
    Dots,
    /// Two upright bars: paused.
    Bars,
    /// A triangle with `!`: stopped by a fault.
    Alert,
}

/// The marks' names, in the order of [`Mark::ALL`].
const NAMES: [&str; 7] = ["slash", "ring", "dot", "dot in a ring", "three dots", "two bars", "triangle"];

impl Mark {
    pub const ALL: [Mark; 7] = [Mark::Slash, Mark::Ring, Mark::Dot, Mark::DotInRing, Mark::Dots, Mark::Bars, Mark::Alert];

    /// A readable name ("ring"), the mark's accessible description, in English (looked up where
    /// it is said).
    pub fn name(self) -> &'static str {
        let at = Mark::ALL.iter().position(|m| *m == self).unwrap_or(0);
        NAMES.get(at).copied().unwrap_or("")
    }
}

/// The phase a mark stands still at.
pub const STEADY: f32 = 0.5;
/// How long one pulse takes, in seconds.
pub const PULSE_PERIOD: f64 = 1.2;

/// The pulse's phase at `time` (seconds, the frame's clock), from 0 to 1 and back once per
/// [`PULSE_PERIOD`].
pub fn pulse(time: f64) -> f32 {
    (0.5 - 0.5 * (time * std::f64::consts::TAU / PULSE_PERIOD).cos()) as f32
}

/// Paint `mark` centred on `c`, `d` across (the token is [`size::STATUS_MARK`]), in `ink`.
pub fn paint(p: &Painter, c: Pos2, d: f32, mark: Mark, ink: Color) {
    paint_pulsing(p, c, d, mark, ink, STEADY);
}

/// [`paint`] at a pulse phase (0 to 1, [`STEADY`] for none): the dot in a ring is drawn from a
/// fifth to seven tenths of the radius; the other marks do not pulse.
pub fn paint_pulsing(p: &Painter, c: Pos2, d: f32, mark: Mark, ink: Color, phase: f32) {
    let ink: Color32 = color(ink);
    let r = d / 2.0;
    let hair = Stroke::new(line::HAIRLINE_PX, ink);
    match mark {
        Mark::Slash => {
            p.line_segment([c + vec2(-r, r), c + vec2(r, -r)], Stroke::new(line::ICON_STROKE_PX, ink));
        }
        Mark::Ring => {
            p.circle_stroke(c, r - line::HAIRLINE_PX / 2.0, hair);
        }
        Mark::Dot => {
            p.circle_filled(c, r, ink);
        }
        Mark::DotInRing => {
            p.circle_stroke(c, r - line::HAIRLINE_PX / 2.0, hair);
            p.circle_filled(c, r * (0.2 + 0.5 * phase.clamp(0.0, 1.0)), ink);
        }
        Mark::Dots => {
            let dot = (d / 6.0).max(0.75);
            for dx in [-r + dot, 0.0, r - dot] {
                p.circle_filled(c + vec2(dx, 0.0), dot, ink);
            }
        }
        Mark::Bars => {
            let w = (d / 4.0).max(1.0);
            for dx in [-r + w / 2.0, r - w / 2.0] {
                p.line_segment([c + vec2(dx, -r), c + vec2(dx, r)], Stroke::new(w, ink));
            }
        }
        Mark::Alert => {
            let tri = vec![pos2(c.x, c.y - r), pos2(c.x + r, c.y + r), pos2(c.x - r, c.y + r)];
            p.add(Shape::convex_polygon(tri, ink, Stroke::NONE));
            // The `!` cut out of the triangle in the panel's ground, so it reads in both themes.
            let ground = color(crate::SHELL.panel);
            let cut = Stroke::new((d / 8.0).max(0.75), ground);
            p.line_segment([pos2(c.x, c.y - r * 0.2), pos2(c.x, c.y + r * 0.45)], cut);
            p.circle_filled(pos2(c.x, c.y + r * 0.75), (d / 16.0).max(0.4), ground);
        }
    }
}

/// A status mark as a widget, [`size::STATUS_MARK`] across, with `name` as its accessible name and
/// the mark's name as its description.
pub fn mark(ui: &mut Ui, mark: Mark, ink: Color, name: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(egui::Vec2::splat(size::STATUS_MARK), Sense::hover());
    accessible(&resp, || WidgetInfo::labeled(Role::Image, true, name), Some(crate::i18n::t(ui.ctx(), mark.name())));
    if ui.is_rect_visible(rect) {
        paint(ui.painter(), rect.center(), size::STATUS_MARK, mark, ink);
    }
    resp
}
