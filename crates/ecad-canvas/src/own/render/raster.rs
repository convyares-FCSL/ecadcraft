// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! A picture drawn as an image: page previews, and what an agent is shown.
//!
//! # Semantics
//! Pixels count from the top left, page units from the bottom left. A line is never thinner than
//! [`RasterOptions::hairline`], so none disappears however small the page is shown.

use craft_image_codecs::{ChannelLayout, EncodeOptions, Image, PngRows};
use tiny_skia::{
    Color, FillRule, FilterQuality, LineCap, LineJoin, Paint, PathBuilder, Pixmap, PixmapPaint, PixmapRef, PremultipliedColorU8, Rect, Stroke,
    Transform,
};

use super::{DisplayList, Kind};
use crate::own::doc::Source;
use crate::own::doc::color::Rgb;
use crate::own::geom::{Bounds2, Vec2};
use crate::own::pictures;

/// The longest side of an image, in pixels.
const MAX_SIDE: u32 = 16_384;

/// The part of the page an image shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// The page point in the middle of the image.
    pub center: Vec2,
    /// Pixels per page unit.
    pub scale: f64,
    pub width: u32,
    pub height: u32,
}

impl View {
    /// The pixel a page point is on.
    pub fn to_screen(&self, p: Vec2) -> (f32, f32) {
        let x = (p.x - self.center.x) * self.scale + f64::from(self.width) / 2.0;
        let y = f64::from(self.height) / 2.0 - (p.y - self.center.y) * self.scale;
        (x as f32, y as f32)
    }

    /// All of `b`, with `margin` of the image left free round it.
    pub fn fit(b: &Bounds2, width: u32, height: u32, margin: f64) -> View {
        if b.is_empty() {
            return View { center: Vec2::ZERO, scale: 1.0, width, height };
        }
        let scale = (f64::from(width) / b.width().max(1e-9)).min(f64::from(height) / b.height().max(1e-9)) * (1.0 - margin);
        View { center: b.center(), scale: if scale.is_finite() && scale > 0.0 { scale } else { 1.0 }, width, height }
    }

    /// `window`, filling the image. A side not given takes the window's shape; with neither, it is 1600 pixels wide.
    pub fn of_window(window: &Bounds2, width: Option<u32>, height: Option<u32>) -> View {
        let shape = if window.width() > 1e-12 && window.height() > 1e-12 { window.width() / window.height() } else { 1.0 };
        let (w, h) = match (width.map(f64::from), height.map(f64::from)) {
            (Some(w), Some(h)) => (w, h),
            (None, Some(h)) => (h * shape, h),
            (w, None) => (w.unwrap_or(1600.0), w.unwrap_or(1600.0) / shape),
        };
        let side = |v: f64| v.round().clamp(16.0, 8192.0) as u32;
        View::fit(window, side(w), side(h), 0.0)
    }

    /// The part of the page in the image.
    pub fn world_bounds(&self) -> Bounds2 {
        let half = Vec2::new(f64::from(self.width), f64::from(self.height)) * (0.5 / self.scale);
        Bounds2::new(self.center - half, self.center + half)
    }
}

/// How a picture is drawn as an image.
#[derive(Clone, Copy, Debug)]
pub struct RasterOptions {
    pub background: Rgb,
    /// How wide the thinnest line is, in pixels.
    pub hairline: f32,
    /// Pixels per millimetre of a line's thickness; 0: every line as thin as can be.
    pub px_per_mm: f32,
    pub antialias: bool,
}

impl RasterOptions {
    /// The ground an image has when none is asked for.
    pub const DARK_BACKGROUND: Rgb = Rgb::DARK_GROUND;
}

impl Default for RasterOptions {
    fn default() -> Self {
        RasterOptions { background: Self::DARK_BACKGROUND, hairline: 1.0, px_per_mm: 0.0, antialias: true }
    }
}

/// The image; `None` when it would have no size or too big a one.
pub fn render(list: &DisplayList, view: &View, o: &RasterOptions) -> Option<Pixmap> {
    if view.width.max(view.height) > MAX_SIDE {
        return None;
    }
    let mut image = Pixmap::new(view.width, view.height)?;
    let ground = o.background;
    image.fill(Color::from_rgba8(ground.0, ground.1, ground.2, 255));
    let shown = view.world_bounds();
    let mut thin = ThinLines { antialias: o.antialias, ..ThinLines::default() };
    for (i, m) in list.marks.iter().enumerate() {
        let pts = list.points(m);
        // A dot is wider than its point.
        let reach = if m.kind == Kind::Point { 2.0 / view.scale } else { 0.0 };
        if !Bounds2::from_points(pts.iter().copied()).expand(reach).intersects(&shown) {
            continue;
        }
        let Rgb(r, g, b) = if m.kind == Kind::Mask { ground } else { m.display_rgb(ground) };
        let color = [r, g, b, if m.kind == Kind::Mask { 255 } else { m.alpha() }];
        let at = |p: &Vec2| view.to_screen(*p);
        let mut path = PathBuilder::new();
        match m.kind {
            Kind::Polyline => {
                let width = (m.lw * o.px_per_mm).max(o.hairline);
                let line: Vec<(f32, f32)> = pts.iter().map(at).collect();
                if thin.takes(width, &line) {
                    thin.add(&mut image, color, width, &line);
                    continue;
                }
                trace(&mut path, &line);
                thin.flush(&mut image);
                stroke(&mut image, path, color, width, o.antialias);
                continue;
            }
            Kind::Tris | Kind::Mask => {
                for t in pts.as_chunks::<3>().0 {
                    trace(&mut path, &t.each_ref().map(at));
                    path.close();
                }
            }
            Kind::Point => {
                let Some((x, y)) = pts.first().map(at) else { continue };
                if let Some(dot) = Rect::from_xywh(x - 0.5, y - 0.5, 1.5, 1.5) {
                    path.push_rect(dot);
                }
            }
            Kind::Picture => {
                thin.flush(&mut image);
                let corners: Vec<(f32, f32)> = pts.iter().map(at).collect();
                let drawn = list.picture(i).is_some_and(|p| picture(&mut image, &p.source, &corners, m.alpha()));
                if !drawn {
                    trace(&mut path, &corners);
                    stroke(&mut image, path, color, o.hairline, o.antialias);
                }
                continue;
            }
        }
        thin.flush(&mut image);
        if let Some(path) = path.finish() {
            image.fill_path(&path, &paint(color, o.antialias), FillRule::Winding, Transform::identity(), None);
        }
    }
    thin.flush(&mut image);
    Some(image)
}

/// Draws a photo or logo between its corners (the upper left one, then clockwise). False: it cannot be read.
fn picture(image: &mut Pixmap, source: &Source, corners: &[(f32, f32)], alpha: u8) -> bool {
    let [a, b, _, d, ..] = corners else { return false };
    let along = |to: &(f32, f32)| (to.0 - a.0, to.1 - a.1);
    let (right, down) = (along(b), along(d));
    let longest = f64::from(right.0.hypot(right.1).max(down.0.hypot(down.1)));
    let Some(read) = pictures::read_at(source, source.level(longest)) else { return false };
    let [w, h] = read.px;
    let Some(pixels) = PixmapRef::from_bytes(&read.rgba, w, h) else { return false };
    let (w, h) = (w as f32, h as f32);
    let place = Transform::from_row(right.0 / w, right.1 / w, down.0 / h, down.1 / h, a.0, a.1);
    let paint = PixmapPaint { opacity: f32::from(alpha) / 255.0, quality: FilterQuality::Bilinear, ..PixmapPaint::default() };
    image.draw_pixmap(0, 0, pixels, &paint, place, None);
    true
}

fn paint(color: [u8; 4], antialias: bool) -> Paint<'static> {
    let [r, g, b, a] = color;
    let mut paint = Paint { anti_alias: antialias, ..Paint::default() };
    paint.set_color_rgba8(r, g, b, a);
    paint
}

fn trace(path: &mut PathBuilder, line: &[(f32, f32)]) {
    for (i, (x, y)) in line.iter().enumerate() {
        if i == 0 { path.move_to(*x, *y) } else { path.line_to(*x, *y) }
    }
}

fn stroke(image: &mut Pixmap, path: PathBuilder, color: [u8; 4], width: f32, antialias: bool) {
    let Some(path) = path.finish() else { return };
    let round = Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
    image.stroke_path(&path, &paint(color, antialias), &round, Transform::identity(), None);
}

/// Lines a pixel wide that follow each other in one colour, drawn together: much faster, and the same pixels, as each of
/// their pieces is painted by itself. A thicker line is an area, and two drawn as one would cover less where they cross.
#[derive(Default)]
struct ThinLines {
    antialias: bool,
    now: Option<([u8; 4], f32)>,
    path: PathBuilder,
}

impl ThinLines {
    /// Whether a line is thin, and close enough to the image to be drawn with others.
    fn takes(&self, width: f32, line: &[(f32, f32)]) -> bool {
        let near = |v: f32| v.abs() <= 1.0e8;
        (width == 0.0 || (self.antialias && width <= 1.0)) && line.iter().all(|(x, y)| near(*x) && near(*y))
    }

    fn add(&mut self, image: &mut Pixmap, color: [u8; 4], width: f32, line: &[(f32, f32)]) {
        if self.now.is_some_and(|n| n != (color, width)) {
            self.flush(image);
        }
        self.now = Some((color, width));
        trace(&mut self.path, line);
    }

    fn flush(&mut self, image: &mut Pixmap) {
        if let Some((color, width)) = self.now.take() {
            stroke(image, std::mem::take(&mut self.path), color, width, self.antialias);
        }
    }
}

/// The image as a PNG file.
pub fn encode_png(image: &Pixmap) -> Option<Vec<u8>> {
    let row = |pixels: &[PremultipliedColorU8]| {
        let plain = pixels.iter().map(|p| p.demultiply());
        let bytes = plain.flat_map(|c| [c.red(), c.green(), c.blue(), c.alpha()]).collect();
        Image::from_u8(image.width(), 1, ChannelLayout::Rgba, bytes).ok()
    };
    let mut rows = image.pixels().chunks_exact(usize::try_from(image.width()).ok()?.max(1));
    let first = row(rows.next()?)?;
    let mut out = Vec::new();
    let mut file = PngRows::new(&mut out, &first, image.height(), &EncodeOptions::default()).ok()?;
    file.push(&first).ok()?;
    for pixels in rows {
        file.push(&row(pixels)?).ok()?;
    }
    file.finish().ok()?;
    Some(out)
}

/// The picture as a PNG file.
pub fn render_png(list: &DisplayList, view: &View, o: &RasterOptions) -> Option<Vec<u8>> {
    encode_png(&render(list, view, o)?)
}
