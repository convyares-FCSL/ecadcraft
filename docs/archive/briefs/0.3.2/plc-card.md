Historical record (2026-12-29). Not current; see [user/plc.md](../../../user/plc.md).

# The PLC card

Roadmap rows: PLC-49.

- The look was agreed with the owner first. Build it as drawn, in the tool card (`docs/design/ui.md`, "The tool card"; `shell/tool_card.rs`).
- **PLC** places a **node**, which goes down as its overview, or a **slot** with its channels. A new node or slot is made on the card, from the same list of types the PLC workspace uses: one list in the code, not a second.
- **Flip** before it is placed. **Points**: all, or from one to another, for a card of 32 or a half used one. The points left out can be placed later; say on the card which are still to place.
- Aligned terminals and room for tags matter most here: judge the drawn pictures as an electrician would, wires and tags included.
- What is typed at the prompt and an agent's commands work as before.
- One thing to look at first, its own commit if it is a fault: placing a new coil, **Place as** in the Device panel offers to put it on push buttons and terminal strips ("-S01 Stop A1/A2", "-X01 ... A1/A2"). Say whether that was so before DRW-49. It should offer devices the symbol can belong to; **Another device...** still reaches any device.
