Historical record (2026-12-30). Not current; see [user/wires.md](../../../user/wires.md).

# A wire changed in its list and in its panel

Roadmap rows: WIR-101.

The look was agreed with the owner first.

**WIR-101.** In Wiring ▸ Wires the type, colour, size, number and potential of a wire are changed on its row, for one or many rows picked at once as one undo, and in its panel.

- A value typed here is the wire's own; what comes from its potential or type says so (`BU (from L1)`) and can be given back, as the wire's panel on a page does since 0.3.2. Use those commands; no second way.
- Changing the potential of a wire changes its whole net: say before it is done which wires follow, as today's question on a page does ("are you sure"). By-hand values stay.
- A number follows the project's numbering rule: where wires of one potential share a number, say so and do not make a second one by chance.
- A wire that is a core of a cable: its colour and size are the core's; the cell says so and leads there.
- The panel's boxes take what the list takes. A box that takes nothing is no box.
- Colours by the one colour picker (WIR-111).
- Nothing new stored. The wire TYPES themselves (WIR-108 to 110) and New potential (WIR-97) are not yours.

- Changing 200 wires at once on the largest project was to take under a second.
