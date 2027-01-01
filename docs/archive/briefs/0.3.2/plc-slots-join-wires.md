Historical record (2026-12-29). Not current; see [user/plc.md](../../../user/plc.md).

# PLC slots join the wires they land on

Roadmap rows: PLC-49.

The slot half of the PLC card is built. What is left:

1. **A slot placed over wire ends joins them,** as a symbol's points do when they land on a wire end or a wire. A failing test first: 16 wires drawn at the slot's spacing, the slot put on their ends, 16 connections; the same flipped; a wire end beside a point is left alone and shows as an open end.
2. **A node goes on a drawn page as its overview:** the Node / Slot choice on the card, and the node's slots in a row with their type and tag and the page each is drawn on, the same drawing the generated PLC nodes page makes: one function draws both. It follows the node when a slot is added, moved or renamed, and costs only that node. It connects no wire.
   The new kind of symbol is stored as part of record version 17, which is not out yet: no other version number; the inspector's Raw and Readable views show it, with their test.
3. **The number of channels of a new slot** is typed on the card, where the type has no fixed number.
4. At 1366 x 768 the message after placing covers the slot under the pointer: move it clear, for every tool, in the one place messages are drawn.
