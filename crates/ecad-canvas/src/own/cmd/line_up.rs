//! LINEUP: shapes put in one row or in one column.
//!
//! # Semantics
//! - In a row every shape goes straight up or down to the height of the leftmost one; in a column straight across to the
//!   topmost one, which stays where it is.
//! - What stands as one thing, and where, is the drawing's owner's to say
//!   ([`standing`](crate::own::session::DocumentOwner::standing)); without one it is each shape by the middle of its bounds.
//! - Two that would land on the same place are refused, and nothing moves.

use serde_json::{Value, json};

use super::params::{bad, say, str_param, targets};
use super::then::{SelectThen, Then, finished, transform};
use crate::own::doc::{Handle, entity_bounds};
use crate::own::geom::{Bounds2, Mat3, Vec2};
use crate::own::session::{Accept, CommandSpec, Input, Prompt, Result, Session, Standing, Step};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("lineup", "Line Up", run)
            .menu(&["Modify", "Line Up"])
            .params(
                "{handles?, to: \"row\" (at the height of the leftmost) | \"column\" (under the topmost)}: symbols keep their turn and \
                 their wires follow → {moved}",
            )
            .interactive(|_| Ok(Box::new(SelectThen::new(LineUp(None))))),
    ]
}

#[derive(Clone, Copy, PartialEq)]
enum To {
    Row,
    Column,
}

impl To {
    fn read(word: &str) -> Option<To> {
        match word.to_ascii_lowercase().as_str() {
            "row" => Some(To::Row),
            "column" => Some(To::Column),
            _ => None,
        }
    }
}

/// Two places nearer than this are one.
const SAME: f64 = 1e-6;

/// How far each of `standing` goes, those that stay left out.
fn moves(standing: Vec<(Vec<Handle>, Vec2)>, to: To) -> Result<Vec<(Vec<Handle>, Vec2)>> {
    if standing.len() < 2 {
        return Err(say("Select two or more things to line up."));
    }
    let order = |a: &Vec2, b: &Vec2| match to {
        To::Row => a.x.total_cmp(&b.x).then(b.y.total_cmp(&a.y)),
        To::Column => b.y.total_cmp(&a.y).then(a.x.total_cmp(&b.x)),
    };
    let mut standing = standing;
    standing.sort_by(|(_, a), (_, b)| order(a, b));
    let along = |p: &Vec2| if to == To::Row { p.x } else { p.y };
    if standing.windows(2).any(|w| matches!(w, [(_, a), (_, b)] if (along(a) - along(b)).abs() < SAME)) {
        return Err(say(match to {
            To::Row => "Two of them are above each other and would land on one place in a row. Line them up in a column.",
            To::Column => "Two of them are beside each other and would land on one place in a column. Line them up in a row.",
        }));
    }
    let Some(first) = standing.first().map(|(_, p)| *p) else { return Ok(Vec::new()) };
    let by = |p: Vec2| if to == To::Row { Vec2::new(0.0, first.y - p.y) } else { Vec2::new(first.x - p.x, 0.0) };
    Ok(standing.into_iter().map(|(shapes, p)| (shapes, by(p))).filter(|(_, d)| d.len() > SAME).collect())
}

fn line_up(s: &mut Session, shapes: &[Handle], to: To) -> Result<usize> {
    let all = s.owner_standing(shapes).unwrap_or_else(|| shapes.iter().map(|h| Standing { shapes: vec![*h], at: None }).collect());
    let d = s.doc()?;
    let middle = |shapes: &[Handle]| {
        let bounds = shapes.iter().filter_map(|h| d.entity(*h)).fold(Bounds2::EMPTY, |b, e| b.union(&entity_bounds(d, e, 0)));
        (!bounds.is_empty()).then(|| bounds.center())
    };
    let standing = all.into_iter().filter_map(|x| x.at.or_else(|| middle(&x.shapes)).map(|at| (x.shapes, at))).collect();
    let moves = moves(standing, to)?;
    for (shapes, by) in &moves {
        transform(s, shapes, &Mat3::translate(*by), false)?;
    }
    Ok(moves.len())
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let to = str_param(p, "to").and_then(To::read).ok_or_else(|| bad("lineup", "`to` must be \"row\" or \"column\""))?;
    let shapes = targets(s, p)?;
    Ok(json!({ "moved": line_up(s, &shapes, to)? }))
}

/// Which way, when it is said before the shapes are known.
struct LineUp(Option<To>);

impl Then for LineUp {
    fn name(&self) -> &'static str {
        "LINEUP"
    }
    fn told(&mut self, word: &str) -> bool {
        self.0 = To::read(word).or(self.0);
        To::read(word).is_some()
    }
    fn begin(&mut self, s: &mut Session, shapes: &[Handle]) -> Result<Step> {
        let Some(to) = self.0 else { return Ok(Step::Continue) };
        line_up(s, shapes, to)?;
        finished(s)
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        Prompt::new("Line up in a row or in a column?", Accept::KEYWORD).kw(&["Row", "Column"]).default("Row")
    }
    fn input(&mut self, s: &mut Session, shapes: &[Handle], i: Input) -> Result<Step> {
        let to = match i {
            Input::Keyword(k) => To::read(&k),
            Input::Enter => Some(To::Row),
            _ => None,
        };
        let Some(to) = to else { return Ok(Step::Continue) };
        line_up(s, shapes, to)?;
        finished(s)
    }
}
