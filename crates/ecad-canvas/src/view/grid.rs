// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! The grid and the page's axes.

use egui::{Shape, Stroke};

use super::CadApp;
use super::theme::Colours;
use super::xf::Xf;
use crate::own::geom::{Bounds2, Vec2};
use crate::own::session::from_degrees;

/// Grid lines nearer to each other than this many screen points are thinned out.
const NEAREST: f64 = 8.0;

/// How far a grid line, every so many of them, and an axis are from the sheet towards its ink.
pub(super) const MINOR: f32 = 0.05;
pub(super) const MAJOR: f32 = 0.11;
const AXIS: f32 = 0.3;

/// `unit` made larger, five times at a go, until its lines are far enough apart.
fn thinned(unit: f64, scale: f64) -> f64 {
    let mut u = unit.max(1e-12);
    for _ in 0..40 {
        if u * scale >= NEAREST {
            break;
        }
        u *= 5.0;
    }
    u
}

/// Which grid lines cross `area`, across and up; `None` when there would be 2000 or more one way.
fn lines_in(area: &Bounds2, unit: f64) -> Option<((i64, i64), (i64, i64))> {
    let range = |lo: f64, hi: f64| {
        let (a, b) = ((lo / unit).floor() as i64, (hi / unit).ceil() as i64);
        // A huge view ends at the largest whole numbers, whose difference is too large for one.
        b.checked_sub(a).filter(|n| *n < 2000).map(|_| (a, b))
    };
    Some((range(area.min.x, area.max.x)?, range(area.min.y, area.max.y)?))
}

pub(super) fn draw_grid(app: &CadApp, p: &egui::Painter, xf: &Xf) {
    let t = Colours::get();
    let s = app.session.drafting_settings();
    if s.gridmode
        && let Ok(d) = app.session.doc()
    {
        let origin = d.header.point("SNAPBASE").map(|p| p.xy()).filter(|p| p.is_finite()).unwrap_or(Vec2::ZERO);
        let angle = from_degrees(d.header.f64("SNAPANG", 0.0));
        let unit = thinned(if s.gridunit.x == 0.0 { s.snapunit.x } else { s.gridunit.x }, xf.scale);
        let nth = i64::from(s.gridmajor.max(1));
        let stroke = |i: i64| Stroke::new(1.0, t.tint(if i % nth == 0 { MAJOR } else { MINOR }));
        // Laid out in the grid's own directions, then turned with it.
        let area = Bounds2::from_points(xf.world_bounds().corners().map(|p| (p - origin).rotate(-angle)));
        let at = |x: f64, y: f64| xf.to_screen(origin + Vec2::new(x, y).rotate(angle));
        if let Some(((x0, x1), (y0, y1))) = lines_in(&area, unit) {
            let up = (x0..=x1).map(|i| (i, i as f64 * unit)).map(|(i, x)| Shape::line_segment([at(x, area.min.y), at(x, area.max.y)], stroke(i)));
            let across = (y0..=y1).map(|i| (i, i as f64 * unit)).map(|(i, y)| Shape::line_segment([at(area.min.x, y), at(area.max.x, y)], stroke(i)));
            p.extend(up.chain(across).collect::<Vec<_>>());
        }
    }
    let zero = xf.to_screen(Vec2::ZERO);
    p.hline(xf.rect.x_range(), zero.y, Stroke::new(1.0, t.tint(AXIS)));
    p.vline(zero.x, xf.rect.y_range(), Stroke::new(1.0, t.tint(AXIS)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grid_is_never_too_close_nor_too_many_lines() {
        for scale in [1e-9, 0.01, 1.0, 50.0] {
            assert!(thinned(2.5, scale) * scale >= NEAREST);
        }
        assert_eq!(thinned(10.0, 5.0), 10.0, "one far enough apart stays");
        let far = Bounds2::new(Vec2::new(-1e300, -1e300), Vec2::new(1e300, 1e300));
        assert!(lines_in(&far, 1.0).is_none());
        assert!(lines_in(&Bounds2::new(Vec2::ZERO, Vec2::new(100.0, 50.0)), 10.0).is_some_and(|((a, b), (c, d))| b - a > d - c));
    }
}
