//! Work goes into the project's file by itself: when a write is due, the write on a thread of its own, and what
//! happens when the file cannot be written. The rules and the reasons for the times are in
//! `docs/design/saving.md`.
//!
//! # Semantics
//! - **One write at a time.** [`Project::autosave`] is called often (each frame, or after each agent call). When a
//!   write is due it is made here and handed to a thread; a later call takes the outcome. Whatever else needs the
//!   file first waits for the write under way ([`Project::settle_write`]).
//! - **The thread never touches the project**: it holds only the rows and the store.
//! - **A file being checked is not written to.** While its history is checked beside the project
//!   ([`super::history_check`]) a write that falls due waits for the answer; the journal has the changes. What must be
//!   in the file at once (a close, Save As, a release, a branch) does not wait.
//! - **Nothing is given up.** A write that fails leaves the changes in the journal and is tried again after
//!   [`RETRY_AFTER`].

use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use ecad_file::disk::{DiskError, DiskSave, DiskWritten};

use crate::ProjectError;
use crate::project::*;

/// How long after the last change the file is written.
pub const IDLE_AFTER: Duration = Duration::from_secs(2);
/// The longest a change waits for the file while work goes on.
pub const AT_MOST: Duration = Duration::from_secs(30);
/// How long after a write that failed the next one is tried.
pub const RETRY_AFTER: Duration = Duration::from_secs(5);
/// How soon to look again while a write is under way.
const LOOK_AGAIN: Duration = Duration::from_millis(50);

/// What Ctrl+S says when nothing is wrong: every change is in the file, or in the journal on its way there.
pub const ALL_SAVED: &str = "All changes are saved.";

/// How the project's work is kept now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Saving {
    /// The file has everything.
    Saved,
    /// Changes are on their way into the file; the journal has them.
    Writing,
    /// The file cannot be written now, and why.
    NotWritten(String),
    /// The project was opened read-only: changes stay in memory.
    ReadOnly,
    /// The project has no file.
    NoFile,
}

/// The writes of one open project.
#[derive(Debug, Default)]
pub(crate) struct Autosave {
    /// The head when [`Project::autosave`] last looked.
    seen: Option<u64>,
    changed: Option<Instant>,
    /// When the oldest change not in the file was noticed.
    first: Option<Instant>,
    job: Option<JoinHandle<Result<DiskWritten, DiskError>>>,
    trouble: Option<Trouble>,
}

#[derive(Debug)]
struct Trouble {
    why: String,
    retry: Instant,
}

impl Drop for Autosave {
    /// The writer lock is let go after this: no write of this session may still be under way then.
    fn drop(&mut self) {
        if let Some(j) = self.job.take() {
            let _ = j.join();
        }
    }
}

/// What the write on its thread came to; a write whose thread ended early failed.
fn outcome(job: JoinHandle<Result<DiskWritten, DiskError>>) -> Result<DiskWritten, DiskError> {
    job.join().unwrap_or_else(|_| Err(DiskError::BeforeReplacement { error: "the write ended early".into() }))
}

impl Project {
    /// Write the file when it is due, and take the outcome of the write under way. Returns when to call again;
    /// `None` when nothing waits.
    pub(crate) fn autosave(&mut self, pg: &mut Pages<'_>, now: Instant) -> Option<Duration> {
        self.take_history_check(pg);
        let checking = self.storage.history_check.running().then_some(LOOK_AGAIN);
        if !self.writes_itself() {
            return checking;
        }
        self.journal_tend();
        if let Some(j) = self.storage.autosave.job.take_if(|j| j.is_finished()) {
            self.take_write(pg, outcome(j), now);
        }
        let head = self.ledger.head();
        let waits = self.waits_for_file();
        let a = &mut self.storage.autosave;
        if a.seen != Some(head) {
            a.seen = Some(head);
            a.changed = Some(now);
        }
        if a.job.is_some() {
            return Some(LOOK_AGAIN);
        }
        if !waits {
            a.first = None;
            return checking;
        }
        let first = *a.first.get_or_insert(now);
        let due = match &a.trouble {
            Some(t) => t.retry,
            None => (a.changed.unwrap_or(now) + IDLE_AFTER).min(first + AT_MOST),
        };
        if now < due {
            return Some(due.saturating_duration_since(now));
        }
        if checking.is_some() {
            return checking;
        }
        self.start_write(pg, now);
        Some(LOOK_AGAIN)
    }

    /// Start writing everything the file does not have, unless a write is under way or there is nothing to write.
    pub(crate) fn start_write(&mut self, pg: &mut Pages<'_>, now: Instant) {
        if self.storage.autosave.job.is_some() || !self.writes_itself() || !self.waits_for_file() {
            return;
        }
        let save = match self.storage.file.prepare_save(&mut self.ledger) {
            Ok(s) => s,
            Err(e) => return self.write_failed(pg, &e.to_string(), false, now),
        };
        // What is made from here on waits its own time.
        self.storage.autosave.first = None;
        match std::thread::Builder::new().name("ecad-save".into()).spawn(move || DiskSave::write(save)) {
            Ok(j) => self.storage.autosave.job = Some(j),
            Err(e) => self.write_failed(pg, &format!("the write could not be started: {e}"), false, now),
        }
    }

    /// Wait for the write under way, if any, and take its outcome: whatever changes the file next starts from
    /// what is in it.
    pub(crate) fn settle_write(&mut self, pg: &mut Pages<'_>) {
        if let Some(j) = self.storage.autosave.job.take() {
            self.take_write(pg, outcome(j), Instant::now());
        }
    }

    fn take_write(&mut self, pg: &mut Pages<'_>, written: Result<DiskWritten, DiskError>, now: Instant) {
        let done = written
            .map_err(|e| (e.to_string(), matches!(e, DiskError::Replaced(_) | DiskError::CannotCheck { .. })))
            .and_then(|w| self.storage.file.finish_save(&mut self.ledger, w).map_err(|e| (e.to_string(), false)));
        match done {
            Ok(()) => self.file_written(pg, "autosave"),
            Err((why, away)) => self.write_failed(pg, &why, away, now),
        }
    }

    /// The file has everything up to the ledger's persisted step: the journal lets go of it.
    pub(super) fn file_written(&mut self, pg: &mut Pages<'_>, what: &'static str) {
        self.storage.autosave.trouble = None;
        self.journal_written();
        let (head, n) = (self.ledger.head(), self.ledger.persisted());
        let path = self.path.clone().unwrap_or_default();
        self.events.record(EventKind::Saved, Some(what), head, None, format!("{path} through transaction {n}"));
        self.sync_saved(pg);
    }

    /// The file could not be written: the journal keeps the changes (in the settings folder when `away`: the
    /// file is not where it was), it is said once, and tried again.
    pub(super) fn write_failed(&mut self, pg: &mut Pages<'_>, why: &str, away: bool, now: Instant) {
        let known = self.storage.autosave.trouble.as_ref().is_some_and(|t| t.why == why);
        self.storage.autosave.trouble = Some(Trouble { why: why.to_string(), retry: now + RETRY_AFTER });
        if away {
            self.journal_away();
        }
        if !known {
            let head = self.ledger.head();
            self.events.record(EventKind::SaveFailed, Some("autosave"), head, None, why.to_string());
        }
        self.sync_saved(pg);
    }

    /// Whether this project's file is written by itself: it has one, and this session may write it.
    fn writes_itself(&self) -> bool {
        self.storage.persistence == Persistence::File && self.storage.file.writable()
    }

    /// Whether the file lacks something: changes, or the confirmation of a Save As.
    fn waits_for_file(&self) -> bool {
        self.unsaved() || self.storage.file.unconfirmed()
    }

    /// How the project's work is kept now.
    pub fn saving(&self) -> Saving {
        if self.storage.persistence == Persistence::File && !self.storage.file.bound() {
            return Saving::NoFile;
        }
        if self.storage.file.bound() && !self.storage.file.writable() {
            return Saving::ReadOnly;
        }
        match &self.storage.autosave.trouble {
            Some(t) => Saving::NotWritten(t.why.clone()),
            None if self.unsaved() || self.storage.autosave.job.is_some() => Saving::Writing,
            None => Saving::Saved,
        }
    }

    /// QSAVE (Ctrl+S): how the work is kept, in words. It writes nothing: the file is written by itself.
    pub(super) fn say_saving(&self) -> ecad_canvas::Result<Value> {
        let why = match self.saving() {
            Saving::Saved | Saving::Writing => return Ok(json!({"saved": true, "message": ALL_SAVED})),
            Saving::NotWritten(why) => format!("{why}. Your changes are kept, and ECAD tries again; Save As makes a new file."),
            Saving::ReadOnly => {
                let why = self.storage.file.status().read_only.unwrap_or_default();
                format!("This project is read-only ({why}). Save As saves a copy.")
            }
            Saving::NoFile => "This project has no file yet. Save As gives it one.".into(),
        };
        Err(EngineError::Other(why))
    }

    /// Put everything in the file now, as closing does. Without a file or with nothing to write it does nothing.
    ///
    /// # Errors
    /// The file could not be written; the changes stay in the journal.
    pub(crate) fn write_rest(&mut self, pg: &mut Pages<'_>) -> Result<(), ProjectError> {
        self.settle_write(pg);
        if self.writes_itself() && self.waits_for_file() {
            self.save_to_file(pg, None, false).map_err(|e| ProjectError::refused(e.to_string()))?;
        }
        Ok(())
    }

    /// Whether closing now would lose work: changes that neither the file nor a journal can take.
    pub fn closing_loses_work(&self) -> bool {
        if self.storage.persistence != Persistence::File {
            return self.unsaved();
        }
        if self.storage.file.bound() && !self.writes_itself() {
            // Read-only: what a journal had already is still there; what was changed since is only here.
            return self.ledger.head() > self.storage.baseline;
        }
        let written = self.writes_itself() && self.storage.autosave.trouble.is_none();
        self.unsaved() && !written && !self.journal_holds()
    }
}
