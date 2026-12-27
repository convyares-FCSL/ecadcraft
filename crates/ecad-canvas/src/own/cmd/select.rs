// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! "Select objects" as a part of other commands, and the commands that only select.

use std::collections::HashSet;

use serde_json::{Value, json};

use super::params::{bad, bool_or, hex, point_param, points_param, say, targets};
use crate::own::doc::{Drawing, EntityKind, Handle};
use crate::own::geom::{Bounds2, Vec2};
use crate::own::pick;
use crate::own::session::{Accept, CommandSpec, Input, Interactive, Prompt, Result, Session, Step};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("selectall", "Select All", select_all).menu(&["Edit", "Select All"]).key("Cmd+A").noundo(),
        CommandSpec::new("select", "Select", select)
            .params("{handles: [hex]} | {window: [[x,y],[x,y]], crossing?: bool} | {fence: [[x,y],...]} | {at: [x,y]} | {clear: true}; add?: bool")
            .noundo()
            .interactive(|_| Ok(Box::new(SelectM(SelectPhase::default())))),
    ]
}

/// Whether the shape is on a locked layer.
pub(super) fn is_locked(d: &Drawing, h: Handle) -> bool {
    d.entity(h).and_then(|e| d.layer(&e.common.layer)).is_some_and(|l| l.locked)
}

/// Says that nothing was changed, when all of `shapes` are on locked layers.
pub(super) fn say_if_all_locked(s: &mut Session, shapes: &[Handle]) -> Result<()> {
    let d = s.doc()?;
    if !shapes.is_empty() && shapes.iter().all(|h| is_locked(d, *h)) {
        s.echo("Nothing was changed: the selection is on a locked layer.");
    }
    Ok(())
}

/// The shape a prompt for one finds at `p`.
pub(super) fn pick_one(s: &Session, p: Vec2) -> Result<Handle> {
    s.pick_object(p, s.reach())?.ok_or_else(|| say("*Invalid selection*"))
}

/// The shape `h`, when it can be changed.
pub(super) fn free(d: &Drawing, h: Handle) -> Result<&EntityKind> {
    let e = d.entity(h).ok_or_else(|| say("no such object"))?;
    if is_locked(d, h) { Err(say("The object is on a locked layer.")) } else { Ok(&e.kind) }
}

/// "Select objects", asked until Enter. Shapes selected before the command started are taken without asking.
#[derive(Clone, Debug, Default)]
pub(super) struct SelectPhase {
    pub(super) picked: Vec<Handle>,
    pub(super) done: bool,
    pub(super) removing: bool,
    /// What each answer changed, and whether it took shapes away, for Undo.
    changes: Vec<(Vec<Handle>, bool)>,
}

/// What an answer at "Select objects" led to.
pub(super) enum Selected {
    /// It asks on.
    More,
    /// At least one shape: `picked`.
    Done,
    /// Nothing: the command ends.
    Nothing,
}

/// Most answers Undo takes back.
const MAX_CHANGES: usize = 1000;

impl SelectPhase {
    pub(super) fn begin(s: &mut Session) -> Self {
        let picked = s.selection();
        if !picked.is_empty() {
            s.remember_selection(&picked);
        }
        SelectPhase { done: !picked.is_empty(), picked, ..Default::default() }
    }

    pub(super) fn prompt(&self) -> Prompt {
        Prompt::new(if self.removing { "Remove objects" } else { "Select objects" }, Accept::SELECT)
    }

    pub(super) fn feed(&mut self, s: &mut Session, input: &Input) -> Selected {
        match input {
            Input::Pick(shapes) => {
                self.pick(shapes);
                let found = format!("{} found", shapes.len());
                s.echo(if shapes.is_empty() { found } else { format!("{found}, {} total", self.picked.len()) });
                s.set_selection(self.picked.clone());
            }
            Input::Text(t) | Input::Keyword(t) => match t.trim().to_ascii_lowercase().as_str() {
                "r" | "remove" => self.removing = true,
                "a" | "add" => self.removing = false,
                "u" | "undo" => {
                    match self.changes.pop() {
                        Some((shapes, true)) => self.picked.extend(shapes),
                        Some((shapes, false)) => self.picked.retain(|h| !shapes.contains(h)),
                        None => s.echo("Nothing to undo."),
                    }
                    s.echo(format!("{} total", self.picked.len()));
                    s.set_selection(self.picked.clone());
                }
                _ => s.echo("*Invalid selection*"),
            },
            Input::Enter => {
                self.done = true;
                if self.picked.is_empty() {
                    return Selected::Nothing;
                }
                s.remember_selection(&self.picked);
                return Selected::Done;
            }
            _ => {}
        }
        Selected::More
    }

    fn pick(&mut self, shapes: &[Handle]) {
        let had: HashSet<Handle> = self.picked.iter().copied().collect();
        let mut seen = HashSet::new();
        let changed: Vec<Handle> = shapes.iter().copied().filter(|h| had.contains(h) == self.removing && seen.insert(*h)).collect();
        if changed.is_empty() {
            return;
        }
        if self.removing {
            self.picked.retain(|h| !seen.contains(h));
        } else {
            self.picked.extend(&changed);
        }
        if self.changes.len() >= MAX_CHANGES {
            self.changes.remove(0);
        }
        self.changes.push((changed, self.removing));
    }
}

/// SELECT: what is picked stays selected.
struct SelectM(SelectPhase);

impl Interactive for SelectM {
    fn name(&self) -> &'static str {
        "SELECT"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        self.0.prompt()
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        Ok(if matches!(self.0.feed(s, &i), Selected::More) { Step::Continue } else { Step::Done })
    }
}

fn select_all(s: &mut Session, _p: &Value) -> Result<Value> {
    let d = s.doc()?;
    let all: Vec<Handle> =
        d.model.iter().filter(|e| d.is_visible(e)).map(|e| e.handle).filter(|h| !is_locked(d, *h) && !s.left_out.contains(h)).collect();
    let selected = all.len();
    s.set_selection(all);
    Ok(json!({ "selected": selected }))
}

fn select(s: &mut Session, p: &Value) -> Result<Value> {
    if bool_or(p, "clear", false) {
        s.set_selection(Vec::new());
        return Ok(json!({ "selected": 0 }));
    }
    let named = ["handles", "handle"].iter().any(|k| p.get(*k).is_some_and(|v| !v.is_null()));
    let picked = if let Some(w) = points_param(p, "window") {
        let [a, b, ..] = w.as_slice() else { return Err(bad("select", "window needs 2 corners")) };
        pick::select_window(s.doc()?, Bounds2::new(*a, *b), bool_or(p, "crossing", false))
    } else if let Some(at) = point_param(p, "at") {
        pick::pick(s.doc()?, at, s.reach()).into_iter().collect()
    } else if let Some(fence) = points_param(p, "fence") {
        pick::select_fence(s.doc()?, &fence)
    } else if named {
        targets(s, p)?
    } else {
        s.selection()
    };
    let mut selection = if bool_or(p, "add", false) { s.selection() } else { Vec::new() };
    selection.extend(picked);
    s.set_selection(selection);
    let selection = s.selection();
    Ok(json!({ "selected": selection.len(), "handles": hex(&selection) }))
}
