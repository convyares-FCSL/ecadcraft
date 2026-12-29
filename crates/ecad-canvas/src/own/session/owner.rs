// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! Drawings with an owner: a program that keeps a model of its own, of which the drawing is a view.
//!
//! # Semantics
//! - **Start:** the owner may refuse a command before the drawing changes.
//! - **Commit:** after a command the owner accepts the drawing, perhaps after changing it itself, or refuses it and puts it
//!   back. Undo steps, saving and "is it saved?" are the owner's too.
//! - **Provenance:** copies say which shape came from which, so what the owner knows of a shape can go with its copy.
//! - **Drag and overlay:** the owner may add to what follows the cursor, and draw marks over the drawing.
//! - The owner is locked while it is asked, never waited for. A command it starts from inside an answer is refused as busy; then
//!   the canvas puts the drawing back, as the owner can't. Questions about unsaved work are answered "unsaved" for one that is
//!   busy or fails, so no work is lost.
//! - An owner that panics is asked to recover, and the user is told.

use std::any::Any;
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc as Shared, Mutex, MutexGuard, TryLockError};

use serde_json::Value;

use super::prompt::{Drag, Prompt, ReadIn, Says, TypedFrom};
use super::{EngineError, Result, Session};
use crate::own::doc::color::Rgb;
use crate::own::doc::{Drawing, Entity, EntityKind, Handle};
use crate::own::geom::Vec2;

/// Where a new shape came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// A shape of the same drawing.
    Entity(Handle),
    /// A shape on the clipboard, by its handle in the drawing it was copied from.
    Clipboard { serial: u64, handle: Handle },
}

/// A copy: `new` was made from `source` by the `batch`-th copying of the command (one for each place COPY put it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Provenance {
    pub new: Handle,
    pub source: Source,
    pub batch: u32,
}

/// What a command put on the clipboard: its serial number, the drawing and the shapes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipboardCopy {
    pub serial: u64,
    pub uid: u64,
    pub handles: Vec<Handle>,
}

/// What is about to start ([`DocumentOwner::refuse_start`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start<'a> {
    /// The command with this name. `params`: what it runs from; none when it asks for what it needs.
    Command { id: &'a str, params: Option<&'a Value> },
}

/// A command that ended ([`DocumentOwner::commit`]).
#[derive(Debug)]
pub struct Commit<'a> {
    /// The drawing's number.
    pub uid: u64,
    /// The command's name.
    pub command: &'a str,
    pub provenance: &'a [Provenance],
    pub clipboard: Option<&'a ClipboardCopy>,
}

/// What the owner says to a [`Commit`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The drawing stays as it is now.
    Accept,
    /// The owner has put the drawing back; the user is shown why.
    Refuse(String),
}

/// What stands on the drawing as one thing ([`DocumentOwner::standing`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Standing {
    /// The shapes that move with it.
    pub shapes: Vec<Handle>,
    /// Where it stands; `None`: in the middle of its shapes.
    pub at: Option<Vec2>,
}

/// The shape of a [`Mark`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkShape {
    /// An open circle.
    Ring,
    /// A filled circle.
    Dot,
    /// An open square.
    Square,
}

/// A mark over the drawing, the same size on the screen at any zoom. It is no shape: it can't be picked, snapped to or
/// printed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub at: Vec2,
    pub shape: MarkShape,
    /// Its width, in screen points.
    pub size: f32,
    /// Its line's thickness, in screen points; a dot has none.
    pub stroke: f32,
    pub color: Rgb,
}

/// Most marks drawn over one drawing.
pub const MAX_MARKS: usize = 100_000;
/// The largest mark, and the thickest line of one, in screen points.
pub const MAX_MARK_SIZE: f32 = 256.0;

/// The owner of drawings: see the module.
pub trait DocumentOwner: Send {
    /// Why `start` may not begin on drawing `uid`, if so. Asked more than once for a command, so it must only look.
    fn refuse_start(&self, _s: &Session, _uid: u64, _start: Start<'_>) -> Option<String> {
        None
    }
    /// A command ended on a drawing of the owner's.
    fn commit(&mut self, s: &mut Session, c: &Commit<'_>) -> Verdict;
    /// Undoes a step and gives its name; `None`: there is none.
    fn undo(&mut self, s: &mut Session, uid: u64) -> Result<Option<String>>;
    fn redo(&mut self, s: &mut Session, uid: u64) -> Result<Option<String>>;
    /// Saves drawing `uid`, under a new name with `save_as`; `path` as the user gave it.
    fn save(&mut self, s: &mut Session, uid: u64, path: Option<&str>, save_as: bool) -> Result<Value>;
    /// Whether the owner holds work that is not saved.
    fn is_unsaved(&self) -> bool;
    /// Whether closing drawing `uid` must ask first.
    fn close_needs_prompt(&self, uid: u64) -> bool;
    /// Drawing `uid` is being closed. `true`: the owner has nothing else open and can go.
    fn closed(&mut self, s: &mut Session, uid: u64) -> bool;
    /// Those of `shapes` that are drawn from what they are joined to: a grab leaves them to the owner.
    fn follow(&self, _uid: u64, _shapes: &[Handle]) -> Vec<Handle> {
        Vec::new()
    }
    /// The things `shapes` are of, each with the shapes that move with it; those that follow what they are joined to are left
    /// out. `None`: each shape stands for itself.
    fn standing(&self, _uid: u64, _shapes: &[Handle]) -> Option<Vec<Standing>> {
        None
    }
    /// The shapes of drawing `uid` that only mark others, such as the dot where lines join: nothing is trimmed or extended
    /// to them.
    fn marks_only(&self, _uid: u64) -> Vec<Handle> {
        Vec::new()
    }
    /// More to draw while shapes of drawing `uid` follow the cursor.
    fn drag_extra(&self, _s: &Session, _uid: u64, _drag: &Drag) -> Vec<EntityKind> {
        Vec::new()
    }
    /// The same, each with a look of its own.
    fn drag_shown(&self, _s: &Session, _uid: u64, _drag: &Drag) -> Vec<Entity> {
        Vec::new()
    }
    /// What a click would do with the shapes of drawing `uid` that follow the cursor, beyond putting them there.
    fn drag_says(&self, _s: &Session, _uid: u64, _drag: &Drag) -> Option<Says> {
        None
    }
    /// Where those of the shapes that follow the cursor stand, not yet moved, that belong on the grid. With snap on, a click
    /// puts them on it.
    fn drag_on_grid(&self, _uid: u64, _drag: &Drag) -> Vec<Vec2> {
        Vec::new()
    }
    /// The marks over drawing `uid`. Asked for every frame, so it must be quick and only look.
    fn overlay(&self, _s: &Session, _uid: u64) -> Vec<Mark> {
        Vec::new()
    }
    /// What lengths measured on drawing `uid` are read in.
    fn read_in(&self, _uid: u64) -> ReadIn {
        ReadIn::default()
    }
    /// How high a new text on drawing `uid` is, in the drawing's unit. `None`: as the drawing says itself.
    fn text_height(&self, _uid: u64) -> Option<f64> {
        None
    }
    /// How `command` takes typed points while it asks `prompt`, when it wants them as typed and not as points of drawing
    /// `uid`; `cursor` is where the pointer is. `None`: points of the drawing, as from a click.
    fn typed_from(&self, _uid: u64, _command: &str, _prompt: &Prompt, _cursor: Vec2) -> Option<TypedFrom> {
        None
    }
    /// The owner panicked: it puts its drawings back in order.
    fn recover(&mut self, s: &mut Session);
    /// Its name, for prompts.
    fn label(&self) -> String;
    /// So the owner's own commands reach it.
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

/// An owner, shared with whoever made it.
pub type OwnerRef = Shared<Mutex<dyn DocumentOwner>>;

/// The owners, and what the command now running has recorded for them.
#[derive(Default)]
pub struct Extensions {
    owners: Vec<OwnerRef>,
    bound: HashMap<u64, OwnerRef>,
    provenance: Vec<Provenance>,
    batch: u32,
    clipboard: Option<ClipboardCopy>,
}

impl std::fmt::Debug for Extensions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Extensions").field("owners", &self.owners.len()).field("bound", &self.bound.len()).finish_non_exhaustive()
    }
}

impl Extensions {
    pub fn register(&mut self, owner: OwnerRef) {
        if !self.owners.iter().any(|o| Shared::ptr_eq(o, &owner)) {
            self.owners.push(owner);
        }
    }
    /// Makes `owner` the owner of drawing `uid`.
    pub fn bind(&mut self, uid: u64, owner: OwnerRef) {
        self.register(owner.clone());
        self.bound.insert(uid, owner);
    }
    pub fn owner_of(&self, uid: u64) -> Option<OwnerRef> {
        self.bound.get(&uid).cloned()
    }
    pub fn owners(&self) -> &[OwnerRef] {
        &self.owners
    }
    /// Removes an owner and lets its drawings go.
    pub fn remove(&mut self, owner: &OwnerRef) {
        self.owners.retain(|o| !Shared::ptr_eq(o, owner));
        self.bound.retain(|_, o| !Shared::ptr_eq(o, owner));
    }
    /// Forgets what an earlier command recorded.
    pub(super) fn begin_command(&mut self) {
        self.provenance.clear();
        self.clipboard = None;
    }
    /// Records the copies one copying made.
    pub fn note_copies(&mut self, pairs: impl IntoIterator<Item = (Handle, Source)>) {
        if !self.owners.is_empty() {
            self.batch = self.batch.wrapping_add(1);
            let batch = self.batch;
            self.provenance.extend(pairs.into_iter().map(|(new, source)| Provenance { new, source, batch }));
        }
    }
    /// Records what was put on the clipboard.
    pub fn note_clipboard(&mut self, copy: ClipboardCopy) {
        if !self.owners.is_empty() {
            self.clipboard = Some(copy);
        }
    }
}

/// The owner, unless it is busy. After a panic it can still be used: it was asked to recover.
fn lock(owner: &OwnerRef) -> Option<MutexGuard<'_, dyn DocumentOwner + 'static>> {
    match owner.try_lock() {
        Ok(o) => Some(o),
        Err(TryLockError::Poisoned(p)) => Some(p.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

/// Why the owner gave no answer.
enum Silent {
    Busy,
    Failed,
}

const BUSY: &str = "the document owner is busy (re-entrant call)";

impl Silent {
    fn error(&self, doing: &str) -> EngineError {
        match self {
            Silent::Busy => EngineError::Other(BUSY.into()),
            Silent::Failed => EngineError::Internal(doing.into(), "the document owner failed".into()),
        }
    }
}

/// Asks the owner something it may do work for; one that panics is asked to recover.
fn ask<T>(s: &mut Session, owner: &OwnerRef, f: impl FnOnce(&mut dyn DocumentOwner, &mut Session) -> T) -> std::result::Result<T, Silent> {
    match catch_unwind(AssertUnwindSafe(|| lock(owner).map(|mut o| f(&mut *o, s)))) {
        Ok(answer) => answer.ok_or(Silent::Busy),
        Err(_) => {
            let _ = catch_unwind(AssertUnwindSafe(|| {
                if let Some(mut o) = lock(owner) {
                    o.recover(s);
                }
            }));
            Err(Silent::Failed)
        }
    }
}

/// Asks the owner something it only looks up; `None` when it is busy or panics.
fn look<T>(owner: &OwnerRef, f: impl FnOnce(&dyn DocumentOwner) -> T) -> Option<T> {
    catch_unwind(AssertUnwindSafe(|| lock(owner).map(|o| f(&*o)))).ok().flatten()
}

/// What became of a command's change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Gate {
    /// The drawing has no owner: the undo step is the canvas's.
    NotOwned,
    Accepted,
    /// The drawing was put back; the message says why.
    Refused(String),
}

/// Asks the owner of drawing `uid` to accept what `command` did; `before` is the drawing it started from.
pub(super) fn gate(s: &mut Session, uid: u64, command: &str, before: &Shared<Drawing>) -> Gate {
    let (provenance, clipboard) = (std::mem::take(&mut s.ext.provenance), s.ext.clipboard.take());
    let Some(owner) = s.ext.owner_of(uid) else { return Gate::NotOwned };
    let c = Commit { uid, command, provenance: &provenance, clipboard: clipboard.as_ref() };
    match ask(s, &owner, |o, s| o.commit(s, &c)) {
        Ok(Verdict::Accept) => Gate::Accepted,
        Ok(Verdict::Refuse(why)) => Gate::Refused(why),
        Err(Silent::Busy) => {
            if let Some(st) = s.docs.iter_mut().find(|d| d.uid == uid) {
                st.doc = before.clone();
            }
            Gate::Refused(BUSY.into())
        }
        Err(Silent::Failed) => Gate::Refused(format!("internal error while recording `{command}`; the drawing was rebuilt from the document")),
    }
}

/// Why the owner of the drawing in front refuses `start`, if it does. One that is busy or fails refuses.
pub(super) fn refused(s: &mut Session, start: Start<'_>) -> Option<String> {
    let uid = s.state().ok()?.uid;
    let owner = s.ext.owner_of(uid)?;
    match ask(s, &owner, |o, s| o.refuse_start(s, uid, start)) {
        Ok(answer) => answer,
        Err(Silent::Busy) => Some(BUSY.into()),
        Err(Silent::Failed) => Some("internal error in the document owner; nothing was started".into()),
    }
}

/// Undo, or redo, by the owner of the drawing in front; `None` without one. Every drawing it changes counts as changed.
pub(super) fn history(s: &mut Session, undo: bool) -> Option<Result<Option<String>>> {
    let uid = s.state().ok()?.uid;
    let owner = s.ext.owner_of(uid)?;
    let before: Vec<_> = s.docs.iter().map(|d| (d.uid, d.doc.clone(), d.revision)).collect();
    let done = ask(s, &owner, |o, s| if undo { o.undo(s, uid) } else { o.redo(s, uid) });
    for (uid, doc, revision) in before {
        if let Some(d) = s.docs.iter_mut().find(|d| d.uid == uid && !Shared::ptr_eq(&doc, &d.doc) && d.revision == revision) {
            d.revision += 1;
        }
    }
    Some(done.unwrap_or_else(|silent| Err(silent.error(if undo { "undo" } else { "redo" }))))
}

/// Tells the owner that drawing `uid` is being closed. On an error it stays open.
pub(super) fn closing(s: &mut Session, uid: u64) -> Result<()> {
    let Some(owner) = s.ext.owner_of(uid) else { return Ok(()) };
    let done = ask(s, &owner, |o, s| o.closed(s, uid)).map_err(|silent| silent.error("close"))?;
    s.ext.bound.remove(&uid);
    if done {
        s.ext.remove(&owner);
    }
    Ok(())
}

impl Session {
    /// The owner of the drawing in front.
    fn owner(&self) -> Option<(u64, OwnerRef)> {
        let uid = self.state().ok()?.uid;
        Some((uid, self.ext.owner_of(uid)?))
    }

    /// Saves the drawing in front through its owner; `None` without one.
    pub fn owner_save(&mut self, path: Option<&str>, save_as: bool) -> Option<Result<Value>> {
        let (uid, owner) = self.owner()?;
        Some(ask(self, &owner, |o, s| o.save(s, uid, path, save_as)).unwrap_or_else(|silent| Err(silent.error("save"))))
    }

    /// Those of `shapes` the owner draws from what they are joined to.
    pub(in crate::own) fn owner_follow(&self, shapes: &[Handle]) -> Vec<Handle> {
        self.owner().and_then(|(uid, owner)| look(&owner, |o| o.follow(uid, shapes))).unwrap_or_default()
    }

    /// What stands as one thing among `shapes`; `None`: each shape for itself.
    pub(in crate::own) fn owner_standing(&self, shapes: &[Handle]) -> Option<Vec<Standing>> {
        self.owner().and_then(|(uid, owner)| look(&owner, |o| o.standing(uid, shapes))).flatten()
    }

    /// The shapes that only mark others.
    pub(in crate::own) fn owner_marks_only(&self) -> std::collections::HashSet<Handle> {
        self.owner().and_then(|(uid, owner)| look(&owner, |o| o.marks_only(uid))).unwrap_or_default().into_iter().collect()
    }

    /// What the owner adds to `drag`.
    pub(super) fn owner_drag(&self, drag: &Drag) -> Vec<EntityKind> {
        self.owner().and_then(|(uid, owner)| look(&owner, |o| o.drag_extra(self, uid, drag))).unwrap_or_default()
    }

    /// What the owner shows with `drag`, with a look of its own.
    pub(super) fn owner_drag_shown(&self, drag: &Drag) -> Vec<Entity> {
        self.owner().and_then(|(uid, owner)| look(&owner, |o| o.drag_shown(self, uid, drag))).unwrap_or_default()
    }

    /// What the owner says of a click that puts `drag` down.
    pub(super) fn owner_drag_says(&self, drag: &Drag) -> Option<Says> {
        self.owner().and_then(|(uid, owner)| look(&owner, |o| o.drag_says(self, uid, drag))).flatten()
    }

    /// Where the shapes of `drag` stand that belong on the grid.
    pub(super) fn owner_drag_on_grid(&self, drag: &Drag) -> Vec<Vec2> {
        self.owner().and_then(|(uid, owner)| look(&owner, |o| o.drag_on_grid(uid, drag))).unwrap_or_default()
    }

    /// What lengths measured on the drawing in front are read in.
    pub fn read_in(&self) -> ReadIn {
        self.owner().and_then(|(uid, owner)| look(&owner, |o| o.read_in(uid))).unwrap_or_default()
    }

    /// How high a new text on the drawing in front is.
    pub(crate) fn text_height(&self) -> Result<f64> {
        let own = self.owner().and_then(|(uid, owner)| look(&owner, |o| o.text_height(uid))).flatten();
        own.map_or_else(|| Ok(self.doc()?.header.f64("TEXTSIZE", 2.5)), Ok)
    }

    /// How X and Y are typed and shown now: from the drawing's own origin, unless the prompt or the owner says otherwise.
    pub(crate) fn typed_from(&self) -> TypedFrom {
        if let Some((unit, zero)) = self.current_prompt().and_then(|p| p.unit.zip(p.base)) {
            return TypedFrom { zero, scale: 1.0 / unit };
        }
        self.owner_typed_from().unwrap_or(TypedFrom { zero: Vec2::ZERO, scale: self.read_in().scale })
    }

    /// What the owner says of points typed for the running command; nothing of a prompt with a unit of its own.
    pub(super) fn owner_typed_from(&self) -> Option<TypedFrom> {
        let command = self.running.as_ref()?.id.as_str();
        let (uid, owner) = self.owner()?;
        let prompt = self.command_prompt().filter(|p| p.unit.is_none())?;
        look(&owner, |o| o.typed_from(uid, command, &prompt, self.cursor)).flatten()
    }

    /// The same for a length that is typed; an error when the owner can't say, as the length would come out wrong.
    pub(super) fn read_typed_in(&self) -> Result<ReadIn> {
        let Some((uid, owner)) = self.owner() else { return Ok(ReadIn::default()) };
        look(&owner, |o| o.read_in(uid)).ok_or_else(|| EngineError::Other(BUSY.into()))
    }

    /// The marks over the drawing in front, without any that can't be drawn.
    pub fn owner_overlay(&self) -> Vec<Mark> {
        let size = |v: f32| (0.0..=MAX_MARK_SIZE).contains(&v);
        let drawable = |m: &Mark| m.at.is_finite() && size(m.size) && size(m.stroke);
        let marks = self.owner().and_then(|(uid, owner)| look(&owner, |o| o.overlay(self, uid))).unwrap_or_default();
        marks.into_iter().filter(drawable).take(MAX_MARKS).collect()
    }

    /// Whether the `i`-th drawing holds work that is not saved.
    pub fn doc_unsaved(&self, i: usize) -> bool {
        self.docs.get(i).is_some_and(|d| match self.ext.owner_of(d.uid) {
            Some(o) => look(&o, |o| o.is_unsaved()).unwrap_or(true),
            None => d.is_dirty(),
        })
    }

    /// Whether closing the `i`-th drawing must ask first.
    pub fn close_needs_prompt(&self, i: usize) -> bool {
        self.docs.get(i).is_some_and(|d| match self.ext.owner_of(d.uid) {
            Some(o) => look(&o, |o| o.close_needs_prompt(d.uid)).unwrap_or(true),
            None => d.is_dirty(),
        })
    }

    /// Whether any drawing or owner holds work that is not saved.
    pub fn has_unsaved_work(&self) -> bool {
        let plain = |d: &super::DocState| self.ext.owner_of(d.uid).is_none() && d.is_dirty();
        self.docs.iter().any(plain) || self.ext.owners.iter().any(|o| look(o, |o| o.is_unsaved()).unwrap_or(true))
    }
}
