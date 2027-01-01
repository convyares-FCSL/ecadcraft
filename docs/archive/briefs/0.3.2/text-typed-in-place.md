Historical record (2026-12-29). Not current; see [user/drawing.md](../../../user/drawing.md).

# Text typed where it stands, snap and grid, and what Esc says

Roadmap rows: DRW-51, UI-65.

- **DRW-51, Text:** click, and type at once where it stands, at the project's text size; no question before the words. Enter ends it as today's words box does, Esc leaves nothing behind. Height and turn are changed afterwards, in the right panel and on the text's own edges as other texts are. The size it starts at is a setting with the other text sizes; the start value is that of the drawing's other texts (2 mm). An agent's `text` command keeps its height and turn.
- **UI-65:** snap, grid and wire spacing typed or slid as well as picked, wherever they are asked today, with the shared controls and one piece of code. **Snap to grid** is one choice in place of the two there are. Connection points are hidden to start with, for a person who has set nothing; a point still shows under the pointer and while a tool that needs it runs.
- **What Esc says:** the prompt line reads "Esc finish" also where Esc now takes back a step. It says what the next Esc does: takes back a point, or finishes. `ecad-app` `shell/intent.rs`, asked from the session, not guessed.
