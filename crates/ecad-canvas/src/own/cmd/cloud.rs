// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! REVCLOUD: a revision cloud round a rectangle, a polygon, a path or a closed shape. It is a closed polyline of arcs.

use serde_json::Value;

use super::params::{bad, bool_or, made, point_param, points_param, say, str_param, targets};
use super::pline::poly;
use crate::own::doc::{EntityKind, Handle, LwPolyline};
use crate::own::geom::{Circle, PolyVertex, Polyline, Vec2, shoelace};
use crate::own::session::{Accept, CommandSpec, Input, Interactive, Prompt, Result, Session, Step, parse_distance};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("revcloud", "Revision Cloud", run)
            .menu(&["Draw", "Revision Cloud"])
            .params("{p1, p2} | {points: [...]} | {freehand: [...]} | {handle}, arcLength?, style?: normal|calligraphy, reverse?")
            .interactive(|s| Ok(Box::new(CloudM { round: Round::Box, points: Vec::new(), style: Style::new(s), ask: None }))),
    ]
}

/// The bulge of every arc: about 110 degrees.
const BULGE: f64 = 0.520567050552;
/// The most points a boundary may have, and arcs a cloud.
const MOST: usize = 20_000;

/// The arc length new clouds have, kept with the drawing.
fn kept_arc(s: &Session) -> f64 {
    let kept = |header: &crate::own::doc::Header| {
        let first = if header.i64("MEASUREMENT", 0) == 1 { 15.0 } else { 0.5 };
        header.f64("REVCLOUDARCLEN", first)
    };
    s.doc().map_or(0.5, |d| kept(&d.header)).max(1e-6)
}

#[derive(Clone, Copy)]
struct Style {
    /// How far apart the arcs' ends are, about.
    arc: f64,
    /// The arcs swell from nothing to a width.
    calligraphy: bool,
}

impl Style {
    fn new(s: &Session) -> Self {
        Style { arc: kept_arc(s), calligraphy: false }
    }

    /// The cloud round `boundary`. `sides`: with an arc's end at each corner; otherwise evenly round it.
    fn cloud(self, boundary: &[Vec2], sides: bool, reverse: bool) -> Option<EntityKind> {
        let mut corners: Vec<Vec2> = boundary.iter().copied().filter(|p| p.is_finite()).collect();
        corners.dedup_by(|b, a| a.near(*b, 1e-9));
        while corners.len() > 1 && corners.first().zip(corners.last()).is_some_and(|(a, b)| a.near(*b, 1e-9)) {
            corners.pop();
        }
        let area = shoelace(&corners);
        if corners.len() < 3 || area.abs() < 1e-12 || !(self.arc.is_finite() && self.arc > 0.0) {
            return None;
        }
        if area < 0.0 {
            corners.reverse();
        }
        let next = corners.iter().cycle().skip(1);
        let edges: Vec<(Vec2, Vec2)> = corners.iter().copied().zip(next.copied()).collect();
        let round: f64 = edges.iter().map(|(a, b)| a.dist(*b)).sum();
        let arc = self.arc.max(round / MOST as f64);
        let count = |length: f64, least: usize| ((length / arc).round() as usize).clamp(least, MOST);
        let ends: Vec<Vec2> = if sides {
            let along = |&(a, b): &(Vec2, Vec2)| {
                let n = count(a.dist(b), 1);
                (0..n).map(move |i| a.lerp(b, i as f64 / n as f64))
            };
            edges.iter().flat_map(along).collect()
        } else {
            let n = count(round, 3);
            evenly(&edges, round / n as f64, n)
        };
        let bulge = if reverse { -BULGE } else { BULGE };
        let width = if self.calligraphy { self.arc * 0.15 } else { 0.0 };
        Some(poly(ends.into_iter().map(|p| PolyVertex { end_width: width, ..PolyVertex::with_bulge(p, bulge) }).collect(), true, 0.0))
    }
}

/// A cloud round the closed outline `corners`, its arcs' ends about `arc` apart and one at each corner; none when the outline
/// has no area.
pub fn cloud_round(corners: &[Vec2], arc: f64) -> Option<EntityKind> {
    Style { arc, calligraphy: false }.cloud(corners, true, false)
}

/// `n` points along the edges, `step` apart.
fn evenly(edges: &[(Vec2, Vec2)], step: f64, n: usize) -> Vec<Vec2> {
    let mut out = Vec::with_capacity(n);
    let mut before = 0.0;
    for (a, b) in edges {
        let length = a.dist(*b);
        while out.len() < n && out.len() as f64 * step < before + length {
            out.push(a.lerp(*b, (out.len() as f64 * step - before) / length));
        }
        before += length;
    }
    out
}

/// The outline of a closed shape, in straight pieces.
fn outline(s: &Session, h: Handle) -> Result<Vec<Vec2>> {
    match s.doc()?.entity(h).map(|e| &e.kind) {
        Some(EntityKind::LwPolyline(LwPolyline { vertices, closed: true, .. })) => {
            Ok(Polyline { vertices: vertices.clone(), closed: true }.tessellate(1e-3))
        }
        Some(EntityKind::Circle(c)) => {
            let mut points = Vec::new();
            Circle::new(c.center.xy(), c.radius).tessellate(c.radius * 1e-3, &mut points);
            Ok(points)
        }
        _ => Err(say("Select a closed polyline or circle.")),
    }
}

fn rectangle(a: Vec2, b: Vec2) -> Vec<Vec2> {
    vec![a, Vec2::new(b.x, a.y), b, Vec2::new(a.x, b.y)]
}

/// Puts the cloud on the page, in the place of the shape it was made from and with its layer and colour.
fn add(s: &mut Session, cloud: EntityKind, from: Option<Handle>) -> Result<Handle> {
    let h = s.add_entity(cloud)?;
    if let Some(from) = from {
        let d = s.doc_mut()?;
        if let Some(common) = d.entity(from).map(|e| e.common.clone()) {
            d.modify_entity(h, |e| e.common = common)?;
        }
        d.remove_entity(from);
    }
    Ok(h)
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let arc = p.get("arcLength").and_then(Value::as_f64).filter(|v| v.is_finite() && *v > 0.0).unwrap_or_else(|| kept_arc(s));
    let style = Style { arc, calligraphy: str_param(p, "style").is_some_and(|x| x.eq_ignore_ascii_case("calligraphy")) };
    let (points, sides, from) = if let (Some(a), Some(b)) = (point_param(p, "p1"), point_param(p, "p2")) {
        (rectangle(a, b), true, None)
    } else if let Some(points) = points_param(p, "points") {
        (points, true, None)
    } else if let Some(points) = points_param(p, "freehand") {
        (points, false, None)
    } else if let Some(h) = p.get("handle").and(targets(s, p)?.first().copied()) {
        (outline(s, h)?, false, Some(h))
    } else {
        return Err(bad("revcloud", "give {p1, p2}, {points}, {freehand} or {handle}"));
    };
    if points.len() > MOST {
        return Err(bad("revcloud", "too many points"));
    }
    let cloud = style.cloud(&points, sides, bool_or(p, "reverse", false)).ok_or_else(|| bad("revcloud", "the boundary needs an area"))?;
    made(add(s, cloud, from)?)
}

/// What the points go round.
#[derive(Clone, Copy, PartialEq)]
enum Round {
    /// A rectangle by two corners.
    Box,
    Polygon,
    Path,
}

enum Ask {
    Arc,
    Style,
    Shape,
    /// A shape was picked: which way the arcs bulge.
    Reverse(Handle, Vec<Vec2>),
}

struct CloudM {
    round: Round,
    points: Vec<Vec2>,
    style: Style,
    ask: Option<Ask>,
}

impl CloudM {
    /// The cloud with these points.
    fn cloud(&self, points: &[Vec2]) -> Option<EntityKind> {
        match (self.round, points) {
            (Round::Box, [a, b, ..]) => self.style.cloud(&rectangle(*a, *b), true, false),
            _ => self.style.cloud(points, self.round == Round::Polygon, false),
        }
    }
    fn finish(&self, s: &mut Session) -> Result<Step> {
        let cloud = self.cloud(&self.points).ok_or_else(|| say("The revision cloud needs at least three points enclosing an area."))?;
        add(s, cloud, None)?;
        s.echo("Revision cloud finished.");
        Ok(Step::Done)
    }
    fn answer(&mut self, s: &mut Session, ask: Ask, i: Input) -> Result<Step> {
        match (ask, i) {
            (Ask::Arc, Input::Text(t)) => {
                let Some(arc) = parse_distance(&t).filter(|v| *v > 0.0) else {
                    self.ask = Some(Ask::Arc);
                    return Err(say("Requires a positive value."));
                };
                self.style.arc = arc;
                s.doc_mut()?.header.set_f64("REVCLOUDARCLEN", arc);
            }
            (Ask::Style, Input::Keyword(k)) => self.style.calligraphy = k == "Calligraphy",
            (Ask::Shape, Input::Enter) => return Ok(Step::Cancel),
            (Ask::Shape, Input::Point(p)) => {
                self.ask = Some(Ask::Shape);
                let h = s.pick_object(p, s.reach())?.ok_or_else(|| say("*Invalid selection*"))?;
                let points = outline(s, h)?;
                self.style.cloud(&points, false, false).ok_or_else(|| say("The object has no area."))?;
                self.ask = Some(Ask::Reverse(h, points));
            }
            (Ask::Reverse(h, points), i) => {
                let reverse = matches!(i, Input::Keyword(k) if k == "Yes");
                let cloud = self.style.cloud(&points, false, reverse).ok_or_else(|| say("The object has no area."))?;
                add(s, cloud, Some(h))?;
                s.echo("Revision cloud finished.");
                return Ok(Step::Done);
            }
            _ => {}
        }
        Ok(Step::Continue)
    }
}

impl Interactive for CloudM {
    fn name(&self) -> &'static str {
        "REVCLOUD"
    }
    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        s.echo(format!("Arc length: {:.4}   Style: Normal   Type: Rectangular", self.style.arc));
        Ok(Step::Continue)
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        let point = |m: &str| Prompt::new(m, Accept::POINT);
        match &self.ask {
            Some(Ask::Reverse(..)) => return Prompt::new("Reverse direction", Accept::KEYWORD).kw(&["Yes", "No"]).default("No"),
            Some(Ask::Arc) => return Prompt::new("Specify length of arc", Accept::NUMBER).default(format!("{:.4}", self.style.arc)),
            Some(Ask::Style) => return Prompt::new("Select arc style", Accept::KEYWORD).kw(&["Normal", "Calligraphy"]).default("Normal"),
            Some(Ask::Shape) => return point("Select object"),
            None => {}
        }
        let words = match (self.round, self.points.is_empty()) {
            (Round::Box, true) => "Specify first corner point",
            (Round::Polygon, true) => "Specify start point",
            (Round::Path, true) => "Specify first point",
            (Round::Box, false) => "Specify opposite corner",
            (Round::Polygon, false) => "Specify next point",
            (Round::Path, false) => "Guide crosshairs along cloud path",
        };
        match (self.round, self.points[..].last()) {
            (_, None) => point(words).kw(&["Arc length", "Object", "Rectangular", "Polygonal", "Freehand", "Style"]).default("Object"),
            (Round::Box, Some(p)) => point(words).corner(*p),
            (Round::Polygon, Some(p)) if self.points.len() > 1 => point(words).kw(&["Undo"]).base(*p),
            (_, Some(p)) => point(words).base(*p),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        if let Some(ask) = self.ask.take() {
            return self.answer(s, ask, i);
        }
        match i {
            Input::Keyword(k) => match k.as_str() {
                "Arc length" => self.ask = Some(Ask::Arc),
                "Object" => self.ask = Some(Ask::Shape),
                "Style" => self.ask = Some(Ask::Style),
                "Rectangular" => self.round = Round::Box,
                "Polygonal" => self.round = Round::Polygon,
                "Freehand" => self.round = Round::Path,
                _ => {
                    self.points.pop();
                }
            },
            Input::Point(p) => {
                self.points.push(p);
                if (self.round == Round::Box && self.points.len() == 2) || self.points.len() > MOST {
                    return self.finish(s);
                }
            }
            Input::Enter if self.points.is_empty() => self.ask = Some(Ask::Shape),
            Input::Enter => return self.finish(s),
            _ => {}
        }
        Ok(Step::Continue)
    }
    fn preview(&self, _s: &Session, c: Vec2) -> Vec<EntityKind> {
        if self.points.is_empty() || self.ask.is_some() {
            return Vec::new();
        }
        let points: Vec<Vec2> = self.points.iter().copied().chain([c]).collect();
        // Too many arcs to draw for every place of the cursor, or no area yet: the path itself.
        let shown = self.cloud(&points).filter(|k| matches!(k, EntityKind::LwPolyline(p) if p.vertices.len() < 2000));
        vec![shown.unwrap_or_else(|| poly(points.into_iter().map(PolyVertex::new).collect(), false, 0.0))]
    }
}
