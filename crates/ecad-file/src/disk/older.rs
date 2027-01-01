//! An older project file, brought up to date when it is opened ([`crate::update`]).
//!
//! - The new file is made and checked in memory. Only then is the folder written to: first a copy of the file as it was kept, on the disk
//!   under its own name, then the new file in the old one's place. Until that last step the old file is where it was, untouched.
//! - The recovery journal goes the same way: a copy beside the copy, its changes in the new file, and only then is it removed.
//! - Where nothing may be written (opened for reading, open in another session, a full disk, a folder or a file that cannot be written),
//!   nothing is: the project is shown from memory, read-only, and Save As makes a file of it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ecad_store::FileIdentity;
use ecad_store::db::Database;
use ecad_store::disk::{self, LockAttempt, WriterLock};

use super::{DiskError, DiskProject, HEAD, MOST_SAME_NAMES, OpenFailure, OpenedDisk, ReadOnly, at_one_moment, holder_record, numbered, show};
use crate::journal;
use crate::project::{OpenError, OtherVersion, Project};
use crate::store::{Store, StoreError};
use crate::update::{self, Made, Upgrade};
use crate::verify::verify_chain;

/// An older file that was opened: what became of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Updated {
    pub from: OtherVersion,
    /// The file as it was, kept beside the new one. `None`: nothing was written, and the project is shown from memory.
    pub copy: Option<PathBuf>,
    /// How many changes came from the recovery journal beside it.
    pub recovered: usize,
    /// Whether that journal was read: what the file lacked of it is here, as far as [`Updated::journal_cut`] says, and it is not to be
    /// read again.
    pub journal_read: bool,
    /// Why not every change of that journal is here. The whole of it is kept: with the copy, or where it was.
    pub journal_cut: Option<String>,
}

impl Updated {
    /// The name of the copy.
    pub fn copy_name(&self) -> Option<String> {
        self.copy.as_ref()?.file_name().map(|n| n.to_string_lossy().into_owned())
    }

    /// What a person reads of it.
    pub fn sentence(&self) -> String {
        let by = self.from.saved_by();
        match self.copy_name() {
            Some(copy) => format!(
                "This project was last saved by {by}, which is older than this one. It was brought up to date, and the file as it was is kept beside \
                 it as {copy}. {by} does not open the new file."
            ),
            None => format!("This project was last saved by {by}, which is older than this one. It is shown up to date; its file was not changed."),
        }
    }
}

/// Open the file at `path`, which is of the version `from`, by way of `upgrades`.
///
/// # Errors
/// It does not read whole, or what was made of it is not sound. The file is as it was.
pub(super) fn open(path: &Path, seed: u64, writer: &str, reading: bool, from: OtherVersion, upgrades: &[Upgrade]) -> Result<OpenedDisk, DiskError> {
    let failed = |error: OpenFailure| DiskError::Open { path: show(path), error };
    let only_read = || ReadOnly::NotWritable("it was opened for reading only".into());
    let attempt = if reading { None } else { Some(WriterLock::try_acquire(path, &holder_record(writer))) };
    let (lock, mut read_only, reclaimed_lock) = match attempt {
        None => (None, only_read(), None),
        Some(Ok(LockAttempt::Acquired { lock, leftover })) => (Some(lock), only_read(), leftover),
        Some(Ok(LockAttempt::HeldByOther { holder })) => (None, ReadOnly::Locked { holder }, None),
        Some(Err(e)) => (None, ReadOnly::NoLock(e.to_string()), None),
    };
    // Another session may be saving it.
    let bytes = at_one_moment(|| disk::read_head(path, HEAD).ok(), || disk::read(path), |_| false)
        .ok_or_else(|| failed(StoreError::Busy.into()))?
        .map_err(|e| failed(StoreError::Engine(e.to_string()).into()))?;
    let beside = journal::beside(path);
    let kept = journal::whole(&beside);
    let steps = kept.as_ref().ok().and_then(Option::as_deref);
    let made = Store::from_bytes(bytes.clone()).map_err(Into::into).and_then(|old| update::bring_up(&old, upgrades, steps, writer));
    let made = made.map_err(|e| failed(OpenError::NotUpdated { from: from.clone(), why: e.to_string() }.into()))?;
    let mut updated = Updated { from, copy: None, recovered: made.recovered, journal_read: made.journal_done, journal_cut: made.journal_cut.clone() };
    if let Some(lock) = lock {
        let placed = match &kept {
            Ok(_) => put_in_place(path, &Old { bytes: &bytes, journal: steps }, &made, &updated.from).map_err(|e| e.to_string()),
            // Its changes would not fit the new file any more.
            Err(e) => Err(e.to_string()),
        };
        // The file is opened as any other, under a lock of its own.
        drop(lock);
        match placed {
            Ok(Placed { copy, unconfirmed }) => {
                let mut opened = DiskProject::open_once(path, seed, writer, false)?;
                opened.project.unconfirmed |= unconfirmed;
                opened.reclaimed_lock = opened.reclaimed_lock.or(reclaimed_lock);
                updated.copy = Some(copy);
                opened.updated = Some(updated);
                return Ok(opened);
            }
            Err(why) => read_only = ReadOnly::NotUpdated(why),
        }
    }
    let opened = Project::open_seeded(&made.store, seed, writer).map_err(|e| failed(e.into()))?;
    let mut project = opened.project;
    project.set_read_only(read_only.to_string());
    let project = DiskProject {
        path: path.to_path_buf(),
        project,
        lock: None,
        identity: disk::retry_transient(|| FileIdentity::at(path)).ok().map(Arc::new),
        read_only: Some(read_only),
        history_damaged: false,
        unconfirmed: false,
        sent: None,
        taken: false,
    };
    Ok(OpenedDisk { project, ledger: opened.ledger, report: opened.report, reclaimed_lock, updated: Some(updated) })
}

/// The old file and the journal beside it, as they were read.
struct Old<'a> {
    bytes: &'a [u8],
    journal: Option<&'a [u8]>,
}

/// Why nothing was written.
#[derive(Debug, thiserror::Error)]
enum NotPut {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Store(#[from] StoreError),
    /// What was written does not read as it should.
    #[error("the new file is not sound: {0}")]
    NotSound(String),
    #[error("the file was changed meanwhile")]
    Changed,
}

/// The new file is in the old one's place.
struct Placed {
    copy: PathBuf,
    /// The folder could not be flushed after it.
    unconfirmed: bool,
}

/// Keep a copy of `old`, then put what was `made` of it at `path`.
///
/// # Errors
/// Why it could not be written. The file and its journal are as they were, and nothing else is left.
fn put_in_place(path: &Path, old: &Old<'_>, made: &Made, from: &OtherVersion) -> Result<Placed, NotPut> {
    // A link stays one: what it leads to is replaced.
    let path = if disk::is_link(path) { disk::without_links(path)? } else { path.to_path_buf() };
    disk::check_replaceable(&path)?;
    let Copy { at: copy, new } = keep_copy(&path, old, from)?;
    let fill = |temp: &Path| -> Result<(), NotPut> {
        let store = Store::create_unflushed(temp)?;
        let mut w = store.writer()?;
        let r = made.store.reader()?;
        w.copy_all(&r, None)?;
        w.commit()?;
        drop(store);
        Ok(disk::same_permissions(&path, temp)?)
    };
    let check = |temp: &Path| -> Result<(), NotPut> {
        let found = verify_chain(&Store::open(temp, false)?);
        if !found.ok {
            return Err(NotPut::NotSound(found.lines.join("; ")));
        }
        // A program that does not ask for the lock may have written to it.
        if disk::read(&path)? != old.bytes { Err(NotPut::Changed) } else { Ok(()) }
    };
    if let Err(e) = Database::write_whole(&path, true, fill, check, NotPut::Io) {
        if new {
            let _ = disk::remove_file(&journal::beside(&copy));
            let _ = disk::remove_file(&copy);
        }
        return Err(e);
    }
    let unconfirmed = disk::settle_entry(&path).is_err();
    // Its changes are in the new file, and all of it is beside the copy.
    if made.journal_done && !unconfirmed {
        let _ = journal::remove(&journal::beside(&path));
    }
    Ok(Placed { copy, unconfirmed })
}

struct Copy {
    at: PathBuf,
    /// It was made now, not by an update that did not get to its end.
    new: bool,
}

/// Put `old` under a name of its own beside `path`, on the disk when this returns: `Pump (as saved by ECADCraft 0.6.0).ecadproj`, with the
/// journal beside it.
fn keep_copy(path: &Path, old: &Old<'_>, from: &OtherVersion) -> std::io::Result<Copy> {
    let by = if from.program.is_some() { from.saved_by() } else { format!("ECADCraft in file version {}", from.file) };
    // A file system takes names of some 255 bytes, with what a journal and a file being written add to them.
    let whole = path.file_stem().unwrap_or_default().to_string_lossy();
    let stem: String = whole.char_indices().take_while(|(at, _)| *at < 120).map(|(_, c)| c).collect();
    let name = format!("{stem} (as saved by {by}).{}", crate::binding::ENDING);
    let first = path.with_file_name(name);
    let same = |at: &Path, bytes: Option<&[u8]>| match bytes {
        Some(b) => disk::len(at).is_ok_and(|n| n == b.len() as u64) && disk::read(at).is_ok_and(|now| now == b),
        None => !disk::exists(at),
    };
    for at in (1..=MOST_SAME_NAMES).map(|n| numbered(&first, n)) {
        let beside = journal::beside(&at);
        if same(&at, Some(old.bytes)) && same(&beside, old.journal) {
            disk::settle_entry(&at)?;
            return Ok(Copy { at, new: false });
        }
        if disk::exists(&at) || disk::exists(&beside) {
            continue;
        }
        let put = |to: &Path, bytes: &[u8]| {
            let temp = disk::temp_path(to);
            disk::write_new_file(&temp, bytes)?;
            let done = disk::same_permissions(path, &temp).and_then(|()| disk::put_new(&temp, to));
            if done.is_err() {
                let _ = disk::remove_file(&temp);
            }
            done
        };
        // What fails takes away what it made itself, and nothing else: somebody else may have taken the name a moment ago.
        let journal = old.journal.map(|j| put(&beside, j)).transpose();
        let made = journal.and_then(|journal| {
            let done = put(&at, old.bytes).and_then(|()| disk::settle_entry(&at).inspect_err(|_| drop(disk::remove_file(&at))));
            if done.is_err() && journal.is_some() {
                let _ = disk::remove_file(&beside);
            }
            done
        });
        match made {
            Ok(()) => return Ok(Copy { at, new: true }),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::other(format!("every name like {} is taken", show(&first))))
}
