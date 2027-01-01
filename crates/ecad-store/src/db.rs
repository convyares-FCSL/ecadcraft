//! [`Database`]: a redb database as generic storage, the handle a file format builds on.
//!
//! - **Open**: a new file with create-new semantics, an existing file for writing (opened for reading until the first
//!   write: opening and closing a file that is not changed never writes it, not even redb's header) or read-only,
//!   any storage backend (memory, or a fault-injecting one in tests; writable or read-only), a copy of a database's
//!   bytes held in memory, or bytes that are part of the program.
//! - **A whole new file** ([`Database::write_whole`]): made under a temporary name, and in its place only when it is whole.
//! - **Transactions**: a consistent read view, and one write transaction with quick-repair on.
//! - **The handle**: after an I/O error redb refuses every further use of a handle; the next read
//!   or write reopens the database once, recovering to its last commit. Nothing acknowledged is
//!   lost: a commit that failed was never acknowledged.
//! - **Reading while another thread writes**: a [`View`] stays good for as long as it is held. A file held for
//!   reading changes its handle at the first write and after a save, and redb ends every view of a handle that goes:
//!   the change waits until no view is open ([`Database::unread`]). It gets its turn however busy the file is read:
//!   whoever starts reading while it waits goes after it, except a thread that holds a view already, as the change
//!   waits for that one.
//! - **Damage**: every call into redb runs under the handle's [`Halt`]. A damaged page that makes redb panic
//!   returns [`DbError::Halted`] instead, and halts the handle: every later call returns the same error, and
//!   closing it cannot crash either. The views it hands out carry the same [`Halt`] ([`Database::halt`]) for the
//!   reads made through them.
//!
//! Excluded: what the tables hold and which exist (the file format, `ecad-file`, opens them), and
//! every rule about what may be written.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, RwLock, RwLockWriteGuard};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use crate::dry_run::{DryRun, Reads};
use crate::guard::{Halt, Halted};
use redb::{Builder, ConcurrencyMode, ReadOnlyDatabase, ReadTransaction, ReadableDatabase, StorageBackend, WriteTransaction};

/// Why the database could not be opened, read or written.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DbError {
    /// The engine reported a failure (I/O, a damaged page, a lock).
    #[error("{0}")]
    Engine(String),
    /// Another process has the database open for writing.
    #[error("the file is open for writing in another process")]
    Busy,
    /// The system refused access to the file (its permissions, or another program holding it).
    #[error("{0}")]
    Denied(String),
    /// A new database was asked for where a file already exists; it is never overwritten.
    #[error("{0} already exists; it is never overwritten")]
    Exists(String),
    /// An earlier write failed and the engine refuses this handle until it is reopened (done
    /// once, automatically).
    #[error("an earlier write to the file failed; the file was reopened")]
    PreviousIo,
    /// The database was opened read-only.
    #[error("the file was opened read-only")]
    ReadOnly,
    /// The engine panicked on a damaged part of the file, now or earlier through this handle; the handle is
    /// halted.
    #[error("{0}")]
    Halted(String),
}

impl From<Halted> for DbError {
    fn from(h: Halted) -> Self {
        DbError::Halted(h.0)
    }
}

/// An engine failure, in words.
pub fn engine(e: impl std::fmt::Display) -> DbError {
    DbError::Engine(e.to_string())
}

fn open_err(e: redb::DatabaseError) -> DbError {
    match e {
        redb::DatabaseError::DatabaseAlreadyOpen => DbError::Busy,
        redb::DatabaseError::Storage(redb::StorageError::Io(ref io)) if io.kind() == std::io::ErrorKind::PermissionDenied => {
            DbError::Denied(e.to_string())
        }
        e => engine(e),
    }
}

/// A transaction could not start: redb's "an earlier I/O error" is told apart, so the handle can
/// be reopened.
fn begin_err(e: redb::TransactionError) -> DbError {
    match e {
        redb::TransactionError::Storage(redb::StorageError::PreviousIo) => DbError::PreviousIo,
        e => engine(e),
    }
}

fn poisoned() -> DbError {
    DbError::Engine("the database handle's lock is poisoned".into())
}

enum Db {
    Writable(redb::Database),
    /// A file opened read-only. Only [`Database::open`] makes one.
    ReadOnly(ReadOnlyDatabase),
}

/// How long a change of the handle waits for the views open on it.
const VIEWS_WAIT: Duration = Duration::from_secs(10);

/// How long a new view waits for a waiting change of the handle. A view may be asked for by a thread that works for one
/// that holds another (the ranges of a history read side by side), which the change waits for: it goes on after this.
const TURN_WAIT: Duration = Duration::from_millis(250);

/// The views open on one database, and who waits for them.
#[derive(Debug, Default)]
struct Views {
    now: Mutex<Open>,
    /// A view closed, or a change of the handle stopped waiting.
    changed: Condvar,
}

#[derive(Debug, Default)]
struct Open {
    /// How many views each thread opened and has not closed; no thread with none.
    by: HashMap<ThreadId, usize>,
    /// How many changes of the handle wait for the views to close.
    waiting: usize,
}

impl Views {
    fn lock(&self) -> MutexGuard<'_, Open> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Let a waiting change of the handle go first, unless this thread holds a view.
    fn give_way(&self) {
        let me = std::thread::current().id();
        let g = self.lock();
        if g.waiting > 0 && !g.by.contains_key(&me) {
            drop(self.changed.wait_timeout_while(g, TURN_WAIT, |o| o.waiting > 0));
        }
    }
}

/// One open view, counted until it is dropped.
#[derive(Debug)]
struct Ticket(Arc<Views>, ThreadId);

impl Ticket {
    fn new(views: &Arc<Views>) -> Self {
        let me = std::thread::current().id();
        let mut g = views.lock();
        let n = g.by.entry(me).or_default();
        *n = n.saturating_add(1);
        Self(views.clone(), me)
    }
}

impl Drop for Ticket {
    fn drop(&mut self) {
        let mut g = self.0.lock();
        if let Some(n) = g.by.get_mut(&self.1) {
            *n = n.saturating_sub(1);
            if *n == 0 {
                g.by.remove(&self.1);
            }
        }
        self.0.changed.notify_all();
    }
}

/// A change of the handle that waits for the views to close, until it is dropped.
struct Waiting<'a>(&'a Views);

impl<'a> Waiting<'a> {
    fn new(views: &'a Views) -> Self {
        let mut g = views.lock();
        g.waiting = g.waiting.saturating_add(1);
        Self(views)
    }
}

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        let mut g = self.0.lock();
        g.waiting = g.waiting.saturating_sub(1);
        self.0.changed.notify_all();
    }
}

/// A consistent read view: redb's read transaction. The database keeps its handle while one is open.
pub struct View {
    // Dropped in this order: the view is closed before it is counted out.
    txn: ReadTransaction,
    _ticket: Ticket,
}

impl std::ops::Deref for View {
    type Target = ReadTransaction;
    fn deref(&self) -> &ReadTransaction {
        &self.txn
    }
}

/// How a handle opens its database again after an I/O error.
type Reopen = Box<dyn Fn() -> Result<Db, DbError> + Send + Sync>;

/// The builder every handle uses: one writer, read-only openers sharing the file and following its
/// commits (`SingleWriter`); a repair callback that notes a repair.
fn builder(flag: &Arc<AtomicBool>) -> Builder {
    let mut b = redb::Database::builder();
    b.set_concurrency_mode(ConcurrencyMode::SingleWriter);
    let seen = flag.clone();
    b.set_repair_callback(move |_| seen.store(true, Ordering::SeqCst));
    b
}

/// redb's read-only open (`Builder::open_read_only`, which opens the file for reading and hands it
/// to a `FileBackend`), on a file this crate opened.
fn open_read_only(b: &Builder, path: &std::path::Path) -> Result<ReadOnlyDatabase, redb::DatabaseError> {
    let file = crate::disk::open_read_only(path)?;
    let file = match crate::dev::fault::storage(path, file)? {
        Ok(on_a_drive) => return b.open_read_only_with_backend(on_a_drive),
        Err(file) => file,
    };
    b.open_read_only_with_backend(redb::backends::FileBackend::new(file)?)
}

/// The file at `path` to be read by redb, and nothing of it to be written ([`DryRun`]).
fn dry_run(path: &std::path::Path, reads: Reads) -> Result<DryRun, redb::DatabaseError> {
    let file = crate::disk::open_read_only(path)?;
    let under: Box<dyn StorageBackend> = match crate::dev::fault::storage(path, file)? {
        Ok(on_a_drive) => Box::new(on_a_drive),
        Err(file) => Box::new(redb::backends::FileBackend::new(file)?),
    };
    Ok(DryRun::new(under, reads)?)
}

/// redb's open for writing of the file at `path`, which must exist.
fn open_writable(b: &Builder, path: &std::path::Path) -> Result<redb::Database, redb::DatabaseError> {
    crate::limit::write(path)?;
    if crate::dev::fault::has(path)
        && crate::disk::len(path)? > 0
        && let Ok(on_a_drive) = crate::dev::fault::storage(path, std::fs::OpenOptions::new().read(true).write(true).open(path)?)?
    {
        return b.create_with_backend(on_a_drive);
    }
    b.open(path)
}

/// A database file that nobody else uses yet, whose flushes are left out ([`Database::create_unflushed`]).
#[derive(Debug)]
struct Unflushed(redb::backends::FileBackend);

impl StorageBackend for Unflushed {
    fn len(&self) -> std::io::Result<u64> {
        self.0.len()
    }

    fn read(&self, offset: u64, out: &mut [u8]) -> std::io::Result<()> {
        self.0.read(offset, out)
    }

    fn set_len(&self, len: u64) -> std::io::Result<()> {
        self.0.set_len(len)
    }

    fn sync_data(&self) -> std::io::Result<()> {
        Ok(())
    }

    fn write(&self, offset: u64, data: &[u8]) -> std::io::Result<()> {
        self.0.write(offset, data)
    }

    fn close(&self) -> std::io::Result<()> {
        self.0.close()
    }
}

/// An open redb database.
pub struct Database {
    /// `None` only while it is being reopened, or after a reopen failed.
    db: RwLock<Option<Db>>,
    reopen: Reopen,
    /// redb repaired the file while opening it (it was not closed cleanly).
    repaired: bool,
    /// Halted once a call into redb panicked.
    halt: Halt,
    /// An existing file opened for writing, held for reading until the first write needs it: its path, to open it
    /// for writing then ([`Database::open`]).
    lazy: Option<std::path::PathBuf>,
    views: Arc<Views>,
}

impl Drop for Database {
    /// Closing a database can write (redb records its allocator state); a halted handle or a damaged file must not
    /// crash there either.
    fn drop(&mut self) {
        let db = self.db.get_mut().unwrap_or_else(std::sync::PoisonError::into_inner).take();
        self.halt.drop_guarded(db);
    }
}

impl std::fmt::Debug for Database {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Database").field("writable", &self.writable()).field("repaired", &self.repaired).finish()
    }
}

impl Database {
    fn new(db: Db, reopen: Reopen, repaired: bool, halt: Halt) -> Self {
        Self { db: RwLock::new(Some(db)), reopen, repaired, halt, lazy: None, views: Arc::default() }
    }

    /// The handle to change, once no view is open on it. `None` when one stayed open for [`VIEWS_WAIT`]. While this waits,
    /// a new view waits too ([`Views::give_way`]).
    fn unread(&self) -> Result<Option<RwLockWriteGuard<'_, Option<Db>>>, DbError> {
        let until = Instant::now() + VIEWS_WAIT;
        // Declared before the handle is held, so it is over only once the views that wait find the handle held.
        let _waiting = Waiting::new(&self.views);
        loop {
            {
                let g = self.db.write().map_err(|_| poisoned())?;
                if self.views.lock().by.is_empty() {
                    return Ok(Some(g));
                }
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(None);
            }
            drop(self.views.changed.wait_timeout_while(self.views.lock(), left, |o| !o.by.is_empty()));
        }
    }

    /// After a save, a file opened for writing goes back to a read handle: closing the writable handle writes
    /// redb's close state now, as part of the save, so a later close with nothing new writes nothing. The next write
    /// opens it for writing again. A handle not opened so, or still being read, is left as it is.
    pub fn settle(&self) {
        let Some(path) = &self.lazy else { return };
        let Ok(Some(mut g)) = self.unread() else { return };
        if !matches!(g.as_ref(), Some(Db::Writable(_))) {
            return;
        }
        self.halt.drop_guarded(g.take());
        // Without a read handle (the reopen failed) the next use reopens the file, as after an I/O error.
        *g = self.halt.run(|| open_read_only(&builder(&Arc::new(AtomicBool::new(false))), path).ok().map(Db::ReadOnly)).ok().flatten();
    }

    /// Open the file again on a new handle, in place of one that may be dead (its network drive went and came back):
    /// for reading, as [`Database::open`] does, or at once for writing when the file needs redb's repair.
    ///
    /// # Errors
    /// The file could not be opened or is still being read. A later call, or the next use, tries again.
    pub fn renew(&self) -> Result<(), DbError> {
        let Some(mut g) = self.unread()? else { return Err(DbError::Engine("the file is still being read".into())) };
        self.halt.drop_guarded(g.take());
        let read = |path: &std::path::PathBuf| open_read_only(&builder(&Arc::new(AtomicBool::new(false))), path).ok().map(Db::ReadOnly);
        *g = Some(self.halt.run(|| match self.lazy.as_ref().and_then(read) {
            Some(db) => Ok(db),
            None => (self.reopen)(),
        })??);
        Ok(())
    }

    /// A file opened for writing but held for reading: the first write opens it for writing ([`Database::writable`]
    /// says true already). redb writes its header whenever it opens a file for writing, so a file only read is never
    /// touched.
    ///
    /// # Errors
    /// The engine could not open the file for writing (another process has it: [`DbError::Busy`]); the read handle
    /// stays.
    fn upgrade(&self) -> Result<(), DbError> {
        let Some(path) = &self.lazy else { return Ok(()) };
        if matches!(self.db.read().map_err(|_| poisoned())?.as_ref(), Some(Db::Writable(_))) {
            return Ok(());
        }
        let Some(mut g) = self.unread()? else { return Err(DbError::Engine("the file is still being read; nothing was written".into())) };
        if matches!(g.as_ref(), Some(Db::Writable(_))) {
            return Ok(());
        }
        // The read handle goes first: redb lets one handle in this process have the file.
        self.halt.drop_guarded(g.take());
        let opened = self.halt.run(|| open_writable(&builder(&Arc::new(AtomicBool::new(false))), path).map_err(open_err))?;
        match opened {
            Ok(db) => {
                *g = Some(Db::Writable(db));
                Ok(())
            }
            Err(e) => {
                // Back to reading, so what was read stays readable; the write is refused with the reason.
                *g = self.halt.run(|| open_read_only(&builder(&Arc::new(AtomicBool::new(false))), path).ok().map(Db::ReadOnly)).ok().flatten();
                Err(e)
            }
        }
    }

    /// The handle's halt flag: reads through the views it hands out run under it ([`Halt::run`]).
    pub fn halt(&self) -> &Halt {
        &self.halt
    }

    /// Create a new, empty database at `path`, with create-new semantics: an existing file is
    /// never replaced. A failure after the file was made removes it.
    ///
    /// # Errors
    /// [`DbError::Exists`] when `path` exists; the file could not be created.
    pub fn create(path: &std::path::Path) -> Result<Self, DbError> {
        let file = crate::disk::create_new(path)
            .map_err(|e| if e.kind() == std::io::ErrorKind::AlreadyExists { DbError::Exists(path.display().to_string()) } else { engine(e) })?;
        let halt = Halt::new();
        let made = halt
            .run(|| {
                let flag = Arc::new(AtomicBool::new(false));
                let backend = redb::backends::FileBackend::new(file).map_err(engine)?;
                builder(&flag).create_with_backend(backend).map_err(open_err)
            })
            .map_err(DbError::from)
            .and_then(|r| r)
            .map(|db| Self::new(Db::Writable(db), Self::reopen_path(path, true), false, halt));
        if made.is_err() {
            let _ = crate::disk::remove_file(path);
        }
        made
    }

    /// [`Database::create`] for a file that is being made under a temporary name: redb's flushes, several with every
    /// commit, are left out. Nothing of it is safe from a power cut until [`crate::disk::flush_file`], which is asked for
    /// once, when the file is whole and closed.
    ///
    /// # Errors
    /// As [`Database::create`].
    pub fn create_unflushed(path: &std::path::Path) -> Result<Self, DbError> {
        let file = crate::disk::create_new(path)
            .map_err(|e| if e.kind() == std::io::ErrorKind::AlreadyExists { DbError::Exists(path.display().to_string()) } else { engine(e) })?;
        let made = Self::unflushed(path, file);
        if made.is_err() {
            let _ = crate::disk::remove_file(path);
        }
        made
    }

    /// Open the file [`Database::create_unflushed`] made again, for writing and still without flushes.
    fn open_unflushed(path: &std::path::Path) -> Result<Self, DbError> {
        Self::unflushed(path, crate::disk::open_existing(path).map_err(engine)?)
    }

    fn unflushed(path: &std::path::Path, file: std::fs::File) -> Result<Self, DbError> {
        let open = |file| {
            let backend = Unflushed(redb::backends::FileBackend::new(file).map_err(engine)?);
            redb::Database::builder().create_with_backend(backend).map(Db::Writable).map_err(open_err)
        };
        let halt = Halt::new();
        let db = halt.run(|| open(file))??;
        let path = path.to_path_buf();
        let reopen: Reopen = Box::new(move || open(crate::disk::open_existing(&path).map_err(engine)?));
        Ok(Self::new(db, reopen, false, halt))
    }

    /// The writable open is redb's path-based `Builder::open`: redb 4.5 has no public
    /// open-existing over a backend, and `create_with_backend` would initialise an empty file as a
    /// new database where `open` refuses it.
    fn reopen_path(path: &std::path::Path, writable: bool) -> Reopen {
        let path = path.to_path_buf();
        Box::new(move || {
            let b = builder(&Arc::new(AtomicBool::new(false)));
            Ok(if writable {
                Db::Writable(open_writable(&b, &path).map_err(open_err)?)
            } else {
                Db::ReadOnly(open_read_only(&b, &path).map_err(open_err)?)
            })
        })
    }

    /// Open the database at `path` for writing, held for reading until the first write: nothing is written here, and
    /// one that needs redb's repair (it was not closed cleanly, or it is damaged) is refused.
    ///
    /// # Errors
    /// The file could not be opened, is not a redb database, or needs a repair.
    pub fn open_as_is(path: &std::path::Path) -> Result<Self, DbError> {
        let halt = Halt::new();
        let db = halt.run(|| open_read_only(&builder(&Arc::new(AtomicBool::new(false))), path).map_err(open_err))??;
        let mut me = Self::new(Db::ReadOnly(db), Self::reopen_path(path, true), false, halt);
        me.lazy = Some(path.to_path_buf());
        Ok(me)
    }

    /// Open the database at `path`, for writing or read-only.
    ///
    /// # Errors
    /// The file could not be opened, is not a redb database, or [`DbError::Busy`].
    pub fn open(path: &std::path::Path, writable: bool) -> Result<Self, DbError> {
        // One not closed cleanly needs redb's repair, which only a writable open makes: it is opened for writing at
        // once.
        if writable {
            match Self::open_as_is(path) {
                Err(DbError::Engine(_) | DbError::Busy | DbError::Denied(_)) => {}
                opened => return opened,
            }
        }
        let flag = Arc::new(AtomicBool::new(false));
        let halt = Halt::new();
        let db = halt.run(|| {
            let b = builder(&flag);
            Ok::<Db, DbError>(if writable {
                Db::Writable(open_writable(&b, path).map_err(open_err)?)
            } else {
                Db::ReadOnly(open_read_only(&b, path).map_err(open_err)?)
            })
        })??;
        Ok(Self::new(db, Self::reopen_path(path, writable), flag.load(Ordering::SeqCst), halt))
    }

    /// The database at `path` to try a write on: redb opens it for writing and writes as it always does, but what it
    /// writes stays in memory and goes with the handle. The file is only read, and no lock is taken on it. `None` when
    /// redb would repair it first, which reads all of it, unless `repair` says to do that too.
    ///
    /// # Errors
    /// redb could not open the file for writing.
    pub fn open_dry(path: &std::path::Path, repair: bool) -> Result<Option<Self>, DbError> {
        let halt = Halt::new();
        let db = halt.run(|| {
            let mut b = redb::Database::builder();
            b.set_repair_callback(move |r| {
                if !repair {
                    r.abort();
                }
            });
            match dry_run(path, Reads::Whole).and_then(|d| b.create_with_backend(d)) {
                Err(redb::DatabaseError::RepairAborted) => Ok(None),
                db => db.map(Some).map_err(open_err),
            }
        })??;
        let reopen: Reopen = Box::new(|| Err(DbError::Engine("a write that is only tried is not tried again".into())));
        Ok(db.map(|db| Self::new(Db::Writable(db), reopen, false, halt)))
    }

    /// The database at `path` for reading where its rows are and not what they hold: of a row too large for a page only
    /// the first page is read, which has its key and its length, and the rest of it reads as zeros.
    ///
    /// # Errors
    /// As [`Database::open`].
    pub fn open_places(path: &std::path::Path) -> Result<Self, DbError> {
        let halt = Halt::new();
        let flag = Arc::new(AtomicBool::new(false));
        let db = halt.run(|| dry_run(path, Reads::FirstPages).and_then(|d| builder(&flag).open_read_only_with_backend(d)).map_err(open_err))??;
        let reopen: Reopen = Box::new(|| Err(DbError::Engine("a file read for its places is not opened again".into())));
        Ok(Self::new(Db::ReadOnly(db), reopen, false, halt))
    }

    /// Open (or create, when empty) a database over `backend`: memory, or a fault-injecting
    /// backend in tests. The backend is cloned to reopen it after an I/O error.
    ///
    /// # Errors
    /// The bytes are not a redb database, or the engine failed.
    pub fn with_backend<B: StorageBackend + Clone>(backend: B) -> Result<Self, DbError> {
        let flag = Arc::new(AtomicBool::new(false));
        let halt = Halt::new();
        let db = halt.run(|| builder(&flag).create_with_backend(backend.clone()).map_err(open_err))??;
        let reopen: Reopen = Box::new(move || {
            let b = builder(&Arc::new(AtomicBool::new(false)));
            Ok(Db::Writable(b.create_with_backend(backend.clone()).map_err(open_err)?))
        });
        Ok(Self::new(Db::Writable(db), reopen, flag.load(Ordering::SeqCst), halt))
    }

    /// Open the database over `backend` read-only: redb neither repairs nor writes it, and reads pages only when
    /// asked (a fault-injecting backend in tests). It is never reopened.
    ///
    /// # Errors
    /// The bytes are not a redb database, or need a repair.
    pub fn with_backend_read_only<B: StorageBackend>(backend: B) -> Result<Self, DbError> {
        let flag = Arc::new(AtomicBool::new(false));
        let halt = Halt::new();
        let db = halt.run(|| builder(&flag).open_read_only_with_backend(backend).map_err(open_err))??;
        let reopen: Reopen = Box::new(|| Err(DbError::Engine("a read-only database over a backend is not reopened".into())));
        Ok(Self::new(Db::ReadOnly(db), reopen, flag.load(Ordering::SeqCst), halt))
    }

    /// Open the database whose bytes are part of the program, for reading only. They stay where they are: redb reads its header, and
    /// after that the pages it is asked for.
    ///
    /// # Errors
    /// The bytes are not a redb database, or one that was not closed.
    pub fn from_fixed(bytes: &'static [u8]) -> Result<Self, DbError> {
        Self::with_backend_read_only(crate::backend::FixedBackend(bytes))
    }

    /// Make a whole new database file at `path`, so that there is never half a file under that name: `fill` makes and closes the
    /// file under the name it is given, with [`Database::create_unflushed`]; it is compacted, looked at by `check`, flushed once, and
    /// given its name. With `replace` it takes the place of a file at `path`. `failed` says a failure of these steps in the caller's
    /// words; `AlreadyExists` is a file at `path` that was not to be replaced.
    ///
    /// The folder's entry for it is not flushed yet ([`crate::disk::settle_entry`]).
    ///
    /// # Errors
    /// What `fill`, `check` or `failed` said. What was at `path` is unchanged, and nothing else is left.
    pub fn write_whole<E>(
        path: &std::path::Path, replace: bool, fill: impl FnOnce(&std::path::Path) -> Result<(), E>,
        check: impl FnOnce(&std::path::Path) -> Result<(), E>, failed: impl Fn(std::io::Error) -> E,
    ) -> Result<(), E> {
        let temp = crate::disk::temp_path(path);
        let made = (|| {
            fill(&temp)?;
            Self::open_unflushed(&temp).and_then(|mut db| db.compact()).map_err(|e| failed(std::io::Error::other(e.to_string())))?;
            check(&temp)?;
            // The one wait for the disk: from here on the file is whole, whatever happens.
            crate::disk::flush_file(&temp).map_err(&failed)?;
            if replace { crate::disk::replace(&temp, path) } else { crate::disk::put_new(&temp, path) }.map_err(&failed)
        })();
        if made.is_err() {
            let _ = crate::disk::remove_file(&temp);
        }
        made
    }

    /// Open a database from its bytes, held in memory by redb's own in-memory backend. The bytes
    /// are moved into the backend once and the caller's buffer is released; nothing else keeps a
    /// copy. Writes go to the memory copy only, and cannot fail, so the handle is never reopened.
    ///
    /// # Errors
    /// The bytes are not a redb database.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, DbError> {
        let backend = redb::backends::InMemoryBackend::new();
        backend.set_len(bytes.len() as u64).map_err(engine)?;
        backend.write(0, &bytes).map_err(engine)?;
        drop(bytes);
        // redb's default mode: `SingleWriter` coordinates processes through file locks, which a
        // buffer in memory has none of (and needs none: one handle owns it).
        let flag = Arc::new(AtomicBool::new(false));
        let mut b = redb::Database::builder();
        let seen = flag.clone();
        b.set_repair_callback(move |_| seen.store(true, Ordering::SeqCst));
        let halt = Halt::new();
        let db = halt.run(|| b.create_with_backend(backend).map_err(open_err))??;
        let reopen: Reopen = Box::new(|| Err(DbError::Engine("a database held in memory cannot be reopened".into())));
        Ok(Self::new(Db::Writable(db), reopen, flag.load(Ordering::SeqCst), halt))
    }

    /// Run `f` on the database under the handle's [`Halt`]; after redb's "an earlier I/O error", reopen it once,
    /// recovering to its last commit, and run `f` again.
    fn with_db<T>(&self, f: impl Fn(&Db) -> Result<T, DbError>) -> Result<T, DbError> {
        self.halt.run(|| self.with_db_unguarded(f))?
    }

    fn with_db_unguarded<T>(&self, f: impl Fn(&Db) -> Result<T, DbError>) -> Result<T, DbError> {
        let first = {
            let g = self.db.read().map_err(|_| poisoned())?;
            match g.as_ref() {
                Some(db) => f(db),
                None => Err(DbError::PreviousIo),
            }
        };
        match first {
            Err(DbError::PreviousIo) => {
                {
                    let mut g = self.db.write().map_err(|_| poisoned())?;
                    let written = matches!(g.as_ref(), Some(Db::Writable(_)));
                    // The failed handle goes first: the file allows one writer.
                    self.halt.drop_guarded(g.take());
                    *g = Some(match &self.lazy {
                        // Nothing was written through it: reading a file again, damaged or not, does not write it.
                        Some(path) if !written => Db::ReadOnly(open_read_only(&builder(&Arc::new(AtomicBool::new(false))), path).map_err(open_err)?),
                        _ => (self.reopen)()?,
                    });
                }
                let g = self.db.read().map_err(|_| poisoned())?;
                match g.as_ref() {
                    Some(db) => f(db),
                    None => Err(DbError::PreviousIo),
                }
            }
            other => other,
        }
    }

    /// Whether this handle may write.
    pub fn writable(&self) -> bool {
        self.lazy.is_some() || self.db.read().is_ok_and(|g| matches!(g.as_ref(), Some(Db::Writable(_))))
    }

    /// Whether redb repaired the file while opening it.
    pub fn repaired(&self) -> bool {
        self.repaired
    }

    /// A consistent read view. While a save waits for the views to close, a thread that holds none waits its turn.
    ///
    /// # Errors
    /// The engine could not start a read.
    pub fn read(&self) -> Result<View, DbError> {
        self.views.give_way();
        self.with_db(|db| {
            // Counted while the handle is held, so no change of it can slip in between.
            let ticket = Ticket::new(&self.views);
            let txn = match db {
                Db::Writable(db) => db.begin_read(),
                Db::ReadOnly(db) => db.begin_read(),
            }
            .map_err(begin_err)?;
            Ok(View { txn, _ticket: ticket })
        })
    }

    /// One write transaction, with quick-repair on: committed durably before its commit returns.
    ///
    /// # Errors
    /// [`DbError::ReadOnly`], or the engine could not start a write.
    pub fn write(&self) -> Result<WriteTransaction, DbError> {
        self.upgrade()?;
        self.with_db(|db| {
            let Db::Writable(db) = db else { return Err(DbError::ReadOnly) };
            let mut txn = db.begin_write().map_err(begin_err)?;
            txn.set_quick_repair(true);
            Ok(txn)
        })
    }

    /// Engine compaction: returns free pages; drops nothing stored.
    ///
    /// # Errors
    /// [`DbError::ReadOnly`], or the engine failed.
    pub fn compact(&mut self) -> Result<bool, DbError> {
        self.upgrade()?;
        let halt = self.halt.clone();
        let g = self.db.get_mut().map_err(|_| poisoned())?;
        let Some(Db::Writable(db)) = g.as_mut() else { return Err(DbError::ReadOnly) };
        halt.run(|| db.compact().map_err(engine))?
    }

    /// redb's own integrity check (reads every page; repairs the allocator state).
    ///
    /// # Errors
    /// [`DbError::ReadOnly`], or the engine failed.
    pub fn check_integrity(&mut self) -> Result<bool, DbError> {
        self.upgrade()?;
        let halt = self.halt.clone();
        let g = self.db.get_mut().map_err(|_| poisoned())?;
        let Some(Db::Writable(db)) = g.as_mut() else { return Err(DbError::ReadOnly) };
        halt.run(|| db.check_integrity().map_err(engine))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How long a save waits for its turn, without the disk's own time: readers that never pause hold it up for no longer
    /// than the views already open.
    #[test]
    fn the_handle_is_free_soon_however_busy_the_file_is_read() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("turn.redb");
        drop(Database::create(&path).unwrap());
        let db = Database::open(&path, true).unwrap();
        let done = AtomicBool::new(false);
        let waits: Vec<Option<Duration>> = std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| {
                    while !done.load(Ordering::Relaxed) {
                        let _view = db.read().unwrap();
                        std::thread::sleep(Duration::from_millis(2));
                        let _another = db.read().unwrap();
                    }
                });
            }
            let mut waits = Vec::new();
            while waits.len() < 10 && !waits.contains(&None) {
                std::thread::sleep(Duration::from_millis(20));
                let from = Instant::now();
                waits.push(db.unread().unwrap().map(|_| from.elapsed()));
            }
            done.store(true, Ordering::Relaxed);
            waits
        });
        assert!(waits.iter().all(|w| w.is_some_and(|w| w < Duration::from_millis(900))), "{waits:?}");
    }
}
