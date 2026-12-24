// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! POLYGON: a polygon with equal sides, by its middle or by one side.

use serde_json::Value;

use super::params::{bad, bool_or, f64_opt, made, point_req, points_param, say, size_param};
use super::pline::poly;
use crate::own::doc::EntityKind;
use crate::own::geom::{PI, PolyVertex, TAU, Vec2};
use crate::own::session::{Accept, CommandSpec, Input, Interactive, Prompt, Result, Session, Step, from_degrees, parse_distance};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("polygon", "Polygon", run)
            .menu(&["Draw", "Polygon"])
            .alias(&["pol"])
            .params(
                "{sides, center, radius, inscribed?: bool (default true: the radius is to a corner, else to the middle of a side), \
                 angle?: deg of that radius (default: the bottom side is level)} | {sides, edge: [[x,y],[x,y]]}",
            )
            .interactive(|_| Ok(Box::new(PolygonM::default()))),
    ]
}

const FEWEST: usize = 3;
const MOST: usize = 1024;
/// The name the drawing keeps the last number of sides under.
const SIDES: &str = "POLYSIDES";

/// Around `center`, with a corner at `to`, or the middle of a side there when not `inscribed`.
fn around(center: Vec2, sides: usize, to: Vec2, inscribed: bool) -> EntityKind {
    let step = TAU / sides as f64;
    let (r, first) = (center.dist(to), center.angle_to(to));
    let (r, first) = if inscribed { (r, first) } else { (r / (step / 2.0).cos(), first + step / 2.0) };
    poly((0..sides).map(|i| PolyVertex::new(Vec2::polar(center, r, first + step * i as f64))).collect(), true, 0.0)
}

/// The same with a level bottom side.
fn level(center: Vec2, sides: usize, radius: f64, inscribed: bool) -> EntityKind {
    let down = -PI / 2.0;
    let angle = if inscribed { down + PI / sides as f64 } else { down };
    around(center, sides, Vec2::polar(center, radius, angle), inscribed)
}

/// With its first side from `a` to `b`, the others counterclockwise from there.
fn on_side(a: Vec2, b: Vec2, sides: usize) -> EntityKind {
    let (length, first, step) = (a.dist(b), a.angle_to(b), TAU / sides as f64);
    let next = |at: &mut Vec2, i: usize| {
        let corner = *at;
        *at = Vec2::polar(corner, length, first + step * i as f64);
        Some(PolyVertex::new(corner))
    };
    poly((0..sides).scan(a, next).collect(), true, 0.0)
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let given = p.get("sides").filter(|v| !v.is_null()).map_or(Some(4), Value::as_u64);
    let sides = given.and_then(|n| usize::try_from(n).ok()).filter(|n| (FEWEST..=MOST).contains(n));
    let sides = sides.ok_or_else(|| bad("polygon", format!("sides must be {FEWEST}..{MOST}")))?;
    if let Some(edge) = points_param(p, "edge") {
        let [a, b, ..] = edge[..] else { return Err(bad("polygon", "edge needs 2 points")) };
        if a.near(b, 1e-12) {
            return Err(bad("polygon", "edge endpoints must differ"));
        }
        return made(s.add_entity(on_side(a, b, sides))?);
    }
    let center = point_req("polygon", p, "center")?;
    let radius = size_param("polygon", p, "radius", false)?.ok_or_else(|| bad("polygon", "`radius` (number) is required"))?;
    let inscribed = bool_or(p, "inscribed", true);
    made(s.add_entity(match f64_opt(p, "angle") {
        Some(angle) => around(center, sides, Vec2::polar(center, radius, from_degrees(angle)), inscribed),
        None => level(center, sides, radius, inscribed),
    })?)
}

#[derive(Clone, Copy, Default)]
enum Ask {
    #[default]
    Sides,
    Center,
    /// Which circle the radius is of.
    Circle(Vec2),
    Radius(Vec2, bool),
    Edge(Option<Vec2>),
}

#[derive(Default)]
struct PolygonM {
    sides: usize,
    ask: Ask,
}

fn last_sides(s: &Session) -> usize {
    let last = s.doc().map_or(4, |d| d.header.i64(SIDES, 4));
    usize::try_from(last).unwrap_or(FEWEST).clamp(FEWEST, MOST)
}

impl Interactive for PolygonM {
    fn name(&self) -> &'static str {
        "POLYGON"
    }
    fn prompt(&self, s: &Session) -> Prompt {
        let point = |m: &str| Prompt::new(m, Accept::POINT);
        match self.ask {
            Ask::Sides => Prompt::new("Enter number of sides", Accept::NUMBER).default(last_sides(s).to_string()),
            Ask::Center => point("Specify center of polygon").kw(&["Edge"]),
            Ask::Circle(_) => Prompt::new("Enter an option", Accept::KEYWORD)
                .kw(&["Inscribed in circle", "Circumscribed about circle"])
                .default("Inscribed in circle"),
            Ask::Radius(c, _) => Prompt::new("Specify radius of circle", Accept::POINT_OR_NUMBER).base(c).distance(),
            Ask::Edge(None) => point("Specify first endpoint of edge"),
            Ask::Edge(Some(a)) => point("Specify second endpoint of edge").base(a),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        let positive = || say("Value must be positive and nonzero.");
        let kind = match (self.ask, i) {
            (Ask::Sides, i) => {
                self.sides = match i {
                    Input::Text(t) => {
                        let sides = t.trim().parse().ok().filter(|n| (FEWEST..=MOST).contains(n));
                        sides.ok_or_else(|| say("Requires an integer between 3 and 1024."))?
                    }
                    _ => last_sides(s),
                };
                s.doc_mut()?.header.set_i64(SIDES, self.sides as i64);
                self.ask = Ask::Center;
                return Ok(Step::Continue);
            }
            (Ask::Radius(c, inscribed), Input::Point(p)) => {
                if c.near(p, 1e-12) {
                    return Err(positive());
                }
                around(c, self.sides, p, inscribed)
            }
            (Ask::Radius(c, inscribed), Input::Text(t)) => {
                let r = parse_distance(&t).ok_or_else(|| say("Requires numeric distance or point."))?;
                if !(r.is_finite() && r > 0.0) {
                    return Err(positive());
                }
                level(c, self.sides, r, inscribed)
            }
            (Ask::Edge(Some(a)), Input::Point(b)) => {
                if a.near(b, 1e-12) {
                    return Err(say("Edge endpoints must differ."));
                }
                on_side(a, b, self.sides)
            }
            (ask, i) => {
                self.ask = match (ask, i) {
                    (Ask::Center, Input::Keyword(_)) => Ask::Edge(None),
                    (Ask::Center, Input::Point(p)) => Ask::Circle(p),
                    (Ask::Circle(c), i) => Ask::Radius(c, !matches!(i, Input::Keyword(k) if k.starts_with('C'))),
                    (Ask::Edge(None), Input::Point(p)) => Ask::Edge(Some(p)),
                    (ask, _) => ask,
                };
                return Ok(Step::Continue);
            }
        };
        s.add_entity(kind)?;
        Ok(Step::Done)
    }
    fn preview(&self, _s: &Session, c: Vec2) -> Vec<EntityKind> {
        match self.ask {
            Ask::Radius(center, inscribed) => vec![around(center, self.sides, c, inscribed)],
            Ask::Edge(Some(a)) => vec![on_side(a, c, self.sides)],
            _ => Vec::new(),
        }
    }
}
