//! Project files on disk (native only).
//!
//! - **Open** takes the writer lock (`<file>.lock`); redb's own lock is taken too.
//!   If another session holds the lock, the file opens read-only and follows nothing: a second
//!   opener reads the last committed state. A lock left by a session that crashed is reclaimed
//!   and reported. redb's quick-repair makes reopening after a crash fast.
//! - **A damaged file** is never written, not even by redb's repair: one that does not open as it is has the repair
//!   tried on a copy in memory first. It opens read-only at the newest state that can be proved
//!   ([`Project::open_sound`]). A file that another session saved while it was read is opened again before it is
//!   called damaged.
//! - **A file of an older release** is brought up to date, with the old one kept beside it ([`older`]).
//! - **Save** checks that the file at the path is still the one opened (its identity), then
//!   writes one redb transaction ([`Project::save`]).
//! - **Save As** (and the first save) writes a temporary file beside the target (a copy of the
//!   current file's rows, then the pending transactions), compacts it, renames it over the
//!   target and flushes the folder; the previous file's lock is released only after that.
//! - **A drive that went away** ended every handle on it, the lock too, and another session may have taken the file
//!   since. Every save asks the lock first. After a save that failed the file is opened again ([`DiskAgain`]): the lock
//!   first, then a new handle, and nothing is written until the file is seen to be as this session left it. If it is
//!   not, it is never written to again, and Save As keeps the work ([`DiskProject::taken`]).

mod older;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ecad_model::{Ledger, ProjectId, RecordedTx};
use ecad_store::FileIdentity;
use ecad_store::db::Database;
use ecad_store::disk::{self, LockAttempt, WriterLock};

use super::chain::Hash;
use super::journal::{self, FileHead, JournalError};
use super::project::{OpenError, Opened, Prepared, Project, Report, SaveError, Saved, Written};
use super::schema::{BranchId, DEFAULT_SNAPSHOT_EVERY};
use super::store::{Store, StoreError};

pub use older::Updated;

/// Why a project cannot be saved to its own file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadOnly {
    /// Damage was found on open; the file is preserved as it is (see the open report).
    Damaged,
    /// The history before the snapshot opened does not read, or does not give the drawing the file holds
    /// ([`super::project::HistoryCheck`]).
    HistoryDamaged,
    /// Another session is editing the file (it holds the writer lock).
    Locked {
        /// What that session recorded about itself; always `None` where the system cannot show
        /// it ([`ecad_store::disk::HOLDER_SHOWN`]: not on Windows).
        holder: Option<String>,
    },
    /// No writer lock could be taken (for example the folder cannot be written), so nothing is
    /// known about other sessions; this is not another session editing.
    NoLock(String),
    /// The file itself cannot be opened for writing (a read-only file, or one this user may not
    /// change).
    NotWritable(String),
    /// The file holds words this build does not know in values that stay text,
    /// or `meta` names it does not read: each names the word, the setting or name, and where
    /// it is. The file is kept as it is.
    UnknownWords(Vec<ecad_model::document::strict::UnknownWord>),
    /// It is from an older release, and the file brought up to date could not be written: why. The file is as it was.
    NotUpdated(String),
}

/// Most unknown words a read-only message names; the rest are counted.
pub(crate) const MAX_WORDS_SHOWN: usize = 3;

impl std::fmt::Display for ReadOnly {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReadOnly::Damaged => f.write_str("the file is damaged and is kept exactly as it is"),
            ReadOnly::HistoryDamaged => {
                f.write_str("the file is damaged and is kept exactly as it is: its history does not lead to the drawing it holds")
            }
            ReadOnly::Locked { .. } => f.write_str("another window has this project open"),
            ReadOnly::NoLock(e) => write!(f, "no writer lock could be taken ({e}), so it cannot be saved safely"),
            ReadOnly::NotWritable(e) => write!(f, "the file cannot be written ({e})"),
            ReadOnly::NotUpdated(e) => {
                write!(f, "it is from an older ECADCraft and could not be brought up to date in its folder ({e}), so nothing was written there")
            }
            ReadOnly::UnknownWords(words) => {
                f.write_str("it holds words this version does not know, and is kept exactly as it is: ")?;
                let shown: Vec<String> = words.iter().take(MAX_WORDS_SHOWN).map(ToString::to_string).collect();
                f.write_str(&shown.join("; "))?;
                match words.len().saturating_sub(MAX_WORDS_SHOWN) {
                    0 => Ok(()),
                    more => write!(f, "; and {more} more"),
                }
            }
        }
    }
}

/// A ledger whose one step makes the project `ledger` holds now: no undo, branches or named versions, and no underlay
/// whose kept drawing is lost. A picture that `ledger` cannot read any more comes from `read`.
fn without_history(ledger: &Ledger, read: Option<&Project>) -> Result<Ledger, DiskError> {
    let cannot = |e: ecad_model::ModelError| DiskError::BeforeReplacement { error: e.to_string() };
    let mut doc = std::borrow::Cow::Borrowed(ledger.document());
    let mut whole = Ledger::new(disk::now_secs());
    for (id, underlay) in ledger.document().underlays() {
        match ledger.asset(&underlay.dxf) {
            Some(asset) => whole.keep_asset(underlay.dxf, asset),
            None => ecad_model::Op::DeleteUnderlay { id: *id, underlay: Box::new(underlay.clone()) }.apply(doc.to_mut()).map_err(cannot)?,
        }
    }
    // An image or a part view that is lost keeps its object, without a picture.
    for hash in ledger.document().pictures() {
        let sound = |a: &ecad_model::objects::underlay::Asset| super::schema::asset_hash(&a.bytes) == hash.0;
        let read = || read?.history().asset(&hash).ok().flatten();
        if let Some(asset) = ledger.asset(&hash).filter(sound).or_else(|| read().filter(sound)) {
            whole.keep_asset(hash, asset);
        }
    }
    let ops = ecad_model::document::diff::ops_between(&ecad_model::Document::default(), &doc, &|_| true);
    whole.commit(ecad_model::Author::User, "Rescued from a damaged file", ops).map_err(cannot)?;
    Ok(whole)
}

/// What a writer records in the lock file about itself, stamped with ecad-store's clock.
pub fn holder_record(writer: &str) -> String {
    disk::holder_record(writer, disk::now_secs())
}

/// redb's file magic: every project file starts with it.
pub const MAGIC: &[u8] = b"redb";

/// Whether the file at `path` starts like a project file (a redb database). A file that cannot
/// be read is an error; opening reports what is wrong with one that does start like a project.
///
/// # Errors
/// The file cannot be read.
pub fn starts_like_project(path: &Path) -> std::io::Result<bool> {
    Ok(disk::read_head(path, MAGIC.len())?.starts_with(MAGIC))
}

/// Why opening or saving on disk did not complete. The in-memory project is then unchanged and
/// nothing more is acknowledged than before.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DiskError {
    #[error("could not open {path}: {error}")]
    Open { path: String, error: OpenFailure },
    #[error("{path} is open in another window, so nothing was written to it")]
    TargetLocked { path: String },
    #[error("there is a file at {0} already, and it was left as it is")]
    NameTaken(String),
    #[error("every name like {0} is taken; use Save As with another name")]
    NoNameLeft(String),
    #[error("the file could not be written ({error}); the existing file is unchanged")]
    BeforeReplacement { error: String },
    #[error("written, but the system could not confirm the change is durable ({0}); save again")]
    Unconfirmed(String),
    #[error("the file at {0} was replaced, moved or removed by something else; nothing was written; use Save As")]
    Replaced(String),
    #[error("the folder of {0} cannot be reached: its drive is away, or the folder was moved or deleted")]
    Away(String),
    #[error("could not check that {path} is still the file this project opened ({error}); try again")]
    CannotCheck { path: String, error: String },
    #[error("the connection to {0} was lost, so nothing was written")]
    LockLost(String),
    #[error("another session has had {0} open since its drive was away, so nothing is written to it until that session closes it")]
    HeldSince(String),
    #[error("{0} was changed by somebody else while its drive was away, so nothing more is written to it: Save As keeps your work as a copy")]
    ChangedAway(String),
    #[error("this project was opened read-only because {0}; use Save As to save a copy")]
    ReadOnly(String),
    #[error("{0}")]
    Save(#[from] SaveError),
}

/// Why a file on disk could not be opened at all: the variants are the person's choices (find the file, ask
/// for access, use the ECAD that saved it, give up on a damaged file).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OpenFailure {
    /// There is no file at the path.
    #[error("there is no file there")]
    NoFile,
    /// The container did not open: access refused, held by another process, or damaged.
    #[error("{0}")]
    Store(#[from] StoreError),
    /// The container opened but the project in it did not: damaged, or of another version.
    #[error("{0}")]
    Project(#[from] OpenError),
}

fn show(p: &Path) -> String {
    p.display().to_string()
}

/// Why the project file at `path` cannot be looked at, where `e` came of trying: its folder is out of reach, or it is
/// not there though its folder is.
fn out_of_sight(path: &Path, e: &std::io::Error) -> DiskError {
    if !disk::is_folder(&disk::parent_dir(path)) {
        DiskError::Away(show(path))
    } else if e.kind() == std::io::ErrorKind::NotFound {
        DiskError::Replaced(show(path))
    } else {
        DiskError::CannotCheck { path: show(path), error: e.to_string() }
    }
}

/// A project opened from disk.
#[derive(Debug)]
pub struct OpenedDisk {
    pub project: DiskProject,
    pub ledger: Ledger,
    pub report: Report,
    /// A lock file left by a session that ended without releasing it, reclaimed on open.
    pub reclaimed_lock: Option<String>,
    /// It was a file of an older release.
    pub updated: Option<Updated>,
}

/// A project file on disk, with its writer lock. A clone shares both, for a copy of the file made on another thread.
#[derive(Debug, Clone)]
pub struct DiskProject {
    path: PathBuf,
    project: Project,
    /// Dropped after `project`, so redb's handle closes before the lock is released.
    lock: Option<Arc<WriterLock>>,
    identity: Option<Arc<FileIdentity>>,
    read_only: Option<ReadOnly>,
    history_damaged: bool,
    /// Save As renamed the file into place, but the folder flush failed: nothing it wrote is
    /// acknowledged until a later Save confirms it.
    unconfirmed: bool,
    /// The head the last save made would give the file. A drive that goes in the middle of it leaves the file with
    /// that head or the one before, and nobody to say which.
    sent: Option<(u64, Hash)>,
    /// The file was changed by somebody else while its drive was away.
    taken: bool,
}

/// A save of a file on disk, made and not written yet.
#[derive(Debug)]
pub struct DiskSave {
    path: PathBuf,
    identity: Option<Arc<FileIdentity>>,
    unconfirmed: bool,
    lock: Option<Arc<WriterLock>>,
    store: Arc<Store>,
    /// `None` when there is nothing after the file's head (an unconfirmed Save As is still confirmed).
    rows: Option<Prepared>,
}

/// A save that is in the file, to be told to the project ([`DiskProject::finish_save`]).
#[derive(Debug)]
pub struct DiskWritten(Option<Written>);

// A save is written on a thread of its own.
const _: fn() = || {
    fn send<T: Send>() {}
    send::<DiskSave>();
    send::<DiskWritten>();
    send::<DiskAgain>();
    send::<DiskBack>();
    send::<DiskCopy>();
    send::<DiskCopied>();
};

/// A Save As, to be written on any thread ([`DiskProject::copy_as`], or [`DiskCopy::first`] for a project with no file):
/// the project as it is now. What is changed meanwhile is put on top when it is taken ([`DiskCopied::take`]).
#[derive(Debug)]
pub struct DiskCopy {
    from: Option<DiskProject>,
    path: PathBuf,
    project: ProjectId,
    ledger: Ledger,
    created_ms: Option<u64>,
    writer: String,
    /// The first name like `path` that no file has ([`DiskCopy::in_free_name`]).
    free_name: bool,
}

/// How many files of one name are looked past for a free number.
const MOST_SAME_NAMES: u32 = 999;

/// `path`, and for `n` over 1 the same with a number: `Panel 2.ecadproj`.
fn numbered(path: &Path, n: u32) -> PathBuf {
    let (Some(stem), 2..) = (path.file_stem(), n) else { return path.to_path_buf() };
    let ending = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    path.with_file_name(format!("{} {n}{ending}", stem.to_string_lossy()))
}

/// A new file that is whole and in its place.
#[derive(Debug)]
pub struct DiskCopied {
    file: DiskProject,
    ledger: Ledger,
    /// The step it was made at.
    made_at: u64,
    history_lost: bool,
    unconfirmed: Option<String>,
}

/// What a project goes on with after a Save As.
#[derive(Debug)]
pub struct DiskTaken {
    pub file: DiskProject,
    /// The new file has the drawing without its earlier history: the ledger was replaced.
    pub history_lost: bool,
    /// Why the new file is not known to be on the disk, if it is not.
    pub unconfirmed: Option<String>,
}

impl DiskCopy {
    /// The first file of the project `ledger` holds.
    pub fn first(path: &Path, project: ProjectId, ledger: &Ledger, created_ms: Option<u64>, writer: &str) -> Self {
        Self { from: None, path: path.to_path_buf(), project, ledger: ledger.clone(), created_ms, writer: writer.to_string(), free_name: false }
    }

    /// Replace no file: where one has the name, or another session is making one of it, the new file gets a number.
    /// Only for a project with no file ([`DiskCopy::first`]).
    #[must_use]
    pub fn in_free_name(self) -> Self {
        Self { free_name: true, ..self }
    }

    /// Write the new file ([`DiskProject::save_as`]). The project's own file is only read.
    ///
    /// # Errors
    /// As [`DiskProject::save_as`], or [`DiskError::NoNameLeft`]; nothing is left at the new place then, and what was there is unchanged.
    pub fn write(self) -> Result<DiskCopied, DiskError> {
        let Self { from, path, project, mut ledger, created_ms, writer, free_name } = self;
        let last = |l: &Ledger| l.log().last().map(|t| t.id);
        let (made_at, was) = (ledger.head(), last(&ledger));
        let (file, unconfirmed) = match from {
            Some(mut file) => {
                let unconfirmed = file.save_as(&path, &mut ledger, created_ms, &writer)?;
                (file, unconfirmed)
            }
            None if free_name => first_free(&path, |p| DiskProject::create_new(p, project, &mut ledger, created_ms, &writer))?,
            None => DiskProject::create(&path, project, &mut ledger, None, created_ms, &writer)?,
        };
        let history_lost = last(&ledger) != was;
        Ok(DiskCopied { file, ledger, made_at, history_lost, unconfirmed })
    }
}

/// What `make` makes at `path`, or with the first number whose name no file has and no other session is making.
fn first_free<T>(path: &Path, mut make: impl FnMut(&Path) -> Result<T, DiskError>) -> Result<T, DiskError> {
    for p in (1..=MOST_SAME_NAMES).map(|n| numbered(path, n)).filter(|p| !disk::exists(p)) {
        match make(&p) {
            Err(DiskError::NameTaken(_) | DiskError::TargetLocked { .. }) => {}
            made => return made,
        }
    }
    Err(DiskError::NoNameLeft(show(path)))
}

impl DiskCopied {
    /// Where the new file is.
    pub fn path(&self) -> &Path {
        self.file.path()
    }

    /// Go on in the new file with `ledger`, the project the copy was made of with what was changed since. That is not in
    /// the file yet. Without its history the ledger is replaced, and what was changed since is one step after the first.
    ///
    /// # Errors
    /// `ledger` is not the project the copy was made of.
    pub fn take(self, ledger: &mut Ledger) -> Result<DiskTaken, DiskError> {
        let Self { file, ledger: copied, made_at, history_lost, unconfirmed } = self;
        if history_lost {
            let mut whole = copied;
            if ledger.head() > made_at {
                let now = without_history(ledger, None)?;
                for (hash, asset) in now.kept_assets() {
                    whole.keep_asset(*hash, asset.clone());
                }
                let ops = ecad_model::document::diff::ops_between(whole.document(), now.document(), &|_| true);
                if !ops.is_empty() {
                    whole
                        .commit(ecad_model::Author::User, "Changed while the file was copied", ops)
                        .map_err(|e| DiskError::Unconfirmed(e.to_string()))?;
                }
            }
            *ledger = whole;
        } else {
            if let Some(h) = copied.history() {
                ledger.set_history(h.clone());
            }
            ledger.mark_persisted(copied.persisted()).map_err(|e| DiskError::Unconfirmed(e.to_string()))?;
        }
        Ok(DiskTaken { file, history_lost, unconfirmed })
    }
}

impl DiskSave {
    /// Whether it holds anything to write.
    pub fn is_empty(&self) -> bool {
        self.rows.is_none() && !self.unconfirmed
    }

    /// Check that the file at the path is still the one opened, then write the save, durable when this returns.
    ///
    /// # Errors
    /// [`DiskError`]; the file is then as it was.
    pub fn write(self) -> Result<DiskWritten, DiskError> {
        match (&self.identity, disk::retry_transient(|| FileIdentity::at(&self.path))) {
            (Some(ours), Ok(now)) if **ours == now => {}
            (_, Err(e)) => return Err(out_of_sight(&self.path, &e)),
            _ => return Err(DiskError::Replaced(show(&self.path))),
        }
        // Last, so that as little as can be happens between this and the write. What still slips in between has to
        // get past the check of the branch head, made in the write transaction itself.
        if !self.lock.as_ref().is_some_and(|l| l.held()) {
            return Err(DiskError::LockLost(show(&self.path)));
        }
        if self.unconfirmed {
            disk::settle_entry(&self.path).map_err(|e| {
                DiskError::Unconfirmed(format!("the earlier Save As is still not confirmed durable ({e}); the new changes were not written"))
            })?;
        }
        let written = self.rows.map(Prepared::write).transpose().map_err(|e| {
            let gone = !disk::is_folder(&disk::parent_dir(&self.path));
            if gone { DiskError::Away(show(&self.path)) } else { e.into() }
        })?;
        // The save is whole: the file goes back to a read handle, so closing it later writes nothing new, and
        // another program may read or copy it.
        self.store.settle();
        Ok(DiskWritten(written))
    }
}

/// A project file to be opened again after a write of it failed: its drive may have gone and come back, which ends
/// every handle on it and hands the lock to whoever asks next. Made where the project is ([`DiskProject::again`]), run
/// on any thread, and told to [`DiskProject::back`].
#[derive(Debug)]
pub struct DiskAgain {
    path: PathBuf,
    lock: Option<Arc<WriterLock>>,
    identity: Option<Arc<FileIdentity>>,
    store: Arc<Store>,
    project: ProjectId,
    branch: BranchId,
    head: (u64, Hash),
    sent: Option<(u64, Hash)>,
    writer: String,
}

/// A file opened again, under its lock, at a head this session gave it.
#[derive(Debug)]
pub struct DiskBack {
    lock: Arc<WriterLock>,
    identity: Arc<FileIdentity>,
    /// The project as the file has it now, unless nothing can have changed.
    project: Option<Box<Project>>,
    /// What the journal beside the file holds after the file's head.
    beside: Vec<RecordedTx>,
}

impl DiskAgain {
    /// Take the lock, unless this session has it still; then open the file again and see that it is the same project
    /// at a head this session wrote. Nothing is written to it.
    ///
    /// # Errors
    /// [`DiskError::HeldSince`]: another session has the lock. [`DiskError::ChangedAway`]: the file or the journal
    /// beside it is not as this session left it. Otherwise the file cannot be reached or read yet. A lock taken here is
    /// let go again.
    pub fn open(self) -> Result<DiskBack, DiskError> {
        let cannot = |error: String| DiskError::CannotCheck { path: show(&self.path), error };
        let changed = || DiskError::ChangedAway(show(&self.path));
        let there = || match disk::retry_transient(|| FileIdentity::at(&self.path)) {
            Ok(now) => Ok(Arc::new(now)),
            Err(e) => Err(out_of_sight(&self.path, &e)),
        };
        // No lock for a file that is not there.
        there()?;
        let kept = self.lock.filter(|l| l.held());
        let lost = kept.is_none();
        let lock = match kept {
            Some(l) => l,
            None => match WriterLock::try_acquire(&self.path, &holder_record(&self.writer)) {
                Ok(LockAttempt::Acquired { lock, .. }) => Arc::new(lock),
                Ok(LockAttempt::HeldByOther { .. }) => return Err(DiskError::HeldSince(show(&self.path))),
                Err(e) => return Err(cannot(e.to_string())),
            },
        };
        let identity = there()?;
        // Without a break in the lock the file is the one opened, or it was replaced behind the lock's back. After one
        // its content decides.
        if !lost && self.identity.as_ref() != Some(&identity) {
            return Err(DiskError::Replaced(show(&self.path)));
        }
        self.store.renew().map_err(|e| cannot(e.to_string()))?;
        let r = self.store.reader().map_err(|e| cannot(e.to_string()))?;
        let unread = |e: OpenError| match e {
            OpenError::Store(e) => cannot(e.to_string()),
            _ => changed(),
        };
        if super::project::project_id(&r).map_err(unread)? != self.project {
            return Err(changed());
        }
        let row = r.branch(self.branch).map_err(|e| cannot(e.to_string()))?;
        let Some(head) = row.and_then(|b| Some((b.head.seq, b.head.hash().ok()?))) else { return Err(changed()) };
        let names = r.names(self.branch).map_err(|e| cannot(e.to_string()))?;
        drop(r);
        if head != self.head && Some(head) != self.sent {
            return Err(changed());
        }
        if !lost && head == self.head {
            return Ok(DiskBack { lock, identity, project: None, beside: Vec::new() });
        }
        let opened = Project::open_shared(&self.store, &self.writer).map_err(unread)?;
        if opened.report.damage.is_some() || opened.project.branch() != self.branch || opened.project.head() != head {
            return Err(changed());
        }
        let at = FileHead { project: self.project, branch: self.branch.0, seq: head.0, chain: head.1, names };
        let beside = journal::beside(&self.path);
        let beside = match journal::read(&beside, &at) {
            Ok(None) => Vec::new(),
            Ok(Some(found)) if found.cut.is_none() => found.txs,
            Err(JournalError::Io(e)) => return Err(cannot(e)),
            // Broken off while it was made: nothing in it, and only this session made one.
            Err(JournalError::Header) if disk::len(&beside).is_ok_and(|n| n < journal::MAX_HEADER as u64) => Vec::new(),
            Ok(Some(_)) | Err(_) => return Err(changed()),
        };
        Ok(DiskBack { lock, identity, project: Some(Box::new(opened.project)), beside })
    }
}

/// The first bytes of the file, in which the storage engine names the state the file is in: every save changes them.
const HEAD: usize = 320;

/// How often a file that another session saves meanwhile is opened again.
const OPENS: u32 = 5;

/// What `open` gives. One that is not `whole` counts only when `head` is what it was before: a save by another session
/// in between writes over pages that were being read, and a sound file would look damaged. Then the file is opened
/// again; `None` when it was saved during every one of [`OPENS`] tries.
fn at_one_moment<T>(head: impl Fn() -> Option<Vec<u8>>, mut open: impl FnMut() -> T, whole: impl Fn(&T) -> bool) -> Option<T> {
    let mut before = head();
    for _ in 0..OPENS {
        let opened = open();
        if whole(&opened) {
            return Some(opened);
        }
        let after = head();
        if after == before {
            return Some(opened);
        }
        before = after;
    }
    None
}

impl DiskProject {
    /// Open the project file at `path`. `seed` seeds IDs allocated after opening.
    ///
    /// # Errors
    /// [`DiskError::Open`] with its [`OpenFailure`]: no file, a container that does not open, or a project
    /// that does not.
    pub fn open(path: &Path, seed: u64, writer: &str) -> Result<OpenedDisk, DiskError> {
        Self::open_as(path, seed, writer, false)
    }

    /// [`DiskProject::open`] without taking the writer lock or opening the database for
    /// writing: the file is never changed, not even redb's own bookkeeping (an agent with writes
    /// off). A file that needs recovery after a crash is refused until a writer opens it.
    ///
    /// # Errors
    /// As [`DiskProject::open`].
    pub fn open_read_only(path: &Path, seed: u64, writer: &str) -> Result<OpenedDisk, DiskError> {
        Self::open_as(path, seed, writer, true)
    }

    fn open_as(path: &Path, seed: u64, writer: &str, reading: bool) -> Result<OpenedDisk, DiskError> {
        let whole = |o: &Result<OpenedDisk, DiskError>| o.as_ref().is_ok_and(|o| o.report.damage.is_none());
        let opened = at_one_moment(|| disk::read_head(path, HEAD).ok(), || Self::open_once(path, seed, writer, reading), whole)
            .unwrap_or_else(|| Err(DiskError::Open { path: show(path), error: StoreError::Busy.into() }));
        match opened {
            Err(DiskError::Open { path: shown, error: OpenFailure::Project(OpenError::OtherVersion(from)) }) => {
                match crate::dev::upgrades_for(path).after(from.file) {
                    Some(upgrades) => older::open(path, seed, writer, reading, from, upgrades),
                    None => Err(DiskError::Open { path: shown, error: OpenFailure::Project(from.into()) }),
                }
            }
            opened => opened,
        }
    }

    fn open_once(path: &Path, seed: u64, writer: &str, reading: bool) -> Result<OpenedDisk, DiskError> {
        let open_err = |e: OpenFailure| DiskError::Open { path: show(path), error: e };
        if !ecad_store::disk::is_file(path) {
            return Err(open_err(OpenFailure::NoFile));
        }
        let attempt = if reading { Ok(LockAttempt::HeldByOther { holder: None }) } else { WriterLock::try_acquire(path, &holder_record(writer)) };
        let (mut lock, mut read_only, reclaimed) = match attempt {
            Ok(LockAttempt::Acquired { lock, leftover }) => (Some(lock), None, leftover),
            Ok(LockAttempt::HeldByOther { .. }) if reading => (None, Some(ReadOnly::NotWritable("it was opened for reading only".into())), None),
            Ok(LockAttempt::HeldByOther { holder }) => (None, Some(ReadOnly::Locked { holder }), None),
            Err(e) => (None, Some(ReadOnly::NoLock(e.to_string())), None),
        };
        let as_is = |reading: bool| if reading { Store::open(path, false) } else { Store::open_as_is(path) };
        // The file as it is, or a copy in memory of one that does not open so because it is damaged.
        let mut copy = None;
        let store = match as_is(lock.is_none()) {
            Ok(s) => s,
            Err(StoreError::Busy) if lock.is_some() => {
                // redb's lock is held by a program that does not take ours (a tool).
                lock = None;
                read_only = Some(ReadOnly::Locked { holder: None });
                Store::open(path, false).map_err(|e| open_err(e.into()))?
            }
            Err(e @ StoreError::Denied(_)) if lock.is_some() => {
                lock = None;
                read_only = Some(ReadOnly::NotWritable(e.to_string()));
                Store::open(path, false).map_err(|e| open_err(e.into()))?
            }
            Err(e @ (StoreError::Busy | StoreError::Denied(_))) => return Err(open_err(e.into())),
            // Held by another session, it may be in the middle of a save.
            Err(e) if lock.is_none() && !reading => return Err(open_err(e.into())),
            Err(e) => {
                // Not closed cleanly, or damaged: the repair is tried on a copy, so a damaged file is not written to.
                let Ok(bytes) = disk::read(path) else { return Err(open_err(e.into())) };
                match Store::from_bytes(bytes.clone()).map_err(OpenError::Store).and_then(|s| Project::open(s, seed, writer)) {
                    Ok(o) if o.report.damage.is_none() => {
                        if reading {
                            return Err(open_err(e.into()));
                        }
                        Store::open(path, true).map_err(|e| open_err(e.into()))?
                    }
                    Err(e @ (OpenError::Unsupported(_) | OpenError::OtherVersion(_))) => return Err(open_err(e.into())),
                    _ => match Store::from_bytes(bytes.clone()) {
                        Ok(s) => {
                            copy = Some(bytes);
                            s
                        }
                        Err(e) => return Err(open_err(OpenError::NothingSound(e.to_string()).into())),
                    },
                }
            }
        };
        let identity = match disk::retry_transient(|| FileIdentity::at(path)) {
            Ok(id) => Some(Arc::new(id)),
            Err(e) => {
                read_only =
                    read_only.or(Some(ReadOnly::NotWritable(format!("its identity could not be read ({e}), so a replacement could not be noticed"))));
                None
            }
        };
        let again = || match &copy {
            Some(bytes) => Store::from_bytes(bytes.clone()),
            None => Store::open(path, false),
        };
        // One that was not closed cleanly was read whole, and is open for writing or is a copy by now.
        let as_it_is = copy.is_none() && !store.repaired();
        let ours = lock.is_some();
        let unwritable = || if as_it_is { Store::unwritable(path, ours) } else { None };
        let opened = Project::open_sound(store, &again, &unwritable, seed, writer);
        // A drive that went away while the file was read says nothing about the file.
        if !matches!(&opened, Ok(o) if o.report.damage.is_none())
            && let Err(e) = disk::read_head(path, MAGIC.len())
        {
            return Err(open_err(StoreError::Engine(e.to_string()).into()));
        }
        let Opened { mut project, ledger, report, unknown_words } = opened.map_err(|e| open_err(e.into()))?;
        if report.damage.is_some() {
            read_only = read_only.or(Some(ReadOnly::Damaged));
        }
        if !unknown_words.is_empty() {
            read_only = read_only.or(Some(ReadOnly::UnknownWords(unknown_words)));
        }
        if let Some(r) = &read_only {
            project.set_read_only(r.to_string());
        }
        let me = Self {
            path: path.to_path_buf(),
            project,
            lock: lock.map(Arc::new),
            identity,
            read_only,
            history_damaged: false,
            unconfirmed: false,
            sent: None,
            taken: false,
        };
        Ok(OpenedDisk { project: me, ledger, report, reclaimed_lock: reclaimed, updated: None })
    }

    /// Write a project to `path` as a new file (the first save, or Save As): take the target's
    /// lock, write a temporary file (`from`'s rows, if given, then `ledger`'s transactions after
    /// them; otherwise `ledger`'s whole history), compact it, flush it once, rename it over `path`, flush the
    /// folder, and open it. Only a confirmed write is acknowledged in `ledger`.
    ///
    /// # Errors
    /// [`DiskError::TargetLocked`]; [`DiskError::BeforeReplacement`] when a step before the
    /// rename failed (an existing file at `path` is unchanged; the temporary file is removed).
    pub fn create(
        path: &Path, project: ProjectId, ledger: &mut Ledger, from: Option<&Project>, created_ms: Option<u64>, writer: &str,
    ) -> Result<(Self, Option<String>), DiskError> {
        Self::create_at(path, project, ledger, from, created_ms, writer, true)
    }

    /// [`DiskProject::create`] for a project with no file, where no file is.
    ///
    /// # Errors
    /// As [`DiskProject::create`]; [`DiskError::NameTaken`] when a file is there, also one that came while this one was written.
    pub fn create_new(
        path: &Path, project: ProjectId, ledger: &mut Ledger, created_ms: Option<u64>, writer: &str,
    ) -> Result<(Self, Option<String>), DiskError> {
        Self::create_at(path, project, ledger, None, created_ms, writer, false)
    }

    fn create_at(
        path: &Path, project: ProjectId, ledger: &mut Ledger, from: Option<&Project>, created_ms: Option<u64>, writer: &str, replace: bool,
    ) -> Result<(Self, Option<String>), DiskError> {
        // Each failure names its step where it happens; the person is told only that the file was not written.
        let before = |_step: &'static str, error: String| DiskError::BeforeReplacement { error };
        let lock = match WriterLock::try_acquire(path, &holder_record(writer)) {
            Ok(LockAttempt::Acquired { lock, .. }) => lock,
            Ok(LockAttempt::HeldByOther { .. }) => return Err(DiskError::TargetLocked { path: show(path) }),
            Err(e) => return Err(before("taking the file's writer lock", e.to_string())),
        };
        // Another session may have made it before the lock was free.
        if !replace && disk::exists(path) {
            return Err(DiskError::NameTaken(show(path)));
        }
        let every = from.map_or(DEFAULT_SNAPSHOT_EVERY, Project::snapshot_every);
        let fill = |temp: &Path| -> Result<(), DiskError> {
            let store = Store::create_unflushed(temp).map_err(|e| before("creating the temporary file", e.to_string()))?;
            match from {
                Some(src) => {
                    let r = src.store().reader().map_err(|e| before("reading the current file", e.to_string()))?;
                    let mut w = store.writer().map_err(|e| before("writing the temporary file", e.to_string()))?;
                    // The rows after the head this session knows are damaged, or of somebody who has the file since.
                    let now = r.branch(src.branch()).map_err(|e| before("reading the current file", e.to_string()))?;
                    let ours = now.is_some_and(|b| b.head.seq == src.head().0 && b.head.hash().ok() == Some(src.head().1));
                    let rescue = src.read_only().is_some() || !ours;
                    let cut = rescue.then(|| (src.branch(), src.head().0));
                    w.copy_all(&r, cut).map_err(|e| before("copying the history", e.to_string()))?;
                    if rescue {
                        src.write_rescue(&mut w, &r).map_err(|e| before("copying the history", e.to_string()))?;
                    }
                    // The new file opens on the branch shown: a read-only session's switch
                    // wrote no `meta.active`, and the pending transactions are that branch's.
                    w.set_meta("active", &serde_json::json!(src.branch().hex())).map_err(|e| before("writing the temporary file", e.to_string()))?;
                    w.commit().map_err(|e| before("writing the temporary file", e.to_string()))?;
                    drop(r);
                    // A branch that is not shown can have lost its list of names unseen.
                    super::project::mend_names(&store).map_err(|e| before("copying the history", e.to_string()))?;
                    let mut copy = Project::open(store, 0, writer).map_err(|e| before("opening the temporary file", e.to_string()))?.project;
                    let pending = copy.prepare_save(ledger).map_err(|e| before("adding the latest changes", e.to_string()))?;
                    pending.map(Prepared::write).transpose().map_err(|e| before("adding the latest changes", e.to_string()))?;
                }
                None => {
                    let (p, _) = Project::create(store, project, ledger, created_ms, writer, every)
                        .map_err(|e| before("writing the temporary file", e.to_string()))?;
                    drop(p);
                }
            }
            Ok(())
        };
        let check = |temp: &Path| {
            if from.is_some_and(Project::salvaged) {
                // Copied from a damaged file: it is sound only if every step and snapshot in it is, and it opens whole.
                let copy = Store::open(temp, false).map_err(|e| before("checking the copy", e.to_string()))?;
                let found = super::verify::verify(&copy);
                if !found.ok {
                    return Err(before("checking the copy", found.lines.join("; ")));
                }
                let opened = Project::open(copy, 0, writer).map_err(|e| before("checking the copy", e.to_string()))?;
                if let Some(d) = opened.report.damage {
                    return Err(before("checking the copy", d.detail));
                }
            }
            Ok(())
        };
        Database::write_whole(path, replace, fill, check, |e| match e.kind() {
            std::io::ErrorKind::AlreadyExists if !replace => DiskError::NameTaken(show(path)),
            _ => before("putting the file in its place", e.to_string()),
        })?;
        let synced = disk::settle_entry(path);
        let store = Store::open(path, true).map_err(|e| DiskError::Unconfirmed(e.to_string()))?;
        let Opened { project: opened, .. } = Project::open(store, 0, writer).map_err(|e| DiskError::Unconfirmed(e.to_string()))?;
        let identity = disk::retry_transient(|| FileIdentity::at(path)).ok().map(Arc::new);
        // The history before the ledger's base is now read from the new file.
        if from.is_some() {
            ledger.set_history(opened.history());
        }
        let mut me = Self {
            path: path.to_path_buf(),
            project: opened,
            lock: Some(Arc::new(lock)),
            identity,
            read_only: None,
            history_damaged: false,
            unconfirmed: false,
            sent: None,
            taken: false,
        };
        if let Err(e) = synced {
            // Bound to the new file, but nothing is acknowledged: the next Save confirms it.
            me.unconfirmed = true;
            return Ok((me, Some(e.to_string())));
        }
        ledger.mark_persisted(ledger.head()).map_err(|e| DiskError::Unconfirmed(e.to_string()))?;
        Ok((me, None))
    }

    /// Whether the last Save As is still not confirmed durable.
    pub fn unconfirmed(&self) -> bool {
        self.unconfirmed
    }

    /// Save the transactions after the file's head.
    ///
    /// # Errors
    /// [`DiskError`]; the in-memory project is unchanged and still unsaved.
    pub fn save(&mut self, ledger: &mut Ledger) -> Result<Saved, DiskError> {
        let written = self.prepare_save(ledger)?.write()?;
        self.finish_save(ledger, written)
    }

    /// Make the save of the transactions after the file's head, to be written on any thread
    /// ([`DiskSave::write`]) and then told to [`DiskProject::finish_save`]. Nothing is written here, and nothing
    /// else may write to the project until then ([`Project::prepare_save`]).
    ///
    /// # Errors
    /// The project is read-only, its file could not be read, or a transaction does not encode.
    pub fn prepare_save(&mut self, ledger: &mut Ledger) -> Result<DiskSave, DiskError> {
        if let Some(r) = &self.read_only {
            return Err(DiskError::ReadOnly(r.to_string()));
        }
        if self.taken {
            return Err(DiskError::ChangedAway(show(&self.path)));
        }
        let rows = self.project.prepare_save(ledger)?;
        self.sent = rows.as_ref().map(Prepared::head);
        Ok(DiskSave {
            path: self.path.clone(),
            identity: self.identity.clone(),
            unconfirmed: self.unconfirmed,
            lock: self.lock.clone(),
            store: self.project.store().clone(),
            rows,
        })
    }

    /// The file, to be opened again after a write of it failed ([`DiskAgain::open`]). `None` when it may not be
    /// written anyway.
    pub fn again(&self) -> Option<DiskAgain> {
        (self.read_only.is_none() && !self.taken).then(|| DiskAgain {
            path: self.path.clone(),
            lock: self.lock.clone(),
            identity: self.identity.clone(),
            store: self.project.store().clone(),
            project: self.project.project_id(),
            branch: self.project.branch(),
            head: self.project.head(),
            sent: self.sent,
            writer: self.project.writer().to_string(),
        })
    }

    /// Take the outcome of [`DiskAgain::open`]: go on with the file opened again, or never write to it again when
    /// somebody else changed it. The journal beside it counts too: one with a change `ledger` does not have is
    /// somebody else's.
    ///
    /// # Errors
    /// The file cannot be written now, or ([`DiskProject::taken`]) from here on.
    pub fn back(&mut self, ledger: &mut Ledger, back: Result<DiskBack, DiskError>) -> Result<(), DiskError> {
        let back = back.and_then(|b| {
            let ours =
                b.beside.iter().all(|tx| ledger.transaction(tx.seq).is_some_and(|own| crate::record::recorded(own).is_ok_and(|own| own == *tx)));
            if ours { Ok(b) } else { Err(DiskError::ChangedAway(show(&self.path))) }
        });
        let back = match back {
            Ok(b) => b,
            Err(e) => {
                if matches!(e, DiskError::ChangedAway(_)) {
                    self.taken = true;
                    self.project.refuse_writes(e.to_string());
                }
                return Err(e);
            }
        };
        self.lock = Some(back.lock);
        self.identity = Some(back.identity);
        if let Some(now) = back.project {
            self.project.follow(*now);
            ledger.set_history(self.project.history());
        }
        Ok(())
    }

    /// Whether somebody else changed the file while its drive was away: it is not written to any more, and Save As
    /// keeps the work.
    pub fn taken(&self) -> bool {
        self.taken
    }

    /// Whether Save As can bring the history along: it is sound, and the file can be read and still has it up to where
    /// this session left it.
    fn history_to_copy(&self) -> bool {
        if !self.project.salvaged() && self.lock.as_ref().is_some_and(|l| !l.held()) {
            // Its drive was away: the handle is dead, though the file may be there. If not, the read below says so.
            let _ = self.project.store().renew();
        }
        let (seq, chain) = self.project.head();
        !self.history_damaged && self.project.chain_of(self.project.branch(), seq).is_ok_and(|c| c == chain)
    }

    /// Whether the file was found damaged, while it was opened or since.
    fn damaged(&self) -> bool {
        self.project.salvaged() || self.history_damaged || self.project.store().halted().is_some()
    }

    /// What can be read of the file now that it is known to be damaged, when that is the state this session goes on from.
    fn read_again(&self) -> Option<Project> {
        if self.project.salvaged() {
            return None;
        }
        let again = || Store::open(&self.path, false);
        let read = Project::read_damaged(&again, self.project.writer()).ok()?.project;
        (read.branch() == self.project.branch() && read.head() == self.project.head()).then_some(read)
    }

    /// The save `written` is in the file: the project follows it and `ledger` is marked persisted up to it.
    ///
    /// # Errors
    /// `ledger` is not the ledger the save was made from.
    pub fn finish_save(&mut self, ledger: &mut Ledger, written: DiskWritten) -> Result<Saved, DiskError> {
        self.unconfirmed = false;
        if let Some(w) = written.0 {
            return Ok(self.project.finish_save(ledger, w)?);
        }
        let head = self.project.head().0;
        if head != ledger.persisted() {
            ledger.mark_persisted(head).map_err(|e| DiskError::Unconfirmed(e.to_string()))?;
        }
        Ok(Saved { first_seq: head.saturating_add(1), last_seq: head, ..Saved::default() })
    }

    /// Make a Save As `path` of the project as `ledger` has it now, to be written on any thread ([`DiskCopy::write`]).
    /// Nothing may write to this file until it is, since the copy is read from it.
    pub fn copy_as(&self, path: &Path, ledger: &Ledger, created_ms: Option<u64>, writer: &str) -> DiskCopy {
        let project = self.project.project_id();
        DiskCopy { from: Some(self.clone()), ..DiskCopy::first(path, project, ledger, created_ms, writer) }
    }

    /// Save As `path`: copy this file's history and the pending transactions to a new file and
    /// bind to it. Saving as the file already bound is a plain save. A read-only project can be
    /// saved as another file (how damaged or locked work is rescued). One whose history cannot be copied
    /// (it is damaged, or the file's drive is away or somebody else replaced it) is saved without it: `ledger` is then
    /// replaced by one whose only step makes the project as it is.
    ///
    /// # Errors
    /// As [`DiskProject::create`]; the project then stays bound to its previous file.
    pub fn save_as(&mut self, path: &Path, ledger: &mut Ledger, created_ms: Option<u64>, writer: &str) -> Result<Option<String>, DiskError> {
        if disk::same_path(path, &self.path) {
            self.save(ledger)?;
            return Ok(None);
        }
        let id = self.project.project_id();
        let mut made = None;
        if self.history_to_copy() {
            made = match Self::create(path, id, ledger, Some(&self.project), created_ms, writer) {
                Err(DiskError::BeforeReplacement { .. }) if self.damaged() => None,
                made => Some(made?),
            };
        }
        // Found damaged after it was opened: what can still be read of the file now stands for it.
        let read = (made.is_none() && self.damaged()).then(|| self.read_again()).flatten();
        if let Some(read) = &read {
            made = match Self::create(path, id, ledger, Some(read), created_ms, writer) {
                Err(DiskError::BeforeReplacement { .. }) => None,
                made => Some(made?),
            };
        }
        let (next, unconfirmed) = made.map_or_else(
            || {
                // Copied, damage would make the new file read-only too: what is shown is kept, as one step.
                let mut whole = without_history(ledger, read.as_ref())?;
                let made = Self::create(path, id, &mut whole, None, created_ms, writer)?;
                *ledger = whole;
                Ok::<_, DiskError>(made)
            },
            Ok,
        )?;
        *self = next;
        Ok(unconfirmed)
    }

    /// The file's path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The project in the file.
    pub fn project(&self) -> &Project {
        &self.project
    }

    /// The project in the file, to change its settings (the snapshot interval).
    pub fn project_mut(&mut self) -> &mut Project {
        &mut self.project
    }

    /// Why the project cannot be saved to its own file, if it cannot.
    pub fn read_only(&self) -> Option<&ReadOnly> {
        self.read_only.as_ref()
    }

    /// Open the project read-only for the unknown words the words check found on open,
    /// unless it is already read-only for another reason; when it is read-only for unknown
    /// `meta` names already, these words are added to them. Nothing when `words` is empty.
    pub fn refuse_unknown_words(&mut self, mut words: Vec<ecad_model::document::strict::UnknownWord>) {
        if words.is_empty() {
            return;
        }
        match self.read_only.take() {
            None => {}
            Some(ReadOnly::UnknownWords(mut found)) => {
                found.append(&mut words);
                words = found;
            }
            Some(other) => {
                self.read_only = Some(other);
                return;
            }
        }
        let r = ReadOnly::UnknownWords(words);
        self.project.set_read_only(r.to_string());
        self.read_only = Some(r);
    }

    /// The history of the file is damaged ([`super::project::HistoryCheck`]): nothing is written to it from here on, and
    /// Save As makes a file with what of it can still be proved. A project that is read-only already keeps its reason.
    pub fn refuse_damaged_history(&mut self) {
        self.history_damaged = true;
        let why = self.read_only.get_or_insert(ReadOnly::HistoryDamaged).to_string();
        self.project.refuse_writes(why);
    }

    /// The storage engine stopped at a damaged page since the file was opened, and will do nothing more with it: nothing is
    /// written to it from here on. Whether that is news.
    pub fn refuse_if_stopped(&mut self) -> bool {
        let news = self.read_only.is_none() && self.project.store().halted().is_some();
        if news {
            self.read_only = Some(ReadOnly::Damaged);
            self.project.refuse_writes(ReadOnly::Damaged.to_string());
        }
        news
    }

    /// Whether the history of the file was found damaged.
    pub fn history_damaged(&self) -> bool {
        self.history_damaged
    }

    /// The lock file, while this project holds the lock.
    pub fn lock_file(&self) -> Option<&Path> {
        self.lock.as_ref().map(|l| l.path())
    }

    /// The writer lock, while this project has one: what writes beside the file asks it first ([`WriterLock::held`]).
    pub fn lock(&self) -> Option<&Arc<WriterLock>> {
        self.lock.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    /// A file saved while it was read says nothing about damage until it was read at one moment.
    #[test]
    fn a_file_saved_while_it_is_read_is_read_again_before_it_is_called_damaged() {
        let (saves, opens) = (Cell::new(0), Cell::new(0));
        // Another session saves during the first `n` opens, and what is read meanwhile does not hold together.
        let open_during = |n: u32| {
            saves.set(0);
            opens.set(0);
            let open = || {
                opens.set(opens.get() + 1);
                let saved = opens.get() <= n;
                saves.set(saves.get() + u8::from(saved));
                if saved { Err("damaged") } else { Ok(()) }
            };
            at_one_moment(|| Some(vec![saves.get()]), open, |o| o.is_ok())
        };
        assert_eq!(open_during(1), Some(Ok(())));
        assert_eq!(open_during(u32::MAX), None, "never read at one moment, never called damaged");

        // Nobody saves: damage is damage, at the first reading.
        opens.set(0);
        let damaged = at_one_moment(|| Some(vec![0]), || opens.set(opens.get() + 1), |()| false);
        assert_eq!((damaged, opens.get()), (Some(()), 1));
    }
}
