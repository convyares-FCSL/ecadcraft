// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! QSAVE, SAVEAS and CLOSE, and going to another open drawing. A drawing is kept by its owner: one without an owner can't
//! be saved.

use serde_json::{Value, json};

use super::params::{bad, str_param};
use crate::own::session::{CommandSpec, Result, Session, always};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("qsave", "Save", |s, p| save(s, p, false)).menu(&["File", "Save"]).key("Cmd+S").alias(&["save"]).params("{path?}").noundo(),
        CommandSpec::new("saveas", "Save As...", |s, p| save(s, p, true)).menu(&["File", "Save As..."]).key("Cmd+Shift+S").params("{path}").noundo(),
        CommandSpec::new("close", "Close", close).menu(&["File", "Close"]).key("Cmd+W").params("{index?}").noundo(),
        CommandSpec::new("document.switch", "Switch Drawing", switch).params("{index}").enabled(always).noundo(),
    ]
}

fn save(s: &mut Session, p: &Value, save_as: bool) -> Result<Value> {
    let cmd = if save_as { "saveas" } else { "qsave" };
    s.owner_save(str_param(p, "path"), save_as).unwrap_or_else(|| Err(bad(cmd, "this drawing belongs to no project, so there is nowhere to save it")))
}

fn index(p: &Value) -> Option<usize> {
    p.get("index").and_then(Value::as_u64).and_then(|i| usize::try_from(i).ok())
}

fn close(s: &mut Session, p: &Value) -> Result<Value> {
    s.close_drawing(index(p).unwrap_or(s.active))?;
    Ok(json!({ "ok": true }))
}

fn switch(s: &mut Session, p: &Value) -> Result<Value> {
    let index = index(p).ok_or_else(|| bad("document.switch", "`index` is required"))?;
    if s.activate(index) { Ok(json!({ "ok": true })) } else { Err(bad("document.switch", "no such drawing")) }
}
