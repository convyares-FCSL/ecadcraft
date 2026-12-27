//! A network drive that goes and comes back: a folder on the local disk that [`crate::disk`] and [`crate::db`]
//! reach as if it were on one.
//!
//! # Semantics
//! - While the drive is gone everything under its folder fails with [`GONE`], the error Windows gives for a share; once
//!   its letter is given up too ([`Drive::unmapped`]) paths on it are not found, and handles still fail with [`GONE`].
//! - Going ends every handle open on it for good: files, databases and locks stay dead when the drive is back, and
//!   the server has let go of their locks, so another session can take them.
//! - A folder flush can be one the drive does not have ([`Drive::has_no_folder_flush`]), and reads can be slow
//!   ([`Drive::read_takes`]). Flushes of databases or journals, writes of journals, and letting go of a lock
//!   can be made to wait ([`Drive::hold`]), and a part of a database can be lost ([`Drive::damage`]).
//! - Only paths under the folder are touched, so tests beside each other do not meet.
//!
//! Excluded: what a server does with writes it had not confirmed (`dev::power` has torn and lost writes).

use std::fs::File;
use std::io;
use std::ops::Bound;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock, Weak};
use std::time::Duration;

use redb::backends::FileBackend;
use redb::{BackendError, StorageBackend};

/// Windows' ERROR_UNEXP_NET_ERR: what every use of a dead handle and of a drive that is away gives.
pub const GONE: i32 = 59;

static DRIVES: Mutex<Vec<Arc<State>>> = Mutex::new(Vec::new());

#[derive(Debug)]
struct State {
    root: PathBuf,
    inner: Mutex<Inner>,
}

#[derive(Debug, Default)]
struct Inner {
    gone: bool,
    unmapped: bool,
    /// How often it went: a handle opened before the last time is dead.
    went: u64,
    no_folder_flush: bool,
    folder_flush_fails: bool,
    full: bool,
    read_takes: Duration,
    /// These places read as zeros.
    damaged: Vec<(PathBuf, std::ops::Range<u64>)>,
    /// These wait.
    waiting: Vec<Held>,
    locks: Vec<File>,
    databases: Vec<Weak<RwLock<Option<Arc<FileBackend>>>>>,
}

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn gone() -> io::Error {
    io::Error::from_raw_os_error(GONE)
}

/// The drive `path` is on, if any.
fn of(path: &Path) -> Option<Arc<State>> {
    held(&DRIVES).iter().find(|d| path.starts_with(&d.root)).cloned()
}

/// What can be made to wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    DatabaseFlushes,
    /// Flushes of files that are only appended to.
    JournalFlushes,
    /// Writes to them.
    JournalWrites,
    /// Letting go of a file's writer lock.
    LocksLetGo,
    /// The flush of a new file that is whole, before it takes its name.
    NewFiles,
}

/// Wait while `what` is held on `d`.
fn wait_while_held(d: &State, what: Held) {
    while held(&d.inner).waiting.contains(&what) {
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Something waits until this is dropped ([`Drive::hold`]).
#[derive(Debug)]
#[must_use = "dropped at once, it holds nothing"]
pub struct Hold(Arc<State>, Held);

impl Drop for Hold {
    fn drop(&mut self) {
        let mut i = held(&self.0.inner);
        if let Some(at) = i.waiting.iter().position(|w| *w == self.1) {
            i.waiting.remove(at);
        }
    }
}

/// A folder made a network drive until this is dropped.
#[derive(Debug)]
pub struct Drive(Arc<State>);

impl Drive {
    /// The folder `root` is a drive, and it is there; the same drive when it is one already.
    pub fn at(root: &Path) -> Self {
        if let Some(d) = held(&DRIVES).iter().find(|d| d.root == root) {
            return Self(d.clone());
        }
        let state = Arc::new(State { root: root.to_path_buf(), inner: Mutex::default() });
        held(&DRIVES).push(state.clone());
        Self(state)
    }

    /// The drive goes: every handle on it is dead from here on.
    pub fn go(&self) {
        let mut i = held(&self.0.inner);
        i.gone = true;
        i.went += 1;
        for lock in i.locks.drain(..) {
            let _ = lock.unlock();
        }
        for db in i.databases.drain(..).filter_map(|d| d.upgrade()) {
            db.write().unwrap_or_else(PoisonError::into_inner).take();
        }
    }

    /// The drive that is gone has no letter any more, until it is back.
    pub fn unmapped(&self) {
        held(&self.0.inner).unmapped = true;
    }

    /// The drive is there again; what was open on it stays dead.
    pub fn back(&self) {
        let mut i = held(&self.0.inner);
        (i.gone, i.unmapped) = (false, false);
    }

    /// Flushing a folder is something this drive cannot do, as over SMB.
    pub fn has_no_folder_flush(&self) {
        held(&self.0.inner).no_folder_flush = true;
    }

    /// Whether flushing a folder fails as a failing disk makes it.
    pub fn folder_flush_fails(&self, fails: bool) {
        held(&self.0.inner).folder_flush_fails = fails;
    }

    /// Whether there is no room left for a new file.
    pub fn is_full(&self, full: bool) {
        held(&self.0.inner).full = full;
    }

    /// `what` waits, as on a busy disk, until the hold is dropped. Take it after opening the project: a test that
    /// panics then lets go first, and closing the project does not wait for ever.
    pub fn hold(&self, what: Held) -> Hold {
        held(&self.0.inner).waiting.push(what);
        Hold(self.0.clone(), what)
    }

    /// From here on `bytes` of the database at `path` read as zeros, as from a disk that lost them, also through a handle
    /// that is open. The file itself is not touched: Windows lets nobody write to one that is being read.
    pub fn damage(&self, path: &Path, bytes: std::ops::Range<u64>) {
        held(&self.0.inner).damaged.push((path.to_path_buf(), bytes));
    }

    /// How long each read of a database takes.
    pub fn read_takes(&self, time: Duration) {
        held(&self.0.inner).read_takes = time;
    }
}

impl Drop for Drive {
    fn drop(&mut self) {
        held(&self.0.inner).waiting.clear();
        held(&DRIVES).retain(|d| !Arc::ptr_eq(d, &self.0));
    }
}

/// Whether `path` is on a drive.
pub(crate) fn has(path: &Path) -> bool {
    of(path).is_some()
}

/// Whether `path` can be reached now.
pub(crate) fn reach(path: &Path) -> io::Result<()> {
    match of(path) {
        Some(d) => match *held(&d.inner) {
            Inner { gone: true, unmapped: true, .. } => Err(io::ErrorKind::NotFound.into()),
            Inner { gone: true, .. } => Err(gone()),
            _ => Ok(()),
        },
        None => Ok(()),
    }
}

/// How flushing the folder `dir` fails, if it does.
pub(crate) fn folder_flush(dir: &Path) -> io::Result<()> {
    let Some(d) = of(dir) else { return Ok(()) };
    let i = held(&d.inner);
    if i.gone {
        return Err(gone());
    }
    if i.no_folder_flush {
        return Err(if cfg!(windows) { io::Error::from_raw_os_error(1) } else { io::ErrorKind::Unsupported.into() });
    }
    if i.folder_flush_fails { Err(io::Error::other("the folder could not be flushed")) } else { Ok(()) }
}

/// The new file at `path` is about to be flushed: how that fails, if it does.
pub(crate) fn file_flush(path: &Path) -> io::Result<()> {
    let Some(d) = of(path) else { return Ok(()) };
    wait_while_held(&d, Held::NewFiles);
    reach(path)?;
    if held(&d.inner).full { Err(io::ErrorKind::StorageFull.into()) } else { Ok(()) }
}

/// A handle opened on a path: alive until its drive goes.
#[derive(Debug)]
pub(crate) struct Handle(Option<(Arc<State>, u64)>);

impl Handle {
    pub(crate) fn on(path: &Path) -> Self {
        Self(of(path).map(|d| {
            let went = held(&d.inner).went;
            (d, went)
        }))
    }

    pub(crate) fn alive(&self) -> io::Result<()> {
        match &self.0 {
            Some((d, went)) if held(&d.inner).went != *went => Err(gone()),
            _ => Ok(()),
        }
    }

    /// A journal is about to be flushed through the handle.
    pub(crate) fn flushes(&self) {
        if let Some((d, _)) = &self.0 {
            wait_while_held(d, Held::JournalFlushes);
        }
    }

    /// Something is about to be appended to a journal through the handle.
    pub(crate) fn writes(&self) {
        if let Some((d, _)) = &self.0 {
            wait_while_held(d, Held::JournalWrites);
        }
    }

    /// The lock held through the handle is about to be let go of.
    pub(crate) fn lets_go(&self) {
        if let Some((d, _)) = &self.0 {
            wait_while_held(d, Held::LocksLetGo);
        }
    }

    /// The handle holds a lock through `file`, which the server lets go of when the drive goes.
    pub(crate) fn locks(&self, file: &File) {
        if let Some((d, _)) = &self.0
            && let Ok(f) = file.try_clone()
        {
            held(&d.inner).locks.push(f);
        }
    }
}

/// The storage of a database whose file, at `path`, is on a drive; `file` back when it is not on one.
pub(crate) fn storage(path: &Path, file: File) -> io::Result<Result<Storage, File>> {
    let Some(d) = of(path) else { return Ok(Err(file)) };
    let backend = Arc::new(RwLock::new(Some(Arc::new(FileBackend::new(file).map_err(io::Error::other)?))));
    let mut i = held(&d.inner);
    if i.gone {
        return Err(gone());
    }
    i.databases.retain(|w| w.strong_count() > 0);
    i.databases.push(Arc::downgrade(&backend));
    drop(i);
    Ok(Ok(Storage { drive: d, path: path.to_path_buf(), backend }))
}

/// A database's file on a drive.
#[derive(Debug)]
pub(crate) struct Storage {
    drive: Arc<State>,
    path: PathBuf,
    backend: Arc<RwLock<Option<Arc<FileBackend>>>>,
}

impl Storage {
    fn file(&self) -> io::Result<Arc<FileBackend>> {
        self.backend.read().unwrap_or_else(PoisonError::into_inner).clone().ok_or_else(gone)
    }
}

impl StorageBackend for Storage {
    fn len(&self) -> io::Result<u64> {
        self.file()?.len()
    }

    fn read(&self, offset: u64, out: &mut [u8]) -> io::Result<()> {
        let takes = held(&self.drive.inner).read_takes;
        if !takes.is_zero() {
            std::thread::sleep(takes);
        }
        self.file()?.read(offset, out)?;
        for (_, bytes) in held(&self.drive.inner).damaged.iter().filter(|(p, _)| *p == self.path) {
            for (at, b) in (offset..).zip(out.iter_mut()) {
                if bytes.contains(&at) {
                    *b = 0;
                }
            }
        }
        Ok(())
    }

    fn set_len(&self, len: u64) -> io::Result<()> {
        self.file()?.set_len(len)
    }

    fn sync_data(&self) -> io::Result<()> {
        wait_while_held(&self.drive, Held::DatabaseFlushes);
        self.file()?.sync_data()
    }

    fn write(&self, offset: u64, data: &[u8]) -> io::Result<()> {
        self.file()?.write(offset, data)
    }

    fn close(&self) -> io::Result<()> {
        self.file()?.close()
    }

    fn try_lock_range(&self, a: Bound<u64>, b: Bound<u64>) -> Result<bool, BackendError> {
        self.file()?.try_lock_range(a, b)
    }

    fn try_lock_shared_range(&self, a: Bound<u64>, b: Bound<u64>) -> Result<bool, BackendError> {
        self.file()?.try_lock_shared_range(a, b)
    }

    fn lock_range(&self, a: Bound<u64>, b: Bound<u64>) -> Result<(), BackendError> {
        self.file()?.lock_range(a, b)
    }

    fn lock_shared_range(&self, a: Bound<u64>, b: Bound<u64>) -> Result<(), BackendError> {
        self.file()?.lock_shared_range(a, b)
    }

    fn unlock_range(&self, a: Bound<u64>, b: Bound<u64>) -> Result<(), BackendError> {
        self.file()?.unlock_range(a, b)
    }

    fn query_lock_range(&self, a: Bound<u64>, b: Bound<u64>) -> Result<bool, BackendError> {
        self.file()?.query_lock_range(a, b)
    }
}
