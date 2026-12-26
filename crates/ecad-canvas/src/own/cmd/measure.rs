// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! DIST and AREA: distances and areas read off the drawing. They change nothing.

use serde_json::{Value, json};

use super::params::{bad, point_req, points_param, say, targets};
use super::pline::poly;
use super::then::line;
use crate::own::doc::{EntityKind, Handle};
use crate::own::geom::{PI, PolyVertex, Polyline, TAU, Vec2};
use crate::own::session::{Accept, CommandSpec, Input, Interactive, Measured, Prompt, Result, Session, Step};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("dist", "Distance", run_distance)
            .menu(&["Tools", "Inquiry", "Distance"])
            .alias(&["di"])
            .params("{p1, p2} → {distance, horizontal, vertical, unit}")
            .noundo()
            .transparent()
            .interactive(|_| Ok(Box::new(DistanceM { points: Vec::new(), more: false, finished: false }))),
        CommandSpec::new("area", "Area", run_area)
            .menu(&["Tools", "Inquiry", "Area"])
            .alias(&["aa"])
            .params("{points: [[x,y],...]} | {handle} → {area, perimeter, unit}")
            .noundo()
            .interactive(|_| Ok(Box::new(AreaM::default()))),
    ]
}

fn length(points: &[Vec2]) -> f64 {
    points.iter().zip(points.iter().skip(1)).map(|(a, b)| a.dist(*b)).sum()
}

fn distance(a: Vec2, b: Vec2) -> Measured {
    let d = b - a;
    Measured::Distance { length: d.len(), horizontal: d.x.abs(), vertical: d.y.abs() }
}

fn run_distance(s: &mut Session, p: &Value) -> Result<Value> {
    let (a, b) = (point_req("dist", p, "p1")?, point_req("dist", p, "p2")?);
    let r = s.read_in();
    match distance(a, b).read_in(r) {
        Measured::Distance { length, horizontal, vertical } if length.is_finite() => {
            Ok(json!({ "distance": length, "horizontal": horizontal, "vertical": vertical, "unit": r.unit }))
        }
        _ => Err(bad("dist", "the distance is too large")),
    }
}

/// Measures one distance after another until it is ended; the last one stays shown until the next begins.
struct DistanceM {
    points: Vec<Vec2>,
    /// More than two points are given, and the lengths between them added.
    more: bool,
    /// The points are a finished measure: the next point begins another.
    finished: bool,
}

impl Interactive for DistanceM {
    fn name(&self) -> &'static str {
        "DIST"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        let point = |m: &str| Prompt::new(m, Accept::POINT);
        match (&self.points[..], self.more) {
            _ if self.finished => point("Specify first point"),
            ([], _) => point("Specify first point"),
            ([a], false) => point("Specify second point").kw(&["Multiple points"]).base(*a),
            ([a], true) => point("Specify second point").base(*a),
            ([.., a], _) => point("Specify next point").kw(&["Undo", "Total"]).default("Total").base(*a),
        }
    }
    fn input(&mut self, _s: &mut Session, i: Input) -> Result<Step> {
        match i {
            Input::Point(p) => {
                if std::mem::take(&mut self.finished) {
                    self.points.clear();
                    self.more = false;
                }
                self.points.push(p);
                self.finished = !self.more && self.points.len() > 1;
            }
            Input::Keyword(k) if k == "Multiple points" => self.more = true,
            Input::Keyword(k) if k == "Undo" => drop(self.points.pop()),
            _ if self.finished || self.points.len() < 2 => return Ok(Step::Done),
            _ => self.finished = true,
        }
        Ok(Step::Continue)
    }
    fn preview(&self, _s: &Session, c: Vec2) -> Vec<EntityKind> {
        let c = (!self.finished).then_some(c);
        let ends = self.points.iter().zip(self.points.iter().skip(1).chain(&c));
        ends.map(|(a, b)| line(*a, *b)).collect()
    }
    fn measured(&self, _s: &Session, c: Vec2) -> Option<Measured> {
        let mut points = self.points.clone();
        points.extend((!self.finished).then_some(c));
        match points[..] {
            [] | [_] => None,
            [a, b] => Some(distance(a, b)),
            _ => Some(Measured::Path { length: length(&points) }),
        }
    }
}

/// An area and the length round it.
#[derive(Clone, Copy)]
struct Outlined {
    area: f64,
    round: f64,
}

impl Outlined {
    fn of_points(points: &[Vec2]) -> Outlined {
        let outline = Polyline { vertices: points.iter().copied().map(PolyVertex::new).collect(), closed: true };
        Outlined { area: outline.area().abs(), round: outline.len() }
    }
    /// An open polyline has the area it would have closed, and its own length.
    fn of_shape(s: &Session, h: Handle) -> Result<Outlined> {
        match &s.doc()?.entity(h).ok_or_else(|| say("no such object"))?.kind {
            EntityKind::Circle(c) => Ok(Outlined { area: PI * c.radius * c.radius, round: TAU * c.radius }),
            EntityKind::LwPolyline(p) => {
                let outline = p.outline();
                let round = outline.len();
                Ok(Outlined { area: Polyline { closed: true, ..outline }.area().abs(), round })
            }
            _ => Err(say("The selected object has no area.")),
        }
    }
    fn measured(self) -> Measured {
        Measured::Area { area: self.area, perimeter: self.round }
    }
}

fn run_area(s: &mut Session, p: &Value) -> Result<Value> {
    let outlined = match points_param(p, "points") {
        Some(points) if points.len() < 3 => return Err(bad("area", "at least 3 points are needed")),
        Some(points) => Outlined::of_points(&points),
        None => Outlined::of_shape(s, targets(s, p)?.first().copied().ok_or_else(|| bad("area", "`points` or `handle` is required"))?)?,
    };
    let r = s.read_in();
    match outlined.measured().read_in(r) {
        Measured::Area { area, perimeter } if area.is_finite() && perimeter.is_finite() => {
            Ok(json!({ "area": area, "perimeter": perimeter, "unit": r.unit }))
        }
        _ => Err(bad("area", "the area is too large")),
    }
}

/// Measures one area after another until it is ended, by its corners or by the shapes clicked; they may be added up and taken
/// off. The last one stays shown until the next begins.
#[derive(Default)]
struct AreaM {
    points: Vec<Vec2>,
    /// Shapes are picked instead of corners given.
    shapes: bool,
    /// The areas so far added up, and whether the next is taken off; `None`: each is measured on its own.
    total: Option<(f64, bool)>,
    /// The last one measured, or the total with it.
    read: Option<Measured>,
    /// The corners are a finished measure: the next point begins another.
    finished: bool,
}

impl AreaM {
    fn take(&mut self, m: Outlined) {
        self.read = Some(match &mut self.total {
            None => m.measured(),
            Some((total, off)) => {
                *total += if *off { -m.area } else { m.area };
                Measured::TotalArea { area: *total }
            }
        });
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
        let points = if self.finished { &[] } else { &self.points[..] };
        match *points {
            _ if self.shapes => Prompt::new(format!("{mode}Select objects"), Accept::SELECT),
            [] => {
                let first = point("Specify first corner point");
                match self.total {
                    None if self.finished => first.kw(&["Object", "Add area", "Subtract area"]),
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
        if !matches!(i, Input::Enter) && std::mem::take(&mut self.finished) {
            self.points.clear();
        }
        match i {
            Input::Pick(shapes) => {
                for h in shapes {
                    match Outlined::of_shape(s, h) {
                        Ok(m) => self.take(m),
                        Err(e) => s.echo(e.to_string()),
                    }
                }
            }
            Input::Point(p) => self.points.push(p),
            Input::Keyword(k) if k == "Object" => self.shapes = true,
            Input::Keyword(k) if k == "Add area" => self.total = Some((sum, false)),
            Input::Keyword(k) if k == "Subtract area" => self.total = Some((sum, true)),
            Input::Keyword(k) if k == "Undo" => drop(self.points.pop()),
            Input::Enter if self.finished => return Ok(Step::Done),
            Input::Enter if self.shapes => {
                self.shapes = false;
                return Ok(if self.total.is_some() { Step::Continue } else { Step::Done });
            }
            Input::Enter if self.points.is_empty() => {
                self.shapes = self.total.is_none();
                return Ok(if self.shapes { Step::Continue } else { Step::Done });
            }
            Input::Enter | Input::Keyword(_) => {
                if self.points.len() > 2 {
                    self.take(Outlined::of_points(&self.points));
                    self.finished = self.total.is_none();
                } else if self.total.is_none() {
                    return Ok(Step::Done);
                }
                if !self.finished {
                    self.points.clear();
                }
            }
            _ => s.echo("*Invalid selection*"),
        }
        Ok(Step::Continue)
    }
    fn preview(&self, _s: &Session, c: Vec2) -> Vec<EntityKind> {
        if self.points.is_empty() || self.shapes {
            return Vec::new();
        }
        let c = (!self.finished).then_some(c);
        vec![poly(self.points.iter().copied().chain(c).map(PolyVertex::new).collect(), true, 0.0)]
    }
    fn measured(&self, _s: &Session, c: Vec2) -> Option<Measured> {
        match self.points[..] {
            _ if self.shapes || self.finished => self.read,
            [] => self.read,
            [a] => Some(distance(a, c)),
            _ => {
                let points: Vec<Vec2> = self.points.iter().copied().chain([c]).collect();
                Some(Outlined::of_points(&points).measured())
            }
        }
    }
}
