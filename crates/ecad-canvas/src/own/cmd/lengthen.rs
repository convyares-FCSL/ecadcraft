// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! LENGTHEN: an end of a line, arc or open polyline moved along it.

use std::sync::Arc as Shared;

use serde_json::{Value, json};

use super::history::take_back;
use super::params::{bad, f64_opt, point_param, say, targets};
use super::path::Path;
use super::select::{free, pick_one};
use super::trim_shape::longer;
use crate::own::doc::{Drawing, EntityKind, Handle};
use crate::own::geom::{Segment, TAU, Vec2, ccw_sweep};
use crate::own::session::{
    Accept, CommandSpec, Input, Interactive, Prompt, Result, Session, Step, from_degrees, parse_angle, parse_distance, to_degrees,
};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("lengthen", "Lengthen", run)
            .menu(&["Modify", "Lengthen"])
            .alias(&["len"])
            .params(
                "{handle, pick?: [x,y] (which end; default the last), delta? | deltaAngle? (deg) | percent? | total? | totalAngle? (deg) | \
                 to?: [x,y]} ({handle} alone measures)",
            )
            .interactive(|_| Ok(Box::new(LengthenM { ask: Ask::Measure, by: None, before: Vec::new() }))),
    ]
}

/// How the new length is given.
#[derive(Clone, Copy, PartialEq)]
enum Unit {
    More,
    MoreAngle,
    Percent,
    Total,
    TotalAngle,
}

#[derive(Clone, Copy)]
enum By {
    Size(Unit, f64),
    /// The end goes as near this point as it can.
    To(Vec2),
}

/// `k` with the end nearest `pick` moved.
fn lengthened(k: &EntityKind, pick: Option<Vec2>, by: By) -> Result<EntityKind> {
    let path = Path::of(k).filter(|p| !p.closed);
    let ends = path.as_ref().and_then(|p| Some((p.segments.first()?, p.segments.last()?)));
    let ((first, last), whole) = ends.zip(path.as_ref().map(Path::len)).ok_or_else(|| say("Select a line, arc or open polyline."))?;
    let at_end = pick.is_none_or(|p| p.dist(last.end()) <= p.dist(first.start()));
    let last = if at_end { *last } else { first.reversed() };
    let more = match (by, k) {
        (By::Size(Unit::More, v), _) => v,
        (By::Size(Unit::Percent, v), _) => whole * v / 100.0 - whole,
        (By::Size(Unit::Total, v), _) => v - whole,
        (By::Size(Unit::MoreAngle, v), EntityKind::Arc(a)) => v * a.radius,
        (By::Size(Unit::TotalAngle, v), EntityKind::Arc(a)) => v * a.radius - whole,
        (By::Size(..), _) => return Err(say("Angle options apply to arcs.")),
        (By::To(p), _) => match last {
            Segment::Line(l) => (p - l.b).dot(l.dir()),
            Segment::Arc { arc, ccw } => {
                let [from, to] = [last.start(), p].map(|p| arc.center.angle_to(p));
                (if ccw { ccw_sweep(from, to) } else { ccw_sweep(to, from) }) * arc.radius - last.len()
            }
        },
    };
    let left = last.len() + more;
    let fits = match last {
        Segment::Line(_) => left > 1e-12 && left.is_finite(),
        Segment::Arc { arc, .. } => left > 1e-12 && left / arc.radius < TAU - 1e-9,
    };
    let refused = match last {
        Segment::Line(_) => "Lengthening would make the object zero length or negative.",
        Segment::Arc { .. } => "The new arc would be zero length or a full circle.",
    };
    longer(k, &last, more, at_end).filter(|_| fits).map(|(k, _)| k).ok_or_else(|| say(refused))
}

/// Its length, and the angle of an arc.
fn measured(k: &EntityKind) -> Result<(f64, Option<f64>)> {
    let length = Path::of(k).map(|p| p.len()).ok_or_else(|| say("Cannot measure that object."))?;
    Ok((length, if let EntityKind::Arc(a) = k { Some(to_degrees(length / a.radius)) } else { None }))
}

fn change(d: &mut Drawing, h: Handle, pick: Option<Vec2>, by: By) -> Result<()> {
    let k = lengthened(free(d, h)?, pick, by)?;
    Ok(d.modify_entity(h, |e| e.kind = k)?)
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let h = targets(s, p)?.first().copied().ok_or_else(|| bad("lengthen", "`handle` is required"))?;
    let size = |key: &str, unit| f64_opt(p, key).map(|v| By::Size(unit, v));
    let angle = |key: &str, unit| f64_opt(p, key).map(|v| By::Size(unit, from_degrees(v)));
    let by = size("delta", Unit::More)
        .or_else(|| angle("deltaAngle", Unit::MoreAngle))
        .or_else(|| size("percent", Unit::Percent))
        .or_else(|| size("total", Unit::Total))
        .or_else(|| angle("totalAngle", Unit::TotalAngle))
        .or_else(|| point_param(p, "to").map(By::To));
    let kind = |s: &Session| s.doc()?.entity(h).map(|e| e.kind.clone()).ok_or_else(|| say("no such object"));
    if let Some(by) = by {
        change(s.doc_mut()?, h, point_param(p, "pick"), by)?;
        return Ok(json!({ "handle": h.hex(), "length": measured(&kind(s)?)?.0 }));
    }
    let (length, angle) = measured(&kind(s)?)?;
    Ok(json!({ "length": length, "angle": angle }))
}

#[derive(Clone, Copy)]
enum Ask {
    /// A shape to measure, or how to change one.
    Measure,
    Size(Unit),
    Shape,
    /// The new end of this shape, picked here.
    End(Handle, Vec2),
}

struct LengthenM {
    ask: Ask,
    /// `None`: the new end is pointed at.
    by: Option<By>,
    before: Vec<Shared<Drawing>>,
}

impl LengthenM {
    fn change(&mut self, s: &mut Session, h: Handle, pick: Vec2, by: By) -> Result<Ask> {
        let before = s.state()?.doc.clone();
        change(s.doc_mut()?, h, Some(pick), by)?;
        self.before.push(before);
        Ok(Ask::Shape)
    }
}

impl Interactive for LengthenM {
    fn name(&self) -> &'static str {
        "LENGTHEN"
    }
    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        s.set_selection(Vec::new());
        Ok(Step::Continue)
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        let point = |m: &str| Prompt::new(m, Accept::POINT);
        let size = |m: &str| Prompt::new(m, Accept::NUMBER);
        match self.ask {
            Ask::Measure => point("Select an object to measure").kw(&["DElta", "Percent", "Total", "DYnamic"]).default("DYnamic"),
            Ask::Size(Unit::More) => size("Enter delta length").length().kw(&["Angle"]),
            Ask::Size(Unit::MoreAngle) => size("Enter delta angle"),
            Ask::Size(Unit::Percent) => size("Enter percentage length"),
            Ask::Size(Unit::Total) => size("Specify total length").length().kw(&["Angle"]),
            Ask::Size(Unit::TotalAngle) => size("Specify total angle"),
            Ask::Shape => point("Select an object to change").kw(&["Undo"]),
            Ask::End(..) => point("Specify new end point"),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        self.ask = match (self.ask, i) {
            (Ask::Measure, Input::Point(p)) => {
                let h = pick_one(s, p)?;
                let kind = s.doc()?.entity(h).map(|e| e.kind.clone()).ok_or_else(|| say("no such object"))?;
                let (length, angle) = measured(&kind)?;
                let angle = angle.map(|a| format!(", included angle: {a:.0}")).unwrap_or_default();
                s.echo(format!("Current length: {:.4}{angle}", length * s.read_in().scale));
                Ask::Measure
            }
            (Ask::Measure, Input::Keyword(k)) => match k.as_str() {
                "DElta" => Ask::Size(Unit::More),
                "Percent" => Ask::Size(Unit::Percent),
                "Total" => Ask::Size(Unit::Total),
                _ => Ask::Shape,
            },
            (Ask::Measure, Input::Enter) => Ask::Shape,
            (Ask::Size(unit), Input::Keyword(_)) => Ask::Size(if unit == Unit::More { Unit::MoreAngle } else { Unit::TotalAngle }),
            (Ask::Size(unit), i) => {
                let text = if let Input::Text(t) = i { t } else { String::new() };
                let turns = matches!(unit, Unit::MoreAngle | Unit::TotalAngle);
                let value = if turns { parse_angle(&text) } else { parse_distance(&text) };
                let positive = matches!(unit, Unit::Percent | Unit::Total);
                let value = value.filter(|v| v.is_finite() && (!positive || *v > 0.0)).ok_or_else(|| {
                    say(match unit {
                        Unit::More => "Requires a distance.",
                        Unit::Percent => "Requires a positive percentage.",
                        Unit::Total => "Requires a positive length.",
                        _ => "Requires an angle.",
                    })
                })?;
                self.by = Some(By::Size(unit, value));
                Ask::Shape
            }
            (Ask::Shape, Input::Point(p)) => {
                let h = pick_one(s, p)?;
                match self.by {
                    Some(by) => self.change(s, h, p, by)?,
                    None => Ask::End(h, p),
                }
            }
            (Ask::Shape, Input::Keyword(_)) => {
                take_back(s, &mut self.before)?;
                Ask::Shape
            }
            (Ask::End(h, pick), Input::Point(p)) => self.change(s, h, pick, By::To(p))?,
            (_, Input::Enter) => return Ok(Step::Done),
            _ => return Err(say("Invalid input.")),
        };
        Ok(Step::Continue)
    }
    fn preview(&self, s: &Session, c: Vec2) -> Vec<EntityKind> {
        let (Ask::End(h, pick), Ok(d)) = (self.ask, s.doc()) else { return Vec::new() };
        d.entity(h).and_then(|e| lengthened(&e.kind, Some(pick), By::To(c)).ok()).into_iter().collect()
    }
}
