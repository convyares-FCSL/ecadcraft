Historical record (2026-12-26). Not current; see [user/releases.md](../../../user/releases.md), [user/history.md](../../../user/history.md).

# Two revisions compared, and clouds round what changed

Roadmap rows: REP-1, REP-2, REP-25.

REP-1: compare any two issued revisions, or one with the drawing as it stands: as a list (page, thing, what changed: added, removed, moved, and each field old > new) and marked on the pages (added, removed and changed told apart by colour AND by
 line form, for a grey print). The model has a diff between two states (ecad-model/src/document/diff.rs): use it. A person reads "-K03 moved; wire 24V-05 now goes to -K03:A1", not ids or record names. The list can be sorted, filtered, exported, and a row
 goes to its spot. Moving a symbol a grid step is one row, not one for each line. Nothing is stored for it. Reading an old revision must not load all history: say the time for the large bench project.
REP-2: a revision cloud names its revision (a triangle with the number) and **Cloud what changed** draws clouds round all that REP-1 says changed on each page since the last release, near ones joined to one. They are ordinary clouds afterwards:
 moved, deleted, undone in one step. Clouds of older revisions can be hidden by a setting (shown: this revision's only, or all).
