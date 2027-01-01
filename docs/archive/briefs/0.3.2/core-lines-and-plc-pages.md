Historical record (2026-12-29). Not current; see [user/cables.md](../../../user/cables.md), [design/nets.md](../../../design/nets.md), [user/plc.md](../../../user/plc.md).

# Every core has its line, and a wide PLC slot on its page

Roadmap rows: WIR-112, PLC-53.

1. **WIR-112: a core that runs on the page has its line in the wire list, the cable schedule and the connection list.** Today a net has one wire fewer than its points, so where two cables (or their screens) run between the same two points, or cables form a ring, the second has no line; the check **Line missing from the wire list** names it (`docs/user/checks/cables.md`). A technician who builds from the list leaves that core loose: this is a wrong list, not a matter of looks.
   - Wanted: each core of each cable, and each screen, that is connected at both ends is one line, with **the ends its own cable has**, its cable and its core. What is one physical wire stays one line. The wires that are no cores stay as they are: one fewer than the points of the net, in their order.
   - Decide where it belongs, in the wires of the net or in the lists that read cables, by what makes every reader right with one rule: wire list, cable schedule, labels, terminal plan, connection count at a point (how many wires a terminal takes), amps shared or not (do not divide current between two cores by yourself: say none is known), purchase list. Write the rule in the design page in a few lines. Data says what a thing is; nothing is guessed from tags.
   - The check stays, as a safeguard for what still has no line; on the demo and in your tests it finds none.
   - The row also says: no row where two cables share one drawn line and the second one's slash was refused. If the refusal tells the person plainly what to do, that is enough; else make it do so.
   - Moving things must keep the wires (`wires/kept_order.rs`), and an edit costs what it reaches.
   - Tests: two cables in parallel, their screens, a ring of three cables, a parallel pair where one core is not connected, one cable deleted again; each list compared line by line.
2. **PLC-53: the page made for a PLC slot keeps the whole slot inside the frame.** A wide analogue slot runs past the right edge. Find by how much, for every slot type of the library and paper of the project; where it does not fit one page, the channels go on on a next page as they do for a long slot, or the spacing follows the room, whichever today's layout does for its other direction. No text gets smaller. The PLC slot test then no longer sets analogue slot texts aside.
