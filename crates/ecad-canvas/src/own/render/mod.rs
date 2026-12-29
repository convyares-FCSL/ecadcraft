// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! The picture of a drawing: every shape as lines, filled areas and dots in page units, each with its colour, in draw order.
//! The page view, a printed page and [`raster`] all draw from it.
//!
//! # Semantics
//! - What a shape shows comes from itself, its layer ("by layer") or the block it stands in ("by block"). On layer 0
//!   in a block, it is on the block's layer.
//! - Colour 7 is black on a light ground and white on a dark one, and the dark grey 8 is light on a dark one
//!   ([`Mark::display_rgb`]).
//! - Lines are cut into their dashes here, curves into straight pieces, texts and areas into triangles.
//! - Pictures lie under everything else, whatever their place in the draw order. A lost one is a frame with its name.
//! - A drawing too big for one picture is cut short, and [`DisplayList::truncated`] says so.
//!
//! Excluded: a picture's pixels ([`crate::own::pictures`]), endless lines and hatches.

mod areas;
mod dashes;
mod draw;
mod glyphs;
pub mod raster;

#[cfg(test)]
mod tests;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::doc::color::{Ground, Rgb, display_rgb};
use super::doc::{Drawing, Entity, Handle, Picture};
use super::geom::{Bounds2, Vec2};
use super::text::PlacedGlyph;

/// How a picture is made.
#[derive(Clone, Debug)]
pub struct Options {
    /// How far a straight piece may lie from the curve it stands for, in page units; a picture for a screen takes [`Options::CURVE`].
    pub tolerance: f64,
    /// Two pixels in page units: a shorter pattern is drawn solid, and small text simpler. 0 in print.
    pub min_dash: f64,
    /// Cut lines into their dashes. Off, a dashed line is whole, as picking sees it.
    pub linetypes: bool,
    /// Draw lines as thick as they are set to be; off, all as thin as can be.
    pub lineweights: bool,
    /// Draw shapes see-through that are set to be.
    pub transparency: bool,
    /// The part of the page looked at: text outside it is left out. `None`: all of it.
    pub view: Option<Bounds2>,
    /// For the page view: shapes on locked layers are faded.
    pub on_screen: bool,
    /// For paper: layers that do not print are left out.
    pub printing: bool,
    /// Print the standard colours black. A colour given by its red, green and blue stays.
    pub mono: bool,
    /// Set from elsewhere to stop early; what was drawn until then is not to be used.
    pub cancel: Option<Arc<AtomicBool>>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            tolerance: 0.001,
            min_dash: 0.0,
            linetypes: true,
            lineweights: false,
            transparency: false,
            view: None,
            on_screen: false,
            printing: false,
            mono: false,
            cancel: None,
        }
    }
}

impl Options {
    /// How far, in pixels, a straight piece may lie from its curve before a circle is seen to have corners.
    pub const CURVE: f64 = 0.1;

    pub(crate) fn cancelled(&self) -> bool {
        self.cancel.as_ref().is_some_and(|c| c.load(Ordering::Relaxed))
    }
}

/// What a mark is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A line through its points.
    Polyline,
    /// Filled triangles, three points each.
    Tris,
    /// Filled triangles in the colour of the ground, hiding what is under them.
    Mask,
    /// A dot at its one point.
    Point,
    /// A picture: the line round it, closed. Which one is in [`DisplayList::pictures`].
    Picture,
}

/// One mark of a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    /// The shape of the page it belongs to; for what a placed block draws, the placed block.
    pub handle: Handle,
    pub color: Rgb,
    /// How its colour goes with the ground.
    pub ground: Ground,
    /// How thick a line is, in millimetres; 0: as thin as can be.
    pub lw: f32,
    /// Percent, 0 to 90.
    pub transparency: u8,
    pub kind: Kind,
    /// Its points in the list's `verts`, or for triangles its `tris`.
    pub start: u32,
    pub len: u32,
    /// The layer it is on, by its place in the drawing's layers; `None`: a layer the drawing has no entry for.
    pub layer: Option<u32>,
}

impl Mark {
    /// The colour it is drawn in on `background`.
    pub fn display_rgb(&self, background: Rgb) -> Rgb {
        display_rgb(self.color, self.ground, background)
    }

    /// How opaque it is drawn: 255 is solid.
    pub fn alpha(&self) -> u8 {
        alpha(self.transparency)
    }
}

/// The most see-through a shape can be, in percent.
pub const MAX_TRANSPARENCY: u8 = 90;

/// How opaque a transparency in percent is: 255 is solid.
pub fn alpha(transparency: u8) -> u8 {
    let shown = 100 - u32::from(transparency.min(MAX_TRANSPARENCY));
    u8::try_from((255 * shown + 50) / 100).unwrap_or(u8::MAX)
}

/// A character in a printed picture. The mark `mark` holds its place in the draw order and the box it takes; what is drawn is
/// the character itself, as text or as its outlines.
#[derive(Clone, Debug, PartialEq)]
pub struct PlotText {
    /// Its place in [`DisplayList::marks`].
    pub mark: u32,
    pub glyph: PlacedGlyph,
}

/// A photo or logo among the marks.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    /// Its place in [`DisplayList::marks`].
    pub mark: u32,
    pub picture: Picture,
}

/// A picture.
#[derive(Clone, Debug, Default)]
pub struct DisplayList {
    pub marks: Vec<Mark>,
    /// The points of lines and dots.
    pub verts: Vec<Vec2>,
    /// The points of triangles.
    pub tris: Vec<Vec2>,
    /// For paper: the characters among the marks, in draw order.
    pub texts: Vec<PlotText>,
    /// The photos and logos among the marks, in draw order.
    pub pictures: Vec<Placed>,
    /// The box round all of it.
    pub bounds: Bounds2,
    /// Something was left out or simplified: the drawing is too big for one picture.
    pub truncated: bool,
    /// How many dashed lines were drawn solid for that reason; they count as `truncated` too.
    pub undashed: usize,
}

impl DisplayList {
    /// The photo or logo that mark `mark` is.
    pub fn picture(&self, mark: usize) -> Option<&Picture> {
        let at = self.pictures.binary_search_by_key(&mark, |p| p.mark as usize).ok()?;
        self.pictures.get(at).map(|p| &p.picture)
    }

    /// The points of a mark.
    pub fn points(&self, m: &Mark) -> &[Vec2] {
        let from = if matches!(m.kind, Kind::Tris | Kind::Mask) { &self.tris } else { &self.verts };
        let start = m.start as usize;
        from.get(start..start.saturating_add(m.len as usize)).unwrap_or_default()
    }
}

/// How much more one picture may hold.
struct Room {
    /// Points of lines and triangles.
    points: usize,
    /// Shapes drawn inside placed blocks, so blocks placed in blocks placed in blocks come to an end.
    in_blocks: usize,
    /// Dashes, gaps and dots.
    dashes: usize,
    /// Lines drawn solid for want of room.
    undashed: usize,
}

impl Room {
    fn new() -> Room {
        Room { points: 64_000_000, in_blocks: 2_000_000, dashes: 64_000_000, undashed: 0 }
    }

    /// Takes room for `n` dashes; false when there is not enough.
    fn dashes(&mut self, n: usize) -> bool {
        let left = self.dashes.checked_sub(n);
        self.dashes = left.unwrap_or(0);
        left.is_some()
    }
}

/// The picture of a whole drawing.
pub fn build(d: &Drawing, options: &Options) -> DisplayList {
    build_entities(d, d.model.iter().map(AsRef::as_ref), options)
}

/// The picture of some shapes: a selection, or what a command is about to draw.
pub fn build_entities<'a>(d: &Drawing, shapes: impl IntoIterator<Item = &'a Entity>, options: &Options) -> DisplayList {
    draw::draw(d, shapes, options)
}
