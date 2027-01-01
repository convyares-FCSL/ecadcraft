Historical record (2026-12-30). Not current; see [design/ui.md](../../../design/ui.md), [user/projects.md](../../../user/projects.md).

# Small faults found while building

1. **UI-78**: the box for a longer text has the edge of a one-line field, in every theme.
2. **A text field ends its room 8 px early** (`ui.put` in `ecad-widgets/src/control.rs`), so a label before it can touch its box. Mend it in the part itself, and take out the mend made for it alone in Publish.
3. **Use as template on a large project**: where the window would stand still for over 0.3 s, the project is read beside the window, with its progress shown and Cancel. If making the project fails, what was typed in the dialog stays.
