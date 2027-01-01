Historical record (2027-01-01). Not current; see [design/library-file.md](../../../design/library-file.md).

# Pages, panel, reports and lines out of the code

Roadmap rows: SYM-37, SET-20.

1. What chapter 12 still has in **code** (19 kinds): sheet sizes with their grids, papers to print on (one list, not two), margins and the height of the title block, the title block `house`, the arrangement of the cover, rail profiles, trunking types, scales, line weights and line types, text sizes and thicknesses offered, ready-made reports and what a release writes, columns of the terminal plan and the test sheet and who signs, revision fields, types of part. Each: a value a library would want other, or a rule the program is written for? A rule stays, with its reason in chapter 12's table. Don't force one in.
2. The title block becomes a thing of ISO as a project's own title block is stored, drawn by the one way there is. If a library can't say all that `house` does, say what is lacking and leave it.
3. **The sizes inside computed drawings** (about 125 in 14 files): not in this job. Sort them in chapter 12: those a company would want other (which then go to SET-20), and those that only hold a drawing together and stay.
4. Checks for each standard: not now, needs step 5.
5. Nothing seen changes: first a record of every one, held by a test that passes before and after, and the demo's PDF byte for byte the same. No record version moves.
6. The checker names a wrong one with file and line or row. No build script above `ecad-iso`.
7. `plc/tagtable.rs` has its own CSV splitter: it asks `ecad_library`'s, if the two read alike; a difference is held by a test.
8. Time, release, no window, before and after, by turns: new project, a page drawn, the cover, a print of the demo. More than 3 ms worse: look for a cheaper way, then say why.
