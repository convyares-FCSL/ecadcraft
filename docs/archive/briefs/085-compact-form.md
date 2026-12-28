Historical record (2026-12-27). Not current; see [reference/file-format.md](../../reference/file-format.md).

# FIL-5: which compact form for the project file

Status: Approved 2026-12-27: the own form, in blocks of 64, no dictionary, no dependency, `prev` not stored. All four steps of "Steps to build"
are built, as [the format page](../../reference/file-format.md#the-compact-form) and [the inspector's guide](../../developer/debugger.md#what-a-file-is-made-of) say. As built, the names are a list for each
branch and not one for the file, and a snapshot chunk carries its own. Follows [EEP-0003](../plans/eep-0003-binary-encoding.md).

**In one line:** the large project's file goes from 134.7 MB to 16.8 MB. Two things do it, and neither is the choice of encoding: old
steps packed together in blocks (134.7 to 33.7), and IDs written as a session and a count (33.7 to 16.8). The encoding decides the speed.

## What was measured

The generated large project (169,986 steps, 565 snapshot chunks), through the product's own types. Every step was read back equal and
every chunk read back; JSON with short IDs was only sized. MB, and user CPU seconds, the middle of three runs, at a load of 9 to 10 on 14 cores.

- **Row by row** is as today: each step compressed alone (Zstandard 1), its chain value beside it and again inside it.
- **Dictionary** is the same with a trained dictionary of 16 KB in the file (larger ones gain 1 MB at most).
- **Blocks** is 64 steps compressed together (Zstandard 3), one chain value for each block.
- **File** is a real redb file: saves of 64 steps, each 2,048 steps then packed. In brackets, after redb's own compaction.

| Form | History: plain | row by row | dictionary | blocks | Snapshot: plain | packed | File: row by row | File: blocks | Write all | Read all | Read snapshot | One step, µs |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| a, b. JSON, today | 182.0 | **99.0** | 45.8 | 15.4 | 41.0 | 7.3 | **134.7** (125.0) | 33.7 (31.7) | 4.6 | 4.6 | 0.22 | 27 |
| c. MessagePack, with names | 124.0 | 89.2 | 43.5 | 14.0 | 28.2 | 7.3 | 134.7 (116.7) | 33.7 (31.8) | 1.7 | 0.6 | 0.11 | 10 |
| c. CBOR, with names | 110.2 | 85.9 | 42.3 | 13.5 | 23.7 | 7.0 | 134.7 (107.5) | 33.7 (31.7) | 1.6 | 1.2 | 0.19 | 9 |
| d. postcard, no names | 73.8 | 52.0 | 42.7 | 12.5 | 17.3 | 7.0 | 134.7 (70.7) | 33.7 (31.6) | 1.2 | 0.2 | 0.07 | 7 |
| JSON with short IDs | not run | not run | not run | 6.9 | not run | 2.5 | not run | 16.8 (14.7) | not timed | not timed | not timed | not timed |
| **e. Own form: names and IDs as numbers** | 45.2 | 41.8 | 23.2 | **5.7** | 8.8 | 2.1 | 67.4 (51.5) | **16.8** (11.7) | 1.3 | 0.4 | 0.07 | 8 |
| e. with IDs whole, to see what they cost | 73.2 | 60.3 | 43.2 | 13.0 | 16.6 | 6.8 | not run | not run | not timed | not timed | not timed | not timed |

- Write is encode, hash and compress; read is decompress and decode. JSON is read as the product does it, by way of a value tree and with
  its checks; the others go straight to the types, without those checks, so part of the gap is not the encoding's.
- **One save**: 27 µs a step falls to 8. A save waits 2 to 36 ms for the disk, so nobody will notice.
- The demo (170 steps, a 217 kB file): its history is 100 kB row by row, 32 kB in blocks, 15 kB in the own form.

| | A field added or removed | The inspector needs | Code | Dependency |
| --- | --- | --- | --- | --- |
| JSON | As today: an unknown name is refused by name, a missing one takes its default | Nothing new | Blocks, short IDs | None |
| MessagePack, CBOR | As JSON: the names are in every record | A reader to values, from the library | Few lines | `rmp-serde` (MIT); `ciborium` (Apache-2.0) |
| postcard | Every older step becomes unreadable. After 0.5.0: the types of every version kept for good, with a converter each | The program's own types: a file cannot be shown without the build that wrote it | 764 `skip_serializing_if` go, the tagged and untagged types change, and a list written without its length | `postcard` (MIT or Apache-2.0) |
| Own form | As JSON: the file holds each name once and records point to it | One function, from bytes to values, needing only the file | 490 lines as tried, plus tests | None |

**The hash chain** stands over all of them: it hashes the bytes of a step before compression, as now. They need not be JSON. A
definition's content hash stays over its JSON, as libraries share it.

## What was looked at besides

- **The record round each step** (25.2 MB): 5.4 is the chain value beside each row and 8.3 the same value again as `prev` in the next
  step; the rest is step IDs, names and labels. `prev` need not be stored: it is the value before, and goes into the hash from there. In
  blocks and the own form all of this takes 0.7 MB.
- **IDs as text.** The generator makes an ID by mixing a session's number with a count, and the mixing can be undone exactly. So
  an ID is written as "session 3, the next one" in a few bytes instead of 16, and read back the same. Every ID in the large project
  went that way; in the demo 6 in 100 came from elsewhere and stay whole. The generator's mixing then belongs to the format.
- **Removed objects stored whole.** By ID only, the history is 1.1 MB smaller in the own form. Not worth it: undo past what is held in
  memory walks back from the state after the step, where the object is no longer there. Undo and redo steps without their ops would
  save 1.7 MB and break the rule that replay never works anything out. Leave both.
- **The free room** (35 MB). redb doubles the file when it is full, so up to half can be empty. Of the 134.7: 9.7 is free pages, 12.4
  unfilled ends of pages, 2.2 the tree. Compaction gives back only the free pages (0.3 s of CPU) and needs every reader closed, so never in
  a save. Save As does it already. At 16.8 MB about 5 are free: leave it.

## Recommendation

**The own form (e), in blocks of 64, without a dictionary and without `prev`.** It is the smallest, reads the history about ten times
faster than today, needs no dependency, and keeps the names in the file, so after 0.5.0 it can take new fields as JSON does. postcard
reads faster still but cannot do that. MessagePack is less code, but its IDs stay whole unless each one is written with the file's session
list at hand, which is the larger part of the own form.

**The cheaper way:** JSON with short IDs in blocks gives the same 16.8 MB file for less code. The own form adds speed where the whole
history is read, as in Verify, and has 3 MB less in use.

Blocks of 256 save 0.8 MB more; 64 is chosen because a damaged block loses all its steps.

## Steps to build

1. **Blocks, and no `prev`.** New steps are rows of their own, as now. When a snapshot is made (every 2,000 steps), the rows before it are
   packed in the same write. (Estimated here at 2 to 4 ms of CPU; as built, with every step proved against its chain value and
   each block read back before the rows go, it is some tens of ms for 2,000 steps, on the writer's thread.) Everything that reads steps reads both. By itself: about 34 MB.
2. **The own form** for steps, chunks and the recovery journal, with the names and sessions in a table of the file. A step that first uses
   a name or a session carries it, so the chain covers the table and Verify can rebuild it (0.1 MB here, not in the sizes above). The
   reader is tried with damaged and hostile bytes. By itself: about 17 MB.
3. **The inspector:** Raw shows the bytes and Readable the record as JSON, for every op, with sizes before and after.
4. `file-format.md`, the golden files, `ecad-bench --part sizes`; EEP-0003 to the archive.

## Needed from the owner

1. Yes to the own form, or to the cheaper way. No dependency either way.
2. Yes to packing: a damaged place in the file can then lose up to 64 steps instead of one, and the rule that a stored step's row is never
   rewritten becomes "its content is never changed".

## Not measured

Opening, Verify and undo in the program itself; a history made by hand over months; Windows; memory; saves of one step at a time, or while
others read the file.
