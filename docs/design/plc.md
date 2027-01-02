# PLC: nodes, slots and channels

What each thing in a PLC is. The owner agreed these, checked against the manuals of the main makers
(Beckhoff, Siemens, Schneider, WAGO, Phoenix Contact, Rockwell, Omron, ABB, Mitsubishi). Every panel, page, list,
command, check and the file follow them. What the app does not do yet is on the [roadmap](../roadmap.md), as `PLC-` rows.

## The definitions

| Thing | What it is | Belongs to | Holds |
| --- | --- | --- | --- |
| **Node** | A collection of slots | The project | Tag (`N01`), location, function, the CPU that controls it, slots, accessories, user fields |
| **Network connection** | One place a device joins a network | Any device, a slot included | Network, its name, address, ports, how it is connected |
| **Slot** | One collection of terminals: what "16x DI" or "2x AI" names | A node | Tag (`N01S05`), number, PLC type, main part, accessories, terminals, channels, network connections, input start and output start, user fields |
| **PLC type** | What a slot is: CPU, coupler, DI, DQ, AI, AO, mixed, IO-Link, communication, supply, safety and so on | A slot | One stated value |
| **Channel** | One signal, or one IO-Link port | A slot | Number, direction, signal, range (values), description, PLC variable, address, safety, safe state (outputs) |
| **Terminal** | One printed wiring point | A slot | Its printed text, its role, and its channel or none |
| **Accessory** | A part bought with a slot (terminals, a front connector, labels) or with a node (end plates, brackets) | A slot or a node | The same part fields as any accessory |

## The rules

- **A CPU is a slot like any other;** its PLC type says that it is a CPU. A CPU or a coupler has its own number, part, terminals
  and channels, and can be the only slot of its node.
- **A slot prints its full tag** (`N01S00`). A setting leaves the first slot's number off the drawing; the tag kept is always the
  full one.
- **One CPU controls a whole node.** A node with a CPU slot is controlled by it; any other node names its CPU, and is on its own
  while it names none. One slot cannot name a different one. The nodes of one CPU share one range of addresses and one
  list of PLC variables.
- **An extension rack is a node**, with its bus coupler as a slot.
- **A drive or a valve block is a device, not a node.** What puts it on a network is its network connection, as for any device.
- **A networked box you wire field devices to** (a remote I/O box, an IO-Link master) is a node with one slot.
- **An IO-Link port is a channel** of its slot, and is not split further. An IO-Link device or hub on the port
  is not a node.
- **A slot can have a network of its own**: a PROFIBUS master in a slot, for example.
- **A slot is normally one part and one type.** Where a maker sells it in pieces, such as a base unit and the module
  that plugs into it, it is still one slot with one tag, and every piece is on the BOM.
- **An empty slot** is a slot with no PLC type.
- **Direction is on each channel**, so a mixed slot is an ordinary slot. It is said by what it has, `4 DI, 2 DQ, 2 AI`,
  wherever a slot of one kind is said by its type and count, `DI 8`.
- **A type or a signal the lists do not have** is Custom, with a text.
- **The signal is on each channel and says exactly what it is.** An analogue channel is `4..20 mA`, `0..10 V`,
  `Thermocouple K`, `Pt100`, `Pt1000` and so on. RTD and thermocouple slots are therefore AI slots, not PLC types.
- **A range is what the value stands for**: `0..10 bar` over `4..20 mA`. Its minimum, maximum and unit are one value,
  each left blank until somebody says it, and the signal stays its own field. An analogue, position or measurement channel
  can have one, a Pt100 or a thermocouple too.
- **A maximum or a minimum alone is no fault, and neither is a blank range.** One that runs downwards (`100..0 %`) is a signal
  that acts in reverse. Only a minimum equal to its maximum is a check, which can be turned off like any other.
- **Safety on a channel means it is part of a safety function**: the part evaluates or switches it as a safety channel.
  It starts as its slot's, so every channel of a safety-rated slot is a safety channel. A channel states its own where the
  part has both kinds: a standard channel of a safety slot, or a safety channel of a standard one. A slot nobody has stated
  to be safety-rated says nothing about its channels, which is not "no".
- **Safety says nothing about how well the function is made.** The safety level reached (SIL, PL), which two channels
  watch one device and which output pulses test an input belong to the safety function, not to one channel, and are not held.
- **A safe state the part fixes cannot be changed**, as on a safety channel that is a digital output.
- **The slot number is stored, never worked out** from the order: makers start at 0 or 1, and some number the CPU and
  some do not.
- **Terminal texts come from the part.** They are not counted from the channel number: on some parts input 2 is not
  beside input 1.
- **Input start and output start are separate.** An address or PLC variable is used once across all the nodes of one CPU.

## A slot on a page

- **Every terminal is 20 mm from the next**, a supply and a common too, whatever the slot. The wires of one slot then line up with
  those of any other.
- **A dividing line goes between channels only.** The terminals of one channel are one group: one of a digital input, a relay
  output with its own common, four of an analogue input. A common of several channels is the last of their group.
- **The symbol is in the middle of the channel's terminals.** A relay output's is a make contact, drawn from its terminal to its common.
- **A slot too long for a sheet goes on to a further one**, never in a second row, and never inside a channel. Each sheet says where the
  rest is.
- **Inputs have their terminals on top and outputs at the bottom.** The project can say otherwise, and a slot can be turned over
  on its page. A slot with both goes by its inputs.
- **The numbers of its wires stand in one row**, unless the project or a person says otherwise.

## Supplies through the rail

A supply group is a name, the channels it feeds and the terminals it is wired to. One with channels and no terminal is fed through
the rail: from the nearest slot before it in the node with a group of the same name, which may be fed through the rail itself. It is
drawn as no point; the slot says where its supply comes from, and the PLC nodes page has the whole chain.

Two things the stored groups cannot say, so nothing says them for you:

- that a slot which has supply terminals is fed through the rail all the same, and its terminals are left free or pass the supply on;
- that two groups of different names are one supply. A group is known by its name only.

## Counting

One rule for each count, on screen, on the page, in the CSV and in what a command answers.

- **Slots used** is the number of different places in the node with a slot in them, of the number the node has. The
  limit is of the places beside the CPU or coupler, as a maker's limit on a node's I/O is, so that slot is never counted: a full
  node reads 32 / 32. Two slots in one place count once, and one outside the node's range is not counted; each has its
  check.
- **A channel is used** when a wire joins any of its terminals to something else; **reserved** when none does but it has
  a description or a PLC variable; **not used** when it has neither and is marked not used; **spare** otherwise. A channel
  marked not used that has a wire or a name on it stays used or reserved. A check on a channel does not change which it is.
- **Not used is said only where there is one**: `0 used, 4 reserved, 3 spare, 1 not used`. It is not spare, so nobody
  counts on it for a later signal.
- **Only the channels the slot has are counted**, so used, reserved, spare and not used always add up to them. One drawn beyond
  the slot's channels has its check.
- **A CPU or a coupler has a slot number like any other slot**, on screen, on the page and in the CSV.

## Addresses a slot proposes

Every address can be typed; this is what is proposed before one is.

- **Inputs and outputs have a start each**, and each kind of digital channel counts from bit 0 of its own. A slot with
  four inputs and four outputs proposes `I0.0` to `I0.3` and `Q0.0` to `Q0.3`.
- **A slot whose channels are each set as an input or an output** goes by the channel's place: channel 4 is bit 4,
  `I0.4` or `Q0.4`, whichever it is set as. Changing one channel then moves no other.
- **The slot's channel groups tell the two apart.** Groups of one kind each are the first; one group holding channels of
  several kinds is the second. A slot starts as the first; the second is picked in its Properties.
- **Values come after the bits of their direction**, in the order of the channels, and a value of two bytes or more
  starts on an even byte. A slot with such values starts on an even byte too, unless its start is typed.

The reasons, from the makers' public documents:

| What | Where it is said |
| --- | --- |
| Inputs and outputs of one module each count from bit 0, with a start address each | Siemens, S7-1500 digital module DI 16x24VDC / DQ 16x24VDC manual (6ES7523-1BL00-0AA0), address space |
| A channel usable as input or output keeps its number in both | Beckhoff, EP2338 product page: eight channels, each an input or an output without configuration |
| Inputs and outputs each numbered from 0 within their module | Schneider Electric, Modicon M221 programming guide: `%Iy.z`, `%Qy.z` |
| Separate input and output address areas on a combined module | Phoenix Contact, AXL F DI8/1 DO8/1 product page: one byte of each |

Not confirmed in a maker's manual: that a word must start on an even byte. It is the usual advice, because `IW1` shares a
byte with `IW0` and with `IW2`, but an odd start is accepted. Also not confirmed: what each maker's own software proposes
after a slot of an odd number of bytes.

## The words

Say **node** and **slot**. "Rack", "station", "card" and "module" are the makers' words for them and are not used for
them in the app, except inside a maker's own part name or description.

A **terminal** here is a wiring point, as on a terminal strip. Beckhoff calls a whole slot a terminal; ECAD does not.
