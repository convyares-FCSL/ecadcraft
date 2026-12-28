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

/// The Save As of one open project.
#[derive(Debug, Default)]
pub(crate) struct SaveAs {
    asked: Option<Asked>,
    /// How the last one ended, until it is asked for ([`Project::take_save_as`]).
    ended: Option<Result<(), ProjectFileError>>,
    /// The old file is let go of, which can wait for the disk.
    letting_go: Option<JoinHandle<()>>,
}

#[derive(Debug)]
struct Asked {
    path: String,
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
        self.finish_save_as(pg);
        self.ask_save_as(path)?;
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
        self.settle_write(pg);
        // Nothing can be changed meanwhile, so the journal stays where it is.
        if let Err(e) = self.ask_save_as(path) {
            self.events.record(EventKind::SaveFailed, Some("saveas"), self.ledger.head(), None, e.to_string());
            return Err(e);
        }
        self.finish_save_as(pg);
        self.storage.save_as.let_go();
        self.journal_flush();
        self.say_journal_left(pg);
        self.take_save_as().unwrap_or(Ok(()))
    }

    fn ask_save_as(&mut self, path: &str) -> Result<(), ProjectFileError> {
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
        self.storage.save_as.asked = Some(Asked { path, thread: None, moved_journal: false });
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
        let ended = done.map_err(BindingError::from).map_err(ProjectFileError::from).and_then(|copied| self.go_on_in(pg, &asked.path, copied));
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
    fn go_on_in(&mut self, pg: &mut Pages<'_>, path: &str, copied: DiskCopied) -> Result<(), ProjectFileError> {
        self.storage.history_check.stop();
        self.storage.daily_copy.stop();
        self.storage.autosave.forget_check();
        let Taken { written, history_lost, before } = self.storage.file.take_copy(&mut self.ledger, copied)?;
        if before.is_some() {
            self.storage.save_as.letting_go = std::thread::Builder::new().name("ecad-let-go".into()).spawn(move || drop(before)).ok();
        }
        self.bind(pg, path);
        if history_lost {
            // The new file's history is one step: undo and every view start from it.
            pg.echo(WITHOUT_HISTORY.to_string());
            self.adopt_branch(pg, self.ledger.clone(), Default::default()).map_err(|e| ProjectFileError::Other(e.to_string()))?;
        }
        self.journal_follows_file();
        match written {
            Written::Confirmed => {
                self.file_written(pg, "saveas");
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
