//! A route: a line a person draws on a page.
//!
//! # Semantics
//! - A [`Route`] is drawing: a polyline on one page, from its first point to its last. Its two
//!   [`RouteEnd`]s say what each end lands on: a connection point, another route (a T), or
//!   nothing.
//! - Routes decide which connection points are on one net, nothing more. The physical wires run
//!   between connection points and are kept apart from the routes that draw them.
//! - A line with a free end carries no wire; the potential chosen for it is kept on the route until the wire
//!   it becomes takes it.
//! - A route has at least two points, every coordinate finite. An end on another route names a
//!   route other than itself.
//!
//! This module excludes how routes are drawn and edited (ecad-electrical, ecad-engine) and the
//! nets they make (connectivity).

use ecad_merge_derive::Merge3;
use serde::{Deserialize, Serialize};

use crate::geometry::geom::Pt;
use crate::naming::id::{ConnectionPointId, PageId, RouteId};

/// Most points of one route.
pub const MAX_POINTS: usize = 4096;

/// A line drawn on a page (stored intent).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Merge3)]
#[serde(deny_unknown_fields)]
pub struct Route {
    /// The page it is drawn on.
    pub page: PageId,
    /// Its points in order, the first and the last being its ends.
    #[merge(label = "drawn differently on both")]
    pub points: Vec<Pt>,
    /// What its first and its last point land on.
    pub ends: [RouteEnd; 2],
    /// The potential chosen for the line while it has a free end and carries no wire yet (`24V`), as the person
    /// chose it. The wire it becomes takes it, and it is cleared then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(show = crate::merge::shown::potential)]
    pub potential: Option<crate::naming::id::PotentialId>,
    /// Where its wire labels sit: millimetres along the route from its first point. The first is its number's own place
    /// (`textplace`, a drag), the others are copies of the number in the order they were made; for a cable drawn as text
    /// there is one for each leg a person moved a label on, a place belonging to the leg it lies on. Left out for the
    /// automatic places; a place no longer on the route is ignored.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[merge(label = "label place")]
    pub label_at: Vec<f64>,
    /// How its wire number is drawn, chosen for this line: above it or inline. Left out where it follows its wire's type
    /// and the project's setting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(label = "label form")]
    pub label_form: Option<crate::connectivity::wiring::LabelForm>,
    /// Where the length of the cable drawn as text along it sits (`LEN = 5m`): millimetres along the route from its first
    /// point. Left out for the automatic place; a place no longer on the route is ignored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(label = "cable length place")]
    pub length_at: Option<f64>,
}

/// What one end of a route lands on.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum RouteEnd {
    /// A connection point.
    Point(ConnectionPointId),
    /// The middle of another route, at `at` (a T).
    On { route: RouteId, at: Pt },
    /// Nothing: an open end.
    Free,
}

impl RouteEnd {
    /// The connection point it lands on, if it lands on one.
    pub fn point(self) -> Option<ConnectionPointId> {
        match self {
            RouteEnd::Point(t) => Some(t),
            RouteEnd::On { .. } | RouteEnd::Free => None,
        }
    }

    /// The route it lands on, if it lands on one.
    pub fn route(self) -> Option<RouteId> {
        match self {
            RouteEnd::On { route, .. } => Some(route),
            RouteEnd::Point(_) | RouteEnd::Free => None,
        }
    }
}

/// Why a route is not well formed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RouteError {
    #[error("a route has at least two points")]
    TooFewPoints,
    #[error("a route has at most {MAX_POINTS} points")]
    TooManyPoints,
    #[error("a route's points are finite numbers")]
    NotFinite,
    #[error("a route's end lands on the route itself")]
    OnItself,
    #[error("a route's label place is a distance along it, 0 or more")]
    BadLabelPlace,
}

impl Route {
    /// A route on `page` through `points`, with its ends.
    pub fn new(page: PageId, points: Vec<Pt>, ends: [RouteEnd; 2]) -> Self {
        Route { page, points, ends, potential: None, label_at: Vec::new(), label_form: None, length_at: None }
    }

    /// Its first and its last point.
    pub fn end_points(&self) -> Option<[Pt; 2]> {
        Some([*self.points.first()?, *self.points.last()?])
    }

    /// The connection points its ends land on.
    pub fn points_landed(&self) -> impl Iterator<Item = ConnectionPointId> + '_ {
        self.ends.iter().filter_map(|e| e.point())
    }

    /// Whether route `id` holding this is well formed.
    ///
    /// # Errors
    /// The first [`RouteError`] it breaks.
    pub fn check(&self, id: RouteId) -> Result<(), RouteError> {
        if self.points.len() < 2 {
            return Err(RouteError::TooFewPoints);
        }
        if self.points.len() > MAX_POINTS {
            return Err(RouteError::TooManyPoints);
        }
        if self.points.iter().any(|p| !p.x.is_finite() || !p.y.is_finite()) {
            return Err(RouteError::NotFinite);
        }
        if self.ends.iter().any(|e| matches!(e, RouteEnd::On { at, .. } if !at.x.is_finite() || !at.y.is_finite())) {
            return Err(RouteError::NotFinite);
        }
        if self.ends.iter().any(|e| e.route() == Some(id)) {
            return Err(RouteError::OnItself);
        }
        if self.label_at.iter().chain(&self.length_at).any(|s| !s.is_finite() || *s < 0.0) {
            return Err(RouteError::BadLabelPlace);
        }
        Ok(())
    }

    /// The point `s` millimetres along the route from its first point, with the segment it lies on; `None` past the
    /// route's end or on a route with no length.
    pub fn point_at(&self, s: f64) -> Option<(Pt, Pt, Pt)> {
        if !s.is_finite() || s < 0.0 {
            return None;
        }
        let mut left = s;
        for w in self.points.windows(2) {
            let (Some(a), Some(b)) = (w.first().copied(), w.get(1).copied()) else { continue };
            let len = a.dist(b);
            if len > 0.0 && left <= len {
                let t = left / len;
                return Some((a, b, Pt { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t }));
            }
            left -= len;
        }
        None
    }

    /// Its legs (the segments with length): from, to, and the length along the route where each starts.
    pub fn legs(&self) -> Vec<(Pt, Pt, f64)> {
        let mut walked = 0.0;
        let mut out = Vec::new();
        for w in self.points.windows(2) {
            let (Some(a), Some(b)) = (w.first().copied(), w.get(1).copied()) else { continue };
            let len = a.dist(b);
            if len > 0.0 {
                out.push((a, b, walked));
            }
            walked += len;
        }
        out
    }

    /// The leg (by position in [`Route::legs`]) the place `s` along the route lies on; a place on a corner belongs to the
    /// earlier leg. `None` past the route's end.
    pub fn leg_of(&self, s: f64) -> Option<usize> {
        let legs = self.legs();
        legs.iter().enumerate().find(|(_, (a, b, start))| s >= *start && s <= start + a.dist(*b)).map(|(i, _)| i)
    }

    /// The stored place on leg `leg`, when there is one.
    pub fn label_on_leg(&self, leg: usize) -> Option<f64> {
        self.label_at.iter().copied().find(|s| self.leg_of(*s) == Some(leg))
    }

    /// The stored places still on the route: the number's own first, then its copies.
    pub fn label_places(&self) -> Vec<f64> {
        self.label_at.iter().copied().filter(|s| self.leg_of(*s).is_some()).collect()
    }

    /// How far along the route the point of leg `leg` nearest `at` lies; `None` for no such leg.
    pub fn along_leg(&self, leg: usize, at: Pt) -> Option<f64> {
        let (a, b, start) = *self.legs().get(leg)?;
        let len = a.dist(b);
        let t = (((at.x - a.x) * (b.x - a.x) + (at.y - a.y) * (b.y - a.y)) / (len * len)).clamp(0.0, 1.0);
        Some(start + len * t)
    }

    /// Its values in words, in a fixed order, for change lists, diffs and the inspector.
    /// How far along the route `at` lies, from its first point, and the route's whole length:
    /// `at` is taken at its nearest place on the route. `None` for a route with no length.
    pub fn along(&self, at: Pt) -> Option<(f64, f64)> {
        let mut walked = 0.0;
        let mut best: Option<(f64, f64)> = None;
        for w in self.points.windows(2) {
            let (Some(a), Some(b)) = (w.first().copied(), w.get(1).copied()) else { continue };
            let len = a.dist(b);
            let t = if len > 0.0 { (((at.x - a.x) * (b.x - a.x) + (at.y - a.y) * (b.y - a.y)) / (len * len)).clamp(0.0, 1.0) } else { 0.0 };
            let q = Pt { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t };
            let d = q.dist(at);
            if best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, walked + len * t));
            }
            walked += len;
        }
        best.filter(|_| walked > 0.0).map(|(_, s)| (s, walked))
    }

    pub fn values(&self) -> Vec<(&'static str, String)> {
        let end = |e: &RouteEnd| match e {
            RouteEnd::Point(t) => format!("point {t}"),
            RouteEnd::On { route, at } => format!("on {route} at ({}, {})", at.x, at.y),
            RouteEnd::Free => "free".into(),
        };
        let pts: Vec<String> = self.points.iter().map(|p| format!("({}, {})", p.x, p.y)).collect();
        let mut v = vec![("page", self.page.to_string()), ("points", pts.join(" ")), ("start", end(&self.ends[0])), ("end", end(&self.ends[1]))];
        if !self.label_at.is_empty() {
            let s: Vec<String> = self.label_at.iter().map(|s| format!("{s:.1}")).collect();
            v.push(("label at", format!("{} mm along", s.join(", "))));
        }
        if let Some(f) = self.label_form {
            v.push(("label form", crate::naming::words::Word::word(f).to_string()));
        }
        if let Some(s) = self.length_at {
            v.push(("cable length at", format!("{s:.1} mm along")));
        }
        v
    }
}

#[cfg(test)]
mod label_place_tests {
    use super::*;

    /// A place along the route is a point on it, on the segment it lies on; past the end there is none (the label then
    /// goes back to its automatic place).
    #[test]
    fn a_place_along_a_route_is_on_it_and_none_past_its_end() {
        let r = Route::new(PageId(1), vec![Pt::new(0.0, 0.0), Pt::new(10.0, 0.0), Pt::new(10.0, 10.0)], [RouteEnd::Free, RouteEnd::Free]);
        let (a, b, p) = r.point_at(15.0).expect("on the second segment");
        assert_eq!((a, b), (Pt::new(10.0, 0.0), Pt::new(10.0, 10.0)));
        assert!((p.x - 10.0).abs() < 1e-9 && (p.y - 5.0).abs() < 1e-9);
        assert!(r.point_at(25.0).is_none() && r.point_at(-1.0).is_none());
    }
}
