//! What is asked of the drawing of any symbol: its box, the grid of its points, and whether a newer version is there.

use super::*;
use ecad_model::Placement;

pub use crate::symbols::reps::update_available;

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

/// A connector side's word in the connector tool's prompts.
pub fn side_word(side: Side) -> &'static str {
    match side {
        Side::Socket => "Socket",
        Side::Plug => "Plug",
        Side::Both => "Both",
    }
}

/// The box on the page of definition `def` placed as `pl`: its lower left and its upper right corner. `None` when it has no
/// finite size.
pub fn placed_box(def: &Definition, pl: &Placement) -> Option<(Pt, Pt)> {
    let (lo, hi) = bounds(def);
    let corners = [lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)].map(|q| pl.apply(q));
    let (mut a, mut b) = (corners[0], corners[0]);
    for q in corners {
        a = Pt::new(a.x.min(q.x), a.y.min(q.y));
        b = Pt::new(b.x.max(q.x), b.y.max(q.y));
    }
    (a.is_finite() && b.is_finite()).then_some((a, b))
}

/// The lines `graphics` draw, each point taken `to` its place, a circle or an arc as short ones; texts and points left out.
pub(crate) fn drawn_lines<'a>(graphics: impl IntoIterator<Item = &'a ecad_model::Primitive>, to: impl Fn(Pt) -> Pt) -> Vec<(Pt, Pt)> {
    use ecad_model::Primitive as P;
    const CHORDS: u8 = 32;
    let round = |c: Pt, r: f64, from: f64, sweep: f64| -> Vec<Pt> {
        (0..=CHORDS)
            .map(|k| {
                let (s, co) = (from + sweep * f64::from(k) / f64::from(CHORDS)).sin_cos();
                Pt::new(c.x + r * co, c.y + r * s)
            })
            .collect()
    };
    let mut out = Vec::new();
    for g in graphics {
        let v = match g {
            P::Line { a, b } => vec![*a, *b],
            P::Polyline { vertices, closed, .. } => vertices.iter().chain(vertices.first().filter(|_| *closed)).copied().collect(),
            P::Circle { center, radius } => round(*center, *radius, 0.0, std::f64::consts::TAU),
            P::Arc { center, radius, start, end } => round(*center, *radius, *start, (end - start).rem_euclid(std::f64::consts::TAU)),
            P::Text { .. } | P::Point { .. } => continue,
        };
        out.extend(v.iter().zip(v.iter().skip(1)).map(|(a, b)| (to(*a), to(*b))));
    }
    out
}

/// Shape `p` of a page in the frame of a symbol that stands at `frame`, upright.
pub fn in_frame(p: &Primitive, frame: &ecad_model::Placement) -> Primitive {
    let k = 1.0 / frame.scale;
    let mut out = shifted(p, frame.origin);
    let m = |q: &mut Pt| *q = Pt::new(q.x * k, q.y * k);
    match &mut out {
        Primitive::Line { a, b } => [a, b].into_iter().for_each(m),
        Primitive::Polyline { vertices, .. } => vertices.iter_mut().for_each(m),
        Primitive::Arc { center, radius, .. } | Primitive::Circle { center, radius } => {
            m(center);
            *radius *= k;
        }
        Primitive::Text { at, height, .. } => {
            m(at);
            *height *= k;
        }
        Primitive::Point { at } => m(at),
    }
    out
}

/// `p` moved by `-o` (into the frame whose origin is `o`).
pub fn shifted(p: &Primitive, o: Pt) -> Primitive {
    let m = |q: Pt| Pt::new(q.x - o.x, q.y - o.y);
    match p.clone() {
        Primitive::Line { a, b } => Primitive::Line { a: m(a), b: m(b) },
        Primitive::Polyline { vertices, closed, bulges } => Primitive::Polyline { vertices: vertices.into_iter().map(m).collect(), closed, bulges },
        Primitive::Arc { center, radius, start, end } => Primitive::Arc { center: m(center), radius, start, end },
        Primitive::Circle { center, radius } => Primitive::Circle { center: m(center), radius },
        Primitive::Text { at, height, rotation, value, halign, valign, width } => {
            Primitive::Text { at: m(at), height, rotation, value, halign, valign, width }
        }
        Primitive::Point { at } => Primitive::Point { at: m(at) },
    }
}
