Historical record (2026-12-31). Not current; see [design/electrical-modules.md](../../../design/electrical-modules.md), [developer/guards.md](../../../developer/guards.md).

# The names that stood in another subject's file

Roadmap rows: TOOL-67.

1. Move the 73 names to the file of their subject. Move only: nothing renamed, tidied or changed on the way. A name another crate uses keeps its path by a `pub use`. Doc comments and links go with them.
2. Only then the check takes the ten parts in place of the six layers: its table, its names, its list of allowed pairs, `docs/developer/guards.md`. The list may be longer at that moment only because there are more borders: give the count for the ten parts BEFORE and AFTER the moves, by the same way of counting, and the largest circle of files. From then on it may only shrink.
3. Work out what is left for each of the four groups in the page's step 2 (pairs, files, lines to move) and which pairs cross between groups, so that four people can start side by side without touching the same file. Move files between groups if that makes them more even or apart.
4. README of the crate, layout and the plan's page say what holds now.
Move first, all of it, then build and mend (batch, then build). No test's expectation may change: a test that fails means a move was wrong.
No agent attribution.
