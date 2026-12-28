// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! The characters of font files as triangles, simpler the smaller they are drawn. Each is worked out once per size step
//! and kept with its face.

use std::sync::Arc;

use super::areas::{FillRule, filled};
use crate::own::geom::{Bounds2, Vec2};
use crate::own::text::{Detail, Glyph, PlacedGlyph};

/// The most points of a character that is filled.
const MAX_GLYPH_POINTS: usize = 16_384;

/// The detail to draw `g` with where a pixel is `pixel` page units, so nothing is off by more than a quarter of one;
/// 0 in print, for all of it.
pub(super) fn detail(g: &PlacedGlyph, pixel: f64) -> Detail {
    let em = g.x.len().hypot(g.y.len());
    if !(pixel > 0.0 && pixel.is_finite() && em.is_finite() && em > 0.0) {
        return Detail::Full;
    }
    if em <= pixel * 2.0 {
        return Detail::Box;
    }
    let within = pixel * 250.0 / em;
    if within < 0.0625 { Detail::Full } else { Detail::Within((within.log2().floor() as i32).clamp(-4, 16)) }
}

/// The triangles of a character, in thousandths of the em.
pub(super) fn triangles(g: &PlacedGlyph, detail: Detail) -> Arc<Vec<Vec2>> {
    g.face.filled(g.id, detail, |glyph| fill(glyph, detail).unwrap_or_default())
}

fn fill(glyph: &Glyph, detail: Detail) -> Option<Vec<Vec2>> {
    if glyph.outlines.iter().map(Vec::len).sum::<usize>() > MAX_GLYPH_POINTS {
        return None;
    }
    // Outlines that overlap are filled where they do: some fonts draw a stroke over another.
    match detail {
        Detail::Full => filled(&glyph.outlines, FillRule::NonZero),
        Detail::Within(step) => {
            let simple: Vec<_> = glyph.outlines.iter().map(|o| simplified(o, 2f64.powi(step))).collect();
            filled(&simple, FillRule::NonZero)
        }
        Detail::Box => {
            let Bounds2 { min, max } = glyph.bounds;
            let [a, b, c, d] = [min, Vec2::new(max.x, min.y), max, Vec2::new(min.x, max.y)];
            Some(if glyph.bounds.is_empty() { Vec::new() } else { vec![a, b, c, a, c, d] })
        }
    }
}

/// A closed outline with the points left out that lie within `near` of the line without them. One that would lose its
/// area is kept as it is.
fn simplified(outline: &[Vec2], near: f64) -> Vec<Vec2> {
    let mut keep = vec![false; outline.len()];
    let mut left = vec![(0, outline.len().saturating_sub(1))];
    while let Some((from, to)) = left.pop() {
        for i in [from, to] {
            if let Some(k) = keep.get_mut(i) {
                *k = true;
            }
        }
        let (Some(a), Some(b)) = (outline.get(from), outline.get(to)) else { continue };
        let line = crate::own::geom::Line::new(*a, *b);
        let within = outline.iter().enumerate().take(to).skip(from + 1).map(|(i, p)| (i, line.dist(*p)));
        if let Some((far, _)) = within.filter(|(_, d)| *d > near).max_by(|a, b| a.1.total_cmp(&b.1)) {
            left.extend([(from, far), (far, to)]);
        }
    }
    let out: Vec<Vec2> = outline.iter().zip(keep).filter_map(|(p, keep)| keep.then_some(*p)).collect();
    if out.len() > 3 { out } else { outline.to_vec() }
}
