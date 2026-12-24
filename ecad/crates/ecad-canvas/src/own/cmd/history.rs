// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! Undo and redo.

use std::sync::Arc;

use serde_json::{Value, json};

use super::params::bool_or;
use crate::own::doc::Drawing;
use crate::own::session::{CommandSpec, Result, Session};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("u", "Undo", undo).menu(&["Edit", "Undo"]).key("Cmd+Z").params("{count?: n}").noundo(),
        CommandSpec::new("undo", "Undo", undo).params("{count?: n}").noundo(),
        CommandSpec::new("mredo", "Redo", redo).params("{count?: n} | {all: true}").noundo(),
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

fn undo(s: &mut Session, p: &Value) -> Result<Value> {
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
