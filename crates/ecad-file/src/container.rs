//! What every file of ours has in its database, whatever it holds: `meta`, `assets`, and the version of its form.
//!
//! # Semantics
//! - A project and a library are the same kind of container with other tables beside these two. `meta.format` says which it is
//!   ([`Holds`]), and [`check`] refuses one for the other before anything else of it is read.
//! - [`Rows`] is a consistent view and [`Change`] one transaction. Each call into the storage engine runs under the database's halt
//!   flag ([`ecad_store::Halt`]): a damaged page is an error, never a panic.
//! - [`TextTable`] is a table with a text for a key. Its rows come in order; a damaged page that leads round in a circle is found.
//!
//! Excluded: which tables a file has and what stands in them ([`crate::store`] for a project, `ecad-library` for a library).

use ecad_store::Halt;
use ecad_store::db::{Database, View};
use redb::{ReadableTable, ReadableTableMetadata, TableDefinition, WriteTransaction};
use serde_json::{Value, json};

use crate::FileError;
use crate::chain::Hash;
use crate::project::{OpenError, OtherVersion};
use crate::schema::{ASSETS, AssetRow, CODEC, CONTAINER_VERSION, META, asset_hash, asset_value};
use crate::store::{StoreError, engine};

/// What a file holds (`meta.format`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holds {
    Project,
    Library,
}

impl Holds {
    /// Its word in `meta.format`.
    pub fn word(self) -> &'static str {
        match self {
            Holds::Project => "ecad-project",
            Holds::Library => "ecad-library",
        }
    }

    fn named(self) -> &'static str {
        match self {
            Holds::Project => "an ECAD project file",
            Holds::Library => "an ECAD library file",
        }
    }
}

/// Refuse a file that does not hold `want`, or in another version of the container or of the records than this build's, `records`.
/// Read before anything else of the file is decoded, so a file of another version is said to be one, never damaged. The whole
/// `meta` table is read first: a damaged page there stops the storage engine here.
///
/// # Errors
/// Which of them it is; `meta` does not read.
pub fn check(r: &Rows, want: Holds, records: u64) -> Result<(), OpenError> {
    r.meta_all()?;
    let format = r.meta_json("format")?;
    let word = format.as_ref().and_then(Value::as_str);
    if word != Some(want.word()) {
        let other = [Holds::Project, Holds::Library].into_iter().find(|h| word == Some(h.word()));
        return Err(OpenError::Unsupported(match other {
            Some(other) => format!("it is {}, not {}", other.named(), want.named()),
            None => format!("not {} (format {format:?})", want.named()),
        }));
    }
    // The version of the records first: a file of another one may have another container too.
    let version = r.meta_json("schema_version")?.and_then(|v| v.as_u64()).unwrap_or(0);
    if want == Holds::Project && version != 0 && version != records {
        let writer = r.meta_json("writer").ok().flatten();
        return Err(OtherVersion::new(version, writer.as_ref().and_then(Value::as_str)).into());
    }
    let cv = r.meta_json("container_version")?.and_then(|v| v.as_u64());
    if cv != Some(CONTAINER_VERSION) {
        return Err(OpenError::Unsupported(format!("container version {cv:?} is not supported (this build reads {CONTAINER_VERSION})")));
    }
    match version {
        file if file == records => {}
        0 => return Err(OpenError::Unsupported("the file has no schema version".into())),
        file => return Err(OpenError::Unsupported(format!("it is a library in version {file}, and this ECADCraft reads only version {records}"))),
    }
    let codec = r.meta_json("codec")?;
    if codec.as_ref().and_then(Value::as_str) != Some(CODEC) {
        return Err(OpenError::Unsupported(format!("codec {codec:?} is not supported (this build reads {CODEC:?})")));
    }
    Ok(())
}

/// A table with a text for a key.
#[derive(Clone, Copy)]
pub struct TextTable(TableDefinition<'static, &'static str, &'static [u8]>, &'static str);

impl std::fmt::Debug for TextTable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("TextTable").field(&self.1).finish()
    }
}

impl TextTable {
    pub const fn new(name: &'static str) -> Self {
        Self(TableDefinition::new(name), name)
    }
}

/// The `meta` table as a [`TextTable`].
pub const META_TABLE: TextTable = TextTable(META, "meta");

/// A table's row count and the bytes its rows take.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableStat {
    pub name: &'static str,
    pub rows: u64,
    pub stored_bytes: u64,
    pub metadata_bytes: u64,
    pub fragmented_bytes: u64,
}

/// The transaction a view holds; `None` only while it is dropped or committed.
pub(crate) fn live<T>(txn: &Option<T>) -> Result<&T, StoreError> {
    txn.as_ref().ok_or_else(|| StoreError::Engine("the transaction has ended".into()))
}

/// Run `f`, which reads or writes through redb, under `halt` ([`Halt::run`]): a panic inside redb, now or earlier
/// on the same database, is [`StoreError::Halted`].
pub(crate) fn guard<T>(halt: &Halt, f: impl FnOnce() -> Result<T, StoreError>) -> Result<T, StoreError> {
    halt.run(f)?
}

/// A consistent read view of a database of ours.
pub struct Rows {
    /// `None` only while it is dropped.
    pub(crate) txn: Option<View>,
    pub(crate) halt: Halt,
}

impl Drop for Rows {
    fn drop(&mut self) {
        self.halt.drop_guarded(self.txn.take());
    }
}

impl Rows {
    /// A view of `db` as it is now.
    ///
    /// # Errors
    /// The engine could not start a read.
    pub fn of(db: &Database) -> Result<Self, StoreError> {
        Ok(Self { txn: Some(db.read()?), halt: db.halt().clone() })
    }

    /// The error every call returns once a damaged page stopped the storage engine ([`StoreError::Halted`]).
    pub fn halted(&self) -> Option<StoreError> {
        self.halt.halted().map(|m| StoreError::Halted(m.to_string()))
    }

    /// A `meta` value, as stored (JSON).
    ///
    /// # Errors
    /// The engine failed.
    pub fn meta(&self, name: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.text_row(META_TABLE, name)
    }

    /// A `meta` value.
    ///
    /// # Errors
    /// The engine failed, or it is no JSON.
    pub fn meta_json(&self, name: &'static str) -> Result<Option<Value>, OpenError> {
        match self.meta(name)? {
            None => Ok(None),
            Some(b) => serde_json::from_slice(&b).map(Some).map_err(|e| OpenError::Damaged(FileError::Meta { name, error: e.to_string() })),
        }
    }

    /// Every `meta` row.
    ///
    /// # Errors
    /// The engine failed.
    pub fn meta_all(&self) -> Result<Vec<(String, Vec<u8>)>, StoreError> {
        let mut out = Vec::new();
        self.text_rows(META_TABLE, &mut |k, v| {
            out.push((k.to_string(), v.to_vec()));
            Ok(())
        })?;
        Ok(out)
    }

    /// The row `key` of `table`, as stored.
    ///
    /// # Errors
    /// The engine failed.
    pub fn text_row(&self, table: TextTable, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        guard(&self.halt, || {
            let t = live(&self.txn)?.open_table(table.0).map_err(engine)?;
            Ok(t.get(key).map_err(engine)?.map(|v| v.value().to_vec()))
        })
    }

    /// Every row of `table`, in the order of the keys.
    ///
    /// # Errors
    /// The engine failed or the rows are not in order: `each` has had the ones before. Or `each` failed.
    pub fn text_rows(&self, table: TextTable, each: &mut dyn FnMut(&str, &[u8]) -> Result<(), StoreError>) -> Result<(), StoreError> {
        self.text_rows_from(table, "", each)
    }

    /// The rows of `table` whose keys start with `start`, as [`Rows::text_rows`] gives them.
    ///
    /// # Errors
    /// As [`Rows::text_rows`].
    pub fn text_rows_from(
        &self, table: TextTable, start: &str, each: &mut dyn FnMut(&str, &[u8]) -> Result<(), StoreError>,
    ) -> Result<(), StoreError> {
        guard(&self.halt, || {
            let t = live(&self.txn)?.open_table(table.0).map_err(engine)?;
            // A damaged page can lead the engine round in a circle.
            let mut last: Option<String> = None;
            for row in t.range(start..).map_err(engine)? {
                let (k, v) = row.map_err(engine)?;
                let key = k.value();
                if last.as_deref().is_some_and(|l| key <= l) || key < start {
                    return Err(StoreError::Damaged("the rows are not in order".into()));
                }
                if !key.starts_with(start) {
                    break;
                }
                each(key, v.value())?;
                last = Some(key.to_string());
            }
            Ok(())
        })
    }

    /// Whether the asset with `hash` is stored.
    ///
    /// # Errors
    /// The engine failed.
    pub fn has_asset(&self, hash: &Hash) -> Result<bool, StoreError> {
        guard(&self.halt, || {
            let t = live(&self.txn)?.open_table(ASSETS).map_err(engine)?;
            Ok(t.get(*hash).map_err(engine)?.is_some())
        })
    }

    /// An asset: media type and bytes, unpacked. The caller checks them against `hash`.
    ///
    /// # Errors
    /// The engine failed, or the row does not decode or unpack.
    pub fn asset(&self, hash: &Hash) -> Result<Option<(String, Vec<u8>)>, StoreError> {
        guard(&self.halt, || {
            let t = live(&self.txn)?.open_table(ASSETS).map_err(engine)?;
            let Some(v) = t.get(*hash).map_err(engine)? else { return Ok(None) };
            let damaged = |e: FileError| StoreError::Damaged(e.to_string());
            let row = AssetRow::read(v.value()).map_err(damaged)?;
            Ok(Some((row.media.to_string(), row.bytes().map_err(damaged)?.into_owned())))
        })
    }

    /// Every row of `assets`, by hash and as stored.
    ///
    /// # Errors
    /// The engine or `each` failed.
    pub fn asset_rows(&self, each: &mut dyn FnMut(&Hash, &[u8]) -> Result<(), StoreError>) -> Result<(), StoreError> {
        guard(&self.halt, || {
            for row in live(&self.txn)?.open_table(ASSETS).map_err(engine)?.iter().map_err(engine)? {
                let (k, v) = row.map_err(engine)?;
                each(&k.value(), v.value())?;
            }
            Ok(())
        })
    }

    /// The row count and size of `assets`.
    ///
    /// # Errors
    /// The engine failed.
    pub fn asset_stat(&self) -> Result<TableStat, StoreError> {
        self.table_stat(ASSETS, "assets")
    }

    /// The row count and size of `table`.
    ///
    /// # Errors
    /// The engine failed.
    pub fn text_stat(&self, table: TextTable) -> Result<TableStat, StoreError> {
        self.table_stat(table.0, table.1)
    }

    pub(crate) fn table_stat<K: redb::Key + 'static, V: redb::Value + 'static>(
        &self, def: TableDefinition<'static, K, V>, name: &'static str,
    ) -> Result<TableStat, StoreError> {
        guard(&self.halt, || {
            let t = live(&self.txn)?.open_table(def).map_err(engine)?;
            let s = t.stats().map_err(engine)?;
            Ok(TableStat {
                name,
                rows: t.len().map_err(engine)?,
                stored_bytes: s.stored_bytes(),
                metadata_bytes: s.metadata_bytes(),
                fragmented_bytes: s.fragmented_bytes(),
            })
        })
    }
}

/// One write transaction on a database of ours. Dropping it without [`Change::commit`] writes nothing.
pub struct Change {
    /// `None` only after [`Change::commit`] or while it is dropped.
    pub(crate) txn: Option<WriteTransaction>,
    pub(crate) halt: Halt,
}

impl Drop for Change {
    fn drop(&mut self) {
        self.halt.drop_guarded(self.txn.take());
    }
}

impl Change {
    /// Start a change of `db`.
    ///
    /// # Errors
    /// [`StoreError::ReadOnly`], or the engine could not start a write.
    pub fn of(db: &Database) -> Result<Self, StoreError> {
        Ok(Self { txn: Some(db.write()?), halt: db.halt().clone() })
    }

    /// Say in `meta` what the file holds, with `records` the version of its records, and which program writes it.
    ///
    /// # Errors
    /// The engine failed.
    pub fn put_facts(&mut self, holds: Holds, records: u64, writer: &str) -> Result<(), StoreError> {
        self.put_meta("format", &json!(holds.word()))?;
        self.put_meta("container_version", &json!(CONTAINER_VERSION))?;
        self.put_meta("schema_version", &json!(records))?;
        self.put_meta("codec", &json!(CODEC))?;
        self.put_meta("writer", &json!(writer))
    }

    /// Put a `meta` row. Whoever has the file says which names it may have.
    ///
    /// # Errors
    /// The engine failed.
    pub fn put_meta(&mut self, name: &str, value: &Value) -> Result<(), StoreError> {
        self.put_text(META_TABLE, name, &serde_json::to_vec(value).map_err(engine)?)
    }

    /// Put the row `key` of `table`, which is made when it is not there.
    ///
    /// # Errors
    /// The engine failed.
    pub fn put_text(&mut self, table: TextTable, key: &str, value: &[u8]) -> Result<(), StoreError> {
        guard(&self.halt, || {
            live(&self.txn)?.open_table(table.0).map_err(engine)?.insert(key, value).map_err(engine)?;
            Ok(())
        })
    }

    /// Make `table`, and `assets`, when they are not there: a view can't open a table that never was.
    ///
    /// # Errors
    /// The engine failed.
    pub fn make_tables(&mut self, tables: &[TextTable]) -> Result<(), StoreError> {
        guard(&self.halt, || {
            let txn = live(&self.txn)?;
            for t in tables {
                txn.open_table(t.0).map_err(engine)?;
            }
            txn.open_table(ASSETS).map_err(engine)?;
            Ok(())
        })
    }

    /// Whether the asset with `hash` is stored (in the file, or earlier in this change).
    ///
    /// # Errors
    /// The engine failed.
    pub fn has_asset(&mut self, hash: &Hash) -> Result<bool, StoreError> {
        guard(&self.halt, || {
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
        guard(&self.halt, || {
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

    /// Commit durably: after a crash, all of this change is in the file or none of it.
    ///
    /// # Errors
    /// The engine failed; nothing of this change is in the file.
    pub fn commit(mut self) -> Result<(), StoreError> {
        let txn = self.txn.take().ok_or_else(|| StoreError::Engine("the transaction has ended".into()))?;
        guard(&self.halt, || txn.commit().map_err(engine))
    }
}
