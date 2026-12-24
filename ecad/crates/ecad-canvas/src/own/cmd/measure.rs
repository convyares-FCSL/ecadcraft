// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! DIST and AREA: lengths, angles and areas read off the drawing. They change nothing.

use serde_json::{Value, json};

use super::params::{bad, point_req, points_param, say, targets};
use super::pline::poly;
use super::then::line;
use crate::own::doc::{EntityKind, Handle};
use crate::own::geom::{PI, PolyVertex, Polyline, TAU, Vec2};
use crate::own::session::{Accept, CommandSpec, Input, Interactive, Prompt, Result, Session, Step, to_degrees};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("dist", "Distance", run_distance)
            .menu(&["Tools", "Inquiry", "Distance"])
            .alias(&["di"])
            .params("{p1, p2} → {distance, angle, dx, dy, message}")
            .noundo()
            .transparent()
            .interactive(|_| Ok(Box::new(DistanceM { points: Vec::new(), more: false }))),
        CommandSpec::new("area", "Area", run_area)
            .menu(&["Tools", "Inquiry", "Area"])
            .alias(&["aa"])
            .params("{points: [[x,y],...]} | {handle} → {area, perimeter, message}")
            .noundo()
            .interactive(|_| Ok(Box::new(AreaM::default()))),
    ]
}

fn length(points: &[Vec2]) -> f64 {
    points.iter().zip(points.iter().skip(1)).map(|(a, b)| a.dist(*b)).sum()
}

fn distance_text(a: Vec2, b: Vec2) -> String {
    let d = b - a;
    format!("Distance = {:.4},  Angle = {:.0}\nDelta X = {:.4},  Delta Y = {:.4}", d.len(), to_degrees(d.angle()), d.x, d.y)
}

fn run_distance(_s: &mut Session, p: &Value) -> Result<Value> {
    let (a, b) = (point_req("dist", p, "p1")?, point_req("dist", p, "p2")?);
    let d = b - a;
    if !d.len().is_finite() {
        return Err(bad("dist", "the distance is too large"));
    }
    Ok(json!({ "distance": d.len(), "angle": to_degrees(d.angle()), "dx": d.x, "dy": d.y, "message": distance_text(a, b) }))
}

struct DistanceM {
    points: Vec<Vec2>,
    /// More than two points are given, and the lengths between them added.
    more: bool,
}

impl DistanceM {
    fn total(&self, s: &mut Session) {
        s.echo(format!("Distance = {:.4}", length(&self.points)));
    }
}

impl Interactive for DistanceM {
    fn name(&self) -> &'static str {
        "DIST"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        let point = |m: &str| Prompt::new(m, Accept::POINT);
        match (&self.points[..], self.more) {
            ([], _) => point("Specify first point"),
            ([a], false) => point("Specify second point").kw(&["Multiple points"]).base(*a),
            ([a], true) => point("Specify second point").base(*a),
            ([.., a], _) => point("Specify next point").kw(&["Undo", "Total"]).default("Total").base(*a),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match i {
            Input::Point(p) => {
                self.points.push(p);
                match self.points[..] {
                    [a, b] if !self.more => {
                        distance_text(a, b).lines().for_each(|l| s.echo(l));
                        return Ok(Step::Done);
                    }
                    [_, _, ..] => self.total(s),
                    _ => {}
                }
            }
            Input::Keyword(k) if k == "Multiple points" => self.more = true,
            Input::Keyword(k) if k == "Undo" => drop(self.points.pop()),
            _ => {
                if self.more {
                    self.total(s);
                }
                return Ok(Step::Done);
            }
        }
        Ok(Step::Continue)
    }
    fn preview(&self, _s: &Session, c: Vec2) -> Vec<EntityKind> {
        let ends = self.points.iter().zip(self.points.iter().skip(1).chain([&c]));
        ends.map(|(a, b)| line(*a, *b)).collect()
    }
}

/// An area and the length round it.
#[derive(Clone, Copy)]
struct Measured {
    area: f64,
    round: f64,
}

impl Measured {
    fn of_points(points: &[Vec2]) -> Measured {
        let outline = Polyline { vertices: points.iter().copied().map(PolyVertex::new).collect(), closed: true };
        Measured { area: outline.area().abs(), round: outline.len() }
    }
    /// An open polyline has the area it would have closed, and its own length.
    fn of_shape(s: &Session, h: Handle) -> Result<Measured> {
        match &s.doc()?.entity(h).ok_or_else(|| say("no such object"))?.kind {
            EntityKind::Circle(c) => Ok(Measured { area: PI * c.radius * c.radius, round: TAU * c.radius }),
            EntityKind::LwPolyline(p) => {
                let outline = p.outline();
                let round = outline.len();
                Ok(Measured { area: Polyline { closed: true, ..outline }.area().abs(), round })
            }
            _ => Err(say("The selected object has no area.")),
        }
    }
    fn text(self) -> String {
        format!("Area = {:.4}, Perimeter = {:.4}", self.area, self.round)
    }
}

fn run_area(s: &mut Session, p: &Value) -> Result<Value> {
    let measured = match points_param(p, "points") {
        Some(points) if points.len() < 3 => return Err(bad("area", "at least 3 points are needed")),
        Some(points) => Measured::of_points(&points),
        None => Measured::of_shape(s, targets(s, p)?.first().copied().ok_or_else(|| bad("area", "`points` or `handle` is required"))?)?,
    };
    if !(measured.area.is_finite() && measured.round.is_finite()) {
        return Err(bad("area", "the area is too large"));
    }
    Ok(json!({ "area": measured.area, "perimeter": measured.round, "message": measured.text() }))
}

#[derive(Default)]
struct AreaM {
    points: Vec<Vec2>,
    /// Shapes are picked instead of corners given.
    shapes: bool,
    /// The areas so far added up, and whether the next is taken off; `None`: only one is measured.
    total: Option<(f64, bool)>,
}

impl AreaM {
    fn measured(&mut self, s: &mut Session, m: Measured) -> Step {
        s.echo(m.text());
        let Some((total, off)) = &mut self.total else { return Step::Done };
        *total += if *off { -m.area } else { m.area };
        s.echo(format!("Total area = {total:.4}"));
        Step::Continue
    }
}

impl Interactive for AreaM {
    fn name(&self) -> &'static str {
        "AREA"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        let mode = match self.total {
            None => "",
            Some((_, false)) => "(ADD mode) ",
            Some((_, true)) => "(SUBTRACT mode) ",
        };
        let point = |m: &str| Prompt::new(format!("{mode}{m}"), Accept::POINT);
        match self.points[..] {
            _ if self.shapes => Prompt::new(format!("{mode}Select objects"), Accept::SELECT),
            [] => {
                let first = point("Specify first corner point");
                match self.total {
                    None => first.kw(&["Object", "Add area", "Subtract area"]).default("Object"),
                    Some((_, off)) => first.kw(&["Object", if off { "Add area" } else { "Subtract area" }]),
                }
            }
            [a] => point("Specify next point").kw(&["Undo"]).base(a),
            [.., a] => point("Specify next point").kw(&["Undo", "Total"]).default("Total").base(a),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        let sum = self.total.map_or(0.0, |(sum, _)| sum);
        match i {
            Input::Pick(shapes) => {
                for h in shapes {
                    match Measured::of_shape(s, h) {
                        Ok(m) if self.measured(s, m) == Step::Done => return Ok(Step::Done),
                        Ok(_) => {}
                        Err(e) => s.echo(e.to_string()),
                    }
                }
            }
            Input::Point(p) => self.points.push(p),
            Input::Keyword(k) if k == "Object" => self.shapes = true,
            Input::Keyword(k) if k == "Add area" => self.total = Some((sum, false)),
            Input::Keyword(k) if k == "Subtract area" => self.total = Some((sum, true)),
            Input::Keyword(k) if k == "Undo" => drop(self.points.pop()),
            Input::Enter if self.shapes => {
                self.shapes = false;
                return Ok(if self.total.is_some() { Step::Continue } else { Step::Done });
            }
            Input::Enter if self.points.is_empty() => {
                self.shapes = self.total.is_none();
                return Ok(if self.shapes { Step::Continue } else { Step::Done });
            }
            Input::Enter | Input::Keyword(_) => {
                let points = std::mem::take(&mut self.points);
                if points.len() > 2 {
                    return Ok(self.measured(s, Measured::of_points(&points)));
                }
                return Ok(if self.total.is_some() { Step::Continue } else { Step::Done });
            }
            _ => s.echo("*Invalid selection*"),
        }
        Ok(Step::Continue)
    }
    fn preview(&self, _s: &Session, c: Vec2) -> Vec<EntityKind> {
        if self.points.is_empty() || self.shapes {
            return Vec::new();
        }
        vec![poly(self.points.iter().copied().chain([c]).map(PolyVertex::new).collect(), true, 0.0)]
    }
}
