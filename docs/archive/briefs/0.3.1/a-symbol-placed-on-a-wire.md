Historical record (2026-12-29). Not current; see [user/drawing.md](../../../user/drawing.md), [user/wires.md](../../../user/wires.md).

# A symbol placed on a wire cuts into it

Roadmap rows: DRW-41, DRW-43.

- DRW-41 is the worst drawing fault there is: it looks wired and is not. Read its row word by word. The way a terminal is cut into a wire exists (`ecad-electrical/src/wires/placing.rs` and `dropped.rs`): use it, do not write a second one. Placed, moved, copied and pasted, and a wire or Multi-wire drawn straight through a symbol. All the poles that stand on wires, or none. Never into PE, but for a terminal or a connector. The wires to be cut are marked before the click; where it can't be done the pointer says why.
- Wire numbers, potentials, cables' cores and lengths follow as they do for a terminal. The wire list after it is what a person would wire. One undo step.
- The check that a wire runs through a symbol without connecting goes in a file of its own under `ecad-electrical/checks`.
- An agent placing a symbol through a command gets the same result, and its reply says which wires were cut.
- DRW-43: a symbol always lands on the grid, also after the pointer has rested on another symbol.
