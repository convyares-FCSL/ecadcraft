// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! A line, arc, circle or polyline as one path: how far along it a point is, and the stretch between two places on it.

use crate::own::doc::{self, EntityKind, LwPolyline};
use crate::own::geom::{Arc, Line, PI, PolyVertex, Segment, TAU, Vec2, arc_to_bulge, intersect_segments, norm_angle};

pub(super) struct Path {
    pub(super) segments: Vec<Segment>,
    pub(super) closed: bool,
}

/// The place on a path nearest a point.
#[derive(Clone, Copy)]
pub(super) struct Place {
    /// Along the path from its start.
    pub(super) length: f64,
    /// Which segment, and how far along that, 0 to 1.
    pub(super) segment: usize,
    pub(super) along: f64,
    /// From the point asked for.
    pub(super) distance: f64,
}

impl Path {
    /// `None` for a shape that isn't one, or has no length.
    pub(super) fn of(k: &EntityKind) -> Option<Path> {
        let arc = |center, radius, start, end| Segment::Arc { arc: Arc::new(center, radius, start, end), ccw: true };
        let (segments, closed) = match k {
            EntityKind::Line(l) => (vec![Segment::Line(Line::new(l.a.xy(), l.b.xy()))], false),
            EntityKind::Arc(a) => (vec![arc(a.center.xy(), a.radius, a.start, a.end)], false),
            EntityKind::Circle(c) => (vec![arc(c.center.xy(), c.radius, 0.0, PI), arc(c.center.xy(), c.radius, PI, TAU)], true),
            EntityKind::LwPolyline(p) => (p.outline().segments(), p.closed),
            _ => return None,
        };
        Some(Path { segments, closed }).filter(|p| p.len() > 0.0)
    }

    pub(super) fn len(&self) -> f64 {
        self.segments.iter().map(Segment::len).sum()
    }

    /// Each segment, and the length before it.
    pub(super) fn measured(&self) -> impl Iterator<Item = (f64, &Segment)> {
        self.segments.iter().scan(0.0, |at, s| {
            let before = *at;
            *at += s.len();
            Some((before, s))
        })
    }

    pub(super) fn nearest(&self, p: Vec2) -> Place {
        let mut best = Place { length: 0.0, segment: 0, along: 0.0, distance: f64::INFINITY };
        for (segment, (before, s)) in self.measured().enumerate() {
            let on = s.closest(p);
            if on.dist(p) < best.distance {
                let along = along(s, on);
                best = Place { length: before + along * s.len(), segment, along, distance: on.dist(p) };
            }
        }
        best
    }

    /// The point this far along it.
    pub(super) fn at(&self, length: f64) -> Option<Vec2> {
        let (before, s) = self.measured().filter(|(_, s)| s.len() > 0.0).take_while(|(before, _)| *before <= length).last()?;
        Some(s.at(((length - before) / s.len()).clamp(0.0, 1.0)))
    }

    /// How far along it `edges` cross it.
    pub(super) fn crossings(&self, edges: &[Segment]) -> Vec<f64> {
        let on = |(before, s): (f64, &Segment)| {
            let crossed = edges.iter().flat_map(|e| intersect_segments(s, e));
            crossed.map(|x| before + along(s, x) * s.len()).collect::<Vec<_>>()
        };
        self.measured().flat_map(on).collect()
    }

    /// The corners from `a` to `b` along it. On a closed one `b` may lie past the start, up to once more round.
    fn corners(&self, a: f64, b: f64) -> Vec<PolyVertex> {
        let mut out: Vec<PolyVertex> = Vec::new();
        let round = if self.closed { self.len() } else { f64::INFINITY };
        let twice = self.measured().chain(self.measured().map(|(at, s)| (at + round, s)));
        for (at, s) in twice {
            let len = s.len();
            if at + len <= a + 1e-12 || at >= b - 1e-12 || len <= 1e-15 {
                continue;
            }
            let [from, to] = [a, b].map(|d| ((d - at) / len).clamp(0.0, 1.0));
            let bulge = match s {
                Segment::Line(_) => 0.0,
                Segment::Arc { arc, ccw } => arc_to_bulge(arc.sweep() * (to - from)) * if *ccw { 1.0 } else { -1.0 },
            };
            match out.last_mut() {
                Some(last) if last.p.near(s.at(from), 1e-9) => last.bulge = bulge,
                _ => out.push(PolyVertex::with_bulge(s.at(from), bulge)),
            }
            out.push(PolyVertex::new(s.at(to)));
        }
        out
    }

    /// The stretch of `k`, whose path this is, from `a` to `b` along it, `b` as for [`Path::corners`]; `None` when it has no
    /// length. It keeps the width of a polyline that has one.
    pub(super) fn part(&self, k: &EntityKind, a: f64, b: f64) -> Option<EntityKind> {
        if b - a <= 1e-12 {
            return None;
        }
        let whole = self.len();
        Some(match k {
            EntityKind::Line(l) => {
                let at = |d: f64| {
                    if d <= 0.0 {
                        l.a
                    } else if d >= whole {
                        l.b
                    } else {
                        l.a.xy().lerp(l.b.xy(), d / whole).to3(l.a.z)
                    }
                };
                EntityKind::Line(doc::Line { a: at(a), b: at(b) })
            }
            EntityKind::Arc(arc) => {
                let at = |d: f64| {
                    if d <= 0.0 {
                        arc.start
                    } else if d >= whole {
                        arc.end
                    } else {
                        arc.start + d / arc.radius
                    }
                };
                EntityKind::Arc(doc::Arc { start: at(a), end: at(b), ..arc.clone() })
            }
            EntityKind::Circle(c) => {
                let [start, end] = [a, b].map(|d| norm_angle(d / c.radius));
                EntityKind::Arc(doc::Arc { center: c.center, radius: c.radius, start, end })
            }
            EntityKind::LwPolyline(p) => {
                let vertices = self.corners(a, b);
                if vertices.len() < 2 {
                    return None;
                }
                EntityKind::LwPolyline(LwPolyline { vertices, closed: false, const_width: p.const_width, fill: None })
            }
            _ => return None,
        })
    }
}

/// How far along `s` the point `p` on it is, 0 to 1. One just off an end of an arc is at that end.
pub(super) fn along(s: &Segment, p: Vec2) -> f64 {
    match s {
        Segment::Line(l) => l.param_of(p).clamp(0.0, 1.0),
        Segment::Arc { arc, ccw } => {
            let turned = norm_angle(arc.center.angle_to(p) - arc.start);
            let sweep = arc.sweep().max(1e-15);
            let past = turned - sweep;
            let t = if past <= 0.0 {
                turned / sweep
            } else if past < TAU - turned {
                1.0
            } else {
                0.0
            };
            if *ccw { t } else { 1.0 - t }
        }
    }
}

/// The segment as a shape.
pub(super) fn shape(s: &Segment) -> EntityKind {
    match s {
        Segment::Line(l) => EntityKind::Line(doc::Line { a: l.a.to3(0.0), b: l.b.to3(0.0) }),
        Segment::Arc { arc, .. } => EntityKind::Arc(doc::Arc { center: arc.center.to3(0.0), radius: arc.radius, start: arc.start, end: arc.end }),
    }
}
