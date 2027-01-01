Historical record (2027-01-01). Not current; see [design/keys.md](../../../design/keys.md), [user/workspace.md](../../../user/workspace.md).

# The active place is marked, and Undo asks first

Roadmap rows: UI-86.

1. **Undo and Redo.** Each change made in this session remembers the screen it was made on (workspace and tab): kept in the app, not in the project file; no record version moves. Last change made on the active screen: undone at once, as now. On another: nothing changes, and the program says what it was and where, and that the next press undoes it. Any other action in between takes the question back (a click that changes nothing but what is active or picked counts; moving the pointer, scrolling or zooming does not). A change whose screen is not known (made before the project was opened, by an agent, or by a plugin): it asks too, and says by whom if that is known, else only what it was. The keys, the buttons, the menu and the command line go one way. After the second press, the screen does not change. Dialogs that undo for themselves, and an agent's own undo through `ecad-mcp`, stay as they are: an agent is never asked.
2. Undoing several in a row, all from the same other screen: one question, then each press undoes one, until an action in between or a change from a third screen. Say so in keys.md, as it is not written there.
3. **The buttons** name what they would undo or redo, and where when it is another screen.
4. **The mark** on the active place: quiet, the same for a list, a side panel and the canvas, clear in light and dark, nothing that moves the layout by a pixel, and no mark where a window has only one place. Draw three ways to do it (say, a thin line at the top edge, a tinted heading, a thin frame), pictures of each in Draw with a side panel, in a list beside a page, and in Panels, light and dark. The owner picks from the pictures, so it is one place in the code to change.
5. Words en, de, fr by `docs/reference/translation-glossary.md`. The place has the name its tab has.
6. Tests: each case of 1 and 2; that nothing in the project changes at the first press; that an agent is not asked; the mark is where the keys go, in every workspace.
