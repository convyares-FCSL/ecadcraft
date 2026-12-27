//! What fills a closed shape: one colour, lines at 45°, or dots.
//!
//! # Semantics
//! - A fill lies under the whole drawing, so filling a shape hides nothing. One that is in place is drawn where its shape is
//!   in the draw order instead, and covers what is under it.
//! - A fill belongs to its shape, so it moves and copies with it. An open polyline has no inside and draws none.
//! - The spacing is measured on the page, whatever scale the shape is drawn at. Lines and dots start from the lower left
//!   corner of the box round the shape.
//! - Where an outline crosses itself, every second area is filled.

use serde::{Deserialize, Serialize};

use super::EntityKind;
use super::color::Color;
use crate::own::geom::{self, Bounds2, Vec2};

/// The closest lines and dots may be.
pub const MIN_SPACING: f64 = 0.1;
/// How big a dot is across.
pub const DOT: f64 = 0.3;
/// The most lines, or rows of dots, over one shape, and the most dots.
const MOST_ROWS: f64 = 20_000.0;
const MOST_DOTS: usize = 200_000;

/// The fill of a closed shape.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fill {
    pub pattern: FillPattern,
    pub color: Color,
    /// Drawn at its shape's place in the draw order; else under the whole drawing.
    pub in_place: bool,
}

/// How a fill covers the shape.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FillPattern {
    Solid,
    /// Lines rising to the right at 45°, `spacing` apart.
    Lines {
        spacing: f64,
    },
    /// Dots in rows, `spacing` apart both ways.
    Dots {
        spacing: f64,
    },
}

impl EntityKind {
    /// Its fill, when it is closed and has one.
    pub fn fill(&self) -> Option<Fill> {
        match self {
            EntityKind::Circle(c) => c.fill,
            EntityKind::LwPolyline(p) => p.fill.filter(|_| p.closed),
            _ => None,
        }
    }

    /// Whether it can have a fill.
    pub fn takes_fill(&self) -> bool {
        matches!(self, EntityKind::Circle(_)) || matches!(self, EntityKind::LwPolyline(p) if p.closed)
    }

    /// Fills it, or takes its fill away. False: it can't have one, and is as it was.
    pub fn set_fill(&mut self, fill: Option<Fill>) -> bool {
        match self {
            EntityKind::Circle(c) => c.fill = fill,
            EntityKind::LwPolyline(p) if p.closed => p.fill = fill,
            _ => return false,
        }
        true
    }

    /// The outline a fill lies in, curves followed to `tolerance`. Nothing for a shape that can't have one.
    pub fn fill_outline(&self, tolerance: f64) -> Vec<Vec2> {
        let mut out = Vec::new();
        match self {
            EntityKind::Circle(c) => geom::Circle::new(c.center.xy(), c.radius).tessellate(tolerance, &mut out),
            EntityKind::LwPolyline(p) if p.closed => out = p.outline().tessellate(tolerance),
            _ => {}
        }
        out
    }
}

/// The stretches of the lines running along `along` that lie inside `outline`, `spacing` apart. Each is where it lies
/// across `along`, and from where to where along it. `None`: too many, or a size that is no number.
fn rows(outline: &[Vec2], along: Vec2, spacing: f64) -> Option<Vec<(f64, f64, f64)>> {
    let from = Bounds2::from_points(outline.iter().copied()).min;
    let across = along.perp();
    let at = |p: &Vec2| ((*p - from).dot(across), (*p - from).dot(along));
    let (low, high) = outline.iter().map(|p| at(p).0).fold((f64::MAX, f64::MIN), |(l, h), v| (l.min(v), h.max(v)));
    if !(spacing > 0.0 && (high - low) / spacing <= MOST_ROWS && outline.iter().all(|p| p.is_finite())) {
        return None;
    }
    let mut crossings: Vec<(i64, f64)> = Vec::new();
    for (a, b) in outline.iter().zip(outline.iter().cycle().skip(1)) {
        let ((va, ta), (vb, tb)) = (at(a), at(b));
        // Half open, so a line through a corner counts it once.
        let (first, last) = ((va.min(vb) / spacing).ceil() as i64, (va.max(vb) / spacing).ceil() as i64);
        if crossings.len() + usize::try_from(last - first).unwrap_or(0) > MOST_DOTS {
            return None;
        }
        crossings.extend((first..last).map(|k| (k, ta + (tb - ta) * ((k as f64 * spacing - va) / (vb - va)))));
    }
    crossings.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let pairs = crossings.as_chunks::<2>().0.iter();
    Some(pairs.filter(|[a, b]| b.1 > a.1).map(|[a, b]| (a.0 as f64 * spacing, a.1, b.1)).collect())
}

/// The lines of a [`FillPattern::Lines`] inside `outline`; `None`: too many to draw.
pub fn fill_lines(outline: &[Vec2], spacing: f64) -> Option<Vec<[Vec2; 2]>> {
    let from = Bounds2::from_points(outline.iter().copied()).min;
    let along = Vec2::new(1.0, 1.0).normalized();
    let line = |(v, a, b): (f64, f64, f64)| [a, b].map(|t| from + along.perp() * v + along * t);
    Some(rows(outline, along, spacing)?.into_iter().map(line).collect())
}

/// The middles of the dots of a [`FillPattern::Dots`] inside `outline`; `None`: too many to draw.
pub fn fill_dots(outline: &[Vec2], spacing: f64) -> Option<Vec<Vec2>> {
    let from = Bounds2::from_points(outline.iter().copied()).min;
    let mut out = Vec::new();
    for (v, a, b) in rows(outline, Vec2::X, spacing)? {
        let (first, last) = ((a / spacing).ceil(), (b / spacing).ceil());
        if last - first > (MOST_DOTS - out.len()) as f64 {
            return None;
        }
        out.extend((first as i64..last as i64).map(|k| from + Vec2::new(k as f64 * spacing, v)));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square with a notch cut into its right side.
    fn notched() -> Vec<Vec2> {
        [(0.0, 0.0), (20.0, 0.0), (20.0, 8.0), (10.0, 8.0), (10.0, 12.0), (20.0, 12.0), (20.0, 20.0), (0.0, 20.0)]
            .map(|(x, y)| Vec2::new(x, y))
            .to_vec()
    }

    fn inside(p: Vec2) -> bool {
        let near = |v: f64| (-1e-9..=20.0 + 1e-9).contains(&v);
        near(p.x) && near(p.y) && !(p.x > 10.0 + 1e-9 && p.y > 8.0 + 1e-9 && p.y < 12.0 - 1e-9)
    }

    #[test]
    fn lines_and_dots_stay_inside_the_outline() {
        let lines = fill_lines(&notched(), 1.5).unwrap();
        assert!(lines.len() > 10);
        for [a, b] in lines {
            assert!(inside(a) && inside(b) && inside((a + b) * 0.5), "{a:?} {b:?}");
        }
        let dots = fill_dots(&notched(), 1.5).unwrap();
        assert!(dots.len() > 50 && dots.iter().all(|p| inside(*p)));
    }

    #[test]
    fn a_spacing_that_would_draw_too_much_is_refused() {
        for spacing in [0.0, -1.0, 1e-9, f64::NAN] {
            assert!(fill_lines(&notched(), spacing).is_none() && fill_dots(&notched(), spacing).is_none(), "{spacing}");
        }
    }

    #[test]
    fn an_empty_or_flat_outline_has_nothing_to_fill() {
        for outline in [vec![], vec![Vec2::ZERO], vec![Vec2::ZERO, Vec2::new(5.0, 5.0)]] {
            assert!(fill_lines(&outline, 1.0).is_none_or(|l| l.is_empty()));
        }
    }
}
