Historical record (2027-01-01). Not current; see [reference/file-format.md](../../../reference/file-format.md), [design/library-file.md](../../../design/library-file.md), [design/decisions.md](../../../design/decisions.md).

# A project keeps its libraries and its layers' values

1. The first part of [the plan](what-a-project-stores-plan.md): A, B and C, with their ops, undo, file, merge, restore, template, paste, inspector (Raw and Readable, with a test), scripts and the record version 21, once. Today's `Standard` is replaced, not kept beside it. What commands write a house style now write to the company's layer and go on working (plan 6.2).
2. A new project's first step takes ISO and the base. Reading the values from the copy is part 2 (70 places, FIL-8): leave them, but shape the copy so that part 2 changes only who is asked. Nothing seen changes: the demo's PDF, checks, BOM and wire list as before.
3. Only what differs is recorded: an edit never writes a layer's copy again; held by a test that counts bytes. Measure the size in a new project and in the demo, and say it against 13 kB.
5. Time, release, no window, by turns: new project, open the demo, an edit, a merge. More than 3 ms worse: look for a cheaper way, then say why.
