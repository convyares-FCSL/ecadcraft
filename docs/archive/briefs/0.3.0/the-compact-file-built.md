Historical record (2026-12-27). Not current; see [reference/file-format.md](../../../reference/file-format.md).

# The compact project file is built

Roadmap rows: FIL-5.

**The owner's answers, 27 December:** the project's own form (names and sessions stored once in the file), and yes to packing old steps in blocks of 64. No dictionary, no dependency, `prev` not stored.

What holds in every slice:

- What a person did is never lost or changed: every step reads back equal, the hash chain covers everything, Verify names the step or the block that is damaged. A damaged block loses that block's steps only, and the project's present state still opens from its snapshot as today.
- New steps are written one at a time, as now, and survive a power cut at any moment: also in the middle of a packing. The packing is in the same write as the snapshot, so it is whole or not there. Tests cut the power at each point.
- One move of the format version for the whole release, 13 to 14, in the first slice; no code that reads older files (nothing before 0.5.0 needs it): an older file is refused with a plain message, as now.
- Damaged and hostile bytes: no panic, no endless loop, no memory taken from a length read out of the file before it is checked.
- Undo and redo past what is held in memory, history, compare, restore, merge of branches, Save As, copies and recovery all read steps through one place, whether packed or not.
- Speed, against the figures before the slice on the same machine: opening, first page, one edit, undo in and past memory, Verify, Save As, file size, memory. Anything slower is said, with its figure.

**Slice 1, blocks and no `prev`** (records stay JSON): about 34 MB.
**Slice 2, the own form** for steps, chunks and the recovery journal: about 17 MB. The names and sessions are in a table of the file; a step that first uses one carries it, so the chain covers the table and Verify can build it again. The mixing of the ID generator becomes part of the format and is written down there. An ID that came from elsewhere stays whole. A test makes every op and every record type, writes and reads it, and fails when a new one is not in it.
**Slice 3, the inspector and the papers**: Raw shows the bytes, Readable the record as JSON, for every op, with the size of each part before and after packing. The format page says enough for someone else to write a reader. EEP-0003 to the archive; guides, what's new, `ecad-bench --part sizes`, the row.
