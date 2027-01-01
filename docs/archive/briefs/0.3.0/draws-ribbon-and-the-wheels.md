Historical record (2026-12-27). Not current; see [design/ui.md](../../../design/ui.md), [user/drawing.md](../../../user/drawing.md), [user/references.md](../../../user/references.md).

# Draw's ribbon, the wheels, and Reference

Roadmap rows: UI-31, UI-32, UI-33.

Step 1, pictures only: Draw > Schematic at 1920 x 1080 with the fixed row of each group and one group's expanded panel open; and the wheels of a device, wire, cable, device tag, wire tag, terminal, reference, panel device, trunking run. The owner sees them before any test is written.
Step 2, after the owner's yes:

1. A group has a fixed row and an expanded panel. Nothing in the fixed row folds at 1920 x 1080 with the text at its normal size; below that width the last group's buttons go in its panel first, never Move or Wire. No whole group turns into one button at 1920.
2. The wheels' constants, one table in actions.rs; the header's rule text says the new ones. Bottom runs Properties: opens the right panel when it is closed, hidden or folded, on the section of what was clicked, and brings it in front when it is a tab behind another.
3. Continue and Continuation become **Reference** on every screen, in Help and in messages, French and German drafts too; the search still finds continue, continuation, off-page, cross-reference. The file and the commands keep their names (no format change for a word).
4. The guard `every_action_has_a_place_to_click` also fails on a command that has no action and no place ("None yet"), except a few that are named, and on an action whose only place is a wheel and that is in no expanded panel.
Docs: the user guide where it names a moved button or a wheel place. Tests never fix the look (positions in pixels), only which button is where and what it runs.

The owner went through every table of the ribbon and the wheels and agreed it before it was joined.
