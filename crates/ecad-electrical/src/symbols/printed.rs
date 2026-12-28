//! Each starter's printed size: what a definition draws on paper.
//!
//! # Semantics
//! - [`super::graphics`] draws every starter on a 10 mm design grid: a contact 20 mm from point to point, poles 10 mm
//!   apart. [`printed`] maps each one to the size measured on printed A3 reference schematics, kind by kind, so a
//!   placed symbol is the size a person expects on paper.
//! - Most kinds print at half their design size: a contact, a coil or a lamp is 10 mm point to point, poles 5 mm
//!   apart. A breaker prints 15 mm point to point, an RCBO or RCD 20. A few kinds are drawn anew at their measured
//!   size: the coil, SSR input and valve bodies (5 × 2.5), the fuse (2 × 4), the power supply (a 15 mm box with its
//!   points on it), the motor (Ø 12), the transformer (two Ø 11 circles, 20 mm point to point), the terminal (Ø 2)
//!   and the continuation arrow.
//! - Every connection point stays on the 5 mm point grid ([`super::graphics::POINT_GRID_MM`]). A kind whose half size
//!   would put a point between grid lines keeps that direction's design size (a change-over contact's width, a fuse
//!   bank's height) or is moved by a grid step.
//! - An electronic circuit protector, PLC slots and channels, connector bodies and pins are already at the reference's pitch and print as drawn.
//!
//! This module excludes the drawings themselves ([`super::graphics`]) and text sizes (the text styles).

use super::graphics::{line, poly, rect, text};
use super::*;
use ecad_model::{Compass, PointKey};

/// How a kind's design drawing maps to paper: `x' = sx·x + dx`, `y' = sy·y + dy`.
#[derive(Debug, Clone, Copy)]
struct Fit {
    sx: f64,
    sy: f64,
    dx: f64,
    dy: f64,
}

const HALF: Fit = Fit { sx: 0.5, sy: 0.5, dx: 0.0, dy: 0.0 };
const AS_DRAWN: Fit = Fit { sx: 1.0, sy: 1.0, dx: 0.0, dy: 0.0 };

/// The radius of a terminal's circle on paper (Ø 2).
pub(crate) const TERMINAL_RADIUS: f64 = 1.0;

/// The fit of a kind not drawn anew.
fn fit(s: &Starter) -> Fit {
    if matches!(s.family, ecad_model::SymbolFamily::Connectors | ecad_model::SymbolFamily::Plc) || crate::plc::channels::cell_type(s).is_some() {
        return AS_DRAWN;
    }
    let k = s.key;
    if k.protector_channels().is_some() {
        return AS_DRAWN;
    }
    if matches!(k, K::Mcb1 | K::Mcb2 | K::Mcb3 | K::Mpcb3) {
        // A breaker: 15 mm from point to point, the line side on the grid line above the origin's.
        Fit { sy: 0.75, dy: 2.5, ..HALF }
    } else if matches!(k, K::Rcbo2 | K::Rcd2 | K::Rcd4) || k.fuse_bank_ways().is_some() {
        // An RCBO or RCD keeps its 20 mm length, a fuse bank its 35 mm height; poles and outputs 5 mm apart.
        Fit { sy: 1.0, ..HALF }
    } else if matches!(k, K::Co | K::Swco | K::Prox3 | K::Tc | K::Photo3 | K::Pressuretx | K::Flowtx | K::Leveltx | K::Gastx | K::Rtd3) {
        // Points 5 mm apart across stay so.
        Fit { sx: 1.0, ..HALF }
    } else if k == K::Power4 {
        // Four poles at the half pitch, moved a step so the first sits on a grid line.
        Fit { dx: 2.5, ..HALF }
    } else {
        HALF
    }
}

/// The graphics and connection points of starter `s` as printed.
pub(super) fn printed(s: &Starter) -> (Vec<Primitive>, Vec<ConnectionPointDef>) {
    let (g, c) = (graphics(s.key), connection_points(s.key));
    if let Some(drawn) = drawn_anew(s.key, &c) {
        return drawn;
    }
    if crate::terminal_strips::terminal_blocks::is_level_starter(s.key) && !matches!(s.key, K::TerminalBlockFuse | K::TerminalBlockDisconnect) {
        // A multi-level terminal block keeps its 5 mm level pitch; each level's circle is a terminal's.
        let g = g
            .into_iter()
            .map(|p| if let Primitive::Circle { center, .. } = p { Primitive::Circle { center, radius: TERMINAL_RADIUS } } else { p })
            .collect();
        return (g, c);
    }
    let f = fit(s);
    let m = |q: Pt| Pt::new(q.x * f.sx + f.dx, q.y * f.sy + f.dy);
    let k = f.sx.min(f.sy);
    let g = g
        .into_iter()
        .map(|p| match p {
            Primitive::Line { a, b } => Primitive::Line { a: m(a), b: m(b) },
            Primitive::Polyline { vertices, closed, bulges } => Primitive::Polyline {
                vertices: vertices.into_iter().map(m).collect(),
                closed,
                // A fit that flips one axis is a mirror: the arcs turn the other way.
                bulges: if f.sx * f.sy < 0.0 { bulges.mirrored() } else { bulges },
            },
            Primitive::Circle { center, radius } => Primitive::Circle { center: m(center), radius: radius * k },
            Primitive::Arc { center, radius, start, end } => Primitive::Arc { center: m(center), radius: radius * k, start, end },
            Primitive::Text { at, height, rotation, value, halign, valign, width } => {
                Primitive::Text { at: m(at), height: height * k, rotation, value, halign, valign, width: width.map(|w| w * k) }
            }
            Primitive::Point { at } => Primitive::Point { at: m(at) },
        })
        .collect();
    let c = c
        .into_iter()
        .map(|mut d| {
            d.at = m(d.at);
            d
        })
        .collect();
    (g, c)
}

/// The texts a starter places itself: beside each channel of an electronic circuit protector, right of its contact, the
/// current it is set to.
pub(super) fn texts(key: StarterKey, c: &[ConnectionPointDef]) -> Vec<ecad_model::TextSlot> {
    if key.protector_channels().is_none() {
        return Vec::new();
    }
    let channel = |d: &&ConnectionPointDef| d.key.as_def().is_some_and(ecad_model::naming::words::is_digits);
    let slot = |d: &ConnectionPointDef| ecad_model::TextSlot {
        text: ecad_model::SlotText::PointRating(d.key.to_string()),
        at: Pt::new(d.at.x + 1.5, 2.5),
        h: Default::default(),
        v: Default::default(),
        rotation: Default::default(),
    };
    c.iter().filter(channel).map(slot).collect()
}

/// `c` with each point named in `spots` moved there.
fn placed(c: &[ConnectionPointDef], spots: &[(&str, f64, f64)]) -> Vec<ConnectionPointDef> {
    c.iter()
        .cloned()
        .map(|mut d| {
            let key = d.key.to_string();
            if let Some((_, x, y)) = spots.iter().find(|(k, _, _)| key.as_str() == *k) {
                d.at = Pt::new(*x, *y);
            }
            d
        })
        .collect()
}

fn circle(x: f64, y: f64, r: f64) -> Primitive {
    Primitive::Circle { center: Pt::new(x, y), radius: r }
}

/// Where a vertical lead at `x` meets a circle of radius `r` centred at `(0, cy)`, on its top (`up`) or bottom.
fn meets(x: f64, r: f64, cy: f64, up: bool) -> (f64, f64) {
    let h = (r * r - x * x).max(0.0).sqrt();
    (x, if up { cy + h } else { cy - h })
}

/// A terminal's four connection points, on the top, right, bottom and left of its circle, each with the label of its
/// one point in `c` (`1`). A wire ends on the circle, never inside it.
fn edges(c: &[ConnectionPointDef]) -> Vec<ConnectionPointDef> {
    let label = c.first().and_then(|d| d.label.clone());
    let r = TERMINAL_RADIUS;
    [(Compass::N, 0.0, r), (Compass::E, r, 0.0), (Compass::S, 0.0, -r), (Compass::W, -r, 0.0)]
        .into_iter()
        .map(|(side, x, y)| ConnectionPointDef {
            key: PointKey::Edge(side),
            label: label.clone(),
            at: Pt::new(x, y),
            accepts: Default::default(),
            polarity: None,
            role: None,
        })
        .collect()
}

/// The bridges of a terminal drawn with four points: its four points are one net. `None` for any other kind.
pub(super) fn bridges(key: StarterKey) -> Option<Vec<Vec<PointKey>>> {
    matches!(key, K::TerminalBlock | K::TerminalBlockPe)
        .then(|| vec![[Compass::N, Compass::E, Compass::S, Compass::W].into_iter().map(PointKey::Edge).collect()])
}

/// A coil-like body 5 × 2.5 with its leads to points 10 mm apart.
fn body() -> Vec<Primitive> {
    vec![rect((-2.5, -1.25), (2.5, 1.25)), line((0.0, 1.25), (0.0, 5.0)), line((0.0, -1.25), (0.0, -5.0))]
}

/// The kinds drawn anew at their measured size; `None` for the others.
fn drawn_anew(key: StarterKey, c: &[ConnectionPointDef]) -> Option<(Vec<Primitive>, Vec<ConnectionPointDef>)> {
    let ends = |a: &str, b: &str| placed(c, &[(a, 0.0, 5.0), (b, 0.0, -5.0)]);
    let drawn = if key == K::Coil {
        (body(), ends("A1", "A2"))
    } else if key == K::Ssrin {
        let mut g = body();
        g.extend([poly(&[(-1.0, 0.6), (1.0, 0.6), (0.0, -0.6)], true), line((-1.0, -0.6), (1.0, -0.6))]);
        (g, ends("A1", "A2"))
    } else if key == K::Valve {
        let mut g = body();
        g.extend([line((2.5, 0.0), (3.5, 0.0)), poly(&[(3.5, 1.25), (6.0, -1.25), (6.0, 1.25), (3.5, -1.25)], true)]);
        (g, ends("A1", "A2"))
    } else if key == K::Fuse {
        (vec![rect((-1.0, -2.0), (1.0, 2.0)), line((0.0, 5.0), (0.0, -5.0))], ends("1", "2"))
    } else if key == K::Psu {
        (
            vec![rect((-7.5, -5.0), (7.5, 10.0)), line((-7.5, -5.0), (7.5, 10.0)), text((-6.5, 6.0), 2.5, "~"), text((3.5, -4.0), 2.5, "=")],
            placed(c, &[("L", -5.0, 10.0), ("N", 0.0, 10.0), ("PE", 5.0, 10.0), ("+", 0.0, -5.0), ("-", 5.0, -5.0)]),
        )
    } else if matches!(key, K::Motor3 | K::Motor1 | K::Motordc) {
        let r = 6.0;
        let three = key == K::Motor3;
        let (runs_on, [first, second]) = if three {
            ("3~", ["U1", "V1"])
        } else if key == K::Motordc {
            ("=", ["A1", "A2"])
        } else {
            ("1~", ["U1", "U2"])
        };
        let mut g = vec![circle(0.0, 0.0, r), text((-1.2, -0.3), 3.0, "M"), text((-1.5, -3.6), 1.8, runs_on)];
        let xs: &[f64] = if three { &[-5.0, 0.0, 5.0] } else { &[0.0, 5.0] };
        g.extend(xs.iter().map(|x| line((*x, 10.0), meets(x * 0.6, r, 0.0, true))));
        g.push(poly(&[(10.0, 10.0), (10.0, 0.0), (r, 0.0)], false));
        let spots: &[(&str, f64, f64)] = if three {
            &[(first, -5.0, 10.0), (second, 0.0, 10.0), ("W1", 5.0, 10.0), ("PE", 10.0, 10.0)]
        } else {
            &[(first, 0.0, 10.0), (second, 5.0, 10.0), ("PE", 10.0, 10.0)]
        };
        (g, placed(c, spots))
    } else if key == K::Trafo {
        let r = 5.5;
        let (top, bottom) = (meets(5.0, r, 3.5, true).1, meets(5.0, r, -3.5, false).1);
        let mut g = vec![circle(0.0, 3.5, r), circle(0.0, -3.5, r)];
        for x in [-5.0, 5.0] {
            g.extend([line((x, 10.0), (x, top)), line((x, -10.0), (x, bottom))]);
        }
        (g, placed(c, &[("1U1", -5.0, 10.0), ("1U2", 5.0, 10.0), ("2U1", -5.0, -10.0), ("2U2", 5.0, -10.0)]))
    } else if key == K::TerminalBlock {
        (vec![circle(0.0, 0.0, TERMINAL_RADIUS)], edges(c))
    } else if key == K::TerminalBlockPe {
        (
            vec![circle(0.0, 0.0, TERMINAL_RADIUS), line((1.8, -0.9), (1.8, 0.9)), line((2.4, -0.6), (2.4, 0.6)), line((3.0, -0.3), (3.0, 0.3))],
            edges(c),
        )
    } else if key == K::ContinuationFilled {
        // The same arrow with a solid head.
        (super::graphics::filled_arrow(5.0, 1.25, 2.5), c.to_vec())
    } else if key == K::Continuation {
        // An arrow 2.5 mm wide on a 5 mm stem (its tip is on the grid: the second place to land the point).
        (vec![line((0.0, 0.0), (0.0, -5.0)), poly(&[(-1.25, -2.5), (0.0, -5.0), (1.25, -2.5)], false)], c.to_vec())
    } else {
        return None;
    };
    Some(drawn)
}
