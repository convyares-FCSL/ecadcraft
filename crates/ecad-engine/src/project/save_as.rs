//! Save As beside the drawing: the new file is made on a thread of its own while work goes on. The rules are in
//! `docs/design/saving.md`, "Save As".
//!
//! # Semantics
//! - **The new file has the project as it was when Save As was asked for**, and takes its name only when it is whole and
//!   on the disk ([`ecad_file::disk::DiskCopy`]). What is changed meanwhile is the new file's too: the project goes on in
//!   it once it is there, and the next write puts those changes in.
//! - **The old file is not written meanwhile**, and never again once the new one is there. A write under way when Save As
//!   is asked for ends first.
//! - **The journal waits in the settings folder.** It names the project, which both files are, and continues a step both
//!   have. So after a crash the changes come back with whichever file is opened, the new one if it was there already. Without a
//!   settings folder it stays beside the old file.
//! - **A copy that fails** changes nothing: the project stays in its file with every change, and the next write goes there.
//! - **A new project's file is made in the same way**: at once ([`Project::make_file`]), beside the drawing for one made from a
//!   template ([`Project::start_file`]), or at its first change
//!   ([`Project::file_at_first_change`]). It takes a name no file has, with a number where need be. Until it is there the journal in the
//!   settings folder has the changes; one that cannot be made is said once and tried again, as a write that failed.
//! - **One at a time.** What must have the file waits for the copy ([`Project::settle_write`]).

use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use ecad_file::binding::{BindingError, Taken, Written};
use ecad_file::disk::{DiskCopied, DiskCopy, DiskError};

use crate::file::ProjectFileError;
use crate::project::autosave::Standing;
use crate::project::*;

/// What Save As says when the new file has no history: the old one is damaged, cannot be read, or is somebody else's.
const WITHOUT_HISTORY: &str = "The new file holds the drawing as it is now, without its earlier history, which could not be copied.";

/// What the event of a file made at a project's first change is recorded for.
pub const NEW_FILE: &str = "newfile";

/// Make ECAD's own folder for new projects when `file` goes there and it is not there yet.
fn make_folder(file: &NewFile) -> Result<(), ProjectFileError> {
    let Some(own) = &file.own_folder else { return Ok(()) };
    crate::file::ensure_default_folder(std::path::Path::new(&file.path), own).map_err(|e| ProjectFileError::Io(format!("{}: {e}", file.path)))
}

/// The Save As of one open project.
#[derive(Debug, Default)]
pub(crate) struct SaveAs {
    asked: Option<Asked>,
    /// How the last one ended, until it is asked for ([`Project::take_save_as`]).
    ended: Option<Result<(), ProjectFileError>>,
    /// The old file is let go of, which can wait for the disk.
    letting_go: Option<JoinHandle<()>>,
    /// The file of a new project that nobody has changed yet.
    first: Option<First>,
}

/// The file a new project gets at its first change.
#[derive(Debug)]
struct First {
    file: NewFile,
    /// Why it could not be made the last time, and when it is tried again.
    failed: Option<(String, Instant)>,
}

/// A new project's file.
#[derive(Debug, Clone)]
pub struct NewFile {
    /// Its path; where a file has that name, it gets a number.
    pub path: String,
    /// ECAD's own folder for new projects, made when it is not there yet. No other folder is.
    pub own_folder: Option<std::path::PathBuf>,
}

/// What a copy is made for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum For {
    /// Save As: the file named, in place of one there.
    SaveAs,
    /// A new project's file.
    New,
    /// A new project's file at its first change.
    FirstChange,
}

#[derive(Debug)]
struct Asked {
    path: String,
    what: For,
    /// `None` while a write of the old file is still under way.
    thread: Option<JoinHandle<Result<DiskCopied, DiskError>>>,
    /// The journal went to the settings folder for it.
    moved_journal: bool,
}

impl SaveAs {
    /// The new file's path, while it is made.
    pub(super) fn under_way(&self) -> Option<&str> {
        self.asked.as_ref().map(|a| a.path.as_str())
    }

    /// Whether what is under way is a new project's file at its first change.
    pub(super) fn first_under_way(&self) -> bool {
        self.asked.as_ref().is_some_and(|a| a.what == For::FirstChange)
    }

    /// Whether the file waits for the project's first change.
    pub(super) fn waits_for_change(&self) -> bool {
        self.first.is_some()
    }

    /// Wait until the old file is let go of.
    fn let_go(&mut self) {
        if let Some(j) = self.letting_go.take() {
            drop(j.join());
        }
    }
}

impl Drop for SaveAs {
    /// The writer lock is let go after this: the old file is not read any more then.
    fn drop(&mut self) {
        if let Some(j) = self.asked.take().and_then(|a| a.thread) {
            drop(j.join());
        }
        self.let_go();
    }
}

impl Project {
    /// Start Save As `path` and go on: [`Project::autosave`] follows it, and [`Project::take_save_as`] says how it ended.
    /// One under way ends first.
    ///
    /// # Errors
    /// The path is refused, or the project is not kept in files; nothing was started.
    pub(crate) fn start_save_as(&mut self, pg: &mut Pages<'_>, path: &str) -> Result<(), ProjectFileError> {
        self.start_copy(pg, path, For::SaveAs)
    }

    /// Start making a new project's file and go on, as [`Project::start_save_as`] does.
    ///
    /// # Errors
    /// As [`Project::start_save_as`], or the folder could not be made.
    pub(crate) fn start_file(&mut self, pg: &mut Pages<'_>, file: &NewFile) -> Result<(), ProjectFileError> {
        make_folder(file)?;
        self.start_copy(pg, &file.path, For::New)
    }

    fn start_copy(&mut self, pg: &mut Pages<'_>, path: &str, what: For) -> Result<(), ProjectFileError> {
        self.finish_save_as(pg);
        self.ask_save_as(path, what)?;
        if self.storage.save_as.asked.is_some() {
            self.journal_for_copy();
        }
        self.tend_save_as(pg);
        Ok(())
    }

    /// Save As `path`, and wait for it.
    ///
    /// # Errors
    /// As [`Project::start_save_as`], or the new file could not be written or not be confirmed.
    pub(super) fn save_as_now(&mut self, pg: &mut Pages<'_>, path: &str) -> Result<(), ProjectFileError> {
        self.copy_now(pg, path, For::SaveAs)
    }

    /// Make a new project's file, and wait for it.
    ///
    /// # Errors
    /// The path is refused, or the file could not be written or not be confirmed.
    pub(crate) fn make_file(&mut self, pg: &mut Pages<'_>, file: &NewFile) -> Result<(), ProjectFileError> {
        make_folder(file)?;
        self.copy_now(pg, &file.path, For::New)
    }

    /// Make the file of a new project at its first change, and none before.
    pub fn file_at_first_change(&mut self, file: NewFile) {
        self.storage.save_as.first = Some(First { file, failed: None });
    }

    /// Start making the file of a new project that has been changed, unless it is under way or failed a moment ago. When to look again.
    pub(super) fn tend_first_file(&mut self, pg: &mut Pages<'_>, now: Instant) -> Option<Duration> {
        if self.storage.save_as.asked.is_some() || !self.unsaved() {
            return None;
        }
        let first = self.storage.save_as.first.as_ref()?;
        if let Some((_, again)) = first.failed.as_ref().filter(|(_, again)| now < *again) {
            return Some(again.saturating_duration_since(now));
        }
        let file = first.file.clone();
        match make_folder(&file).and_then(|()| self.ask_save_as(&file.path, For::FirstChange)) {
            Ok(()) => self.tend_save_as(pg),
            Err(e) => self.first_failed(&e),
        }
        Some(Duration::ZERO)
    }

    /// Make the file of a new project that has been changed now, for what must have it.
    ///
    /// # Errors
    /// It could not be made; the journal has the changes.
    pub(crate) fn first_file_now(&mut self, pg: &mut Pages<'_>) -> Result<(), ProjectError> {
        self.finish_save_as(pg);
        if !self.unsaved() || self.storage.save_as.first.is_none() {
            return Ok(());
        }
        if let Some(f) = self.storage.save_as.first.as_mut().and_then(|f| f.failed.as_mut()) {
            f.1 = Instant::now();
        }
        self.tend_first_file(pg, Instant::now());
        self.finish_save_as(pg);
        self.first_trouble().map_or(Ok(()), |(why, _)| Err(ProjectError::refused(why.clone())))
    }

    /// Why the file of a new project could not be made, and when it is tried again.
    pub(super) fn first_trouble(&self) -> Option<&(String, Instant)> {
        self.storage.save_as.first.as_ref().and_then(|f| f.failed.as_ref())
    }

    /// It is said when the reason is another than the last time.
    fn first_failed(&mut self, e: &ProjectFileError) {
        let Some(first) = self.storage.save_as.first.as_mut() else { return };
        let why = e.to_string();
        let known = first.failed.replace((why.clone(), Instant::now() + super::autosave::RETRY_AFTER)).is_some_and(|(was, _)| was == why);
        if !known {
            self.events.record(EventKind::SaveFailed, Some(NEW_FILE), self.ledger.head(), None, why);
        }
    }

    fn copy_now(&mut self, pg: &mut Pages<'_>, path: &str, what: For) -> Result<(), ProjectFileError> {
        self.settle_write(pg);
        // Nothing can be changed meanwhile, so the journal stays where it is.
        if let Err(e) = self.ask_save_as(path, what) {
            self.events.record(EventKind::SaveFailed, Some("saveas"), self.ledger.head(), None, e.to_string());
            return Err(e);
        }
        self.finish_save_as(pg);
        self.storage.save_as.let_go();
        self.journal_flush();
        self.say_journal_left(pg);
        self.take_save_as().unwrap_or(Ok(()))
    }

    fn ask_save_as(&mut self, path: &str, what: For) -> Result<(), ProjectFileError> {
        if self.storage.persistence != Persistence::File {
            return Err(ProjectFileError::Other(SAVE_UNAVAILABLE.into()));
        }
        // The copy would keep the sample's ID, and be taken for it.
        if self.display.sample {
            return Err(ProjectFileError::ReadOnly(crate::samples::REFUSAL.into()));
        }
        let path = crate::file::normalize(path)?;
        self.storage.save_as.let_go();
        self.storage.save_as.ended = None;
        self.storage.save_as.asked = Some(Asked { path, what, thread: None, moved_journal: false });
        Ok(())
    }

    /// Start the copy once no write of the old file is under way, and take it when it is done. Called often.
    pub(super) fn tend_save_as(&mut self, pg: &mut Pages<'_>) {
        if self.storage.save_as.asked.as_ref().is_some_and(|a| a.thread.is_none()) {
            if !self.write_ended(pg) {
                return;
            }
            // Both only read, but the copy is what is waited for.
            self.make_way_for_write();
            let Some(asked) = self.storage.save_as.asked.as_mut() else { return };
            let copy = self.storage.file.copy_as(&asked.path, self.id, &self.ledger, &writer(), now_ms());
            let copy = if asked.what == For::SaveAs { copy } else { copy.in_free_name() };
            match std::thread::Builder::new().name("ecad-save-as".into()).spawn(move || DiskCopy::write(copy)) {
                Ok(j) => asked.thread = Some(j),
                Err(e) => self.copy_ended(pg, Err(DiskError::BeforeReplacement { error: format!("the copy could not be started: {e}") })),
            }
            return;
        }
        if self.storage.save_as.asked.as_ref().and_then(|a| a.thread.as_ref()).is_some_and(JoinHandle::is_finished) {
            self.finish_save_as(pg);
        }
    }

    /// Wait for the Save As under way, if any, and go on in the new file.
    pub(super) fn finish_save_as(&mut self, pg: &mut Pages<'_>) {
        if self.storage.save_as.asked.as_ref().is_some_and(|a| a.thread.is_none()) {
            self.settle_own_write(pg);
            self.tend_save_as(pg);
        }
        let Some(thread) = self.storage.save_as.asked.as_mut().and_then(|a| a.thread.take()) else { return };
        let done = thread.join().unwrap_or_else(|_| Err(DiskError::BeforeReplacement { error: "the copy ended early".into() }));
        self.copy_ended(pg, done);
    }

    fn copy_ended(&mut self, pg: &mut Pages<'_>, done: Result<DiskCopied, DiskError>) {
        let Some(asked) = self.storage.save_as.asked.take() else { return };
        let ended = done.map_err(BindingError::from).map_err(ProjectFileError::from).and_then(|copied| self.go_on_in(pg, asked.what, copied));
        if asked.what == For::FirstChange {
            // Nobody asked for it, so nobody waits for how it ended.
            if let Err(e) = &ended {
                self.first_failed(e);
            }
            self.sync_saved(pg);
            return;
        }
        if let Err(e) = &ended {
            // Nothing changed hands: the journal goes back beside the file the project is in.
            if asked.moved_journal && self.path.as_deref() != Some(asked.path.as_str()) {
                self.journal_back();
            }
            self.events.record(EventKind::SaveFailed, Some("saveas"), self.ledger.head(), None, e.to_string());
        }
        self.sync_saved(pg);
        self.storage.save_as.ended = Some(ended);
    }

    /// The new file is whole and in its place: the project goes on in it.
    fn go_on_in(&mut self, pg: &mut Pages<'_>, what: For, copied: DiskCopied) -> Result<(), ProjectFileError> {
        let path = copied.path().display().to_string();
        self.storage.history_check.stop();
        self.storage.daily_copy.stop();
        self.storage.autosave.forget_check();
        let Taken { written, history_lost, before } = self.storage.file.take_copy(&mut self.ledger, copied)?;
        if before.is_some() {
            self.storage.save_as.letting_go = std::thread::Builder::new().name("ecad-let-go".into()).spawn(move || drop(before)).ok();
        }
        self.storage.save_as.first = None;
        self.bind(pg, &path);
        if history_lost {
            // The new file's history is one step: undo and every view start from it.
            pg.echo(WITHOUT_HISTORY.to_string());
            self.adopt_branch(pg, self.ledger.clone(), Default::default()).map_err(|e| ProjectFileError::Other(e.to_string()))?;
        }
        self.journal_follows_file();
        match written {
            Written::Confirmed => {
                self.file_written(pg, if what == For::FirstChange { NEW_FILE } else { "saveas" });
                Ok(())
            }
            Written::Unconfirmed(why) => {
                // The next write confirms it; until then it is not in the file for certain.
                self.write_failed(pg, &why, Standing::There, Instant::now());
                Err(ProjectFileError::Unconfirmed(why))
            }
        }
    }

    /// How the last Save As ended, once: `None` when there was none, or it is still under way.
    pub(crate) fn take_save_as(&mut self) -> Option<Result<(), ProjectFileError>> {
        self.storage.save_as.ended.take()
    }

    /// The file a Save As is making now.
    pub fn copying_to(&self) -> Option<&str> {
        self.storage.save_as.under_way()
    }

    /// Whether a Save As is still under way, after at most `wait`.
    pub(crate) fn still_copying(&mut self, pg: &mut Pages<'_>, wait: Duration) -> bool {
        let until = Instant::now() + wait;
        loop {
            self.tend_save_as(pg);
            let waits = self.storage.save_as.asked.is_some();
            if !waits || Instant::now() >= until {
                return waits;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// The journal takes what is changed while the file is copied where either file finds it.
    fn journal_for_copy(&mut self) {
        let moved = self.journal_away();
        if let Some(a) = self.storage.save_as.asked.as_mut() {
            a.moved_journal = moved;
        }
    }
}
