Historical record (2026-12-29). Not current; see [user/wires.md](../../../user/wires.md), [user/drawing.md](../../../user/drawing.md).

# Where a wire ends, Distance, and Show potential

Roadmap rows: DRW-44, DRW-47, WIR-95.

- **DRW-44:** a wire that ends on another wire, or on a connection point, is finished there; the tool stays ready for the next. Esc takes back the last corner; with no corner left it leaves the wire, and a further Esc the tool. Wire and Multi-wire the same. Undo while drawing (the prompt's Undo) and Esc are one thing in the code.
- **DRW-47:** Distance draws the line, its level part and its upright part, dotted, each with its length on it in the project's length unit, in a colour no wire has (from the palette's meanings, readable on white and on a dark page). The box beside the pointer goes if it then says nothing more. They stay until the next click or Esc.
- **WIR-95:** Show potential says in its tip what it does, and is greyed with its reason until a wire is picked, wherever it stands.
