Historical record (2026-12-29). Not current; see [user/drawing.md](../../../user/drawing.md), [user/wires.md](../../../user/wires.md).

# Join in line

Roadmap rows: DRW-42.

- It builds on DRW-41 (a symbol placed on a wire), which is in: use its placing and its preview, do not write a second way.
- A wire is made only where a free point faces a free point straight across, upright or level, nothing between them, within the distance (80 mm to start with, typed in the project's length unit in Settings).
- Never: two terminals; PE to anything but PE; two different potentials; two supplies; the far side of a load to a contact or another load. One test for each, and one for each thing that stands in the way (symbol, wire, text is not in the way).
- Seen before the click: the wires dashed; after it the status line counts them. A move draws no new wire. One undo step with the symbol. The new wires get number, potential and type as wires drawn by hand do.
- The switch in the bottom bar, on by default, kept for each user. An agent's placing command joins only when it asks, and its reply says what was joined.
- The work grows with what faces the symbol, not with the page: the points come from a grid or index that is there already. A count test.
- Several poles: each pole joins by itself; a three-pole breaker over a contactor gives three wires.
