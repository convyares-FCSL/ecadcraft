//! Work goes into the project's file by itself: when a write is due, the write on a thread of its own, and what
//! happens when the file cannot be written. The rules and the reasons for the times are in
//! `docs/design/saving.md`.
//!
//! # Semantics
//! - **One write at a time.** [`Project::autosave`] is called often (each frame; without a window, after each request
//!   and when it asked to be). When a write is due it is made here and handed to a thread; a later call takes the
//!   outcome. What is changed meanwhile goes in the next. Only what must have the file (a close, a release, a
//!   branch, the bytes of a picture or a background drawing) waits for the write under way ([`Project::settle_write`]).
//!   While a Save As makes the new file ([`super::save_as`]) none is made: the changes go in that one.
//! - **The thread never touches the project**: it holds only the rows and the store.
//! - **A file being checked is not written to.** While its history is checked beside the project
//!   ([`super::history_check`]) a write that falls due waits for the answer, at most [`CHECK_HOLDS`]; the journal has the
//!   changes. Then the check is stopped, and starts again once the file has everything and nothing was changed for
//!   [`CHECK_AGAIN`]. What must be in the file at once (a close, Save As, a release, a branch) does not wait.
//!   The day's copy of the file ([`super::daily_copy`]) reads it too, and makes way in the same way.
//! - **A fault is said soon.** When the journal beside the file cannot be written the file is tried at once, however
//!   lately something was changed and whatever is being checked: its drive may be away.
//! - **Nothing is given up.** A write that fails leaves the changes in the journal and is tried again after
//!   [`RETRY_AFTER`]. Before that the file is opened again, its lock first ([`ecad_file::disk::DiskAgain`]): a network
//!   drive that went and came back ended every handle, and somebody else may have the file. One that somebody else
//!   changed is not tried again.

use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use ecad_file::SaveError;
use ecad_file::binding::BindingError;
use ecad_file::disk::{DiskAgain, DiskBack, DiskError, DiskSave, DiskWritten};

use crate::ProjectError;
use crate::project::*;

/// How long after the last change the file is written.
pub const IDLE_AFTER: Duration = Duration::from_secs(2);
/// The longest a change waits for the file while work goes on.
pub const AT_MOST: Duration = Duration::from_secs(30);
/// How long after a write that failed the next one is tried.
pub const RETRY_AFTER: Duration = Duration::from_secs(5);
/// The longest a write that is due waits for the check of the file's history. A large project's takes less on a local
/// disk; over a slow network it can take minutes.
pub const CHECK_HOLDS: Duration = Duration::from_secs(10);
/// How long after the last change a check that made way for a write starts again.
pub const CHECK_AGAIN: Duration = Duration::from_secs(60);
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
    /// A Save As is making this file; the project goes on in it once it is whole.
    Copying(String),
    /// The file cannot be written now, and why.
    NotWritten(String),
    /// The project was opened read-only: changes stay in memory.
    ReadOnly,
    /// The project has no file.
    NoFile,
    /// Nobody has changed the new project; its file is made at the first change.
    Unchanged,
}

/// The writes of one open project.
#[derive(Debug, Default)]
pub(crate) struct Autosave {
    /// The head when [`Project::autosave`] last looked.
    seen: Option<u64>,
    changed: Option<Instant>,
    /// When the oldest change not in the file was noticed.
    first: Option<Instant>,
    /// Since when a write that is due waits for the check of the file's history.
    held: Option<Instant>,
    /// The check made way for a write and is to start again.
    check_again: bool,
    /// The next write is due now ([`Autosave::write_at_once`]).
    at_once: bool,
    job: Option<Job>,
    trouble: Option<Trouble>,
}

/// What is under way with the file, on a thread of its own.
#[derive(Debug)]
enum Job {
    Write(JoinHandle<Result<DiskWritten, DiskError>>),
    /// The file is opened again after a write that failed.
    Again(JoinHandle<Result<DiskBack, DiskError>>),
}

impl Job {
    fn is_finished(&self) -> bool {
        match self {
            Job::Write(j) => j.is_finished(),
            Job::Again(j) => j.is_finished(),
        }
    }
}

/// How the project's file stands after a write that failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Standing {
    /// Where it was; the journal stays beside it.
    There,
    /// Not where it was, or its drive is away: the journal goes to the settings folder.
    Away,
    /// Another session has it, or changed it. The journal goes to the settings folder, and may never fit the file
    /// again, so closing asks.
    Theirs,
}

impl Standing {
    pub(super) fn of(e: &BindingError) -> Self {
        match e {
            BindingError::Disk(DiskError::HeldSince(_) | DiskError::ChangedAway(_)) => Self::Theirs,
            BindingError::Disk(DiskError::Replaced(_) | DiskError::Away(_) | DiskError::CannotCheck { .. } | DiskError::LockLost(_)) => Self::Away,
            _ => Self::There,
        }
    }
}

#[derive(Debug)]
struct Trouble {
    why: String,
    standing: Standing,
    retry: Instant,
    /// The file was opened again since, and can be written.
    opened: bool,
}

impl Autosave {
    /// The next write waits for no pause in the work and no check.
    pub(super) fn write_at_once(&mut self) {
        self.at_once = true;
    }

    /// Whether the last write of the file failed.
    pub(super) fn failed(&self) -> bool {
        self.trouble.is_some()
    }

    /// The check that made way was of another file.
    pub(super) fn forget_check(&mut self) {
        self.check_again = false;
    }
}

impl Drop for Autosave {
    /// The writer lock is let go after this: no write of this session may still be under way then.
    fn drop(&mut self) {
        match self.job.take() {
            Some(Job::Write(j)) => drop(j.join()),
            Some(Job::Again(j)) => drop(j.join()),
            None => {}
        }
    }
}

/// What a job on its thread came to; one whose thread ended early failed.
fn outcome<T>(job: JoinHandle<Result<T, DiskError>>) -> Result<T, DiskError> {
    job.join().unwrap_or_else(|_| Err(DiskError::BeforeReplacement { error: "the write ended early".into() }))
}

impl Project {
    /// Write the file when it is due, and take the outcome of the write under way. Returns when to call again;
    /// `None` when nothing waits.
    pub(crate) fn autosave(&mut self, pg: &mut Pages<'_>, now: Instant) -> Option<Duration> {
        self.take_history_check(pg);
        self.take_daily_copy(pg);
        self.notice_damage(pg);
        let first = self.tend_first_file(pg, now);
        if self.copying_to().is_some() {
            self.tend_save_as(pg);
            self.journal_tend();
            return Some(LOOK_AGAIN);
        }
        let checking = (self.storage.history_check.running() || self.storage.daily_copy.running()).then_some(LOOK_AGAIN);
        if !self.writes_itself() {
            return first.or(checking);
        }
        self.journal_tend();
        self.say_journal_left(pg);
        if let Some(j) = self.storage.autosave.job.take_if(|j| j.is_finished()) {
            self.take_job(pg, j, now);
            // Opened again, the file is written at once.
            if self.storage.autosave.trouble.as_ref().is_some_and(|t| t.opened) {
                self.start_write(pg, now);
            }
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
            a.held = None;
            if !a.check_again && !self.storage.daily_copy.waits() {
                return checking;
            }
            let quiet = a.changed.unwrap_or(now) + CHECK_AGAIN;
            if now < quiet {
                return Some(quiet.saturating_duration_since(now));
            }
            if std::mem::take(&mut a.check_again) {
                self.start_history_check();
            }
            if self.storage.daily_copy.waits() {
                self.start_daily_copy();
            }
            return Some(LOOK_AGAIN);
        }
        if self.storage.file.taken() {
            // Somebody else's now: Save As is the way on.
            return None;
        }
        let first = *a.first.get_or_insert(now);
        let due = match &a.trouble {
            Some(t) => t.retry,
            None if a.at_once => now,
            None => (a.changed.unwrap_or(now) + IDLE_AFTER).min(first + AT_MOST),
        };
        if now < due {
            return Some(due.saturating_duration_since(now));
        }
        if !self.past_check(now) {
            return checking;
        }
        self.start_write(pg, now);
        Some(LOOK_AGAIN)
    }

    /// Whether a write that is due need not wait for the check of the file's history or the day's copy: neither reads the
    /// file, or it had its time and makes way.
    fn past_check(&mut self, now: Instant) -> bool {
        let a = &mut self.storage.autosave;
        if self.storage.history_check.running() || self.storage.daily_copy.reads_file() {
            if !a.at_once && now < *a.held.get_or_insert(now) + CHECK_HOLDS {
                return false;
            }
            self.make_way_for_write();
        }
        self.storage.autosave.held = None;
        true
    }

    /// Open the file again after a write that failed, on a thread of its own.
    fn start_again(&mut self, pg: &mut Pages<'_>, now: Instant) {
        let Some(again) = self.storage.file.again() else { return };
        match std::thread::Builder::new().name("ecad-save".into()).spawn(move || DiskAgain::open(again)) {
            Ok(j) => self.storage.autosave.job = Some(Job::Again(j)),
            Err(e) => self.write_failed(pg, &format!("the write could not be started: {e}"), Standing::There, now),
        }
    }

    /// Start writing everything the file does not have, unless a write is under way or there is nothing to write. After
    /// a write that failed the file is opened again first, and written by the call after that.
    pub(crate) fn start_write(&mut self, pg: &mut Pages<'_>, now: Instant) {
        self.notice_damage(pg);
        if self.copying_to().is_some() || self.storage.autosave.job.is_some() || !self.writes_itself() || !self.waits_for_file() {
            return;
        }
        self.storage.autosave.at_once = false;
        if self.storage.autosave.trouble.as_ref().is_some_and(|t| !t.opened) {
            return self.start_again(pg, now);
        }
        let save = match self.storage.file.prepare_save(&mut self.ledger) {
            Ok(s) => s,
            Err(BindingError::Disk(DiskError::Save(SaveError::Store(_)))) if self.storage.autosave.trouble.is_none() => {
                // The file does not read: its handle may be dead. Opening it again tells why, and whether it can be written.
                let why = DiskError::LockLost(self.path.clone().unwrap_or_default()).to_string();
                self.storage.autosave.trouble = Some(Trouble { why, standing: Standing::Away, retry: now, opened: false });
                self.journal_away();
                return self.start_again(pg, now);
            }
            Err(e) => return self.write_failed(pg, &e.to_string(), Standing::of(&e), now),
        };
        // What is made from here on waits its own time.
        self.storage.autosave.first = None;
        match std::thread::Builder::new().name("ecad-save".into()).spawn(move || DiskSave::write(save)) {
            Ok(j) => self.storage.autosave.job = Some(Job::Write(j)),
            Err(e) => self.write_failed(pg, &format!("the write could not be started: {e}"), Standing::There, now),
        }
    }

    /// Wait for the write or the Save As under way, if any, and take its outcome: whatever changes the file next starts
    /// from what is in it.
    pub(crate) fn settle_write(&mut self, pg: &mut Pages<'_>) {
        self.settle_own_write(pg);
        self.finish_save_as(pg);
    }

    /// Whether no write of the project's own file is under way; the outcome of one that has ended is taken.
    pub(super) fn write_ended(&mut self, pg: &mut Pages<'_>) -> bool {
        if let Some(j) = self.storage.autosave.job.take_if(|j| j.is_finished()) {
            self.take_job(pg, j, Instant::now());
        }
        self.storage.autosave.job.is_none()
    }

    pub(super) fn settle_own_write(&mut self, pg: &mut Pages<'_>) {
        if let Some(j) = self.storage.autosave.job.take() {
            self.take_job(pg, j, Instant::now());
        }
    }

    fn take_job(&mut self, pg: &mut Pages<'_>, job: Job, now: Instant) {
        let (opened, done) = match job {
            Job::Write(j) => (false, outcome(j).map_err(BindingError::from).and_then(|w| self.storage.file.finish_save(&mut self.ledger, w))),
            Job::Again(j) => (true, self.file_back(outcome(j))),
        };
        match done {
            Ok(()) if opened => {}
            Ok(()) => self.file_written(pg, "autosave"),
            Err(e) => self.write_failed(pg, &e.to_string(), Standing::of(&e), now),
        }
    }

    /// The file was opened again, or could not be.
    fn file_back(&mut self, back: Result<DiskBack, DiskError>) -> Result<(), BindingError> {
        self.storage.file.back(&mut self.ledger, back)?;
        if let Some(t) = self.storage.autosave.trouble.as_mut() {
            t.opened = true;
        }
        self.journal_relock();
        Ok(())
    }

    /// Write the project's own file now, opening it again first when a write of it failed.
    pub(super) fn save_own_file(&mut self) -> Result<(), BindingError> {
        self.make_way_for_write();
        if self.storage.autosave.trouble.is_none() {
            let r = self.storage.file.save(&mut self.ledger);
            if self.storage.file.again().is_none() || r.is_ok() {
                return r;
            }
        }
        if let Some(again) = self.storage.file.again() {
            self.file_back(again.open())?;
        }
        self.storage.file.save(&mut self.ledger)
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

    /// The file could not be written: the journal keeps the changes (in the settings folder when the file does not
    /// stand where it did), it is said once, and tried again.
    pub(super) fn write_failed(&mut self, pg: &mut Pages<'_>, why: &str, standing: Standing, now: Instant) {
        let known = self.storage.autosave.trouble.as_ref().is_some_and(|t| t.why == why);
        self.storage.autosave.trouble = Some(Trouble { why: why.to_string(), standing, retry: now + RETRY_AFTER, opened: false });
        if standing != Standing::There {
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
        if self.storage.save_as.first_under_way() {
            return Saving::Writing;
        }
        if let Some(path) = self.copying_to() {
            return Saving::Copying(path.to_string());
        }
        if self.storage.persistence == Persistence::File && !self.storage.file.bound() {
            return if self.storage.save_as.waits_for_change() && !self.unsaved() { Saving::Unchanged } else { Saving::NoFile };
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
            Saving::Saved | Saving::Writing | Saving::Copying(_) => return Ok(json!({"saved": true, "message": ALL_SAVED})),
            Saving::NotWritten(why) => format!("{why}. Your changes are kept, and ECAD tries again; Save As makes a new file."),
            Saving::ReadOnly if self.display.sample => crate::samples::REFUSAL.into(),
            Saving::ReadOnly => {
                let why = self.storage.file.status().read_only.unwrap_or_default();
                format!("This project is read-only ({why}). Save As saves a copy.")
            }
            Saving::Unchanged => "This project has not been changed yet. Its file is made at the first change.".into(),
            Saving::NoFile => "This project has no file yet. Save As gives it one.".into(),
        };
        Err(EngineError::Other(why))
    }

    /// Put everything in the file now, as closing does. With nothing to write it does nothing, and so without a file, unless the
    /// project gets one at its first change.
    ///
    /// # Errors
    /// The file could not be written; the changes stay in the journal.
    pub(crate) fn write_rest(&mut self, pg: &mut Pages<'_>) -> Result<(), ProjectError> {
        self.settle_write(pg);
        self.first_file_now(pg)?;
        if self.writes_itself() && self.waits_for_file() {
            self.save_to_file(pg, None, false).map_err(|e| ProjectError::refused(e.to_string()))?;
        }
        Ok(())
    }

    /// Start putting everything in the file, as closing does, without waiting for it; [`Project::still_writing`] follows
    /// it. A file that could not be written is tried once more.
    pub(crate) fn start_rest(&mut self, pg: &mut Pages<'_>) {
        self.make_way_for_write();
        self.tend_first_file(pg, Instant::now());
        self.start_write(pg, Instant::now());
    }

    /// Whether what [`Project::start_rest`] began is still under way: the write, one of what was changed meanwhile, or,
    /// when the file cannot be written, the flush of the journal. Waits at most `wait` for it.
    pub(crate) fn still_writing(&mut self, pg: &mut Pages<'_>, wait: Duration) -> bool {
        let until = Instant::now() + wait;
        if self.still_copying(pg, wait) {
            return true;
        }
        loop {
            self.write_ended(pg);
            if self.storage.autosave.trouble.as_ref().is_none_or(|t| t.opened) {
                self.start_write(pg, Instant::now());
            }
            self.journal_tend();
            let waits = self.storage.autosave.job.is_some() || (self.storage.autosave.failed() && self.keeping() == super::journal::Keeping::Coming);
            if !waits || Instant::now() >= until {
                return waits;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// [`Project::write_rest`] at the end of a close: a file that was tried a moment ago and could not be written is not
    /// tried again, since each try may wait for a drive that is away.
    ///
    /// # Errors
    /// The file could not be written, now or a moment ago; the changes stay in the journal.
    pub(crate) fn write_last(&mut self, pg: &mut Pages<'_>) -> Result<(), ProjectError> {
        self.settle_write(pg);
        if let Some((why, _)) = self.first_trouble().filter(|(_, again)| Instant::now() < *again) {
            return Err(ProjectError::refused(why.clone()));
        }
        match &self.storage.autosave.trouble {
            Some(t) if !t.opened && Instant::now() < t.retry => Err(ProjectError::refused(t.why.clone())),
            _ => self.write_rest(pg),
        }
    }

    /// A write that waits for nothing: a check of the file's history and the day's copy let go of the file, and start again later.
    pub(super) fn make_way_for_write(&mut self) {
        if self.storage.history_check.running() {
            self.storage.autosave.check_again = true;
            self.storage.history_check.make_way();
        }
        self.storage.daily_copy.make_way();
    }

    /// Write the step just made and the bytes it brought (a picture, a background drawing) now: the journal holds steps and no
    /// bytes. A write that fails is said and tried again as any other.
    pub(crate) fn write_bytes_now(&mut self, pg: &mut Pages<'_>) {
        let _ = self.write_rest(pg);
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
        match &self.storage.autosave.trouble {
            // The journal has the changes, but the file they follow is somebody else's: the next open cannot use it.
            Some(t) if t.standing == Standing::Theirs => self.unsaved(),
            None if self.writes_itself() => false,
            _ => self.unsaved() && !self.journal_holds(),
        }
    }

    /// What to say when the project is left though the file could not be written, because of `e`.
    pub(crate) fn left_with(&self, e: &ProjectError) -> String {
        let theirs = self.storage.autosave.trouble.as_ref().is_some_and(|t| t.standing == Standing::Theirs);
        match self.journal_path().filter(|_| theirs) {
            Some(p) => format!("{e}. The changes are kept in {}.", p.display()),
            None => format!("{e}. The changes are kept and come back when the project is opened again."),
        }
    }
}
