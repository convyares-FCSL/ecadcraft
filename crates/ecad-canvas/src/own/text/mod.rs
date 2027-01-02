// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! Text: its fonts, how wide it is, and where each of its characters is drawn.
//!
//! # Semantics
//! - A text's font is its style's: a font file's or an SHX font's ([`Fonts::find`]), or the built-in drafting font when none
//!   has the name.
//! - Width and outlines come from the same setting of the line, so a text is as wide as it is drawn.
//! - A line runs left to right; right-to-left words in it run the other way.
//!
//! - A line break starts a new line, [`LINE_STEP`](super::doc::LINE_STEP) heights below the last and aligned as the text is.
//!
//! - A paragraph's lines are broken between words at its width ([`broken`]).
//!
//! Excluded: text of several formats.

mod fonts;
mod line;
mod line_font;
mod shx;

#[cfg(test)]
mod tests;

pub use craft_font_catalog::SubsetEmbedding;
pub(super) use fonts::Detail;
pub use fonts::{Face, Font, Fonts, Glyph, OwnFace, STAND_INS};
pub use line::{PlacedGlyph, Shaped};
pub use shx::ShxFont;

use std::borrow::Cow;

use super::doc::{Drawing, EntityKind, HAlign, Paragraph, Text, VAlign};
use super::geom::{Bounds2, Vec2};
use line::{Set, set_line};

/// The name of the built-in drafting font.
pub const BUILTIN_FONT: &str = "ECAD Stroke";

/// How far a font that does not say it reaches below its baseline, as a part of the text's height.
pub(crate) const DEPTH: f64 = 1.0 / 3.0;

/// How wide `text` is in `font` (`None`: the built-in one) at `height`.
/// Of several lines, the widest counts.
pub fn width(fonts: &Fonts, font: Option<&Font>, text: &str, height: f64, width_factor: f64) -> f64 {
    let set = Set::new(height, width_factor, 0.0);
    text.split('\n').map(|line| set_line(fonts, font, line, set).width).fold(0.0, f64::max)
}

/// The text of `p` with its lines broken where they are drawn broken.
pub fn broken(fonts: &Fonts, d: &Drawing, p: &Paragraph) -> Text {
    let font = d.text_style(&p.text.style).and_then(|s| fonts.find(&s.font));
    p.broken(|words| width(fonts, font.as_ref(), words, p.text.height, p.text.width_factor))
}

/// The text of `kind` as it is drawn, line by line; `None` for what is no text.
pub fn drawn<'a>(fonts: &Fonts, d: &Drawing, kind: &'a EntityKind) -> Option<Cow<'a, Text>> {
    match kind {
        EntityKind::Text(t) => Some(Cow::Borrowed(t)),
        EntityKind::Paragraph(p) => Some(Cow::Owned(broken(fonts, d, p))),
        _ => None,
    }
}

/// A text of a drawing as it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedText {
    pub shaped: Shaped,
    /// The corners of the box of its lines, in order: as wide as the text, from as low as its font reaches to its height,
    /// turned with it.
    pub corners: [Vec2; 4],
    /// The same for a click: from its baseline, or from the tails of its letters below that, so a name does not claim the
    /// empty room under it.
    pub click: [Vec2; 4],
    /// The start of its (first) baseline.
    pub start: Vec2,
    /// What it is drawn with: a text fitted between two points takes its height or width factor, and its turn, from them.
    pub height: f64,
    pub width_factor: f64,
    pub rotation: f64,
}

impl PlacedText {
    /// The upright box round it.
    pub fn bounds(&self) -> Bounds2 {
        Bounds2::from_points(self.corners)
    }
}

/// Where `t` is drawn in `d`, in the font of its style.
pub fn place(fonts: &Fonts, d: &Drawing, t: &Text) -> PlacedText {
    if !t.value.contains('\n') {
        return place_line(fonts, d, t);
    }
    let mut lines = t.lines().into_iter().map(|line| place_line(fonts, d, &line));
    let Some(mut all) = lines.next() else { return place_line(fonts, d, t) };
    let (mut corners, mut click) = (all.corners.to_vec(), all.click.to_vec());
    for line in lines {
        all.shaped.strokes.extend(line.shaped.strokes);
        all.shaped.glyphs.extend(line.shaped.glyphs);
        all.shaped.width = all.shaped.width.max(line.shaped.width);
        corners.extend(line.corners);
        click.extend(line.click);
    }
    // The box round all the lines, turned with them.
    let turned = |points: Vec<Vec2>| {
        let b = Bounds2::from_points(points.iter().map(|p| (*p - all.start).rotate(-all.rotation)));
        b.corners().map(|p| all.start + p.rotate(all.rotation))
    };
    (all.corners, all.click) = (turned(corners), turned(click));
    all
}

fn place_line(fonts: &Fonts, d: &Drawing, t: &Text) -> PlacedText {
    let font = d.text_style(&t.style).and_then(|s| fonts.find(&s.font));
    let font = font.as_ref();
    let mut set = Set::new(t.height, t.width_factor, t.oblique);
    let mut rotation = if t.rotation.is_finite() { t.rotation } else { 0.0 };
    let mut shaped = set_line(fonts, font, &t.value, set);
    let fitted = matches!(t.halign, HAlign::Aligned | HAlign::Fit);
    if let Some(to) = t.align_pt.map(|p| p.xy()).filter(|_| fitted) {
        let from = t.insert.xy();
        let room = from.dist(to);
        if room.is_finite() && room > 1e-12 {
            rotation = from.angle_to(to);
            if shaped.width > 1e-12 {
                let by = room / shaped.width;
                if t.halign == HAlign::Fit {
                    set.width_factor *= by
                } else {
                    set.height *= by
                }
                shaped = set_line(fonts, font, &t.value, set);
            }
        }
    }
    let (height, width) = (set.height, shaped.width);
    let depth = font.and_then(Font::descent).unwrap_or(DEPTH) * height;
    let from = Vec2::new(
        match t.halign {
            HAlign::Left | HAlign::Aligned | HAlign::Fit => 0.0,
            HAlign::Center | HAlign::Middle => -width / 2.0,
            HAlign::Right => -width,
        },
        match (t.halign, t.valign) {
            // Middle is the middle of what is drawn, tails included.
            (HAlign::Middle, _) => -shaped.ink().map_or(height / 2.0, |(low, high)| f64::midpoint(low, high)),
            (_, VAlign::Baseline) => 0.0,
            (_, VAlign::Bottom) => depth,
            (_, VAlign::Middle) => -height / 2.0,
            (_, VAlign::Top) => -height,
        },
    );
    let mirror = Vec2::new(if t.backwards { -1.0 } else { 1.0 }, if t.upside_down { -1.0 } else { 1.0 });
    let origin = t.justify_point();
    let to = |p: Vec2| {
        let p = p + from;
        origin + Vec2::new(p.x * mirror.x, p.y * mirror.y).rotate(rotation)
    };
    let low = shaped.ink().map_or(0.0, |(low, _)| low.min(0.0));
    shaped.map(to);
    let from_low = |low: f64| [Vec2::new(0.0, low), Vec2::new(width, low), Vec2::new(width, height), Vec2::new(0.0, height)].map(to);
    let (corners, click) = (from_low(-depth), from_low(low));
    PlacedText { shaped, corners, click, start: to(Vec2::ZERO), height, width_factor: set.width_factor, rotation }
}
