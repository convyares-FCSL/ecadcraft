// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.

//! A blank area: it has the colour of the page and hides what was drawn before it.
//!
//! # Semantics
//! - Its boundary and its holes are closed lines of straight pieces and arcs, or circles.
//! - A hole is not part of the area: what is behind shows through it. Holes lie inside the boundary and apart from each
//!   other; where outlines cross, every second area is blank, as in a fill.
//! - The line along the boundary and the holes is solid, and can be left out. The area is measured, picked and snapped to
//!   by these outlines either way.

use serde::{Deserialize, Serialize};

use super::{Circle, EntityKind, LwPolyline, Prim};
use crate::own::geom::{self, EPS, Mat3, PolyVertex, Polyline, Vec2};

/// A corner of a closed line, and how the piece from it to the next corner bends.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Corner {
    pub p: Vec2,
    /// The tangent of a quarter of the arc's angle, above 0 counter-clockwise; 0: straight.
    #[serde(default)]
    pub bulge: f64,
}

/// One closed line round a blank area or round a hole in it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "Written", into = "Written")]
pub enum Outline {
    Circle(geom::Circle),
    /// From corner to corner, and from the last to the first.
    Path(Vec<Corner>),
}

/// An [`Outline`] as it is written out: a straight one is just its points.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Written {
    Circle(geom::Circle),
    Points(Vec<Vec2>),
    Path(Vec<Corner>),
}

impl From<Outline> for Written {
    fn from(o: Outline) -> Self {
        let straight = o.is_straight();
        match o {
            Outline::Circle(c) => Written::Circle(c),
            Outline::Path(corners) if straight => Written::Points(corners.into_iter().map(|c| c.p).collect()),
            Outline::Path(corners) => Written::Path(corners),
        }
    }
}

impl From<Written> for Outline {
    fn from(w: Written) -> Self {
        match w {
            Written::Circle(c) => Outline::Circle(c),
            Written::Points(points) => points.into(),
            Written::Path(corners) => Outline::Path(corners),
        }
    }
}

impl From<Vec<Vec2>> for Outline {
    /// Straight from point to point. A last point that repeats the first closes the line and is not a corner.
    fn from(mut points: Vec<Vec2>) -> Self {
        if points.len() > 1 && points.first() == points.last() {
            points.pop();
        }
        Outline::Path(points.into_iter().map(|p| Corner { p, bulge: 0.0 }).collect())
    }
}

impl Outline {
    fn polyline(corners: &[Corner]) -> Polyline {
        Polyline { vertices: corners.iter().map(|c| PolyVertex::with_bulge(c.p, c.bulge)).collect(), closed: true }
    }

    /// Whether all its pieces are straight.
    pub fn is_straight(&self) -> bool {
        matches!(self, Outline::Path(corners) if corners.iter().all(|c| c.bulge == 0.0))
    }

    /// Its points, curves followed to within `tolerance`. The last is where the first is.
    pub fn points(&self, tolerance: f64) -> Vec<Vec2> {
        match self {
            Outline::Circle(c) => {
                let mut out = Vec::new();
                c.tessellate(tolerance, &mut out);
                out
            }
            Outline::Path(corners) => Self::polyline(corners).tessellate(tolerance),
        }
    }

    /// The line along it, as a shape of its own.
    pub fn line(&self) -> EntityKind {
        match self {
            Outline::Circle(c) => EntityKind::Circle(Circle { center: c.center.to3(0.0), radius: c.radius, fill: None }),
            Outline::Path(corners) => {
                EntityKind::LwPolyline(LwPolyline { vertices: Self::polyline(corners).vertices, closed: true, const_width: 0.0, fill: None })
            }
        }
    }

    fn is_finite(&self) -> bool {
        match self {
            Outline::Circle(c) => c.center.is_finite() && c.radius.is_finite(),
            Outline::Path(corners) => corners.iter().all(|c| c.p.is_finite() && c.bulge.is_finite()),
        }
    }

    fn transform(&mut self, m: &Mat3) {
        match self {
            Outline::Circle(c) => *c = geom::Circle::new(m.apply(c.center), c.radius * m.scale_factor()),
            Outline::Path(corners) => {
                for c in corners {
                    c.p = m.apply(c.p);
                    if m.is_mirroring() {
                        c.bulge = -c.bulge;
                    }
                }
            }
        }
    }

    /// Its corners, or the middle of a circle and its four quarters.
    fn grips(&self) -> Vec<Vec2> {
        match self {
            Outline::Circle(_) => self.line().grips(),
            Outline::Path(corners) => corners.iter().map(|c| c.p).collect(),
        }
    }

    fn drag(&mut self, grip: usize, to: Vec2) -> Option<()> {
        match self {
            Outline::Circle(c) if grip == 0 => c.center = to,
            Outline::Circle(c) => c.radius = Some(c.center.dist(to)).filter(|r| *r > EPS)?,
            Outline::Path(corners) => corners.get_mut(grip)?.p = to,
        }
        Some(())
    }
}

/// A closed area that hides what was drawn before it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wipeout {
    pub boundary: Outline,
    /// What is left out of the area.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<Outline>,
    /// Whether the line along the boundary and the holes is drawn.
    #[serde(default = "drawn", skip_serializing_if = "is_drawn")]
    pub line: bool,
}

fn drawn() -> bool {
    true
}

fn is_drawn(line: &bool) -> bool {
    *line
}

impl Wipeout {
    /// An area without holes, with its line.
    pub fn new(boundary: impl Into<Outline>) -> Self {
        Wipeout { boundary: boundary.into(), holes: Vec::new(), line: true }
    }

    /// The boundary, then the holes.
    pub fn outlines(&self) -> impl Iterator<Item = &Outline> {
        std::iter::once(&self.boundary).chain(&self.holes)
    }

    /// Whether `p` is in the blank area, curves followed to within `tolerance`; what lies in a hole is not.
    pub fn contains(&self, p: Vec2, tolerance: f64) -> bool {
        self.outlines().filter(|o| geom::point_in_polygon(&o.points(tolerance), p)).count() % 2 == 1
    }

    fn outlines_mut(&mut self) -> impl Iterator<Item = &mut Outline> {
        std::iter::once(&mut self.boundary).chain(&mut self.holes)
    }

    pub(super) fn is_finite(&self) -> bool {
        self.outlines().all(Outline::is_finite)
    }

    pub(super) fn prims(&self) -> Vec<Prim> {
        self.outlines().flat_map(|o| o.line().prims()).collect()
    }

    pub(super) fn transform(&mut self, m: &Mat3) {
        self.outlines_mut().for_each(|o| o.transform(m));
    }

    /// The grips of each outline in turn.
    pub(super) fn grips(&self) -> Vec<Vec2> {
        self.outlines().flat_map(Outline::grips).collect()
    }

    /// Moves one of its grips. `None`: there is no such grip, or the circle would have no size.
    pub(in crate::own) fn drag(&mut self, mut grip: usize, to: Vec2) -> Option<()> {
        for outline in self.outlines_mut() {
            let count = outline.grips().len();
            match grip.checked_sub(count) {
                Some(after) => grip = after,
                None => return outline.drag(grip, to),
            }
        }
        None
    }
}
