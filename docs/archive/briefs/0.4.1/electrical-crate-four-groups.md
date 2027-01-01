Historical record (2026-12-31). Not current; see [design/electrical-modules.md](../../../design/electrical-modules.md).

# The electrical crate parted by four groups at once

Roadmap rows: TOOL-67.

Each of the four groups of [the plan](electrical-crate-plan-for-four.md), A, B, C and D, was done by one worker.

1. Every pair of your group goes. The plan's way (down, up) is a guide: ask of each thing what it IS, by the ten parts' table, and put it there.
2. Touch only the folders of your group; others work beside you in theirs. An old path keeps a `pub use`. The shared files (the check's table and `allowed.rs`, `lib.rs`, README, docs) only in your LAST commit, and only your own lines.
3. Moves only: nothing renamed, tidied or changed on the way. No test's expectation changes.
4. The pairs "to take apart" are real changes. They are agreed, on these terms: a commit of its own for each; first a test that holds what it does today (what is kept, what is worked out again after an edit, and in which order); then the change; the same answers after. What is kept so that an edit is quick stays kept and is made anew for changed rows only. If it can't be done cleanly, stop there, leave the pair on the list and say why: a forced trait or a pass-through struct is worse than the pair.
   - Knot 1 (B): `plc/kept.rs::Plc` becomes the facts of the PLC (nodes, slots, address blocks: Equipment) and the lists made from them.
   - Knot 2 (D): the command in `terminal_strips/rule.rs` goes to `commands`. The rows of a strip: what is a fact of the strip goes to Equipment, what a list shows stays in Lists.
   - Knot 3 (D): `reports/kept` holds rows; the laid out sheets are held by the Book.
5. A file with a new purpose gets its header; a README of a folder that names moved things is mended.
Move the whole group first, then build and mend.
