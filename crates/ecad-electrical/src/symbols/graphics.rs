//! What is asked of the drawing of any symbol: its box, the grid of its points, and whether a newer version is there.

use super::*;

pub(super) fn p(x: f64, y: f64) -> Pt {
    Pt::new(x, y)
}

/// The local bounding box of a definition's graphics and terminals (text counted at its insertion
/// point and height). `(0,0)`–`(0,0)` for an empty definition.
pub fn bounds(d: &Definition) -> (Pt, Pt) {
    let mut lo = p(f64::INFINITY, f64::INFINITY);
    let mut hi = p(f64::NEG_INFINITY, f64::NEG_INFINITY);
    let mut add = |q: Pt| {
        if q.is_finite() {
            lo = p(lo.x.min(q.x), lo.y.min(q.y));
            hi = p(hi.x.max(q.x), hi.y.max(q.y));
        }
    };
    for g in &d.graphics {
        match &g.shape {
            Primitive::Line { a, b } => {
                add(*a);
                add(*b);
            }
            Primitive::Polyline { vertices, .. } => vertices.iter().for_each(|v| add(*v)),
            Primitive::Circle { center, radius } | Primitive::Arc { center, radius, .. } => {
                add(p(center.x - radius, center.y - radius));
                add(p(center.x + radius, center.y + radius));
            }
            Primitive::Text { at, height, value, .. } => {
                add(*at);
                add(p(at.x + height * 0.8 * value.chars().count() as f64, at.y + height));
            }
            Primitive::Point { at } => add(*at),
        }
    }
    for t in &d.connection_points {
        add(t.at);
    }
    if !(lo.is_finite() && hi.is_finite()) {
        return (p(0.0, 0.0), p(0.0, 0.0));
    }
    (lo, hi)
}

/// The point grid of the builder, the default of `symbol.point_grid`.
pub const POINT_GRID_MM: f64 = 5.0;

/// Whether placed copy `rep` shows an older version than its lineage's newest.
pub fn update_available(doc: &Document, rep: ecad_model::RepresentationId) -> Option<(DefinitionId, u64, u64)> {
    let r = doc.representations().get(&rep)?;
    let (d, _) = crate::devices::tags::rep_definition(doc, r)?;
    let o = d.origin.as_ref().filter(|o| o.library == PROJECT_SYMBOLS)?;
    let n = newest(doc, o.definition)?;
    (n.seq > o.library_seq).then_some((n.id, o.library_seq, n.seq))
}

/// A connector side's word in the connector tool's prompts.
pub fn side_word(side: Side) -> &'static str {
    match side {
        Side::Socket => "Socket",
        Side::Plug => "Plug",
        Side::Both => "Both",
    }
}
