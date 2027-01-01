Historical record (2026-12-27). Not current; see [user/drawing.md](../../../user/drawing.md), [user/wires.md](../../../user/wires.md).

# Clean routes, and labels that keep clear

Roadmap rows: DRW-21.

Measure first, then mend what is worst. The technician reads the print: a label on a wire or on another label is a wrong connection waiting to happen.

1. **Count.** A test tool (a function in the test support, not a new program) that counts, for a drawn page: labels lying on a wire that is not theirs, on a symbol, on another label or outside the frame; wires running over a symbol they do not end on, over one another along a length, with a needless bend, or with a jog under 2.5 mm. Run it over the demo, the large sample and the PLC page samples in the repo.
2. **Labels ECAD places itself** (wire numbers, tags, references, terminal numbers) keep clear, by the ONE place that chooses a label's place today. What a person placed by hand never moves. Same drawing, same result every time. A label with no clear place takes the least bad one, and is not silently hidden.
3. **Routes ECAD draws itself** (after a move, a rotate, multi-wire, a device placed into wires): shortest with fewest bends among those that clear symbols and keep 2.5 mm from other wires, on the snap grid, no jogs. A route a person drew keeps its shape as far as its ends allow, as today. No command that rearranges a page unasked. If there is no "Tidy the picked wires" today, add it as a command with a button in Modify's list: it says what it did, one undo step.
4. The wire order and the numbers on terminals stay right: no change to the circuit, ever. A test compares the circuit before and after on every sample page.
Speed: a command stays the edit and its record; count work on a page of 200 wires, O(n) in what is near, never n x n over the page.
