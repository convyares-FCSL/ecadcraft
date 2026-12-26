// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! OFFSET: a copy of a line, circle, arc or polyline beside it, at one distance all along.

use std::sync::Arc as Shared;

use serde_json::Value;

use super::history::take_back;
use super::params::{bad, bool_or, f64_req, made, point_req, say, str_param, targets};
use super::path::Path;
use super::pline::poly;
use super::select::{is_locked, pick_one};
use super::then::line;
use crate::own::doc::{Drawing, EntityKind, Handle};
use crate::own::geom::{Line, PolyVertex, Segment, Vec2, arc_to_bulge, ccw_sweep, intersect_segments_ext};
use crate::own::session::{Accept, CommandSpec, Input, Interactive, Prompt, Result, Session, Step, parse_distance};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("offset", "Offset", run)
            .menu(&["Modify", "Offset"])
            .alias(&["o"])
            .params("{handle, distance, side: [x,y], erase?: bool, layer?: \"source\"|\"current\"}")
            .interactive(|_| Ok(Box::new(OffsetM { ask: Ask::Distance(None), by: By::Through, again: false, before: Vec::new() }))),
    ]
}

/// The names the drawing keeps the last distance and choices under.
const DISTANCE: &str = "OFFSETDIST";
const ERASES: &str = "OFFSETERASE";
const TO_CURRENT: &str = "OFFSETLAYER";

/// `k` at `distance` on the side of it where `side` lies; `None` when nothing is left there.
fn beside(k: &EntityKind, distance: f64, side: Vec2) -> Option<EntityKind> {
    let round = |center: Vec2, radius: f64| {
        let r = if side.dist(center) < radius { radius - distance } else { radius + distance };
        (r > 1e-12).then_some(r)
    };
    match k {
        EntityKind::Line(l) => {
            let l = Line::new(l.a.xy(), l.b.xy());
            let l = l.offset(if l.side(side) >= 0.0 { distance } else { -distance });
            Some(line(l.a, l.b))
        }
        EntityKind::Circle(c) => round(c.center.xy(), c.radius).map(|radius| EntityKind::Circle(crate::own::doc::Circle { radius, ..c.clone() })),
        EntityKind::Arc(a) => round(a.center.xy(), a.radius).map(|radius| EntityKind::Arc(crate::own::doc::Arc { radius, ..a.clone() })),
        EntityKind::LwPolyline(p) => {
            let segments = p.outline().segments();
            let far = |s: &&Segment| s.closest(side).dist(side);
            let nearest = segments.iter().min_by(|a, b| far(a).total_cmp(&far(b)))?;
            let left = nearest.tangent(0.5).cross(side - nearest.closest(side)) > 0.0;
            let vertices = side_by_side(&segments, if left { distance } else { -distance }, p.closed)?;
            Some(poly(vertices, p.closed, p.const_width))
        }
        _ => None,
    }
}

/// Every piece moved `by` to its left, each reaching to where it meets the next.
fn side_by_side(segments: &[Segment], by: f64, closed: bool) -> Option<Vec<PolyVertex>> {
    let moved: Vec<Segment> = segments.iter().filter_map(|s| s.offset(by)).collect();
    let meet = |a: &Segment, b: &Segment| {
        if a.end().near(b.start(), 1e-9) {
            return b.start();
        }
        let far = |x: &Vec2| x.dist(a.end());
        intersect_segments_ext(a, b, true).into_iter().min_by(|x, y| far(x).total_cmp(&far(y))).unwrap_or(b.start())
    };
    let (first, last) = (moved.first()?, moved.last()?);
    let round = closed.then(|| meet(last, first));
    let mut start = round.unwrap_or(first.start());
    let mut out = Vec::with_capacity(moved.len() + 1);
    for (i, s) in moved.iter().enumerate() {
        let end = moved.get(i + 1).map(|next| meet(s, next)).or(round).unwrap_or(s.end());
        let bulge = match s {
            Segment::Line(_) => 0.0,
            Segment::Arc { arc, ccw } => {
                let [from, to] = [start, end].map(|p| arc.center.angle_to(p));
                let sweep = match ccw {
                    _ if start.near(end, 1e-9) => arc.sweep(),
                    true => ccw_sweep(from, to),
                    false => ccw_sweep(to, from),
                };
                arc_to_bulge(if *ccw { sweep } else { -sweep })
            }
        };
        out.push(PolyVertex::with_bulge(start, bulge));
        start = end;
    }
    if !closed {
        out.push(PolyVertex::new(start));
    }
    Some(out)
}

/// Adds the copy of `h`, and gives it. With `erase` the shape itself goes, unless its layer is locked.
fn copy(s: &mut Session, h: Handle, distance: f64, side: Vec2, erase: bool, to_current: bool) -> Result<Handle> {
    let e = s.doc()?.entity(h).ok_or_else(|| say("no such object"))?;
    let kind = beside(&e.kind, distance, side).ok_or_else(|| say("Cannot offset that object."))?;
    let mut common = e.common.clone();
    if to_current {
        common.layer = s.current_common().layer;
    }
    let d = s.doc_mut()?;
    let copy = d.add(common, kind);
    if erase && !is_locked(d, h) {
        d.remove_entity(h);
    }
    Ok(copy)
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let h = targets(s, p)?.first().copied().ok_or_else(|| bad("offset", "`handle` is required"))?;
    let distance = f64_req("offset", p, "distance")?.abs();
    if distance == 0.0 {
        return Err(bad("offset", "Requires a positive distance."));
    }
    let to_current = match str_param(p, "layer").map(str::to_ascii_lowercase).as_deref() {
        None | Some("source") => false,
        Some("current") => true,
        Some(_) => return Err(bad("offset", "`layer` is \"source\" or \"current\"")),
    };
    let side = point_req("offset", p, "side")?;
    made(copy(s, h, distance, side, bool_or(p, "erase", false), to_current)?)
}

#[derive(Clone, Copy)]
enum By {
    Distance(f64),
    /// The copy goes through the point given.
    Through,
}

#[derive(Clone, Copy)]
enum Ask {
    /// Typed, or from one point to another.
    Distance(Option<Vec2>),
    /// A choice, kept under this name.
    Choice(&'static str),
    Shape,
    Side(Handle),
}

struct OffsetM {
    ask: Ask,
    by: By,
    /// Each point makes a copy of the last copy.
    again: bool,
    before: Vec<Shared<Drawing>>,
}

/// Whether the source is erased, and whether copies go on the current layer.
fn choices(s: &Session) -> [bool; 2] {
    [ERASES, TO_CURRENT].map(|name| s.doc().is_ok_and(|d| d.header.i64(name, 0) != 0))
}

fn last_distance(s: &Session) -> Option<f64> {
    s.doc().ok().map(|d| d.header.f64(DISTANCE, -1.0)).filter(|d| *d > 0.0)
}

impl OffsetM {
    fn distance(&self, k: &EntityKind, p: Vec2) -> f64 {
        match self.by {
            By::Distance(d) => d,
            By::Through => Path::of(k).map_or(0.0, |path| path.nearest(p).distance),
        }
    }
    fn set_distance(&mut self, s: &mut Session, d: f64) -> Result<Ask> {
        if !(d.is_finite() && d > 0.0) {
            return Err(say("Requires a positive distance."));
        }
        s.doc_mut()?.header.set_f64(DISTANCE, d);
        self.by = By::Distance(d);
        Ok(Ask::Shape)
    }
    fn copy(&mut self, s: &mut Session, h: Handle, p: Vec2) -> Result<Ask> {
        let before = s.state()?.doc.clone();
        let distance = s.doc()?.entity(h).map_or(0.0, |e| self.distance(&e.kind, p));
        let [erase, to_current] = choices(s);
        match copy(s, h, distance, p, erase, to_current) {
            Ok(copy) => {
                self.before.push(before);
                Ok(if self.again { Ask::Side(copy) } else { Ask::Shape })
            }
            Err(e) => {
                s.echo(e.to_string());
                Ok(if self.again { Ask::Side(h) } else { Ask::Shape })
            }
        }
    }
}

impl Interactive for OffsetM {
    fn name(&self) -> &'static str {
        "OFFSET"
    }
    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        let [erase, to_current] = choices(s);
        s.echo(format!(
            "Current settings: Erase source={}  Layer={}",
            if erase { "Yes" } else { "No" },
            if to_current { "Current" } else { "Source" }
        ));
        // One shape selected before is the first one copied.
        if s.selection().len() != 1 {
            s.set_selection(Vec::new());
        }
        Ok(Step::Continue)
    }
    fn prompt(&self, s: &Session) -> Prompt {
        let point = |m: &str| Prompt::new(m, Accept::POINT);
        match self.ask {
            Ask::Distance(None) => Prompt::new("Specify offset distance", Accept::POINT_OR_NUMBER)
                .length()
                .kw(&["Through", "Erase", "Layer"])
                .default(last_distance(s).map_or("Through".into(), |d| format!("{d:.4}"))),
            Ask::Distance(Some(a)) => point("Specify second point").base(a),
            Ask::Choice(name) => {
                let [erase, to_current] = choices(s);
                let (words, options, on) = if name == ERASES {
                    ("Erase source object after offsetting?", ["Yes", "No"], erase)
                } else {
                    ("Enter layer option for offset objects", ["Current", "Source"], to_current)
                };
                Prompt::new(words, Accept::KEYWORD).kw(&options).default(options[usize::from(!on)])
            }
            Ask::Shape => point("Select object to offset").kw(&["Exit", "Undo"]).default("Exit"),
            Ask::Side(_) => {
                let words = if matches!(self.by, By::Through) { "Specify through point" } else { "Specify point on side to offset" };
                let p = point(words);
                if self.again { p.kw(&["Exit", "Undo"]).default("next object") } else { p.kw(&["Exit", "Multiple", "Undo"]).default("Exit") }
            }
        }
    }
    fn cancelled(&mut self, s: &mut Session) {
        s.set_selection(Vec::new());
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        let known = matches!(self.ask, Ask::Distance(_));
        self.ask = match (self.ask, i) {
            (Ask::Distance(_), Input::Text(t)) => {
                let d = parse_distance(&t).ok_or_else(|| say("Requires a positive distance."))?;
                self.set_distance(s, d)?
            }
            (Ask::Distance(None), Input::Point(p)) => Ask::Distance(Some(p)),
            (Ask::Distance(Some(a)), Input::Point(p)) => self.set_distance(s, a.dist(p))?,
            (Ask::Distance(_), Input::Keyword(k)) if k == "Erase" => Ask::Choice(ERASES),
            (Ask::Distance(_), Input::Keyword(k)) if k == "Layer" => Ask::Choice(TO_CURRENT),
            (Ask::Distance(_), i) => {
                self.by = match last_distance(s) {
                    Some(d) if matches!(i, Input::Enter) => By::Distance(d),
                    _ => By::Through,
                };
                Ask::Shape
            }
            (Ask::Choice(name), i) => {
                if let Input::Keyword(k) = i {
                    s.doc_mut()?.header.set_i64(name, i64::from(k == "Yes" || k == "Current"));
                }
                Ask::Distance(None)
            }
            (Ask::Side(_), Input::Enter) if self.again => {
                self.again = false;
                Ask::Shape
            }
            (ask, Input::Keyword(k)) if k == "Undo" => {
                take_back(s, &mut self.before)?;
                self.again = false;
                if matches!(ask, Ask::Side(_)) { Ask::Shape } else { ask }
            }
            (ask, Input::Keyword(k)) if k == "Multiple" => {
                self.again = true;
                ask
            }
            (_, Input::Enter | Input::Keyword(_)) => {
                s.set_selection(Vec::new());
                return Ok(Step::Done);
            }
            (Ask::Shape, Input::Point(p)) => Ask::Side(pick_one(s, p)?),
            (Ask::Side(h), Input::Point(p)) => self.copy(s, h, p)?,
            (ask, _) => ask,
        };
        let selected = s.selection().first().copied();
        match (self.ask, selected) {
            // The shape selected before the command.
            (Ask::Shape, Some(h)) if known => self.ask = Ask::Side(h),
            (Ask::Side(h), _) => s.set_selection(vec![h]),
            (Ask::Shape, _) => s.set_selection(Vec::new()),
            _ => {}
        }
        Ok(Step::Continue)
    }
    fn preview(&self, s: &Session, c: Vec2) -> Vec<EntityKind> {
        let Ok(d) = s.doc() else { return Vec::new() };
        match self.ask {
            Ask::Distance(Some(a)) => vec![line(a, c)],
            Ask::Side(h) => d.entity(h).and_then(|e| beside(&e.kind, self.distance(&e.kind, c), c)).into_iter().collect(),
            _ => Vec::new(),
        }
    }
}
