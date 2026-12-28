// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! BREAK and BREAKATPOINT: a stretch of a shape taken out, or the shape parted at a point.

use serde_json::{Value, json};

use super::params::{bad, hex, point_param, point_req, say, targets};
use super::path::Path;
use super::select::{free, pick_one};
use super::then::finished;
use super::trim_shape::replace;
use crate::own::doc::{Arc, Drawing, EntityKind, Handle};
use crate::own::geom::Vec2;
use crate::own::session::{Accept, CommandSpec, Input, Interactive, Prompt, Result, Session, Step};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("break", "Break", |s, p| run(s, p, "break", "p1"))
            .menu(&["Modify", "Break"])
            .alias(&["br"])
            .params("{handle, p1, p2? (default p1)} → {handles: the shape (kept, shorter) then the new piece; none when nothing is left}")
            .interactive(|_| Ok(Box::new(BreakM { at_point: false, shape: None, asks_first: false }))),
        CommandSpec::new("breakatpoint", "Break At Point", |s, p| run(s, p, "breakatpoint", "at"))
            .menu(&["Modify", "Break At Point"])
            .params("{handle, at} → {handles: the shape (kept, shorter) then the new piece}")
            .interactive(|_| Ok(Box::new(BreakM { at_point: true, shape: None, asks_first: false }))),
    ]
}

/// Takes the stretch between two points out of `h`. Of a circle it is the one counterclockwise from the first point, of a
/// closed polyline the one its first corner isn't on.
fn part(d: &mut Drawing, h: Handle, p1: Vec2, p2: Vec2) -> Result<Vec<Handle>> {
    let kind = free(d, h)?;
    let cannot = || say("Cannot break that object.");
    if let EntityKind::Circle(c) = kind {
        if p1.near(p2, 1e-12) {
            return Err(say("Arc cannot be full 360 degrees"));
        }
        let [end, start] = [p1, p2].map(|p| c.center.xy().angle_to(p));
        let arc = EntityKind::Arc(Arc { center: c.center, radius: c.radius, start, end });
        return Ok(replace(d, h, vec![arc])?);
    }
    let path = Path::of(kind).ok_or_else(cannot)?;
    let (whole, [a, b]) = (path.len(), [p1, p2].map(|p| path.nearest(p).length));
    let (from, to) = (a.min(b), a.max(b));
    let near = 1e-9 * (1.0 + whole);
    let stretches = if path.closed && to - from >= near {
        vec![(to, from + whole)]
    } else if path.closed && (from < near || from > whole - near) {
        // It opens at its first corner, and is one piece still.
        return Ok(vec![h]);
    } else {
        vec![(0.0, from), (to, whole)]
    };
    let pieces = stretches.into_iter().filter_map(|(a, b)| path.part(kind, a, b)).collect();
    Ok(replace(d, h, pieces)?)
}

fn run(s: &mut Session, p: &Value, cmd: &str, at: &str) -> Result<Value> {
    let h = targets(s, p)?.first().copied().ok_or_else(|| bad(cmd, "`handle` is required"))?;
    let p1 = point_req(cmd, p, at)?;
    let made = part(s.doc_mut()?, h, p1, point_param(p, "p2").unwrap_or(p1))?;
    Ok(json!({ "handles": hex(&made) }))
}

struct BreakM {
    at_point: bool,
    /// The shape, and where it was picked: the first point, unless another is given.
    shape: Option<(Handle, Vec2)>,
    asks_first: bool,
}

impl Interactive for BreakM {
    fn name(&self) -> &'static str {
        if self.at_point { "BREAKATPOINT" } else { "BREAK" }
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        let point = |m: &str| Prompt::new(m, Accept::POINT);
        match self.shape {
            None => point("Select object"),
            Some(_) if self.at_point => point("Specify break point"),
            Some(_) if self.asks_first => point("Specify first break point"),
            Some(_) => point("Specify second break point").kw(&["First point"]),
        }
    }
    fn cancelled(&mut self, s: &mut Session) {
        if self.shape.is_some() {
            s.set_selection(Vec::new());
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match (self.shape, i) {
            (None, Input::Point(p)) => {
                let h = pick_one(s, p)?;
                free(s.doc()?, h)?;
                s.set_selection(vec![h]);
                self.shape = Some((h, p));
            }
            (Some(_), Input::Keyword(_)) => self.asks_first = true,
            (Some((h, _)), Input::Point(p)) if self.asks_first => {
                self.shape = Some((h, p));
                self.asks_first = false;
            }
            (Some((h, first)), Input::Point(p)) => {
                if let Err(e) = part(s.doc_mut()?, h, if self.at_point { p } else { first }, p) {
                    s.echo(e.to_string());
                }
                return finished(s);
            }
            (_, Input::Enter) => return finished(s),
            _ => {}
        }
        Ok(Step::Continue)
    }
}
