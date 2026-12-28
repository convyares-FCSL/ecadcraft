// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! LINE.

use serde_json::{Value, json};

use super::params::{bad, bool_or, hex, points_param, say};
use crate::own::doc::{EntityKind, Handle, Line};
use crate::own::geom::Vec2;
use crate::own::session::{Accept, CommandSpec, Input, Interactive, Prompt, Result, Session, Step};
use crate::own::snap::{Deferred, LineEnd, mode, resolve_deferred};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("line", "Line", run)
            .menu(&["Draw", "Line"])
            .alias(&["l"])
            .params("{points: [[x,y],...], closed?: bool}")
            .interactive(|_| Ok(Box::new(LineM::default()))),
    ]
}

/// Points closer than this are one point.
const SAME: f64 = 1e-12;

fn line(a: Vec2, b: Vec2) -> EntityKind {
    EntityKind::Line(Line { a: a.to3(0.0), b: b.to3(0.0) })
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let mut points = points_param(p, "points").ok_or_else(|| bad("line", "`points` [[x,y],...] (2 or more) is required"))?;
    points.dedup_by(|b, a| a.near(*b, SAME));
    let (Some(first), Some(last)) = (points.first().copied(), points.last().copied()) else { return Err(bad("line", "need at least 2 points")) };
    if points.len() < 2 {
        return Err(bad("line", "need at least 2 different points"));
    }
    if bool_or(p, "closed", false) && points.len() > 2 && !last.near(first, SAME) {
        points.push(first);
    }
    let ends = points.iter().zip(points.iter().skip(1));
    let handles = ends.map(|(a, b)| s.add_entity(line(*a, *b))).collect::<Result<Vec<_>>>()?;
    Ok(json!({ "handles": hex(&handles) }))
}

/// Lines from point to point, until Enter.
#[derive(Default)]
struct LineM {
    points: Vec<Vec2>,
    drawn: Vec<Handle>,
    /// The first point, when it touches a curve where only the second point can say.
    first: Option<Deferred>,
}

impl LineM {
    fn first_on_curve(&mut self, s: &mut Session, first: Deferred, end: LineEnd) -> Result<Step> {
        let Some((a, b)) = resolve_deferred(LineEnd::Deferred(first), end) else {
            let what = if first.mode == mode::TAN { "tangent" } else { "perpendicular" };
            return Err(say(&format!("No {what} line through that point; pick another point.")));
        };
        self.drawn.push(s.add_entity(line(a, b))?);
        self.points = vec![a, b];
        self.first = None;
        s.last_point = b;
        Ok(Step::Continue)
    }
}

impl Interactive for LineM {
    fn name(&self) -> &'static str {
        "LINE"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        let next = Prompt::new("Specify next point", Accept::POINT).base_opt(self.points.last().copied());
        match self.points.len() {
            0 if self.first.is_some() => next.kw(&["Undo"]).deferred(),
            0 => Prompt::new("Specify first point", Accept::POINT).deferred(),
            1 | 2 => next.kw(&["Undo"]),
            _ => next.kw(&["Close", "Undo"]),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match (i, self.first, self.points.last().copied()) {
            (Input::Point(p), Some(first), None) => return self.first_on_curve(s, first, LineEnd::Point(p)),
            (Input::Deferred(d), Some(first), None) => return self.first_on_curve(s, first, LineEnd::Deferred(d)),
            (Input::Deferred(d), None, None) => self.first = Some(d),
            (Input::Deferred(d), _, Some(last)) => {
                let end = resolve_deferred(LineEnd::Point(last), LineEnd::Deferred(d));
                let (_, p) = end.ok_or_else(|| say("No tangent or perpendicular from the last point."))?;
                return self.input(s, Input::Point(p));
            }
            (Input::Point(p), _, last) => {
                if let Some(last) = last {
                    if last.near(p, SAME) {
                        return Ok(Step::Continue);
                    }
                    self.drawn.push(s.add_entity(line(last, p))?);
                }
                self.points.push(p);
            }
            (Input::Keyword(k), first, _) if k == "Undo" => {
                self.first = None;
                if first.is_none() {
                    if let Some(h) = self.drawn.pop() {
                        s.doc_mut()?.remove_entity(h);
                    }
                    self.points.pop();
                }
            }
            (Input::Keyword(k), _, Some(last)) if k == "Close" => {
                if let Some(first) = self.points.first() {
                    s.add_entity(line(last, *first))?;
                }
                return Ok(Step::Done);
            }
            (Input::Enter, ..) => return Ok(Step::Done),
            _ => return Err(say("Point or option keyword required.")),
        }
        Ok(Step::Continue)
    }
    fn preview(&self, s: &Session, c: Vec2) -> Vec<EntityKind> {
        let ends = match (self.first, self.points.last()) {
            (Some(first), _) => resolve_deferred(LineEnd::Deferred(first), s.cursor_deferred.map_or(LineEnd::Point(c), LineEnd::Deferred)),
            (None, last) => last.map(|l| (*l, c)),
        };
        ends.into_iter().map(|(a, b)| line(a, b)).collect()
    }
}
