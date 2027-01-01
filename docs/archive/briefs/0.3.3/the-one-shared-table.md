Historical record (2026-12-30). Not current; see [design/lists.md](../../../design/lists.md), [user/workspace.md](../../../user/workspace.md).

# The one table all lists share

Roadmap rows: UI-54, UI-55, UI-56.

The look was agreed with the owner first.

First find every table of the app and what draws it. What all share is changed **once**; a list with a table of its own moves onto the shared one where that is a small step, else say which and why.

1. **UI-54, columns.** Drag a heading to put its column elsewhere, with a mark where it lands; the order is kept for the person like widths and hidden columns are today, never in the project's history. **Reset columns** in the heading's menu gives back order, widths and hidden ones. A list wider than its place scrolls sideways, and its first columns (the tag, or what names the row) stay in view. Keyboard moves and selection bring the cell into view. A new column of a later version finds a sensible place in a kept order.
2. **UI-55, filters.** The box over a list says **Search** and shows the rows that match. Chips are joined by **and** or by **or**, with one switch that reads **All of these** or **Any of these**, seen only from two chips on. The search narrows further in both cases. The switch is kept as the chips are.
3. **UI-56, `- - -`** in a cell that does not apply; blank only where something is still to be filled; also on the list's report page, in its print and in Excel/CSV if that is how those read today. Whether a cell applies is said by the data in one place per column, never guessed from the text in it. A cell nobody decided about stays blank as today.

- Cost: a frame draws only the rows and columns in view; moving a column reads no project data. No list may get slower with 5,000 rows: test by counts.
- No change to the project file or its record version.
