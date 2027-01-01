Historical record (2026-12-27). Not current; see [reference/file-format.md](../../../reference/file-format.md).

# Which compact form for the project file

Roadmap rows: FIL-5.

The owner: in 0.3.0 the file is converted to a form not read by eye; it is NOT a freeze and no old file need open until 0.5.0. Pick by size and speed. The inspector's Raw and Readable views still show everything. Store each thing once.
The large project's file is 134.7 MB with 99 MB in it: 8.1 changes, 65.7 objects made and removed, 25.2 the record round each step, plus free room.
Build a small measuring program OUTSIDE the repository (crates from crates.io with MIT / Apache-2.0 / BSD licences only, nothing GPL, LGPL or AGPL, no reading of such source). It reads the real records of the generated large project and of the demo through the product's crates, and writes them each way:
 a. today: JSON + Zstandard per value (the yardstick);
 b. JSON + Zstandard with a trained dictionary kept in the file, and/or in larger blocks of steps;
 c. a self-describing binary form through serde (MessagePack or CBOR), with and without Zstandard;
 d. a compact form through serde without field names (postcard), with and without Zstandard;
 e. the hand-made form of EEP-0003 only as an estimate: ids as numbers of a table, lengths on a grid. Say what it would add over d.
For each: size of the history, the snapshot and the whole file; time to encode and to decode everything; time to save one edit; what a new or removed field does to it (until 0.5.0 it may break; after 0.5.0 it must not: say which forms carry that and at what cost); what the inspector needs to show it; whether the hash chain can stand over it; lines of code and new dependencies. Sizes are exact; time in user CPU time, three runs.
Look also at: the record round each step (25 MB: what is in it, what is repeated), objects removed being stored whole when the state has them, ids as text, and the 35 MB of free room in the database file (what the writer could do about it, at what cost to a save).
What came of it is [The compact form of the project file](../085-compact-form.md): a table, a recommendation with its reasons, the steps to build it, what it needs from the owner (a dependency, by name and licence).
