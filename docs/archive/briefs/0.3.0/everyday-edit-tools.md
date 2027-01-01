Historical record (2026-12-26). Not current; see [user/drawing.md](../../../user/drawing.md), [user/panel-layout.md](../../../user/panel-layout.md).

# The everyday edit tools

Roadmap rows: DRW-40, DRW-31, DRW-7, DRW-22.

1. DRW-40 (new row, 0.2.11; source "Found with DRW-9"): on a panel layout drawn at 1:10 the typing box by the pointer shows paper millimetres (90.21) while Measure says 902.11.
   First find out what typing does there: does 500 typed for a line, a rail, a move or a distance give 500 mm on the plate or 5000?
   Then: on a page drawn to scale every length shown or typed is the real one, for every tool; angles and paper pages unchanged.
2. DRW-31: Page kind and Page type each defined once (docs/reference, and the glossary if it has them) and shown in full by those names on screen; a page drawn by hand is called drawn, never schematic. Read what each is in the code before writing the words: if they turn out to be one thing under two names, that is for the owner to decide.
3. DRW-7: the everyday edit tools. ecad-canvas already has trim, extend, align, array and corner (crates/ecad-canvas/src/own/cmd/): find what the app reaches, and in which place (page, symbol builder, title block editor).
   Give each a place to click where it makes sense: trim, align, array and match properties on pages; those with fillet and chamfer in the symbol builder. Nothing by the search alone (UI-26's rule).
   On a page they work on wires and symbols as an engineer expects, not only on plain lines: trimming a wire leaves a true wire with its number and its ends right; an array of a device makes new devices with their own tags, as Duplicate does; align moves symbols on the grid with their wires following as Move does; match properties copies a wire's colour, size and type or a text's style, never a tag or a number.
   One undo step each, recorded once. An operation refused says why in one sentence.
   A symbol locked in place: a lock on its wheel and in its card; Move, Grab, Align and Array leave it where it is and say so; it can still be wired and edited. Another variant: only if the symbol library already holds variants of one symbol; if not, say so in the row and leave that part.
   Agents reach the same operations, with a row each in apps/ecad-mcp/tests/all/generic_commands_contracts.rs.
4. DRW-22: a heading over a group of pins on a black-box device (for example "Encoder" over 5 pins): given where the box's pins are edited, drawn over its group with a line spanning it, on screen, in PDF and DXF; moves with the pins.
