Historical record (2026-12-27). Not current; see [reference/file-format.md](../../../reference/file-format.md), [reference/benchmarks.md](../../../reference/benchmarks.md).

# A step stores only what it changed

Roadmap rows: FIL-42.

The owner: "store each thing once"; an edit records only what changed, the history stays complete, no bloat as a fallback. No older file need open (until 0.5.0). An edit must not grow with the size of the project; n x n is refused anywhere.

1. **Measure first**, on the large demo (docs/reference/benchmarks.md says how): file size by kind of record, open, save, one edit, undo. Measure when the machine is quiet, three runs, and say so when it was not.
2. **The stored form of a change** for every kind of object: the fields it changed, each with its old and new value; a list or map inside an object by its entries, not whole. Creating stores the object, deleting stores what undo needs. One general way driven by the types (look at the derive that merge uses, `Merge3`), not a form written by hand for each kind. A new field without it does not compile, or a test fails.
3. **Undo, redo, compare, merge, restore, the inspector's Raw and Readable views** work as before; the Readable view says the field, from what, to what.
4. **The hash chain and the checks of a loaded file** hold; a damaged change is refused as now.
5. Measured again: before and after in the row's Today and in benchmarks.md.
Format version: the overseer's decision is one move of the number for the release, with FIL-5; leave it at 13 and say what would have moved it. docs/reference/file-format.md in the same commit.
Where the general way does not fit some kind of object, no second system is written beside it.
