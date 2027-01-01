# ecad-store

Layer: Core

## Purpose
The storage under the project file and the library file: the redb database handle, and the operating-system pieces
that go with it. It is the one Core crate allowed to touch the OS (disk, lock, clock,
randomness). It does not know what the bytes mean; that is `ecad-file`.

## What it is not
- **Not the project file.** Tables, records, compression and the order in which a save is written are `ecad-file`'s.
- **Not the only code that touches the disk.** The other Core crates have no way to it but this one. The engine mostly uses it too, and the programs
  have their own.
- **Not where it is decided when to save.** That is the engine's (`project/autosave.rs`).

## How it works together
**Opening a file.** `ecad-file` asks for the `WriterLock` first: a lock on a small file beside the project. If another session holds it, the answer is
`HeldByOther`, and the project opens for reading only. Then it opens the `Database`. A file is held for reading until the first write, so looking at a
project and closing it does not change the file.

**Reading a damaged file.** redb may panic on bytes it did not write. Each call goes through `guard::Halt`, which turns that into an error the caller
can show.

**Writing.** A change to an existing project is one redb transaction: all of it is in the file, or none. If the drive fails under it, the database is
opened again once and the caller told what came of it. A whole new file (Save As) is written under a temporary name beside its place, flushed, and
renamed over it, so there is never half a file under the real name.

**In tests** `MemoryBackend`, `dev::power` and `dev::drive` take the place of the disk, and fail when they are told to.

## Contents
- `db`: `Database`, a redb database as generic storage: open (new, existing, read-only, over a backend, from bytes, over bytes that are part of the program), a whole new file made under a temporary name (`write_whole`), read and write transactions, and reopening once after an I/O error. It knows no tables.
- `disk`: `FileIdentity` (which file a path names), `WriterLock` (makes one session the writer), atomic replacement (temporary file, rename, folder flush), `AppendFile` (a side file appended and flushed, such as a recovery journal), and the disk and clock reads that `ecad-file` needs.
- `guard`: `Halt`, which contains a panic inside redb on a damaged file. `limit`: which files may be opened while a command of somebody else runs. `dry_run`: a file whose writes stay in memory. `temporary`: a private folder for files another program is given to read.
- `random_u128`: the system's randomness, for new ids.
- `MemoryBackend`: a redb storage backend in memory, shared by its clones, that can be made to fail once (tests keep a real project file without a disk).
- `dev::power` (feature `fault-injection`, which only tests and dev tools enable): a storage backend that simulates power loss, for the container's crash tests.
- `dev::drive` (the same feature): a folder that behaves as a network drive. It goes and comes back with every handle and lock on it dead, and may not flush folders.

## Must not depend on
Core rules: no canvas, no UI crate, nothing above Core. In Core it is the only crate where
`std::fs`, `std::env`, `std::process`, clocks and randomness are allowed. It holds no file format
and does not decide the order of write steps.

## Key types
`db::Database`, `MemoryBackend`, `FileIdentity`, `WriterLock`.

## How to test
```bash
cargo test -p ecad-store --features fault-injection
```
Tests are in `tests/all/`; they enable `fault-injection`. Failure paths are tested
with `MemoryBackend` and `dev::power` (`ecad-file`'s crash tests enable the feature).
