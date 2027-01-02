# The `.ecadproj` file format

What a project file holds and how ECAD reads and writes it, as built. The code is `ecad-file` (the tables,
records, canonical form, hash chain, snapshots, opening, saving and Verify) on top of `ecad-store` (the redb
database handle, the writer lock, the steps of an atomic replace). Where this page and the code differ, the code
is right and this page is wrong.

Words: a **project file** is one `.ecadproj` file. A **branch** is a line of history; the original one is `main`. A
**transaction** is one recorded step (an edit, an undo, a redo or a merge), made of **ops**. A **version** is a
name a person gives a point in history; a **revision** is an issued one (Rev A, B…). A **snapshot** is the
document's state at a point, stored as **chunks**, so opening does not replay the whole history.

## Versions of the format

A file records four numbers. Each is independent of the others and of the product version.

| What | Where | Value this build writes | Reading another value |
| --- | --- | --- | --- |
| Container version | `meta.container_version` | `2` (`ecad_file::schema::CONTAINER_VERSION`) | refused: the file does not open |
| Codec | `meta.codec` | `"bin/1"` (`ecad_file::schema::CODEC`) | refused |
| Record version | `meta.schema_version` | `21` (`ecad_file::SCHEMA_VERSION`, in `ecad-file/src/record.rs`) | does not open as it is: [Files of another version](#files-of-another-version) |
| Op version | `v` in every op | `1` (`ecad_file::records::OP_VERSION`) | the record is refused (`OpVersion`) |

The **record version** says what record contents mean. It moves once per release: the first change to the format after
a release (a record's fields or meaning, an op, a canonical form) bumps it, and later changes in that release keep the
number. A test pins it together with two hashes of the golden fixture, so every changed format fails there until the pin
is renewed.

### Files of another version

The record version is read before anything else of the file is decoded, the container version and the codec too, so a file of another
version is never called damaged, and it is left as it was. `meta.writer` names the program that last saved it.

| The file's record version | What opening does |
| --- | --- |
| below `21`, the first public release (`ecad_file::FIRST_VERSION`) | Refused: only the program that saved it opens it |
| from `21` to the one before this build's | [Brought up to date](#bringing-an-older-file-up-to-date), with a copy of it kept |
| above this build's | Refused. It may hold words this build does not know, and words it knows may mean something else, so a drawing shown from it could be wrong, and a save could lose what was not understood |
| this build's, with a word it does not know in a value that stays text, or an unknown `meta` name | Opens read-only and names the word, the setting and where it is. Nothing is written |
| this build's, with a record that does not read | [Damaged](#damage-and-verify) |

This page describes the one current format; what the records hold is [below](#what-the-records-hold).

#### Bringing an older file up to date

`ecad_file::update` holds the steps, one from each version to the next (`Upgrades::SHIPPED`). There is none yet, as `21` is the first
version; the build fails when `SCHEMA_VERSION` moves without one. A step is a function that changes one row at a time, as JSON: a
transaction record, a `branches` row or a `versions` row. A change of the container or of the codec needs more than that.

- **In memory first.** The old file is only read. Every step of every branch is changed, written again and chained again, from
  `main` on; the chain values that branches, named points and merges hold follow. Where nothing in a record changes, its chain value stays. Snapshots
  are made again from the steps. Pictures are copied as they are.
- **The recovery journal** beside the file is read with it, and its changes are put in. What follows a damaged change is not; the whole
  journal is kept with the copy.
- **Checked** as Verify does, before the folder is touched.
- **Then the copy, then the file.** The old file is written to `<name> (as saved by ECADCraft 0.6.0).ecadproj` beside it, byte for byte and flushed,
  with its journal. Only then does the new file take the old one's place, by the same atomic replace as Save As. A stop in between leaves the old
  file in place, and the next opening uses the copy that is there. A name that is taken gets a number.
- **Nothing is written** when it is opened for reading, another session has it, the disk is full, or the folder or the file cannot be written. The
  project is shown from memory, read-only, with the reason.
- **An older file that does not read whole** is not brought up to date, as what is missing could go unseen. It is left as it is, and the
  message says to open it with the ECADCraft that saved it.

A file whose work is in a journal in the settings folder, because its own folder could not be written, does not get that journal's changes: it
is set aside there, and the message says so.

## The container

A project file is one **redb** database: pure Rust, crash-safe, one file, nothing to install and no server.
redb's physical file format is redb's; ECAD owns the tables, keys and values below. The redb version is pinned
exactly in the workspace manifest (`redb = "=4.5.0"`): changing it is a deliberate change with its own review and
tests, never a routine update.

### Tables

| Table | Key | Value |
| --- | --- | --- |
| `meta` | name (string) | JSON: container facts only |
| `branches` | branch ID (16 bytes) | JSON: the branch's name, status, parent, fork point and head |
| `names` | branch ID (16 bytes) | the names and sessions its steps use, by number ([Names and sessions](#names-and-sessions)) |
| `transactions` | branch ID ‖ `seq` (24 bytes) | a step, or a block of steps under its last step's `seq`: `flag` (1 byte) ‖ chain value (32 bytes) ‖ the rest ([Blocks of steps](#blocks-of-steps)) |
| `versions` | branch ID ‖ kind byte ‖ name (UTF-8) | JSON: a point, the hashes of its chunks, its undo and redo stacks |
| `chunks` | chunk hash (32 bytes) | `flag` ‖ body |
| `assets` | SHA-256 of the uncompressed bytes (32 bytes) | compression flag (u8) ‖ media type length (u8) ‖ media type ‖ body |

- redb checks the types a table is opened with. Values are `&[u8]` in every table. Keys are `&str` in `meta`, `&[u8]` in `versions`, and
  arrays of bytes of the length given in the others (`[u8; 16]`, `[u8; 24]`, `[u8; 32]`).
- Integers in keys are big-endian, so key order is numeric order.
- `meta`, `branches` and `versions` values are JSON, small enough to read by eye.
- One `transactions` table holds every branch, so the schema stays fixed as branches come and go.
- **Append-only is enforced by ECAD's API**, not by redb. The only write paths (`ecad_file::store::Writer`)
  are: `append_tx` (a `transactions` row directly after the branch's last one; any other `seq` is refused, with
  checked arithmetic, so nothing follows a row at 2^64 − 1), `pack_steps` (steps stored one by one become a block of the
  same steps), `put_chunk` and `put_asset` (insert only if absent;
  a chunk's hash must match its body), `put_names` (with the steps that bring new ones), `mend_asset` (the right bytes for a hash whose stored bytes are damaged) and
  removing an asset nothing names (**Clean up**), `put_branch`, `put_version` and removing a version row, `set_meta` (only
  the names below) and `copy_all` (every row into an empty file, for Save As). No code path changes or
  removes a step: packing changes only how it is stored.

### `meta`

| Name | Value |
| --- | --- |
| `format` | `"ecad-project"` |
| `container_version` | `2` |
| `schema_version` | the record version (above) |
| `codec` | `"bin/1"`: steps and chunks are in the [compact form](#the-compact-form) |
| `file_id` | the project ID |
| `writer` | the build that last committed |
| `created_ms` | when the file was created, milliseconds since 1970 (informational) |
| `cache` | `{"every": n, "latest": {<branch ID hex>: {"kind", "name", "seq"}}}`: the automatic snapshot interval and, per branch, the snapshot opening uses |
| `active` | the ID (32 hex digits) of the branch the project was last shown on; absent, unknown or not open means `main` |

`meta` never holds project data (title, customer, settings): those are transactions. A `meta` name this build
does not know is an unknown word: the project opens read-only, the reason names it ("unknown meta name
`future_name`"), and nothing writes to the file. Unknown fields inside a `meta` value are refused.

The automatic snapshot interval defaults to 2,000 transactions. It is about the file, not the design, so it is not
a project setting (`Project::set_snapshot_every`).

### `branches`

| Field | Meaning |
| --- | --- |
| `name` | the person's name for it; unique among open branches; `main` for the original branch |
| `status` | `open`, `merged` or `archived` |
| `parent` | absent for `main`; else the parent branch's ID (32 hex digits) |
| `fork_point` | absent for `main`; else `{seq, chain}`: the parent transaction it starts after (`seq` 0 is the parent's own start) |
| `head` | `{seq, chain}`: the branch's last transaction |
| `release_line` | whether revisions may be issued on it; `true` for `main` only |
| `merged` | optional, `{into, seq}`: the target branch and the merge's `seq` there, for a merged branch |
| `created_ms`, `created_by` | optional, for display |

- `main`'s ID is the first 16 bytes of `SHA-256("ecad-branch/main\0" ‖ project ID as 16 big-endian bytes)`, so
  every file of a project names it alike. Every other branch has a random 128-bit ID.
- A new branch's row is written at once, in a write transaction of its own, with `head` `{0,
  C(0)}` (see [Hashes](#hashes)). Creating a branch writes no snapshot. Rename, archive and reopen rewrite the
  row the same way; `main` cannot be renamed or archived.
- `head` must equal the branch's last `transactions` row. A reader checks it when it opens the branch; a
  difference is damage.
- Unknown fields are refused.

### `transactions` and the history model

1. **Each branch owns its own append-only log.** Its `seq` starts at 1 and has no gaps.
2. **Only `main` starts from the project root.** The chain value before its transaction 1 is the project's chain seed.
3. **Every other branch starts from a fixed reference to a transaction of its parent** (`parent` and
   `fork_point`). Its chain starts at the branch seed.
4. Branches may fork from other branches, to any depth.
5. **Ancestral history is referenced, never copied.** A branch's state at its `seq` *k* is the parent's state at
   `fork_point` (defined the same way, up to the root), followed by the branch's transactions 1 … *k*.
   Example: `main` M1→M2→M3→M4; branch Alt forks at M3 and records A1→A2; Alt's state is M1…M3 then A1, A2,
   and M4 does not affect it.
6. **Branches are never snapshot-only.** A snapshot speeds up opening; the branch is always defined by its
   ancestry and its own log.
7. A step's body is the transaction's [record](#transaction-records), in the [compact form](#the-compact-form), compressed when
   that is smaller. What an object was, where a change does not say it, is read from the state before the step.

#### Blocks of steps

- **A step** is saved as a row of its own: flag `0` or `1` ‖ its chain value (32 bytes) ‖ its record. Its chain value
  hashes the chain value before it and the record ([Hashes](#hashes)), so the one before is not stored again.
- **A block** holds 2 to 64 steps in a row, under the key of its last one: flag `2` (as it is) or `3` (a Zstandard frame, level
  3) ‖ the chain value after its last step (32 bytes) ‖ the number of steps (1 byte) ‖ the chain value before its first
  step (32 bytes) ‖ body. The body is each step's length (`u32`, little endian) and record; at most 4 MiB unpacked. A step that does not
  fit stays a row of its own.
- **When.** A save that makes a snapshot packs the steps up to it that are still rows of their own, from the first, 64 to a
  block. What does not fill a block waits for the next snapshot, so at most 63 steps before a snapshot are rows of their
  own (and any that is too large or damaged), and those after it. A new file (its first save) is written with its blocks.
- **The same write.** The save's steps, its snapshot, the blocks, the removal of the rows they replace and the branch's
  head are one write transaction. A block replaces rows only when each fits its chain value and the block reads back as the same bytes;
  otherwise the rows stay as they are and the save goes on.
- **Reading.** Everything that reads steps goes through one place (`ecad_file::steps`), which gives the same steps and chain values
  whichever way they are stored. A step by itself is checked against the chain value before it. A block is unpacked whole and its chain
  worked out from its first value, which must be the one before it, to its last. One that does not fit is refused whole,
  named by its first and last step. The next step is then read from the chain value the block or the next one holds.
- **The power goes** before the write is complete: the file is as it was before the save, every step a row of its own, and the
  recovery journal has the steps of that save. After it: the save, its snapshot and its blocks are all there. No state in between can be
  read, and a packing that did not happen is made with the next snapshot.
- **Damage** in a block takes the steps of that block, at most 64. The project opens from its snapshot and the steps
  after it, which no block holds.

### `versions`

The key is the branch ID, a **kind byte** and a name, so a version `B`, the revision `B` and an automatic
snapshot never collide.

| Kind byte | `kind` in the row | Name (the key) | What it is |
| --- | --- | --- | --- |
| 1 | `{"point": "version"}` | the version's text | a version a person named |
| 2 | `{"point": "revision"}` | `<stage>:<n>` (`0:3`) | an issued revision |
| 3 | `"auto"` | its `seq` as 20 decimal digits | an automatic snapshot: a cache, never shown as a version |
| 4 | `"merge"` | its step's `seq` as 20 decimal digits | the merge index: one row per live merge into the branch, no chunks |

| Field | Meaning |
| --- | --- |
| `kind`, `name` | as above |
| `point` | `{seq, chain}` on the branch |
| `chunks` | chunk key → chunk hash (64 hex digits) of the state at `point` |
| `release` | a revision only: `revision`, the typed revision record as issued, and `assets`, the hashes of frozen outputs (none are stored yet) |
| `undo`, `redo` | the top of the undo and redo stacks at `point`, as `[seq, transaction ID]`, oldest first |
| `undo_hidden`, `redo_hidden` | how many entries lie below each |
| `stack_cap` | the cap the row was written with (1,024 by this build) |
| `description` | optional: the version's description |
| `merge` | kind `merge` only: `{source, source_head, ancestor}`, copied from the merge transaction |

- Versions and revisions are transactions too (`NameVersion`, `UnnameVersion`); `versions` indexes them and
  must agree with them. A rev is unique across the project, and revisions are issued only on a release line.
- Versions are branch-local: a branch's rows are its own; the names it inherits are its ancestry's rows at or
  before the fork.
- **Undo stacks are bounded.** Recording the whole undo stack would grow each row with the history and the
  file quadratically, so a row keeps only the top `stack_cap` entries of each stack. A reader takes the cap from
  the row's own `stack_cap`, never from its build. When undo or redo empties what is held, the next entries are
  found by walking the history backwards only as far as needed, and kept for the session.
- Unknown fields are refused.

### `chunks`

A chunk is a content-addressed piece of a snapshot. Chunks are shared by every version and branch with the same
content.

| Key | Holds |
| --- | --- |
| `page:<PageId>` | `page`, and by ID `items`, `representations` and `routes` (left out while empty): what is on the page |
| `model:project` | page order, settings, named versions, the display values, folders and folder order; which library is the standard, the project's style records, the device links, the ignored findings, the orders typed on the BOM, the output sets and the reports a person made or changed (each left out while empty) |
| `library:<LibraryId>` | one library the project uses, with its copy when it is a layer of the standard |
| `model:<kind>:<b>` | by ID, the objects of one kind whose ID falls in bucket `b`; the kinds are `layer`, `device`, `connection_point`, `wire`, `cable`, `definition`, `aid`, `loose_part`, `enclosure`, `panel_item`, `underlay`, `image`, `attachment` and `placed_image` |
| `model:meta` | `{"tag_high": {<prefix>: <highest number>}}`: the highest number each tag prefix has had up to the snapshot's point, deleted and undone tags included |

- **Buckets.** A kind with *n* objects has *B* buckets, the smallest power of two with *B* × 1,024 ≥ *n* (at least
  1), and at most 2^20. An object is in bucket `mix(id) mod B`. An edit therefore rewrites one chunk; all of a
  kind's chunks are rewritten only when its count crosses a power of two. (Object IDs come from per-session
  counters with random starts, so cutting by ID order would shift every later chunk on one insert.)
- **`mix(id)`**, fixed by the format and independent of any crate version: XOR the 128-bit ID's two 64-bit
  halves, then apply the SplitMix64 finaliser, all arithmetic wrapping on 64 bits:
  `z += 0x9E3779B97F4A7C15; z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9; z = (z ^ (z >> 27)) * 0x94D049BB133111EB;
  z ^= z >> 31`.
- **`model:meta` is a cache.** Verify checks it against the history, and a snapshot without it is rebuilt by
  scanning the rows before it. On open, its value plus the tail gives the tag counter, so a tag deleted before
  the snapshot is never given again.
- **Body.** A chunk's body is what serde writes of the model types (struct fields in declaration order, maps in key
  order) in the [compact form](#the-compact-form): deterministic for a build, so equal content dedupes. Its hash is
  `SHA-256("ecad-chunk/1\0" ‖ uncompressed body)`. A chunk carries every name and session it uses itself and needs no list, so
  the same content is the same chunk on every branch and at every time.
- Snapshots are built incrementally: only the keys the transactions since the previous snapshot touched are
  rebuilt; the rest keep their hashes.
- A chunk that no version or cache entry names is garbage; Save As leaves it out.

### `assets`

Images, PDFs and other files, keyed by SHA-256 of their own bytes, with a media type of at most 255 bytes. A PNG or a JPEG
is stored as it is; any other file is [compressed](#compression) when that is smaller. A file is one asset however it is
stored. They are referenced by hash, never embedded in transactions. Four kinds
are stored today: an underlay's DXF (media type `image/vnd.dxf`), an image's picture (`image/png`, `image/jpeg`), a
part view of a panel laid out in 3D (`application/vnd.ecad.part-view+json`) and an attachment (`application/json`). The ops
name the hash, and a save writes the bytes with the transaction that first names them; bytes the file has already are not
written again.

- **DXFs.** Open keeps in memory those that the document's underlays and the loaded transactions name, so a copy made from
  the open project carries them. A file that lacks an underlay's DXF opens read-only, naming the page and the hash.
- **Pictures.** Open reads none: it looks up only that each image's row is there. A picture is read, and checked against
  its hash, when it is first shown. One that is missing or damaged is a row in Checks (`image-lost`); the project
  opens and can be edited, and giving the image its picture again mends the row.
- **Part views.** Open reads none and does not look for them. A project whose copy of one is missing or damaged opens for
  writing, saves and is copied. A lost one is a row in Checks
  (`view-lost`), and its device is drawn as a rectangle.
- **Attachments.** Open reads none. One is read, and checked against its hash, when the tests of the project are listed; a test whose file is
  missing or damaged is named in Simulation ▸ Manage, and adding it again puts the file back.
- **Clean up** (`cleanupimages`) removes the assets whose hash stands in no transaction of any branch, no chunk, no version
  row and nothing still to be written. Every step stays in the history, so an asset a saved step once named stays too.
  The room is used again by later writes; Save As makes the file itself smaller. The size it says it freed is what the assets
  took in the file.

### Compression

Transaction bodies, chunk bodies and assets are compressed with **Zstandard** (the `zstd` crate, libzstd, pinned
`=0.13.4`, level 1, or 3 for a block of steps, no dictionary) when the body is at least 64 bytes and the result is smaller. The flag byte
says which: `0` raw, `1` a Zstandard frame (`2` and `3` for a block of steps). They are standard frames, so the file does not depend on which encoder
wrote them. Any other flag is damage. Hashes and chain values are always over the uncompressed bytes.

A PNG or JPEG asset is compressed already, so it is stored raw without trying; so is an asset over 64 MiB. Decoding is
capped at 64 MiB. For an asset the cap counts the bytes as they come out, whatever size the frame claims, and a frame
that refers back more than 64 MiB is refused.

## Reading a file with a program of your own

You need redb (the version above, or one that reads its files), Zstandard and SHA-256. To read the whole history of `main`:

1. Open the database for reading only. Check `meta`: `format`, `container_version`, `codec` and `schema_version` ([Versions](#versions-of-the-format)).
2. `file_id` is the project's ID. `main`'s branch ID and the chain value before its first step come from it ([Hashes](#hashes)). The
   other branches are in `branches`, each with the step it forked from.
3. Read the branch's row in `names` into two lists, names and sessions ([Names and sessions](#names-and-sessions)). The whole list may be
   used from the first step on: a number never changes its meaning on a branch.
4. Go through `transactions` from the branch ID ‖ 0 to the branch ID ‖ 2^64 − 1. The first byte of a row says whether it is a step (0, 1)
   or a block (2, 3); cut a block into its records ([Blocks of steps](#blocks-of-steps)).
5. Work out each step's chain value from the one before it and the record's bytes, and compare it with the row's. After the last one, compare it
   with the branch's `head`.
6. Read each record by [the compact form](#the-compact-form). What comes out is the JSON object described at
   [Transaction records](#transaction-records), and its `ops` applied in order to an empty project give the drawing.

To read only the drawing as it is now, take the branch's row in `versions` that `meta.cache.latest` names, read its `chunks` (each by itself, with
no names from elsewhere), and apply the steps after its `point`. What a chunk holds is at [`chunks`](#chunks). The objects in it are
written as the program's own types write them, which is not everywhere the shape a step gives them (`"ByLayer"` for `"by_layer"`), and this
page does not list those shapes: a reader that must rest on what is written here reads the steps.

To check your reader, compare it with `ecadinspect <file> log main --last 50` and the page's Readable view ([the
inspector](../developer/debugger.md#the-inspector)). `ecad-file/tests/golden/project.ecadproj` is a small file to begin with.

## The compact form

Steps (in the file and in the recovery journal) and chunks are written in a form of ECAD's own (`ecad-file/src/compact/`). It says
what JSON says, value for value: nothing, true, false, numbers, text, lists and objects with named fields. So everything on this page
that is described as JSON is that JSON, and the bytes of any step or chunk read back as it without knowing what the record means. The
inspector's **Readable** view does that.

Each value starts with one byte: the **kind** in its low four bits, a number `n` in its high four. `n` = 15 says that `n − 15` follows,
seven bits to a byte, the lowest first, the top bit set on all but the last byte. Numbers in several bytes are little endian unless said.

| Kind | Holds | After the first byte |
| ---: | --- | --- |
| 0, 1, 2 | `null`, `false`, `true` | |
| 3 | the whole number `n` | |
| 4 | the whole number `−1 − n` | |
| 5, 6 | `n` thousandths, and `−n` thousandths | |
| 7 | any other number | an IEEE 754 double (8 bytes); not NaN or ±∞ |
| 8 | text | its `n` bytes, UTF-8 |
| 9 | name number `n` | |
| 10 | name number `n`, used for the first time | its length (1 byte, at most 60) and its text |
| 11 | an ID of session number `n` | its count less the count of the ID before it in the value (0 before the first), as `2d` for `d ≥ 0` and `−2d − 1` below, seven bits to a byte |
| 12 | the same, of a session used for the first time | the session (8 bytes), then as 11 |
| 13 | any other ID | its 16 bytes, big endian |
| 14 | a list of `n` values | the values |
| 15 | an object of `n` fields | each key (text, a name or an ID) and its value |

For example, read with no names known before, these 32 bytes

```
3f  0a 03 74 61 67  28 4b 31  1a 02 61 74  2e f5 b5 13 24  2a 02 69 64  0c 05 00 00 00 00 00 00 00 04
```

are `{"tag": "K1", "at": [2.5, -3], "id": "953deb0d47b9380a1062fbbe4197f737"}`:

| Bytes | Kind and `n` | Is |
| --- | --- | --- |
| `3f` | 15, 3 | an object of three fields |
| `0a 03 74 61 67` | 10, 0 | the key `tag`, which is name 0 from here on |
| `28 4b 31` | 8, 2 | the text `K1` |
| `1a 02 61 74` | 10, 1 | the key `at`, name 1 |
| `2e` | 14, 2 | a list of two |
| `f5 b5 13` | 5, 15 + 2,485 | 2,500 thousandths |
| `24` | 4, 2 | −1 − 2 |
| `2a 02 69 64` | 10, 2 | the key `id`, name 2 |
| `0c`, 8 bytes, `04` | 12, 0 | the ID of session 5, session 0 from here on, with the count 0 + 2 |

- "The ID before it" is the one before it written by its session (11 or 12), anywhere in the step or chunk. A whole ID (13) does not
  count.
- A number is written as a whole number or as thousandths when that gives exactly the same double back.
- A key is a name, and so is a type's word where the program writes the type itself (in chunks); one of over 60 bytes is text. In a step,
  words are text, as they come from its JSON.
- Text that is 32 lower-case hex digits is an ID.

### Names and sessions

Each name and each session is written out once, where it is first used, with the next number; after that only the number is written. A
**step** goes on from the names of the steps before it on its line of history. A **chunk** starts with none.

- **Each branch has a list of its own**: the names its parent had at the fork point, then those its own steps bring. Two branches
  may give one number to two names.
- **A library is written once** (the op `SetLibrary`, with the hundreds of keys of its copy), so a key in it that has no number yet is written as
  text and gets none. It would fill the list, and make the numbers that every later step writes longer.
- **The `names` table** holds the list of each branch, so a step is read without reading all before it: CRC-32C of the rest (`u32`), how many
  names there are and how many of them came from the parent (`u32` each), each name's step (`u64`, a parent's step for one from there), length (1
  byte) and text, how many sessions came from the parent (`u32`), and each session's step and number (`u64` each) up to the end of
  the row.
- **The list says nothing the steps do not.** Each new name is in the bytes of the step that uses it first, so the chain covers it. Verify
  makes the list from the steps and compares; a list that is lost or damaged is made again from them.
- The list is written with the steps that bring something new, in the same write. The program keeps it in memory for the open branch.

### IDs

An ID is 128 bits. ECAD makes one from the number of its **session** (64 random bits, a new one each time a project is opened) and a **count** that goes up by one.
Both can be worked out from the ID, and that is how it is written. The mixing belongs to the format: it never changes with the program.
With `m(z)` the SplitMix64 finaliser given at [`chunks`](#chunks), and all arithmetic wrapping on 64 bits:

```
upper half = m(session XOR m(count))
lower half = m(upper half XOR rotate_left(count, 17) XOR 0x9E3779B97F4A7C15)
```

A reader needs only these two lines. A writer needs the way back. Each step of `m` can be undone, so from the two halves: `count = rotate_right(m⁻¹(lower) XOR upper XOR 0x9E3779B97F4A7C15, 17)` and
`session = m⁻¹(upper) XOR m(count)`. `m⁻¹(z)` is `z ^= (z >> 31) ^ (z >> 62); z *= 0x319642B2D24D8EC3; z ^= (z >> 27) ^ (z >> 54);
z *= 0x96DE1B173F119089; z ^= (z >> 30) ^ (z >> 60); z -= 0x9E3779B97F4A7C15`. An ID whose count comes out at 2^40 or more was made some other way, and is written whole.
So is the first ID of a session (count 1) that is not in the list yet: each core of a cable has a session of its own with that one ID, which
would fill the list for nothing. The second ID of a session puts it in the list.

### Damaged bytes

Every length is checked against the bytes that are there before anything is read or room is taken for it. Nesting is at most 128 deep, and the text
that numbers of names and IDs stand for is at most 64 MiB in one value. Bytes after the value, text that is not UTF-8, and a number that no
name or session has are errors.

## The recovery journal

Beside the project file, `<file>.journal` holds the steps that are not in the file yet (`ecad-file/src/journal.rs`). It is there while a
project is open and after a crash; a reader that leaves it out misses at most the last seconds of work.

- **Header:** one line of text: `ecad-journal/3`, the project ID and the branch ID (32 hex digits each), then the `seq` (decimal) and the
  chain value (64 hex digits) of the step it goes on from, with one space between them and a line feed (`\n`) at the end; at most 4,096 bytes.
- **Then a frame for each step:** the record's length (`u32`), the record, its chain value (32 bytes), and CRC-32C of those three
  (`u32`). Both numbers are little endian. The record is the one the file gets, never compressed, and goes on from the names the branch
  had at the header's `seq`.
- A step whose `seq` is not above the branch's head is in the file already. The first frame that is cut short or does not fit its checksum or chain
  value ends the journal.
- **Limits:** a record 16 MiB, 1,000,000 frames, the journal 256 MiB.

## Transaction records

Each transaction is one JSON object, stored in the [compact form](#the-compact-form). Every field is required and unknown fields are refused.

| Field | JSON | Meaning |
| --- | --- | --- |
| `type` | string | `"tx"` |
| `seq` | integer | position in the branch's history, from 1; at most 2^53 − 1 |
| `id` | string, 32 hex | the transaction's ID |
| `kind` | see below | edit, Restore, undo, redo or merge |
| `author` | see below | who made it |
| `time_ms` | integer or `null` | wall-clock milliseconds since 1970 UTC; informational, never used by replay; at most 2^53 − 1 |
| `label` | string | the short description the History tab shows (for undo and redo, the label of the step undone or redone) |
| `ops` | array | the ops, applied in order |

**`kind`:**

| Value | Meaning |
| --- | --- |
| `"edit"` | an ordinary change |
| `"restore"` | the project put back as it was at an earlier point: the difference of the two states. On the undo stack it is an edit |
| `{"undo": "<tx id>"}` | inverts that transaction, which must be on top of the undo stack |
| `{"redo": "<tx id>"}` | inverts that undo, which must be on top of the redo stack |
| `{"merge": {"source": <branch ID>, "source_head": {"seq", "chain"}, "ancestor": {"branch", "seq", "chain"}}}` | a merge into this branch |

**`author`:** `"user"` for a person, or `{"agent": "<client name>"}` for an agent, such as an MCP client.

An undo or redo holds **concrete ops**: the inverses of the target's ops, in reverse order. Replay never computes
them; it applies what is recorded.

A **merge** transaction's ops are ordinary ops with `before` values from the target's state, so the target
replays without reading the source's log. On the undo stack it is an edit; its undo and redo are ordinary
records. A build that does not know the kind refuses the record.

A record type `checkpoint` is reserved and refused.

## Ops

Each element of `ops` is a flat object:

```
{"op": "<Name>", "v": 1, …the op's fields…}
```

- `op` is one of the names below. An unknown name is refused (`UnknownOp`).
- `v` is the op's version. Every op is at version 1; any other version is refused (`OpVersion`).
- The other fields are exactly the op's fields; unknown fields are refused.
- Integer fields (`index`, `at`, a definition origin's `library_seq`) must be at most 2^53 − 1.

| Area | Ops |
| --- | --- |
| Pages and folders | `AddPage`, `RemovePage`, `ModifyPage`, `AddFolder`, `RemoveFolder`, `ModifyFolder` |
| Layers and items | `AddLayer`, `RemoveLayer`, `AddItem`, `ModifyItem`, `RemoveItem` |
| Devices | `CreateDevice`, `DeleteDevice`, `ModifyDevice`, `SetDeviceDefinition`, `AddDeviceLink`, `RemoveDeviceLink` |
| Connection points | `AddConnectionPoint`, `RemoveConnectionPoint` |
| Representations | `LinkRepresentation`, `ModifyRepresentation`, `UnlinkRepresentation` |
| Wires and routes | `CreateWire`, `DeleteWire`, `ModifyWire`, `AddRoute`, `RemoveRoute`, `ModifyRoute` |
| Cables | `CreateCable`, `DeleteCable`, `ModifyCable` |
| Drawing aids and loose parts | `CreateAid`, `DeleteAid`, `ModifyAid`, `CreateLoosePart`, `DeleteLoosePart`, `ModifyLoosePart` |
| Panel layout | `CreateEnclosure`, `DeleteEnclosure`, `ModifyEnclosure`, `CreatePanelItem`, `DeletePanelItem`, `ModifyPanelItem` |
| Underlays | `CreateUnderlay`, `DeleteUnderlay`, `ModifyUnderlay` |
| Images | `CreateImage`, `DeleteImage`, `ModifyImage`, `CreatePlacedImage`, `DeletePlacedImage`, `ModifyPlacedImage` |
| Attachments | `CreateAttachment`, `DeleteAttachment`, `ModifyAttachment` |
| Properties | `SetProperty` |
| Definitions | `EmbedDefinition`, `RemoveDefinition` |
| Project, styles and libraries | `SetProjectSettings`, `ModifyProject`, `SetStyle`, `SetLibrary`, `SetStandard` |
| Locations and functions | `AddDesignation`, `RemoveDesignation`, `ModifyDesignation` |
| Checks | `SetCheckSwitch`, `SetIgnore` |
| The BOM's orders, groups and places | `SetBomOrder`, `SetBomGroup`, `SetBomPlace` |
| Output sets | `CreateOutputSet`, `DeleteOutputSet`, `ModifyOutputSet` (its settings), `SetOutputPage` (one page of it) |
| Reports | `CreateReport`, `DeleteReport`, `ModifyReport` |
| Versions and revisions | `NameVersion`, `UnnameVersion` |

The list in code is `OP_NAMES` in `ecad-file/src/record.rs`; the fields of each are the `Op` enum in
`ecad-file/src/records.rs`.

### Recorded values and inverses

Every op records what it adds, removes or changes, and nothing that stayed. Its inverse follows from the record and
the state the op applied to:

- **Add and remove pairs** (`Add…` ⇄ `Remove…`, `Create…` ⇄ `Delete…`, `Link…` ⇄ `Unlink…`, `EmbedDefinition` ⇄
  `RemoveDefinition`, `NameVersion` ⇄ `UnnameVersion`) carry the whole value. Removing must name the value that
  is there.
- **An op that sets one value** (`SetProperty`, `SetDeviceDefinition`, `SetStandard`, `SetCheckSwitch`, `SetIgnore`, `SetBomOrder`, `SetBomPlace`)
  carries it as `before` and `after`; the inverse swaps them.
- **An op that changes an object** (every `Modify…`, `SetProjectSettings`, `SetStyle`, `SetLibrary`, `SetFieldRule`,
  `SetOutputPage`) says which object and carries `changes`: [the fields that changed](#changed-fields).
- Replay checks every recorded old value against the document, and an op that does not fit it is refused as damage.
  Replay never snaps, searches, infers or allocates IDs.

### Changed fields

`changes` is a list, applied in order (and taken back from its end). It is worked out from the object's own record
before and after, the same way for every kind of object, so a field has a place in it as soon as the object's record has
the field. An element is one of two:

```
{"field": ["datasheet", "size", "width"], "from": 10, "to": 12}
{"field": ["cores"], "runs": [{"index": 1, "out": [<entry>], "in": [<entry>, <entry>]}]}
```

- `field` is the way to the value from the object: a field's name or a map's key as text, a place in a list as a number
  from 0. `[]` is the object itself, for one that can be missing (a style, a library, a field's rule).
- **`from` and `to`** are the value before and after. A side is left out when the field was not there; `null` is a value.
  Only a value without parts is changed this way (text, a number, a word, a point `[x, y]`), or one that comes, goes or
  becomes another sort of value. A record or a map inside the object is changed field by field and entry by entry.
- **`runs`** are the entries of a list that go (`out`) and come (`in`), each left out when none, at `index`: the place in
  the list as it was. Runs are in order and never overlap. An entry is known by its `id` when it has one, else by what it
  is. An entry that stays and changes has elements of its own in front of the runs, its place that in the list as it was.
- An op's record grows with what changed, never with the object or the project.

### Versions and revisions as data

- A **point name** is `{"version": "<text>"}` or `{"revision": <rev>}`. A version and a revision are told apart
  by the variant, never by a spelling such as `Rev `.
- The project's **revision scheme** (`rev_scheme`, left out when it is the default: one stage of numbers from 1) is
  `{"stages": [..]}`, one to four stages in order. A stage is `{"kind": "numbers", "prefix"?, "width", "start"}`
  (at least `width` digits, from `start`) or `{"kind": "letters", "prefix"?, "dash_first"?, "skip"}` (`A`, `B` …,
  `–` first when `dash_first`, the capital letters in `skip` never used, written together: `"IO"`). Letters run on
  past `Z` as `AA`, `AB` …, every letter from the stage's run. Two stages that could spell the same text make the
  project not well formed.
- A **rev** is `{"stage": s, "n": n}`: stage `s` of the scheme (from 0) and the place in it, the number itself or
  the letter's place in the run (1 is the first letter, 0 the `–`). The scheme says how revs are written and what
  comes next; a rev outside the scheme, or a row whose rev does not come after the row before (by stage, then
  place), make the project not well formed. A revision moves to the next stage only when its issue asks for it.
  The scheme cannot change once a revision is issued.
- A **revision record** has `rev`, `date`, `drawn_date`, `checked_date` and `approved_date` (`YYYY-MM-DD`), `description`, `drawn`,
  `checked`, `approved`, `ecr`, `custom` (the project's own columns), `issued`, `released` and `left_out` (what its
  release's check list left out: `{"ignored": <rows>, "off": [<checks>], "potentials": [<names>]}`); every field is left
  out while unset.
- `NameVersion` carries the point name, `at` (the `seq` it names, below this transaction's own) and an optional
  `description`.
- Issuing a revision is one transaction: the Finalise ops (when asked), the `ModifyProject` that marks the row
  issued, and `NameVersion` with the revision's point name and `at` the head before the transaction.

### The libraries of a project

- `libraries` has each library the project uses, by its ID: `name`, `short` (the word its files call it by), `version` (when the
  project last took from it), `stands_on` (the ID of the library below it), `off` (its groups that are turned off here) and
  `copy`. All but `name` are left out while empty.
- `standard` is the ID of the one that is picked. It, and what it stands on in turn, are the **layers**, at most 8, each with a
  `copy`; no other library has one. A new project has two: ISO, and the base it stands on.
- A **copy** has `values` (by registry key, as `setdefault` takes them), `field_values` (by style catalogue and field), `styles`
  (by catalogue and ID, as the project's own), `fields`, `checks`, and `lists`: `conductor_colours`, `core_schemes`,
  `channel_points` and `potentials`, each row by its key, as its cells by the word of their column. A figure in a cell is in the
  program's unit. `replaces` has its symbols that take the place of one below: by the key of that one, the `key` of its own in its
  library and the `symbol`, the ID a project knows it by. `logo` and `logo_black` are IDs of images of the project, whose bytes are kept
  once. Each is left out while empty.
- **The company's layer** is the standard when it was made in the project (it has no `short`) and stands on another standard. A
  standard picked from a library file is only read. What is written at the Standard level
  (`SetProperty` on `Standard`, and `SetStyle`, `SetFieldRule` and `SetCheckSwitch` at `standard`) is written in its copy, and is
  refused when there is none. Every other change of a library is a `SetLibrary`, and `SetStandard` picks one.

### Checks turned off and rows ignored

- `SetCheckSwitch` has `at` (the project or the standard), `check` (its name), and `before` and `after`: `true`, `false`
  or `null` (this level says nothing).
- `SetIgnore` has `finding`, and `before` and `after`: `{"reason": "<text>"}`, `{}` for no reason, or `null` (not
  ignored). A **finding** is `{"check": "<name>", "about": [{"<kind>": "<id>"}], "facts": ["<text>"]}`: at most 256
  objects, each once in order, and 256 facts of at most 255 characters. A reason is at most 255 characters. What
  makes two findings the same is in [../design/checks.md](../design/checks.md).
- A transaction that deletes an object a held finding names removes that finding too, with its own `SetIgnore`.

### The order of the BOM

`SetBomGroup` has `id`, and `before` and `after`: a group `{"name", "at"}`, or `null` (there is none).

`SetBomPlace` has `part`, as in a row below, and `before` and `after`: `{"group", "at"}`, with `group` left out for a part in none, or
`null` (nobody has placed it). `at` is a text of the characters `!` to `~`; the groups, and the parts of a group, stand in the order
of theirs. See [../design/bom.md](../design/bom.md#an-order-of-your-own).

### Orders on the BOM

`SetBomOrder` has `row`, and `before` and `after`: an order, or `null` (nobody has picked or typed one).

- A **row** is `{"section", "group", "part"}`: `section` is `parts`, `wires_and_cables` or `consumables`; `group` is
  `"project"`, or `{"location": "<key>"}`, `{"function": "<key>"}` or `{"device_type": "<group>"}` (`null` for none); `part` is what the row is of: a manufacturer part number with
  its manufacturer, its words and what its Qty counts, a wire's number, size and colour, or, with no number, the object that has it.
- An **order** is `{"packs_of": 5}`, the pack size picked (1 to 10 000; 1 is singly), whose number of packs is never stored; or
  `{"typed": {"amount", "typed_for"}}`, a person's own: `amount` is `{"qty": "14"}` or `{"words": "…"}`, at most 60 characters,
  and `typed_for` the row's Qty when it was typed (left out when it had none).

## Values

The record types are `ecad-file`'s own (`records.rs`): they mirror `ecad-model` deliberately, so the model may
change shape freely while the records change only with a record version. The exceptions are stored as the model
writes them: a device's type (`DeviceType`, with its ratings), its tag (`TagSlot`), its location and function
(`Place`), whose words and fields are strict already. The golden fixture holds one
device of each type with every field written out, so a field added to a device type does not compile until the
fixture names it, and a changed word or field changes the pinned hash.

| Value | JSON |
| --- | --- |
| any ID (page, layer, item, device, connection point, representation, wire, route, cable, definition, folder, library, transaction, project) | a string of 32 lower-case hex digits |
| content hash, chain value | a string of 64 lower-case hex digits |
| point | `[x, y]`, two finite numbers, in the project's length unit |
| angle | radians, counter-clockwise |
| properties | a string-to-string map; an absent key means unset |
| enums | snake-case words (`"by_layer"`, `{"index": 7}`); an unknown word is a read error |

- **Strict reading:** unknown record types, unknown fields in any record or value, unknown ops, unknown op
  versions and unknown words are refused, never ignored.
- **Optional fields:** most are left out while unset; a few are written as `null`. Which is which is part of the
  record types and pinned by the golden fixture.
- Numbers must be finite: NaN and ±∞ have no canonical form.

## What the records hold

The fields whose shape is not plain from their name, by object. "Left out" means the field is absent; a value that
breaks a rule here is a read error, naming the field.

### Text

- Free text is trimmed, never empty and holds no hidden character. Most characters: a folder name 100, a layer or
  linetype name 255, a definition name 128, a connection point's label 64, a potential's name 24, a transaction's
  label 200, a part line's description 255, a note on a panel item 80.
- A symbol from a library is named by identity, never by its word or key: `{"library": "<id>", "definition": "<id>"}`
  (a built-in starter is its fixed ID in the starter library, a project symbol its lineage in the project-symbol
  library), or `<library>/<definition>` inside a property key. The starters' words (`terminal_block2`,
  `terminal_block_fuse` …) are used in setting keys such as `terminal_block.<word>.levels` and `.description`.

### User fields

- `user` (left out while empty), on a device, cable, enclosure, loose part, page, wire, terminal block (in its strip's `items`)
  and location: the object's values of its type's user fields, `{"1": "Row 3"}`. A connector's, a PLC node's and a slot's are
  their device's `user`, and of the type `connector` or `plc`. A function with one is refused. A key is a field's number, `1` to `5`; a value is one line of 1 to 256 characters. A field
  may have a value and no name. A title block's field shows a page's with the binding `page:user_1` to `page:user_5`.

### Project and settings

- `locations` and `functions` (each left out while empty, kept in id order) are two trees. An entry is `{"id",
  "parent", "tag", "descriptions"}`: `parent` (left out at the top level) is the id of an entry of the same tree, `tag`
  the tag of its own level alone (at most 16 characters: `+` or `=`, then at least one character that is not that sign),
  and `descriptions` (left out while empty) its texts by the language each was typed in, `{"english": "Pump frame",
  "german": "Pumpenrahmen"}`: the words of `print.language`, in the order `english`, `german`, `french`, each at most 128
  characters and never blank; any other language is refused. The full designation (`+SITE+ROOM+CP1`)
  is the tags from the top down; it is never stored, so a rename or a move writes one entry. A tree is well formed when
  every parent is there, none is inside itself, no two entries under one parent have the same tag (ignoring case), it is
  at most 8 levels deep and it holds at most 10,000 entries.
- `AddDesignation` and `RemoveDesignation` carry `{"location": <entry>}` or `{"function": <entry>}`, `ModifyDesignation`
  the entry's id as `of` (`{"location": <id>}`) and its `changes`. `ModifyProject` is refused when it changes one of the
  trees.
- `tag_prefixes`: a list of `{library, definition, prefix}`, each symbol once. `busbar_prefix` is left out for the
  built-in `WB`. `letter_words` is what a type letter stands for, by the letter (`{"K": "Contactors and relays"}`, 1 to 60
  characters on one line each), left out while empty. The project's own description or rating of a symbol is the project property
  `symbol.<library>/<definition>.description` (or `.rating`).
- A **potential** (a row of `wiring.potentials`) has an `id`, which a wire and a route name in their
  `potential`. `prefix` (24 characters) is left out when its numbers have none, as is `unclassified_prefix`. Left out
  when not typed: `supply`, `kind` (`phase`, `neutral`, `dc_plus`, `dc_minus`, `dc_0v`, `earth`, `pen`, `control`, `signal`, `safety`, `custom`), `fed_by` (a device ID), `protected_at` (what its own supply is protected at, in amperes), `wire_type` (a wire type's ID), `colours`, `smallest_size` (of its wires, `0.5` in mm², `20 AWG` or `250 kcmil`), `look`, `test_pulse` (`{"name": "T1", "from": "<device id>"}`, a safety
  potential's, `from` left out when not said) and `description`, what a person says of it (1 to 255 characters on one line).
  `look` is the parts of a wire type's `look` it has of its own. The rows are in phase order, `L1` before `L2`: a list
  sorted on screen never changes it. `follows_incoming` is `true`
  when its supply is the project's incoming one, else left out; `checked` is `false` when the checks on supplies and
  joins leave it out, else left out; `name_at_ends` is `true` when its name is drawn past each open end of its lines, else
  left out. A single-phase supply (`ac1`) may have `line_to_line`, the voltage between its two
  lines.
- `neutral_earth_bond` in `wiring` is the ID of the one connection point where the project joins neutral to earth on
  purpose; left out when none is marked.
- `label_rule` is `net` or `each`.
- A **test pulse** of a connection point or a PLC channel (`test_pulse`, left out when nothing is said) is
  `{"use": "expects", "name": "T1", "from": "<device id>"}`: `use` is `gives` or `expects`, `name` has 1 to 24 characters, and
  `from` is left out for the point's or channel's own device.
- The language a project's pages and reports print in is the project property `print.language` (`english`, `german` or
  `french`), or the standard's value of that name; left out, it is English. It is a stored word, English whatever the
  language is.
- `power.groups` (left out while empty): the diversity groups, each a name and `on`: a `count` or a `factor` in percent.
- `strips` (left out while empty): what every terminal strip takes field by field: `parts`, `terminal_parts`,
  `bar_length`, `marker_card`.
- `fields` (left out while empty), on the settings and a layer's copy: the required-field rules,
  `{"part.supplier_part_no": {"required": true, "name": "Article No"}}`: a field by its word, `required` and `name` (1 to 40
  characters) each left out when not set. `SetFieldRule` has `at` (`standard` or `project`), `field` and the
  rule's `changes`; at `standard` the project must have a company's, and an empty rule is never stored. The user
  fields are fields here too, `device.user_1` to `device.user_5` and the same for `cable`, `enclosure`, `item`, `page`, `wire`,
  `terminal_block`, `connector`, `plc` and `location`. The rule of one never has `required`. Beside its `name` it has, each left out
  when not set, `kind` (`"text"`, `"number"` or `{"list": ["CvA", "JS"]}`: 1 to 100 values, none twice) and `prints` (`true` or
  `false`; never for a `device`, whose is the property `text.user_1.show`, nor a `page`).
- `checks` (left out while empty), on the settings and a layer's copy: a map from a check's name to `true` or `false`.
- `numbering_high` (left out while empty, never merged): `{"K": {"mark", "was", "generation"}}`, the tag high-water
  marks a renumber set.

### Parts and what the BOM buys

- A **part line** is one thing to buy: a device's `main` part and its `accessories`, a connector half's, a loose item's, a cable's, a cable
  type's, a gland type's, the ferrule of a wire type's size, an enclosure's, a panel item's and a strip's parts. Every field is left out while blank:
  `manufacturer`, `manufacturer_part_no`, `supplier`, `supplier_part_no`, `description`, `qty`, `unit`, `pack_size` (the sizes
  it is sold in, ascending, `[1, 5, 10]`; 1 is sold singly), `on_bom` (`listed`, `consumables` or `left_out`; left out
  when nobody has said), `datasheet` and `link` (web addresses, up to 2000 characters, starting with `http://` or `https://`: a file with
  anything else there is refused as any bad value is), `stock_length` (metres) and `contacts` (the contacts one piece of it has, a list of the entries under
  [Devices](#devices)). `wire_sizes` is the wire sizes its own
  terminals take, or a ferrule takes, as text: `0.14-4, 26-12 AWG`, `1/0 AWG-500 kcmil`. `contacts` is a device's `main` part's and its `accessories`' only: on a loose item, a connector half or a strip's part it is
  refused, as is more than 32 contacts from a device's parts together. A device's own list, on its type, wins over them.
- A loose item is its `part`, a part line whose `description` says what the item is, with its `location`, its `function` and, when it has one, its
  `tag`: plain text (`"-WD1"`), with no state, as nothing numbers it.
- A connector's `family` is a listed type's word (`"m12a"`) or `{"custom": "Hopper plug"}`, a name of one's own; a word this version
  does not list is kept and shown as it is. `pin_descriptions` is what its pins carry, by pin name (`{"4": "CAN H"}`), left out when none.
- A saved connector type (the style catalogue `connector`) is `{"connector", "part", "accessories", "layout"}`: `connector` is the fields a connector
  has, with every pin in `pin_names` and no `pins`; `part` is what the whole of it is bought as, a part line; `accessories` are a device's, each
  with its `half`, a type of one's own by its name; `layout` is `row` or `pins`. All but `connector` are left out while blank. It names nothing
  else in the project, and a connector made from it holds a copy and does not name it. The default `connector.builder.family` may hold its id.
- A connector's `socket` and `plug` are each a part line, counted in pieces, as are a strip's parts and its device's `main`: `m`
  or a `stock_length` there is refused. The `qty` of a strip's part is what each terminal, accessory, card or bar takes.
- A cable and a cable type have `supplied` (`reel` or `premade`). A wire type has `pack_size` and `on_bom` (`true` or
  `false`).

### Devices

- `network_connections` (left out when none), at most 32, each `{"network"?, "name"?, "address"?, "ports"?, "connected_by"?}`: the network as a
  word (`profinet`, `ethercat`, `ethernet_ip`, `modbus_tcp`, `ethernet`, `profibus`, `io_link`, `modbus_rtu`, `canopen`, `devicenet`,
  `cc_link`, `powerlink`, `as_interface`, `rs232`, `rs422`, `rs485`, `custom`), its name (1 to 32 characters), an IPv4 address or a whole number
  as text (`"192.168.0.10"`, `"4"`), up to 64 port names, and how it is connected (`rj45`, `m12`, `fibre`, `terminals`, `dsub`). A PLC node has none.
- `part_of` (left out when none): `{"device": "<id>", "name": "X01"}`, the device a sub-part belongs to and its name
  there (1 to 16 characters with no space, `.` or `:`). A device with `part_of` has no tag of its own, and is never its
  own `part_of`.
- `part_locations` (left out while empty): `{"socket"|"plug"|<part role>: <location id>}`.
- `symbol_links` (left out while empty): `[{"symbols": ["<representation id>", …]}]`, each a mechanical link joining 2 to
  32 of the device's own symbols, the leading one first (it keeps the tag; the line and the hidden tags are drawn from
  the group, never stored). A symbol is in one group, once.
- `datasheet` (left out while empty): `size` (`width`, `height`, and `depth` only when it is known), `shape`, `mounting`, `rail_at` (the
  middle of its rail above the lower edge of its front, in mm; left out, the middle of the front is on the rail), `cut_out`, `behind` (how far it reaches behind the door or wall it goes through, in mm, 0 for nothing), `pitch` (a terminal strip's width per position) and `power`: `heat_loss`, `current_drawn`, `inrush`,
  `boost`, `derating`, `climate` and `diversity_group`. `climate` is one of `fan` and `filter_fan` (`airflow`, m³/h), `heater` (`power`, W),
  `air_conditioner` (`cooling`: `power`, and the `inside` and `ambient` in °C it is stated at), `heat_exchanger` (`per_kelvin`, W/K) and
  `custom` (`name`, up to 40 characters, `per_kelvin`, `cooling`), each figure left out while it is not typed: `{"fan": {}}`.
- **Shape.** A datasheet's `shape`, left out for a box, is `"round"`, `{"stepped": {"nose": 45.0, "shoulder": 44.0}}` or `{"custom": {"blocks": […]}}` with 1 to 8
  of `{"at": {"x", "y"}, "size": {"width", "height"}, "depth"}`, all in mm from the front's bottom-left corner. A length that is not known is left out.
- **Protection.** A fuse or fuse terminal is `{"rating": {…}, "serves": "…"}`: what it supplies in one line of 1 to 64
  characters, its rating left out while nothing is rated. A fuse bank has `serves` and `marks` (each output's own
  designation, at most 16 characters) by output number. `electronic_protector` has a number of `channels`, `settings` (the
  current each channel is set to, in amperes, by channel number), a `current_range`, `poles`, a `rated_voltage` and signal
  `contacts`. `motor_breaker` has a `rated_current`,
  a `current_range` (`{low, high}` in amperes), a `trip_class`, a `breaking` capacity, `poles`, a `rated_voltage` and auxiliary `contacts`; `overload` a `current_range`, a `trip_class` (`class10`, `class20`,
  `class30`) and auxiliary `contacts`.
- **Contact table.** A switching device, and each protection that has `contacts`, may say of its own contact table: `contact_table` (`below`,
  `right`, `off` or `{"at": {"dx", "dy"}}` in mm from its main symbol), `contact_table_descriptions` (`shown` or `hidden`) and
  `contact_table_rows` (`used` or `all`), each left out for the project's default.
- **Rated frequency.** `psu`, `transformer` and `motor` have a `rated_frequency` in hertz, a supply's of its input: a number (`50.0`), a list of
  two for a device made for both (`[50.0, 60.0]`), or a range (`{"low": 47.0, "high": 63.0}`).
- **Contacts.** A contact offer entry's `kind` may be `co` (a change-over contact), with `poles` a count or
  `{"changeover": ["11", "12", "14"]}` (common, NC side, NO side). `delayed` is `true` for an auxiliary contact that moves after the time of its
  timer, and left out for any other. Whether that is on-delay or off-delay is the device's, in what it does ([Behaviour](../design/behaviour.md)).
- **Sensor.** `sensing` is `proximity`, `float`, `limit`, `interlock`, `temperature`, `pressure`, `flow`, `level`, `light`, `gas`
  or `{"custom": "<1 to 32 characters>"}`; `output` is `contact`, `pnp`, `npn`, `thermocouple` or `signal`. Left out when not
  known: `signal`, a PLC channel's `{"analog_in": …}` or `"io_link"` and no other; `range`, `{min, max, unit}` as a channel's,
  never empty; `safety`, `safety` or `standard`. A `supply` is refused on a contact or a thermocouple.
- **Device links.** `{"kind": …, "a": "<device id>", "b": "<device id>"}`, the kind `belong_together`,
  `mechanical_interlock` or `auxiliary_block`.
- **Busbar.** `{"busbar": {"poles": "3p", "rated_current": 63.0}}`, each field left out when not set: a bought bar joining
  terminals as one conductor.

### Connection points

- `role` is `supply` or `output`, left out when not known. A symbol definition's connection point may have one: each point
  made from it starts with it; left out, the point's marking says. A protective device's poles have one and its auxiliary contacts none: what is on an `output` is
  what it protects. `ModifyConnectionPoint` changes only the role, the
  polarity, `not_used`, `heading` and `seat`.
- `earth`, on a symbol definition's connection point, is `true` or `false`: whether each point made from it is protective earth, which the
  point then has as `protective_earth`. Left out, a point with the key `PE` or `PE2` is, and every point of the built-in earth bars and PE terminal.
- `seat` is where a device's point is on its front, left out when nobody typed it: `{"edge": "top", "row": 1, "place": 3}`. `edge` is `top`,
  `bottom`, `left` or `right`; `row` 1 to 8, inwards from the edge; `place` 1 to 200, from the left or from the top.
- `not_used` is `true` on a device's point marked not used, else left out: it is not listed as unconnected while nothing is on it.
- `heading` is the heading over the group of points a device's point belongs to (one line, 1 to 40 characters), left out when
  none. Points next to each other on one side of a symbol with the same heading are drawn under one line.
- `polarity`, also on a symbol definition's connection point, is `plus` or `minus` (left out when it has none): the + or the −
  of a DC device. A point's is copied from its symbol when it is made and when the symbol is updated. A symbol
  definition's `defaults` have `has_polarity` (`true` when a device of it works one way round only, else left out), and a
  device has its own `has_polarity` (`true` or `false`, over its symbol's; left out when it is as its symbol says).
- A **point key** says which point of its owner it is. A terminal level's points are its clamps: `.n.c` is clamp c of
  level n, both from 1 (a built-in level has two; clamp 1 and clamp 2 of a disconnect or fuse level are not joined). A
  point on one side of a terminal's circle is `.edge.n`, `.edge.e`, `.edge.s` or `.edge.w`. A PLC channel's point is the
  channel and a role (`.3.U+`); besides the plain ones the role may be `U+`, `U-` or `Uv` (a voltage input, its return
  and a sensor supply), or `C`, `RES`, `US` or `M` (an IO-Link port's communication point, reserved point, supply and
  ground). A terminal of a PLC slot that is no channel's is `.slot.supply_out`, `.slot.common`, `.slot.shield` or
  `.slot.supply_in`; its text is the point's label.

### Terminal strips

Each field is left out while empty.

- `items`: its rail in order, each `{"id", "kind"}`. The kind is `{"terminal_block": {"label", "terminal_type",
  "function"?, "marker"?, "new_sheet"?, "part"?, "numbering"?, "levels"?}}` (`function` is `"protective_earth"`, `"disconnect"` or
  `{"fuse": {<rating>}}`, left out for feed-through; `new_sheet` is `true` where a terminal plan goes on to a new sheet at
  it; `part` is a part line of its own, over its type's; `levels` the levels' own labels by level, from 1) or
  `{"accessory": {"item", "closes"?, "by_rule"?}}` (`item` is `end_stop`, `end_plate`, `partition`, `strip_label`, `test_plug`,
  `shield_clamp`, or `custom:` and the name typed, one line of 1 to 64 characters with no comma; `closes` when it stays last; `by_rule` when the strip's rule placed it, so that the rule may move it or take it off). No two items share an id, and no two blocks a label.
- `numbering`, on the strip and on a block: `pass_through` (a strip's default, left out) or `new_number`: the wires on its
  second clamp take a number of their own.
- `jumper_bars`, by number (1 to 999): `{"ends": [{"item": "<item id>", "level"?, "clamp"?}], "part"?, "shown"?}`,
  `level` and `clamp` left out when 1, at most 999 ends, each a block of the strip. `shown` is `false` for a hidden bar,
  else left out: nothing is drawn at its terminals, and it still joins their nets and is still bought.
- `parts`: `{"end_stop"|"end_plate"|"end_plate_pe"|"partition"|"marker"|"strip_label"|"jumper_bar"|"test_plug"|"shield_clamp"|"custom:<name>":
  <part line>}`; a part under `custom:<name>` is that of every accessory of that name.
- `terminal_parts` (`[{"terminal_type": <type>, "part": <part line>}]`) and `offer`
  (`[{"terminal_type": <type>, "count": 1..}]`), each type once, at most 999 positions offered.
- A `terminal_type` is the key of the project's style record of it (`#` and 32 hex digits), made from the library's ID and the type's key
  there, so it is the same on every branch and in every project.
- `bar_length` (2 to 50) and `marker_card` (1 to 100).

### PLC

- A node (`plc_node`) has its own `slots` (1 to 999), `first_slot` (`"0"` or `"1"`) and `start` (`{"input": 0, "output": 256}`, bytes
  0 to 65535); a slot (`plc_slot`) its own `first_channel` (`"0"` or `"1"`), `pins` (`role` or `channel`) and
  `channel_bytes` (1 to 32: the bytes one of its analogue channels or IO-Link ports takes). Its `address` pins it:
  `{"start": {"input"?, "output"?}, "size"?}`, the first byte of its inputs and of its outputs (0 to 65535) and how many
  bytes each takes (1 to 4096). A slot says where it is with `node` (the node's ID) and `slot_number` (0 to 999), each left out when it has none.
  Both have `address_style`
  (`byte.bit`, `iec`, `percent`, `slot` or `none`). Each is left out when it follows the project's (a slot's
  `address_style`, its node's). A node's `start` left out goes on after the CPU's nodes before it.
- A node has no symbol, part or connection points: its slots, the CPU or coupler among them, are devices of their own. Its
  `cpu` is the ID of the node whose CPU it belongs to, left out when it is on its own or has a CPU slot.
- A slot's `plc_type` is one value: `{"cpu": {"family"?}}`, a word (`coupler`, `digital_in`, `digital_out`, `analog_in`, `analog_out`, `mixed`, `io_link`,
  `position`, `measurement`, `safety_logic`) or one with data (`{"drive": …}`, `{"communication": "gateway"}`,
  `{"system": "power_feed"}`, `{"custom": "<name>"}`).
- A slot has its own `supply`, `power`, `backplane_capacity` (what it can give its node, mA) and `backplane_current_drawn` (what it
  takes, mA), each left out when not said.
- A slot's `groups` (left out when it has no channels) are each `{"signal", "count", "channels"}`. A `signal` says which
  kind of channel it is and exactly what it carries: `{"digital_in": "dc24v"}`, `{"analog_in": "pt100"}`,
  `{"analog_in": {"custom": "0..50 mV"}}`, `"io_link"`.
- A slot's own `terminals` (left out when it has none of its own): `{"terminals": [{"name", "role", "channels", "point"}],
  "supply_groups": [{"name", "terminals", "channels"}]}`. A `role` is `signal` (one channel), `supply_out`, `common`,
  `shield` or `supply_in` (no channels: its supply group has them); channels count from 0; `point` is a channel point's role,
  left out when none is said. Terminal and group names are up to 16 characters and each given once.
- The catalogue `plcpart` keeps the same for a part: a record's name is the Manufacturer Part No, its body
  `{"manufacturer", "terminals"}`. A slot with no `terminals` of its own has those of its part.
- The catalogue `part` keeps what a library says of a part that a device has: a record's name is the Manufacturer Part No, its `origin` the
  library it came from, its key and hash there. Its key is made from the manufacturer and the number in lower case, so it is the same on every
  branch. Its body is `{"line", "device_type", "symbol", "datasheet", "comes_with", "points"}`, each left out when the library says nothing:
  `line`, `device_type` and `datasheet` are as a device's own, with no part number in `line`; `comes_with` lists the numbers of the parts
  bought with it; a point is `{"label", "point", "seat"}` (at most 1,000), `point` the key of its symbol's point, left out for a contact.
  The device holds the same values itself: the record says what the part has, so that a typed value can be told from it.
- A channel's `plc_variable` (left out when none) is its name in the PLC program.
- A channel has its own `signal` when it is not its group's, `not_used` when it is stated so, a `range`
  (`{"min", "max", "unit"}`, each part and the whole left out when not said; a `unit` is a word, `"bar"`, or
  `{"custom": "<name>"}`) and `safety` (`"safety"` or `"standard"`, left out when it is its slot's).
- A `backplane_current_drawn` of 0 is a slot that draws nothing; left out, it is not known. A slot's heat loss is its datasheet's
  `heat_loss`.

### Wires, routes and cables

- A wire's `number` has a `kind`: `fixed` (typed by a person), `{"auto_from": "24V"}` (written from that potential's
  sequence), or left out (written from the plain sequence).
- A wire's `busbar` (left out when none) is the busbar device it is a run of: no wire number, not a wire to cut. Its
  `length` (left out when not given) is its run length in metres, which a volt drop uses.
- A wire's `rating` (left out while empty) holds its own `basis` (`datasheet`, `table`, `manual`), `manual` current (A)
  and `bundling` (`{"factor": 0.8}` or `{"circuits": 3}`). A cable's holds its `basis`, `manual`, `method`, `ambient` (°C),
  `grouped`, `voltage`, `system` (`ac1`, `ac3`, `dc`) and `vd_limit` (%). One of the other kind's is a read error.
- `protected_by` (left out when none), on a wire or a cable, is `{"device": "<id>", "fuse": …}`: `fuse` is left out for the
  device itself, `{"output": 3}` for a fuse of a bank, or `{"terminal": "<id>"}` for a fuse terminal of a strip, by its
  item's own id, so that it stays the same terminal when it is numbered again.
- A route's `potential` (left out when none) is chosen for a line with a free end and kept until the wire it becomes takes
  it. Its `label_at` (left out for the automatic places) lists where its wire labels sit, in millimetres along it from
  its first point: the number is shown at each of them. Its `label_form` is `above` or
  `inline`, left out where it follows its wire type and the project. Its `length_at` (left out for the automatic place) is where the
  length of its cable, drawn as text, sits, measured the same way.
- The project's `display` holds `wiring.label_box`: `yes` for a box round every inline number, left out when off.
- A wire type's `look` (left out while blank) has `line_colour`, `line_type`, `line_weight`, `label_rule` and `label_form`
  (`project`, `above` or `inline`), each left out when not set. `rated_voltage` is as a cable type's, and `amps_are` is
  `continuous` or `peak`.
- A wire type's `sizes` (left out while empty) are its sizes, each once and thinnest first: `{"size", "colours", "amps",
  "resistance", "outside_diameter", "weight", "copper", "datasheet", "ferrule"}`, in amperes, Ω/km at 20 °C, mm and kg/km, each but the size left out
  when not given. `colours` is a list of `{"colours", "manufacturer_part_no",
  "supplier_part_no"}`, the supplier being the type's `supplier`. A `datasheet` is of that size alone; left out, it is the type's. `14 AWG` and `2.5` are two sizes, and above `4/0 AWG` come `250 kcmil` to `2000 kcmil`. A size
  twice, or out of order, is a read error.
- A **core offer** (a cable's `offer`, a cable type's `cores`) is `{"counted": {n, earth, size}}` (`earth`
  is `with` or `without`, left out when unsaid; `size` left out when none), `{"grouped": {groups, per_group, size}}`,
  `{"by_size": [{n, per_group, earth, size}]}` (a cable type's cores of more than one size, two parts or more: `per_group` is 2 for pairs and
  3 for triples, left out for cores alone) or `{"listed": [labels]}`. A core has an `id` of its own in the cable (two cores of one cable with one id is a read error). It has its own `size` and its `group` (from 1), each left out when none, and a `purpose`
  (`in_use`, `spare` or `drain`). A core on a wire has the `line` it runs along, a route's id, left out when it has none; the route
  has to be there, and a core that is on no wire has no `line` (a read error).
- A device's or cable's `properties` hold only how its texts are shown (`text.…`), such as how far they stand off one of its symbols
  (`text.<symbol id>.offset`, millimetres), and a device's own values of the
  defaults registry. A key that nothing reads opens the project read only, naming the key and what holds it.
- A cable's `from_end` (left out when none) is the device at its From end; every other core's end is placed by what it
  lands on. `ends` is `{"from"|"to": {"gland", "shield_inside", "shield_earthed", "location", "function", "port"}}`, each left out while empty: a
  `port` is the network port the end is at, `{"device": "<device id>", "port": "X1 P1"}`; a
  `gland` is `{"type": "<gland type id>"}` for one picked or `"none"`, left out when ECAD chooses it; `shield_earthed` says
  which of its shields are earthed at that end (`none`, `overall`, `pairs`, `overall+pairs`), left out while nobody said.
- A cable slash's representation has the `form` `{"slash": {"cores": ["<core id>"]}}`, the cores it shows; one that is not a
  core of its cable is a read error.
- A cable reference's representation has the `form` `{"cable_end": {"direction": "to"}}` (`to` or `from`), with `link`, the ID of the
  representation it is linked to, left out while there is none. A `continuation` aid has the same `direction`, left out where nobody chose one,
  and a `link`: the ID of the aid it is joined with. Two are joined while each names the other; one whose other end is gone waits. A linked aid is not joined by its `name`.
- What a reference is for (`TO PSU`) is the `description` of its representation (one line, 1 to 40 characters, left out when none), of an arrow and
  of a cable's end alike. No other representation has one: a device's symbol says its device's.
- A cable's `form` (`slash` or `text`, left out when it follows the
  project's) is how it is drawn.
- A style record has `kind`, `custom` for the values typed for one cable, wire or cable end (left out for a type on the
  lists): it has no name, is in the project's styles only, and is deleted when nothing uses it.
- A **title block** is the `title_block` of a frame style (the style catalogue `frame`), in millimetres from its bottom-left corner: `size`, and
  `items` in the order they are drawn: `line`, `shape`, `text`, `field`, `rev_table` and `logo`. What it says beyond that is left out when it is
  not used:
  - `columns` from the left and `rows` from the bottom, each `{"from", "size", "least"}`: `from` is where it starts in the block as drawn, 0 for the
    first. `size` is where its width or height comes from: left out, as drawn; `rest`, what the others leave of the frame's width, or of the block's
    height; a size in Settings, `top_row` and `middle_row` for a row, `drawing_column`, `project_column` and `rev_box` for a column.
    Below `least` the `rest` column is left out, with what is wholly in it, and the others share the width.
  - `narrow`, `{"below", "block"}`: another arrangement, with a size, columns, rows and items of its own, for a frame narrower than `below`. It has no
    `narrow` itself.
  - On a text or a field, `draw` has a height `size` or a text `style` (`value`, `caption`, `title`, `drawing_number`, `page_number` or `revision`),
    never both, and `lines`, the most lines it takes (2 to 4).
  - `own_caption` on a field, in place of a `label`: the field's own name, in the language of the drawings.
  - `rows` of a `rev_table` is a number, or `"settings"`.

  A frame with no title block takes that of the frame `sheet`, and where the project has none for that either, the nearest layer's.
  A library has a title block in `title_blocks/<key>.toml`, in the same words, with `format`, `key`, `name` and `frame`, the frame it is for, over
  them ([`house.toml`](../../library/base/title_blocks/house.toml)).
- A style record that came from a library has an `origin`: `{"library": "<id>", "key": "<its key there>", "hash": "<SHA-256>"}`. The hash is that of
  the record as it was taken, as canonical JSON and without its origin; a record whose hash is another one now was edited in the project. A
  ready-made report that was changed has one too, with the hash of the report as its library has it.
- A terminal type (the style catalogue `terminal_type`, in the project's styles only) has `short_name`, `code`, `symbol` (the `library` and
  `definition` of the whole terminal), `levels` (their names, of one deck), `decks`, `bridged` (the levels joined inside, `[[1, 3]]`), `breaks`,
  `pe_level`, `order`, `rated_current` (A), `rated_voltage` (V) and `wire_sizes` (what a clamp takes, `"0.14-4, 26-12 AWG"`), each left out when
  nothing is said. What a terminal is comes from this record, whichever library it is from. The project has one of each type that a strip or its strip parts name; it
  comes and goes in the step that changes them, and one edited in the project stays.
- A gland type (the style catalogue `gland`) has `size`, `diameter_from` and `diameter_to` (mm), `for_shielded`,
  `for_armoured` and `part`, each left out when not set. A cable type has `armoured`.
- A cable type may have `rated_voltage` (`{"to_earth": 300.0, "between": 500.0}`; `to_earth` left out when its datasheet gives
  one voltage), `sheath` and `approval` (texts of up to 64 characters), each left out when not set.

### Symbols and what is drawn

- A symbol representation's `texts` (left out while empty) says where its tag, its rating, its reference and its connection point
  labels go and which are hidden: `{"tag": {"place": …, "shown": false}, "rating": {…}, "reference": {…}, "labels": {"<point key>": {…}}}`. A `place`
  is `{"anchor": "n"}` (one of `n`, `ne`, `e`, `se`, `s`, `sw`, `w`, `nw`: a side of the symbol, or of the point for a label,
  before the symbol is turned) or `{"at": {"x": …, "y": …}, "justify": "lt"}` (a point in the symbol's own frame; `lt`, `ct`,
  `rt`, `lm`, `cm`, `rm`, `lb`, `cb`, `rb`). `rotation` is `90` for a text turned to read upwards on the page, whatever the
  symbol's turn. A label is keyed by its point's key in the symbol definition (`A1`, `.edge.n`). `place` is left out at the
  default place, `shown` while true and `rotation` when 0. Only a symbol has `texts`.
- A fuse terminal prints its block's rating (`6.3A T`) at the `rating` place, a motor or an indicator its rating line; other
  symbols draw none. A contact prints the place of its coil (`100/C2`) at the `reference` place.
- A representation's `role` may be `additional`: the device's main symbol drawn again elsewhere. Its `connection_points`
  name the device's points it shows; a label the device has is the same point. `cable-mark` is a mark drawn on a cable's
  cores (a twist, a screen): a symbol of the cable whose definition has no connection points, so it never touches a net.
- A representation's `locked` is `true` for a symbol locked in place, and left out otherwise. Moving, aligning and copying in rows
  leave such a symbol where it is; it is wired and edited as any other.
- A representation's `draws` says what one placed symbol draws of a symbol that draws itself: `{"count": 5, "contacts": [1, 3]}`, the number of
  repeats and the ready contacts drawn there, counted from 1. Each is left out while it is as the symbol starts, and `draws` with them. The positions a
  contact is closed in are its device's: `behaviour` `{"main": {"closed_in": {"1": [0, 2]}}}`, by contact, counted from 1, the positions from 0,
  for the contacts that differ from the symbol. The finished picture is worked out from these and is never in the file.
- A revision cloud is the aid `{"cloud": n}`, `n` the row of the revision table it marks, counted from 1 (the next row while
  that revision is not in the table yet). Its representation has the role `cloud` and one closed outline.
- A location box's `label` (left out for the default, inside the top-left corner and upright) is
  `{"anchor": "e", "outside": true, "rotation": 90}`: the side or corner of the box the label sits at, `outside` where it stands
  outside the box there (left out: inside it), and its turn (left out: upright).
- A location box's `shows` is what its label shows of its location and its function: `tag`, `description` or `both`. Left
  out, it is as the project's `tags.box_shows` says. A box with neither `location` nor `function` says neither yet.
- A device's outline is the aid `{"outline": {"device": id}}`, with a `label` as a location box's. Its representation has the
  role `outline`, the aid as its subject, and one closed outline. The device may be gone.
- A PLC node's overview on a drawn page is the aid `{"overview": {"node": id}}`. Its representation has the role `overview`,
  the aid as its subject, and one point: the top left corner of its first slot. The slots shown are read from the node, and none is stored with
  it. It has no connection points. The node may be gone.
- What is on a single-line page is the aid `{"single_line": …}`, one of five. Its representation has the role `single-line`, the aid as
  its subject, one item and no connection points. Nothing of it is a wire.
  - `{"symbol": {"device": id}}`: a device's symbol. The item is a symbol.
  - `{"line": {"ends": […, …], "cable": id, "conductors": {"lines": 3, "neutral": true, "earth": true}}}`: a feed, with a line or polyline
    as its item. An end is `{"symbol": {"symbol": id, "point": key}}` or `{"busbar": {"busbar": id, "along": mm}}`, naming the aid it is
    on; the feed is drawn to where that is now. Left out: `cable` where it stands for none, `conductors` where none were picked, and
    `neutral` and `earth` where there is none. `lines` is 1 to 3.
  - `{"busbar": {"name": "…", "rated_current": A, "supply": …}}`: a busbar, each left out while empty, the supply written as a potential's.
    The item is a line.
  - `{"supply": {"name": "…"}}`: the incoming supply, with its name if it has one. Its voltage is the setting `wiring.incoming_supply`. The
    item is a symbol.
  - `{"way": {"name": "…", "power": W, "current": A, "spare": true}}`: what a feeder goes to where no device stands for it, each left out
    while empty or false. The item is a symbol.
- A definition's text slot `text` may be `contact_label.1`, `.2` or `.3` (a contact table row's labels: a change-over's
  common, NC side and NO side) or `contact_place` (where that contact is drawn). A reference arrow's symbol has `wire_number`
  (its wire's number), `reference_place` (where its other end is) and `description`. Its `defaults.family` (left out when none)
  is `contacts`, `actuators`, `protection`, `supplies`, `sensors`, `signals`, `terminals`, `connectors`, `references`, `plc`
  or `other`.
- A definition's `behaviour` (left out while it says nothing) is what the device it draws does in a circuit: `{"main": <function>,
  "further": {"<key>": <function>}}`. A function is `{"kind", "points", "channels", "joins", "ways", "figures"}`, each left out while empty.
  - `kind` is `passthrough`, `disconnect`, `breaker`, `fuse`, `overload_relay`, `residual_current_device`, `button`, `switch`, `selector`,
    `sensor`, `switched_sensor`, `transmitter`, `relay`, `latching_relay`, `pulse_relay`, `timer`, `safety_relay`, `power_supply`, `lamp`,
    `motor`, `load`, `drive`, `shunt_release` or `undervoltage_release`. Left out, nobody has said it.
  - `points` is `{"<use>": ["<point key>"]}`; `use` is `coil`, `set`, `reset`, `supply`, `input`, `output`, `feedback`, `points`, `enable`,
    `speed_signal`, `direction` or `safe_stop`. `channels` and `joins` are lists of such lists.
  - `ways` are its contacts and poles: `{"pole": "no", "points": ["13", "14"], "power", "moves", "closed_in"}`. A change-over names the
    common, the closed side and the open side. `power` is `true` on a main pole; `moves` is left out at `with_device`, else `never`, `on_trip`
    or `after_its_time`; `closed_in` are the positions of a selector it is closed in, from 0.
  - `figures` are `voltage`, `gives`, `amps`, `watts`, `rated_amps`, `dial_amps`, `curve`, `positions`, `position_names`, `rest`, `springs`, `timing`, `time_ms`, `resets`,
    `signal`, `range`, `speed_percent`, `up_ms` and `down_ms`, each left out while it is not said. One that the definition's own
    `device_type` has a field for is refused here. `springs` is how a selector goes back by itself: `[{"from": 2, "to": 1}]`, or `"all_stay"`
    where it stays in every position. Left out, nobody has said it.
- A device's `behaviour`, and a part line's, is the same with `kind` and `figures` alone.
- A definition's graphic is its shape. One that is not drawn in some states is `{"graphic": <shape>, "hidden_in": ["<state key>"]}`.
- A definition that draws itself has `smart`: `{"repeat": {"direction", "spacing", "allowed", "count", "numbers"}, "contacts": {"at", "spacing",
  "worked_by"}}`, each of the two left out where it has none. `direction` is `across` (left out) or `down`; `allowed` is `{"fewest": 1, "most": 12}` or a
  list; `numbers` is `count_on` (left out), `by_tens`, `behind` or `alike`; `worked_by` is `nothing` (left out), `push` or `turn`. Its `graphics` and
  `connection_points` are then **what was drawn once**: a graphic is `{"graphic": <shape>, "more": "repeats"}` where it does something when there are
  more, and a connection point has `more` too (`repeats`, `between`, `stretches`, `end`). The finished picture is never written, and the content hash is
  without it. Its ready contacts are the `ways` of its `behaviour` with the points `c1-1` and `c1-2`, `c2-1` and `c2-2`. In repeat n of it, point `2` has
  the key `2-n`, and no point may have such a key typed.
- A definition's `panel` (left out while it says nothing) is how its device stands on a panel: `{"size": {"width", "height", "depth"}, "shape", "mounting",
  "rail_at", "cut_out", "behind", "seats": {"<point key>": {"edge", "row", "place"}}}`, each left out while it is not said, as in a device's `datasheet` and a
  connection point's `seat`. A device's own values come first. A place is given to a point of the definition alone, and no two have one place.
- A definition's `drawn_for` is `single_line` or `panel`, and left out for a schematic. A `single_line` one stands on single-line pages alone.
- `position_names` of a switch say how many positions it has, so `positions` is never beside them. `rest` is the one it rests in, from 0; left out, the
  lowest it stays in.
- A definition's `states` (left out while empty) are `{"list": [{"key", "name", "when", "function"}], "only_in": [{"states", "graphic"}]}`. `when` is
  `worked`, `tripped` or `{"position": 1}`; `function` is the key of a further function, left out for the main one. Two states of one
  function that can hold at once are refused. `only_in` is what is drawn in those states alone.
- A polyline's `bulges` (left out while every segment is straight) are `{"<n>": <bulge>}`: the arc of the segment starting at
  vertex n (the closing segment of a closed polyline starts at the last vertex). A bulge is the tangent of a quarter of
  the arc's sweep, positive anticlockwise, finite and not 0. A revision cloud is a closed polyline whose every segment
  bulges.
- An item's `fill` (left out when none; only a closed polyline or a circle has one) is `{"pattern": …, "color": …}`: the
  pattern `"solid"`, `{"lines": {"spacing": 2.5}}` (45°) or `{"dots": {"spacing": 2.5}}`, the spacing in mm on the page,
  0.1 or more.
- An item's `order` (a whole number, left out at 0) is its place from back to front on its page. At 0 an item is drawn in
  the order it was made and its fill lies under the whole drawing; above 0 it is in front and its fill covers what is
  behind it; below 0 it is behind.

### Panel layout

- An **enclosure**'s `room` (left out until typed) is the length from the front of its plate to its shut door, in mm. Its `ip_rating` (left out until
  typed) is its degree of protection, `IP65`.
- A **trunking run**'s `type` is `slotted`, `closed`, `tray` or `{"custom": "<name>"}`, a name of at most 64 characters.
- An **enclosure**'s `heat` (left out until typed) holds the `installation`, the `ambient` and `inside_limit`
  temperatures, the heat `transfer` (a `heattransfer` style or typed W/K), the `heater` minimums and the
  `other_loads`: a list of a `heat_loss` in W and, when said, `what` it is (up to 80 characters), left out when empty.
- An enclosure's, a footprint's and a panel item's **`in_3d`** (each left out while there is none) is what 3D last said of it,
  beside ECAD's own values ([why](../design/panel-from-3d.md)). `panelfrom3d` writes them; `paneldetach` and `panelfollow` change an enclosure's `link`. All lengths are in mm.
  - An enclosure's is `{"link", "taken", "size", "room", "plate", "door", "left_out"}`: `link` is `follows` (left out) or `detached`,
    `taken` the fingerprint of the drawing last taken, `size` the outer size, `room` the length from the front of the plate to the shut door (left out when 3D could not measure it), `plate` and `door` (left out when it has none)
    `{"size": {"width", "height"}, "view": "<hash>"}`, and `left_out` (left out while empty) a list of `{"name", "why"}`. `why` is
    `no_device`, `off_face`, `behind_door`, `used_twice`, `not_in_project`,
    `other_enclosure`, `too_heavy` or `unknown_profile`.
  - A footprint's is `{"face", "at", "turn", "part_no", "shape"}`: `turn` is left out while upright, `part_no` while unknown, and
    `shape` for a stand-in box, whose size is made up. `shape` is `{"size", "front", "picture", "from_left"}`: `front` is how far it stands out from the face, and `picture` is
    `{"view": "<hash>", "fits": {"width", "height"}}`, the part view and the size of the footprint it was made for. `from_left` (left out while there is
    none) is the same of its outline from the cabinet's left: there `fits` is its whole depth by its height as it stands.
  - A panel item's is of the item's own kind: `{"rail": {"face", "from", "axis", "length", "profile", "part_no"}}`,
    `{"trunking": {"face", "from", "axis", "length", "width", "depth", "type", "part_no"}}`,
    `{"cut_out": {"face", "at", "shape"}}` or `{"fitted_plate": {"face", "at", "size", "part_no"}}`, `part_no` left out while unknown. A dimension and a busbar have none.
- A **`panel_layout` page** names its `enclosure` and `scale` (`1:4`; a page type's `scale` is what its new pages take). An
  enclosure has one overview page and any number of others. A footprint is a representation of the form `Footprint` (face,
  centre, quarter turn, rail, or the fitted `plate` it stands on when it is on no rail) with the role `footprint`.
- A `face` is one of twelve words: `plate`, and `door`, `left`, `right`, `top` and `bottom` each with `-outside` or `-inside`, and
  `back-outside`. Left and right are the enclosure's as seen from its front. A position is from the bottom-left corner of the face as one sees it.
- The page's `view` (left out for an overview of the plate and the outside of the door) has, each left out at its default, `shows`, `cable_entry` (`shown` or `hidden`: whether it prints the list of cables entering the enclosure),
  `device_detail` (`automatic`, `on` or `off`: how much of a device's picture is drawn; `automatic` draws its lines down to 1:5) and
  `holes_from` (`bottom-left`, `bottom-right`, `top-left` or `top-right`: the corner the holes are dimensioned from while the page shows one whole face; left out when they are not. The page of a fitted plate always has it).
  `shows` is `{"whole": {"views": ["plate", "right-outside"], "overview": true}}`, views in their fixed order, each a face or `depth-left` or `depth-right` (the cabinet cut open from that side), of which one page of an enclosure is
  the `overview`, or `{"part": {"face": "plate", "crop": …}}`, with `crop` one of `{"rail": "<id>"}`, `{"rails": {"first": "<id>", "last": "<id>"}}` or
  `{"rect": {"lo": {"x", "y"}, "hi": {"x", "y"}}}`, or `{"plate": "<id>"}`, the drilling drawing of that fitted plate by itself. A crop shows one face; a rectangle's low corner is below and left of its
  high one. A part is never the overview. A `rails` crop is the band of the face across its whole width holding two different rails and what lies between
  them, from halfway to the next rail above to halfway to the next rail below (or the face's edge), worked out from the
  rails where they are.
- The page's `panel_labels` (left out while a new page's) is `{tag, bom_ref, own}`: for tags and for BOM items a look
  (`inline`, `leader`, `balloon`) or `null`, and `own`, a list of `{of, shows, label}`, each label once: one that was
  dragged, looks different or was removed.
- The page's `panel_looks` (left out while empty) is how its trunking runs and cut-outs look where that differs, by item id: `{fill, order}`.
  `fill` is `none` or `{"own": {"pattern", "color"}}` with an item's fill inside, and is left out while the thing is drawn as it is by itself (a
  run hatched, a cut-out empty); `order` is its place from back to front, left out at 0.
- A **panel item** has a `note` (one line, left out when none); a dimension's is printed in place of the length it measures. A `busbar` is
  `{"device": "<device id>", "rail": "<id>", "ends": {"between": {"from": "<device id>", "to": "<device id>"}}, "edge": "bottom"}`: where that busbar
  device lies, across devices side by side on one rail. `ends` is left out while Auto (from the first to the last device on the rail that the
  busbar's runs join), and `edge` at `top`. A device has one such place at most, and then no footprint. Its length is read from the
  footprints, never stored, and it is not drawn while an end is off the rail.
- A panel item of the kind `fitted_plate` is `{"use", "at", "size": {"width", "height"}, "part": <part line>}`: `use` is `gland`, `connector` or
  `mounting`, `at` its centre, and `part` left out while blank. A rail, a trunking run, a cut-out or a footprint that stands on one names it in `plate` (its id, left out when none), one of
  the same enclosure and face.
- An **underlay** is a DXF shown on a page as its background: `{"page", "source", "dxf", "at": [x, y], "scale"}`. `dxf` names its bytes in
  `assets`, `at` is where the bottom-left corner of what the DXF holds sits on the page in mm, and `scale` is paper mm per mm of the DXF, from 0.01 to 100. `source` is
  the path it was read from, as text: relative to the project's folder when under it, else as given; left out when it was placed from data. A page
  has at most one. It names no device and no enclosure.
- An **image** is `{"name", "hash", "media", "px": [width, height], "bytes", "before"}`: `hash` names its picture in
  `assets`, `media` is `image/png` or `image/jpeg`, `px` and `bytes` are the kept picture's, and `before`
  (`{"media", "px", "bytes"}`, left out when the file was kept as it came) is what the file was. Two images of one picture
  name one asset. A device's `images` (left out while empty) lists the images linked to it, each once, at most 50.
- A **placed image** is an image on a page: `{"image", "page", "at": [x, y], "size": [width, height], "turn", "layer"}`,
  in paper mm. `at` is its middle, `size` is before the turn, and `turn` (quarter turns anticlockwise) is left out while
  upright. Its image, page and layer must exist.
- An **attachment** is a file kept in the project that is no picture: `{"name", "kind", "hash", "bytes"}`. `kind` is `test` (a test of the
  simulation) or `simulation_setup` (the setup its tests share), `hash` names the file in `assets` and `bytes` is its size. The file is JSON in the format `ecad-tests/1`,
  with the one test in it, or with the setup and no test. `name` (1 to 200 characters) is the test's name: inside the file it is blank.
  No two tests share a name, in any case of letters, and there is one `simulation_setup` at most.

## Canonical JSON

The canonical form is RFC 8785, the JSON Canonicalization Scheme (`ecad-file/src/canonical.rs`). It is the input to a
definition's content hash, which libraries share, so that hash does not depend on how a project file is written.

1. **Objects:** keys sorted by their UTF-16 code units; no whitespace anywhere.
2. **Strings:** `"` → `\"`, `\` → `\\`, U+0008 → `\b`, U+0009 → `\t`, U+000A → `\n`, U+000C → `\f`, U+000D →
   `\r`, other characters below U+0020 → `\u00xx` (lower-case hex); everything else as literal UTF-8. `/` is not
   escaped.
3. **Numbers:** every number is an IEEE 754 double, written as ECMAScript `Number.prototype.toString` writes
   it: the shortest digits that round-trip; plain notation for 10⁻⁶ ≤ |x| < 10²¹, exponent notation otherwise
   (`1e-7`, `1e+21`); `-0` as `0`; integers without a fraction (`25`, not `25.0`).
4. NaN and ±∞ have no canonical form. Neither has an integer a double cannot hold exactly (above 2^53 − 1).
5. `true`, `false` and `null` as literals. Arrays keep their order.

Examples: `0.1` → `0.1`, `1e-7` → `1e-7`, `1e21` → `1e+21`, `-0.0` → `0`, `100.0` → `100`, `12.5` → `12.5`.

## Hashes

All hashes are SHA-256 with a domain-separation prefix (`ecad-file/src/chain.rs`, `schema.rs`).

| Hash | Formula |
| --- | --- |
| Project chain seed | `SHA-256("ecad-chain/1\0" ‖ "project" ‖ "\0" ‖ project ID as 16 big-endian bytes)` |
| Branch seed `C(0)` (a branch other than `main`) | `SHA-256("ecad-chain/2 branch " ‖ project ID ‖ branch ID ‖ C_parent(fork_point))`, the IDs as big-endian bytes |
| Transaction `C(seq)` | `SHA-256("ecad-tx/2\0" ‖ C(seq − 1) ‖ transaction record)` |
| Definition content hash | `SHA-256("ecad-definition/1\0" ‖ canonical(definition record with origin cleared))` |
| Chunk | `SHA-256("ecad-chunk/1\0" ‖ uncompressed body)` |
| Asset | `SHA-256(bytes)` |
| `main`'s branch ID | first 16 bytes of `SHA-256("ecad-branch/main\0" ‖ project ID as 16 big-endian bytes)` |

### The chain

```
C(0)  = seed                    (main: the project seed; another branch: its branch seed)
C(k)  = SHA-256("ecad-tx/2\0" ‖ C(k−1) as 32 bytes ‖ record k)
```

- `record k` is the bytes of the **whole record as stored**, in the compact form and not compressed. The value before it goes into the hash and is
  not in the record.
- The seed depends only on the project ID (and, for a branch, its ID and its fork point): not on the codec, the
  writer or the time.
- **What the chain detects:** a changed, missing, duplicated or reordered transaction within the history; a record
  from another project; two copies whose histories diverge after a shared prefix.
- **What it does not do:** it is unkeyed, so it does not resist deliberate rewriting; and it cannot detect
  truncation at a record boundary, because a valid prefix of a history is itself a valid history. The branch
  head check covers the latter inside a file.

### Definition content hash

An embedded symbol definition from a library records the hash of its content in its `origin`. The hash is over the
definition record with `origin` cleared, because the origin records the hash itself. A content hash is computed,
never trusted: on reading, `EmbedDefinition` and `RemoveDefinition` with an origin are refused when the recorded
hash does not match the content (`ContentHash`).

## Limits

A reader refuses these before allocating or looping for them.

| Value | Limit |
| --- | --- |
| A string in a record | 1 MiB (`MAX_STRING`) |
| Elements in one array (ops per transaction, vertices per polyline…) | 1,000,000 (`MAX_ARRAY`) |
| Entries in one object (properties per object…) | 100,000 (`MAX_OBJECT`) |
| Nesting of arrays and objects | 32 deep (`MAX_DEPTH`) |
| `seq`, `time_ms` and integer op fields | at most 2^53 − 1 |
| A decompressed body, an asset's too | 64 MiB |
| Text that names and IDs stand for in one step or chunk | 64 MiB |
| A name written once | 60 bytes; longer ones are text |
| A block of steps | 64 steps, 4 MiB unpacked; its lengths are checked against its bytes |
| `meta.cache.every` | 16 to 1,000,000 transactions (a writer refuses others too) |
| A version name | 4,096 bytes |
| An asset's media type | 255 bytes |
| Buckets per model kind | 2^20 |
| A snapshot's recorded stacks | at most `stack_cap` entries each; entries below only with a cap; no more entries in all than transactions up to the snapshot |
| A sequence number | arithmetic on it is checked: nothing follows a row at 2^64 − 1 |

## Opening

Open reads only what it needs:

1. `meta`, checked: `format` must be `ecad-project`, `container_version` 2, `codec` `bin/1`, and a
   `schema_version` this build's. A failure here refuses the file.
2. The active branch's `branches` row, its list of names, and its head transaction (it must be the last row, with the head's
   chain value).
3. The branch's latest snapshot at or before its head: the whole chunk set, each chunk checked against its hash.
4. The transactions after the snapshot, each checked against its chain value and replayed with every check.

It never reads other branches (beyond the ancestry it needs), older versions, transactions before the snapshot,
or assets other than the DXFs of the underlays shown and of the loaded transactions: no picture and no part view is read. Older transactions are read on demand: when undo or redo reaches past the snapshot (the tops of both
stacks are read at once, so labels never wait), or when an earlier state is asked for (the nearest snapshot, then
the rows after it). Open time therefore follows the active branch's tail, not the file's size, the number of
branches or the history's length.

- **A branch with no snapshot of its own** opens from its parent's state at the fork point (the nearest snapshot
  at or before it, plus the rows after, up the ancestry), with empty undo and redo stacks: undo is per branch. A
  branch's first write makes an automatic snapshot.
- **Switching branch** writes the shown branch first, loads the other branch as opening does, and writes
  `meta.active`. A read-only file switches and writes nothing; with changes the file does not have it does not switch.
- **What is read is checked in every build, at every open:** each chunk against its hash, each record by its types, and the whole state of the
  snapshot against every invariant. What breaks one is [damage](#damage-and-verify). A value that reads and cannot be used is a row in Checks
  (`value-unread`).
- **After a crash**, redb's quick-repair is on for every write transaction, so reopening is fast.

## Saving

The file is written by the program itself, shortly after a change ([Saving](../design/saving.md)). A write puts in,
in **one redb write transaction**, committed before it counts as saved:

- the pending transactions of the active branch, and the assets they name that the file does not hold yet (a write
  whose asset was never kept is refused);
- for each `NameVersion` in them, a `versions` row with its snapshot (the row's kind is the kind of the point the
  op names; a revision's row carries the revision record as `release`), built at the version's point by undoing
  the later transactions on the live document;
- the removal of any version an `UnnameVersion` names;
- the merge index row of a merge (and its removal with the write of its undo);
- an automatic snapshot when the head is at least `cache.every` transactions past the latest snapshot;
- with a snapshot, the [packing](#blocks-of-steps) of the steps up to it that are rows of their own;
- the branch's list of names, when a step brings a new one;
- the branch head, `meta.writer`, and `meta.cache` when it changed.

After a crash, all of it is in the file or none. A write adds only new steps, chunks and assets not already
stored; it never changes a stored step or chunk, and never compacts. It reads stored steps only to pack them, and those are
the ones since the snapshot before. Its cost follows what is written, not the file's size.

Before writing, the disk binding checks that the file at the path is still the one opened (its identity: device
and inode on Unix, volume serial number and file index on Windows). On Windows it reads the identity through a
handle opened for attributes only, so the malware scanner does not re-read the whole file on every write.

**Save As** (and a new project's file) writes a temporary file beside the target: a copy of the current file's
rows, then the pending transactions. It compacts it (`Database::compact()`, which returns free pages and leaves out
garbage chunks), flushes it once, renames it over the target and flushes the folder; the previous file's lock is released only
after that. Nothing compacts on a write or on close.

### Merges

- A merge into a branch is a merge transaction on the target (above) plus one `versions` row of kind `merge`.
  The History graph and the merge's common ancestor are read from these rows, never from the log.
- A merge written with **Close branch** sets the source's `status` to `merged` and `merged` to `{into, seq}` in the
  same write transaction; the write of its undo sets it back to `open`. A merge with nothing to merge may close the
  source at once, in a write of its own, as other branch actions do.

## Locking

One writer at a time. Open takes the writer lock, `<file>.lock` beside the project file, and redb's own lock.
If another session holds the lock, the file opens read-only and reads the last committed state. A lock left by a session
that crashed is reclaimed.
The redb handle runs in single-writer mode.

## Damage and Verify

redb's crash safety does not replace ECAD's checks: every transaction is checked against its chain value on
replay, every chunk against its hash on load, every head against its log, and the drawing opened against the model's
own rules (every reference leads somewhere, every value is within its bounds).

**Damage found while opening** (a failed hash, chain or replay check, a drawing that breaks the model's rules, a head
that is not the last row, a missing chunk, an underlay's asset that is gone or does not match its hash, a page that would
stop the next save) opens the project **read-only
at the newest state that can be proved** (`ecad_file::Project::open_sound`). The file is kept as it is.

1. Every row that reads is copied into a database in memory, table by table: from the front to the first place that does
   not read, from the back to the last one, then from the middle of what is missing, a bounded number of times. After each
   failure the file is opened again, for reading only. A row is kept only if it is sound by itself: a block of steps by its
   chain values, a step by itself by its record and by the chain value of the row before it when that is there, a chunk and an
   asset by their hashes, the other rows by decoding.
2. A lost row of `main` is made again from its last transaction; how far `main` went is then not known. A lost list of names is
   made again from the steps, up to the first one missing. The `cache` is not used.
3. The branch of `meta.active` is loaded from that copy: the newest snapshot whose chunks are whole and whose point is the
   chain value of its step (or, that row being lost, of the recorded head or of the step after it, whose own chain value starts from it), then the rows after it.
   Older snapshots follow, then the branch's start. When only the rows under the snapshot are lost, the state is
   shown without undo. `main` and then the other open branches are tried only when that branch gives nothing.
4. The report says the time of the last change shown, how many are missing (or that it is not known), the branch
   that was lost, the pages of underlays that lost their kept drawing, the names of images that lost their bytes, and how many part
   views are lost.

**A page that would stop the next save** is looked for at every open of a file that opens as it is (`Store::unwritable`).
A save is tried on the file with every write kept in memory (`ecad_store`'s `Database::open_dry`): `meta` and `branches` rows
written over, a transaction and a version added on each branch, the steps that a next packing takes read, and the commit. Then the keys and lengths of `assets`,
`versions` and `chunks` are read, of a row that has pages of its own only the first page, since a new row may go
beside any of them.

The damaged file is let go of before the project is shown; undo, branches and Save As read the copy. A file that was not
closed cleanly and is damaged too is repaired by the engine in memory only.

**Save As** copies the rows up to the verified head, drops automatic snapshots with a part lost, makes the parts of named
versions and revisions again from the rows, and runs Verify on the new file before it takes its name. If a row before
the head is lost, or Verify finds anything, the new file holds what is shown as one step, without the history.

**Damage found beside the open project.** Opening reads the latest snapshot and the rows after it, so the rows before
it are taken on trust. Once the project is shown they are read in the background (`ecad_file::project::HistoryCheck`):
each against its chain value, applied from the first, and the objects they give compared with the snapshot's. A
difference or an unreadable row makes the project read-only, and the file is kept as it is. **Save As** then reads the file
again as above, and copies it when that gives the state shown and Verify finds nothing in the new file. Otherwise it writes
what is shown as a file of one step, with the images and part views that read: history, branches and named versions are left out, because
with them the new file would be damaged too. Indexes, nets, tag numbers and undo stacks are not compared here: they are worked out by the
program, so a difference is a fault of the program and not of the file. Only Verify compares them.

**Damage below the records** (a damaged redb page) can make redb panic on an ordinary read; redb does not promise
to survive damaged input. Every call into redb runs under a guard (`ecad_store::guard`) that catches the panic,
reports it as `StoreError::Halted` ("the file is damaged and cannot be read: the storage engine stopped at a damaged
page (redb: …, at …)") and halts that handle: nothing more is read or written through it. While opening, the rows
that still read are gathered as above; a file of which no state can be proved is refused. After open (an
earlier state, undo past the snapshot, a branch switch, Verify), the read fails with that error and the session goes
on: what is shown stays, edits work in memory, and nothing more is read from or written to that file through that handle.
The project becomes read-only, and Save As goes as for damage found beside the open project.

**Verify** checks a whole file, on request only (never as part of open):

1. **Chain:** every step of every branch, packed or not, decoded and checked against the one before (a damaged block is named by its first
   and last step), the list of names of each branch against what its steps give, each head against its last
   row, each version's and merge row's chain value, and every chunk a version names present and matching its
   hash.
2. **Replay** of each branch, parents before children, from the root or from the parent's state at the fork,
   with the commit-time check per transaction, so a broken invariant names the transaction that broke it.
3. **Full check** at each stored snapshot point and at each branch's end, comparing the replayed state with the
   stored snapshot, its tag numbers and its undo stacks.

## Tests that guard the format

- **Golden fixture** (`ecad-file/tests/all/format/canonical.rs`): the record version is pinned together with the hashes
  of the fixture's last transaction and of its snapshot. The same project is kept as a file in `ecad-file/tests/golden/`.
- **Crash tests**, in the slow set: power loss (a storage backend, `ecad_store::dev::power`, built with `fault-injection`, that lands any subset of
  unsynced writes in any order, each possibly torn), torn writes, a process killed during saves, versions and
  assets, and a kill during Save As and first saves. Every acknowledged save must reopen as saved.
  `ECAD_CRASH_ROUNDS` sets the number of rounds.
- **Hostile input:** limits and damage at rest (stored values corrupted in the file image) open read-only or are
  refused, never crash.
- **What a damaged file still gives** (`ecad-file/tests/all/container/salvage.rs`): one place damaged at a time, a byte of a
  row or its whole page (a snapshot chunk, a transaction in the middle, the last one, a branch row, an asset, any page):
  no panic, the file unchanged, the state shown equal to the project's at that number of changes, and Save As giving a file
  that verifies.
- **Blocks** (`ecad-file/tests/all/container/blocks.rs`): every step reads back the same packed and by itself, from any step to
  any other; the power cut at every disk operation of a save that packs; a damaged block costs its own steps only; a damaged step is
  not packed; blocks of hostile bytes are refused.
- **The compact form** (`ecad-file/tests/all/format/compact.rs`, `container/names.rs`): every kind of value, every record of the fixture and
  the example on this page, damaged and hostile bytes; the names of two branches, and a list of names lost, damaged or exchanged. The inspector's
  `every_op` test writes every op there is and reads it from the file as JSON, Raw and Readable; an op it does not have fails it. Its
  `sizes` test adds up what a file is made of, to the byte.
- **Damaged pages** (`ecad-file/tests/all/container/damaged_pages.rs`): a corpus of damaged copies of the golden
  file, one per redb panic site seen (`ecad-file/tests/damaged/redb-panics.txt`, kept as byte patches to
  `tests/damaged/base.ecadproj`, a copy of the golden file kept as it was, since it is read below the
  records; only a new table or a new redb file format replaces it), is refused
  in words; a panic in a read after open leaves the session going. In the slow set, seeded damage (flipped bits,
  random blocks, zeroed 4 KiB, truncation) to the golden file is opened, read back and verified without a panic
  escaping; `ECAD_DAMAGE_ROUNDS` sets the rounds.

## Not in the format

- Library files. They have the same container, `meta` and `assets` with `format` `"ecad-library"`, and other tables: [the library file](../design/library-file.md#3-the-file).
- Checkpoint records (the type is reserved and refused).
- History compaction (dropping history) does not exist; engine compaction on Save As drops none.
- Reading a file from bytes in memory (`Store::from_bytes`) exists for tests; ECAD is desktop-only.
