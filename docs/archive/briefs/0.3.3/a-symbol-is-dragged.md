Historical record (2026-12-30). Not current; see [user/drawing.md](../../../user/drawing.md), [design/interaction.md](../../../design/interaction.md).

# A symbol is dragged with the mouse

Roadmap rows: DRW-61.

1. **DRW-61.** On a schematic page, press on a symbol and move: it is dragged, its wires follow exactly as with Grab, with the same snaps, the same preview and the same single undo step. It is Grab started by the mouse: one path in the code, not a second mover. Press on one of several picked: all of them go. Press on one that is not picked: it is picked and goes alone.
   - A click still only picks, and a small tremble of the hand is a click: the same threshold as panel layouts. **Esc** or the right button puts everything back. A drag that starts on empty paper stays the box selection. A drag on a wire, a text or a handle does what it does today. While a command runs, nothing changes.
   - Dropped where Grab would refuse: the same words, and it goes back.
   - A drag at the paper's edge, and one on the largest page of the bench, stay smooth: nothing is worked out per frame that grows with the project.
2. Two tests that fail before your work: `a_selected_row_opens_the_right_panel_on_it` and `a_box_beside_terminals_wires_and_potentials_takes_typing`. Find whether the app or the test is wrong, mend the one that is. Never loosen a test. Own commit each.
- Nothing new stored.
- Tests from the window: pointer down, move, up. Only what you touch.
