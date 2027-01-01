Historical record (2026-12-30). Not current; see [user/drawing.md](../../../user/drawing.md).

# A right-click near an edge starts nothing

Roadmap rows: UI-76.

1. **UI-76** as its row in `docs/roadmap.md` says. A right-click that is only pressed and let go opens the wheel and chooses nothing, wherever on the page it falls: what counts is how far the pointer went since the press, not how far it is from the middle of a wheel that was moved in. A press, a move and a release still choose in one stroke, and a click after the wheel is open still chooses what is under the pointer. Every wheel (drawing, simulation, panel). First a test that fails: at each of the four sides and in a corner, no command starts.
2. **TOOL-62**: the picture test follows the app (a note is typed in Manage).
