Historical record (2026-12-25). Not current; see [design/plc.md](../../../design/plc.md), [user/plc.md](../../../user/plc.md).

# Every slot is alike, and network connections

Roadmap rows: PLC-25, PLC-1.

The rows in docs/roadmap.md and docs/design (plc.md, search for it) hold what is decided; read both rows in full. Do PLC-25 first: PLC-1 builds on it.
The owner's words: "Node is a collection of slots"; a CPU is special only by its type, not by its place; "Keep it simple its a channel".
PLC-25: every slot is alike: number, PLC type, part, terminals, channels. The node has tag, location, function and slots and nothing else. Printed tag in full (N01S00), with the setting the row names.
PLC-1: a network connection (network, address, ports) is something a device or a slot HAS, none, one or several; typed, not guessed from the kind. A networked box you wire field devices to is a node with one slot.
 The node's present network moves to the slot that has the socket (its CPU or coupler). No old-file reading (nobody uses it yet), no second way left in the code.
 Network is a typed list (PROFINET, EtherCAT, EtherNet/IP, Modbus TCP, PROFIBUS, IO-Link, Custom): use the list the app has. An address is checked by its network, a doubled address on one network is an ordinary check, off and ignore as any other.
