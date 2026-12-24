// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! Undo and redo: a step at a time, or as many as are asked for.

use std::sync::Arc;

use serde_json::{Value, json};

use super::params::{bad, bool_or};
use crate::own::doc::Drawing;
use crate::own::session::{Accept, CommandSpec, Input, Interactive, Prompt, Result, Session, Step};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("u", "Undo", undo).menu(&["Edit", "Undo"]).key("Cmd+Z").params("{count?: n}").noundo(),
        CommandSpec::new("undo", "Undo", undo).params("{count?: n}").noundo().interactive(|_| Ok(Box::new(HowMany { redo: false }))),
        CommandSpec::new("mredo", "Redo", redo).params("{count?: n} | {all: true}").noundo().interactive(|_| Ok(Box::new(HowMany { redo: true }))),
        CommandSpec::new("redo", "Redo", redo).menu(&["Edit", "Redo"]).key("Cmd+Shift+Z").params("{count?: n}").noundo(),
    ]
}

/// Most steps one call takes.
const MOST: u64 = 1000;

/// Takes up to `count` steps and names them. A command that is asking ends first: its own step is the last one.
fn steps(s: &mut Session, p: &Value, step: fn(&mut Session) -> Result<Option<String>>) -> Result<Vec<String>> {
    if s.running.is_some() {
        s.cancel();
    }
    let count = if bool_or(p, "all", false) { MOST } else { p.get("count").and_then(Value::as_u64).unwrap_or(1).clamp(1, MOST) };
    let mut names = Vec::new();
    for _ in 0..count {
        let Some(name) = step(s)? else { break };
        names.push(name);
    }
    Ok(names)
}

/// UNDO or MREDO asking how many steps to take.
struct HowMany {
    redo: bool,
}

impl Interactive for HowMany {
    fn name(&self) -> &'static str {
        if self.redo { "MREDO" } else { "UNDO" }
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        let what = if self.redo { "Enter number of actions" } else { "Enter the number of operations to undo" };
        let prompt = Prompt::new(what, Accept::NUMBER).default("1");
        if self.redo { prompt.kw(&["All"]) } else { prompt }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        let params = match i {
            Input::Enter => json!({}),
            Input::Keyword(_) => json!({ "all": true }),
            Input::Text(t) => {
                // It ends here instead of asking again: the space or Enter after a wrong word would undo a step.
                let Some(count) = t.trim().parse::<u64>().ok().filter(|n| *n > 0) else {
                    s.echo("Requires a whole number above 0.");
                    return Ok(Step::Cancel);
                };
                json!({ "count": count })
            }
            _ => return Ok(Step::Cancel),
        };
        let done = if self.redo { redo(s, &params) } else { undo(s, &params) }?;
        s.echo(done.get("message").and_then(Value::as_str).unwrap_or_default());
        Ok(Step::Done)
    }
}

fn undo(s: &mut Session, p: &Value) -> Result<Value> {
    if p.get("mode").is_some() {
        return Err(bad("undo", "only a number of steps (`count`) can be undone"));
    }
    let names = steps(s, p, Session::undo)?;
    let message = if names.is_empty() { "Everything has been undone".into() } else { names.join(", ") };
    Ok(json!({ "undone": names, "message": message }))
}

fn redo(s: &mut Session, p: &Value) -> Result<Value> {
    let names = steps(s, p, Session::redo)?;
    let message = if names.is_empty() { "Nothing to redo".into() } else { names.join(", ") };
    Ok(json!({ "redone": names, "message": message }))
}

/// A command's own Undo: puts the last of the drawings it kept back. Settings changed since then stay.
pub(super) fn take_back(s: &mut Session, before: &mut Vec<Arc<Drawing>>) -> Result<()> {
    match before.pop() {
        Some(before) => {
            let header = s.doc()?.header.clone();
            *s.doc_mut()? = Drawing { header, ..Drawing::clone(&before) };
        }
        None => s.echo("Nothing to undo."),
    }
    Ok(())
}
