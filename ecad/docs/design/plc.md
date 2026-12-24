# PLC: nodes, slots and channels

What each thing in a PLC is. The owner agreed these, checked against the manuals of the main makers
(Beckhoff, Siemens, Schneider, WAGO, Phoenix Contact, Rockwell, Omron, ABB, Mitsubishi). Every panel, page, list,
command, check and the file follow them. What the app does not do yet is on the [roadmap](../roadmap.md), as `PLC-` rows.

## The definitions

| Thing | What it is | Belongs to | Holds |
| --- | --- | --- | --- |
| **Node** | A collection of slots headed by a CPU or a bus coupler; or one device on a fieldbus or Ethernet network, which may have no slots | The project | Tag (`N01`), location, function, its CPU, network connections, slots, accessories |
| **Slot** | One collection of terminals: what "16x DI" or "2x AI" names | A node | Tag (`N01S05`), number, PLC type, main part, accessories, terminals, channels, network connections, input start and output start |
| **PLC type** | What a slot is: CPU, coupler, DI, DQ, AI, AO, mixed, IO-Link, communication, supply, safety and so on | A slot | One stated value |
| **Channel** | One signal, or one IO-Link port | A slot, or a node without slots | Number, direction, signal, description, PLC variable, address, safe state (outputs) |
| **Terminal** | One printed wiring point | A slot, or a node without slots | Its printed text, its role, and its channel or none |
| **Accessory** | A part bought with a slot (terminals, a front connector, labels) or with a node (end plates, brackets) | A slot or a node | The same part fields as any accessory |

## The rules

- **A CPU is a PLC type like any other.** A CPU or a coupler can have channels of its own, stand alone, or head a node
  of slots.
- **One CPU controls a whole node.** A node headed by a CPU is controlled by it; any other node names its CPU. One slot
  cannot name a different one.
- **An extension rack is a node**, headed by its bus coupler.
- **A device on a fieldbus or Ethernet network is a node**: a remote I/O station, a drive, a valve block, a networked
  IO-Link master. One without slots has its channels and terminals directly.
- **An IO-Link port is a channel** of its slot or node, and is not split further. An IO-Link device or hub on the port
  is not a node.
- **A slot can have a network of its own**: a PROFIBUS master in a slot, for example. The devices on that network are
  nodes.
- **A slot is normally one part and one type.** Where a maker sells it in pieces, such as a base unit and the module
  that plugs into it, it is still one slot with one tag, and every piece is on the BOM.
- **An empty slot** is a slot with no PLC type.
- **Direction is on each channel**, so a mixed slot is an ordinary slot.
- **The signal is on each channel and says exactly what it is.** An analogue channel is `4..20 mA`, `0..10 V`,
  `Thermocouple K`, `Pt100`, `Pt1000` and so on. RTD and thermocouple slots are therefore AI slots, not PLC types.
- **A safe state the part fixes cannot be changed**, as on a safety output.
- **The slot number is stored, never worked out** from the order: makers start at 0 or 1, and some number the head and
  some do not.
- **Terminal texts come from the part.** They are not counted from the channel number: on some parts input 2 is not
  beside input 1.
- **Input start and output start are separate.** An address or PLC variable is used once across all the nodes of one CPU.

## Counting

One rule for each count, on screen, on the page, in the CSV and in what a command answers.

- **Slots used** is the number of different places in the node with a slot in them, of the number the node has. The
  limit is of the places beside the head, as a maker's limit on a node's I/O is, so the head is never counted: a full
  node reads 32 / 32. Two slots in one place count once, and one outside the node's range is not counted; each has its
  check.
- **A channel is used** when a wire joins any of its terminals to something else; **reserved** when none does but it has
  a description or a PLC variable; **spare** otherwise. A check on a channel does not change which it is.
- **Only the channels the slot has are counted**, so used, reserved and spare always add up to them. One drawn beyond
  the slot's channels has its check.
- **The head's place is called Head**, on screen, on the page and in the CSV. It has no slot number.

## The words

Say **node** and **slot**. "Rack", "station", "card" and "module" are the makers' words for them and are not used for
them in the app, except inside a maker's own part name or description.

A **terminal** here is a wiring point, as on a terminal strip. Beckhoff calls a whole slot a terminal; ECAD does not.
