// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! ALIGN: shapes moved and turned so that one or two of their points land on others.

use serde_json::{Value, json};

use super::params::{bool_or, hex, point_param, point_req, targets};
use super::then::{SelectThen, Then, finished, line, transform};
use crate::own::doc::{EntityKind, Handle};
use crate::own::geom::{Mat3, Vec2};
use crate::own::session::{Accept, CommandSpec, Input, Prompt, Result, Session, Step};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("align", "Align", run)
            .menu(&["Modify", "Align"])
            .alias(&["al"])
            .params("{handles?, s1, d1, s2?, d2? (each s goes to its d; the second pair only turns), scale?: bool (s2 lands on d2)}")
            .interactive(|_| Ok(Box::new(SelectThen::new(Align::default())))),
    ]
}

/// Moves `from` to `to`, and turns the shapes so that the second pair lies the same way, sized to it when `scale`.
fn onto((from, to): (Vec2, Vec2), second: Option<(Vec2, Vec2)>, scale: bool) -> Mat3 {
    let moved = Mat3::translate(to - from);
    let Some((was, is)) = second.map(|(a, b)| (a - from, b - to)).filter(|(a, b)| a.len() > 1e-12 && b.len() > 1e-12) else { return moved };
    let turned = Mat3::rotate_about(to, is.angle() - was.angle()).then_before(moved);
    if scale { Mat3::scale_about(to, is.len() / was.len()).then_before(turned) } else { turned }
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let shapes = targets(s, p)?;
    let first = (point_req("align", p, "s1")?, point_req("align", p, "d1")?);
    let m = onto(first, point_param(p, "s2").zip(point_param(p, "d2")), bool_or(p, "scale", false));
    Ok(json!({ "handles": hex(&transform(s, &shapes, &m, false)?) }))
}

/// The points given so far: a point of the shapes, where it goes, and the same again.
#[derive(Default)]
struct Align(Vec<Vec2>);

impl Then for Align {
    fn name(&self) -> &'static str {
        "ALIGN"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        let point = |m: &str| Prompt::new(m, Accept::POINT);
        match self.0[..] {
            [] => point("Specify first source point"),
            [a] => point("Specify first destination point").base(a),
            [_, _] => point("Specify second source point"),
            [_, _, a] => point("Specify second destination point").base(a),
            _ => Prompt::new("Scale objects based on alignment points?", Accept::KEYWORD).kw(&["Yes", "No"]).default("No"),
        }
    }
    fn input(&mut self, s: &mut Session, shapes: &[Handle], i: Input) -> Result<Step> {
        let (second, scale) = match (&self.0[..], i) {
            ([_, _, a, b], i) => (Some((*a, *b)), matches!(i, Input::Keyword(k) if k == "Yes")),
            (_, Input::Point(p)) => {
                self.0.push(p);
                return Ok(Step::Continue);
            }
            ([] | [_], Input::Enter) => return Ok(Step::Cancel),
            (_, Input::Enter) => (None, false),
            _ => return Ok(Step::Continue),
        };
        if let [from, to, ..] = self.0[..] {
            transform(s, shapes, &onto((from, to), second, scale), false)?;
        }
        finished(s)
    }
    fn band(&self, _s: &Session, _shapes: &[Handle], c: Vec2) -> Vec<EntityKind> {
        match self.0[..] {
            [a] | [_, _, a] => vec![line(a, c)],
            _ => Vec::new(),
        }
    }
}
