// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! DIVIDE: points that part a shape in equal lengths.

use serde_json::{Value, json};

use super::params::{bad, hex, say, targets};
use super::path::Path;
use super::select::pick_one;
use crate::own::doc::{EntityKind, Handle, Point};
use crate::own::session::{Accept, CommandSpec, Input, Interactive, Prompt, Result, Session, Step};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("divide", "Divide", run)
            .menu(&["Draw", "Point", "Divide"])
            .alias(&["div"])
            .params("{handle, segments} → {handles: the points}")
            .interactive(|_| Ok(Box::new(DivideM(None)))),
    ]
}

const FEWEST: u64 = 2;
const MOST: u64 = 32767;

fn path_of(s: &Session, h: Handle) -> Result<Path> {
    let e = s.doc()?.entity(h).ok_or_else(|| say("no such object"))?;
    Path::of(&e.kind).ok_or_else(|| say("Cannot divide that object."))
}

/// A closed shape gets a point at its start too.
fn divide(s: &mut Session, h: Handle, parts: u64) -> Result<Vec<Handle>> {
    let path = path_of(s, h)?;
    let step = path.len() / parts as f64;
    let first = u64::from(!path.closed);
    let points: Vec<_> = (first..parts).filter_map(|i| path.at(step * i as f64)).collect();
    points.into_iter().map(|p| s.add_entity(EntityKind::Point(Point { p: p.to3(0.0), angle: 0.0 }))).collect()
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let h = targets(s, p)?.first().copied().ok_or_else(|| bad("divide", "`handle` is required"))?;
    let parts = p.get("segments").and_then(Value::as_u64).filter(|n| (FEWEST..=MOST).contains(n));
    let parts = parts.ok_or_else(|| bad("divide", format!("`segments` ({FEWEST}..{MOST}) is required")))?;
    Ok(json!({ "handles": hex(&divide(s, h, parts)?) }))
}

struct DivideM(Option<Handle>);

impl Interactive for DivideM {
    fn name(&self) -> &'static str {
        "DIVIDE"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        match self.0 {
            None => Prompt::new("Select object to divide", Accept::POINT),
            Some(_) => Prompt::new("Enter the number of segments", Accept::NUMBER),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match (self.0, i) {
            (None, Input::Point(p)) => {
                let h = pick_one(s, p)?;
                path_of(s, h)?;
                self.0 = Some(h);
                Ok(Step::Continue)
            }
            (Some(h), Input::Text(t)) => {
                let parts = t.trim().parse().ok().filter(|n| (FEWEST..=MOST).contains(n));
                divide(s, h, parts.ok_or_else(|| say("Requires an integer between 2 and 32767."))?)?;
                Ok(Step::Done)
            }
            (Some(_), Input::Enter) => Err(say("Requires an integer between 2 and 32767.")),
            _ => Ok(Step::Cancel),
        }
    }
}
