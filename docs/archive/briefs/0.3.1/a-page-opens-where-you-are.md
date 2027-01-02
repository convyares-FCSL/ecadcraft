Historical record (2026-12-29). Not current; see [user/workspace.md](../../../user/workspace.md), [user/drawing.md](../../../user/drawing.md).

# A page opens where the person is

Roadmap rows: UI-50, UI-61, UI-66, DRW-54.

- UI-50 finishes UI-41: a page opens where the person is. A panel page picked in Draw's Browser opens in Draw, its tools that do not apply greyed with the reason; next and previous check the same. Only Go to, a link, a tab or a key that names a workspace changes it. The line UI-41 added about a waiting page goes, with its tests turned to the new rule.
- UI-61: the right panel's heading is what it shows, or nothing.
- UI-66: a panel at the right opens at the first click on its head after a start; a check picked in a list is shown there.
- DRW-54: the page takes no keys while it is hidden. Seen in the code: `shell/keys.rs` lets the command chords through whenever something is selected, whatever tab is shown. Leaving the workspace ends the running command. A refusal names the command that runs (`ecad-engine/src/project/changes.rs`, about lines 426 and 463).
