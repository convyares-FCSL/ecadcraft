// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! CIRCLE.

use serde_json::Value;

use super::params::{bad, made, point_param, say, size_param};
use super::tangent::{Touched, touching_three, touching_two};
use super::then::line;
use crate::own::doc::{self, EntityKind};
use crate::own::geom::{Circle, Vec2};
use crate::own::session::{Accept, CommandSpec, Input, Interactive, Prompt, Result, Session, Step, parse_distance};
use crate::own::snap::{Deferred, SnapCurve, mode};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("circle", "Circle", run)
            .menu(&["Draw", "Circle", "Center, Radius"])
            .alias(&["c"])
            .params("{center, radius} | {center, diameter} | {p1, p2} | {p1, p2, p3}")
            .interactive(|_| Ok(Box::new(CircleM { by: By::Center { center: None, diameter: false } }))),
    ]
}

fn kind(c: Circle) -> EntityKind {
    EntityKind::Circle(doc::Circle { center: c.center.to3(0.0), radius: c.radius, fill: None })
}

/// Circles smaller than this are points.
const LEAST: f64 = 1e-12;

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let c = match (point_param(p, "center"), point_param(p, "p1"), point_param(p, "p2"), point_param(p, "p3")) {
        (Some(center), ..) => {
            let diameter = size_param("circle", p, "diameter", false)?;
            let radius = size_param("circle", p, "radius", false)?.or(diameter.map(|d| d / 2.0));
            Circle::new(center, radius.ok_or_else(|| bad("circle", "`radius` or `diameter` is required"))?)
        }
        (None, Some(a), Some(b), Some(c)) => Circle::from_3_points(a, b, c).ok_or_else(|| bad("circle", "points are collinear"))?,
        (None, Some(a), Some(b), None) => Circle::from_2_points(a, b),
        _ => return Err(bad("circle", "give {center, radius} or {p1, p2[, p3]}")),
    };
    if !(c.radius > LEAST && c.radius.is_finite()) {
        return Err(bad("circle", "radius must be positive"));
    }
    made(s.add_entity(kind(c))?)
}

/// Draws it, and keeps its radius to offer for the next one.
fn finish(s: &mut Session, c: Circle) -> Result<Step> {
    s.add_entity(kind(c))?;
    s.doc_mut()?.header.set_f64("CIRCLERAD", c.radius);
    Ok(Step::Done)
}

fn last_radius(s: &Session) -> Option<f64> {
    s.doc().ok().map(|d| d.header.f64("CIRCLERAD", 0.0)).filter(|r| *r > 0.0)
}

fn positive(r: f64) -> Result<f64> {
    if r > LEAST && r.is_finite() { Ok(r) } else { Err(say("Value must be positive and nonzero.")) }
}

/// A point of the circle, and the curve the circle touches there when it was picked with a tangent snap.
type On = (Vec2, Option<SnapCurve>);

/// What the circle is made from.
enum By {
    Center {
        center: Option<Vec2>,
        diameter: bool,
    },
    ThreePoints(Vec<On>),
    TwoPoints(Option<Vec2>),
    /// Two shapes it touches, and its radius.
    Touching(Vec<(Touched, Vec2)>),
}

struct CircleM {
    by: By,
}

/// The circle round `center` that touches the curve picked at `d`, on the side it was picked.
fn touching(center: Vec2, d: &Deferred) -> Option<Circle> {
    // Round the curve's own centre the circle would lie on it, not touch it.
    let same = matches!(d.curve, SnapCurve::Circle { center: c, .. } | SnapCurve::Arc { center: c, .. } if c.near(center, 1e-9));
    let at = d.curve.perpendiculars(center, d.at).into_iter().filter(|_| !same).min_by(|a, b| a.dist(d.at).total_cmp(&b.dist(d.at)))?;
    Some(Circle::new(center, center.dist(at))).filter(|c| c.radius > LEAST && c.radius.is_finite())
}

/// The circle through three points, or touching the curves they were picked on.
fn through(on: &[On]) -> Option<Circle> {
    let [a, b, c] = <[On; 3]>::try_from(on).ok()?;
    if on.iter().all(|(_, curve)| curve.is_none()) {
        return Circle::from_3_points(a.0, b.0, c.0);
    }
    // A point is a circle of radius 0 to touch; an arc is solved as its circle.
    let circle = |(p, curve): On| match curve {
        Some(SnapCurve::Circle { center, radius } | SnapCurve::Arc { center, radius, .. }) => Circle::new(center, radius),
        _ => Circle::new(p, 0.0),
    };
    // It must touch an arc within its sweep, and not be the picked circle itself.
    let fits = |found: &Circle| {
        on.iter().all(|&(p, curve)| {
            let o = circle((p, curve));
            let same = o.center.dist(found.center) + (o.radius - found.radius).abs() <= 1e-9 * o.radius;
            curve.is_none_or(|curve| !same && curve.contains(Touched::Circle(o).touch(found)))
        })
    };
    touching_three([a, b, c].map(|on| (Touched::Circle(circle(on)), on.0)), fits)
}

impl CircleM {
    fn on(on: &mut Vec<On>, s: &mut Session, p: On) -> Result<Step> {
        on.push(p);
        if on.len() < 3 {
            return Ok(Step::Continue);
        }
        match through(on) {
            Some(c) => finish(s, c),
            None => {
                on.pop();
                Err(say("Circle does not exist."))
            }
        }
    }

    fn touch(shapes: &mut Vec<(Touched, Vec2)>, s: &mut Session, i: Input) -> Result<Step> {
        let [(a, at_a), (b, at_b)] = shapes[..] else {
            return match i {
                Input::Point(p) => {
                    let h = s.pick_object(p, s.reach())?.ok_or_else(|| say("*Invalid selection*"))?;
                    let shape = s.doc()?.entity(h).and_then(|e| Touched::from_kind(&e.kind, p));
                    shapes.push((shape.ok_or_else(|| say("Select a line, circle, arc or polyline segment."))?, p));
                    Ok(Step::Continue)
                }
                Input::Enter => Ok(Step::Cancel),
                _ => Err(say("Select an object.")),
            };
        };
        let radius = positive(match i {
            Input::Point(p) => at_b.dist(p),
            Input::Text(t) => parse_distance(&t).ok_or_else(|| say("Requires numeric distance or second point."))?,
            Input::Enter => last_radius(s).unwrap_or(0.0),
            _ => return Ok(Step::Continue),
        })?;
        match touching_two(a, at_a, b, at_b, radius) {
            Some(c) => finish(s, c),
            None => {
                s.echo("Circle does not exist.");
                Ok(Step::Done)
            }
        }
    }
}

impl Interactive for CircleM {
    fn name(&self) -> &'static str {
        "CIRCLE"
    }
    fn prompt(&self, s: &Session) -> Prompt {
        let point = |m: &str| Prompt::new(m, Accept::POINT);
        let size = |m: &str, from: Vec2| Prompt::new(m, Accept::POINT_OR_NUMBER).base(from).distance();
        let radius = |from: Vec2| {
            let ask = size("Specify radius of circle", from);
            last_radius(s).map_or(ask.clone(), |r| ask.default(format!("{r:.4}")))
        };
        match &self.by {
            By::Center { center: None, .. } => point("Specify center point for circle").kw(&["3P", "2P", "Ttr (tan tan radius)"]),
            By::Center { center: Some(c), diameter: true } => size("Specify diameter of circle", *c).deferred(),
            By::Center { center: Some(c), .. } => radius(*c).kw(&["Diameter"]).deferred(),
            By::ThreePoints(on) => {
                let which = ["first", "second", "third"].get(on.len()).copied().unwrap_or_default();
                point(&format!("Specify {which} point on circle")).base_opt(on.last().map(|(p, _)| *p)).deferred()
            }
            By::TwoPoints(first) => {
                let which = if first.is_none() { "first" } else { "second" };
                point(&format!("Specify {which} end point of circle's diameter")).base_opt(*first)
            }
            By::Touching(shapes) => match shapes[..] {
                [] => point("Specify point on object for first tangent of circle"),
                [_] => point("Specify point on object for second tangent of circle"),
                [_, (_, at), ..] => radius(at),
            },
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        let text = || say("Requires numeric distance or second point.");
        match (&mut self.by, i) {
            (By::Touching(shapes), i) => Self::touch(shapes, s, i),
            (By::Center { center: Some(_), diameter }, Input::Keyword(_)) => {
                *diameter = true;
                Ok(Step::Continue)
            }
            (by, Input::Keyword(k)) => {
                *by = match k.as_str() {
                    "3P" => By::ThreePoints(Vec::new()),
                    "2P" => By::TwoPoints(None),
                    _ => By::Touching(Vec::new()),
                };
                Ok(Step::Continue)
            }
            (By::Center { center: Some(c), diameter }, Input::Point(p)) => {
                let r = c.dist(p) / if *diameter { 2.0 } else { 1.0 };
                finish(s, Circle::new(*c, positive(r)?))
            }
            (By::Center { center: Some(c), diameter }, Input::Text(t)) => {
                let r = parse_distance(&t).ok_or_else(text)? / if *diameter { 2.0 } else { 1.0 };
                finish(s, Circle::new(*c, positive(r)?))
            }
            (By::Center { center: Some(c), .. }, Input::Deferred(d)) => {
                finish(s, touching(*c, &d).ok_or_else(|| say("No circle around the center is tangent there."))?)
            }
            (By::Center { center: Some(c), .. }, Input::Enter) => last_radius(s).map_or(Ok(Step::Continue), |r| finish(s, Circle::new(*c, r))),
            (By::Center { center, .. }, Input::Point(p)) => {
                *center = Some(p);
                Ok(Step::Continue)
            }
            (By::ThreePoints(on), Input::Point(p)) => Self::on(on, s, (p, None)),
            (By::ThreePoints(on), Input::Deferred(d)) => {
                let curve = Some(d.curve).filter(|c| d.mode == mode::TAN && !matches!(c, SnapCurve::Line { .. }));
                Self::on(on, s, (d.at, curve))
            }
            (By::TwoPoints(Some(a)), Input::Point(b)) => finish(s, Circle::from_2_points(*a, b)),
            (By::TwoPoints(first), Input::Point(p)) => {
                *first = Some(p);
                Ok(Step::Continue)
            }
            (_, Input::Enter) => Ok(Step::Cancel),
            (By::Center { .. }, Input::Text(_)) => Err(say("Point or option keyword required.")),
            (_, Input::Text(_)) => Err(say("Invalid point.")),
            _ => Ok(Step::Continue),
        }
    }
    fn preview(&self, _s: &Session, c: Vec2) -> Vec<EntityKind> {
        match &self.by {
            By::Center { center: Some(center), diameter } => {
                let r = center.dist(c) / if *diameter { 2.0 } else { 1.0 };
                vec![kind(Circle::new(*center, r)), line(*center, c)]
            }
            By::ThreePoints(on) => match on[..] {
                [(a, _)] => vec![kind(Circle::from_2_points(a, c))],
                [(a, _), (b, _)] => Circle::from_3_points(a, b, c).map(kind).into_iter().collect(),
                _ => Vec::new(),
            },
            By::TwoPoints(Some(a)) => vec![kind(Circle::from_2_points(*a, c))],
            _ => Vec::new(),
        }
    }
}
