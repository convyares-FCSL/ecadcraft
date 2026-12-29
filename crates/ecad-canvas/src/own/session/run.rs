// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! Running a command: at once from its parameters, or by asking.

use std::any::Any;
use std::cell::Cell;
use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc as Shared;

use serde_json::Value;

use super::command::{CommandSpec, find_command, resolve_alias};
use super::owner::{self, Gate, Start};
use super::prompt::{Accept, Drag, Input, Interactive, Measured, Prompt, Says, Step};
use super::state::Snapshot;
use super::{EngineError, Result, Session};
use crate::own::doc::{Drawing, Entity, EntityKind, Group, Handle, entity_bounds};
use crate::own::geom::Vec2;

/// A command that is asking.
pub struct Running {
    /// Its name.
    pub id: String,
    machine: Box<dyn Interactive>,
    /// The drawing and the selection it started from.
    before: Before,
    /// It panicked where only looking was asked of it: the next answer ends it.
    broken: Cell<bool>,
}

impl Running {
    /// Looks something up in the command.
    pub(super) fn look<T>(&self, f: impl FnOnce(&dyn Interactive) -> T) -> Option<T> {
        if self.broken.get() {
            return None;
        }
        let found = catch_unwind(AssertUnwindSafe(|| f(&*self.machine)));
        self.broken.set(found.is_err());
        found.ok()
    }

    /// Lets the command do something; a panic is an error.
    fn act(&mut self, f: impl FnOnce(&mut dyn Interactive) -> Result<Step>) -> Result<Step> {
        if self.broken.get() {
            return Err(EngineError::Internal(self.id.clone(), "panic".into()));
        }
        catch_unwind(AssertUnwindSafe(|| f(&mut *self.machine))).unwrap_or_else(|p| Err(EngineError::Internal(self.id.clone(), said(&*p))))
    }

    /// What it asks now.
    pub fn prompt(&self, s: &Session) -> Prompt {
        self.look(|m| m.prompt(s)).unwrap_or_else(|| Prompt::new("Internal error; press Enter to end the command", Accept::TEXT))
    }
}

/// The words of a panic.
fn said(p: &(dyn Any + Send)) -> String {
    p.downcast_ref::<&str>().map(ToString::to_string).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_else(|| "panic".into())
}

/// A drawing before a command.
#[derive(Clone)]
struct Before {
    uid: u64,
    doc: Shared<Drawing>,
    selection: Vec<Handle>,
}

/// The first shape `after` has and `before` hasn't, or not like this, with a number in it that is not one, or a box too big
/// for one.
fn not_a_number(before: &Drawing, after: &Drawing) -> Option<Handle> {
    let bad = |e: &Entity| {
        let b = entity_bounds(after, e, 0);
        !e.is_finite() || (!b.is_empty() && !(b.min.is_finite() && b.max.is_finite()))
    };
    let kept: HashSet<usize> = before.model.chunk_slices().map(|(key, _)| key).collect();
    let chunks = after.model.chunk_slices().filter(|(key, _)| !kept.contains(key));
    let changed = |e: &&Shared<Entity>| before.model.get(e.handle).is_none_or(|old| !Shared::ptr_eq(old, e));
    chunks.flat_map(|(_, shapes)| shapes).filter(changed).find(|e| bad(e)).map(|e| e.handle)
}

/// Takes shapes that are gone out of the groups, and groups without shapes out of the drawing.
fn tidy_groups(doc: &mut Shared<Drawing>) {
    let there = |g: &Group| g.members.iter().copied().filter(|h| doc.model.contains(*h)).collect::<Vec<_>>();
    if doc.groups.iter().any(|g| g.members.is_empty() || there(g).len() != g.members.len()) {
        let groups = doc.groups.iter().map(|g| Group { members: there(g), ..g.clone() }).filter(|g| !g.members.is_empty()).collect();
        Shared::make_mut(doc).groups = groups;
    }
}

impl Session {
    fn before(&self) -> Option<Before> {
        self.state().ok().map(|st| Before { uid: st.uid, doc: st.doc.clone(), selection: st.selection.clone() })
    }

    fn put_back(&mut self, before: &Before) {
        if let Some(st) = self.docs.iter_mut().find(|d| d.uid == before.uid) {
            st.doc = before.doc.clone();
            st.selection = before.selection.clone();
        }
    }

    /// Whether the command may start now.
    fn may_start(&mut self, spec: &CommandSpec, params: Option<&Value>) -> Result<()> {
        let start = Start::Command { id: spec.id, params };
        let why = (spec.enabled)(self).err().map(|e| e.to_string()).or_else(|| owner::refused(self, start));
        why.map_or(Ok(()), |why| Err(EngineError::Disabled(spec.id.into(), why)))
    }

    /// After a command: its change is checked, given to the owner, or kept as one undo step. `inner`: it ran while another
    /// command waits, and the change is that one's to the owner.
    fn settle(&mut self, spec_id: &str, label: &str, undoable: bool, before: Before, inner: bool) -> Result<()> {
        let mut result = Ok(());
        let find = |s: &mut Session| s.docs.iter().position(|d| d.uid == before.uid);
        let Some(i) = find(self) else { return result };
        if let Some(st) = self.docs.get_mut(i).filter(|st| !Shared::ptr_eq(&before.doc, &st.doc)) {
            if undoable && let Some(h) = not_a_number(&before.doc, &st.doc) {
                st.doc = before.doc.clone();
                st.selection = before.selection.clone();
                result = Err(EngineError::BadParams {
                    cmd: spec_id.into(),
                    msg: format!("the result is too large: object {} would get infinite or undefined coordinates. Nothing was changed", h.hex()),
                });
            }
            tidy_groups(&mut st.doc);
        }
        let gate = if !inner {
            owner::gate(self, before.uid, spec_id, &before.doc)
        } else if self.ext.owner_of(before.uid).is_some() {
            Gate::Accepted
        } else {
            Gate::NotOwned
        };
        let Some(i) = find(self) else { return result };
        if let Some(st) = self.docs.get_mut(i).filter(|st| !Shared::ptr_eq(&before.doc, &st.doc)) {
            st.revision += 1;
            if gate == Gate::NotOwned && undoable {
                st.push_undo(Snapshot { label: label.into(), doc: before.doc, selection: before.selection });
            }
        }
        match gate {
            Gate::Refused(why) => result.and(Err(EngineError::Other(why))),
            _ => result,
        }
    }

    /// Runs a command from its parameters. One that is asking keeps waiting, unless this one ends it.
    pub fn execute(&mut self, id: &str, params: &Value) -> Result<Value> {
        let spec = find_command(id).ok_or_else(|| EngineError::UnknownCommand(id.to_string()))?;
        self.may_start(spec, Some(params))?;
        let inner = self.running.is_some();
        if !inner {
            self.ext.begin_command();
        }
        let before = self.before();
        let result = catch_unwind(AssertUnwindSafe(|| (spec.run)(self, params)));
        let result = result.unwrap_or_else(|p| Err(EngineError::Internal(spec.id.into(), said(&*p))));
        // When it ended a command that was asking, the drawing is as that one left it: what it had drawn when this one
        // started may have been refused since.
        let ended_another = inner && self.running.is_none();
        if let (Err(_), Some(before)) = (&result, &before)
            && !ended_another
        {
            self.put_back(before);
        }
        let settled = before.map_or(Ok(()), |before| self.settle(spec.id, spec.label, spec.undoable, before, inner));
        result.and_then(|v| settled.map(|()| v))
    }

    /// Starts a command by its name or short form, as if typed. With an apostrophe before it, one that can runs inside the
    /// command that is asking; any other ends that one.
    pub fn start(&mut self, name: &str) -> Result<()> {
        let name = name.trim();
        let (inside, bare) = name.strip_prefix('\'').map_or((false, name), |n| (true, n));
        let spec = find_command(&resolve_alias(bare.trim_start_matches(['_', '.', '-']))).ok_or_else(|| EngineError::UnknownCommand(name.into()))?;
        let inside = inside && spec.transparent && self.running.is_some();
        if inside && spec.interactive.is_some() && self.suspended.is_some() {
            self.echo("A transparent command is already in progress.");
            return Ok(());
        }
        // Undo while a command offers to undo its last step takes that back, and the command goes on.
        let own_undo = |p: Prompt| p.keywords.iter().any(|k| k == "Undo");
        if matches!(spec.id, "u" | "undo") && self.current_prompt().is_some_and(own_undo) {
            return self.input(Input::Keyword("Undo".into()));
        }
        self.may_start(spec, None)?;
        if !inside {
            self.cancel_running();
            self.commands_started = self.commands_started.wrapping_add(1);
        }
        self.echo(format!("{}{}", if inside { ">>" } else { "Command: " }, spec.id.to_ascii_uppercase()));
        if !inside {
            self.last_command = Some(spec.id.into());
        }
        let Some(factory) = spec.interactive else {
            let said = self.execute(spec.id, &Value::Null)?;
            let message = said.as_str().or_else(|| said.get("message").and_then(Value::as_str));
            message.into_iter().flat_map(str::lines).for_each(|l| self.echo(l));
            return Ok(());
        };
        let machine = catch_unwind(AssertUnwindSafe(|| factory(self))).unwrap_or_else(|p| Err(EngineError::Internal(spec.id.into(), said(&*p))))?;
        let before = self.before().ok_or(EngineError::NoDocument)?;
        if inside {
            self.suspended = self.running.take();
        } else {
            self.ext.begin_command();
        }
        self.pending_window = None;
        self.running = Some(Running { id: spec.id.into(), machine, before, broken: Cell::new(false) });
        self.feed(None)
    }

    /// Starts a command that the window made instead of its name; `id` says what it is called.
    pub(in crate::own) fn start_machine(&mut self, id: &str, machine: Box<dyn Interactive>) -> Result<()> {
        if let Some(why) = owner::refused(self, Start::Command { id, params: None }) {
            return Err(EngineError::Disabled(id.into(), why));
        }
        self.cancel_running();
        let before = self.before().ok_or(EngineError::NoDocument)?;
        self.commands_started = self.commands_started.wrapping_add(1);
        self.ext.begin_command();
        self.pending_window = None;
        self.running = Some(Running { id: id.into(), machine, before, broken: Cell::new(false) });
        self.feed(None)
    }

    /// Answers the command that is asking. With none, Enter starts the last one again and anything else does nothing.
    pub fn input(&mut self, input: Input) -> Result<()> {
        self.inputs = self.inputs.wrapping_add(1);
        if self.point_words.is_empty() { self.answer(input) } else { self.answer_words(input) }
    }

    /// Gives an answer to the command itself, past any words that wait.
    pub(super) fn answer(&mut self, input: Input) -> Result<()> {
        let Some(prompt) = self.command_prompt() else {
            return match (input, self.last_command.clone()) {
                (Input::Enter, Some(last)) => self.start(&last),
                _ => Ok(()),
            };
        };
        let input = match input {
            Input::Deferred(d) if !prompt.deferred => Input::Point(d.at),
            other => other,
        };
        if prompt.accept == Accept::KEYWORD && matches!(input, Input::Point(_) | Input::Text(_)) {
            self.echo("Invalid option keyword.");
            return Ok(());
        }
        let Some(input) = (if prompt.accept.select { self.selecting(&prompt, input)? } else { Some(input) }) else { return Ok(()) };
        let last = self.select_single && matches!(&input, Input::Pick(picked) if !picked.is_empty());
        self.feed(Some(input))?;
        if last {
            self.select_single = false;
            if self.command_prompt().is_some_and(|p| p.accept.select) {
                self.feed(Some(Input::Enter))?;
            }
        }
        Ok(())
    }

    /// Gives the command an answer, or its start, and does what it says next.
    fn feed(&mut self, input: Option<Input>) -> Result<()> {
        let Some(mut run) = self.running.take() else { return Ok(()) };
        if matches!(input, None | Some(Input::Cancel)) {
            self.point_words.clear();
        }
        let was = self.state().ok().map(|st| (st.uid, st.doc.clone()));
        let step = match input {
            Some(Input::Cancel) => run.act(|m| {
                m.cancelled(self);
                Ok(Step::Cancel)
            }),
            Some(input) => {
                if let Input::Point(p) = &input {
                    self.last_point = *p;
                }
                run.act(|m| m.input(self, input))
            }
            None => run.act(|m| m.begin(self)),
        };
        // What it drew so far shows at once.
        if let Some((uid, doc)) = was
            && let Ok(st) = self.state_mut()
            && st.uid == uid
            && !Shared::ptr_eq(&doc, &st.doc)
        {
            st.revision += 1;
        }
        match step {
            Ok(Step::Continue) => self.running = Some(run),
            Ok(Step::Done) => self.finish(run),
            Ok(Step::Cancel) => {
                self.echo("*Cancel*");
                self.finish(run);
            }
            Err(EngineError::Internal(id, why)) => {
                self.put_back(&run.before);
                self.echo(format!("Internal error in {id}: {why}"));
                self.end_selecting();
                self.resume();
                return Err(EngineError::Internal(id, why));
            }
            // The answer was no good: it is said why, and the same is asked again.
            Err(e) => {
                self.echo(e.to_string());
                self.running = Some(run);
            }
        }
        Ok(())
    }

    fn finish(&mut self, run: Running) {
        self.end_selecting();
        let spec = find_command(&run.id);
        let (label, undoable) = spec.map_or(("Command", true), |c| (c.label, c.undoable));
        if let Err(e) = self.settle(&run.id, label, undoable, run.before, self.suspended.is_some()) {
            self.echo(e.to_string());
        }
        self.resume();
    }

    /// The command that was interrupted goes on.
    fn resume(&mut self) {
        if let Some(outer) = self.suspended.take() {
            self.echo(format!("Resuming {} command.", outer.id.to_ascii_uppercase()));
            self.running = Some(outer);
        }
    }

    /// Ends the command that is asking, and the one it interrupted. What they drew so far stays.
    pub(super) fn cancel_running(&mut self) {
        while self.running.is_some() {
            // It is gone after this, whatever it says.
            let _ = self.feed(Some(Input::Cancel));
        }
    }

    /// Esc: the command that is asking takes back its last step, or ends when it has none to take back. One that runs inside
    /// another ends, and the other goes on.
    pub fn escape(&mut self) {
        if self.suspended.is_some() {
            // It is gone after this, whatever it says.
            let _ = self.feed(Some(Input::Cancel));
            return;
        }
        if self.escape_takes_back()
            && let Some(mut run) = self.running.take()
        {
            let step = run.act(|m| {
                m.back(self);
                Ok(Step::Continue)
            });
            self.running = Some(run);
            if step.is_ok() {
                self.point_words.clear();
                self.inputs = self.inputs.wrapping_add(1);
                return;
            }
        }
        self.cancel();
    }

    /// Whether the next Esc takes back a step of the command that is asking and leaves it running ([`Session::escape`]).
    pub fn escape_takes_back(&self) -> bool {
        self.suspended.is_none() && self.running.as_ref().and_then(|r| r.look(|m| m.takes_back(self))).unwrap_or(false)
    }

    /// Ends the command that is asking; with none, gives up the selection window and the selection.
    pub fn cancel(&mut self) {
        if self.running.is_some() {
            self.cancel_running();
        } else {
            self.pending_window = None;
            self.set_selection(Vec::new());
        }
    }

    /// What the command itself asks, whatever way of selecting is under way.
    pub(super) fn command_prompt(&self) -> Option<Prompt> {
        self.running.as_ref().map(|r| r.prompt(self))
    }

    /// Whether a command runs, which clicks and typed text answer. With none, clicks select.
    pub fn prompting(&self) -> bool {
        self.running.is_some()
    }

    /// What is asked now. A length it offers is the real one.
    pub fn current_prompt(&self) -> Option<Prompt> {
        let mut prompt = self.command_prompt()?;
        if let (Some(sized), Some(offered)) = (prompt.sized, prompt.default.as_deref().and_then(|d| d.parse::<f64>().ok())) {
            prompt.default = Some(format!("{:.4}", offered * self.read_in().each(sized)));
        }
        let prompt = self.select_mode.as_ref().filter(|_| prompt.accept.select).map_or(prompt, super::SelectMode::prompt);
        Some(self.words_prompt(prompt))
    }

    /// The command line: what is asked, or "Command:".
    pub fn prompt_text(&self) -> String {
        let inside = if self.suspended.is_some() { ">>" } else { "" };
        let asked = self.running.as_ref().zip(self.current_prompt());
        asked.map_or_else(|| "Command:".into(), |(r, p)| format!("{inside}{} {}", r.id.to_ascii_uppercase(), p.display()))
    }

    /// What the cursor would draw here: shapes with a look of their own first, then the rubber band, then what the owner adds
    /// to a drag.
    pub fn preview(&self, cursor: Vec2) -> Vec<Entity> {
        let Some(run) = &self.running else { return Vec::new() };
        let mut out = run.look(|m| m.preview_objects(self, cursor)).unwrap_or_default();
        let band = run.look(|m| m.preview(self, cursor)).unwrap_or_default();
        out.extend(self.unnamed(band));
        if let Some(drag) = run.look(|m| m.drag(self, cursor)).flatten() {
            out.extend(self.unnamed(self.owner_drag(&drag)));
            out.extend(self.owner_drag_shown(&drag));
        }
        out
    }

    /// What the running command, or the drawing's owner of the shapes that follow the cursor, says of a click at the cursor.
    pub fn says(&self, cursor: Vec2) -> Option<Says> {
        let run = self.running.as_ref()?;
        run.look(|m| m.says(self, cursor))?.or_else(|| self.owner_drag_says(&run.look(|m| m.drag(self, cursor))??))
    }

    /// What the running command calls itself now, when it is not by its own name.
    pub fn running_title(&self) -> Option<&'static str> {
        self.running.as_ref()?.look(|m| m.title())?
    }

    /// The shapes the running command shows somewhere else: where they are now is faded.
    pub fn leaves(&self) -> Vec<Handle> {
        self.running.as_ref().and_then(|r| r.look(|m| m.leaves(self))).unwrap_or_default()
    }

    /// What the running command measures with the cursor there, and the unit.
    pub fn measured(&self, cursor: Vec2) -> Option<(Measured, &'static str)> {
        let m = self.running.as_ref()?.look(|m| m.measured(self, cursor))??;
        let r = self.read_in();
        Some((m.read_in(r), r.unit))
    }

    /// The points the running command's measured line goes through with the cursor there.
    pub fn measured_line(&self, cursor: Vec2) -> Vec<Vec2> {
        self.running.as_ref().and_then(|r| r.look(|m| m.measured_line(self, cursor))).unwrap_or_default()
    }

    /// Shapes that are only shown, in the look of a new one.
    fn unnamed(&self, kinds: Vec<EntityKind>) -> impl Iterator<Item = Entity> {
        let common = self.current_common();
        kinds.into_iter().map(move |kind| Entity { handle: Handle(0), common: common.clone(), kind })
    }

    /// The shapes that follow the cursor, and what is drawn with them.
    pub fn drag(&self, cursor: Vec2) -> Option<(Drag, Vec<Entity>)> {
        let drag = self.running.as_ref()?.look(|m| m.drag(self, cursor))??;
        let mut with = drag.extra.clone();
        with.extend(self.owner_drag(&drag));
        let mut with: Vec<Entity> = self.unnamed(with).collect();
        with.extend(self.owner_drag_shown(&drag));
        Some((drag, with))
    }

    /// The value the cursor would give, as the prompt asks for it.
    pub fn live_value(&self, cursor: Vec2) -> Option<String> {
        self.running.as_ref()?.look(|m| m.live_value(self, cursor))?
    }

    /// The text the command asks words for, as it is now.
    pub fn writing(&self) -> Option<EntityKind> {
        self.running.as_ref()?.look(|m| m.writing(self))?
    }

    /// The parts of shapes a click at the cursor would change, when it changes more than the one under it.
    pub fn highlight_all(&self, cursor: Vec2) -> Option<Vec<Entity>> {
        let parts = self.running.as_ref()?.look(|m| m.highlight_all(self, cursor))??;
        let d = self.doc().ok()?;
        let look = |h: Handle| d.entity(h).map_or_else(|| self.current_common(), |e| e.common.clone());
        Some(parts.into_iter().map(|(handle, kind)| Entity { handle, common: look(handle), kind }).collect())
    }

    /// The part of the shape `h` a click at the cursor would change; `None`: all of it.
    pub fn highlight(&self, h: Handle, cursor: Vec2) -> Option<Vec<Entity>> {
        let parts = self.running.as_ref()?.look(|m| m.highlight(self, h, cursor))??;
        let common = &self.doc().ok()?.entity(h)?.common;
        Some(parts.into_iter().map(|kind| Entity { handle: h, common: common.clone(), kind }).collect())
    }
}
