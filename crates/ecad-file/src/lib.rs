//! ecad-file: ECAD project files (`.ecadproj`), one format: a redb database.
//!
//! - **Records** ([`records`], [`record`]): the transaction records every file stores, at the schema version
//!   [`record::SCHEMA_VERSION`], separate from `ecad-model` and converted explicitly. The exceptions are stored
//!   as the model writes them: a device's type (`DeviceType`, with its ratings), tag (`TagSlot`), location and
//!   function (`Place`) and user values (`UserValue`), whose words and fields are strict already; a second copy
//!   of them would only have to be kept in step. An op that changes an object holds the fields that
//!   differ ([`change`]). Ops are written flat, `{"op": name, "v": n, ...}`; any op
//!   version but the current one is refused.
//! - **What the schema version pins**: two hashes of the golden fixture (`tests/all/common`), checked by
//!   `the_file_format_is_pinned_at_the_schema_version`: the head of its transaction records (record
//!   fields, op names and versions, the compact form, the chain), and its snapshot (every chunk key and the
//!   hash of every chunk's bytes; chunks hold what serde writes of the model types, see [`chunks`]). A change to
//!   either fails that test until the pin is renewed, with [`record::SCHEMA_VERSION`] bumped if the last release wrote
//!   that number. The fixture holds one device of each
//!   type with every field written out, so a field added to a device type does not compile until the fixture
//!   names it. Only what the fixture holds is pinned: a model field it leaves at a value serde skips can change
//!   shape unseen.
//! - **The compact form** ([`compact`]): the bytes of a step and of a chunk, which read back as JSON without the
//!   types that wrote them; names and sessions of IDs are written once.
//! - **Integrity** ([`chain`], [`canonical`]): RFC 8785 canonical form for a definition's content hash, and an
//!   unkeyed SHA-256 history chain with domain-separated seeds for projects and libraries. It detects
//!   accidental damage, reordering and divergence; it does not resist deliberate rewriting.
//! - **The container**: [`schema`] (the tables, keys and records), [`store`] (the database behind ECAD's
//!   append-only API), [`steps`] (how steps are stored, by themselves or packed in blocks, and the one place they are read),
//!   [`pack`] (Zstandard compression of rows and chunks), [`chunks`] (snapshot chunks),
//!   [`project`] (opening from the latest snapshot, saving, branches), [`verify`] (Verify) and [`disk`] (files
//!   on disk with the writer lock). The format version is the number the file records
//!   (`meta.container_version`), not a module name. Opening the database, its transactions and reopening after
//!   an I/O error are `ecad_store::db`'s generic handle; this crate defines the tables and reads and writes
//!   them.
//! - **History** ([`history`]): the version and branch graph the History tab shows (branch and graph rows,
//!   lanes, named points, session groups), built from the rows above.
//! - **Binding** ([`binding`]): a project bound to its file (open, Save, Save As, status) and the checks on a
//!   path typed for one; the caller passes the home folder.
//!
//! - **Recovery journal** ([`journal`]): a side file beside the project file holding the transactions not
//!   saved yet, as the transaction records Save writes, checked against the file before they are offered.
//!
//! - **What a project shares with a library** ([`container`]): `meta`, `assets`, which of the two a file is, and the versions of its
//!   form. The tables of a library are `ecad-library`'s.
//!
//! Not here: what a library holds, and checkpoints (there are none yet; a checkpoint record is refused).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
// Every byte read here may come from a hostile file: no indexing or slicing that can panic.
#![deny(clippy::indexing_slicing)]

mod batch;
pub mod binding;
pub mod canonical;
pub mod chain;
pub mod change;
pub mod chunks;
pub mod compact;
pub mod container;
mod crc;
pub mod dev;
pub mod disk;
mod error;
pub mod history;
pub mod journal;
pub mod pack;
pub mod project;
pub mod record;
pub mod records;
pub mod schema;
pub mod steps;
pub mod store;
pub mod update;
pub mod verify;

pub use container::TableStat;
pub use crc::crc32c;
pub use disk::ReadOnly;
pub use error::FileError;
pub use project::{BranchError, Damage, OpenError, Opened, Prepared, Project, Report, SaveError, Saved, StoreHistory, Written};
pub use record::{FIRST_VERSION, SCHEMA_VERSION, content_hash, definition_hash};
pub use schema::asset_hash;
pub use store::{Reader, Store, StoreError, Writer};
