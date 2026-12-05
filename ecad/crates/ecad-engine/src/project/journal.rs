//! The recovery journal of an open project ([`ecad_file::journal`]): the thread that writes it, what
//! commits and saves send it, and the offer to recover a journal found on open.
//!
//! # Semantics
//! - **Off the commit path.** After each commit the project sends copies of the new transactions
//!   over a channel ([`Project::journal_sync`], called where every commit ends). One thread per
//!   open project encodes and appends them when [`BATCH_AFTER`] has passed since the first one not
//!   written, or [`BATCH_SIZE`] are waiting, whichever comes first. A crash loses at most that.
//! - **Save.** A confirmed save sends the new base through the same channel
//!   ([`Project::journal_rebase`]): the thread deletes the journal and drops what the save wrote; a
//!   commit after the save follows the new base in the channel, so it is neither lost nor written
//!   twice.
//! - **Close.** Closing the project deletes its journal: either it was saved, or the person chose
//!   not to save. A project dropped without closing (the session ended) keeps it, with whatever
//!   was sent written first.
//! - **Open.** A journal found beside the file is checked against it before anything is applied
//!   ([`Project::check_journal`]). Its valid prefix is offered ([`Offer`]); until the person
//!   recovers or discards it, nothing else can be changed and the journal is left as it is. A
//!   journal that cannot be used is renamed with [`ecad_file::journal::REFUSED`] and the open says
//!   why. Edits, undo, Save As and branch actions are refused while an offer waits
//!   ([`RECOVERY_FIRST`]). A journal that cannot be read now is left as it is for the next open.
//! - **Failures** to write are said once ([`EventKind::JournalFailed`]); editing goes on. A failed
//!   write is tried again after what was confirmed; a full journal, or a transaction that does not
//!   encode, keeps what it holds and takes nothing more until the next save. Nothing written is
//!   ever emptied by a retry.
//!
//! Excludes: the Recover / Discard dialog (ecad-app).

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ecad_file::journal::{self, Header, JournalError, Recoverable, Writer};
use ecad_model::Transaction;
use ecad_store::disk::{self, LockAttempt, WriterLock};

use cadcraft_engine::{CommandSpec, Session};
use ecad_electrical::CmdError;
use ecad_electrical::commands::request::{Reply, Request};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ProjectError;
use crate::commands::in_any_page;
use crate::commands::input::{Command, Typed, typed};
use crate::project::*;

/// Longest a transaction waits before it is written to the journal.
pub const BATCH_AFTER: Duration = Duration::from_secs(2);
/// Transactions waiting that are written at once, without waiting for [`BATCH_AFTER`].
pub const BATCH_SIZE: usize = 20;

/// Where a journal is written and what it continues.
#[derive(Debug, Clone)]
struct Target {
    path: PathBuf,
    header: Header,
    /// A project with no file yet: the journal is in the settings folder, under a lock of its own.
    untitled: bool,
}

/// What a project sends its journal thread, in order.
enum Msg {
    /// Transactions committed after the last ones sent.
    Txs(Vec<Transaction>),
    /// The journal now continues the target (after a save, a branch switch or a recovery), or there
    /// is none: the old journal is deleted.
    Rebase(Option<Target>),
    /// The lock this session already holds on an untitled journal it recovered.
    Hold(WriterLock),
    /// Go on writing a recovered journal.
    Resume(Writer),
    /// Hold at most this many transactions per journal (a test of a full journal).
    Limit(u64),
    /// Write what waits now, then answer.
    Flush(Sender<()>),
    /// The project was closed: delete the journal and stop.
    Close,
}

/// A project's link to its journal thread.
#[derive(Debug, Default)]
pub struct Link {
    tx: Option<Sender<Msg>>,
    thread: Option<std::thread::JoinHandle<()>>,
    /// The last transaction sent (or the base).
    sent: u64,
    /// Whether a journal target was set (the thread knows where to write).
    started: bool,
    /// The journal beside the file could not be read on open: it is left as it is for the next
    /// open, and this session writes none.
    held: bool,
    /// The last write failure, set by the thread.
    failure: Arc<Mutex<Option<String>>>,
    /// The failure said last, so each is said once.
    said: Option<String>,
}

impl std::fmt::Debug for Msg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Msg::Txs(_) => "Txs",
            Msg::Rebase(_) => "Rebase",
            Msg::Hold(_) => "Hold",
            Msg::Resume(_) => "Resume",
            Msg::Limit(_) => "Limit",
            Msg::Flush(_) => "Flush",
            Msg::Close => "Close",
        })
    }
}

impl Link {
    fn send(&mut self, m: Msg) {
        if self.tx.is_none() {
            let (tx, rx) = channel();
            let failure = self.failure.clone();
            match std::thread::Builder::new().name("ecad-journal".into()).spawn(move || run(&rx, &failure)) {
                Ok(h) => {
                    self.thread = Some(h);
                    self.tx = Some(tx);
                }
                Err(e) => {
                    if let Ok(mut f) = self.failure.lock() {
                        *f = Some(format!("the journal thread could not be started: {e}"));
                    }
                    return;
                }
            }
        }
        if let Some(tx) = &self.tx {
            let _ = tx.send(m);
        }
    }

    /// Wait until everything sent is written (tests, and before a recovery is reported).
    pub fn flush(&mut self) {
        let Some(tx) = &self.tx else { return };
        let (done, wait) = channel();
        if tx.send(Msg::Flush(done)).is_ok() {
            let _ = wait.recv();
        }
    }

    fn close(&mut self) {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(Msg::Close);
        }
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
        self.started = false;
    }
}

impl Drop for Link {
    /// The session ended without closing the project: what was sent is written, the journal stays.
    fn drop(&mut self) {
        self.tx = None;
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
    }
}

/// The thread's state.
struct Thread {
    target: Option<Target>,
    /// The lock on the target's journal when it is untitled.
    lock: Option<WriterLock>,
    /// Transactions sent and not written yet.
    waiting: Vec<Transaction>,
    writer: Option<Writer>,
    /// A write failed: the writer opens the journal again after what was confirmed before writing.
    reopen: bool,
    /// A batch was refused (full, or a transaction that does not encode): nothing more is written
    /// until the next save, and what is written stays.
    stopped: bool,
    limit: Option<u64>,
    first_waiting: Option<Instant>,
}

fn run(rx: &Receiver<Msg>, failure: &Arc<Mutex<Option<String>>>) {
    let mut t =
        Thread { target: None, lock: None, waiting: Vec::new(), writer: None, reopen: false, stopped: false, limit: None, first_waiting: None };
    loop {
        let msg = match t.first_waiting {
            Some(first) => match rx.recv_timeout((first + BATCH_AFTER).saturating_duration_since(Instant::now())) {
                Ok(m) => Some(m),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => {
                    t.write(failure);
                    return;
                }
            },
            None => match rx.recv() {
                Ok(m) => Some(m),
                Err(_) => return,
            },
        };
        match msg {
            None => t.write(failure),
            Some(Msg::Txs(v)) => {
                if t.stopped {
                    continue;
                }
                t.waiting.extend(v);
                t.first_waiting.get_or_insert_with(Instant::now);
                if t.waiting.len() >= BATCH_SIZE {
                    t.write(failure);
                }
            }
            Some(Msg::Rebase(target)) => t.rebase(target, failure),
            Some(Msg::Hold(lock)) => release_untitled_lock(t.lock.replace(lock)),
            Some(Msg::Resume(mut w)) => {
                if let Some(n) = t.limit {
                    w.limit(n);
                }
                t.waiting.retain(|x| x.seq > w.head());
                t.writer = Some(w);
            }
            Some(Msg::Limit(n)) => {
                t.limit = Some(n);
                if let Some(w) = t.writer.as_mut() {
                    w.limit(n);
                }
            }
            Some(Msg::Flush(done)) => {
                t.write(failure);
                let _ = done.send(());
            }
            Some(Msg::Close) => {
                t.writer = None;
                if let Some(old) = t.target.take() {
                    note(failure, journal::remove(&old.path).err().map(|e| format!("the journal {} could not be deleted: {e}", old.path.display())));
                }
                release_untitled_lock(t.lock.take());
                return;
            }
        }
    }
}

fn note(failure: &Arc<Mutex<Option<String>>>, what: Option<String>) {
    if let (Some(w), Ok(mut f)) = (what, failure.lock()) {
        *f = Some(w);
    }
}

impl Thread {
    /// The journal continues `target` now: the old journal is deleted (then its lock let go), and
    /// what the save wrote is dropped.
    fn rebase(&mut self, target: Option<Target>, failure: &Arc<Mutex<Option<String>>>) {
        self.writer = None;
        self.reopen = false;
        self.stopped = false;
        if let Ok(mut f) = failure.lock() {
            *f = None;
        }
        if let Some(old) = self.target.take() {
            note(failure, journal::remove(&old.path).err().map(|e| format!("the old journal {} could not be deleted: {e}", old.path.display())));
        }
        let keep_lock = |l: &WriterLock| target.as_ref().is_some_and(|t| t.untitled && l.path() == disk::lock_path(&t.path));
        if !self.lock.as_ref().is_some_and(keep_lock) {
            release_untitled_lock(self.lock.take());
        }
        match &target {
            Some(t) => self.waiting.retain(|x| x.seq > t.header.base_seq),
            None => self.waiting.clear(),
        }
        if let Some(t) = target.as_ref().filter(|t| t.untitled && self.lock.is_none()) {
            let folder = disk::parent_dir(&t.path);
            match disk::create_dir_all(&folder).and_then(|()| WriterLock::try_acquire(&t.path, &writer())) {
                Ok(LockAttempt::Acquired { lock, .. }) => self.lock = Some(lock),
                Ok(_) => self.stop(failure, format!("another ECAD session holds the journal {}", t.path.display())),
                Err(e) => self.stop(failure, format!("the journal {} could not be locked: {e}", t.path.display())),
            }
        }
        self.target = target;
        self.first_waiting = (!self.waiting.is_empty()).then(Instant::now);
    }

    /// Write nothing more until the next save; what is written stays.
    fn stop(&mut self, failure: &Arc<Mutex<Option<String>>>, why: String) {
        self.stopped = true;
        self.waiting.clear();
        self.first_waiting = None;
        note(failure, Some(why));
    }

    fn write(&mut self, failure: &Arc<Mutex<Option<String>>>) {
        if self.waiting.is_empty() || self.stopped {
            self.first_waiting = None;
            return;
        }
        let Some(t) = &self.target else {
            self.waiting.clear();
            self.first_waiting = None;
            return;
        };
        if self.writer.is_none() {
            // Nothing of this journal was written yet: creating it loses nothing.
            match Writer::create(&t.path, &t.header) {
                Ok(mut w) => {
                    if let Some(n) = self.limit {
                        w.limit(n);
                    }
                    self.writer = Some(w);
                }
                Err(e) => return self.retry(failure, e.to_string()),
            }
        }
        let Some(w) = self.writer.as_mut() else { return };
        if self.reopen {
            match w.reopen() {
                Ok(()) => self.reopen = false,
                Err(e) => return self.retry(failure, e.to_string()),
            }
        }
        match w.append(&self.waiting) {
            Ok(_) => {
                let head = w.head();
                self.waiting.retain(|x| x.seq > head);
                self.first_waiting = None;
                if let Ok(mut f) = failure.lock() {
                    *f = None;
                }
            }
            Err(JournalError::Io(e)) => {
                // How much reached the file is unknown: the next try reopens after what was confirmed.
                self.reopen = true;
                self.retry(failure, JournalError::Io(e).to_string());
            }
            Err(e) => self.stop(failure, e.to_string()),
        }
    }

    /// Try again after [`BATCH_AFTER`].
    fn retry(&mut self, failure: &Arc<Mutex<Option<String>>>, why: String) {
        self.first_waiting = Some(Instant::now());
        note(failure, Some(why));
    }
}

/// Unsaved work found on open: the valid prefix of a journal left by a session that ended without
/// saving.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    /// The journal it was read from.
    pub path: PathBuf,
    /// What was read: the transactions and where writing resumes.
    pub found: Recoverable,
}

impl Offer {
    /// How many changes can be recovered.
    pub fn count(&self) -> usize {
        self.found.txs.len()
    }

    /// The label of the last change.
    pub fn last_label(&self) -> Option<&str> {
        self.found.txs.last().map(|t| t.label.as_str())
    }

    /// The offer in words, as opening reports it.
    pub fn describe(&self) -> String {
        let n = self.count();
        let mut s = format!(
            "This project has unsaved work from a session that ended without saving: {n} change{}{}. \
             Recover it (recoverjournal) or discard it (discardjournal); nothing else can be changed until then.",
            if n == 1 { "" } else { "s" },
            self.last_label().map(|l| format!(", the last: {l}")).unwrap_or_default()
        );
        if let Some(cut) = &self.found.cut {
            s.push_str(&format!(" Only the changes before the damage can be recovered ({cut})."));
        }
        s
    }
}

/// What opening found of a journal.
#[derive(Debug)]
pub(crate) enum Found {
    None,
    Offer(Box<Offer>),
    /// A line for the open summary (a journal set aside or removed).
    Said(String),
    /// A line for the open summary: the journal could not be read now and is left as it is, to be
    /// offered on the next open.
    Held(String),
}

/// The refusal while an offer waits.
pub const RECOVERY_FIRST: &str = "Recover or discard the unsaved work from the last session first (recoverjournal or discardjournal).";

/// What `recoverjournal` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recovered {
    /// Changes recovered.
    pub recovered: usize,
    /// Changes the ledger refused (the first refused and those after it), with why.
    pub refused: Option<(usize, String)>,
}

/// Check the journal at `path` against the file's head: an offer, a line for the open summary, or
/// nothing. A journal that cannot be used is renamed aside; one whose work is all saved is deleted;
/// one that cannot be read now is left as it is.
pub(crate) fn check_journal(path: &Path, head: &journal::FileHead) -> Found {
    match journal::read(path, head) {
        Ok(None) => Found::None,
        Ok(Some(found)) if !found.txs.is_empty() => Found::Offer(Box::new(Offer { path: path.to_path_buf(), found })),
        Ok(Some(found)) => match found.cut {
            None => match journal::remove(path) {
                Ok(()) => Found::None,
                Err(e) => Found::Said(format!("A recovery journal whose work is all saved could not be deleted ({}: {e}).", path.display())),
            },
            Some(cut) => set_aside_said(path, &cut),
        },
        Err(e @ JournalError::Io(_)) => Found::Held(journal::left_unread(path, &e)),
        Err(e) => set_aside_said(path, &e.to_string()),
    }
}

fn set_aside_said(path: &Path, why: &str) -> Found {
    match journal::set_aside(path, journal::REFUSED) {
        Ok(to) => Found::Said(format!("A recovery journal was found but cannot be used ({why}); it was kept as {}.", to.display())),
        Err(e) => Found::Said(format!("A recovery journal was found but cannot be used ({why}), and could not be renamed ({e}).")),
    }
}

impl Project {
    /// Where this project's journal is now, and what it continues: beside the bound file (when this
    /// session may write it), or in the settings folder for a project with no file yet. `None` with
    /// no persistence on disk, a read-only file, no settings folder, or a journal left unread on
    /// open.
    fn journal_target(&self) -> Option<Target> {
        if self.storage.persistence != Persistence::File || self.faults.no_journal || self.storage.journal.held {
            return None;
        }
        if self.storage.file.bound() {
            let path = self.storage.file.journal_path()?;
            let h = self.storage.file.journal_head()?;
            Some(Target { path, header: Header { project: h.project, branch: h.branch, base_seq: h.seq, base_chain: h.chain }, untitled: false })
        } else {
            let dir = self.display.view_settings.dir()?;
            Some(Target { path: journal::untitled(dir, self.id), header: Header::untitled(self.id), untitled: true })
        }
    }

    /// Tell the thread the journal's new target (after the test cap, when one is set).
    fn journal_retarget(&mut self, target: Option<Target>) {
        if let Some(n) = self.faults.journal_limit
            && target.is_some()
        {
            self.storage.journal.send(Msg::Limit(n));
        }
        self.storage.journal.send(Msg::Rebase(target));
    }

    /// Send the transactions committed since the last ones sent to the journal thread. Called where
    /// every commit ends; nothing is encoded or written here.
    pub(crate) fn journal_sync(&mut self) {
        if self.storage.recovery.is_some() {
            return;
        }
        if !self.storage.journal.started {
            let Some(target) = self.journal_target() else { return };
            self.storage.journal.sent = target.header.base_seq;
            self.storage.journal.started = true;
            self.journal_retarget(Some(target));
        }
        let head = self.ledger.head();
        if head < self.storage.journal.sent {
            // The ledger was replaced (another branch shown): the journal starts again.
            self.journal_rebase();
            return;
        }
        if head > self.storage.journal.sent {
            let from = self.storage.journal.sent;
            let txs: Vec<Transaction> = (from + 1..=head).filter_map(|s| self.ledger.transaction(s).cloned()).collect();
            self.storage.journal.sent = head;
            self.storage.journal.send(Msg::Txs(txs));
        }
        self.say_journal_failure();
    }

    /// The journal continues the project as it is saved now (after a confirmed save, a branch
    /// switch or a discarded offer): the old journal is deleted and later commits start a new one.
    pub(crate) fn journal_rebase(&mut self) {
        if self.storage.recovery.is_some() {
            return;
        }
        let target = self.journal_target();
        match &target {
            Some(t) => {
                self.storage.journal.sent = t.header.base_seq;
                self.storage.journal.started = true;
            }
            None => self.storage.journal.started = false,
        }
        if target.is_some() || self.storage.journal.tx.is_some() {
            self.journal_retarget(target);
        }
        self.journal_sync();
    }

    /// The project is being closed: delete its journal and stop its thread.
    pub(crate) fn journal_close(&mut self) {
        self.storage.journal.close();
    }

    /// Wait until the journal thread has written everything sent so far (tests and benches).
    pub fn journal_flush(&mut self) {
        self.storage.journal.flush();
        self.say_journal_failure();
    }

    fn say_journal_failure(&mut self) {
        let now = self.storage.journal.failure.lock().ok().and_then(|f| f.clone());
        if now.is_some() && now != self.storage.journal.said {
            let head = self.ledger.head();
            self.events.record(EventKind::JournalFailed, None, head, None, now.clone().unwrap_or_default());
        }
        self.storage.journal.said = now;
    }

    /// Unsaved work found on open, waiting for Recover or Discard.
    pub fn recovery(&self) -> Option<&Offer> {
        self.storage.recovery.as_deref()
    }

    /// Why nothing can be changed now: an offer waits.
    pub(crate) fn recovery_refusal(&self) -> Option<&'static str> {
        self.storage.recovery.is_some().then_some(RECOVERY_FIRST)
    }

    /// Recover the offered work: its transactions are applied, each checked as when it was
    /// committed, and the project stays unsaved. The journal is kept and writing goes on after
    /// what was recovered.
    ///
    /// # Errors
    /// Nothing is offered, or the recovered work cannot be shown (it is recovered all the same).
    pub(crate) fn recover_journal(&mut self, pg: &mut Pages<'_>) -> Result<Recovered, ProjectError> {
        let waiting = self.storage.recovery.as_ref().ok_or_else(|| ProjectError::refused("there is no unsaved work to recover"))?;
        // The journal continues the file as it was opened: not another branch shown since.
        let continues = self.ledger.head() == waiting.found.txs.first().map_or(0, |t| t.seq.saturating_sub(1));
        if self.storage.file.bound() && !continues {
            return Err(ProjectError::refused(
                "the unsaved work continues the branch the project opened on; switch back to it to recover, or discard it",
            ));
        }
        // The caller's transaction budget (an agent's cap per call): every recovered change is a
        // transaction, so a caller that may record fewer is refused before anything is applied.
        let n = waiting.count();
        if let Some(budget) = self.caller.tx_budget
            && budget < n
        {
            return Err(ProjectError::refused(format!(
                "the unsaved work is {n} change{} and this call may record at most {budget}; recover it in ECAD (Recover \
                 in the dialog when the project opens), or discard it",
                if n == 1 { "" } else { "s" }
            )));
        }
        let offer = *self.storage.recovery.take().ok_or_else(|| ProjectError::refused("there is no unsaved work to recover"))?;
        let mut ledger = std::mem::replace(&mut self.ledger, Ledger::new(0));
        let failure = ledger.recover(offer.found.txs.clone(), session_seed().rotate_left(32));
        let kept = failure.as_ref().map_or(n, |(i, _)| *i);
        let tag_high = self.storage.file.project().map(|p| p.base_tag_high().clone()).unwrap_or_default();
        // The recovered ledger is the project's from here on, even when its page cannot be shown:
        // the journal goes on after it either way.
        let shown = self.show_ledger(pg, ledger, tag_high);
        let head = self.ledger.head();
        self.events.record(EventKind::JournalRecovered, Some("recoverjournal"), head, None, format!("{kept} of {n} changes recovered"));
        self.resume_journal(&offer, kept, false);
        self.sync_saved(pg);
        if let Err(e) = shown {
            return Err(ProjectError::refused(format!(
                "{kept} unsaved change{} recovered, but the page could not be shown: {e}",
                if kept == 1 { " was" } else { "s were" }
            )));
        }
        Ok(Recovered { recovered: kept, refused: failure.map(|(i, e)| (n - i, e.to_string())) })
    }

    /// Go on writing the recovered journal of `offer` after its first `kept` changes. Changes
    /// offered but not kept are copied aside first ([`journal::REFUSED`]), so cutting them off the
    /// journal loses nothing.
    fn resume_journal(&mut self, offer: &Offer, kept: usize, untitled: bool) {
        let head = self.ledger.head();
        if kept < offer.count()
            && let Err(e) = journal::keep_copy(&offer.path, journal::REFUSED)
        {
            let why = format!("the changes not recovered could not be copied aside ({e}); the journal was kept as it is");
            self.events.record(EventKind::JournalFailed, Some("recoverjournal"), head, None, why);
            self.journal_rebase_keeping(&offer.path);
            return;
        }
        match Writer::resume(&offer.path, &offer.found, kept) {
            Ok(w) => {
                self.storage.journal.started = true;
                self.storage.journal.sent = head;
                self.journal_retarget(Some(Target { path: offer.path.clone(), header: offer.found.header, untitled }));
                self.storage.journal.send(Msg::Resume(w));
            }
            Err(e) => {
                self.events.record(EventKind::JournalFailed, Some("recoverjournal"), head, None, e.to_string());
                self.journal_rebase_keeping(&offer.path);
            }
        }
    }

    /// A new journal from the file's head that does not delete `keep` (the recovered journal that
    /// could not be resumed is renamed with [`journal::DISCARDED`]).
    fn journal_rebase_keeping(&mut self, keep: &Path) {
        let _ = journal::set_aside(keep, journal::DISCARDED);
        self.journal_rebase();
    }

    /// Discard the offered work: the journal is renamed with [`journal::DISCARDED`] (one is kept,
    /// replaced next time), and the project is as saved. Returns the path it was kept as.
    ///
    /// # Errors
    /// Nothing is offered, or the journal could not be renamed (the offer then still waits).
    pub(crate) fn discard_journal(&mut self) -> Result<PathBuf, ProjectError> {
        let offer = self.storage.recovery.as_ref().ok_or_else(|| ProjectError::refused("there is no unsaved work to discard"))?;
        let to = journal::set_aside(&offer.path, journal::DISCARDED)
            .map_err(|e| ProjectError::refused(format!("the journal {} could not be set aside: {e}", offer.path.display())))?;
        self.storage.recovery = None;
        let head = self.ledger.head();
        self.events.record(EventKind::JournalDiscarded, Some("discardjournal"), head, None, to.display().to_string());
        self.journal_rebase();
        Ok(to)
    }

    /// Check the journal beside the bound file on open: an offer waits, or a line for the open
    /// summary.
    pub(crate) fn check_journal(&mut self) -> Option<String> {
        let path = self.storage.file.journal_path()?;
        let head = self.storage.file.journal_head()?;
        match check_journal(&path, &head) {
            Found::None => None,
            Found::Said(s) => Some(s),
            Found::Held(s) => {
                self.storage.journal.held = true;
                Some(s)
            }
            Found::Offer(o) => {
                let s = o.describe();
                self.storage.recovery = Some(o);
                Some(s)
            }
        }
    }

    /// The last transaction sent to the journal thread, or the journal's base.
    pub fn journal_sent(&self) -> u64 {
        self.storage.journal.sent
    }

    /// The journal file in use now, if any.
    pub fn journal_path(&self) -> Option<PathBuf> {
        self.journal_target().map(|t| t.path)
    }
}

impl Offer {
    /// The changes offered, last first, as the dialog lists them (labels).
    pub fn labels(&self) -> impl Iterator<Item = &str> {
        self.found.txs.iter().rev().map(|t| t.label.as_str())
    }
}

/// [`JournalError`] in a refusal.
impl From<JournalError> for ProjectError {
    fn from(e: JournalError) -> Self {
        ProjectError::refused(e.to_string())
    }
}

/// Recovers the unsaved work a session left in the project's recovery journal: its changes are
/// applied as they were recorded (each keeps its author) and the project stays unsaved. Offered when
/// a project opens with a journal beside its file.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
#[schemars(extend("properties" = {}))]
pub struct RecoverjournalParams {}

/// What `recoverjournal` answers.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct RecoverjournalReply {
    /// Changes recovered.
    pub recovered: usize,
    /// Changes not recovered because a check refused one (it and those after it).
    pub refused: usize,
    /// What was done, in words.
    pub message: String,
}

impl Reply for RecoverjournalReply {}

/// `recoverjournal`: recover the unsaved work found on open.
pub enum Recoverjournal {}
impl Request for Recoverjournal {
    const ID: &'static str = "recoverjournal";
    type Params = RecoverjournalParams;
    type Reply = RecoverjournalReply;
}

impl Command for Recoverjournal {
    fn run(_: RecoverjournalParams, s: &mut Session) -> Result<RecoverjournalReply, CmdError> {
        in_any_page(s, |p, pg| {
            let r = p.recover_journal(pg).map_err(CmdError::from)?;
            let mut message = format!("{} unsaved change{} recovered; save to keep them.", r.recovered, if r.recovered == 1 { "" } else { "s" });
            if let Some((n, why)) = &r.refused {
                message.push_str(&format!(" {n} could not be recovered: {why}"));
            }
            pg.echo(message.clone());
            Ok(RecoverjournalReply { recovered: r.recovered, refused: r.refused.map_or(0, |(n, _)| n), message })
        })
    }
}

/// Discards the unsaved work a session left in the project's recovery journal: the project stays as
/// saved, and the journal is kept beside the file with `.discarded` added to its name (replacing an
/// earlier one).
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
#[schemars(extend("properties" = {}))]
pub struct DiscardjournalParams {}

/// What `discardjournal` answers.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct DiscardjournalReply {
    /// Where the journal was kept.
    pub kept_as: String,
    /// What was done, in words.
    pub message: String,
}

impl Reply for DiscardjournalReply {}

/// `discardjournal`: discard the unsaved work found on open.
pub enum Discardjournal {}
impl Request for Discardjournal {
    const ID: &'static str = "discardjournal";
    type Params = DiscardjournalParams;
    type Reply = DiscardjournalReply;
}

impl Command for Discardjournal {
    fn run(_: DiscardjournalParams, s: &mut Session) -> Result<DiscardjournalReply, CmdError> {
        in_any_page(s, |p, pg| {
            let to = p.discard_journal().map_err(CmdError::from)?;
            let kept_as = to.display().to_string();
            let message = format!("The unsaved work was discarded; its journal was kept as {kept_as}.");
            pg.echo(message.clone());
            Ok(DiscardjournalReply { kept_as, message })
        })
    }
}

/// The commands of this module with a typed input.
pub(crate) const TYPED: &[Typed] = &[Typed::of::<Recoverjournal>(), Typed::of::<Discardjournal>()];

/// The commands this module adds.
pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new(Recoverjournal::ID, "Recover Unsaved Work", typed::<Recoverjournal>).noundo(),
        CommandSpec::new(Discardjournal::ID, "Discard Unsaved Work", typed::<Discardjournal>).noundo(),
    ]
}

/// A journal left by a project with no file yet, checked and locked for this session. Dropped
/// without being recovered or discarded, its lock is let go and the journal stays for the next
/// start.
#[derive(Debug)]
pub struct Untitled {
    pub offer: Offer,
    lock: Option<WriterLock>,
}

impl Drop for Untitled {
    fn drop(&mut self) {
        release_untitled_lock(self.lock.take());
    }
}

impl Untitled {
    /// Discard it: the journal is renamed with [`journal::DISCARDED`]. Returns the path it was kept as.
    ///
    /// # Errors
    /// The journal could not be renamed.
    pub fn discard(self) -> std::io::Result<PathBuf> {
        journal::set_aside(&self.offer.path, journal::DISCARDED)
    }
}

/// Let go of an untitled journal's lock and delete its lock file (the project ID is never used by
/// another project, so no other writer can be waiting on it).
fn release_untitled_lock(lock: Option<WriterLock>) {
    if let Some(l) = lock {
        let path = l.path().to_path_buf();
        drop(l);
        let _ = journal::remove(&path);
    }
}

/// The journals left by projects with no file yet in the settings folder `settings`, newest first,
/// each checked and locked (a journal another running session holds is left out), and the lines to
/// say about journals that cannot be used (renamed aside) or read now (left for the next start).
pub fn untitled_journals(settings: &Path) -> (Vec<Untitled>, Vec<String>) {
    let (mut found, mut said) = (Vec::new(), Vec::new());
    let Ok(paths) = disk::files_newest_first(&settings.join(journal::RECOVERY_FOLDER), journal::SUFFIX) else { return (found, said) };
    for path in paths {
        let lock = match WriterLock::try_acquire(&path, &writer()) {
            Ok(LockAttempt::Acquired { lock, .. }) => lock,
            _ => continue,
        };
        let read = journal::read_header(&path).and_then(|h| {
            let start = Header::untitled(h.project);
            journal::read(&path, &journal::FileHead { project: h.project, branch: start.branch, seq: 0, chain: start.base_chain })
        });
        match read {
            Ok(Some(f)) if !f.txs.is_empty() => found.push(Untitled { offer: Offer { path: path.clone(), found: f }, lock: Some(lock) }),
            Ok(Some(f)) => {
                if let Found::Said(s) = set_aside_said(&path, f.cut.as_deref().unwrap_or("it holds no changes")) {
                    said.push(s);
                }
                release_untitled_lock(Some(lock));
            }
            Ok(None) => release_untitled_lock(Some(lock)),
            Err(e @ JournalError::Io(_)) => {
                said.push(journal::left_unread(&path, &e));
                release_untitled_lock(Some(lock));
            }
            Err(e) => {
                if let Found::Said(s) = set_aside_said(&path, &e.to_string()) {
                    said.push(s);
                }
                release_untitled_lock(Some(lock));
            }
        }
    }
    (found, said)
}

impl Project {
    /// Recover a project with no file from its journal `offer` ([`check_untitled`]): a new, unsaved
    /// project named `name` holding the recovered changes, opened in `s`; the journal goes on after
    /// them. `settings` is the settings folder it was found in.
    ///
    /// # Errors
    /// The first change cannot be applied, or the project cannot be shown.
    pub fn recover_untitled(
        s: &mut Session, name: &str, mut untitled: Untitled, seed: u64, settings: crate::cables::views::Settings,
    ) -> Result<(ProjectHandle, String), ProjectError> {
        let offer = untitled.offer.clone();
        let n = offer.count();
        let (mut ledger, failure) = Ledger::replay_prefix(offer.found.txs.clone(), seed.rotate_left(32));
        let kept = failure.as_ref().map_or(n, |(i, _)| *i);
        if kept == 0 {
            let why = failure.map(|(_, e)| e.to_string()).unwrap_or_default();
            return Err(ProjectError::refused(format!("the unsaved project could not be recovered: {why}")));
        }
        ledger.mark_persisted(0)?;
        let doc = ledger.document();
        let layer = doc.layers().iter().find(|(_, l)| l.name == "0").map(|(id, _)| *id).ok_or_else(|| ProjectError::refused("no layer 0"))?;
        let pages: Vec<PageId> = doc.page_order().to_vec();
        let ids = IdAllocator::seeded_after(seed, ledger.log().last().map_or(0, |t| t.id.0) ^ u128::from(ledger.head()));
        let id = offer.found.header.project;
        let fresh = super::open::Fresh { ledger, ids, id, layer, baseline: 0 };
        let handle = Self::assemble(s, name, fresh, Persistence::File, &pages)?;
        let mut message =
            format!("{kept} unsaved change{} of a project with no file recovered; save it to keep them.", if kept == 1 { "" } else { "s" });
        if let Some((i, e)) = &failure {
            message.push_str(&format!(" {} could not be recovered: {e}", n - i));
        }
        let lock = untitled.lock.take();
        drop(untitled);
        handle.configure(s, |p| {
            p.display.view_settings = settings;
            if let Some(l) = lock {
                p.storage.journal.send(Msg::Hold(l));
            }
            let head = p.ledger.head();
            p.events.record(EventKind::JournalRecovered, Some("recoverjournal"), head, None, message.clone());
            p.resume_journal(&offer, kept, true);
        })?;
        Ok((handle, message))
    }
}
