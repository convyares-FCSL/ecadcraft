Historical record (2026-12-26). Not current; see [design/plc.md](../../../design/plc.md), [user/plc.md](../../../user/plc.md).

# One grid for every PLC card

Roadmap rows: PLC-43.

The owner: "Most of electrical work is wiring to and from a PLC, so getting these right and standardised will save people hours. Nothing worse than getting hours deep and then realising your terminals are not aligned or you have no space to put the wire tag or colour." Judge every choice by that.

1. **One grid.** Every terminal of a card is 20 mm from the next, supplies and commons too: POINT_PITCH and the cells follow, one constant, in one place. 16 terminals and two supplies: 360 mm. All of it lies on the snap.
2. **Dividing lines between channels only.** One channel, one group: 1 for a digital input, 2 for a relay output with its own common, 4 for a four-point analogue input. A common of several channels stands last in its group, the line after it. Channel number at the left of its group, address and symbol in its middle.
3. **Symbols.** A relay output: a make contact drawn between its two terminals (one that shares a common: from the common). Analogue and digital as today, moved to the middle of the group.
4. **Make its page**: the card stands in the middle of the sheet, at most 380 mm on A3 (10 mm clear of the frame each side), worked out from the sheet and its margins, never a written-in A3. What does not fit goes on to a further sheet, at most 16 channel terminals a sheet, never a channel split; not a second row on the same sheet. On a smaller sheet, fewer.
5. **Over two sheets**: a break mark in the frame's side where it goes on, and inside the frame the channels there with their page and place ("channels 4-7: 12-C1"), as references are written elsewhere, live. The first sheet: right; the last: left; one between: both.
6. **Top or bottom**: inputs on top, outputs at the bottom, as now. A project setting for each of the two; **Flip** on the right-click wheel of a card (any of its cells) and in the search turns the whole card on that page, one undo step. Its wires stay on their terminals and are drawn again to them; Flip twice gives back what was there. A mixed card goes by the project's setting for inputs.
7. **Power terminals**: the two take the last two places when a wire lands on them. Fed through the rail from the slot beside it: not drawn as points; the card says so with that slot's tag and place, and the PLC nodes page shows the chain of each supply group along the node.
8. **Room for the wire's number, size and colour.** Make its page keeps at least 40 mm clear over the points. On a wire that lands on a card, the number stands at one distance from the card, so all of them are in one row. This is a SETTING, on by default (the owner: "happy for it to be on but it needs a setting, as most people will not expect it"), beside the other wire label settings and with its Help topic; off, a number stands in the middle of its wire as today. A number moved by hand, or lined up with Align (WIR-84), is never moved by it, on or off. A number that has no room on its wire is a row in Checks if there is none already.
9. The **Channel** tool's fence, `plcchannels`, and drawing a card's remaining channels follow the same grid: 20 mm between the points of one channel, and what they say when wires are too close is right.

Lengths follow the project's unit. No old files to read. Slow or large projects: moving to the grid may not make a page of cards slower to draw; time it.
Demo and starter projects: no card there may be left on the old grid.
