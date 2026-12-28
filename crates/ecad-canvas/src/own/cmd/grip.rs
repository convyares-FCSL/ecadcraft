// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! Editing by grips: a grip dragged to a point, and what a grip offers besides (a vertex added, an end lengthened).
//! Clicked grips are asked about in `hot_grips`.

use serde_json::{Value, json};

use super::hot_grips::HotGrips;
use super::params::{bad, bool_or, f64_opt, hex, point_param, point_req, say, targets};
use super::select::{free, is_locked};
use crate::own::doc::{Entity, EntityKind, Handle};
use crate::own::geom::Vec2;
use crate::own::grips::{GripAction, GripMode, grip_action, mode_matrix, stretch_grip, stretch_rectangle, upright_rectangle};
use crate::own::session::{CommandSpec, Result, Session};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("grip", "Grip Edit", |_, _| Err(bad("grip", "click a grip, or use grip.stretch or grip.option"))),
        CommandSpec::new("grip.stretch", "Grip Stretch", run_stretch)
            .params("{handle?, handles?, index, to, free? (an image does not keep its shape)} | {grips: [[handle, index], ...], delta, handles?, copy?, free?}"),
        CommandSpec::new("grip.option", "Grip Option", run_option)
            .params("{handle, index, option: addVertex|removeVertex|toArc|toLine|lengthen|radius, to?, value? (the change in length; the radius)}"),
    ]
}

/// Most grips, or shapes, in one edit.
pub(super) const MOST: usize = 1000;

fn index(cmd: &str, v: Option<&Value>) -> Result<usize> {
    v.and_then(Value::as_u64).and_then(|i| usize::try_from(i).ok()).ok_or_else(|| bad(cmd, "`index` (grip number) is required"))
}

/// The grips named, the first the one that is dragged.
fn named(s: &Session, p: &Value) -> Result<Vec<(Handle, usize)>> {
    let cmd = "grip.stretch";
    let Some(grips) = p.get("grips") else {
        let first = if p.get("handle").is_some() { targets(s, &json!({ "handle": p.get("handle") }))? } else { targets(s, p)? };
        let first = first.first().ok_or_else(|| bad(cmd, "`handle` is required"))?;
        return Ok(vec![(*first, index(cmd, p.get("index"))?)]);
    };
    let pair = |g: &Value| Some((Handle::parse_hex(g.get(0)?.as_str()?)?, usize::try_from(g.get(1)?.as_u64()?).ok()?));
    let list = grips.as_array().filter(|a| !a.is_empty()).ok_or_else(|| bad(cmd, "`grips` must be an array of [handle, index] pairs"))?;
    list.iter().take(MOST).map(|g| pair(g).ok_or_else(|| bad(cmd, format!("`grips`: {g} is not a [handle, index] pair")))).collect()
}

fn run_stretch(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "grip.stretch";
    let hot = named(s, p)?;
    let Some(&(first, grip)) = hot.first() else { return Err(bad(cmd, "`handle` is required")) };
    let from = *free(s.doc()?, first)?.grips().get(grip).ok_or_else(|| bad(cmd, "no such grip"))?;
    let by = match point_param(p, "delta") {
        Some(by) => by,
        None => point_req(cmd, p, "to")? - from,
    };
    let others = if p.get("handles").is_some() { targets(s, p)? } else { s.selection() };
    let changed = stretch(s, &hot, &others, &By { by, free: bool_or(p, "free", false) }, bool_or(p, "copy", false))?;
    if changed.is_empty() {
        return Err(bad(cmd, "nothing would be left of the shape, or it can't be changed"));
    }
    Ok(json!({ "handle": first.hex(), "handles": hex(&changed) }))
}

fn run_option(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "grip.option";
    let h = *targets(s, p)?.first().ok_or_else(|| bad(cmd, "`handle` is required"))?;
    let grip = index(cmd, p.get("index"))?;
    let action: Option<GripAction> = p.get("option").and_then(|v| serde_json::from_value(v.clone()).ok());
    let action = action.ok_or_else(|| bad(cmd, "`option` must be addVertex, removeVertex, toArc, toLine, lengthen or radius"))?;
    let kind = grip_action(free(s.doc()?, h)?, grip, action, point_param(p, "to"), f64_opt(p, "value"))
        .ok_or_else(|| bad(cmd, "that option doesn't apply to this grip, or nothing would be left of the shape"))?;
    s.doc_mut()?.modify_entity(h, |e| e.kind = kind)?;
    Ok(json!({ "handle": h.hex() }))
}

/// How far grips are dragged, and whether a picture may lose its shape.
pub(super) struct By {
    pub(super) by: Vec2,
    pub(super) free: bool,
}

/// The shapes as they would be with the grips `hot` moved `by`, and with them the grips of `others` on the same points, so
/// that what is joined stays joined. Shapes on locked layers, and those of which nothing would be left, are not among them.
pub(super) fn stretched(s: &Session, hot: &[(Handle, usize)], others: &[Handle], &By { by, free }: &By) -> Vec<(Handle, EntityKind)> {
    let Ok(d) = s.doc() else { return Vec::new() };
    let mut moves: Vec<(Handle, Vec<(usize, Vec2)>)> = Vec::new();
    let mut add = |h: Handle, grip: usize, to: Vec2| match moves.iter_mut().find(|(x, _)| *x == h) {
        Some((_, grips)) if grips.iter().any(|(g, _)| *g == grip) => {}
        Some((_, grips)) => grips.push((grip, to)),
        None => moves.push((h, vec![(grip, to)])),
    };
    let grips = |h: Handle| d.entity(h).map(|e| e.kind.grips()).unwrap_or_default();
    for &(h, grip) in hot.iter().take(MOST) {
        let Some(from) = grips(h).get(grip).copied() else { continue };
        add(h, grip, from + by);
        let near = 1e-9 * (1.0 + from.len());
        for &other in others.iter().take(MOST).filter(|o| **o != h) {
            if let Some(j) = grips(other).iter().position(|g| g.near(from, near)) {
                add(other, j, from + by);
            }
        }
    }
    let moved = |h: Handle, grips: Vec<(usize, Vec2)>| {
        let entity = d.entity(h)?;
        let keeps = d.layer(&entity.common.layer).is_some_and(|l| l.keeps_rectangles);
        let mut kind = None;
        for (grip, to) in grips {
            let now = kind.as_ref().unwrap_or(&entity.kind);
            kind = match upright_rectangle(now).filter(|_| keeps) {
                Some(rectangle) => stretch_rectangle(rectangle, grip, to),
                None => stretch_grip(now, grip, to, free),
            }
            .or(kind);
        }
        kind.map(|kind| (h, kind))
    };
    moves.into_iter().filter(|(h, _)| !is_locked(d, *h)).filter_map(|(h, grips)| moved(h, grips)).collect()
}

/// Makes the change of [`stretched`], or copies changed so; the shapes changed or made.
pub(super) fn stretch(s: &mut Session, hot: &[(Handle, usize)], others: &[Handle], by: &By, copy: bool) -> Result<Vec<Handle>> {
    let changes = stretched(s, hot, others, by);
    let d = s.doc_mut()?;
    let mut out = Vec::with_capacity(changes.len());
    for (h, kind) in changes {
        if copy {
            let Some(common) = d.entity(h).map(|e| e.common.clone()) else { continue };
            let handle = d.new_handle();
            d.model.push(Entity { handle, common, kind });
            out.push(handle);
        } else {
            d.modify_entity(h, |e| e.kind = kind)?;
            out.push(h);
        }
    }
    Ok(out)
}

impl Session {
    /// The grips of a shape; their places in the list are their numbers.
    pub fn grips_of(&self, h: Handle) -> Result<Vec<Vec2>> {
        self.doc()?.entity(h).map(|e| e.kind.grips()).ok_or_else(|| say("no such object"))
    }

    /// Drags a grip to `to`, as one step. Stretching takes the grips of selected shapes on the same point along; the other
    /// ways change every selected shape, about the grip.
    pub fn grip_edit(&mut self, h: Handle, grip: usize, to: Vec2, mode: GripMode) -> Result<()> {
        let base = *self.grips_of(h)?.get(grip).ok_or_else(|| say("no such grip"))?;
        let all: Vec<Handle> = std::iter::once(h).chain(self.selection().into_iter().filter(|x| *x != h)).collect();
        let shapes = hex(&all);
        let point = |p: Vec2| json!([p.x, p.y]);
        let (cmd, params) = match mode {
            GripMode::Stretch => {
                ("grip.stretch", json!({ "handle": h.hex(), "handles": shapes, "index": grip, "to": point(to), "free": self.shift_down }))
            }
            GripMode::Move => ("move", json!({ "handles": shapes, "from": point(base), "to": point(to) })),
            GripMode::Rotate => {
                ("rotate", json!({ "handles": shapes, "base": point(base), "angle": crate::own::session::to_degrees(base.angle_to(to)) }))
            }
            GripMode::Scale => ("scale", json!({ "handles": shapes, "base": point(base), "factor": base.dist(to) })),
            GripMode::Mirror => ("mirror", json!({ "handles": shapes, "p1": point(base), "p2": point(to), "erase": true })),
        };
        if mode != GripMode::Stretch && mode_matrix(mode, base, to).is_none() {
            return Err(say("Invalid point."));
        }
        self.execute(cmd, &params).map(|_| ())
    }

    /// Asks what to do with clicked grips; the first is the one that is dragged. A command that was asking ends.
    pub fn start_grip_edit(&mut self, hot: &[(Handle, usize)]) -> Result<()> {
        let machine = HotGrips::new(self, hot)?;
        self.start_machine("grip", Box::new(machine))
    }
}
