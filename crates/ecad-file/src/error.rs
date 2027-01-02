//! [`FileError`]: what is wrong with a stored row, chunk or record, or with a value that cannot be
//! stored.
//!
//! Each variant's `Display` is the sentence the crate wrote as text before, word for word. The
//! errors of whole operations ([`crate::OpenError`], [`crate::SaveError`],
//! [`crate::BranchError`], [`crate::StoreError`], [`crate::binding::BindingError`]) carry it where
//! the problem lies in the file.

use ecad_model::ModelError;

use crate::canonical::CanonicalError;
use crate::chunks::META_KEY;
use crate::record::{DecodeError, MAX_ARRAY, MAX_DEPTH, MAX_OBJECT, MAX_STRING};
use crate::records::OP_VERSION;
use crate::schema::SNAPSHOT_EVERY_RANGE;
use crate::store::StoreError;

/// Why stored data does not read, or a value cannot be written.
///
/// # Semantics
/// Nothing was changed by the operation that returned it. The variants name the problem; the
/// `Display` text is what a person reads (in a damage report, a refusal or Verify).
///
/// # Example
/// ```
/// use ecad_file::FileError;
/// assert_eq!(FileError::TxNotStored(7).to_string(), "transaction 7 is not stored");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FileError {
    // The database.
    /// The database could not be read or written.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// A JSON value did not encode or decode (serde's own words).
    #[error("{0}")]
    Json(String),
    /// The model refused (replaying ops, a ledger built on a snapshot).
    #[error(transparent)]
    Model(#[from] ModelError),
    /// A save's own error, where a read shares the save's code (the merge index).
    #[error(transparent)]
    Save(Box<crate::SaveError>),
    /// A position that does not fit this platform's integers.
    #[error(transparent)]
    Int(#[from] std::num::TryFromIntError),

    // Compressed bodies (`pack`).
    /// A Zstandard frame that does not decode.
    #[error("damaged compressed body: {0}")]
    Compressed(String),
    /// A compressed body that expands past the most such a body holds.
    #[error("a compressed body expands to more than {0} bytes")]
    Expands(usize),
    /// No Zstandard decompression context could be made.
    #[error("no decompression context")]
    NoContext,
    /// A stored uncompressed body over the most such a body holds.
    #[error("a stored body is larger than {0} bytes")]
    StoredTooLarge(usize),
    /// A row without even its compression flag.
    #[error("an empty row")]
    EmptyRow,
    /// A compression flag this build does not know.
    #[error("unknown compression flag {0}")]
    Flag(u8),

    // Rows and values (`schema`).
    /// A recorded chain value that is not 64 hex digits.
    #[error("{0:?} is not a chain value")]
    ChainValue(String),
    /// A `transactions` row shorter than its fixed part.
    #[error("a transaction row of {0} bytes is too short")]
    TxRowShort(usize),
    /// A block row that says it holds more steps than a block may, none, or more than there are before it.
    #[error("the block that ends with transaction {last} says it holds {count} transactions")]
    BlockCount { last: u64, count: u8 },
    /// A block whose record lengths do not add up to its bytes.
    #[error("the lengths of its records do not fit its bytes")]
    BlockLengths,
    /// A block whose records do not lead from its first chain value to its last.
    #[error("its records do not match its chain values")]
    BlockChain,
    /// A block that does not read: all of its transactions are lost.
    #[error("transactions {first} to {last} are packed together and do not read: {error}")]
    Block { first: u64, last: u64, error: Box<FileError> },
    /// A transaction the rows around it say should be there.
    #[error("the transaction is missing")]
    Missing,
    /// A media type too long to store.
    #[error("a media type is too long")]
    MediaTooLong,
    /// An `assets` row shorter than its media type.
    #[error("an asset row is too short")]
    AssetRowShort,
    /// An `assets` row whose media type is not UTF-8.
    #[error("an asset's media type is not UTF-8")]
    AssetMediaUtf8,

    // Records (`record`).
    /// An op that did not encode as an object.
    #[error("op did not encode as an object")]
    OpNotObject,
    /// An op that did not encode as a tagged object.
    #[error("op did not encode as a tagged object")]
    OpNotTagged,
    /// A transaction whose `seq` or time a double cannot hold exactly.
    #[error("transaction {0}: seq or time exceeds 2^53 - 1")]
    TxLimits(u64),
    /// An integer field a double cannot hold exactly.
    #[error("integer {0} exceeds 2^53 - 1")]
    Integer(u64),
    /// A value nested deeper than [`MAX_DEPTH`].
    #[error("nesting deeper than {MAX_DEPTH}")]
    Depth,
    /// A value the compact form cannot say.
    #[error("{0}")]
    Compact(String),
    /// A string longer than [`MAX_STRING`] bytes.
    #[error("a string longer than {MAX_STRING} bytes")]
    LongString,
    /// An array longer than [`MAX_ARRAY`].
    #[error("an array longer than {MAX_ARRAY}")]
    LongArray,
    /// An object with more than [`MAX_OBJECT`] entries.
    #[error("an object with more than {MAX_OBJECT} entries")]
    BigObject,
    /// An object key longer than [`MAX_STRING`] bytes.
    #[error("a key longer than {MAX_STRING} bytes")]
    LongKey,
    /// An op stored in a version other than [`OP_VERSION`], the only one this build reads.
    #[error("op {name} version {version} is not version {OP_VERSION}, the only one this build reads")]
    OpVersion { name: String, version: u64 },
    /// A value without canonical form.
    #[error(transparent)]
    Canonical(#[from] CanonicalError),

    // Snapshot chunks (`chunks`).
    /// A chunk's recorded hash that is not a hash.
    #[error("chunk {key}: {hash:?} is not a hash")]
    ChunkHash { key: String, hash: String },
    /// A model chunk key without its bucket number.
    #[error("chunk key {0:?} has no bucket number")]
    ChunkBucket(String),
    /// A `model:` key of no model kind, or past the bucket limit.
    #[error("chunk key {0:?} is not a model chunk")]
    NotModelChunk(String),
    /// A chunk key this build does not know.
    #[error("unknown chunk key {0:?}")]
    ChunkKey(String),
    /// A page chunk key that names no page.
    #[error("chunk key {0:?} names no page")]
    ChunkPage(String),
    /// A model kind with a bucket count that is not a power of two.
    #[error("{kind} has {count} chunks, not a power of two")]
    NotPowerOfTwo { kind: String, count: u32 },
    /// A model kind this build does not know, while building chunks.
    #[error("unknown model kind {0}")]
    ModelKind(String),
    /// A model chunk whose kind the chunk set has no bucket count for.
    #[error("chunk {0}: unknown kind")]
    ChunkKindUnknown(String),
    /// A model chunk of a kind this build does not know.
    #[error("chunk {key}: unknown kind {kind}")]
    ChunkKind { key: String, kind: String },
    /// A chunk whose body does not decode.
    #[error("chunk {key}: {error}")]
    ChunkBody { key: String, error: String },
    /// An object in two chunks (`what` is its kind: "page", "item", …).
    #[error("{what} {id} is in two chunks")]
    InTwoChunks { what: &'static str, id: String },
    /// An object in a bucket it does not belong in.
    #[error("{id} does not belong in chunk {key}")]
    WrongBucket { id: String, key: String },
    /// An item or representation in another page's chunk (`what`: "item" or "representation").
    #[error("{what} {id} is in the chunk of page {page} but on another page")]
    OnAnotherPage { what: &'static str, id: String, page: String },
    /// A key that is not a device chunk, where one was asked for.
    #[error("{0} is not a device chunk")]
    NotDeviceChunk(String),
    /// A chunk whose body does not match its hash.
    #[error("chunk {0} does not match its hash")]
    ChunkMismatch(String),
    /// A chunk named by a snapshot that is not stored.
    #[error("chunk {0} is missing")]
    ChunkMissing(String),
    /// A snapshot without its project chunk.
    #[error("the snapshot has no project chunk")]
    NoProjectChunk,
    /// A snapshot whose page order and page chunks differ.
    #[error("the snapshot's page order does not match its page chunks")]
    PageOrder,
    /// The `model:meta` chunk does not decode.
    #[error("chunk {META_KEY}: {0}")]
    MetaChunk(String),

    // Transactions and the history chain (`project`).
    /// A record that does not match its stored chain value.
    #[error("the record does not match its chain value")]
    RecordChain,
    /// Bytes that are not a record in the compact form.
    #[error("not a record: {0}")]
    NotARecord(String),
    /// A row holding another transaction than its key says.
    #[error("the row of {seq} holds transaction {held:?}")]
    RowHolds { seq: u64, held: Option<u64> },
    /// A block that does not start from the chain value of the transaction before it.
    #[error("it does not link to the previous transaction")]
    PrevLink,
    /// A record that does not decode (shown as the decoder's own form).
    #[error("{0:?}")]
    Decode(DecodeError),
    /// A row of transaction `seq` that does not decode.
    #[error("transaction {seq}: {error:?}")]
    TxDecode { seq: u64, error: DecodeError },
    /// A row of transaction `seq` whose record does not read.
    #[error("transaction {seq}: {error}")]
    TxRecord { seq: u64, error: String },
    /// A transaction that does not read, and why.
    #[error("transaction {seq}: {error}")]
    Step { seq: u64, error: Box<FileError> },
    /// Damage found at a transaction while reading rows.
    #[error("transaction {seq:?}: {detail}")]
    AtTx { seq: Option<u64>, detail: String },
    /// A row that does not match its chain value.
    #[error("transaction {0} does not match its chain value")]
    TxChain(u64),
    /// A transaction that is not stored.
    #[error("transaction {0} is not stored")]
    TxNotStored(u64),
    /// A step that is not stored.
    #[error("step {0} is not stored")]
    StepNotStored(u64),
    /// An op that does not replay on the state before it.
    #[error("replaying {seq}: {error}")]
    Replay { seq: u64, error: ModelError },

    // Undo and redo stacks.
    /// A stack record with hidden entries and no cap.
    #[error("the stack record has entries below it but no cap")]
    StackNoCap,
    /// A stack record holding more than its cap.
    #[error("the stack record holds more than its cap of {0}")]
    StackOverCap(u64),
    /// A stack entry that is not a transaction ID.
    #[error("{0:?} is not a transaction ID")]
    NotATxId(String),
    /// The history holds fewer undo steps than a snapshot recorded.
    #[error("the history holds fewer undo steps than recorded")]
    FewerUndo,
    /// The undo history does not add up.
    #[error("the undo history is inconsistent")]
    UndoInconsistent,

    // Branches and their lineage.
    /// Branch parents that loop, or go deeper than the limit.
    #[error("the branches' parents form a loop or are too deep")]
    LineageLoop,
    /// A branch row that is not stored (its hex ID).
    #[error("branch {0} is missing")]
    BranchMissing(String),
    /// The file has no `main` branch.
    #[error("the file has no main branch")]
    NoMain,
    /// The `main` branch's row breaks its rules.
    #[error("the main branch's record is inconsistent")]
    MainInconsistent,
    /// A branch other than `main` without a parent or fork point (its name).
    #[error("branch {0:?} has no parent or fork point")]
    NoForkPoint(String),
    /// A lineage index past its end.
    #[error("a lineage index is out of range")]
    LineageIndex,
    /// A lineage with no branch.
    #[error("an empty lineage")]
    EmptyLineage,
    /// A fork point that is not the parent's stored row.
    #[error("the fork point of branch {branch} does not match its parent's transaction {seq}")]
    ForkMismatch { branch: String, seq: u64 },
    /// A merge row without its source branch.
    #[error("a merge row names no source branch")]
    MergeNoSource,
    /// A merge row without its ancestor branch.
    #[error("a merge row names no ancestor branch")]
    MergeNoAncestor,
    /// A merge row whose ancestor has no chain value.
    #[error("a merge row's ancestor has no chain value")]
    MergeAncestorChain,

    // Snapshots, the container facts and saving.
    /// A snapshot whose point is not its stored row.
    #[error("the snapshot's point does not match its transaction")]
    SnapshotPoint,
    /// A snapshot on which the ledger could not be built.
    #[error("the snapshot at {seq}: {error}")]
    SnapshotAt { seq: u64, error: ModelError },
    /// A snapshot interval outside [`SNAPSHOT_EVERY_RANGE`].
    #[error("the snapshot interval must be between {} and {}", SNAPSHOT_EVERY_RANGE.0, SNAPSHOT_EVERY_RANGE.1)]
    SnapshotEvery,
    /// A `meta` row that does not decode.
    #[error("meta {name}: {error}")]
    Meta { name: &'static str, error: String },
    /// `meta.file_id` missing or not a project ID.
    #[error("meta file_id is missing or malformed")]
    FileId,
    /// `meta.cache` with a snapshot interval out of range.
    #[error("meta cache: snapshot interval {0} is out of range")]
    CacheEvery(u64),
    /// A transaction names an asset whose bytes are neither kept in the session nor in the file.
    #[error("the kept copy {0} is not in the session or the file")]
    MissingAsset(String),
    /// A new file written from a ledger that does not start at the project root.
    #[error("a new file needs the whole history in memory")]
    WholeHistory,
    /// A branch whose recorded head is not its last stored transaction.
    #[error("the recorded head {head} is not the last stored transaction")]
    HeadRow { head: u64 },

    // Bringing an older file up to date (`update`).
    /// A row of file version `from` that its upgrade cannot turn into the next one's.
    #[error("a row of file version {from} could not be brought up to date: {why}")]
    Upgrade { from: u64, why: String },
    /// A container or codec that is not this build's.
    #[error("its container is of another form")]
    OtherForm,
    /// The file made from an older one is not sound: what is wrong with it.
    #[error("what was made of it is not sound: {0}")]
    NotSound(String),

    /// A ledger that does not continue the file's head.
    #[error("the project's history (base {base}, head {head}) does not continue the file's head {file}")]
    NotContinuing { base: u64, head: u64, file: u64 },
}

impl FileError {
    /// A JSON value that did not encode or decode, in serde's words.
    pub fn json(e: &serde_json::Error) -> Self {
        FileError::Json(e.to_string())
    }
}
