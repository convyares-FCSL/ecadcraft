//! The sheet: the backdrop around the sheet frame (`shell.backdrop` with its screen dot grid,
//! `shell.backdrop_dot`) with the one shadow, so the page reads as paper on a desk, and the grid inside the
//! frame while it is shown: 0.25 mm dots, or hairlines with every major line stronger, at the grid's spacing
//! (5 mm unless set). Worked out from the view each frame; nothing is read from the project.

use ecad_canvas::geom::Vec2;
use ecad_canvas::view::canvas::Xf;
use eframe::egui::{self, Rect, pos2};

/// The grid's pitch when none is set, and its dot size, on paper, mm.
pub(crate) const GRID_MM: f64 = 5.0;
pub(crate) const DOT_MM: f64 = 0.25;
/// Dots closer than this on screen are not drawn (the grid would be a tint), px.
pub(crate) const MIN_PITCH_PX: f64 = 10.0;
/// The grid lines' widths on screen, px, and how much of the grid colour a minor line takes.
const MINOR_LINE_PX: f32 = 0.5;
const MAJOR_LINE_PX: f32 = 1.0;
const MINOR_LINE_ALPHA: f32 = 0.5;
/// Most dots drawn in one frame; above it the grid is left out.
pub(crate) const MAX_DOTS: usize = 20_000;
/// The backdrop's dot grid: pitch and dot radius on screen, px.
const BACKDROP_PITCH: f32 = 22.0;
const BACKDROP_DOT: f32 = 2.0;
/// Most backdrop dots drawn in one frame.
const MAX_BACKDROP_DOTS: usize = 40_000;

/// The grid inside the sheet: its pitch (mm), lines or dots, and every how many lines a major one is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Grid {
    pub(crate) pitch: f64,
    pub(crate) lines: bool,
    pub(crate) major: u32,
}

/// A drawing rectangle on screen.
pub(crate) fn screen_rect(xf: &Xf, lo: ecad_model::Pt, hi: ecad_model::Pt) -> Rect {
    let a = xf.to_screen(Vec2::new(lo.x, lo.y));
    let b = xf.to_screen(Vec2::new(hi.x, hi.y));
    Rect::from_two_pos(a, b)
}

/// Paint the surround and the shadow of the sheet `frames` (drawing units) in `rect`, and their `grid` (none: hidden) at
/// `ground`, under all that is drawn on the page.
pub(crate) fn paint(
    p: &egui::Painter, xf: &Xf, sheet: &ecad_model::palette::Sheet, frames: &[(ecad_model::Pt, ecad_model::Pt)], rect: Rect, grid: Option<Grid>,
    ground: Option<egui::layers::ShapeIdx>,
) {
    let sheets: Vec<Rect> = frames.iter().map(|(lo, hi)| screen_rect(xf, *lo, *hi)).filter(|r| r.is_positive() && r.is_finite()).collect();
    let Some(outer) = sheets.iter().copied().reduce(|a, b| a.union(b)) else { return };
    surround(p, rect, outer);
    let (Some(grid), Some(ground)) = (grid, ground) else { return };
    let mut shapes = Vec::new();
    for s in &sheets {
        let visible = s.intersect(p.clip_rect());
        if grid.lines {
            lines(&mut shapes, xf, sheet, (*s, visible), grid);
        } else {
            dots(&mut shapes, xf, sheet, (*s, visible), grid.pitch);
        }
    }
    p.set(ground, egui::Shape::Vec(shapes));
}

/// The backdrop around the sheet, its dots, and the shadow beneath the sheet, outside the sheet
/// only.
fn surround(p: &egui::Painter, rect: Rect, sheet: Rect) {
    let colour = ecad_widgets::color(ecad_widgets::SHELL.backdrop);
    let shadow = egui::epaint::Shadow {
        offset: [ecad_widgets::tokens::shadow::OFFSET_X as i8, ecad_widgets::tokens::shadow::OFFSET_Y as i8],
        blur: ecad_widgets::tokens::shadow::BLUR as u8,
        spread: 0,
        color: ecad_widgets::color(ecad_widgets::SHELL.shadow),
    };
    // Four bands around the sheet: above, below, left and right of it.
    let bands = [
        Rect::from_min_max(rect.min, pos2(rect.max.x, sheet.min.y)),
        Rect::from_min_max(pos2(rect.min.x, sheet.max.y), rect.max),
        Rect::from_min_max(pos2(rect.min.x, sheet.min.y), pos2(sheet.min.x, sheet.max.y)),
        Rect::from_min_max(pos2(sheet.max.x, sheet.min.y), pos2(rect.max.x, sheet.max.y)),
    ];
    for band in bands.into_iter().map(|b| b.intersect(rect)).filter(|b| b.is_positive()) {
        let clipped = p.with_clip_rect(band);
        clipped.rect_filled(band, 0.0, colour);
        backdrop_dots(&clipped, rect, band);
        clipped.add(shadow.as_shape(sheet, 0.0));
        // Its edge: a dark sheet is near the ground's own colour, where a shadow does not show.
        let edge = egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(ecad_widgets::SHELL.line_strong));
        clipped.rect_stroke(sheet, 0.0, edge, egui::StrokeKind::Outside);
    }
}

/// The backdrop's dots in `band`, on a grid fixed to the canvas `rect` so they stay put while the
/// sheet pans.
pub(crate) fn backdrop_dots(p: &egui::Painter, rect: Rect, band: Rect) {
    let first = |lo: f32, origin: f32| origin + ((lo - origin) / BACKDROP_PITCH).ceil() * BACKDROP_PITCH;
    let (x0, y0) = (first(band.min.x, rect.min.x), first(band.min.y, rect.min.y));
    let n = (((band.max.x - x0) / BACKDROP_PITCH).max(0.0) + 1.0) * (((band.max.y - y0) / BACKDROP_PITCH).max(0.0) + 1.0);
    if !n.is_finite() || n > MAX_BACKDROP_DOTS as f32 {
        return;
    }
    let colour = ecad_widgets::color(ecad_widgets::SHELL.backdrop_dot);
    let mut shapes = Vec::new();
    let mut y = y0;
    while y <= band.max.y {
        let mut x = x0;
        while x <= band.max.x {
            shapes.push(egui::Shape::rect_filled(Rect::from_min_size(pos2(x, y), egui::vec2(BACKDROP_DOT, BACKDROP_DOT)), 0.0, colour));
            x += BACKDROP_PITCH;
        }
        y += BACKDROP_PITCH;
    }
    p.extend(shapes);
}

/// The grid lines inside `sheet` (screen) as far as it is `visible`: hairlines at the pitch, every `major`th
/// stronger; at a zoom where the pitch is too close, only the major lines.
fn lines(shapes: &mut Vec<egui::Shape>, xf: &Xf, tokens: &ecad_model::palette::Sheet, (sheet, visible): (Rect, Rect), grid: Grid) {
    let px = grid.pitch * xf.scale;
    if !px.is_finite() || grid.pitch <= 0.0 {
        return;
    }
    let major = grid.major.max(1);
    let every = if px >= MIN_PITCH_PX { 1 } else { major };
    if px * f64::from(every) < MIN_PITCH_PX {
        return;
    }
    if !visible.is_positive() {
        return;
    }
    let origin = xf.to_world(pos2(sheet.min.x, sheet.max.y));
    let lo = xf.to_world(pos2(visible.min.x, visible.max.y));
    let hi = xf.to_world(pos2(visible.max.x, visible.min.y));
    let colour = ecad_widgets::color(tokens.grid);
    let thin = egui::Stroke::new(MINOR_LINE_PX, colour.gamma_multiply(MINOR_LINE_ALPHA));
    let thick = egui::Stroke::new(MAJOR_LINE_PX, colour);
    for (vertical, from, to, o) in [(true, lo.x, hi.x, origin.x), (false, lo.y, hi.y, origin.y)] {
        let (first, last) = (((from - o) / grid.pitch).ceil() as i64, ((to - o) / grid.pitch).floor() as i64);
        if last - first > MAX_DOTS as i64 {
            return;
        }
        for i in first..=last {
            if i.rem_euclid(i64::from(every)) != 0 {
                continue;
            }
            let at = o + i as f64 * grid.pitch;
            let stroke = if i.rem_euclid(i64::from(major)) == 0 { thick } else { thin };
            let (a, b) = if vertical { (Vec2::new(at, lo.y), Vec2::new(at, hi.y)) } else { (Vec2::new(lo.x, at), Vec2::new(hi.x, at)) };
            shapes.push(egui::Shape::line_segment([xf.to_screen(a), xf.to_screen(b)], stroke));
        }
    }
}

/// The dot grid inside `sheet` (screen) at `grid_mm`, as far as it is `visible`.
fn dots(shapes: &mut Vec<egui::Shape>, xf: &Xf, tokens: &ecad_model::palette::Sheet, (sheet, visible): (Rect, Rect), grid_mm: f64) {
    let pitch = grid_mm * xf.scale;
    if !pitch.is_finite() || grid_mm <= 0.0 || pitch < MIN_PITCH_PX {
        return;
    }
    if !visible.is_positive() {
        return;
    }
    // The grid runs from the sheet's lower left corner (its origin).
    let origin = xf.to_world(pos2(sheet.min.x, sheet.max.y));
    let lo = xf.to_world(pos2(visible.min.x, visible.max.y));
    let hi = xf.to_world(pos2(visible.max.x, visible.min.y));
    let first = |a: f64, o: f64| ((a - o) / grid_mm).ceil();
    let (i0, j0) = (first(lo.x, origin.x), first(lo.y, origin.y));
    let (ni, nj) = (((hi.x - lo.x) / grid_mm).floor() + 1.0, ((hi.y - lo.y) / grid_mm).floor() + 1.0);
    if !(ni.is_finite() && nj.is_finite()) || ni <= 0.0 || nj <= 0.0 || ni * nj > MAX_DOTS as f64 {
        return;
    }
    let r = ((DOT_MM * xf.scale / 2.0) as f32).max(0.5);
    let colour = ecad_widgets::color(tokens.grid);
    shapes.reserve((ni * nj) as usize);
    for i in 0..ni as i64 {
        for j in 0..nj as i64 {
            let w = Vec2::new(origin.x + (i0 + i as f64) * grid_mm, origin.y + (j0 + j as f64) * grid_mm);
            let at = xf.to_screen(w);
            if visible.contains(at) {
                shapes.push(egui::Shape::circle_filled(at, r, colour));
            }
        }
    }
}
