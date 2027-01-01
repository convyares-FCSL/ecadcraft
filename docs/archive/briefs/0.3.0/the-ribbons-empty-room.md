Historical record (2026-12-26). Not current; see [design/ui.md](../../../design/ui.md), [user/workspace.md](../../../user/workspace.md), [user/projects.md](../../../user/projects.md).

# The ribbon's empty room, project details and required fields

Roadmap rows: UI-12, SET-4, SET-6.

The golden project in ecad-file may be red until the overseer renews it.

1. **The ribbon's empty room** (part of UI-12). A folded group never opens again, so Terminals > Strips at 1920 x 1080 (one row) shows New, eight folded groups and half a ribbon of nothing. After the folding, in `fitted` (shell/ribbon.rs), open again each folded group that fits in the room left, the one worth most first (the reverse of the fold order), then the early buttons as now.
   No group that shows today may close because of it. A test over every tab of every workspace at 1920 and 1366: no folded group would have fitted in the room left empty. Pictures of Terminals, Draw and Wiring at 1920, before and after.
2. **UI-12**: every workspace and tab at 1920 x 1080, with its side panels open and closed, and the dialogs: look at a picture of each, and list what overlaps, is cut off or cannot be read. Known: the Browser's foot lies over page rows at 1366 x 768. Mend what is small; what is a matter of taste or large goes in the report as a numbered list with a crop, not mended. A test that no two parts of the frame overlap, where the frame's own rectangles can tell it. Then say what 1366 x 768 loses, without mending it for its own sake: 1920 x 1080 is the smallest size it is made for.
3. **SET-4**, as its row says: title, site, company, customer and project number, each with one name (docs/reference/fields.md), one box (Project settings > Details) and a place in the title block. The setting shows a picture of the title block with each field lit where it prints; clicking a field in the picture goes to its box, and a field no title block shows says so. A blank one prints blank: no nag.
4. **SET-6**: which fields are required, in Settings > Checks: a list by kind of thing (device, wire, cable, terminal, page, project), each field ticked or not, none ticked by the app that is not ticked today. What the commands do already stays; the check, its Help topic and its ? go with it. Turning it all off is one click.
