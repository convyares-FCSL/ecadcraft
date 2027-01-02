Historical record (2027-01-01). Not current; see [design/library-file.md](../../../design/library-file.md), [user/terminal-strips.md](../../../user/terminal-strips.md).

# Terminal types in the project, and where each thing came from

Roadmap rows: TER-14, TER-42.

1. D, E and F of [the plan](what-a-project-stores-plan.md): an origin (library, key, hash as taken) on a style record and a report; the 13th style catalogue `terminal_type`, its ID made from library and key; a terminal names its type by it. "Edited in the project" is worked out, never stored.
2. TER-42, its failing test first, on the demo: a fuse, disconnect or multi-level terminal symbol that is edited keeps its type on the strip, in lists, the strip drawing, the BOM and the 3D link's export.
3. Placing or changing a terminal copies its type in the same step, one undo. Two branches, or a paste, that bring the same type give one record; merge and restore tested. Nothing unused is left in the project by a type changed back.
4. The command `libraries`, read only, for a person's script and the agents alike: what the project uses, versions, layers, groups off, what came from where and what was edited here. In `docs/user/scripts.md`.
5. Inspector Raw and Readable, with a test. Record version stays 21; golden file made anew. Nothing seen changes by default: the demo's PDF, checks, BOM and wire list as before. Cost grows in step with what changed; time an edit of a terminal and opening the demo, before and after.
