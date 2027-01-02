//! The lock boundary between an ECAD project and the canvas session.
//!
//! # Ownership and re-entry contract
//! A [`Project`] is the owner of its page documents. The engine locks it (with `try_lock`) while it
//! runs one of the project's [`DocumentOwner`](ecad_canvas::ext::DocumentOwner) callbacks; the
//! adapter locks it while an ECAD command or a caller reads it. Calling an owner-aware session
//! method (`execute`, `cmdline`, `undo`, `redo`, `doc_unsaved`, `close_needs_prompt`,
//! `has_unsaved_work`, save or close) while the project is locked cannot succeed: the engine finds
//! the owner busy and refuses the call or answers conservatively ("unsaved"). This module makes
//! that mistake impossible to write instead of documenting it:
//!
//! - Outside this crate a project is only reachable through a [`ProjectHandle`]. Its accessors lock
//!   with `try_lock` (a busy project is an error, never a deadlock) and take the session as
//!   `&mut Session` for the length of the call, so the closure cannot capture the session: the
//!   borrow checker rejects any session call made while the project is locked. The session passed
//!   must be the one showing the project's pages, so the proof cannot be faked with another one.
//! - Inside this crate, project code never sees a `Session`. It works through [`Pages`] and
//!   [`PagesRef`], which expose only the document operations a projection needs (find, replace and
//!   open page drawings, bind them, echo) and none of the owner-aware methods.
//!
//! ```compile_fail,E0502
//! # use ecad_canvas::Session;
//! # fn f(project: &ecad_engine::ProjectHandle, s: &mut Session) {
//! // Rejected: the session is borrowed by `read` while the closure runs.
//! project.read(s, |p, _| s.doc_unsaved(0) == p.ledger.is_unsaved());
//! # }
//! ```
//!
//! ```
//! # use ecad_canvas::Session;
//! # fn f(project: &ecad_engine::ProjectHandle, s: &mut Session) -> Result<bool, ecad_engine::ProjectError> {
//! // Take what is needed from the project, release it, then ask the session.
//! let unsaved = project.read(s, |p, _| p.ledger.is_unsaved())?;
//! Ok(s.doc_unsaved(0) == unsaved)
//! # }
//! ```

use std::sync::{Arc, Mutex, MutexGuard, TryLockError};

use ecad_canvas::doc::{Drawing, Entity};
use ecad_canvas::ext::OwnerRef;
use ecad_canvas::{DocState, Session};
use ecad_model::PageId;
use serde_json::Value;

use crate::ProjectError;
use crate::project::Project;

/// Lock without blocking. A lock poisoned by a caught panic is still usable (the engine asked the
/// project to recover, or the panic happened before any change).
pub(crate) fn try_lock<T: ?Sized>(m: &Mutex<T>) -> Result<MutexGuard<'_, T>, ProjectError> {
    match m.try_lock() {
        Ok(g) => Ok(g),
        Err(TryLockError::Poisoned(p)) => Ok(p.into_inner()),
        Err(TryLockError::WouldBlock) => Err(ProjectError::Busy),
    }
}

/// A project attached to a session: the only way to reach a [`Project`] from outside this crate.
///
/// # Semantics
/// Every accessor takes `&mut Session` and holds the project lock only for its own length; see
/// the module documentation for the contract. Cloning the handle shares the project.
#[derive(Clone)]
pub struct ProjectHandle(Arc<Mutex<Project>>);

impl ProjectHandle {
    pub(crate) fn new(p: Arc<Mutex<Project>>) -> Self {
        Self(p)
    }

    /// Lock for a call that borrows `s`. The borrow only proves something if `s` is the session
    /// that can call this project back, so a project with open pages must be bound in `s`.
    fn lock(&self, s: &Session) -> Result<MutexGuard<'_, Project>, ProjectError> {
        let p = try_lock(&self.0)?;
        let me = Arc::as_ptr(&self.0).cast::<()>();
        if p.open_pages() > 0 && !s.ext.owners().iter().any(|o| Arc::as_ptr(o).cast::<()>() == me) {
            return Err(ProjectError::NotAttached);
        }
        Ok(p)
    }

    /// Read the project and the page drawings.
    ///
    /// # Errors
    /// [`ProjectError::Busy`] when the project is already locked (a call from inside a project callback);
    /// [`ProjectError::NotAttached`] when `s` is not the session showing the project's pages.
    pub fn read<R>(&self, s: &mut Session, f: impl FnOnce(&Project, &PagesRef<'_>) -> R) -> Result<R, ProjectError> {
        let p = self.lock(s)?;
        Ok(f(&p, &PagesRef(s)))
    }

    /// Change project settings that are not part of the design (fault injection, the test medium,
    /// the snapping tolerance). Design changes go through commands, never through this.
    ///
    /// # Errors
    /// [`ProjectError::Busy`] or [`ProjectError::NotAttached`], as for [`ProjectHandle::read`].
    pub fn configure<R>(&self, s: &mut Session, f: impl FnOnce(&mut Project) -> R) -> Result<R, ProjectError> {
        let mut p = self.lock(s)?;
        let done = f(&mut p);
        p.ask_for_symbols();
        Ok(done)
    }

    /// Draw the page in the window again when the report models it is drawn from were brought up to date since. With
    /// `read`, a page drawn from them brings them up to date first: before an agent or a picture reads the drawing.
    pub fn follow_reports(&self, s: &mut Session, read: bool) {
        if let Ok(mut p) = self.lock(s) {
            p.follow_reports(&mut Pages(s), read);
        }
    }

    /// Write the project's file when it is due ([`crate::project::autosave`]): the window calls it each frame.
    /// Returns when to call again; `None` when nothing waits. A busy project is looked at again shortly.
    pub fn autosave(&self, s: &mut Session, now: std::time::Instant) -> Option<std::time::Duration> {
        match self.lock(s) {
            Ok(mut p) => p.autosave(&mut Pages(s), now),
            Err(ProjectError::Busy) => Some(std::time::Duration::from_millis(50)),
            Err(_) => None,
        }
    }

    /// Start Save As `path` and go on working: [`ProjectHandle::autosave`] follows it, and
    /// [`ProjectHandle::take_save_as`] says how it ended. What is changed meanwhile goes in the new file.
    ///
    /// # Errors
    /// [`ProjectError::Busy`] or [`ProjectError::NotAttached`], as for [`ProjectHandle::read`]; or the path is refused.
    /// Nothing was started.
    pub fn start_save_as(&self, s: &mut Session, path: &str) -> Result<(), ProjectError> {
        self.lock(s)?.start_save_as(&mut Pages(s), path).map_err(|e| ProjectError::refused(e.to_string()))
    }

    /// Make a new project's file now, and wait for it ([`Project::make_file`]).
    ///
    /// # Errors
    /// [`ProjectError::Busy`] or [`ProjectError::NotAttached`], as for [`ProjectHandle::read`]; or the file could not be made.
    pub fn make_file(&self, s: &mut Session, file: &crate::project::save_as::NewFile) -> Result<(), ProjectError> {
        self.lock(s)?.make_file(&mut Pages(s), file).map_err(|e| ProjectError::refused(e.to_string()))
    }

    /// Start making a new project's file and go on working ([`Project::start_file`]): it is followed as a Save As is.
    ///
    /// # Errors
    /// [`ProjectError::Busy`] or [`ProjectError::NotAttached`], as for [`ProjectHandle::read`]; or nothing was started.
    pub fn start_file(&self, s: &mut Session, file: &crate::project::save_as::NewFile) -> Result<(), ProjectError> {
        self.lock(s)?.start_file(&mut Pages(s), file).map_err(|e| ProjectError::refused(e.to_string()))
    }

    /// Whether a Save As is still under way, after at most `wait`.
    pub fn still_copying(&self, s: &mut Session, wait: std::time::Duration) -> bool {
        match self.lock(s) {
            Ok(mut p) => p.still_copying(&mut Pages(s), wait),
            Err(e) => e == ProjectError::Busy,
        }
    }

    /// How the last Save As ended, once; `None` when there was none or it is still under way. After one that failed the
    /// project is in the file it was in, with every change.
    pub fn take_save_as(&self, s: &mut Session) -> Option<Result<(), crate::file::ProjectFileError>> {
        self.lock(s).ok()?.take_save_as()
    }

    /// Ask for the day's copy of the file, made beside the open project ([`crate::copies`]). Nothing waits for it.
    ///
    /// # Errors
    /// [`ProjectError::Busy`] or [`ProjectError::NotAttached`], as for [`ProjectHandle::read`].
    pub fn want_daily_copy(&self, s: &mut Session, daily: crate::copies::Daily) -> Result<(), ProjectError> {
        self.lock(s)?.want_daily_copy(daily);
        Ok(())
    }

    /// Wait until the day's copy is made or could not be, at most `timeout` (tests; the app never waits).
    ///
    /// # Errors
    /// [`ProjectError::Busy`] or [`ProjectError::NotAttached`], as for [`ProjectHandle::read`].
    pub fn settle_daily_copy(&self, s: &mut Session, timeout: std::time::Duration) -> Result<(), ProjectError> {
        self.lock(s)?.settle_daily_copy(&mut Pages(s), timeout);
        Ok(())
    }

    /// Wait until the opened file's history is checked, at most `timeout` (tests; the app never waits).
    ///
    /// # Errors
    /// [`ProjectError::Busy`] or [`ProjectError::NotAttached`], as for [`ProjectHandle::read`].
    pub fn settle_history_check(&self, s: &mut Session, timeout: std::time::Duration) -> Result<(), ProjectError> {
        self.lock(s)?.settle_history_check(&mut Pages(s), timeout);
        Ok(())
    }

    /// Wait until what was changed is on the disk, flushed ([`crate::project::journal`]): an agent is told that a call is
    /// done after this. It does not wait for the file, unless no journal can be written.
    ///
    /// # Errors
    /// [`ProjectError::Busy`] or [`ProjectError::NotAttached`], as for [`ProjectHandle::read`]; or why the changes are only
    /// in memory.
    pub fn keep_changes(&self, s: &mut Session) -> Result<(), ProjectError> {
        self.lock(s)?.keep_changes(&mut Pages(s))
    }

    /// Whether what was changed is on the disk: [`ProjectHandle::keep_changes`] for the window, which looks again next frame
    /// and never waits. A project that was closed is in its file.
    pub fn keeping(&self, s: &mut Session) -> crate::Keeping {
        match self.lock(s) {
            Ok(p) => p.keeping(),
            Err(ProjectError::Busy) => crate::Keeping::Coming,
            Err(_) => crate::Keeping::Kept,
        }
    }

    /// The bytes of a kept picture, read now ([`Project::picture`]); what is wrong with them when they are lost.
    ///
    /// # Errors
    /// [`ProjectError::Busy`] or [`ProjectError::NotAttached`], as for [`ProjectHandle::read`].
    pub fn picture(
        &self, s: &mut Session, hash: &ecad_model::objects::image::AssetHash,
    ) -> Result<Result<Arc<[u8]>, ecad_electrical::checks::images::Lost>, ProjectError> {
        Ok(self.lock(s)?.picture(hash))
    }

    /// Put everything in the file now, as closing does.
    ///
    /// # Errors
    /// [`ProjectError::Busy`] or [`ProjectError::NotAttached`], as for [`ProjectHandle::read`]; or the file could
    /// not be written (the changes stay in the journal).
    pub fn write_rest(&self, s: &mut Session) -> Result<(), ProjectError> {
        self.lock(s)?.write_rest(&mut Pages(s))
    }

    /// Start putting everything in the file, as closing does, and go on: [`ProjectHandle::still_writing`] says when it is
    /// done. A busy project does nothing.
    pub fn start_rest(&self, s: &mut Session) {
        if let Ok(mut p) = self.lock(s) {
            p.start_rest(&mut Pages(s));
        }
    }

    /// Whether what [`ProjectHandle::start_rest`] began is still under way, after at most `wait`. Not so once the file has
    /// everything, or cannot be written and the journal is as safe as it will be.
    pub fn still_writing(&self, s: &mut Session, wait: std::time::Duration) -> bool {
        match self.lock(s) {
            Ok(mut p) => p.still_writing(&mut Pages(s), wait),
            Err(e) => e == ProjectError::Busy,
        }
    }

    /// [`ProjectHandle::write_rest`] for a close, which does not try a file again that could not be written a moment ago.
    ///
    /// # Errors
    /// As [`ProjectHandle::write_rest`].
    pub fn write_last(&self, s: &mut Session) -> Result<(), ProjectError> {
        self.lock(s)?.write_last(&mut Pages(s))
    }

    /// What to say when the project is left though [`ProjectHandle::write_rest`] failed with `e`: where the changes are.
    pub fn left_with(&self, s: &mut Session, e: &ProjectError) -> String {
        self.lock(s).map_or_else(|_| e.to_string(), |p| p.left_with(e))
    }

    /// Commit `ops` as one transaction labelled `label`, exactly as an ECAD command's JSON form
    /// does (validation, undo, refresh of the open pages). For tests only (the `test-ops` feature):
    /// they commit ops no command makes with it, such as a cable's reference end on a second page
    /// or a hostile edit the ledger must refuse.
    ///
    /// # Errors
    /// [`ProjectError::Busy`] or [`ProjectError::NotAttached`], a refused transaction, or a read-only project.
    #[cfg(feature = "test-ops")]
    #[doc(hidden)]
    pub fn apply_ops(&self, s: &mut Session, label: &str, ops: Vec<ecad_model::Op>) -> Result<ecad_model::TxId, ProjectError> {
        self.lock(s)?.apply_edit(&mut Pages(s), "apply_ops", label, ops).map_err(ProjectError::from)
    }

    /// Whether the project is still attached to `s`: open there, with or without its page window
    /// (a project whose page window was closed with `keep_open` ([`Project::display`]) stays attached).
    pub fn is_attached(&self, s: &Session) -> bool {
        let me = Arc::as_ptr(&self.0).cast::<()>();
        s.ext.owners().iter().any(|o| Arc::as_ptr(o).cast::<()>() == me)
    }

    /// Make `page` the active page, as `openpage` does: it is shown in the project's one page
    /// window, which is opened if it was closed.
    ///
    /// # Errors
    /// [`ProjectError::Busy`], an unknown page, or projection failure.
    pub fn open_page(&self, s: &mut Session, page: PageId) -> Result<u64, ProjectError> {
        self.lock(s)?.open_page(&mut Pages(s), page)
    }

    /// [`ProjectHandle::open_page`] on sheet `sheet` (0-based, clamped to its sheets), for a window that follows the
    /// reports: `openpage` with a sheet answers with their count, so it brings them up to date first.
    ///
    /// # Errors
    /// As [`ProjectHandle::open_page`].
    pub fn open_sheet(&self, s: &mut Session, page: PageId, sheet: usize) -> Result<u64, ProjectError> {
        let mut p = self.lock(s)?;
        let pg = &mut Pages(s);
        p.set_sheet(pg, page, sheet, false);
        p.open_page(pg, page)
    }

    /// A JSON inspection snapshot (live when `at` is `None`).
    ///
    /// # Errors
    /// [`ProjectError::Busy`] or see [`crate::dev::snapshot::snapshot`].
    pub fn snapshot(&self, s: &mut Session, at: Option<u64>) -> Result<Value, ProjectError> {
        self.lock(s)?.snapshot(&PagesRef(s), at)
    }

    /// A debugger snapshot, unless `known` is still current (`Ok(None)`): everything the panel
    /// shows, copied under one short lock; `have` is the end of the caller's copy of the history
    /// (see [`crate::dev::debug`]).
    ///
    /// # Errors
    /// [`ProjectError::Busy`] or [`ProjectError::NotAttached`], as for [`ProjectHandle::read`]. A busy project is never
    /// waited for: the caller keeps its previous snapshot.
    pub fn debug_snapshot(
        &self, s: &mut Session, known: Option<&crate::dev::debug::SnapshotKey>, have: crate::dev::debug::TxCursor,
    ) -> Result<Option<crate::dev::debug::DebugSnapshot>, ProjectError> {
        let p = self.lock(s)?;
        let pg = PagesRef(s);
        let key = p.debug_key(&pg);
        if known == Some(&key) {
            return Ok(None);
        }
        Ok(Some(p.debug_snapshot(&pg, key, have)))
    }

    /// Copies of the document and of every open page's drawing and handle map, for
    /// [`crate::dev::checks::verify_projection`] (which then runs with the project unlocked).
    ///
    /// # Errors
    /// [`ProjectError::Busy`] or [`ProjectError::NotAttached`].
    pub fn debug_projection_inputs(&self, s: &mut Session) -> Result<crate::dev::checks::ProjectionInputs, ProjectError> {
        let p = self.lock(s)?;
        Ok(p.projection_inputs(&PagesRef(s)))
    }

    /// Reopen a project from a copy of the test store's bytes; see [`Project::open_from`].
    ///
    /// # Errors
    /// The bytes are not a supported project file, or the project cannot be shown.
    pub fn open_from(s: &mut Session, name: &str, bytes: Vec<u8>, seed: u64) -> Result<Self, ProjectError> {
        Project::open_from(s, name, bytes, seed)
    }

    /// Open a project file from disk; see [`Project::open_file`]. Returns the handle and what
    /// opening found, in words.
    ///
    /// # Errors
    /// As [`Project::open_file`]: the variant says what the person can do.
    pub fn open_file(s: &mut Session, path: &str, seed: u64) -> Result<(Self, String), crate::file::ProjectFileError> {
        Project::open_file(s, path, seed)
    }

    /// Open a project file from disk, remembering cable views in `settings`; see
    /// [`Project::open_file_in`].
    ///
    /// # Errors
    /// As [`ProjectHandle::open_file`].
    pub fn open_file_in(
        s: &mut Session, path: &str, seed: u64, settings: crate::cables::views::Settings,
    ) -> Result<(Self, String), crate::file::ProjectFileError> {
        Project::open_file_in(s, path, seed, settings)
    }

    /// Open a project file for reading only: no writer lock, and the file is never changed; see
    /// [`Project::open_file_with`].
    ///
    /// # Errors
    /// As [`ProjectHandle::open_file`].
    pub fn open_file_read_only(
        s: &mut Session, path: &str, seed: u64, settings: crate::cables::views::Settings,
    ) -> Result<(Self, String), crate::file::ProjectFileError> {
        Project::open_file_with(s, path, seed, settings, true)
    }

    /// Read a project file without a session, to be shown later ([`crate::project::Opening::attach`]); see
    /// [`Project::read_file`]. The app reads on its background pool, so opening a large project never holds
    /// the window.
    ///
    /// # Errors
    /// As [`ProjectHandle::open_file`].
    pub fn read_file(
        path: &str, seed: u64, settings: crate::cables::views::Settings,
    ) -> Result<crate::project::Opening, crate::file::ProjectFileError> {
        Project::read_file(path, seed, settings, false)
    }
}

/// The project that owns the active document, for ECAD commands.
pub(crate) fn owner_of_active(s: &Session) -> Result<OwnerRef, ProjectError> {
    let uid = s.state().map_err(|e| ProjectError::refused(e.to_string()))?.uid;
    s.ext.owner_of(uid).ok_or_else(|| ProjectError::refused("this is not an ECAD page"))
}

/// Page documents as project code may change them. Wraps the session and exposes none of its
/// owner-aware methods.
pub(crate) struct Pages<'a>(pub(crate) &'a mut Session);

impl Pages<'_> {
    /// The open document `uid`.
    pub(crate) fn doc(&self, uid: u64) -> Option<&DocState> {
        self.0.docs.iter().find(|d| d.uid == uid)
    }

    /// The open document `uid`, to replace its drawing, selection, `saved` pointer or path.
    pub(crate) fn doc_mut(&mut self, uid: u64) -> Option<&mut DocState> {
        self.0.docs.iter_mut().find(|d| d.uid == uid)
    }

    /// Zoom the active document to its extents (a page shown for the first time).
    pub(crate) fn zoom_extents(&mut self) {
        let _ = self.0.zoom_extents();
    }

    /// Make document `uid` the active one; `false` when it is not open.
    pub(crate) fn activate(&mut self, uid: u64) -> bool {
        match self.0.docs.iter().position(|d| d.uid == uid) {
            Some(i) => {
                self.0.active = i;
                true
            }
            None => false,
        }
    }

    /// Open `d` as a new document bound to `owner`; returns its uid.
    pub(crate) fn open(&mut self, d: Drawing, title: &str, path: Option<String>, owner: OwnerRef) -> Option<u64> {
        let i = self.0.open_drawing(d, title, path);
        let uid = self.0.docs.get(i)?.uid;
        self.0.ext.bind(uid, owner);
        Some(uid)
    }

    /// The refusal of an edit while an interactive command is running (its drawing holds uncommitted work): it names the
    /// command, as its button does.
    pub(crate) fn running_refusal(&self) -> Option<String> {
        let id = &self.0.running.as_ref()?.id;
        let name = self.0.running_title().or_else(|| ecad_canvas::find_command(id).map(|c| c.label)).unwrap_or(id);
        Some(format!("{name} is still running: finish or cancel it first"))
    }

    /// Show a message at the command line.
    pub(crate) fn echo(&mut self, m: impl Into<String>) {
        self.0.echo(m);
    }

    pub(crate) fn as_ref(&self) -> PagesRef<'_> {
        PagesRef(self.0)
    }
}

/// Page documents, read only.
pub struct PagesRef<'a>(&'a Session);

impl PagesRef<'_> {
    /// The open document `uid`.
    pub fn doc(&self, uid: u64) -> Option<&DocState> {
        self.0.docs.iter().find(|d| d.uid == uid)
    }

    /// The drawing of the engine document showing `page` of `p`.
    pub fn drawing_of(&self, p: &Project, page: PageId) -> Option<Arc<Drawing>> {
        let uid = p.pages.get(&page)?.uid?;
        self.doc(uid).map(|d| d.doc.clone())
    }

    /// Model-space entities of `page`'s drawing, without its sheet frame (see
    /// [`PagesRef::frame_entities_of`]).
    pub fn entities_of(&self, p: &Project, page: PageId) -> Vec<Arc<Entity>> {
        self.drawing_of(p, page)
            .map(|d| d.model.iter().filter(|e| e.common.layer != ecad_electrical::pages::frames::LAYER).cloned().collect())
            .unwrap_or_default()
    }

    /// The sheet frame's entities of `page`'s drawing.
    pub fn frame_entities_of(&self, p: &Project, page: PageId) -> Vec<Arc<Entity>> {
        self.drawing_of(p, page)
            .map(|d| d.model.iter().filter(|e| e.common.layer == ecad_electrical::pages::frames::LAYER).cloned().collect())
            .unwrap_or_default()
    }

    /// The active document's uid and selection.
    pub(crate) fn active(&self) -> Option<(u64, Vec<ecad_canvas::doc::Handle>)> {
        self.0.state().ok().map(|st| (st.uid, st.selection.clone()))
    }

    /// Index of document `uid` among the open documents.
    pub fn index_of(&self, uid: u64) -> Option<usize> {
        self.0.docs.iter().position(|d| d.uid == uid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The project held further up the stack (as during an owner callback): ECAD commands and
    /// handle accessors are refused at once instead of blocking forever.
    #[test]
    fn a_held_project_refuses_instead_of_deadlocking() {
        crate::install();
        let mut s = Session::empty();
        let handle = Project::create(&mut s, "P", 1).unwrap();
        let held = handle.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        // The engine's start check finds the owner held and refuses before the command runs.
        let r = s.execute("wire", &serde_json::json!({"points": [[0, 0], [10, 0]]}));
        assert!(r.is_err_and(|e| e.to_string().contains("busy (re-entrant call)")));
        assert_eq!(handle.read(&mut s, |_, _| ()).err(), Some(crate::ProjectError::Busy));
        assert_eq!(handle.snapshot(&mut s, None).err(), Some(crate::ProjectError::Busy));
        drop(held);
        assert!(handle.read(&mut s, |p, _| p.ledger.head()).is_ok());
        assert!(s.execute("wire", &serde_json::json!({"points": [[0, 0], [10, 0]]})).is_ok());
    }
}
