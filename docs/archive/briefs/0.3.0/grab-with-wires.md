Historical record (2026-12-26). Not current; see [user/drawing.md](../../../user/drawing.md), [user/wires.md](../../../user/wires.md).

# Grab: symbols move and their wires follow

Roadmap rows: DRW-1, DRW-17, DRW-5, DRW-13.

With DRW-1, small: **Mirror X** works as Mirror Y now does (the selection turned over in place, one click, one undo); mirroring about a drawn line stays in the command and on the button's menu. Dots on terminal diagrams and generated pages are
 filled as T dots now are.
DRW-1 Grab: move one or more symbols and all wires stay joined and follow: straight where they can, square corners, no needless bends, no wire over a symbol where there is room (use the router there is). Seen while dragging. Move
 today: how it differs is to be plain to a person; if Move already does all of it, take the greyed button away and say so rather than build a second one. Numbers, types and what a person typed
 on a wire stay. Wire order (WIR-73) must not change because of a small move.
 Speed: one drag step and the drop on the large bench project, before and after, with a normal program.
DRW-17: check it first by a headless test: a symbol placed or moved so that its point lands on a wire's free end joins it, also a T and a corner; mend what doesn't.
DRW-5: notes and page texts take several lines (Enter for a new line, Ctrl+Enter or clicking away to finish), keep their width with wrapping if it is set, align left, centre or right; print, PDF, DXF (MTEXT) as on screen. Find and replace works in
 them, in tags no: it lists what it would change, page and spot, and one undo takes it back.
DRW-13: as the row says; the filters are a small menu by the selection (symbols, wires, texts, shapes, cables), what is filtered is shown; zoom to selection has a key.
