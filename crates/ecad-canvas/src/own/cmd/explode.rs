// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! EXPLODE: a polyline into its lines and arcs, a placed block into the shapes it draws.

use serde_json::{Value, json};

use super::params::{hex, targets};
use super::path::{Path, shape};
use super::pline::poly;
use super::select::is_locked;
use super::then::{SelectThen, Then, finished};
use crate::own::doc::color::Color;
use crate::own::doc::{Common, Drawing, Entity, EntityKind, Handle};
use crate::own::geom::{Mat3, PolyVertex, Segment, Vec2};
use crate::own::session::{Accept, CommandSpec, Input, Prompt, Result, Session, Step};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("explode", "Explode", run)
            .menu(&["Modify", "Explode"])
            .alias(&["x"])
            .params("{handles?} (default: selection) → {handles: the pieces}")
            .interactive(|_| Ok(Box::new(SelectThen::new(Explode)))),
    ]
}

/// The pieces of a shape; `None` for one that has none.
fn pieces(d: &Drawing, e: &Entity) -> Option<Vec<(Common, EntityKind)>> {
    match &e.kind {
        EntityKind::LwPolyline(p) => Some(p.outline().segments().iter().map(|s| (e.common.clone(), shape(s))).collect()),
        EntityKind::Insert(_) => block_pieces(d, e),
        _ => None,
    }
}

/// The shapes of a placed block where they stand. What they take from the block they get for themselves: the layer it stands
/// on, and its colour. `None` for a shape that places no block of `d`.
pub fn block_pieces(d: &Drawing, e: &Entity) -> Option<Vec<(Common, EntityKind)>> {
    let EntityKind::Insert(i) = &e.kind else { return None };
    let block = d.block(&i.block)?;
    let m = i.transform(block.base.xy());
    let piece = |inner: &Entity| {
        let mut common = inner.common.clone();
        if common.layer == "0" {
            common.layer.clone_from(&e.common.layer);
        }
        if common.color == Color::ByBlock {
            common.color = e.common.color;
        }
        (common, placed(&inner.kind, &m))
    };
    Some(block.entities.iter().map(|e| piece(e)).collect())
}

/// `k` where `m` puts it. A curve in a block scaled unevenly is no longer round: it becomes short lines.
fn placed(k: &EntityKind, m: &Mat3) -> EntityKind {
    let path = Path::of(k).filter(|p| m.similarity_scale().is_none() && p.segments.iter().any(|s| matches!(s, Segment::Arc { .. })));
    let Some(path) = path else {
        let mut k = k.clone();
        k.transform(m);
        return k;
    };
    let mut points: Vec<Vec2> = Vec::new();
    path.segments.iter().for_each(|s| s.tessellate(path.len() * 1e-5, &mut points));
    points.dedup_by(|b, a| a.near(*b, 1e-9));
    if path.closed {
        points.pop();
    }
    let width = if let EntityKind::LwPolyline(p) = k { p.const_width * m.scale_factor() } else { 0.0 };
    poly(points.into_iter().map(|p| PolyVertex::new(m.apply(p))).collect(), path.closed, width)
}

fn explode(s: &mut Session, shapes: &[Handle]) -> Result<Vec<Handle>> {
    let d = s.doc()?;
    let taken: Vec<_> = shapes.iter().filter(|h| !is_locked(d, **h)).filter_map(|h| Some((*h, pieces(d, d.entity(*h)?)?))).collect();
    let mut out = Vec::new();
    if !taken.is_empty() {
        let d = s.doc_mut()?;
        for (h, pieces) in taken {
            if d.remove_entity(h).is_some() {
                out.extend(pieces.into_iter().map(|(common, kind)| d.add(common, kind)));
            }
        }
    }
    s.set_selection(Vec::new());
    Ok(out)
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let shapes = targets(s, p)?;
    Ok(json!({ "handles": hex(&explode(s, &shapes)?) }))
}

struct Explode;

impl Then for Explode {
    fn name(&self) -> &'static str {
        "EXPLODE"
    }
    fn begin(&mut self, s: &mut Session, shapes: &[Handle]) -> Result<Step> {
        explode(s, shapes)?;
        finished(s)
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        Prompt::new("", Accept::POINT)
    }
    fn input(&mut self, _s: &mut Session, _shapes: &[Handle], _i: Input) -> Result<Step> {
        Ok(Step::Done)
    }
}
