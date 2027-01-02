//! Files on disk (native only): opening a database file, the writer lock and the steps of an atomic
//! replacement. What is written, and in which order, is decided by `ecad-file`;
//! this module only performs each step and reports its result.
//!
//! Guarantees are those of the operating system and file system: they are relied on, and tested,
//! on a Linux file system (ext4, including the Linux home directory under WSL) and on NTFS under
//! native Windows. A network drive can go and come back, which ends every handle and lock on it for good
//! ([`WriterLock::held`]), and may not flush folders ([`settle_entry`]); both are tested with a simulated one
//! (`dev::drive`). Other file systems are not verified: FAT and exFAT drives, ReFS (including Windows 11
//! Dev Drives, where a 64-bit file index is not guaranteed unique, so file identity is unverified there),
//! and Windows drives mounted under WSL (`/mnt/c`).
//!
//! Where Windows differs:
//! - A file's identity is its volume serial number and file index (Unix: device and inode).
//! - A folder is flushed by opening it with backup semantics and flushing that handle.
//! - Renaming a temporary file over a target and removing a file are retried briefly when another
//!   program (a virus scanner, the search indexer, a sync client) has the file open
//!   ([`retry_transient`]).
//! - The writer lock is mandatory, so a refused writer cannot read who holds it
//!   ([`HOLDER_SHOWN`]), and the operating system may release a killed process's lock a moment
//!   after it ends.
//!
//! Every function here that opens, lists, makes, renames or deletes a file asks [`crate::limit`] first.

use std::fs::{File, OpenOptions, TryLockError};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use crate::dev::fault;
use crate::limit;

/// Which file a path or handle refers to, to notice a file replaced behind the writer's back:
/// device and inode on Unix, volume serial number and file index on Windows (through
/// `same-file`, without `unsafe`).
///
/// # Semantics
/// An identity keeps its file open. Windows only guarantees a file index while a handle to the
/// file is open, so identities are compared while both are held; a deleted file's index cannot
/// be reused by a new file while its identity lives.
#[derive(Debug, PartialEq, Eq)]
pub struct FileIdentity(same_file::Handle);

impl FileIdentity {
    /// The identity of the file now at `path`.
    ///
    /// # Errors
    /// Nothing is at `path`, or it cannot be opened to read its identity.
    pub fn at(path: &Path) -> io::Result<Self> {
        limit::read(path)?;
        fault::reach(path)?;
        #[cfg(windows)]
        {
            // Open for attributes only: a handle with read access to a file just written makes
            // Windows' malware scanner read the whole file when it closes (measured 24 ms on a
            // 16 MB project, more on larger ones, on every save).
            use std::os::windows::fs::OpenOptionsExt;
            const FILE_READ_ATTRIBUTES: u32 = 0x80;
            const FILE_SHARE_ALL: u32 = 0x1 | 0x2 | 0x4;
            const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
            let file = OpenOptions::new()
                .access_mode(FILE_READ_ATTRIBUTES)
                .share_mode(FILE_SHARE_ALL)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
                .open(path)?;
            Ok(Self(same_file::Handle::from_file(file)?))
        }
        #[cfg(not(windows))]
        Ok(Self(same_file::Handle::from_path(path)?))
    }
}

/// The lock file guarding writers of `project`: `<file name>.lock` beside it.
pub fn lock_path(project: &Path) -> PathBuf {
    sibling(project, ".lock")
}

/// `project`'s path with `suffix` appended to its file name.
pub fn sibling(project: &Path, suffix: &str) -> PathBuf {
    let mut name = project.file_name().map(std::ffi::OsStr::to_os_string).unwrap_or_default();
    name.push(suffix);
    project.with_file_name(name)
}

/// The outcome of trying to take a project's writer lock.
#[derive(Debug)]
pub enum LockAttempt {
    /// This process is now the writer.
    Acquired {
        lock: WriterLock,
        /// A lock file left by a session that ended without releasing it (a crash), with what
        /// that session recorded. Its lock had already been released by the operating system,
        /// so it was reclaimed.
        leftover: Option<String>,
    },
    /// Another session holds the lock: open read-only.
    HeldByOther {
        /// What the holder recorded about itself, when it can be read; always `None` where the
        /// record cannot be shown ([`HOLDER_SHOWN`]).
        holder: Option<String>,
    },
}

/// Whether a refused writer is told what the lock's holder recorded about itself. Not on
/// Windows: there the lock (`LockFileEx`) is mandatory and stops every other handle reading the
/// lock file, and no unlocked copy of the record is kept beside it.
pub const HOLDER_SHOWN: bool = cfg!(not(windows));

/// An exclusive writer lock: an operating-system lock (`flock` on Unix, `LockFileEx` on Windows,
/// through `std::fs::File::try_lock`) on the project's lock file, held for as long as this value
/// lives.
///
/// # Semantics
/// - The operating system releases the lock when the process ends, including by a crash, so no
///   lock outlives its process and a crash never leaves a permanent lockout.
/// - A clean release clears the record and deletes the lock file while the lock is still held, so
///   nothing is left beside the project. A lock file that still holds a record but has no holder
///   was left by a session that ended without releasing it (a crash), and is reported as such
///   when it is reclaimed.
/// - A writer only counts as holding the lock once the file it locked is still the one at the
///   lock path. A writer that opened the file just before a release deleted it locks a file that
///   is gone; it notices, and tries again on the new file. So two writers never hold locks on
///   different files.
/// - A lock is per open file: a second attempt in the same process is refused too.
/// - A network drive that goes takes the lock with it, and nothing says so: whoever writes under the lock asks
///   [`WriterLock::held`] first.
#[derive(Debug)]
pub struct WriterLock {
    file: File,
    path: PathBuf,
    /// Its file is not on a disk of this computer, as far as the system says.
    remote: bool,
    on: fault::Handle,
    /// Dropped last: once it is gone the lock is let go of.
    let_go: Arc<()>,
}

/// Looks at a [`WriterLock`] of this session without holding it.
#[derive(Debug, Clone)]
pub struct LockWatch {
    lock: Weak<WriterLock>,
    let_go: Weak<()>,
}

impl LockWatch {
    pub fn of(lock: &Arc<WriterLock>) -> Self {
        Self { lock: Arc::downgrade(lock), let_go: Arc::downgrade(&lock.let_go) }
    }

    /// The lock; `None` once nobody in this session has it any more, and it is let go of then. That takes several steps on
    /// the file's drive, which are waited for: asking for the lock in the middle of them would find it held, as if by
    /// another session.
    pub fn lock(&self) -> Option<Arc<WriterLock>> {
        let lock = self.lock.upgrade();
        while lock.is_none() && self.let_go.strong_count() > 0 {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        lock
    }

    /// Whether this session still holds the lock ([`WriterLock::held`]).
    pub fn held(&self) -> bool {
        self.lock.upgrade().is_some_and(|l| l.held())
    }
}

impl WriterLock {
    /// Try to take the writer lock of `project`, recording `holder` (who and since when) in the
    /// lock file for anyone refused later.
    ///
    /// # Errors
    /// The lock file cannot be created, opened or written.
    pub fn try_acquire(project: &Path, holder: &str) -> io::Result<LockAttempt> {
        let path = lock_path(project);
        limit::write(&path)?;
        fault::reach(&path)?;
        let on = fault::Handle::on(&path);
        let mut tries = 1;
        let mut file = loop {
            // Windows refuses to open a file whose deletion is pending (a release in progress):
            // that is transient.
            let mut file = retry_transient(|| OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&path))?;
            match file.try_lock() {
                Ok(()) => {}
                Err(TryLockError::WouldBlock) => {
                    let mut s = String::new();
                    // Best effort where it is shown at all.
                    let holder =
                        HOLDER_SHOWN.then(|| file.read_to_string(&mut s).ok().map(|_| s.trim().to_string())).flatten().filter(|s| !s.is_empty());
                    return Ok(LockAttempt::HeldByOther { holder });
                }
                Err(TryLockError::Error(e)) => return Err(e),
            }
            if still_at(&file, &path) {
                break file;
            }
            // The file was deleted by a release between opening and locking it: try the new one.
            drop(file);
            if tries >= TRANSIENT_ATTEMPTS {
                return Err(io::Error::other("the lock file kept changing while it was being locked"));
            }
            tries += 1;
            std::thread::sleep(TRANSIENT_PAUSE);
        };
        let mut previous = String::new();
        file.read_to_string(&mut previous)?;
        let leftover = Some(previous.trim().to_string()).filter(|s| !s.is_empty());
        file.set_len(0)?;
        file.seek(SeekFrom::Start(0))?;
        file.write_all(holder.as_bytes())?;
        file.sync_data()?;
        on.locks(&file);
        Ok(LockAttempt::Acquired { lock: WriterLock { remote: remote(&path), file, path, on, let_go: Arc::default() }, leftover })
    }

    /// Whether this session still holds the lock. The connection to a network drive can end and come back with
    /// nobody told: the handle is then dead for good, the server has let the lock go, and another session may have
    /// it. Asked of the file system each time: the handle is compared with the file at the path, and off this computer
    /// it is flushed too, which asks the server. On a disk of this computer that would only wait for the disk. Not for a
    /// thread that must not wait.
    pub fn held(&self) -> bool {
        self.on.alive().is_ok() && (!self.remote || self.file.sync_data().is_ok()) && still_at(&self.file, &self.path)
    }

    /// The lock file's path.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Whether the file at `path` may be on another computer: anything the system does not say is on a disk of this one.
fn remote(path: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        // A mapped letter is resolved to its share.
        let on_a_disk =
            |p: PathBuf| matches!(p.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::VerbatimDisk(_) | Prefix::Disk(_)));
        !path.canonicalize().is_ok_and(on_a_disk)
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        // File systems with no block device of their own (NFS, SMB, FUSE) are numbered under major 0.
        std::fs::metadata(path).map_or(true, |m| (m.dev() >> 8) & 0xfff == 0)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = path;
        true
    }
}

/// Whether the locked `file` is still the file at `path` (not deleted by a release after it was
/// opened). A file that cannot be compared counts as gone.
fn still_at(file: &File, path: &Path) -> bool {
    let Ok(ours) = file.try_clone().and_then(same_file::Handle::from_file) else { return false };
    FileIdentity::at(path).is_ok_and(|now| now.0 == ours)
}

impl Drop for WriterLock {
    fn drop(&mut self) {
        // A clean release clears the record and deletes the file while still holding the lock
        // (Windows deletes it when the handle closes), then the lock goes with the handle. A
        // writer that opened the old file meanwhile notices it is gone (`still_at`). Errors here
        // only mean a later opener finds the file, empty or reported as left over; they are
        // harmless. A lock file that is not this one any more is another session's, and stays.
        if self.on.alive().is_err() {
            return;
        }
        self.on.lets_go();
        let _ = self.file.set_len(0);
        if still_at(&self.file, &self.path) {
            let _ = remove_file(&self.path);
        }
        let _ = self.file.unlock();
    }
}

/// A unique name for a temporary file beside `target` (same folder, so a rename is atomic).
pub fn temp_path(target: &Path) -> PathBuf {
    sibling(target, &format!(".tmp-{}", unique()))
}

/// A unique suffix: process id, clock and a per-process counter.
pub fn unique() -> String {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    format!("{}-{t}-{n}", std::process::id())
}

/// Rename `from` over `to`, replacing it (atomic within one file system). Retried briefly on
/// Windows while another program has either file open ([`retry_transient`]).
///
/// # Errors
/// The rename failed; `to` is unchanged.
pub fn replace(from: &Path, to: &Path) -> io::Result<()> {
    limit::write(from)?;
    limit::write(to)?;
    fault::reach(to)?;
    retry_transient(|| std::fs::rename(from, to))
}

/// Give the file `from` the name `to`, where nothing is (within one file system): a file there is never replaced, one that another
/// program made a moment ago neither.
///
/// # Errors
/// `AlreadyExists`: something is at `to`. Otherwise the file could not be moved. `from` keeps its name.
pub fn put_new(from: &Path, to: &Path) -> io::Result<()> {
    limit::write(from)?;
    limit::write(to)?;
    fault::reach(to)?;
    match std::fs::hard_link(from, to) {
        // It has both names now, and is whole under the new one: one that stays behind is only in the way.
        Ok(()) => {
            let _ = remove_file(from);
            Ok(())
        }
        Err(_) if exists(to) => Err(io::ErrorKind::AlreadyExists.into()),
        // A file system without links has nothing that asks and moves in one.
        Err(_) => retry_transient(|| std::fs::rename(from, to)),
    }
}

/// Remove a file, retried briefly on Windows while another program has it open
/// ([`retry_transient`]).
///
/// # Errors
/// The file could not be removed (`NotFound` if nothing is there).
pub fn remove_file(path: &Path) -> io::Result<()> {
    limit::write(path)?;
    fault::reach(path)?;
    retry_transient(|| std::fs::remove_file(path))
}

/// How many times [`retry_transient`] tries an operation on Windows.
pub const TRANSIENT_ATTEMPTS: u32 = 5;

/// The pause between tries in [`retry_transient`] (so at most about 0.4 s is spent waiting).
pub const TRANSIENT_PAUSE: std::time::Duration = std::time::Duration::from_millis(100);

/// Run `op`, and on Windows try it again (up to [`TRANSIENT_ATTEMPTS`] times in all, with
/// [`TRANSIENT_PAUSE`] between tries) while it fails because another program briefly has the file
/// open: a virus scanner, the search indexer or a sync client. Elsewhere `op` runs once.
///
/// # Errors
/// The last failure of `op`.
pub fn retry_transient<T>(mut op: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let mut tries = 1;
    loop {
        match op() {
            Err(e) if is_transient(&e) && tries < TRANSIENT_ATTEMPTS => {
                tries += 1;
                std::thread::sleep(TRANSIENT_PAUSE);
            }
            r => return r,
        }
    }
}

/// Whether `e` is a failure that another program holding a file open can cause for a moment.
/// On Windows: access denied (also given while a deletion is pending), a sharing violation or a
/// lock violation. Never elsewhere, where opening a file does not stop it being renamed or
/// removed.
pub fn is_transient(e: &io::Error) -> bool {
    // ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION, ERROR_LOCK_VIOLATION.
    cfg!(windows) && matches!(e.raw_os_error(), Some(5 | 32 | 33))
}

/// Make a folder's entries (a rename or a new file) durable: on Unix the folder is opened and
/// flushed; on Windows it is opened with backup semantics, for writing (which flushing needs),
/// and flushed. Elsewhere it is not available and fails with [`io::ErrorKind::Unsupported`], so
/// that nothing is reported durable without a flush.
///
/// # Errors
/// The folder could not be opened or flushed, or flushing a folder is not available.
pub fn sync_dir(dir: &Path) -> io::Result<()> {
    limit::read(dir)?;
    fault::folder_flush(dir)?;
    #[cfg(unix)]
    {
        File::open(dir)?.sync_all()
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_BACKUP_SEMANTICS: without it a folder cannot be opened.
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
        OpenOptions::new().read(true).write(true).custom_flags(FILE_FLAG_BACKUP_SEMANTICS).open(dir)?.sync_all()
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = dir;
        Err(folder_flush_unavailable())
    }
}

/// The failure [`sync_dir`] gives where flushing a folder is not available.
pub fn folder_flush_unavailable() -> io::Error {
    io::Error::new(io::ErrorKind::Unsupported, "flushing a folder is not available on this system")
}

/// Put a file that is whole and closed on the disk: all of it, with one flush.
///
/// # Errors
/// The file could not be opened or flushed.
pub fn flush_file(path: &Path) -> io::Result<()> {
    fault::file_flush(path)?;
    open_existing(path)?.sync_all()
}

/// Make a file just renamed into place at `path` durable under its name: the file, whose content was flushed before
/// the rename, and its folder's entry for it. A file system that cannot flush a folder at all (a network share) keeps
/// its folders itself: there the file, flushed once more under its new name, is all that can be asked for.
///
/// # Errors
/// The file or the folder could not be flushed, for any reason but that folders cannot be.
pub fn settle_entry(path: &Path) -> io::Result<()> {
    match sync_dir(&parent_dir(path)) {
        Err(e) if folder_flush_unsupported(&e, cfg!(windows)) => {
            limit::write(path)?;
            fault::reach(path)?;
            OpenOptions::new().read(true).write(true).open(path)?.sync_all()
        }
        r => r,
    }
}

/// Whether `e` says that a folder cannot be flushed here at all, rather than that flushing it failed. `windows`: the
/// error is one of Windows', whose shares answer ERROR_INVALID_FUNCTION or ERROR_NOT_SUPPORTED.
pub fn folder_flush_unsupported(e: &io::Error, windows: bool) -> bool {
    e.kind() == io::ErrorKind::Unsupported || (windows && matches!(e.raw_os_error(), Some(1 | 50)))
}

/// The folder holding `path` (`.` for a bare file name).
pub fn parent_dir(path: &Path) -> PathBuf {
    match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

/// Write `bytes` to a new file at `path` (refusing to overwrite anything) and flush it.
///
/// # Errors
/// The file exists, or creating, writing or flushing failed (a partial file is then removed,
/// best effort).
pub fn write_new_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    limit::write(path)?;
    let mut f = OpenOptions::new().write(true).create_new(true).open(path)?;
    let r = f.write_all(bytes).and_then(|()| fault::file_flush(path)).and_then(|()| f.sync_all());
    if r.is_err() {
        drop(f);
        let _ = remove_file(path);
    }
    r
}

/// A file written only by appending: a side file such as a project's recovery journal. Writing hands the bytes to the
/// operating system, so they outlive this program; [`FlushFile`] then puts them on the disk, on any thread, while more is
/// appended.
#[derive(Debug)]
pub struct AppendFile {
    file: File,
    flush: Arc<FlushFile>,
    on: fault::Handle,
}

/// The flushing side of an [`AppendFile`].
///
/// # Semantics
/// It has a handle of its own, opened on the same file: Windows runs the calls made through one handle one after the
/// other, so a flush would hold up every write made through the same one. A flush is of the file, whichever handle the
/// bytes came through (`fdatasync`, `FlushFileBuffers`): it covers all that was written before it began.
#[derive(Debug)]
pub struct FlushFile {
    file: File,
    on: fault::Handle,
    /// A file just made: the folders whose entries are flushed after its first bytes.
    entries: Mutex<Vec<PathBuf>>,
}

impl FlushFile {
    /// Put what was written on the disk.
    ///
    /// # Errors
    /// Flushing failed; what of the bytes written since the last flush is on the disk is then unknown.
    pub fn flush(&self) -> io::Result<()> {
        self.on.flushes();
        self.on.alive()?;
        self.file.sync_data()?;
        for dir in std::mem::take(&mut *self.entries.lock().unwrap_or_else(PoisonError::into_inner)) {
            // Best effort: the bytes themselves are flushed.
            let _ = sync_dir(&dir);
        }
        Ok(())
    }
}

impl AppendFile {
    fn new(path: &Path, file: File, on: fault::Handle, entries: Vec<PathBuf>) -> io::Result<Self> {
        let flush = FlushFile { file: OpenOptions::new().write(true).open(path)?, on: fault::Handle::on(path), entries: Mutex::new(entries) };
        Ok(AppendFile { file, flush: Arc::new(flush), on })
    }

    /// Create the file at `path`, or empty it if it exists, making its folder first. On Unix the
    /// first flush covers the new folder entries too (the file's folder, and its parent when the
    /// folder was made), so the file is still there after a power cut; NTFS keeps its folders itself.
    ///
    /// # Errors
    /// The folder or the file cannot be created.
    pub fn create(path: &Path) -> io::Result<Self> {
        limit::write(path)?;
        fault::reach(path)?;
        let on = fault::Handle::on(path);
        let dir = path.parent().filter(|d| !d.as_os_str().is_empty());
        let made = dir.is_some_and(|d| !d.is_dir());
        if let Some(d) = dir {
            std::fs::create_dir_all(d)?;
        }
        let file = File::create(path)?;
        let up = dir.filter(|_| made).and_then(Path::parent).filter(|u| !u.as_os_str().is_empty());
        let entries = if cfg!(unix) { dir.into_iter().chain(up).map(Path::to_path_buf).collect() } else { Vec::new() };
        Self::new(path, file, on, entries)
    }

    /// Open the existing file at `path` to append after its first `keep` bytes; anything after
    /// them is cut off first, and the cut is flushed.
    ///
    /// # Errors
    /// The file cannot be opened, cut or flushed.
    pub fn resume(path: &Path, keep: u64) -> io::Result<Self> {
        limit::write(path)?;
        fault::reach(path)?;
        let on = fault::Handle::on(path);
        let mut file = OpenOptions::new().write(true).open(path)?;
        file.set_len(keep)?;
        file.seek(SeekFrom::End(0))?;
        file.sync_data()?;
        Self::new(path, file, on, Vec::new())
    }

    /// Open the file at `path` again to write the same bytes once more from `at` on, after a write or a flush that
    /// failed. What is there after `at` stays until it is written over, so a program that ends in between loses none of
    /// it.
    ///
    /// # Errors
    /// The file cannot be opened, or is shorter than `at`.
    pub fn again(path: &Path, at: u64) -> io::Result<Self> {
        limit::write(path)?;
        fault::reach(path)?;
        let on = fault::Handle::on(path);
        let mut file = OpenOptions::new().write(true).create(at == 0).truncate(false).open(path)?;
        if file.metadata()?.len() < at {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "the file is shorter than what was written to it"));
        }
        file.seek(SeekFrom::Start(at))?;
        let entries = if cfg!(unix) && at == 0 { vec![parent_dir(path)] } else { Vec::new() };
        Self::new(path, file, on, entries)
    }

    /// Append `bytes`: they are the operating system's when this returns, and not on the disk before the next flush.
    ///
    /// # Errors
    /// Writing failed; how much of `bytes` reached the file is then unknown.
    pub fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.on.writes();
        self.on.alive()?;
        self.file.write_all(bytes)
    }

    /// The handle that flushes the file.
    pub fn flusher(&self) -> Arc<FlushFile> {
        self.flush.clone()
    }
}

/// An existing file opened for reading, for redb's `FileBackend`.
///
/// # Errors
/// The file does not exist or cannot be opened.
pub(crate) fn open_read_only(path: &Path) -> io::Result<File> {
    limit::read(path)?;
    fault::reach(path)?;
    OpenOptions::new().read(true).open(path)
}

/// A new, empty file opened for reading and writing, for redb's `FileBackend`; fails if `path`
/// exists.
///
/// # Errors
/// The file exists or cannot be created.
pub(crate) fn create_new(path: &Path) -> io::Result<File> {
    limit::write(path)?;
    fault::reach(path)?;
    OpenOptions::new().read(true).write(true).create_new(true).open(path)
}

/// An existing file opened for reading and writing.
///
/// # Errors
/// The file does not exist or cannot be opened.
pub(crate) fn open_existing(path: &Path) -> io::Result<File> {
    limit::write(path)?;
    fault::reach(path)?;
    OpenOptions::new().read(true).write(true).open(path)
}

/// Seconds since 1970 by this computer's clock (0 if the clock is before 1970). The one clock
/// read of ECAD's file layer: `ecad-file` stamps lock records with it.
pub fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// What a writer records in the lock file about itself: `writer`, this process's id and
/// `now_secs` (seconds since 1970, passed in) as a UTC date and time.
pub fn holder_record(writer: &str, now_secs: u64) -> String {
    format!("{writer}, process {}, since {}", std::process::id(), utc(now_secs))
}

/// `secs` since 1970 as a UTC date and time, `YYYY-MM-DD hh:mm:ss UTC`. A time past chrono's
/// last representable date reads "time unknown".
pub fn utc(secs: u64) -> String {
    i64::try_from(secs)
        .ok()
        .and_then(|s| chrono::DateTime::from_timestamp(s, 0))
        .map_or_else(|| "time unknown".to_owned(), |t| t.format("%Y-%m-%d %H:%M:%S UTC").to_string())
}

/// Whether `a` and `b` name the same file or folder: their canonical paths when both exist,
/// otherwise their spelling ([`lexical`], either separator, case ignored on Windows and macOS).
/// Two paths that do not exist yet can match. This is the one path comparison: Save As, the
/// default projects folder and the release folder checks all use it.
pub fn same_path(a: &Path, b: &Path) -> bool {
    let (x, y) = compared(a, b);
    x == y
}

/// Whether `a` is `b` or lies inside it, compared as [`same_path`] compares.
pub fn same_or_below(a: &Path, b: &Path) -> bool {
    let (x, y) = compared(a, b);
    x.len() >= y.len() && x.iter().zip(&y).all(|(p, q)| p == q)
}

/// What names the file at `path` whether or not it is there: its folder's canonical path and its name, with the case
/// folded where the file system ignores it.
pub fn path_key(path: &Path) -> String {
    let whole = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let folder = std::fs::canonicalize(parent_dir(&whole)).unwrap_or_else(|_| lexical(&parent_dir(&whole)));
    parts(&folder.join(whole.file_name().unwrap_or_default())).join("/")
}

/// `path` with `.` dropped and `..` taken back, without touching the disk.
pub fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// The parts of `a` and `b` to compare: of their canonical paths when both exist, else of their
/// [`lexical`] spelling.
fn compared(a: &Path, b: &Path) -> (Vec<String>, Vec<String>) {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => (parts(&x), parts(&y)),
        _ => (parts(&lexical(a)), parts(&lexical(b))),
    }
}

/// A path's parts, case-folded where the file system ignores case (Windows, macOS).
fn parts(path: &Path) -> Vec<String> {
    let fold = cfg!(any(target_os = "windows", target_os = "macos"));
    path.components()
        .map(|c| {
            let t = c.as_os_str().to_string_lossy().replace('\\', "/");
            if fold { t.to_lowercase() } else { t }
        })
        .collect()
}

/// The person's Documents folder, as the system names it; `None` where it names none.
#[must_use]
pub fn documents_folder() -> Option<PathBuf> {
    dirs::document_dir()
}

/// Whether something is at `path`.
pub fn exists(path: &Path) -> bool {
    limit::read(path).is_ok() && path.exists()
}

/// Whether `path` is a file (not a folder, and not missing).
pub fn is_file(path: &Path) -> bool {
    limit::read(path).is_ok() && fault::reach(path).is_ok() && path.is_file()
}

/// The whole file at `path`, however large. Use [`read_all`] where the file may be hostile.
///
/// # Errors
/// The file cannot be read.
pub fn read(path: &Path) -> io::Result<Vec<u8>> {
    limit::read(path)?;
    std::fs::read(path)
}

/// Write `bytes` as the file at `path`, replacing what was there in place (not atomic: a reader can
/// see part of it). The folder must exist.
///
/// # Errors
/// The file cannot be created or written.
pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    limit::write(path)?;
    std::fs::write(path, bytes)
}

/// Write `bytes` as the file at `path` through a temporary file beside it, renamed over it
/// ([`replace`]), making its folder first: a reader sees the old file or the new one, never part
/// of one. Not flushed: for small settings files, not projects.
///
/// # Errors
/// The folder, the temporary file or the rename failed; the temporary file is then removed (best
/// effort) and `path` is unchanged.
pub fn write_replacing(path: &Path, bytes: &[u8]) -> io::Result<()> {
    limit::write(path)?;
    std::fs::create_dir_all(parent_dir(path))?;
    let tmp = temp_path(path);
    let written = std::fs::write(&tmp, bytes).and_then(|()| replace(&tmp, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    written
}

/// Make the folder `dir` and any missing folders above it.
///
/// # Errors
/// A folder cannot be made.
pub fn create_dir_all(dir: &Path) -> io::Result<()> {
    limit::make_folder(dir)?;
    std::fs::create_dir_all(dir)
}

/// Remove the folder `dir` and everything in it.
///
/// # Errors
/// Something in it cannot be removed (what was removed stays removed).
pub fn remove_dir_all(dir: &Path) -> io::Result<()> {
    limit::write(dir)?;
    std::fs::remove_dir_all(dir)
}

/// Copy the file `from` to `to`, replacing a file there.
///
/// # Errors
/// `from` cannot be read or `to` cannot be written.
pub fn copy(from: &Path, to: &Path) -> io::Result<()> {
    limit::read(from)?;
    limit::write(to)?;
    std::fs::copy(from, to).map(|_| ())
}

/// Move the file or folder `from` to `to` (atomic within one file system). Retried briefly on
/// Windows while another program has it open ([`retry_transient`]).
///
/// # Errors
/// The move failed; nothing moved.
pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
    limit::write(from)?;
    limit::write(to)?;
    retry_transient(|| std::fs::rename(from, to))
}

/// The first bytes of the file at `path`: up to `n`, fewer if the file is shorter or one read
/// returns fewer.
///
/// # Errors
/// The file cannot be opened or read.
pub fn read_head(path: &Path, n: usize) -> io::Result<Vec<u8>> {
    limit::read(path)?;
    let mut head = vec![0u8; n];
    let got = File::open(path)?.read(&mut head)?;
    head.truncate(got);
    Ok(head)
}

/// The whole file at `path`, refused if it is larger than `cap` bytes.
///
/// # Errors
/// The file cannot be read, or it is larger than `cap`.
pub fn read_all(path: &Path, cap: u64) -> io::Result<Vec<u8>> {
    let bytes = read_up_to(path, cap.saturating_add(1))?;
    if bytes.len() as u64 > cap {
        return Err(io::Error::other(format!("the file is larger than {cap} bytes")));
    }
    Ok(bytes)
}

/// The file at `path`, up to its first `n` bytes (all of it when shorter).
///
/// # Errors
/// The file cannot be opened or read.
pub fn read_up_to(path: &Path, n: u64) -> io::Result<Vec<u8>> {
    limit::read(path)?;
    fault::reach(path)?;
    let mut bytes = Vec::new();
    File::open(path)?.take(n).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Whether `path` is a folder (false when nothing is there or it cannot be read).
pub fn is_folder(path: &Path) -> bool {
    limit::read(path).is_ok() && fault::reach(path).is_ok() && path.is_dir()
}

/// Whether the file at `path` can be replaced now: nothing is there, or it can be opened for writing
/// and deleting. On Windows this fails while another program holds the file open without letting
/// it be replaced (a drawing open in a CAD program) or the file is read-only; on Linux a rename
/// replaces an open file, so only a missing write permission fails.
///
/// # Errors
/// The file cannot be replaced, in the file system's words.
pub fn check_replaceable(path: &Path) -> io::Result<()> {
    limit::write(path)?;
    if !path.is_file() {
        return Ok(());
    }
    let mut o = std::fs::OpenOptions::new();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        /// Access to write the file's data and to delete (replace) it.
        const FILE_WRITE_DATA_AND_DELETE: u32 = 0x0000_0002 | 0x0001_0000;
        o.access_mode(FILE_WRITE_DATA_AND_DELETE);
    }
    #[cfg(not(windows))]
    o.write(true);
    o.open(path).map(drop)
}

/// The files in folder `dir` whose names end with `suffix`, the most recently changed first (a file
/// whose time cannot be read counts as oldest).
///
/// # Errors
/// The folder cannot be listed.
pub fn files_newest_first(dir: &Path, suffix: &str) -> io::Result<Vec<PathBuf>> {
    limit::read(dir)?;
    let mut found: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(dir)?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().ends_with(suffix)))
        .map(|p| (std::fs::metadata(&p).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH), p))
        .collect();
    found.sort_by_key(|f| std::cmp::Reverse(f.0));
    Ok(found.into_iter().map(|(_, p)| p).collect())
}

/// The folders directly in `dir`, by name; links are not followed.
///
/// # Errors
/// The folder cannot be listed.
pub fn folders_in(dir: &Path) -> io::Result<Vec<PathBuf>> {
    limit::read(dir)?;
    let mut found: Vec<PathBuf> =
        std::fs::read_dir(dir)?.filter_map(Result::ok).filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect();
    found.sort();
    Ok(found)
}

/// What a name in a folder stands for. A link is a link, whatever it leads to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Named {
    Folder,
    /// A file, with its size in bytes.
    File(u64),
    Link,
    /// Neither a file nor a folder.
    Other,
}

/// Every name directly in `dir` and what it stands for, in no order.
///
/// # Errors
/// The folder, or one of its names, cannot be read.
pub fn names_in(dir: &Path) -> io::Result<Vec<(String, Named)>> {
    limit::read(dir)?;
    let one = |e: io::Result<std::fs::DirEntry>| {
        let e = e?;
        let ty = e.file_type()?;
        let is = if ty.is_symlink() {
            Named::Link
        } else if ty.is_dir() {
            Named::Folder
        } else if ty.is_file() {
            Named::File(e.metadata()?.len())
        } else {
            Named::Other
        };
        Ok((e.file_name().to_string_lossy().into_owned(), is))
    };
    std::fs::read_dir(dir)?.map(one).collect()
}

/// Where `path` really is: whole, and with no link in it.
///
/// # Errors
/// Nothing is there.
pub fn without_links(path: &Path) -> io::Result<PathBuf> {
    limit::read(path)?;
    std::fs::canonicalize(path)
}

/// Whether `path` is a link to a file or a folder.
pub fn is_link(path: &Path) -> bool {
    limit::read(path).is_ok() && path.is_symlink()
}

/// Let the same people read and write `to` as `of`, as far as the system says so for a file alone.
///
/// # Errors
/// One of them cannot be reached, or `to` is somebody else's.
pub fn same_permissions(of: &Path, to: &Path) -> io::Result<()> {
    limit::read(of)?;
    limit::write(to)?;
    std::fs::set_permissions(to, std::fs::metadata(of)?.permissions())
}

/// Whether nothing is in the folder `dir`.
///
/// # Errors
/// It cannot be listed, or is no folder.
pub fn is_empty_folder(dir: &Path) -> io::Result<bool> {
    limit::read(dir)?;
    Ok(std::fs::read_dir(dir)?.next().is_none())
}

/// When the file at `path` was last changed.
///
/// # Errors
/// Its metadata cannot be read, or the file system keeps no such time.
pub fn modified(path: &Path) -> io::Result<std::time::SystemTime> {
    limit::read(path)?;
    fault::reach(path)?;
    std::fs::metadata(path)?.modified()
}

/// Remove folder `dir` if it is empty; a folder that still holds anything, or is gone, stays as it is.
pub fn remove_dir_if_empty(dir: &Path) {
    if limit::write(dir).is_ok() {
        let _ = std::fs::remove_dir(dir);
    }
}

/// The length of the file at `path`, in bytes.
///
/// # Errors
/// Its metadata cannot be read.
pub fn len(path: &Path) -> io::Result<u64> {
    limit::read(path)?;
    fault::reach(path)?;
    Ok(std::fs::metadata(path)?.len())
}
