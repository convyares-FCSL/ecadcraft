//! Today's copy of an opened project's file ([`crate::copies`]), made beside the open project.
//!
//! # Semantics
//! - It is asked for once the project is open and runs on the background pool: neither opening nor drawing waits.
//! - The file cannot be read and written at once, so a write that is due waits for the copying only so long, then the copy
//!   makes way and is made later ([`super::autosave`]). The check of the copy reads the copy alone and holds up nothing.
//! - A copy that cannot be made is said once at the command line, and stops nothing.
//! - Only a file this session may write is copied: another session that has it makes the day's copy itself, and a damaged
//!   file never takes the place of a sound copy.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use crate::background::{At, Jobs};
use crate::copies::{Daily, DailyError, Outcome};
use crate::project::*;

/// The day's copy: what was asked for until it is made, and the job making it.
#[derive(Debug, Default)]
pub(crate) struct Copying {
    wanted: Option<Daily>,
    job: Option<Job>,
}

#[derive(Debug)]
struct Job {
    jobs: Jobs<Result<Outcome, DailyError>>,
    turn: Arc<Turn>,
}

/// Shared with the job: whether to stop, whether it has let go of the file, and a lock it holds while it reads it.
#[derive(Debug, Default)]
struct Turn {
    stop: AtomicBool,
    let_go: AtomicBool,
    has_file: Mutex<()>,
}

impl Copying {
    /// Whether it still reads the project's file, or is about to.
    pub(super) fn reads_file(&self) -> bool {
        self.job.as_ref().is_some_and(|j| !j.turn.let_go.load(Ordering::Acquire))
    }

    /// Whether its outcome is still to come.
    pub(super) fn running(&self) -> bool {
        self.job.is_some()
    }

    /// Whether it was asked for and made way for a write.
    pub(super) fn waits(&self) -> bool {
        self.wanted.is_some() && self.job.is_none()
    }

    /// Stop reading the file, without waiting: the write waits for it on a thread of its own.
    pub(super) fn make_way(&mut self) {
        if self.reads_file()
            && let Some(Job { turn, .. }) = self.job.take()
        {
            turn.stop.store(true, Ordering::Relaxed);
        }
    }

    /// Stop it for good, once it has let go of the file: at most the row it is at. A copy that is being checked goes on.
    pub(super) fn stop(&mut self) {
        self.wanted = None;
        if let Some(Job { turn, .. }) = self.job.take() {
            turn.stop.store(true, Ordering::Relaxed);
            drop(turn.has_file.lock().unwrap_or_else(PoisonError::into_inner));
        }
    }
}

impl Drop for Copying {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Project {
    /// Ask for the day's copy of the file.
    pub(crate) fn want_daily_copy(&mut self, daily: Daily) {
        self.storage.daily_copy.stop();
        let damaged = self.storage.open_report.as_ref().is_some_and(|r| r.damage.is_some());
        if self.storage.file.writable() && !damaged {
            self.storage.daily_copy.wanted = Some(daily);
            self.start_daily_copy();
        }
    }

    /// Start the copy asked for.
    pub(super) fn start_daily_copy(&mut self) {
        let (Some(daily), Some(from), Some(path)) = (self.storage.daily_copy.wanted.clone(), self.storage.file.file_copy(), self.path.clone()) else {
            return;
        };
        let mut job = Job { jobs: Jobs::default(), turn: Arc::default() };
        let turn = job.turn.clone();
        job.jobs.spawn(At { project: self.id, head: 0 }, move || {
            let mut held = Some(turn.has_file.lock().unwrap_or_else(PoisonError::into_inner));
            let stop = || turn.stop.load(Ordering::Relaxed);
            let mut let_go = || {
                turn.let_go.store(true, Ordering::Release);
                held = None;
            };
            let made =
                if stop() { Ok(Outcome::Stopped) } else { crate::copies::make(&daily, std::path::Path::new(&path), &from, &stop, &mut let_go) };
            let_go();
            made
        });
        self.storage.daily_copy.job = Some(job);
    }

    /// Take the outcome when it is there, and say why a copy could not be made.
    pub(crate) fn take_daily_copy(&mut self, pg: &mut Pages<'_>) {
        let c = &mut self.storage.daily_copy;
        let Some(done) = c.job.as_mut().and_then(|j| j.jobs.take_any().pop()) else { return };
        c.job = None;
        let made = done.1.unwrap_or_else(|e| Err(DailyError::Job(e)));
        if matches!(made, Ok(Outcome::Stopped)) {
            return;
        }
        c.wanted = None;
        if let Err(why) = made {
            pg.echo(format!("{NOT_COPIED} {why}"));
        }
    }

    /// Wait for the copy, at most `timeout`, and take its outcome.
    pub(crate) fn settle_daily_copy(&mut self, pg: &mut Pages<'_>, timeout: Duration) {
        if let Some(job) = &mut self.storage.daily_copy.job {
            job.jobs.wait(timeout);
            self.take_daily_copy(pg);
        }
    }
}

/// What is said, before the reason, when the day's copy cannot be made.
const NOT_COPIED: &str = "Today's copy of the project could not be made; the project itself is not affected.";
