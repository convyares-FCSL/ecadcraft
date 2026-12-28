// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! What STRETCH does to a shape: its corners inside the areas move, the others stay.

use serde_json::{Value, json};

use super::displace::delta;
use super::params::{bad, points_param};
use super::select::is_locked;
use super::then::transform;
use crate::own::doc::{Entity, EntityKind, Handle};
use crate::own::geom::{Arc, Bounds2, Mat3, Vec2, Vec3, arc_to_bulge, bulge_to_arc};
use crate::own::pick;
use crate::own::session::{Area, Result, Session};

/// The bulge that keeps an arc's height when its ends move apart or together; none once they meet.
fn keep_height(bulge: f64, before: f64, now: f64) -> f64 {
    if now > 1e-12 { bulge * before / now } else { 0.0 }
}

/// Moves the corners of `k` inside any of `areas` by `by`. An arc keeps its height. A shape without corners moves when its
/// first grip (a circle's centre, a symbol's point) is inside.
fn stretched(k: &mut EntityKind, areas: &[Area], by: Vec2) {
    let inside = |p: Vec2| areas.iter().any(|a| a.contains(p));
    let new = |p: Vec2| if inside(p) { p + by } else { p };
    let shift = |p: &mut Vec3| *p = new(p.xy()).to3(p.z);
    match k {
        EntityKind::Line(l) => {
            shift(&mut l.a);
            shift(&mut l.b);
        }
        EntityKind::Solid(s) => s.corners.iter_mut().for_each(shift),
        EntityKind::LwPolyline(pl) => {
            let old: Vec<Vec2> = pl.vertices.iter().map(|v| v.p).collect();
            pl.vertices.iter_mut().for_each(|v| v.p = new(v.p));
            let ends: Vec<Vec2> = pl.vertices.iter().map(|v| v.p).collect();
            let next = |of: &[Vec2], i: usize| of.get(i + 1).or(of.first().filter(|_| pl.closed)).copied();
            for (i, v) in pl.vertices.iter_mut().enumerate().filter(|(_, v)| v.bulge != 0.0) {
                if let (Some(a), Some(b), Some(to)) = (old.get(i), next(&old, i), next(&ends, i)) {
                    v.bulge = keep_height(v.bulge, a.dist(b), v.p.dist(to));
                }
            }
        }
        EntityKind::Arc(a) => {
            let g = Arc::new(a.center.xy(), a.radius, a.start, a.end);
            let (start, end) = (g.start_point(), g.end_point());
            if inside(start) && inside(end) {
                a.center = (a.center.xy() + by).to3(a.center.z);
            } else if inside(start) || inside(end) {
                let (from, to) = (new(start), new(end));
                let bulge = keep_height(arc_to_bulge(g.sweep()), start.dist(end), from.dist(to));
                // Ends that meet leave no arc: it stays as it was.
                if let Some((r, _)) = bulge_to_arc(from, to, bulge) {
                    a.center = r.center.to3(a.center.z);
                    (a.radius, a.start, a.end) = (r.radius, r.start, r.end);
                }
            }
        }
        k if k.grips().first().is_some_and(|p| inside(*p)) => k.transform(&Mat3::translate(by)),
        _ => {}
    }
}

/// What STRETCH was told by how its shapes were picked.
#[derive(Default)]
pub(super) struct Stretch {
    /// Shapes that were not picked by a window or polygon: they move as they are.
    pub(super) whole: Vec<Handle>,
    pub(super) areas: Vec<Area>,
}

impl Stretch {
    /// The shape as it is after it.
    pub(super) fn moved(&self, e: &Entity, by: Vec2) -> EntityKind {
        let mut k = e.kind.clone();
        if self.whole.contains(&e.handle) {
            k.transform(&Mat3::translate(by));
        } else {
            stretched(&mut k, &self.areas, by);
        }
        k
    }

    /// Changes the shapes that are not on a locked layer; how many.
    pub(super) fn apply(&self, s: &mut Session, shapes: &[Handle], by: Vec2) -> Result<usize> {
        let d = s.doc_mut()?;
        let free: Vec<Handle> = shapes.iter().copied().filter(|h| d.entity(*h).is_some() && !is_locked(d, *h)).collect();
        free.iter().try_for_each(|h| d.modify_entity(*h, |e| e.kind = self.moved(e, by)))?;
        Ok(free.len())
    }
}

/// Most corners of a fence or polygon given as a parameter.
const MAX_CORNERS: usize = 10_000;

pub(super) fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let by = delta("stretch", p)?;
    let corners = |key: &str, least: usize| match points_param(p, key) {
        Some(c) if (least..=MAX_CORNERS).contains(&c.len()) && c.iter().all(|c| c.is_finite()) => Ok(Some(c)),
        Some(_) => Err(bad("stretch", format!("`{key}` needs {least} to {MAX_CORNERS} finite points"))),
        None => Ok(None),
    };
    if let Some(fence) = corners("fence", 2)? {
        // A fence marks no area: what it crosses moves whole.
        let shapes = pick::select_fence(s.doc()?, &fence);
        let moved = transform(s, &shapes, &Mat3::translate(by), false)?;
        return Ok(json!({ "stretched": moved.len() }));
    }
    let (shapes, area) = if let Some(polygon) = corners("polygon", 3)? {
        (pick::select_polygon(s.doc()?, &polygon, true), Area::Polygon(polygon))
    } else {
        let window = points_param(p, "window").ok_or_else(|| bad("stretch", "`window` [[x,y],[x,y]], `polygon` or `fence` is required"))?;
        let [a, b, ..] = window.as_slice() else { return Err(bad("stretch", "window needs 2 corners")) };
        let window = Bounds2::new(*a, *b);
        (pick::select_window(s.doc()?, window, true), Area::Box(window))
    };
    Ok(json!({ "stretched": Stretch { whole: Vec::new(), areas: vec![area] }.apply(s, &shapes, by)? }))
}
