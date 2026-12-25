//! The check of an opened file's history, beside the open project: opening reads the latest snapshot and what came
//! after it, and this asks whether the steps before give that snapshot ([`ecad_file::project::HistoryCheck`]).
//!
//! # Semantics
//! - It runs on the background pool from the moment the project is open, and holds up neither opening nor drawing.
//! - A damaged history makes the project read-only, as damage found while opening does, and it is said once at the
//!   command line. The file is left as it is.
//! - A write that is due waits for it only so long, then it makes way and starts again later ([`super::autosave`]).
//! - The answer is about the file as it was opened, so edits made meanwhile do not make it stale. Another branch or
//!   another file does: the check is stopped.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use ecad_file::Damage;

use crate::background::{At, Jobs};
use crate::project::*;

/// The check under way, if any.
#[derive(Debug, Default)]
pub(crate) struct Running(Option<Job>);

#[derive(Debug)]
struct Job {
    at: At,
    jobs: Jobs<Option<Damage>>,
    turn: Arc<Turn>,
}

/// Shared with the job: whether to stop, and a lock it holds while it has the file.
#[derive(Debug, Default)]
struct Turn {
    stop: AtomicBool,
    has_file: Mutex<()>,
}

impl Running {
    /// Whether its answer is still to come.
    pub(super) fn running(&self) -> bool {
        self.0.is_some()
    }

    /// Stop it without waiting: a write is due, and waits for the file on a thread of its own.
    pub(super) fn make_way(&mut self) {
        if let Some(Job { turn, .. }) = self.0.take() {
            turn.stop.store(true, Ordering::Relaxed);
        }
    }

    /// Stop it and wait until it has let go of the file: at most the step it is at.
    pub(super) fn stop(&mut self) {
        if let Some(Job { turn, .. }) = self.0.take() {
            turn.stop.store(true, Ordering::Relaxed);
            drop(turn.has_file.lock().unwrap_or_else(PoisonError::into_inner));
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Project {
    /// Check the history of the branch shown, in place of any check under way.
    pub(crate) fn start_history_check(&mut self) {
        self.storage.history_check.stop();
        let damaged = self.storage.open_report.as_ref().is_some_and(|r| r.damage.is_some());
        let Some(check) = self.storage.file.history_check().filter(|_| !damaged) else { return };
        let mut job = Job { at: At { project: self.id, head: self.ledger.head() }, jobs: Jobs::default(), turn: Arc::default() };
        let turn = job.turn.clone();
        job.jobs.spawn(job.at, move || {
            let _held = turn.has_file.lock().unwrap_or_else(PoisonError::into_inner);
            let stop = || turn.stop.load(Ordering::Relaxed);
            if stop() { None } else { check.run(&stop) }
        });
        self.storage.history_check.0 = Some(job);
    }

    /// Take the check's answer when it is there: a damaged history makes the project read-only.
    pub(crate) fn take_history_check(&mut self, pg: &mut Pages<'_>) {
        let Some(job) = &mut self.storage.history_check.0 else { return };
        // A check that stopped with an internal error found nothing out: what the storage engine cannot read is
        // caught where it is read, and comes back as damage.
        let Some(found) = job.jobs.take(job.at).pop() else { return };
        self.storage.history_check.0 = None;
        let Ok(Some(damage)) = found else { return };
        self.storage.file.refuse_damaged_history();
        pg.echo(HISTORY_DAMAGED.to_string());
        if let Some(r) = self.storage.open_report.as_mut() {
            r.damage.get_or_insert(damage);
        }
        self.sync_saved(pg);
    }

    /// A read or a write met a damaged page of the file since it was opened: the project is read-only from here on.
    pub(super) fn notice_damage(&mut self, pg: &mut Pages<'_>) {
        if self.storage.file.refuse_if_stopped() {
            pg.echo(FILE_DAMAGED.to_string());
            self.sync_saved(pg);
        }
    }

    /// Wait for the check's answer, at most `timeout`, and take it.
    pub(crate) fn settle_history_check(&mut self, pg: &mut Pages<'_>, timeout: Duration) {
        if let Some(job) = &mut self.storage.history_check.0 {
            job.jobs.wait(timeout);
            self.take_history_check(pg);
        }
    }
}

/// What is said when the file turns out to be damaged while the project is open.
const FILE_DAMAGED: &str =
    "The file is damaged, so the project is now read-only and the file is kept as it is: Save As makes a sound new file from it.";

/// What is said when the history of an opened file is damaged.
const HISTORY_DAMAGED: &str = "The file is damaged (its history does not lead to the drawing it holds), so the project is now read-only and the file is kept as it is: Save As makes a sound copy, with as much of the history as can be proved.";
