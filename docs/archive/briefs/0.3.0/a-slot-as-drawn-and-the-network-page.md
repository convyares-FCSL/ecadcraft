Historical record (2026-12-26). Not current; see [user/plc.md](../../../user/plc.md), [design/plc.md](../../../design/plc.md).

# A slot as a technician reads it, and the network page

Roadmap rows: PLC-26, PLC-13.

PLC-26, the rest: every terminal the part has is a connection point a wire lands on: supply out, supply in, common and shield as well as the signals. Today "2 supply out", "9 common" are words in the cell.
 - A channel's own terminals (signal, supply out, its shield) stand at the channel, on the side its wires come from; a terminal several channels share (a common, a supply group's feed) is ONE point, drawn once for its group, with its printed
   name, never repeated as if it were several. A slot drawn in parts over several pages has each shared point once in the project; elsewhere it is a reference to it (page and zone), as a contact's is to its coil.
 - Terminals of undrawn channels and shared ones not placed are in the terminal list and can be placed.
 - Roles as typed data, so the checks use them: a common left unwired while its channels are used is a check row (off, ignore, Help topic); supply and volt drop take the common as the return. A slot without terminal data stays as today.
 - The drawing must read as a technician reads a slot: points on the slot's edge, name beside each, no text over a line.
PLC-13, the network page: its ports from PLC-1's connections; a network cable joins two ports (an ordinary cable of the project with its type, length and tag, listed in Cables, on the BOM); the topology drawn from them (line, ring, star), by network,
 with name, address and port at each end; address checks exist. A generated page kind like the others, prints, and a click on a node goes to it. A port twice used is a check row.
