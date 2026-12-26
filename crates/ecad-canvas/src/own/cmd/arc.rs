// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! ARC: three points, or any three of its start, end, centre, angle, chord, radius and direction.

use serde_json::Value;

use super::arcs::{by_center_angle, by_center_chord, by_ends_angle, by_ends_direction, by_ends_radius, finite, last_end};
use super::params::{bad, f64_req, made, point_param, say};
use super::then::line;
use crate::own::doc::{self, EntityKind};
use crate::own::geom::{Arc, Vec2, norm_angle};
use crate::own::session::{Accept, CommandSpec, Input, Interactive, Prompt, Result, Session, Step, from_degrees, parse_angle, parse_distance};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("arc", "Arc", run)
            .menu(&["Draw", "Arc", "3 Points"])
            .alias(&["a"])
            .params("{p1, p2, p3} | {center, radius, start, end (degrees)} | {start, center, end}")
            .interactive(|_| Ok(Box::new(ArcM { by: By::ThreePoints, given: Vec::new(), goes_on: None }))),
    ]
}

fn kind(a: Arc) -> EntityKind {
    EntityKind::Arc(doc::Arc { center: a.center.to3(0.0), radius: a.radius, start: a.start, end: a.end })
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let point = |key| point_param(p, key);
    let a = if let (Some(a), Some(b), Some(c)) = (point("p1"), point("p2"), point("p3")) {
        Arc::from_3_points(a, b, c).ok_or_else(|| bad("arc", "points are collinear"))?
    } else if let (Some(start), Some(center), Some(end)) = (point("start"), point("center"), point("end")) {
        Arc::from_start_center_end(start, center, end)
    } else if let Some(center) = point("center") {
        let r = f64_req("arc", p, "radius")?;
        if r < 0.0 {
            return Err(bad("arc", "`radius` must be positive"));
        }
        Arc::new(center, r, from_degrees(f64_req("arc", p, "start")?), from_degrees(f64_req("arc", p, "end")?))
    } else {
        return Err(bad("arc", "give {p1,p2,p3}, {start,center,end} or {center,radius,start,end}"));
    };
    made(s.add_entity(kind(finite(a).ok_or_else(|| bad("arc", "these values do not define an arc"))?))?)
}

/// What the arc is made from, in the order it is asked for.
#[derive(Clone, Copy, PartialEq)]
enum By {
    ThreePoints,
    StartEndCenter,
    StartCenterEnd,
    StartCenterAngle,
    StartCenterChord,
    StartEndAngle,
    StartEndDirection,
    StartEndRadius,
    CenterStartEnd,
    CenterStartAngle,
    CenterStartChord,
}

/// The third value, when it is not a point. A point answers it too, measured from what is given already.
#[derive(Clone, Copy)]
enum Measure {
    /// The angle from the arc's start round its centre.
    Included { center: usize, from: usize },
    /// The way from a given point.
    Direction(usize),
    /// How far from a given point.
    Distance(usize),
}

/// What is asked for third: the words, and what is measured (`None`: a point).
type Third = (&'static str, Option<Measure>);

const START: &str = "Specify start point of arc";
const CENTER: &str = "Specify center point of arc";
const END: &str = "Specify end point of arc";
const ANGLE: &str = "Specify included angle";
const CHORD: &str = "Specify length of chord";
/// At the end of an arc that Ctrl turns the other way round.
const END_EITHER_WAY: &str = "Specify end point of arc (hold Ctrl to switch direction)";

impl By {
    fn third(self) -> Third {
        match self {
            By::ThreePoints | By::StartCenterEnd => (END, None),
            By::StartEndCenter => (CENTER, None),
            By::StartCenterAngle => (ANGLE, Some(Measure::Included { center: 1, from: 0 })),
            By::StartCenterChord => (CHORD, Some(Measure::Distance(0))),
            By::StartEndAngle => (ANGLE, Some(Measure::Direction(0))),
            By::StartEndDirection => ("Specify tangent direction for the start point of arc", Some(Measure::Direction(0))),
            By::StartEndRadius => ("Specify radius of arc", Some(Measure::Distance(1))),
            By::CenterStartEnd => (END_EITHER_WAY, None),
            By::CenterStartAngle => (ANGLE, Some(Measure::Included { center: 0, from: 1 })),
            By::CenterStartChord => (CHORD, Some(Measure::Distance(1))),
        }
    }
    /// What is asked for with `given` points there.
    fn asks(self, given: usize) -> Third {
        match (self, given) {
            (By::CenterStartEnd, 0) => (CENTER, None),
            (By::CenterStartEnd, 1) | (_, 0) => (START, None),
            (By::ThreePoints, 1) => ("Specify second point of arc", None),
            (By::StartEndCenter, 1) => (END, None),
            (_, 1) => (CENTER, None),
            _ => self.third(),
        }
    }
    /// The options there, and what each makes the arc from instead. The points given so far stay.
    fn options(self, given: usize) -> &'static [(&'static str, By)] {
        match (self, given) {
            (By::ThreePoints, 0) => &[("Center", By::CenterStartEnd)],
            (By::ThreePoints, 1) => &[("Center", By::StartCenterEnd), ("End", By::StartEndCenter)],
            (By::StartCenterEnd, 2) => &[("Angle", By::StartCenterAngle), ("chord Length", By::StartCenterChord)],
            (By::CenterStartEnd, 2) => &[("Angle", By::CenterStartAngle), ("chord Length", By::CenterStartChord)],
            (By::StartEndCenter, 2) => &[("Angle", By::StartEndAngle), ("Direction", By::StartEndDirection), ("Radius", By::StartEndRadius)],
            _ => &[],
        }
    }
    fn through(self, a: Vec2, b: Vec2, c: Vec2, other_way: bool) -> Option<Arc> {
        finite(match self {
            By::ThreePoints => Arc::from_3_points(a, b, c)?,
            By::StartEndCenter => Arc::from_start_center_end(a, c, b),
            By::StartCenterEnd => Arc::from_start_center_end(a, b, c),
            By::CenterStartEnd => {
                let arc = Arc::from_start_center_end(b, a, c);
                if other_way { Arc { start: arc.end, end: arc.start, ..arc } } else { arc }
            }
            _ => return None,
        })
    }
    fn measured(self, a: Vec2, b: Vec2, value: f64) -> Option<Arc> {
        match self {
            By::StartCenterAngle => by_center_angle(a, b, value),
            By::StartCenterChord => by_center_chord(a, b, value),
            By::StartEndAngle => by_ends_angle(a, b, value),
            By::StartEndDirection => by_ends_direction(a, b, Vec2::from_angle(value)),
            By::StartEndRadius => by_ends_radius(a, b, value),
            By::CenterStartAngle => by_center_angle(b, a, value),
            By::CenterStartChord => by_center_chord(b, a, value),
            _ => None,
        }
    }
}

struct ArcM {
    by: By,
    /// The points given so far.
    given: Vec<Vec2>,
    /// Enter at the first prompt: it goes on from the last line or arc, from this point and that way.
    goes_on: Option<(Vec2, Vec2)>,
}

/// The arc from `start` on, or with Ctrl the other way round.
fn going_on(s: &Session, (start, way): (Vec2, Vec2), end: Vec2) -> Option<Arc> {
    by_ends_direction(start, end, if s.ctrl_down { -way } else { way })
}

impl ArcM {
    /// Where the rubber band starts.
    fn base(&self) -> Option<Vec2> {
        let from = match self.by.asks(self.given.len()).1 {
            None => return self.given.last().copied(),
            Some(Measure::Included { center, .. }) => center,
            Some(Measure::Direction(from) | Measure::Distance(from)) => from,
        };
        self.given.get(from).copied()
    }
    /// The arc with the cursor or a point at `p` as the last answer.
    fn at(&self, s: &Session, p: Vec2) -> Option<Arc> {
        let [a, b] = self.given[..] else { return None };
        let from = |i: usize| if i == 0 { a } else { b };
        let value = match self.by.third().1 {
            None => return self.by.through(a, b, p, s.ctrl_down),
            Some(Measure::Included { center, from: start }) => norm_angle(from(center).angle_to(p) - from(center).angle_to(from(start))),
            Some(Measure::Direction(i)) => from(i).angle_to(p),
            Some(Measure::Distance(i)) => from(i).dist(p),
        };
        self.by.measured(a, b, value)
    }
    fn typed(&self, t: &str) -> Result<Option<Arc>> {
        let ([a, b], Some(measure)) = (&self.given[..], self.by.asks(self.given.len()).1) else { return Err(say("Point or value required.")) };
        let value = match measure {
            Measure::Distance(_) => parse_distance(t).ok_or_else(|| say("Requires numeric distance or a point."))?,
            _ => parse_angle(t).ok_or_else(|| say("Requires a valid angle."))?,
        };
        Ok(self.by.measured(*a, *b, value))
    }
}

impl Interactive for ArcM {
    fn name(&self) -> &'static str {
        "ARC"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        if let Some((start, _)) = self.goes_on {
            return Prompt::new(END_EITHER_WAY, Accept::POINT).base(start);
        }
        let (words, measure) = self.by.asks(self.given.len());
        let options: Vec<&str> = self.by.options(self.given.len()).iter().map(|(word, _)| *word).collect();
        let prompt = Prompt::new(words, if measure.is_some() { Accept::POINT_OR_NUMBER } else { Accept::POINT }).kw(&options).base_opt(self.base());
        if matches!(measure, Some(Measure::Distance(_))) { prompt.length() } else { prompt }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        let arc = match (i, self.goes_on) {
            (Input::Point(end), Some(from)) => going_on(s, from, end).ok_or_else(|| say("Invalid end point."))?,
            (Input::Enter, None) if self.by == By::ThreePoints && self.given.is_empty() => {
                self.goes_on = last_end(s);
                if self.goes_on.is_none() {
                    s.echo("No line or arc to continue.");
                    return Ok(Step::Cancel);
                }
                return Ok(Step::Continue);
            }
            (Input::Enter, _) => return Ok(Step::Cancel),
            (_, Some(_)) => return Err(say("Point required.")),
            (Input::Keyword(k), None) => {
                let option = self.by.options(self.given.len()).iter().find(|(word, _)| *word == k);
                self.by = option.ok_or_else(|| say("Point or value required."))?.1;
                return Ok(Step::Continue);
            }
            (Input::Point(p), None) if self.given.len() < 2 => {
                self.given.push(p);
                return Ok(Step::Continue);
            }
            (Input::Point(p), None) => self.at(s, p).ok_or_else(|| say("Invalid arc or circle for these values."))?,
            (Input::Text(t), None) => self.typed(&t)?.ok_or_else(|| say("Invalid arc or circle for these values."))?,
            _ => return Err(say("Point or value required.")),
        };
        s.add_entity(kind(arc))?;
        Ok(Step::Done)
    }
    fn preview(&self, s: &Session, c: Vec2) -> Vec<EntityKind> {
        if let Some(from) = self.goes_on {
            return going_on(s, from, c).map(kind).into_iter().collect();
        }
        self.base().map(|b| line(b, c)).into_iter().chain(self.at(s, c).map(kind)).collect()
    }
}
