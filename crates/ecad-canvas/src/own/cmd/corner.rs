// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! FILLET and CHAMFER: a corner rounded, or cut off. `corner_shape` works it out.
//!
//! # Semantics
//! - Each shape keeps the side it was picked on. Two lines, arcs or circles stay two shapes with an arc or line between them;
//!   a polyline takes the other one in, and the arc too.
//! - The radius, distances and angle last used are kept in the drawing.
//! - With "No trim" both shapes stay as they are and only the arc or line is added.

use std::sync::Arc as Shared;

use serde_json::{Value, json};

use super::corner_shape::{Cut, Made, corner_within, every_corner, join_at_corner};
use super::history::take_back;
use super::params::{bad, bool_or, f64_opt, point_req, say, size_param, targets};
use super::select::free;
use crate::own::doc::{Drawing, EntityKind, Handle};
use crate::own::geom::{PI, Vec2};
use crate::own::session::{
    Accept, CommandSpec, Input, Interactive, Prompt, Result, Session, Step, from_degrees, parse_angle, parse_distance, to_degrees,
};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("fillet", "Fillet", fillet)
            .menu(&["Modify", "Fillet"])
            .alias(&["f"])
            .params(
                "{h1, p1, h2, p2, radius? (default the last one; 0: they meet), trim?: bool} (p1 and p2: on the side that stays) | \
                 {handle, polyline: true, radius?} (every corner)",
            )
            .interactive(|_| Ok(Box::new(CornerM::new(false)))),
        CommandSpec::new("chamfer", "Chamfer", chamfer)
            .menu(&["Modify", "Chamfer"])
            .alias(&["cha"])
            .params("{h1, p1, h2, p2, d1?, d2? | length, angle (degrees), trim?: bool} | {handle, polyline: true, d1?, d2? | length, angle}")
            .interactive(|_| Ok(Box::new(CornerM::new(true)))),
    ]
}

/// The names the drawing keeps the last values under.
const RADIUS: &str = "FILLETRAD";
const FIRST: &str = "CHAMFERA";
const SECOND: &str = "CHAMFERB";
const LENGTH: &str = "CHAMFERC";
const ANGLE: &str = "CHAMFERD";
const BY_ANGLE: &str = "CHAMMODE";
const TRIMS: &str = "TRIMMODE";

fn fillet(s: &mut Session, p: &Value) -> Result<Value> {
    let radius = size_param("fillet", p, "radius", true)?.unwrap_or(s.doc()?.header.f64(RADIUS, 0.0));
    run(s, p, "fillet", Cut::Round(radius), ["filleted", "arc"])
}

fn chamfer(s: &mut Session, p: &Value) -> Result<Value> {
    let cut = match (size_param("chamfer", p, "length", true)?, f64_opt(p, "angle").filter(|a| (0.0..180.0).contains(a))) {
        (Some(length), Some(angle)) => Cut::Angled(length, from_degrees(angle)),
        (None, None) => {
            let d1 = size_param("chamfer", p, "d1", true)?.unwrap_or(s.doc()?.header.f64(FIRST, 0.0));
            Cut::Straight(d1, size_param("chamfer", p, "d2", true)?.unwrap_or(d1))
        }
        _ => return Err(bad("chamfer", "`length` (>= 0) and `angle` (degrees, 0 to 180) go together")),
    };
    run(s, p, "chamfer", cut, ["chamfered", "line"])
}

fn run(s: &mut Session, p: &Value, cmd: &str, cut: Cut, [count, one]: [&str; 2]) -> Result<Value> {
    if bool_or(p, "polyline", false) {
        let h = targets(s, p)?.first().copied().ok_or_else(|| bad(cmd, "`handle` (polyline) is required"))?;
        return Ok(json!({ count: whole(s.doc_mut()?, h, cut)? }));
    }
    let shape = |key: &str| {
        let h = p.get(key).and_then(Value::as_str).and_then(Handle::parse_hex);
        h.ok_or_else(|| bad(cmd, format!("`{key}` is required")))
    };
    let picked = [(shape("h1")?, point_req(cmd, p, "p1")?), (shape("h2")?, point_req(cmd, p, "p2")?)];
    let made = corner(s.doc_mut()?, picked, cut, bool_or(p, "trim", true))?;
    Ok(json!({ one: made.map(|h| h.hex()) }))
}

/// Makes the corner, and gives the arc or line between, or the polyline that has it.
fn corner(d: &mut Drawing, [(h, p), (g, q)]: [(Handle, Vec2); 2], cut: Cut, trim: bool) -> Result<Option<Handle>> {
    let (a, b) = (free(d, h)?, free(d, g)?);
    let made = match a {
        EntityKind::LwPolyline(line) if h == g => corner_within(line, [p, q], cut),
        _ if h == g => Err("Cannot fillet an object to itself."),
        _ => join_at_corner((a, p), (b, q), cut),
    };
    let Made { first, second, between } = made.map_err(say)?;
    let polyline = matches!(first, EntityKind::LwPolyline(_)) || matches!(b, EntityKind::LwPolyline(_));
    // A polyline picked second keeps the corner when the first shape is none.
    let (keeps, goes) = if matches!(a, EntityKind::LwPolyline(_)) || !polyline { (h, g) } else { (g, h) };
    let look = d.entity(if polyline { keeps } else { h }).map(|e| e.common.clone()).unwrap_or_default();
    if trim {
        d.modify_entity(keeps, |e| e.kind = first)?;
        match second {
            Some(second) => d.modify_entity(goes, |e| e.kind = second)?,
            None if goes != keeps => drop(d.remove_entity(goes)),
            None => {}
        }
        if polyline {
            return Ok(Some(keeps));
        }
    }
    Ok(between.map(|k| d.add(look, k)))
}

fn whole(d: &mut Drawing, h: Handle, cut: Cut) -> Result<usize> {
    let EntityKind::LwPolyline(p) = free(d, h)? else { return Err(say("Select a 2D polyline.")) };
    let (made, count) = every_corner(p, cut);
    d.modify_entity(h, |e| e.kind = made)?;
    Ok(count)
}

#[derive(Clone, Copy)]
enum Ask {
    Shape(Option<(Handle, Vec2)>),
    Polyline,
    /// A size, kept under this name.
    Size(&'static str),
    Trim,
    Method,
}

struct CornerM {
    chamfer: bool,
    ask: Ask,
    /// It asks for the next corner after one is made.
    more: bool,
    /// The drawing before each corner made.
    before: Vec<Shared<Drawing>>,
}

impl CornerM {
    fn new(chamfer: bool) -> Self {
        CornerM { chamfer, ask: Ask::Shape(None), more: false, before: Vec::new() }
    }
    fn cut(&self, s: &Session) -> Result<Cut> {
        let h = &s.doc()?.header;
        let size = |name| h.f64(name, 0.0);
        Ok(match (self.chamfer, h.i64(BY_ANGLE, 0) == 1) {
            (false, _) => Cut::Round(size(RADIUS)),
            (true, false) => Cut::Straight(size(FIRST), size(SECOND)),
            (true, true) => Cut::Angled(size(LENGTH), size(ANGLE)),
        })
    }
    /// Does `f` to the drawing. When it can't be done, it says why and asks from the start.
    fn change(&mut self, s: &mut Session, f: impl FnOnce(&mut Drawing) -> Result<()>) -> Result<Step> {
        let before = s.state()?.doc.clone();
        let done = f(s.doc_mut()?);
        self.ask = Ask::Shape(None);
        s.set_selection(Vec::new());
        match done {
            Ok(()) => self.before.push(before),
            Err(e) => {
                s.state_mut()?.doc = before;
                s.echo(e.to_string());
                return Ok(Step::Continue);
            }
        }
        Ok(if self.more { Step::Continue } else { Step::Done })
    }
    fn pick(&mut self, s: &mut Session, p: Vec2) -> Result<Step> {
        let Some(h) = s.pick_object(p, s.reach())? else {
            s.echo("*Invalid selection*");
            return Ok(Step::Continue);
        };
        let (cut, trim) = (self.cut(s)?, trims(s));
        match self.ask {
            Ask::Shape(Some(first)) => self.change(s, |d| corner(d, [first, (h, p)], cut, trim).map(drop)),
            Ask::Polyline => {
                let mut count = 0;
                let step = self.change(s, |d| whole(d, h, cut).map(|n| count = n))?;
                s.echo(format!("{count} lines were {}", if self.chamfer { "chamfered" } else { "filleted" }));
                Ok(step)
            }
            _ => {
                self.ask = Ask::Shape(Some((h, p)));
                s.set_selection(vec![h]);
                Ok(Step::Continue)
            }
        }
    }
}

fn trims(s: &Session) -> bool {
    s.doc().map_or(true, |d| d.header.i64(TRIMS, 1) != 0)
}

impl Interactive for CornerM {
    fn name(&self) -> &'static str {
        if self.chamfer { "CHAMFER" } else { "FILLET" }
    }
    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        s.set_selection(Vec::new());
        let mode = if trims(s) { "TRIM" } else { "NOTRIM" };
        let real = s.read_in().scale;
        let text = match self.cut(s)?.times(real) {
            Cut::Round(r) => format!("Current settings: Mode = {mode}, Radius = {r:.4}"),
            Cut::Straight(a, b) => format!("({mode} mode) Current chamfer Dist1 = {a:.4}, Dist2 = {b:.4}"),
            Cut::Angled(a, angle) => format!("({mode} mode) Current chamfer Length = {a:.4}, Angle = {:.0}", to_degrees(angle)),
        };
        s.echo(text);
        Ok(Step::Continue)
    }
    fn prompt(&self, s: &Session) -> Prompt {
        let kept = |name| s.doc().map_or(0.0, |d| d.header.f64(name, 0.0));
        let point = |m: &str| Prompt::new(m, Accept::POINT);
        match (self.ask, self.chamfer) {
            (Ask::Shape(None), false) => point("Select first object").kw(&["Undo", "Polyline", "Radius", "Trim", "Multiple"]),
            (Ask::Shape(None), true) => point("Select first line").kw(&["Undo", "Polyline", "Distance", "Angle", "Trim", "mEthod", "Multiple"]),
            (Ask::Shape(_), false) => point("Select second object").kw(&["Radius"]),
            (Ask::Shape(_), true) => point("Select second line").kw(&["Distance", "Angle", "mEthod"]),
            (Ask::Polyline, _) => point("Select 2D polyline"),
            (Ask::Size(ANGLE), _) => {
                Prompt::new("Specify chamfer angle from the first line", Accept::NUMBER).default(format!("{:.0}", to_degrees(kept(ANGLE))))
            }
            (Ask::Size(name), _) => {
                let words = match name {
                    RADIUS => "Specify fillet radius",
                    FIRST => "Specify first chamfer distance",
                    SECOND => "Specify second chamfer distance",
                    _ => "Specify chamfer length on the first line",
                };
                // The second distance is the first one unless another is given.
                let now = kept(if name == SECOND { FIRST } else { name });
                Prompt::new(words, Accept::NUMBER).length().default(format!("{now:.4}"))
            }
            (Ask::Trim, _) => {
                let now = if trims(s) { "Trim" } else { "No trim" };
                Prompt::new("Enter Trim mode option", Accept::KEYWORD).kw(&["Trim", "No trim"]).default(now)
            }
            (Ask::Method, _) => {
                let by_angle = s.doc().is_ok_and(|d| d.header.i64(BY_ANGLE, 0) == 1);
                let now = if by_angle { "Angle" } else { "Distance" };
                Prompt::new("Enter trim method", Accept::KEYWORD).kw(&["Distance", "Angle"]).default(now)
            }
        }
    }
    fn cancelled(&mut self, s: &mut Session) {
        s.set_selection(Vec::new());
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        // A setting asked for after the first shape is picked leaves that picked no more.
        let set = |s: &mut Session, name, on: bool| s.doc_mut().map(|d| d.header.set_i64(name, i64::from(on)));
        self.ask = match (self.ask, i) {
            (Ask::Size(name), i) => {
                let value = match i {
                    Input::Text(t) if name == ANGLE => {
                        let angle = parse_angle(&t).filter(|a| (0.0..PI).contains(a));
                        Some(angle.ok_or_else(|| say("Requires an angle from 0 to 180 degrees."))?)
                    }
                    Input::Text(t) => {
                        Some(parse_distance(&t).filter(|v| v.is_finite() && *v >= 0.0).ok_or_else(|| say("Requires a non-negative distance."))?)
                    }
                    _ => None,
                };
                let header = &mut s.doc_mut()?.header;
                let value = value.or((name == SECOND).then(|| header.f64(FIRST, 0.0)));
                value.into_iter().for_each(|v| header.set_f64(name, v));
                match name {
                    FIRST => Ask::Size(SECOND),
                    LENGTH => Ask::Size(ANGLE),
                    _ => Ask::Shape(None),
                }
            }
            (Ask::Trim, i) => {
                if let Input::Keyword(k) = i {
                    set(s, TRIMS, k == "Trim")?;
                }
                Ask::Shape(None)
            }
            (Ask::Method, i) => {
                if let Input::Keyword(k) = i {
                    set(s, BY_ANGLE, k == "Angle")?;
                }
                Ask::Shape(None)
            }
            (_, Input::Point(p)) => return self.pick(s, p),
            (_, Input::Enter) => {
                s.set_selection(Vec::new());
                return Ok(Step::Done);
            }
            (ask, Input::Keyword(k)) => match k.as_str() {
                "Radius" => Ask::Size(RADIUS),
                "Distance" => {
                    set(s, BY_ANGLE, false)?;
                    Ask::Size(FIRST)
                }
                "Angle" => {
                    set(s, BY_ANGLE, true)?;
                    Ask::Size(LENGTH)
                }
                "mEthod" => Ask::Method,
                "Trim" => Ask::Trim,
                "Polyline" => Ask::Polyline,
                "Multiple" => {
                    self.more = true;
                    ask
                }
                _ => {
                    take_back(s, &mut self.before)?;
                    Ask::Shape(None)
                }
            },
            (ask, _) => ask,
        };
        if !matches!(self.ask, Ask::Shape(Some(_))) {
            s.set_selection(Vec::new());
        }
        Ok(Step::Continue)
    }
    fn preview(&self, s: &Session, c: Vec2) -> Vec<EntityKind> {
        let (Ask::Shape(Some((h, p))), Ok(cut), Ok(d)) = (self.ask, self.cut(s), s.doc()) else { return Vec::new() };
        let Ok(Some(g)) = s.pick_object(c, s.reach()) else { return Vec::new() };
        let mut d = d.clone();
        match corner(&mut d, [(h, p), (g, c)], cut, false) {
            Ok(Some(made)) => d.entity(made).map(|e| e.kind.clone()).into_iter().collect(),
            _ => Vec::new(),
        }
    }
}
