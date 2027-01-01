# ecad-file

Layer: Core

## Purpose
The `.ecadproj` project file, one format (a redb database): what is written, how records are checked,
and how a file is read back, saved and recovered. Opening the database and its transactions are
`ecad-store`'s (`ecad_store::db`); the tables and what goes in them are here. It reads and
writes through `ecad-store`, so it makes no OS calls of its own.

## What it is not
- **Not the project.** What a device or a wire is, and which changes are allowed, is `ecad-model`'s.
- **Not the disk.** Locks, temporary files, flushing and the database itself are `ecad-store`'s.
- **Not when to save.** The engine decides that, and on which thread. Here is how.
- **Not other formats.** PDF, DXF, spreadsheets and the files to and from 3D are the engine's and `ecad-electrical`'s.

## How it works together
The file holds two things: every step ever made, in order, and **snapshots**, each the whole state at one step. Each step carries a fingerprint made
from its own content and the fingerprint before it (the chain), so a changed or missing step shows.

**Opening** (`binding::Binding::open`):

1. The writer lock is taken. If it can't be, the project opens for reading only, and `ReadOnly` says why.
2. A file that was not closed properly is repaired on a copy in memory first, so a repair that fails does it no harm.
3. The latest snapshot is read and checked, then the steps after it are applied to it, each held against the chain. That makes the model's `Ledger`.
   Older steps are read when somebody asks for them.
4. Damage does not close the door: what is sound is opened for reading only, with a `Report` of what was found.
5. Whether the steps **before** the snapshot really give it takes longer. `HistoryCheck` does it, and the engine runs it beside the open project.

**Saving** is in three parts, so that nobody waits for the disk:

1. `prepare_save` takes the new steps from the ledger and makes their rows. Nothing is written.
2. `DiskSave::write` may run on any thread. It checks that the file is still the same one and still ends where it did, and writes all rows in one
   transaction.
3. `finish_save` tells the ledger what is now in the file.

A snapshot is added by itself after every 2,000 steps, and 64 steps at a time are packed into one block.

**Between saves** the steps also go to the **journal**, a small file beside the project. After a power cut its good part is read back up to the first
record that does not fit, and those steps are put on the project again.

## Contents
- `records`, `record`: the transaction records the file stores, kept apart from `ecad-model` and converted explicitly. Snapshot chunks store the model types as serde writes them; the schema version pins both through the golden fixture (the records' head hash and the snapshot's chunk hashes), so a changed record or model shape fails a test until `SCHEMA_VERSION` is bumped.
- `change`: what changed in an object, field by field: worked out from its two records, for every kind of object alike, and applied either way.
- `compact`: the compact form, the bytes of every step and snapshot chunk: names and ID sessions are written once, and it reads back as JSON without the types that wrote it.
- `canonical`, `chain`, `crc`: the canonical JSON form behind a definition's content hash, the history chain that detects damage and reordering, and CRC-32C.
- `schema`, `store`, `steps`, `batch`, `pack`, `chunks`, `project`, `verify`, `disk`: the container: tables, the database behind the append-only API, steps packed in blocks, what one save writes, compression, snapshots, opening, saving, branches, Verify, and files on disk with the writer lock (Save, Save As). The format version is the number in the file.
- `container`: what a project shares with a library file: `meta`, `assets`, which of the two a file is, and the versions of its form.
- `history`: the version and branch graph the History tab shows.
- `binding`: a project bound to its file, and the checks on a path typed for one.
- `journal`: the recovery journal beside a project file, holding the transactions the file does not have yet, as the records it will hold; its reader checks them against the file (sizes, CRC, hash chain) and keeps the valid prefix.

## Must not depend on
Core rules: no canvas, no UI. It uses only `ecad-model` and `ecad-store`, the Core crates
before it. It has no OS access except through `ecad-store`. Left out: what a library
holds (`ecad-library`), and checkpoints for now. The format is described in [`docs/reference/file-format.md`](../../docs/reference/file-format.md).

## Key types
`Project`, `Store`, `disk::DiskProject`, `binding::Binding`, `ReadOnly`,
`definition_hash`.

## How to test
```bash
cargo test -p ecad-file
```
Tests are in `tests/all/` (crash and recovery tests use in-memory storage); the golden project,
written once by our own build, is in `tests/golden/`,
and damaged files are in `tests/damaged/`. Slow tests are marked `#[ignore = "slow: …"]` and run only at the QA gate.
