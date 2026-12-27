//! The project database behind ECAD's append-only API. Opening, transactions and
//! reopening after an I/O error are ecad-store's generic redb handle ([`ecad_store::db`]); this
//! module adds the project tables and the rules about what may be written.
//!
//! The only write paths are those of [`Writer`]: append a `transactions` row directly after a
//! branch's last one, pack stored steps into blocks of the same steps ([`Writer::pack_steps`]), insert a chunk or asset that
//! is not stored yet, and put or remove `branches`, `versions` and `meta` rows (only the names `meta` allows). No code path
//! changes or loses a step in a file; the copy in memory of what a damaged file still gives is made row by row
//! ([`Writer::put_row`]). An asset no row names may be removed
//! ([`crate::project::Project::remove_unused_assets`]). Every write of one save happens in one redb write transaction
//! with quick-repair on, committed durably before [`Writer::commit`] returns.
//!
//! Every read and write runs under the database's halt flag ([`ecad_store::Halt`]): a damaged page that makes
//! redb panic is [`StoreError::Halted`], and the database is halted, so every later call returns that error
//! without reading the file again.

use std::ops::RangeInclusive;

use ecad_store::Halt;
use ecad_store::db::{Database, DbError, View};
use redb::{ReadTransaction, ReadableTable, ReadableTableMetadata, StorageBackend, TableDefinition, TableHandle, WriteTransaction};

use super::pack;
use super::schema::{
    ASSETS, AssetRow, BRANCHES, BranchId, BranchRecord, CHUNKS, META, META_NAMES, NAMES, RowKind, TRANSACTIONS, VERSIONS, VersionRecord, asset_hash,
    asset_value, key_seq, tx_key, tx_value, version_key,
};
use crate::chain::{self, Hash};
use crate::compact::Names;
use crate::steps::{Run, StepRow};

/// Why the database could not be read or written.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StoreError {
    /// The engine reported a failure (I/O, a damaged page, a lock).
    #[error("{0}")]
    Engine(String),
    /// Another process has the database open for writing.
    #[error("the file is open for writing in another process")]
    Busy,
    /// The system refused access to the file (its permissions, or another program holding it).
    #[error("{0}")]
    Denied(String),
    /// A write the append-only API refuses.
    #[error("refused: {0}")]
    Refused(String),
    /// A stored value that does not decode.
    #[error("damaged: {0}")]
    Damaged(String),
    /// A damaged page stopped the storage engine (redb panicked on it), now or earlier through this database. The
    /// database is halted: nothing more is read or written through it.
    #[error("the file is damaged and cannot be read: {0}")]
    Halted(String),
    /// An earlier write failed and the engine refuses this handle until it is reopened (done
    /// once, automatically).
    #[error("an earlier write to the file failed; the file was reopened")]
    PreviousIo,
    /// The database was opened read-only.
    #[error("the file was opened read-only")]
    ReadOnly,
}

fn engine(e: impl std::fmt::Display) -> StoreError {
    StoreError::Engine(e.to_string())
}

/// Every table, in schema order, by name.
pub const TABLES: [&str; 7] = ["meta", "branches", "names", "transactions", "versions", "chunks", "assets"];

/// An open project database: ecad-store's generic redb handle ([`ecad_store::db::Database`]),
/// with the project tables and ECAD's append-only API on top.
pub struct Store {
    db: Database,
}

impl std::fmt::Debug for Store {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Store").field("writable", &self.writable()).field("repaired", &self.repaired()).finish()
    }
}

impl From<DbError> for StoreError {
    fn from(e: DbError) -> Self {
        match e {
            DbError::Engine(e) => StoreError::Engine(e),
            DbError::Busy => StoreError::Busy,
            DbError::Denied(e) => StoreError::Denied(e),
            e @ DbError::Exists(_) => StoreError::Refused(e.to_string()),
            DbError::PreviousIo => StoreError::PreviousIo,
            DbError::ReadOnly => StoreError::ReadOnly,
            DbError::Halted(e) => StoreError::Halted(e),
        }
    }
}

impl From<ecad_store::Halted> for StoreError {
    fn from(h: ecad_store::Halted) -> Self {
        StoreError::Halted(h.0)
    }
}

impl Store {
    /// Create a new, empty project database at `path`, with create-new semantics: an existing
    /// file is never replaced.
    ///
    /// # Errors
    /// [`StoreError::Refused`] when `path` exists; the file could not be created (it is then
    /// removed).
    pub fn create(path: &std::path::Path) -> Result<Self, StoreError> {
        Self::fresh(path, Database::create(path)?)
    }

    fn fresh(path: &std::path::Path, db: Database) -> Result<Self, StoreError> {
        let me = Self { db };
        // The file is ours from here: a failure removes it.
        if let Err(e) = me.init() {
            drop(me);
            let _ = ecad_store::disk::remove_file(path);
            return Err(e);
        }
        Ok(me)
    }

    /// [`Store::create`] for a file made under a temporary name, without flushes ([`Database::create_unflushed`]).
    ///
    /// # Errors
    /// As [`Store::create`].
    pub fn create_unflushed(path: &std::path::Path) -> Result<Self, StoreError> {
        Self::fresh(path, Database::create_unflushed(path)?)
    }

    /// Open a file [`Store::create_unflushed`] made again, still without flushes.
    ///
    /// # Errors
    /// The file could not be opened or is not a redb database.
    pub fn open_unflushed(path: &std::path::Path) -> Result<Self, StoreError> {
        Ok(Self { db: Database::open_unflushed(path)? })
    }

    /// Open the project database at `path` as it is: for writing, but nothing is written yet, and a file that needs
    /// the engine's repair is refused ([`Database::open_as_is`]).
    ///
    /// # Errors
    /// As [`Store::open`]; the file needs a repair.
    pub fn open_as_is(path: &std::path::Path) -> Result<Self, StoreError> {
        Ok(Self { db: Database::open_as_is(path)? })
    }

    /// Open the project database at `path`, for writing or read-only.
    ///
    /// # Errors
    /// The file could not be opened, is not a redb database, or [`StoreError::Busy`].
    pub fn open(path: &std::path::Path, writable: bool) -> Result<Self, StoreError> {
        Ok(Self { db: Database::open(path, writable)? })
    }

    /// Open (or create, when empty) a project database over `backend`: memory, or a
    /// fault-injecting backend in tests. The backend is cloned to reopen it after an I/O error.
    ///
    /// # Errors
    /// As [`Store::open`].
    pub fn with_backend<B: StorageBackend + Clone>(backend: B) -> Result<Self, StoreError> {
        let me = Self { db: Database::with_backend(backend)? };
        me.init()?;
        Ok(me)
    }

    /// Open a project database over `backend` read-only; see [`Database::with_backend_read_only`].
    ///
    /// # Errors
    /// As [`Store::open`].
    pub fn with_backend_read_only<B: StorageBackend>(backend: B) -> Result<Self, StoreError> {
        Ok(Self { db: Database::with_backend_read_only(backend)? })
    }

    /// Open a project database from its bytes, held in memory; see
    /// [`Database::from_bytes`].
    ///
    /// # Errors
    /// The bytes are not a redb database.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, StoreError> {
        let me = Self { db: Database::from_bytes(bytes)? };
        me.init()?;
        Ok(me)
    }

    /// Make sure every table exists (an empty database has none).
    fn init(&self) -> Result<(), StoreError> {
        if !self.db.writable() {
            return Ok(());
        }
        let txn = self.db.write()?;
        txn.open_table(META).map_err(engine)?;
        txn.open_table(BRANCHES).map_err(engine)?;
        txn.open_table(NAMES).map_err(engine)?;
        txn.open_table(TRANSACTIONS).map_err(engine)?;
        txn.open_table(VERSIONS).map_err(engine)?;
        txn.open_table(CHUNKS).map_err(engine)?;
        txn.open_table(ASSETS).map_err(engine)?;
        txn.commit().map_err(engine)
    }

    /// Why a save could not be written to the file at `path`: a damaged page where the storage engine would have to go. A
    /// save is tried, with one more change on every branch, and nothing of it reaches the file. Then every place where a
    /// picture or a background drawing can come to stand is looked at, its bytes unread. `None` as well when the file cannot
    /// be asked now, because another session is writing it. The caller has the file open for reading, which on Windows
    /// keeps others from locking what is read here.
    ///
    /// `ours`: this session has the file's lock, so nothing changes it meanwhile.
    pub fn unwritable(path: &std::path::Path, ours: bool) -> Option<StoreError> {
        let stops = |tried: Result<(), StoreError>| tried.err().filter(|e| !matches!(e, StoreError::Busy | StoreError::Denied(_)));
        let dry = match Database::open_dry(path, ours) {
            Ok(Some(db)) => stops(Self { db }.try_a_save()),
            Ok(None) => None,
            Err(e) => stops(Err(e.into())),
        };
        dry.or_else(|| stops(Self { db: Database::open_places(path).ok()? }.reader().and_then(|r| r.places())))
    }

    /// Write every row that a save writes over, and one new one where a save adds one.
    fn try_a_save(&self) -> Result<(), StoreError> {
        let r = self.reader()?;
        let (meta, branches) = (r.meta_all()?, r.branches()?);
        let last = branches.iter().map(|(id, _)| Ok((*id, r.last_seq(*id)?.unwrap_or(0)))).collect::<Result<Vec<_>, StoreError>>()?;
        let mut names = std::collections::BTreeMap::new();
        for (id, _) in &branches {
            names.insert(*id, r.names_row(*id)?.unwrap_or_default());
        }
        drop(r);
        let mut w = self.writer()?;
        for (name, value) in &meta {
            w.put_row("meta", name.as_bytes(), value)?;
        }
        for (id, rec) in &branches {
            w.put_branch(*id, rec)?;
        }
        for (id, seq) in last {
            w.put_row("names", &id.0, &names.remove(&id).unwrap_or_default())?;
            // The rows that a snapshot's packing would take.
            w.loose_steps(id, seq)?;
            let next = seq.saturating_add(1);
            w.put_row("transactions", &crate::schema::tx_key(id, next), b"tried")?;
            w.put_row("versions", &version_key(id, RowKind::Auto, &crate::schema::auto_name(next)), b"tried")?;
        }
        w.commit()
    }

    /// Whether this handle may write.
    pub fn writable(&self) -> bool {
        self.db.writable()
    }

    /// Whether redb repaired the file while opening it.
    pub fn repaired(&self) -> bool {
        self.db.repaired()
    }

    /// The error every call returns once a damaged page stopped the storage engine ([`StoreError::Halted`]).
    pub fn halted(&self) -> Option<StoreError> {
        self.db.halt().halted().map(|m| StoreError::Halted(m.to_string()))
    }

    /// A consistent read view.
    ///
    /// # Errors
    /// The engine could not start a read.
    pub fn reader(&self) -> Result<Reader, StoreError> {
        Ok(Reader { txn: Some(self.db.read()?), halt: self.db.halt().clone() })
    }

    /// Start a save: one redb write transaction, with quick-repair.
    ///
    /// # Errors
    /// [`StoreError::ReadOnly`], or the engine could not start a write.
    pub fn writer(&self) -> Result<Writer, StoreError> {
        Ok(Writer { txn: Some(self.db.write()?), halt: self.db.halt().clone() })
    }

    /// After a save: the file goes back to a read handle, so a close with nothing new writes nothing
    /// ([`Database::settle`]).
    pub fn settle(&self) {
        self.db.settle();
    }

    /// Open the file again on a new handle ([`Database::renew`]).
    ///
    /// # Errors
    /// The file could not be opened, or is still being read.
    pub fn renew(&self) -> Result<(), StoreError> {
        Ok(self.db.renew()?)
    }

    /// Engine compaction: returns free pages; drops nothing ECAD stored.
    ///
    /// # Errors
    /// [`StoreError::ReadOnly`], or the engine failed.
    pub fn compact(&mut self) -> Result<bool, StoreError> {
        Ok(self.db.compact()?)
    }

    /// redb's own integrity check (reads every page; repairs the allocator state).
    ///
    /// # Errors
    /// [`StoreError::ReadOnly`], or the engine failed.
    pub fn check_integrity(&mut self) -> Result<bool, StoreError> {
        Ok(self.db.check_integrity()?)
    }
}

/// A table's row count and the bytes its rows take.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableStat {
    pub name: &'static str,
    pub rows: u64,
    pub stored_bytes: u64,
    pub metadata_bytes: u64,
    pub fragmented_bytes: u64,
}

/// A consistent read view of the database. Every read runs under the database's halt flag: a damaged page that
/// makes redb panic returns [`StoreError::Halted`] and halts the database.
pub struct Reader {
    /// `None` only while it is dropped.
    txn: Option<View>,
    halt: Halt,
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.halt.drop_guarded(self.txn.take());
    }
}

/// The transaction a view holds; `None` only while it is dropped or committed.
fn live<T>(txn: &Option<T>) -> Result<&T, StoreError> {
    txn.as_ref().ok_or_else(|| StoreError::Engine("the transaction has ended".into()))
}

/// Run `f`, which reads or writes through redb, under `halt` ([`Halt::run`]): a panic inside redb, now or earlier
/// on the same database, is [`StoreError::Halted`].
fn guard<T>(halt: &Halt, f: impl FnOnce() -> Result<T, StoreError>) -> Result<T, StoreError> {
    halt.run(f)?
}

fn table_stat<K: redb::Key + 'static, V: redb::Value + 'static>(txn: &ReadTransaction, def: TableDefinition<K, V>) -> Result<TableStat, StoreError> {
    let name = TABLES.into_iter().find(|n| *n == def.name()).unwrap_or("?");
    let t = txn.open_table(def).map_err(engine)?;
    let s = t.stats().map_err(engine)?;
    Ok(TableStat {
        name,
        rows: t.len().map_err(engine)?,
        stored_bytes: s.stored_bytes(),
        metadata_bytes: s.metadata_bytes(),
        fragmented_bytes: s.fragmented_bytes(),
    })
}

impl Reader {
    /// Go to every row that a save may come to stand beside: its key and its length, through all that leads there. The
    /// steps and the branches need no look: their new rows were tried.
    fn places(&self) -> Result<(), StoreError> {
        fn each<K: redb::Key + 'static>(txn: &ReadTransaction, def: TableDefinition<K, &'static [u8]>) -> Result<(), StoreError> {
            for row in txn.open_table(def).map_err(engine)?.iter().map_err(engine)? {
                let (key, value) = row.map_err(engine)?;
                std::hint::black_box((key.value(), value.value().len()));
            }
            Ok(())
        }
        guard(&self.halt, || {
            let txn = live(&self.txn)?;
            each(txn, ASSETS)?;
            each(txn, VERSIONS)?;
            each(txn, CHUNKS)
        })
    }

    /// A `meta` value, as stored (JSON).
    ///
    /// # Errors
    /// The engine failed.
    pub fn meta(&self, name: &str) -> Result<Option<Vec<u8>>, StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            let t = live(&self.txn)?.open_table(META).map_err(engine)?;
            Ok(t.get(name).map_err(engine)?.map(|v| v.value().to_vec()))
        })
    }

    /// Every `meta` row.
    ///
    /// # Errors
    /// The engine failed.
    pub fn meta_all(&self) -> Result<Vec<(String, Vec<u8>)>, StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            let t = live(&self.txn)?.open_table(META).map_err(engine)?;
            let mut out = Vec::new();
            for row in t.iter().map_err(engine)? {
                let (k, v) = row.map_err(engine)?;
                out.push((k.value().to_string(), v.value().to_vec()));
            }
            Ok(out)
        })
    }

    /// Every branch.
    ///
    /// # Errors
    /// The engine failed, or a row does not decode.
    pub fn branches(&self) -> Result<Vec<(BranchId, BranchRecord)>, StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            let t = live(&self.txn)?.open_table(BRANCHES).map_err(engine)?;
            let mut out = Vec::new();
            for row in t.iter().map_err(engine)? {
                let (k, v) = row.map_err(engine)?;
                let rec: BranchRecord = serde_json::from_slice(v.value()).map_err(|e| StoreError::Damaged(format!("branch row: {e}")))?;
                out.push((BranchId(k.value()), rec));
            }
            Ok(out)
        })
    }

    /// One branch.
    ///
    /// # Errors
    /// The engine failed, or the row does not decode.
    pub fn branch(&self, id: BranchId) -> Result<Option<BranchRecord>, StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            let t = live(&self.txn)?.open_table(BRANCHES).map_err(engine)?;
            let Some(v) = t.get(id.0).map_err(engine)? else { return Ok(None) };
            serde_json::from_slice(v.value()).map(Some).map_err(|e| StoreError::Damaged(format!("branch row: {e}")))
        })
    }

    /// The names and sessions that the steps of `branch` use, as its row says.
    ///
    /// # Errors
    /// The engine failed; the row is damaged, or not there for a branch that has steps ([`StoreError::Damaged`]).
    pub fn names(&self, branch: BranchId) -> Result<Names, StoreError> {
        match self.names_row(branch)? {
            Some(row) => Names::of_row(&row).map_err(|e| StoreError::Damaged(e.to_string())),
            None if self.last_seq(branch)?.is_none() => Ok(Names::default()),
            None => Err(StoreError::Damaged("the list of names is missing".into())),
        }
    }

    /// The `names` row of `branch`, as stored.
    fn names_row(&self, branch: BranchId) -> Result<Option<Vec<u8>>, StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            let t = live(&self.txn)?.open_table(NAMES).map_err(engine)?;
            Ok(t.get(branch.0).map_err(engine)?.map(|v| v.value().to_vec()))
        })
    }

    /// The rows that hold the steps `seqs` of `branch`, by key and in order: each under its last step, so the first may begin
    /// before the range and the last end after it. [`Reader::steps`] reads what they hold.
    ///
    /// # Errors
    /// The engine failed.
    pub fn step_rows(&self, branch: BranchId, seqs: RangeInclusive<u64>) -> Result<Vec<(u64, Vec<u8>)>, StoreError> {
        let mut out = Vec::new();
        self.each_step_row(branch, seqs, &mut |key, value| {
            out.push((key, value.to_vec()));
            Ok(true)
        })?;
        Ok(out)
    }

    /// [`Reader::step_rows`], one at a time, as long as `each` says to go on.
    ///
    /// # Errors
    /// The engine failed, or `each` did.
    pub(crate) fn each_step_row(
        &self, branch: BranchId, seqs: RangeInclusive<u64>, each: &mut dyn FnMut(u64, &[u8]) -> Result<bool, StoreError>,
    ) -> Result<(), StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            if seqs.is_empty() {
                return Ok(());
            }
            let t = live(&self.txn)?.open_table(TRANSACTIONS).map_err(engine)?;
            for row in t.range(tx_key(branch, *seqs.start())..=tx_key(branch, u64::MAX)).map_err(engine)? {
                let (k, v) = row.map_err(engine)?;
                let key = key_seq(&k.value());
                if !each(key, v.value())? || key >= *seqs.end() {
                    break;
                }
            }
            Ok(())
        })
    }

    /// The highest `seq` stored for `branch`.
    ///
    /// # Errors
    /// The engine failed.
    pub fn last_seq(&self, branch: BranchId) -> Result<Option<u64>, StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            let t = live(&self.txn)?.open_table(TRANSACTIONS).map_err(engine)?;
            let mut r = t.range(tx_key(branch, 0)..=tx_key(branch, u64::MAX)).map_err(engine)?;
            match r.next_back() {
                Some(row) => Ok(Some(key_seq(&row.map_err(engine)?.0.value()))),
                None => Ok(None),
            }
        })
    }

    /// A version row.
    ///
    /// # Errors
    /// The engine failed, or the row does not decode.
    pub fn version(&self, branch: BranchId, kind: RowKind, name: &str) -> Result<Option<VersionRecord>, StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            let t = live(&self.txn)?.open_table(VERSIONS).map_err(engine)?;
            let Some(v) = t.get(version_key(branch, kind, name).as_slice()).map_err(engine)? else { return Ok(None) };
            serde_json::from_slice(v.value()).map(Some).map_err(|e| StoreError::Damaged(format!("version row: {e}")))
        })
    }

    /// The version rows of `kind` on `branch`, in key order (for automatic snapshots, `seq`
    /// order).
    ///
    /// # Errors
    /// As [`Reader::version`].
    pub fn versions(&self, branch: BranchId, kind: RowKind) -> Result<Vec<VersionRecord>, StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            let t = live(&self.txn)?.open_table(VERSIONS).map_err(engine)?;
            let lo = version_key(branch, kind, "");
            let mut hi = branch.0.to_vec();
            hi.push(kind.byte() + 1);
            let mut out = Vec::new();
            for row in t.range(lo.as_slice()..hi.as_slice()).map_err(engine)? {
                let (_, v) = row.map_err(engine)?;
                out.push(serde_json::from_slice(v.value()).map_err(|e| StoreError::Damaged(format!("version row: {e}")))?);
            }
            Ok(out)
        })
    }

    /// The automatic snapshot with the highest `seq` at or before `seq` on `branch`.
    ///
    /// # Errors
    /// As [`Reader::version`].
    pub fn auto_at_or_before(&self, branch: BranchId, seq: u64) -> Result<Option<VersionRecord>, StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            let t = live(&self.txn)?.open_table(VERSIONS).map_err(engine)?;
            let lo = version_key(branch, RowKind::Auto, "");
            let hi = version_key(branch, RowKind::Auto, &super::schema::auto_name(seq));
            let mut r = t.range(lo.as_slice()..=hi.as_slice()).map_err(engine)?;
            match r.next_back() {
                Some(row) => {
                    let (_, v) = row.map_err(engine)?;
                    serde_json::from_slice(v.value()).map(Some).map_err(|e| StoreError::Damaged(format!("version row: {e}")))
                }
                None => Ok(None),
            }
        })
    }

    /// A stored chunk: flag and body.
    ///
    /// # Errors
    /// The engine failed, or the row is empty.
    pub fn chunk(&self, hash: &Hash) -> Result<Option<(u8, Vec<u8>)>, StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            let t = live(&self.txn)?.open_table(CHUNKS).map_err(engine)?;
            let Some(v) = t.get(*hash).map_err(engine)? else { return Ok(None) };
            let v = v.value();
            let flag = *v.first().ok_or_else(|| StoreError::Damaged("an empty chunk row".into()))?;
            Ok(Some((flag, v.get(1..).unwrap_or_default().to_vec())))
        })
    }

    /// A chunk's uncompressed body, checked against its hash.
    ///
    /// # Errors
    /// Missing, damaged, or not matching its hash.
    pub fn chunk_body(&self, hash: &Hash) -> Result<Vec<u8>, StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            let (flag, body) = self.chunk(hash)?.ok_or_else(|| StoreError::Damaged(format!("chunk {} is missing", crate::chain::hex(hash))))?;
            let body = pack::unpack(flag, &body).map_err(|e| StoreError::Damaged(e.to_string()))?;
            if super::schema::chunk_hash(&body) != *hash {
                return Err(StoreError::Damaged(format!("chunk {} does not match its hash", crate::chain::hex(hash))));
            }
            Ok(body)
        })
    }

    /// Every chunk's hash, flag and stored length.
    ///
    /// # Errors
    /// The engine failed.
    pub fn chunk_list(&self) -> Result<Vec<(Hash, u8, u64)>, StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            let t = live(&self.txn)?.open_table(CHUNKS).map_err(engine)?;
            let mut out = Vec::new();
            for row in t.iter().map_err(engine)? {
                let (k, v) = row.map_err(engine)?;
                let v = v.value();
                out.push((k.value(), v.first().copied().unwrap_or(0), v.len().saturating_sub(1) as u64));
            }
            Ok(out)
        })
    }

    /// Whether the asset with `hash` is stored.
    ///
    /// # Errors
    /// The engine failed.
    pub fn has_asset(&self, hash: &Hash) -> Result<bool, StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            let t = live(&self.txn)?.open_table(ASSETS).map_err(engine)?;
            Ok(t.get(*hash).map_err(engine)?.is_some())
        })
    }

    /// An asset: media type and bytes, unpacked. The caller checks them against `hash`.
    ///
    /// # Errors
    /// The engine failed, or the row does not decode or unpack.
    pub fn asset(&self, hash: &Hash) -> Result<Option<(String, Vec<u8>)>, StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            let t = live(&self.txn)?.open_table(ASSETS).map_err(engine)?;
            let Some(v) = t.get(*hash).map_err(engine)? else { return Ok(None) };
            let damaged = |e: crate::FileError| StoreError::Damaged(e.to_string());
            let row = AssetRow::read(v.value()).map_err(damaged)?;
            Ok(Some((row.media.to_string(), row.bytes().map_err(damaged)?.into_owned())))
        })
    }

    /// Row counts and sizes of every table.
    ///
    /// # Errors
    /// The engine failed.
    pub fn stats(&self) -> Result<Vec<TableStat>, StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            let txn = live(&self.txn)?;
            Ok(vec![
                table_stat(txn, META)?,
                table_stat(txn, BRANCHES)?,
                table_stat(txn, NAMES)?,
                table_stat(txn, TRANSACTIONS)?,
                table_stat(txn, VERSIONS)?,
                table_stat(txn, CHUNKS)?,
                table_stat(txn, ASSETS)?,
            ])
        })
    }

    /// Every row of every table as (table, key, stored value), in schema order, for exports.
    ///
    /// # Errors
    /// The engine failed.
    pub fn raw_rows(&self, mut each: impl FnMut(&'static str, &[u8], &[u8]) -> Result<(), StoreError>) -> Result<(), StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            {
                let t = live(&self.txn)?.open_table(META).map_err(engine)?;
                for row in t.iter().map_err(engine)? {
                    let (k, v) = row.map_err(engine)?;
                    each("meta", k.value().as_bytes(), v.value())?;
                }
            }
            macro_rules! fixed {
                ($def:expr, $name:literal) => {{
                    let t = live(&self.txn)?.open_table($def).map_err(engine)?;
                    for row in t.iter().map_err(engine)? {
                        let (k, v) = row.map_err(engine)?;
                        each($name, &k.value(), v.value())?;
                    }
                }};
            }
            fixed!(BRANCHES, "branches");
            fixed!(NAMES, "names");
            fixed!(TRANSACTIONS, "transactions");
            {
                let t = live(&self.txn)?.open_table(VERSIONS).map_err(engine)?;
                for row in t.iter().map_err(engine)? {
                    let (k, v) = row.map_err(engine)?;
                    each("versions", k.value(), v.value())?;
                }
            }
            fixed!(CHUNKS, "chunks");
            fixed!(ASSETS, "assets");
            Ok(())
        })
    }

    /// The rows of `table` with keys from `lo` to `hi` (of the table's key length), as (key, stored value) and in key
    /// order, or from the last to the first with `back`: for a damaged file, where `each` has had the rows before the
    /// place that does not read.
    ///
    /// # Errors
    /// The engine failed, or the rows are not in order.
    pub(crate) fn rows(&self, table: &str, lo: &[u8], hi: &[u8], back: bool, each: &mut dyn FnMut(&[u8], &[u8])) -> Result<(), StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            // A damaged page can lead the engine round in a circle.
            let mut last: Option<Vec<u8>> = None;
            let mut row = |k: &[u8], v: &[u8]| {
                if last.as_deref().is_some_and(|l| if back { k >= l } else { k <= l }) {
                    return Err(StoreError::Damaged("the rows are not in order".into()));
                }
                each(k, v);
                last = Some(k.to_vec());
                Ok(())
            };
            macro_rules! walk {
                ($def:expr, $lo:expr, $hi:expr, $key:expr) => {{
                    let t = live(&self.txn)?.open_table($def).map_err(engine)?;
                    let mut rows = t.range($lo..=$hi).map_err(engine)?;
                    while let Some(r) = if back { rows.next_back() } else { rows.next() } {
                        let (k, v) = r.map_err(engine)?;
                        row($key(&k.value()), v.value())?;
                    }
                }};
            }
            match table {
                "meta" => {
                    let t = live(&self.txn)?.open_table(META).map_err(engine)?;
                    let mut rows = t.iter().map_err(engine)?;
                    while let Some(r) = if back { rows.next_back() } else { rows.next() } {
                        let (k, v) = r.map_err(engine)?;
                        row(k.value().as_bytes(), v.value())?;
                    }
                }
                "branches" => walk!(BRANCHES, key::<16>(lo)?, key::<16>(hi)?, <[u8; 16]>::as_slice),
                "names" => walk!(NAMES, key::<16>(lo)?, key::<16>(hi)?, <[u8; 16]>::as_slice),
                "transactions" => walk!(TRANSACTIONS, key::<24>(lo)?, key::<24>(hi)?, <[u8; 24]>::as_slice),
                "versions" => {
                    let t = live(&self.txn)?.open_table(VERSIONS).map_err(engine)?;
                    let mut rows = t.range(lo..=hi).map_err(engine)?;
                    while let Some(r) = if back { rows.next_back() } else { rows.next() } {
                        let (k, v) = r.map_err(engine)?;
                        row(k.value(), v.value())?;
                    }
                }
                "chunks" => walk!(CHUNKS, key::<32>(lo)?, key::<32>(hi)?, <[u8; 32]>::as_slice),
                "assets" => walk!(ASSETS, key::<32>(lo)?, key::<32>(hi)?, <[u8; 32]>::as_slice),
                other => return Err(StoreError::Refused(format!("unknown table {other}"))),
            }
            Ok(())
        })
    }
}

/// `k` as a key of `N` bytes.
fn key<const N: usize>(k: &[u8]) -> Result<[u8; N], StoreError> {
    k.try_into().map_err(|_| StoreError::Engine(format!("a key of {} bytes where {N} were expected", k.len())))
}

/// A branch's last block (its last step and the chain value after it), and the rows of the steps after it.
type LooseSteps = (Option<(u64, Hash)>, Vec<(u64, Vec<u8>)>);

/// One save: a redb write transaction behind the append-only API. Dropping it without
/// [`Writer::commit`] writes nothing. Every write runs under the database's halt flag, as a [`Reader`]'s reads do.
pub struct Writer {
    /// `None` only after [`Writer::commit`] or while it is dropped.
    txn: Option<WriteTransaction>,
    halt: Halt,
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.halt.drop_guarded(self.txn.take());
    }
}

impl Writer {
    /// Put a `meta` row. Only the names the container format defines are accepted.
    ///
    /// # Errors
    /// [`StoreError::Refused`] for another name; the engine failed.
    pub fn set_meta(&mut self, name: &str, value: &serde_json::Value) -> Result<(), StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            if !META_NAMES.contains(&name) {
                return Err(StoreError::Refused(format!("meta name {name:?} is not part of the format")));
            }
            let bytes = serde_json::to_vec(value).map_err(engine)?;
            let mut t = live(&self.txn)?.open_table(META).map_err(engine)?;
            t.insert(name, bytes.as_slice()).map_err(engine)?;
            Ok(())
        })
    }

    /// A branch row, as this transaction sees it.
    ///
    /// # Errors
    /// The engine failed, or the row does not decode.
    pub fn branch(&self, id: BranchId) -> Result<Option<BranchRecord>, StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            let t = live(&self.txn)?.open_table(BRANCHES).map_err(engine)?;
            let Some(v) = t.get(id.0).map_err(engine)? else { return Ok(None) };
            serde_json::from_slice(v.value()).map(Some).map_err(|e| StoreError::Damaged(format!("branch row: {e}")))
        })
    }

    /// Put a branch row (a new branch, or its new head or status).
    ///
    /// # Errors
    /// The engine failed.
    pub fn put_branch(&mut self, id: BranchId, rec: &BranchRecord) -> Result<(), StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            let bytes = serde_json::to_vec(rec).map_err(engine)?;
            let mut t = live(&self.txn)?.open_table(BRANCHES).map_err(engine)?;
            t.insert(id.0, bytes.as_slice()).map_err(engine)?;
            Ok(())
        })
    }

    /// Put the names that the steps of `branch` use, those of this write included.
    ///
    /// # Errors
    /// The engine failed.
    pub fn put_names(&mut self, branch: BranchId, names: &Names) -> Result<u64, StoreError> {
        let row = names.row();
        self.put_row("names", &branch.0, &row)?;
        Ok(row.len() as u64)
    }

    /// Append transaction `seq` to `branch`: its chain value and its uncompressed record.
    ///
    /// # Errors
    /// [`StoreError::Refused`] unless `seq` comes directly after the branch's last stored step
    /// (append-only: a stored step is never replaced); the engine failed.
    pub fn append_tx(&mut self, branch: BranchId, seq: u64, chain: &Hash, record: &[u8]) -> Result<u64, StoreError> {
        let (flag, body) = pack::pack(record);
        self.append_row(branch, (seq, seq), &tx_value(flag, chain, &body))
    }

    /// Append the steps of `run` to `branch`, in a block when they make one.
    ///
    /// # Errors
    /// As [`Writer::append_tx`].
    pub(crate) fn append_run(&mut self, branch: BranchId, run: &Run) -> Result<u64, StoreError> {
        if let Some((first, last, row)) = run.row() {
            return self.append_row(branch, (first, last), &row);
        }
        run.steps().iter().try_fold(0, |n, (seq, chain, record)| Ok(n + self.append_tx(branch, *seq, chain, record)?))
    }

    /// Append a row that holds the steps `first` to `last`.
    fn append_row(&mut self, branch: BranchId, (first, last): (u64, u64), value: &[u8]) -> Result<u64, StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            let mut t = live(&self.txn)?.open_table(TRANSACTIONS).map_err(engine)?;
            let stored = {
                let mut r = t.range(tx_key(branch, 0)..=tx_key(branch, u64::MAX)).map_err(engine)?;
                match r.next_back() {
                    Some(row) => key_seq(&row.map_err(engine)?.0.value()),
                    None => 0,
                }
            };
            if stored.checked_add(1) != Some(first) {
                return Err(StoreError::Refused(format!("transaction {first} does not follow the branch's last stored transaction {stored}")));
            }
            t.insert(tx_key(branch, last), value).map_err(engine)?;
            Ok(value.len() as u64)
        })
    }

    /// The steps up to `upto` of `branch` that are rows of their own, after its last block, by `seq` and row, and the chain
    /// value that block ends with (`None`: there is no block, and they start with step 1).
    fn loose_steps(&self, branch: BranchId, upto: u64) -> Result<LooseSteps, StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            let t = live(&self.txn)?.open_table(TRANSACTIONS).map_err(engine)?;
            let mut out = Vec::new();
            let mut after = None;
            for row in t.range(tx_key(branch, 0)..=tx_key(branch, upto)).map_err(engine)?.rev() {
                let (k, v) = row.map_err(engine)?;
                let (key, value) = (key_seq(&k.value()), v.value());
                if let Ok(StepRow::Block { last, chain, .. }) = StepRow::read(key, value) {
                    after = Some((last, chain));
                    break;
                }
                out.push((key, value.to_vec()));
            }
            out.reverse();
            Ok((after, out))
        })
    }

    /// Pack the steps of `branch` up to `upto` that are rows of their own into blocks, in this write transaction; `seed` is
    /// the chain value before the branch's first step. The steps stay the same, and so do their chain values. What does not
    /// fill a block stays as it is, and so does a step that does not fit its chain value: the save goes on without packing
    /// it. Returns the bytes written.
    ///
    /// # Errors
    /// The engine failed.
    pub fn pack_steps(&mut self, branch: BranchId, upto: u64, seed: &Hash) -> Result<u64, StoreError> {
        let (after, rows) = self.loose_steps(branch, upto)?;
        let (mut last, mut prev) = after.unwrap_or((0, *seed));
        let mut run = Run::new(prev);
        let mut bytes = 0;
        for (seq, value) in rows {
            let Ok(row) = StepRow::read(seq, &value) else { return Ok(bytes) };
            let chain = row.chain();
            let record = row.unpacked().ok().filter(|r| last.checked_add(1) == Some(seq) && chain::tx_hash(&prev, r) == chain);
            // The run ends before a step that is not sound or does not fit.
            if record.as_ref().is_none_or(|r| !run.takes(r.len())) {
                bytes += self.replace_with_block(branch, &run)?;
                run = Run::new(if record.is_some() { prev } else { chain });
            }
            if let Some(record) = record {
                run.push(seq, chain, record);
                if run.is_full() {
                    bytes += self.replace_with_block(branch, &run)?;
                    run = Run::new(chain);
                }
            }
            (last, prev) = (seq, chain);
        }
        Ok(bytes)
    }

    /// Put the block of `run` in the place of the rows of its steps. A run that makes no block stays as it is stored.
    fn replace_with_block(&mut self, branch: BranchId, run: &Run) -> Result<u64, StoreError> {
        let Some((first, last, row)) = run.row() else { return Ok(0) };
        let halt = self.halt.clone();
        guard(&halt, || {
            let mut t = live(&self.txn)?.open_table(TRANSACTIONS).map_err(engine)?;
            for seq in first..last {
                t.remove(tx_key(branch, seq)).map_err(engine)?;
            }
            t.insert(tx_key(branch, last), row.as_slice()).map_err(engine)?;
            Ok(row.len() as u64)
        })
    }

    /// Insert a chunk unless one with that hash is stored. Returns the bytes written (0 when it
    /// was already stored).
    ///
    /// # Errors
    /// [`StoreError::Refused`] when `hash` is not the hash of `body`; the engine failed.
    pub fn put_chunk(&mut self, hash: &Hash, body: &[u8]) -> Result<u64, StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            if super::schema::chunk_hash(body) != *hash {
                return Err(StoreError::Refused("a chunk's hash does not match its body".into()));
            }
            let mut t = live(&self.txn)?.open_table(CHUNKS).map_err(engine)?;
            if t.get(*hash).map_err(engine)?.is_some() {
                return Ok(0);
            }
            let (flag, packed) = pack::pack(body);
            let mut value = Vec::with_capacity(1 + packed.len());
            value.push(flag);
            value.extend_from_slice(&packed);
            t.insert(*hash, value.as_slice()).map_err(engine)?;
            Ok(value.len() as u64)
        })
    }

    /// Whether the asset with `hash` is stored (in the file, or earlier in this write).
    ///
    /// # Errors
    /// The engine failed.
    pub fn has_asset(&mut self, hash: &Hash) -> Result<bool, StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            let t = live(&self.txn)?.open_table(ASSETS).map_err(engine)?;
            Ok(t.get(*hash).map_err(engine)?.is_some())
        })
    }

    /// Insert an asset unless it is stored already, packed or not (a damaged copy is written over). Returns its hash and
    /// the size of the row written, 0 when it was there.
    ///
    /// # Errors
    /// A media type over 255 bytes; the engine failed.
    pub fn put_asset(&mut self, media: &str, bytes: &[u8]) -> Result<(Hash, u64), StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            let hash = asset_hash(bytes);
            let mut t = live(&self.txn)?.open_table(ASSETS).map_err(engine)?;
            let is_it = |v: &[u8]| AssetRow::read(v).is_ok_and(|r| r.media == media && r.bytes().is_ok_and(|b| *b == *bytes));
            if t.get(hash).map_err(engine)?.is_some_and(|v| is_it(v.value())) {
                return Ok((hash, 0));
            }
            let value = asset_value(media, bytes).map_err(|e| StoreError::Refused(e.to_string()))?;
            t.insert(hash, value.as_slice()).map_err(engine)?;
            Ok((hash, value.len() as u64))
        })
    }

    /// Remove the asset `hash`. Only [`crate::project::Project::remove_unused_assets`] does, for one nothing names.
    ///
    /// # Errors
    /// The engine failed.
    pub(crate) fn remove_asset(&mut self, hash: &Hash) -> Result<(), StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            live(&self.txn)?.open_table(ASSETS).map_err(engine)?.remove(*hash).map_err(engine)?;
            Ok(())
        })
    }

    /// Put a version row.
    ///
    /// # Errors
    /// The engine failed.
    pub fn put_version(&mut self, branch: BranchId, rec: &VersionRecord) -> Result<(), StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            let bytes = serde_json::to_vec(rec).map_err(engine)?;
            let mut t = live(&self.txn)?.open_table(VERSIONS).map_err(engine)?;
            t.insert(version_key(branch, rec.kind, &rec.name).as_slice(), bytes.as_slice()).map_err(engine)?;
            Ok(())
        })
    }

    /// The version rows of `kind` on `branch` as this transaction sees them, in key order.
    ///
    /// # Errors
    /// The engine failed, or a row does not decode.
    pub fn versions(&self, branch: BranchId, kind: RowKind) -> Result<Vec<VersionRecord>, StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            let t = live(&self.txn)?.open_table(VERSIONS).map_err(engine)?;
            let lo = version_key(branch, kind, "");
            let mut hi = branch.0.to_vec();
            hi.push(kind.byte() + 1);
            let mut out = Vec::new();
            for row in t.range(lo.as_slice()..hi.as_slice()).map_err(engine)? {
                let (_, v) = row.map_err(engine)?;
                out.push(serde_json::from_slice(v.value()).map_err(|e| StoreError::Damaged(format!("version row: {e}")))?);
            }
            Ok(out)
        })
    }

    /// Set the description of a `versions` row this write transaction holds.
    ///
    /// # Errors
    /// No such row; the engine failed.
    pub(crate) fn describe_version(&mut self, branch: BranchId, kind: RowKind, name: &str, description: &str) -> Result<(), StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            let key = version_key(branch, kind, name);
            let rec = {
                let t = live(&self.txn)?.open_table(VERSIONS).map_err(engine)?;
                let v = t.get(key.as_slice()).map_err(engine)?;
                match v {
                    Some(v) => serde_json::from_slice::<VersionRecord>(v.value()).map_err(|e| StoreError::Damaged(e.to_string()))?,
                    None => return Err(StoreError::Refused(format!("version {name:?} has no row to describe"))),
                }
            };
            self.put_version(branch, &VersionRecord { description: Some(description.to_string()), ..rec })
        })
    }

    /// Remove a version row (a version unnamed by `UnnameVersion`, or a rescue dropping rows past
    /// the verified head). Its chunks stay until compaction.
    ///
    /// # Errors
    /// The engine failed.
    pub(crate) fn remove_version(&mut self, branch: BranchId, kind: RowKind, name: &str) -> Result<(), StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            let mut t = live(&self.txn)?.open_table(VERSIONS).map_err(engine)?;
            t.remove(version_key(branch, kind, name).as_slice()).map_err(engine)?;
            Ok(())
        })
    }

    /// Copy every row of `from` into this new, empty file, keeping the stored bytes: Save As.
    /// Each branch's transactions are copied in `seq` order and must have no gaps; with `cut`,
    /// that branch's rows after that `seq` are left out (a rescue of what verified). Returns the
    /// bytes copied.
    ///
    /// # Errors
    /// [`StoreError::Refused`] when this file is not empty or a branch's rows have a gap; the
    /// engine failed.
    pub fn copy_all(&mut self, from: &Reader, cut: Option<(BranchId, u64)>) -> Result<u64, StoreError> {
        Ok(self.copy_until(from, cut, &|| false)?.unwrap_or_default())
    }

    /// [`Writer::copy_all`], asking `stop` at each row; `None` when it said stop, and this file is then not to be
    /// committed.
    ///
    /// # Errors
    /// As [`Writer::copy_all`].
    pub fn copy_until(&mut self, from: &Reader, cut: Option<(BranchId, u64)>, stop: &dyn Fn() -> bool) -> Result<Option<u64>, StoreError> {
        let mut stopped = false;
        let halt = self.halt.clone();
        guard(&halt, || {
            {
                let t = live(&self.txn)?.open_table(TRANSACTIONS).map_err(engine)?;
                if !t.is_empty().map_err(engine)? {
                    return Err(StoreError::Refused("Save As copies only into an empty file".into()));
                }
            }
            let mut bytes = 0u64;
            let mut last: Option<([u8; 16], u64)> = None;
            let mut meta = live(&self.txn)?.open_table(META).map_err(engine)?;
            let mut branches = live(&self.txn)?.open_table(BRANCHES).map_err(engine)?;
            let mut names = live(&self.txn)?.open_table(NAMES).map_err(engine)?;
            let mut txs = live(&self.txn)?.open_table(TRANSACTIONS).map_err(engine)?;
            let mut versions = live(&self.txn)?.open_table(VERSIONS).map_err(engine)?;
            let mut chunks = live(&self.txn)?.open_table(CHUNKS).map_err(engine)?;
            let mut assets = live(&self.txn)?.open_table(ASSETS).map_err(engine)?;
            let fixed = |k: &[u8], n: usize| -> Result<Vec<u8>, StoreError> {
                if k.len() == n { Ok(k.to_vec()) } else { Err(StoreError::Engine(format!("a key of {} bytes where {n} were expected", k.len()))) }
            };
            let copied = from.raw_rows(|table, k, v| {
                if stop() {
                    stopped = true;
                    return Err(StoreError::Refused("stopped".into()));
                }
                bytes += (k.len() + v.len()) as u64;
                let e = |e: redb::StorageError| StoreError::Engine(e.to_string());
                match table {
                    "meta" => {
                        let name = std::str::from_utf8(k).map_err(|e| StoreError::Engine(e.to_string()))?;
                        meta.insert(name, v).map_err(e)?;
                    }
                    "branches" => {
                        let mut key = [0u8; 16];
                        key.copy_from_slice(&fixed(k, 16)?);
                        branches.insert(key, v).map_err(e)?;
                    }
                    "names" => {
                        let mut key = [0u8; 16];
                        key.copy_from_slice(&fixed(k, 16)?);
                        // A rescue keeps the names of the steps it keeps.
                        let kept = match cut.filter(|(b, _)| b.0 == key) {
                            Some((_, seq)) => Names::of_row(v).map_err(|e| StoreError::Engine(e.to_string()))?.at(seq).row(),
                            None => v.to_vec(),
                        };
                        names.insert(key, kept.as_slice()).map_err(e)?;
                    }
                    "transactions" => {
                        let mut key = [0u8; 24];
                        key.copy_from_slice(&fixed(k, 24)?);
                        let mut b = [0u8; 16];
                        b.copy_from_slice(key.get(..16).unwrap_or(&[0u8; 16]));
                        let row = StepRow::read(key_seq(&key), v).map_err(|e| StoreError::Engine(e.to_string()))?;
                        let expected = match last {
                            Some((lb, ls)) if lb == b => ls.saturating_add(1),
                            _ => 1,
                        };
                        let cut = cut.filter(|(cb, _)| cb.0 == b).map_or(u64::MAX, |(_, cs)| cs);
                        if row.first() > cut {
                            // A rescue copies only what verified.
                            return Ok(());
                        }
                        if row.first() != expected {
                            return Err(StoreError::Engine(format!("transaction {} follows {} on its branch", row.first(), expected - 1)));
                        }
                        last = Some((b, row.last()));
                        if row.last() > cut {
                            // The block goes on past what verified: the steps up to there, each a row of its own.
                            for step in row.steps().map_err(|e| StoreError::Engine(e.to_string()))?.iter().filter(|s| s.seq <= cut) {
                                let (flag, body) = pack::pack(&step.record);
                                txs.insert(tx_key(BranchId(b), step.seq), tx_value(flag, &step.chain, &body).as_slice()).map_err(e)?;
                            }
                            return Ok(());
                        }
                        txs.insert(key, v).map_err(e)?;
                    }
                    "versions" => {
                        versions.insert(k, v).map_err(e)?;
                    }
                    "chunks" => {
                        let mut key = [0u8; 32];
                        key.copy_from_slice(&fixed(k, 32)?);
                        chunks.insert(key, v).map_err(e)?;
                    }
                    "assets" => {
                        let mut key = [0u8; 32];
                        key.copy_from_slice(&fixed(k, 32)?);
                        assets.insert(key, v).map_err(e)?;
                    }
                    other => return Err(StoreError::Engine(format!("unknown table {other}"))),
                }
                Ok(())
            });
            if stopped {
                return Ok(None);
            }
            copied.map_err(|e| match e {
                StoreError::Engine(m) => StoreError::Refused(m),
                e => e,
            })?;
            Ok(Some(bytes))
        })
    }

    /// Put a row as it is stored: into the copy in memory a damaged file is read into, which may have gaps, and where a
    /// row is made whole before. The caller has checked it.
    ///
    /// # Errors
    /// No such table, or a key of another length; the engine failed.
    pub(crate) fn put_row(&mut self, table: &str, k: &[u8], v: &[u8]) -> Result<(), StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            let txn = live(&self.txn)?;
            match table {
                "meta" => {
                    let name = std::str::from_utf8(k).map_err(engine)?;
                    txn.open_table(META).map_err(engine)?.insert(name, v).map_err(engine)?;
                }
                "branches" => drop(txn.open_table(BRANCHES).map_err(engine)?.insert(key::<16>(k)?, v).map_err(engine)?),
                "names" => drop(txn.open_table(NAMES).map_err(engine)?.insert(key::<16>(k)?, v).map_err(engine)?),
                "transactions" => drop(txn.open_table(TRANSACTIONS).map_err(engine)?.insert(key::<24>(k)?, v).map_err(engine)?),
                "versions" => drop(txn.open_table(VERSIONS).map_err(engine)?.insert(k, v).map_err(engine)?),
                "chunks" => drop(txn.open_table(CHUNKS).map_err(engine)?.insert(key::<32>(k)?, v).map_err(engine)?),
                "assets" => drop(txn.open_table(ASSETS).map_err(engine)?.insert(key::<32>(k)?, v).map_err(engine)?),
                other => return Err(StoreError::Refused(format!("unknown table {other}"))),
            }
            Ok(())
        })
    }

    /// Take the step row `seq` of `branch` out of the copy in memory of a damaged file: it does not fit its neighbour.
    ///
    /// # Errors
    /// The engine failed.
    pub(crate) fn drop_row(&mut self, branch: BranchId, seq: u64) -> Result<(), StoreError> {
        let halt = self.halt.clone();
        guard(&halt, || {
            live(&self.txn)?.open_table(TRANSACTIONS).map_err(engine)?.remove(tx_key(branch, seq)).map_err(engine)?;
            Ok(())
        })
    }

    /// Commit durably: after a crash, all of this save is in the file or none of it.
    ///
    /// # Errors
    /// The engine failed; nothing of this save is in the file.
    pub fn commit(mut self) -> Result<(), StoreError> {
        let halt = self.halt.clone();
        let txn = self.txn.take().ok_or_else(|| StoreError::Engine("the transaction has ended".into()))?;
        guard(&halt, || txn.commit().map_err(engine))
    }
}

/// The table names in schema order, with a short description each (for inspection).
pub fn table_descriptions() -> [(&'static str, &'static str); 7] {
    [
        ("meta", "container facts"),
        ("branches", "branch ID -> name, status, parent, fork point, head"),
        ("names", "branch ID -> the names and sessions its steps use, by number"),
        ("transactions", "(branch, last seq) -> flag, chain value, a record or a block of them"),
        ("versions", "(branch, kind, name) -> point, chunks, release"),
        ("chunks", "chunk hash -> flag, body"),
        ("assets", "asset hash -> flag, media type, body"),
    ]
}
