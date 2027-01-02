//! The recovery journal of an open project ([`ecad_file::journal`]): the thread that writes it, what
//! commits and writes of the file send it, and the work brought back from a journal on open. When what is kept
//! where is in `docs/design/saving.md`.
//!
//! # Semantics
//! - **Off the commit path.** After each commit the project sends copies of the new transactions
//!   over a channel ([`Project::journal_sync`], called where every commit ends). One thread per
//!   open project encodes them and appends them at once, which hands them to the operating system: they outlive ECAD from
//!   then on. The thread says which of what it was sent is flushed, so an agent is answered only once its change is
//!   ([`Project::keeping`]), and a frame never waits.
//! - **A flush holds up no write.** It runs on a second thread ([`Flusher`]), one at a time, and covers all that was
//!   written before it; what is written meanwhile goes in the next. The transactions are kept here until they are
//!   flushed: when a write or a flush fails, all after the last good flush are written again.
//! - **The file has it.** When the file holds everything, the journal is deleted
//!   ([`Project::journal_written`]). While work goes on past what the file holds the journal goes on too: reading
//!   it skips what the file has already.
//! - **Two places.** Beside the file; or in the settings folder, under a lock of its own, for a project with no
//!   file, and while the file is not where it was or the journal beside it cannot be written
//!   ([`Project::journal_away`]). A journal that moves is deleted at the old place only once it is written at the new.
//! - **Under the file's lock.** The journal beside a file is made, opened again or deleted only while this session holds
//!   the file's lock ([`WriterLock::held`]): once a network drive has been away, it may be another session's.
//! - **Save As.** While the new file is made the journal is in the settings folder, where either file finds it
//!   ([`super::save_as`]). It goes on beside the new file as soon as that is there ([`Project::journal_follows_file`]). The one
//!   before is deleted when the new file is confirmed, and it is said when it cannot be.
//! - **Close.** A journal whose work is all in the file is deleted; one that holds more stays for the next open.
//! - **Open.** A journal of the project is checked against the file and its valid part applied before the
//!   project is shown ([`bring_back`]); the journal goes on after it. A project opened read-only shows the work too, says
//!   that the file does not have it, and leaves every journal as it is. A journal that cannot be used is renamed with
//!   [`ecad_file::journal::REFUSED`] and the open says why. One that cannot be read now is left as it is for the next
//!   open.
//! - **Failures** to write are said once ([`EventKind::JournalFailed`]); editing goes on. A failed
//!   write is tried again after what was confirmed; a full journal, or a transaction that does not
//!   encode, keeps what it holds and takes nothing more until the file is written. Nothing written is
//!   ever emptied by a retry.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ecad_file::compact::Names;
use ecad_file::journal::{self, Flush, Header, JournalError, Recoverable, Writer};
use ecad_model::Transaction;
use ecad_store::disk::{self, LockAttempt, LockWatch, WriterLock};

use ecad_canvas::Session;

use crate::ProjectError;
use crate::project::*;

/// Whether what was changed is on the disk ([`Project::keeping`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Keeping {
    /// Flushed, in the journal or in the file.
    Kept,
    /// On its way there.
    Coming,
    /// Neither a journal nor the file takes it, and why the journal does not: it is in memory only.
    Nowhere(String),
}

/// How long after a failed write of the journal the next one is tried.
const RETRY_AFTER: Duration = Duration::from_secs(2);

/// Where a journal is written and what it continues.
#[derive(Debug, Clone)]
struct Target {
    path: PathBuf,
    header: Header,
    /// The names and sessions known at its base.
    names: Names,
    /// The file it lies beside and that file's lock, which covers it. `None`: in the settings folder, under a lock of its
    /// own.
    file: Option<(PathBuf, LockWatch)>,
}

impl Target {
    /// Whether the journal may be written: beside a file, only while this session holds the file's lock.
    fn ours(&self) -> bool {
        self.file.as_ref().is_none_or(|(_, lock)| lock.held())
    }
}

/// What a project sends its journal thread, in order.
enum Msg {
    /// Transactions committed after the last ones sent, and the number of this sending ([`Link::sendings`]).
    Txs(Vec<Transaction>, u64),
    /// The journal now continues the target, starting with these transactions, or there is none. The old journal is
    /// deleted once they are written, or with `keep` at the first rebase without it after that: the file they are said
    /// to be in is not confirmed.
    Rebase { target: Option<Target>, txs: Vec<Transaction>, keep: bool, sending: u64 },
    /// The file was opened again, under this lock.
    Relock(LockWatch),
    /// The lock this session already holds on a journal in the settings folder.
    Hold(WriterLock),
    /// Go on writing a journal found on open.
    Resume(Target, Box<Writer>),
    /// Hold at most this many transactions per journal (a test of a full journal).
    Limit(u64),
    /// Write what waits now, and answer once it is flushed, or was tried.
    Flush(Sender<()>),
    /// The flusher of this writing of the journal ([`Thread::epoch`]) ran the flush of everything up to this sending.
    Flushed { epoch: u64, flush: Flush, sending: u64, done: Result<(), JournalError> },
    /// The project was closed and its file has everything: delete the journal and stop.
    Close,
    /// The project was closed and its file lacks something: write what waits, leave the journal and stop.
    Leave,
}

/// What the journal thread says of its writes.
#[derive(Debug, Default)]
struct State {
    /// The last write failure; none once a write worked.
    failure: Option<String>,
    /// Nothing more is written until the file is ([`Thread::stop`]).
    stopped: bool,
    /// A journal this one took over from that could not be deleted.
    left: Option<String>,
    /// Everything up to this sending is flushed ([`Link::sendings`]).
    flushed: u64,
}

type Shared = Arc<Mutex<State>>;

/// A project's link to its journal thread.
#[derive(Debug, Default)]
pub struct Link {
    tx: Option<Sender<Msg>>,
    thread: Option<std::thread::JoinHandle<()>>,
    /// The last transaction sent (or the base).
    sent: u64,
    /// How often transactions were sent.
    sendings: u64,
    /// Whether a journal target was set (the thread knows where to write).
    started: bool,
    /// The journal beside the file could not be read on open: it is left as it is for the next open.
    held: bool,
    /// The journal is in the settings folder though the project has a file.
    away: bool,
    /// What the thread says of its writes.
    state: Shared,
    /// The failure said last, so each is said once.
    said: Option<String>,
    /// The write that fails now made the file be tried at once.
    file_tried: bool,
}

impl std::fmt::Debug for Msg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Msg::Txs(..) => "Txs",
            Msg::Rebase { .. } => "Rebase",
            Msg::Relock(_) => "Relock",
            Msg::Hold(_) => "Hold",
            Msg::Resume(..) => "Resume",
            Msg::Limit(_) => "Limit",
            Msg::Flush(_) => "Flush",
            Msg::Flushed { .. } => "Flushed",
            Msg::Close => "Close",
            Msg::Leave => "Leave",
        })
    }
}

impl Link {
    fn send(&mut self, m: Msg) {
        if self.tx.is_none() {
            let (tx, rx) = channel();
            let (state, me) = (self.state.clone(), tx.clone());
            match std::thread::Builder::new().name("ecad-journal".into()).spawn(move || run(&rx, me, &state)) {
                Ok(h) => {
                    self.thread = Some(h);
                    self.tx = Some(tx);
                }
                Err(e) => {
                    note(&self.state, Some(format!("the journal thread could not be started: {e}")));
                    return;
                }
            }
        }
        if let Some(tx) = &self.tx {
            let _ = tx.send(m);
        }
    }

    /// Wait until everything sent is flushed, or was tried.
    pub fn flush(&self) {
        let Some(tx) = &self.tx else { return };
        let (done, wait) = channel();
        if tx.send(Msg::Flush(done)).is_ok() {
            let _ = wait.recv();
        }
    }

    /// End the thread with `last` ([`Msg::Close`] or [`Msg::Leave`]) and wait for it.
    fn end(&mut self, last: Msg) {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(last);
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
        self.end(Msg::Leave);
    }
}

/// A journal another one took over from.
struct Old {
    target: Target,
    /// Its lock, in the settings folder.
    lock: Option<WriterLock>,
    /// How long this session wrote it; `None` when it wrote nothing.
    wrote: Option<u64>,
}

/// Runs the flushes of one writing of the journal on a thread of its own. Let go of, it ends after the flush under way,
/// which nobody waits for: a flush of a drive that is away can take long.
struct Flusher {
    jobs: Sender<(Flush, u64)>,
    /// A flush is under way.
    busy: bool,
}

impl Flusher {
    /// `epoch` goes with every answer to `back`.
    fn start(back: Sender<Msg>, epoch: u64) -> std::io::Result<Self> {
        let (jobs, todo) = channel::<(Flush, u64)>();
        std::thread::Builder::new().name("ecad-journal-flush".into()).spawn(move || {
            for (flush, sending) in todo {
                let done = flush.run();
                if back.send(Msg::Flushed { epoch, flush, sending, done }).is_err() {
                    return;
                }
            }
        })?;
        Ok(Self { jobs, busy: false })
    }
}

/// The thread's state.
struct Thread {
    /// To this thread, for its flushers.
    me: Sender<Msg>,
    target: Option<Target>,
    /// The lock on the target's journal when it is in the settings folder.
    lock: Option<WriterLock>,
    /// The journals this one took over from, deleted once this one is written.
    old: Vec<Old>,
    /// They stay until the file is confirmed.
    keep: bool,
    /// Transactions sent and not flushed yet.
    waiting: Vec<Transaction>,
    /// Some of them are not written yet.
    unwritten: bool,
    /// The last sending received.
    sending: u64,
    /// The last sending written.
    written: u64,
    writer: Option<Writer>,
    /// Flushes what `writer` writes; made with the first write.
    flusher: Option<Flusher>,
    /// Counts the writings of a journal: what a flusher of an earlier one says is of no use.
    epoch: u64,
    /// Who waits for a flush, and of what.
    asked: Vec<(u64, Sender<()>)>,
    /// The project was closed: the thread ends once what was written is flushed, or was tried.
    leaving: bool,
    /// A write or a flush failed: the writer opens the journal again after the last flush before writing.
    reopen: bool,
    /// A batch was refused (full, or a transaction that does not encode): nothing more is written
    /// until the next rebase, and what is written stays.
    stopped: bool,
    limit: Option<u64>,
    /// After a failed write: when to try again.
    retry: Option<Instant>,
    state: Shared,
}

fn run(rx: &Receiver<Msg>, me: Sender<Msg>, state: &Shared) {
    let mut t = Thread {
        me,
        target: None,
        lock: None,
        old: Vec::new(),
        keep: false,
        waiting: Vec::new(),
        unwritten: false,
        sending: 0,
        written: 0,
        writer: None,
        flusher: None,
        epoch: 0,
        asked: Vec::new(),
        leaving: false,
        reopen: false,
        stopped: false,
        limit: None,
        retry: None,
        state: state.clone(),
    };
    loop {
        t.answer();
        if t.leaving && t.settled() {
            t.writer = None;
            return t.release();
        }
        // The thread holds a sender itself, so the channel does not end before the thread does.
        let msg = match t.retry {
            // What waits is written as soon as nothing else has been sent.
            None if t.unwritten => match rx.try_recv() {
                Ok(m) => m,
                Err(TryRecvError::Empty) => {
                    t.write();
                    continue;
                }
                Err(TryRecvError::Disconnected) => return,
            },
            None => match rx.recv() {
                Ok(m) => m,
                Err(_) => return,
            },
            Some(at) => match rx.recv_timeout(at.saturating_duration_since(Instant::now())) {
                Ok(m) => m,
                Err(RecvTimeoutError::Timeout) => {
                    t.write();
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => return,
            },
        };
        match msg {
            Msg::Txs(v, sending) => {
                t.sending = sending;
                if !t.stopped {
                    t.unwritten |= !v.is_empty();
                    t.waiting.extend(v);
                }
            }
            Msg::Rebase { target, txs, keep, sending } => {
                t.sending = sending;
                t.rebase(target, txs, keep);
                if t.waiting.is_empty() && !t.stopped {
                    t.flushed(sending);
                }
            }
            Msg::Relock(lock) => {
                if let Some((_, l)) = t.target.as_mut().and_then(|t| t.file.as_mut()) {
                    *l = lock;
                }
            }
            Msg::Hold(lock) => release_settings_lock(t.lock.replace(lock)),
            Msg::Resume(target, mut w) => {
                if let Some(n) = t.limit {
                    w.limit(n);
                }
                t.waiting.retain(|x| x.seq > w.head());
                t.unwritten = !t.waiting.is_empty();
                t.target = Some(target);
                t.anew();
                t.writer = Some(*w);
            }
            Msg::Limit(n) => {
                t.limit = Some(n);
                if let Some(w) = t.writer.as_mut() {
                    w.limit(n);
                }
            }
            Msg::Flush(done) => {
                t.write();
                t.asked.push((t.sending, done));
            }
            Msg::Flushed { epoch, flush, sending, done } if epoch == t.epoch => t.flush_ended(&flush, sending, done),
            Msg::Flushed { .. } => {}
            Msg::Close => {
                t.writer = None;
                if let Some(now) = t.target.take() {
                    t.delete(&now, None);
                }
                t.keep = false;
                t.delete_old();
                return t.release();
            }
            Msg::Leave => {
                t.write();
                t.leaving = true;
            }
        }
    }
}

fn note(state: &Shared, failure: Option<String>) {
    if let Ok(mut s) = state.lock() {
        s.failure = failure;
    }
}

impl Thread {
    /// Delete the journal at `t`, all of whose work is kept elsewhere. Whether it is done with: one beside a file whose
    /// drive is away stays until the file is seen to be ours again. `wrote`: how long this session wrote it, which tells
    /// whether it is still its own where the file was let go of.
    fn delete(&self, t: &Target, wrote: Option<u64>) -> bool {
        if disk::len(&t.path).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) {
            return true;
        }
        let removed = match &t.file {
            None => journal::remove(&t.path).map_err(|e| e.to_string()),
            Some((file, lock)) => match lock.lock() {
                Some(l) if l.held() => journal::remove(&t.path).map_err(|e| e.to_string()),
                Some(_) => return false,
                // Save As let go of the file: its lock is taken for as long as this lasts.
                None => match WriterLock::try_acquire(file, &writer()) {
                    Ok(LockAttempt::Acquired { lock: _held, .. }) => {
                        let as_written =
                            disk::len(&t.path).ok() == wrote && (wrote == Some(0) || journal::read_header(&t.path).is_ok_and(|h| h == t.header));
                        if as_written {
                            journal::remove(&t.path).map_err(|e| e.to_string())
                        } else {
                            Err("it is not as this session wrote it".into())
                        }
                    }
                    Ok(LockAttempt::HeldByOther { .. }) => Err("another session has the file open".into()),
                    Err(e) => Err(e.to_string()),
                },
            },
        };
        if let Err(e) = removed
            && let Ok(mut s) = self.state.lock()
        {
            s.left = Some(format!(
                "The recovery journal {} was left there ({e}). What it holds comes back when the file beside it is opened.",
                t.path.display()
            ));
        }
        true
    }

    fn delete_old(&mut self) {
        if self.keep {
            return;
        }
        for old in std::mem::take(&mut self.old) {
            if self.delete(&old.target, old.wrote) {
                release_settings_lock(old.lock);
            } else {
                self.old.push(old);
            }
        }
    }

    /// Let go of every lock in the settings folder.
    fn release(&mut self) {
        release_settings_lock(self.lock.take());
        for old in self.old.drain(..) {
            release_settings_lock(old.lock);
        }
    }

    /// The journal continues `target` now, starting with `txs`: the old journal is deleted (then its lock let go),
    /// once `txs` are written when it is at another place, and not before the file is confirmed with `keep`.
    fn rebase(&mut self, target: Option<Target>, txs: Vec<Transaction>, keep: bool) {
        let wrote = self.writer.take().map(|w| w.written_bytes());
        self.anew();
        self.reopen = false;
        self.stopped = false;
        self.retry = None;
        self.unwritten = !txs.is_empty();
        self.waiting = txs;
        self.keep = keep;
        if let Ok(mut s) = self.state.lock() {
            (s.failure, s.stopped) = (None, false);
        }
        let same = |t: &Target| target.as_ref().is_some_and(|n| n.path == t.path);
        let mut found = false;
        if let Some(was) = self.target.take() {
            if same(&was) {
                // The same place: the lock stays, and the first write starts the journal again.
                found = true;
            } else {
                self.old.push(Old { target: was, lock: self.lock.take(), wrote });
            }
        }
        // Back at a place it left without being able to delete it there.
        if let Some(i) = self.old.iter().position(|o| same(&o.target)) {
            let Old { lock, .. } = self.old.remove(i);
            self.lock = self.lock.take().or(lock);
            found = true;
        }
        if self.waiting.is_empty() {
            if let Some(t) = target.as_ref().filter(|_| found) {
                self.delete(t, None);
            }
            self.delete_old();
        }
        if let Some(t) = target.as_ref().filter(|t| t.file.is_none() && self.lock.is_none()) {
            let folder = disk::parent_dir(&t.path);
            match disk::create_dir_all(&folder).and_then(|()| WriterLock::try_acquire(&t.path, &writer())) {
                Ok(LockAttempt::Acquired { lock, .. }) => self.lock = Some(lock),
                Ok(_) => self.stop(format!("another ECAD session holds the journal {}", t.path.display())),
                Err(e) => self.stop(format!("the journal {} could not be locked: {e}", t.path.display())),
            }
        }
        self.target = target;
    }

    /// Everything up to `sending` is on the disk.
    fn flushed(&self, sending: u64) {
        if let Ok(mut s) = self.state.lock() {
            s.flushed = sending;
            if !self.stopped {
                s.failure = None;
            }
        }
    }

    /// A flusher at work is of no more use: the journal is written from another point or at another place.
    fn anew(&mut self) {
        self.flusher = None;
        self.epoch += 1;
    }

    /// Whether nothing more is to be waited for now: all is flushed, or it was tried.
    fn settled(&self) -> bool {
        self.waiting.is_empty() || self.stopped || self.retry.is_some() || self.target.is_none()
    }

    /// Tell those whose sending is flushed, or was tried.
    fn answer(&mut self) {
        if self.asked.is_empty() {
            return;
        }
        let flushed = if self.settled() { u64::MAX } else { self.state.lock().map_or(u64::MAX, |s| s.flushed) };
        for (_, done) in self.asked.extract_if(.., |(sending, _)| *sending <= flushed) {
            let _ = done.send(());
        }
    }

    /// Write nothing more until the next rebase; what is written stays.
    fn stop(&mut self, why: String) {
        self.stopped = true;
        self.unwritten = false;
        self.waiting.clear();
        self.retry = None;
        if let Ok(mut s) = self.state.lock() {
            (s.failure, s.stopped) = (Some(why), true);
        }
    }

    /// Hand what is not written yet to the operating system, and have it flushed. A flush under way goes on.
    fn write(&mut self) {
        self.retry = None;
        if !self.unwritten || self.stopped {
            return;
        }
        let Some(t) = &self.target else {
            self.waiting.clear();
            self.unwritten = false;
            return;
        };
        if (self.writer.is_none() || self.reopen) && !t.ours() {
            return self.try_again("the connection to the file's folder was lost".into());
        }
        if self.writer.is_none() {
            // Nothing after the target's base is only in this journal: creating it loses nothing.
            match Writer::create(&t.path, &t.header, t.names.clone()) {
                Ok(mut w) => {
                    if let Some(n) = self.limit {
                        w.limit(n);
                    }
                    self.writer = Some(w);
                }
                Err(e) => return self.try_again(e.to_string()),
            }
        }
        let Some(w) = self.writer.as_mut() else { return };
        if self.reopen {
            match w.reopen() {
                Ok(()) => self.reopen = false,
                Err(e) => return self.try_again(e.to_string()),
            }
        }
        match w.write(&self.waiting) {
            Ok(_) => {
                self.unwritten = false;
                self.written = self.sending;
                self.flush();
            }
            // How much reached the file is unknown.
            Err(e @ JournalError::Io(_)) => self.failed(&e),
            Err(e) => self.stop(e.to_string()),
        }
    }

    /// Start the flush of what is written, unless one is under way: then its end starts the next.
    fn flush(&mut self) {
        let Some(flush) = self.writer.as_ref().and_then(Writer::flush) else { return };
        let f = match self.flusher.take().map_or_else(|| Flusher::start(self.me.clone(), self.epoch), Ok) {
            Ok(f) => self.flusher.insert(f),
            Err(e) => return self.failed(&e.into()),
        };
        if !f.busy {
            f.busy = f.jobs.send((flush, self.written)).is_ok();
        }
    }

    fn flush_ended(&mut self, flush: &Flush, sending: u64, done: Result<(), JournalError>) {
        if let Some(f) = self.flusher.as_mut() {
            f.busy = false;
        }
        if let Err(e) = done {
            return if self.stopped { self.anew() } else { self.failed(&e) };
        }
        if let Some(w) = self.writer.as_mut() {
            w.flushed(flush);
        }
        self.waiting.retain(|x| x.seq > flush.head());
        self.flushed(sending);
        self.delete_old();
        self.flush();
    }

    /// A write or a flush failed: what is not known to be on the disk is written again, on a new handle.
    fn failed(&mut self, e: &JournalError) {
        self.anew();
        self.reopen = true;
        self.unwritten = true;
        self.try_again(e.to_string());
    }

    /// Try again after [`RETRY_AFTER`].
    fn try_again(&mut self, why: String) {
        self.retry = Some(Instant::now() + RETRY_AFTER);
        note(&self.state, Some(why));
    }
}

/// A journal whose work is in the ledger again, to be gone on with.
#[derive(Debug)]
pub(crate) struct Kept {
    path: PathBuf,
    found: Recoverable,
    /// How many of its changes the ledger took.
    kept: usize,
    in_settings: bool,
    lock: Option<WriterLock>,
}

/// What [`bring_back`] did.
#[derive(Debug, Default)]
pub(crate) struct BroughtBack {
    /// The journal to go on with, when the file may be written.
    kept: Option<Kept>,
    /// How many changes are back.
    pub changes: usize,
    /// What to say of it.
    pub line: Option<String>,
    /// What went wrong: a journal, or part of one, that could not be used.
    pub problems: Vec<String>,
    /// The journal beside the file could not be read now.
    held: bool,
}

/// Apply to `ledger`, just read from `file`, the work a journal has and the file does not: the journal beside the file
/// or the one in the settings folder `settings`, whichever fits the file and goes further. Every change is checked as
/// when it was committed. A file that cannot be written gets its work back too, in memory; its journal is then left
/// as it is, and so is the lock of one another session writes. `updated`: the file was one of an older release, and bringing it up to date
/// has brought its journal's work along.
pub(crate) fn bring_back(
    file: &ecad_file::binding::Binding, updated: Option<&ecad_file::disk::Updated>, settings: Option<&Path>, ledger: &mut Ledger, seed: u64,
) -> BroughtBack {
    let mut out = BroughtBack::default();
    let taken = updated.filter(|u| u.journal_read);
    if let Some(u) = taken {
        out.changes = u.recovered;
        out.line = put_back(u.recovered, u.copy.is_some());
        out.problems.extend(u.journal_cut.iter().map(|why| match u.copy_name() {
            Some(copy) => format!("Only part of a recovery journal can be used ({why}); all of it was kept beside {copy}."),
            None => format!("Only part of the recovery journal can be used ({why}); it was left as it is."),
        }));
    }
    let (Some(head), Some(beside)) = (file.journal_head(), file.journal_beside()) else { return out };
    let resume = file.journal_path().is_some();
    let mut found: Vec<Kept> = Vec::new();
    let away = settings.map(|dir| journal::untitled(dir, head.project));
    for (path, in_settings) in std::iter::once((beside, false)).chain(away.map(|p| (p, true))) {
        if disk::len(&path).is_err() || (taken.is_some() && !in_settings) {
            continue;
        }
        let lock = match (in_settings && resume).then(|| WriterLock::try_acquire(&path, &writer())) {
            None => None,
            Some(Ok(LockAttempt::Acquired { lock, .. })) => Some(lock),
            // Another session is using it.
            Some(_) => continue,
        };
        match journal::read(&path, &head) {
            Ok(None) => {
                if resume {
                    let _ = journal::remove(&path);
                }
                release_settings_lock(lock);
            }
            Ok(Some(f)) => {
                if let Some(cut) = &f.cut {
                    out.problems.push(set_aside_copy(&path, cut, resume));
                }
                if f.txs.is_empty() {
                    if resume && let Err(e) = journal::remove(&path) {
                        out.problems.push(format!("A journal whose work is all in the file could not be deleted ({}: {e}).", path.display()));
                    }
                    release_settings_lock(lock);
                } else {
                    found.push(Kept { path, kept: f.txs.len(), found: f, in_settings, lock });
                }
            }
            Err(e @ JournalError::Io(_)) => {
                out.held |= !in_settings;
                out.problems.push(journal::left_unread(&path, &e));
                release_settings_lock(lock);
            }
            Err(e) => {
                out.problems.push(if resume {
                    set_aside(&path, &e.to_string())
                } else {
                    format!("A recovery journal was found but cannot be used ({e}); it was left as it is: {}.", path.display())
                });
                release_settings_lock(lock);
            }
        }
    }
    found.sort_by_key(|k| k.found.txs.len());
    let Some(mut best) = found.pop() else { return out };
    for other in found {
        // The same work, not as far: the longer journal has it all.
        let within = other.found.txs.iter().zip(&best.found.txs).all(|(a, b)| a == b);
        if resume && within {
            let _ = journal::remove(&other.path);
        } else if resume {
            out.problems.push(set_aside(&other.path, "another journal of the project goes further"));
        } else if !within {
            let n = other.found.txs.len();
            out.problems.push(format!(
                "Another recovery journal holds {n} other changes; they are not shown, and it was left as it is: {}.",
                other.path.display()
            ));
        }
        release_settings_lock(other.lock);
    }
    let n = best.found.txs.len();
    if let Some((i, e)) = ledger.recover(best.found.txs.clone(), seed) {
        best.kept = i;
        let why = format!("{} of its changes could not be applied: {e}", n - i);
        out.problems.push(set_aside_copy(&best.path, &why, resume));
    }
    out.changes = best.kept;
    out.line = put_back(best.kept, resume).or(out.line);
    if resume {
        out.kept = Some(best);
    } else {
        release_settings_lock(best.lock.take());
    }
    out
}

/// What is said of `changes` that came back; `in_file`: the file may be written.
fn put_back(changes: usize, in_file: bool) -> Option<String> {
    Some(match changes {
        0 => return None,
        1 if !in_file => "1 change is not in the file yet. It is shown here.".into(),
        k if !in_file => format!("{k} changes are not in the file yet. They are shown here."),
        1 => "ECAD stopped before it had finished saving. Your last change was put back.".into(),
        k => format!("ECAD stopped before it had finished saving. Your last {k} changes were put back."),
    })
}

/// Rename the journal at `path` aside because of `why`, and say so.
fn set_aside(path: &Path, why: &str) -> String {
    match journal::set_aside(path, journal::REFUSED) {
        Ok(to) => format!("A recovery journal was found but cannot be used ({why}); it was kept as {}.", to.display()),
        Err(e) => format!("A recovery journal was found but cannot be used ({why}), and could not be renamed ({e})."),
    }
}

/// Copy the journal at `path` aside (when `copy`) because only part of it can be used, and say so: going on with
/// it cuts the rest off.
fn set_aside_copy(path: &Path, why: &str, copy: bool) -> String {
    if !copy {
        return format!("Only part of the recovery journal {} can be used ({why}).", path.display());
    }
    match journal::keep_copy(path, journal::REFUSED) {
        Ok(to) => format!("Only part of a recovery journal can be used ({why}); all of it was kept as {}.", to.display()),
        Err(e) => format!("Only part of a recovery journal can be used ({why}), and it could not be copied ({e})."),
    }
}

impl Project {
    /// Where this project's journal is now, and what it continues: beside the file (when this
    /// session may write it), or in the settings folder with no file or while the journal is away. `None` with
    /// no persistence on disk, a read-only file, or no settings folder to use.
    fn journal_target(&self) -> Option<Target> {
        if self.storage.persistence != Persistence::File || self.faults.no_journal {
            return None;
        }
        let in_settings = |id| self.display.view_settings.dir().map(|dir| journal::untitled(dir, id));
        if !self.storage.file.bound() {
            return Some(Target { path: in_settings(self.id)?, header: Header::untitled(self.id), names: Names::default(), file: None });
        }
        let beside = self.storage.file.journal_path()?;
        let h = self.storage.file.journal_head()?;
        let header = Header { project: h.project, branch: h.branch, base_seq: h.seq, base_chain: h.chain };
        if self.storage.journal.away || self.storage.journal.held {
            return Some(Target { path: in_settings(h.project)?, header, names: h.names, file: None });
        }
        Some(Target { path: beside, header, names: h.names, file: self.file_and_lock() })
    }

    /// The project's file and its lock, for a journal beside it.
    fn file_and_lock(&self) -> Option<(PathBuf, LockWatch)> {
        self.storage.file.lock().map(|(file, lock)| (file.to_path_buf(), LockWatch::of(lock)))
    }

    /// Send the transactions committed since the last ones sent to the journal thread. Called where
    /// every commit ends; nothing is encoded or written here.
    pub(crate) fn journal_sync(&mut self) {
        let head = self.ledger.head();
        if !self.storage.journal.started || head < self.storage.journal.sent {
            // The first change, or the ledger was replaced (another branch shown): the journal starts.
            self.journal_rebase();
            return;
        }
        if head > self.storage.journal.sent {
            let txs = self.journal_txs(self.storage.journal.sent);
            self.storage.journal.sent = head;
            self.storage.journal.sendings += 1;
            self.storage.journal.send(Msg::Txs(txs, self.storage.journal.sendings));
        }
        self.journal_tend();
    }

    /// Copies of the transactions after `from`.
    fn journal_txs(&self, from: u64) -> Vec<Transaction> {
        (from.saturating_add(1)..=self.ledger.head()).filter_map(|s| self.ledger.transaction(s).cloned()).collect()
    }

    /// The journal continues the project as its file is now: it starts again with what the file lacks, and the old one is
    /// deleted.
    pub(crate) fn journal_rebase(&mut self) {
        let target = self.journal_target();
        self.storage.journal.started = target.is_some();
        if target.is_none() && self.storage.journal.tx.is_none() {
            return;
        }
        let txs = target.as_ref().map(|t| self.journal_txs(t.header.base_seq)).unwrap_or_default();
        self.storage.journal.sent = self.ledger.head();
        if let Some(n) = self.faults.journal_limit
            && target.is_some()
        {
            self.storage.journal.send(Msg::Limit(n));
        }
        let keep = self.storage.file.unconfirmed();
        self.storage.journal.sendings += 1;
        self.storage.journal.send(Msg::Rebase { target, txs, keep, sending: self.storage.journal.sendings });
        self.say_journal_failure();
    }

    /// The file was written. The journal is deleted when the file has everything; else it goes on, since reading it
    /// skips what the file has. One that is away comes back beside the file, and one that took nothing more
    /// starts again.
    pub(super) fn journal_written(&mut self) {
        let stopped = self.storage.journal.state.lock().is_ok_and(|s| s.stopped);
        if !self.unsaved() || self.storage.journal.away || stopped {
            self.storage.journal.away = false;
            self.journal_rebase();
        }
    }

    /// Save As bound the project to another file: its journal goes on beside that one from here on. The old one's is
    /// deleted once this one is written, and stays while the new file is not confirmed.
    pub(super) fn journal_follows_file(&mut self) {
        (self.storage.journal.away, self.storage.journal.held) = (false, false);
        self.journal_rebase();
    }

    /// The journal comes back beside the file from the settings folder.
    pub(super) fn journal_back(&mut self) {
        self.storage.journal.away = false;
        self.journal_rebase();
    }

    /// Say that a journal this one took over from is still there, once.
    pub(super) fn say_journal_left(&mut self, pg: &mut Pages<'_>) {
        let left = self.storage.journal.state.lock().ok().and_then(|mut s| s.left.take());
        if let Some(left) = left {
            pg.echo(left);
        }
    }

    /// The file was opened again: what is written beside it goes on under the lock it has now.
    pub(super) fn journal_relock(&mut self) {
        if let Some((_, lock)) = self.file_and_lock()
            && self.storage.journal.tx.is_some()
        {
            self.storage.journal.send(Msg::Relock(lock));
        }
    }

    /// Keep the journal in the settings folder until the file is written again. Whether it goes there now.
    pub(super) fn journal_away(&mut self) -> bool {
        let moves = self.journal_can_move();
        if moves {
            self.storage.journal.away = true;
            self.journal_rebase();
        }
        moves
    }

    /// Whether the journal is beside the file and can go to the settings folder.
    fn journal_can_move(&self) -> bool {
        self.storage.file.bound() && !self.storage.journal.away && !self.storage.journal.held && self.display.view_settings.dir().is_some()
    }

    /// A journal that cannot be written beside the file goes to the settings folder, and the file is tried at once: its
    /// drive may be away, and that is to be said now, not when the file would have been written. Called often.
    pub(super) fn journal_tend(&mut self) {
        let (failed, stopped) = self.storage.journal.state.lock().map_or((false, false), |s| (s.failure.is_some(), s.stopped));
        if failed && self.unsaved() {
            if !self.storage.journal.file_tried {
                self.storage.autosave.write_at_once();
            }
            if !stopped {
                self.journal_away();
            }
        }
        self.storage.journal.file_tried = failed;
        self.say_journal_failure();
    }

    /// Whether what was changed is safe if ECAD is stopped now.
    pub fn keeping(&self) -> Keeping {
        let j = &self.storage.journal;
        // With nowhere to keep it (a project in memory, a read-only file) nothing was promised.
        if self.storage.persistence != Persistence::File || !self.unsaved() || !(j.started || self.storage.file.writable()) {
            return Keeping::Kept;
        }
        let Ok(state) = j.state.lock() else { return Keeping::Coming };
        match &state.failure {
            None if j.started && j.sent == self.ledger.head() && state.flushed == j.sendings => Keeping::Kept,
            Some(why) if self.storage.autosave.failed() && !self.journal_can_move() => Keeping::Nowhere(why.clone()),
            _ => Keeping::Coming,
        }
    }

    /// Wait until what was changed is on the disk, flushed: in the journal, beside the file or in the settings folder, and
    /// only when neither takes it, in the file. An agent is answered after this.
    ///
    /// # Errors
    /// Why it is nowhere but in memory.
    pub(crate) fn keep_changes(&mut self, pg: &mut Pages<'_>) -> Result<(), ProjectError> {
        for _ in 0..2 {
            if self.keeping() == Keeping::Kept {
                return Ok(());
            }
            self.journal_flush();
            self.journal_tend();
        }
        self.journal_flush();
        if self.keeping() == Keeping::Kept {
            return Ok(());
        }
        self.write_rest(pg)
    }

    /// Whether the journal takes every change as it is made.
    pub(super) fn journal_holds(&self) -> bool {
        self.storage.journal.tx.is_some() && self.storage.journal.started && self.storage.journal.state.lock().is_ok_and(|s| s.failure.is_none())
    }

    /// The project is being closed: its journal is deleted when the file has everything, else it stays for the next
    /// open.
    pub(crate) fn journal_close(&mut self) {
        let last = if self.unsaved() { Msg::Leave } else { Msg::Close };
        self.storage.journal.end(last);
    }

    /// Wait until the journal thread has written everything sent so far.
    pub fn journal_flush(&mut self) {
        self.storage.journal.flush();
        self.say_journal_failure();
    }

    fn say_journal_failure(&mut self) {
        let now = self.storage.journal.state.lock().ok().and_then(|s| s.failure.clone().filter(|_| s.stopped || !self.journal_can_move()));
        if now.is_some() && now != self.storage.journal.said {
            let head = self.ledger.head();
            self.events.record(EventKind::JournalFailed, None, head, None, now.clone().unwrap_or_default());
        }
        self.storage.journal.said = now;
    }

    /// Go on with the journal [`bring_back`] applied, after the changes the ledger took.
    pub(super) fn journal_resume(&mut self, back: BroughtBack) {
        self.storage.journal.held = back.held;
        let head = self.ledger.head();
        if let Some(line) = &back.line {
            self.events.record(EventKind::JournalRecovered, None, head, None, line.clone());
        }
        let Some(k) = back.kept else { return };
        match Writer::resume(&k.path, &k.found, k.kept) {
            Ok(w) => {
                self.storage.journal.started = true;
                self.storage.journal.sent = head;
                self.storage.journal.away = k.in_settings && self.storage.file.bound();
                if let Some(l) = k.lock {
                    self.storage.journal.send(Msg::Hold(l));
                }
                let file = if k.in_settings { None } else { self.file_and_lock() };
                let target = Target { path: k.path, header: k.found.header, names: k.found.names_at_base(), file };
                self.storage.journal.send(Msg::Resume(target, Box::new(w)));
            }
            Err(e) => {
                self.events.record(EventKind::JournalFailed, None, head, None, e.to_string());
                release_settings_lock(k.lock);
                self.journal_rebase();
            }
        }
    }

    /// The journal file in use now, if any.
    pub fn journal_path(&self) -> Option<PathBuf> {
        self.journal_target().map(|t| t.path)
    }
}

/// [`JournalError`] in a refusal.
impl From<JournalError> for ProjectError {
    fn from(e: JournalError) -> Self {
        ProjectError::refused(e.to_string())
    }
}

/// A journal left by a project with no file, checked and locked for this session. Dropped without being
/// opened, its lock is let go and the journal stays.
#[derive(Debug)]
pub struct Untitled {
    path: PathBuf,
    found: Recoverable,
    lock: Option<WriterLock>,
}

impl Untitled {
    /// Where its journal is.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for Untitled {
    fn drop(&mut self) {
        release_settings_lock(self.lock.take());
    }
}

/// Offer the work in the journal at `path` in the settings folder no more: the journal is kept there under another name,
/// which this gives.
///
/// # Errors
/// Another session has it open, or it could not be renamed.
pub fn let_go(path: &Path) -> std::io::Result<PathBuf> {
    let LockAttempt::Acquired { lock, .. } = WriterLock::try_acquire(path, &writer())? else {
        return Err(std::io::ErrorKind::ResourceBusy.into());
    };
    let kept = journal::set_aside(path, journal::LET_GO);
    release_settings_lock(Some(lock));
    kept
}

/// Let go of the lock of a journal in the settings folder and delete its lock file.
fn release_settings_lock(lock: Option<WriterLock>) {
    if let Some(l) = lock {
        let path = l.path().to_path_buf();
        drop(l);
        let _ = journal::remove(&path);
    }
}

/// Why the work in a journal of a project with no file is not gone on with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotGiven {
    /// Another session has it open.
    InUse,
    /// There is no work in it to go on with: what was done with the journal, in words, when there is something to say.
    NoWork(Option<String>),
}

/// The journals in the settings folder `settings`, and when each was written (milliseconds since 1970, 0 when that is not known),
/// the last first. By their names, sizes and times: none is opened, so whether one is in use, or belongs to a project whose
/// file was away, is not known.
pub fn untitled_names(settings: &Path) -> Vec<(PathBuf, u64)> {
    let ms = |p: &Path| disk::modified(p).ok()?.duration_since(std::time::UNIX_EPOCH).ok().and_then(|d| u64::try_from(d.as_millis()).ok());
    let all = disk::files_newest_first(&settings.join(journal::RECOVERY_FOLDER), journal::SUFFIX).unwrap_or_default();
    all.into_iter().filter(|p| disk::len(p).is_ok_and(|n| n > 0)).map(|p| (ms(&p).unwrap_or_default(), p)).map(|(ms, p)| (p, ms)).collect()
}

/// The work in the journal at `path` of a project with no file, checked, and locked for this session. An empty journal is removed,
/// and one that cannot be used is renamed aside.
///
/// # Errors
/// [`NotGiven`]: another session has it open, or it holds no work.
pub fn untitled_journal(path: &Path) -> Result<Untitled, NotGiven> {
    if !disk::is_file(path) {
        return Err(NotGiven::NoWork(None));
    }
    let lock = match WriterLock::try_acquire(path, &writer()) {
        Ok(LockAttempt::Acquired { lock, .. }) => lock,
        Ok(LockAttempt::HeldByOther { .. }) => return Err(NotGiven::InUse),
        Err(e) => return Err(NotGiven::NoWork(Some(journal::left_unread(path, &JournalError::Io(e.to_string()))))),
    };
    let said = match journal::read_header(path) {
        // Its session ended before the first change was written.
        _ if disk::len(path).is_ok_and(|n| n == 0) => {
            let _ = journal::remove(path);
            None
        }
        // It continues a file, and is read when that file is opened.
        Ok(h) if h.base_seq != 0 => None,
        header => match header.and_then(|h| journal::read_untitled(path, h.project)) {
            Ok(Some(f)) if !f.txs.is_empty() => return Ok(Untitled { path: path.to_path_buf(), found: f, lock: Some(lock) }),
            Ok(Some(f)) => Some(set_aside(path, f.cut.as_deref().unwrap_or("it holds no changes"))),
            Ok(None) => None,
            Err(e @ JournalError::Io(_)) => Some(journal::left_unread(path, &e)),
            Err(e) => Some(set_aside(path, &e.to_string())),
        },
    };
    release_settings_lock(Some(lock));
    Err(NotGiven::NoWork(said))
}

impl Project {
    /// Open the project with no file that `untitled` holds, named `name`, in `s`: its journal goes on after its
    /// changes. `settings` is the settings folder it was found in. Also what to say of it.
    ///
    /// # Errors
    /// The first change cannot be applied, or the project cannot be shown.
    pub fn open_untitled(
        s: &mut Session, name: &str, mut untitled: Untitled, seed: u64, settings: crate::cables::views::Settings,
    ) -> Result<(ProjectHandle, String), ProjectError> {
        let n = untitled.found.txs.len();
        let (mut ledger, failure) = Ledger::replay_prefix(untitled.found.txs.clone(), seed.rotate_left(32));
        let kept = failure.as_ref().map_or(n, |(i, _)| *i);
        if kept == 0 {
            let why = failure.map(|(_, e)| e.to_string()).unwrap_or_default();
            return Err(ProjectError::refused(format!("a project that had no file yet could not be opened: {why}")));
        }
        ledger.mark_persisted(0)?;
        let doc = ledger.document();
        let layer = doc.drawing_layer().ok_or_else(|| ProjectError::refused("no layer 0"))?;
        let pages: Vec<PageId> = doc.page_order().to_vec();
        let ids = IdAllocator::seeded_after(seed, ledger.log().last().map_or(0, |t| t.id.0) ^ u128::from(ledger.head()));
        let id = untitled.found.header.project;
        let fresh = super::open::Fresh { ledger, ids, id, layer, baseline: 0 };
        let handle = Self::assemble(s, name, fresh, Persistence::File, &pages)?;
        let mut line = format!("A project that had no file yet was opened again, with {kept} change{}.", if kept == 1 { "" } else { "s" });
        if let Some((i, e)) = &failure {
            let why = format!("{} of its changes could not be applied: {e}", n - i);
            line = format!("{line} {}", set_aside_copy(&untitled.path, &why, true));
        }
        if let Some(cut) = &untitled.found.cut {
            line = format!("{line} {}", set_aside_copy(&untitled.path, cut, true));
        }
        let journal = Kept { path: untitled.path.clone(), found: untitled.found.clone(), kept, in_settings: true, lock: untitled.lock.take() };
        handle.configure(s, |p| {
            p.display.view_settings = settings;
            p.journal_resume(BroughtBack { kept: Some(journal), changes: kept, line: Some(line.clone()), ..BroughtBack::default() });
        })?;
        Ok((handle, line))
    }
}
