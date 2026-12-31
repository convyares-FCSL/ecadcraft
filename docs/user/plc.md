# PLC nodes, slots and signals

ECAD keeps a PLC as devices: a **node** is a collection of numbered **slots**, each of one **PLC type** (`CPU`, `DI`,
`AO` …), and a slot has **channels**. The CPU or bus coupler is a slot like any other, with its own number, part, terminals
and channels; the node itself has a tag, a location and a function, and nothing to buy or wire. Every channel has an address, a pin per role, a
description, a PLC variable and a safe state. The node overview, the I/O list and the PLC pages are read off
the project; nothing on them is stored.

Words used here are in the [glossary](../reference/glossary.md).

## Nodes and slots

1. Place a CPU from the Symbol library (search `rack`, or `plccpu`). It starts a node (`-N01`) and is its slot 0
   (`-N01S00`). A bus coupler (`plcim`) starts a remote I/O node of its own in the same way. A tag typed while placing
   either names the node. While the project has one CPU, a new coupler
   belongs to it: see [The CPU of a node](#the-cpu-of-a-node). No page is added by itself:
   while the book has no **PLC nodes** page, the place line says where to add it (**PLC ▸ PLC ▸
   Add to project**, see [Pages](pages.md#generated-pages)).
   To draw a CPU as your part looks, use **Edit symbol** on the built-in one in the Library, label its connection
   points as the part's terminals are printed (`X1 P1`), and place that symbol: one placement makes the CPU, with those
   terminals, and its node.
2. Place a slot's body (search `card`: `plcdi`, `plcdq`, `plcai`, `plcao`, `plcrtd`, `plciol`, `plcps`,
   `plcpm`, `plccm`). ECAD asks **Node** (the node of the last slot placed, else the only node; `None`
   for no node) and **Slot** (the next free one): Enter, Enter takes both. A number already taken is refused
   with the slot that has it and the next free number.
3. A slot in a node is tagged by its node and its number, `-N01S02`. To print a node's first slot as the node alone
   (`-N01` for `-N01S00`), untick Settings ▸ Standards ▸ PLC ▸ **Show the first slot's number on the drawing**
   (`setdefault {"key": "plc.slot.first.show", "value": "no"}`). It changes the pages only: lists, files and commands always
   have the full tag.

### Place a slot

**PLC** in Draw ▸ Home (or Draw ▸ Place) puts a slot on the open page with its channels, each terminal one step of the grid from
the next. Its card has:

| Line | What it does |
|---|---|
| **Place** | **Slot**, or **Node** for the node's overview ([A node on a drawn page](#a-node-on-a-drawn-page)) |
| **Node** | The node whose slots are listed. **No node** lists the slots in none |
| **New node** | **CPU** or **Bus coupler**: makes the node with its first slot |
| The slots | Each with what it is, and at the right the pages it is drawn on, `Not drawn`, or the channels still to place. Click the one to put down |
| **New slot** | The list of types the PLC workspace has, and beside it the new slot's **Channels**: type how many (`32`), or how many of each kind (`4 DI, 2 DQ`), before you pick the type. Empty, it has the usual number for its type. The new slot is the one on the pointer |
| **Points** | The first and the last channel that go down. At first, those one sheet takes. The line under it says which stay to be placed |
| **Terminals** | **At the top** or **At the bottom**: turns the slot over before it is placed |

The slot follows the pointer as it will stand; the click is where its first terminal goes. While channels are left, they are on the
pointer next: click again, or press Esc and place them later, on this page or another. Each click is one step to undo, and a new
node or slot is a step of its own.

A terminal that comes down on the end of a wire takes it, and one that comes down on a wire cuts it, as a symbol does: draw the wires
first, 20 mm apart, and put the slot on their ends. A wire that ends beside a terminal is not joined and stays an open end.

At the prompt: `N` for the node, `S` for the slot by its tag, `P` for the points (`4-11`, or `All`), `F` to flip, `A` for a new slot,
`NewNode` for a new node, and `Overview` for the node itself.

**Channels** in Properties changes how many channels a slot has later. A type without channels, such as a power supply, is not made while
a number is typed.

### A node on a drawn page

With **Node** chosen at **Place**, **PLC** puts a node down as its overview: its slots side by side, each with its number, its type,
its tag and the page it is drawn on, as the **PLC nodes** page draws them. The card lists the nodes, each with the page its overview
is on or `Overview not drawn`. Click one, and then the page, where the top left corner of the first slot goes; the node's heading stands above it. As many slots stand in a row
as the page is wide.

The overview follows its node: a slot added, moved, renamed, wired or drawn elsewhere shows at once. It is not a symbol of the node
and joins no wire. A click takes the whole of it, to move or erase, and shows the node in Properties; its tiles are changed in the
node, not one by one. Erasing it leaves the node as it is, and deleting the node takes it away. Copying a page leaves it out.

The tag is the same everywhere: on the drawing, in every list and in what a command answers, and a command takes it too.
It is the node's tag and then the **Slot name in its node** (`plc.slot.name`, `S{slot_number:02}`), so it follows when the
slot moves or its node is retagged. A slot in no node has a tag of its own (`-A03`). To tag every slot by its own tag,
pick `own` for Settings ▸ Standards ▸ PLC ▸ **A slot is tagged by**
(`setdefault {"key": "plc.slot.tag", "value": "own"}`); a slot then has a caption under its body, `-N01 slot 2`.

Moving a slot to another number shifts the automatic addresses of the slots after it; the echo says how
many change. Deleting a node keeps its slots and takes them out of it in the same step
(`Deleted -N01; 6 slots are now in no node.`); undo puts both back.

A slot has one PLC type, picked from a list wherever it is set:

| Group | Types |
|---|---|
| Inputs and outputs | `DI`, `DQ`, `AI`, `AO`, Mixed, `IOL` (IO-Link) |
| Position, measurement and drives | Position, Measurement, Stepper drive, Servo drive, DC motor drive |
| Supply | `PS`, `PM`, Potential distribution, Fusing |
| Other | `CM`, Safety logic |
| Last | **Custom**, with a name of your own |

Type in the list to narrow it (`safe`), move with Up and Down, and press Enter to pick. For one of your own, type its
name and pick **Custom**. An RTD or thermocouple slot is an AI slot whose
channels carry that signal. A type with no symbol of its own is drawn with a slot body with `L+` and `M`, and reads as
what it is. Once drawn, a slot can change only among the types whose body has those terminals; drawn nowhere yet, to any
of them. A mixed slot, a drive, safety logic and a type of your own keep every channel as it is.
The type does not decide what each channel
is: [each channel says so itself](#a-channels-signal). It keeps its channel count, drawn or not; a
type without channels is refused while a channel is in use or described. A new slot takes the project's channel count for
its type (16 for DI and DQ, 4 for the others; 8 DI and 8 DQ for a mixed one; none for a drive, safety logic or your own type) when it is placed. **Channels** in its Properties, or
`setprop {"device": "-N01S04", "key": "plc.channels", "value": "8"}`, sets how many it has, or how many of each kind:
`4 DI, 2 DQ, 2 AI`. Fewer is refused, naming the channels,
when one of those left out is wired or has a description, a PLC variable or a typed address.

## Channel points

A channel's **points** are the terminals one channel has on the hardware, in the order its cell draws them.
Which points a channel has follows from **the signal it carries**, never from the drawing. A cell draws exactly its
channel's points, 20 mm from one to the next. Every other terminal of the slot, a supply or a common, is one such step from
the terminal beside it too, so the wires of one slot line up with those of any other:

| Channel | Points |
|---|---|
| Digital input | `in` |
| Digital output | `out` |
| Analogue input, current or voltage | `U+` `U-` `Uv` `I+` |
| Analogue input, RTD (`Pt100`, `Pt1000`, `Ni100`, `Ni1000`) | `I+` `S+` `S-` `I-` |
| Analogue input, thermocouple | `+` `-` |
| Analogue output | `+` `-` |
| IO-Link port | `C` `RES` `US` `M` |

A position or measurement channel has no cell yet: it is in the lists, and is not drawn.

## Terminals of a slot

What is printed beside each terminal, which common a channel is on and which supply feeds it come from the slot's part, not
from its channel numbers. ECADCraft has no manufacturer's data of its own: give the terminals once, and the project keeps
them for that Manufacturer Part No, for every slot of it.

In the slot's Properties, **Set terminals…** opens a table to type in or to paste columns into, a line for each terminal:

| Column | Takes |
|---|---|
| Terminal | The text printed on the part: `1`, `X1.3` |
| Use | `signal`, `supply out` (a sensor's supply, a test pulse), `common`, `shield` or `supply in`; left out: `signal` |
| Channels | The channels it serves, by the numbers the slot shows: `0`, `0-3`, `1, 5` |
| Supply group | For a `supply in`: the name of the channels it feeds together |
| Point | The point of the channel's cell it is drawn at (`U-`); left out, a signal is at the first |

A single column is each channel's signal terminal, in channel order. **Keep for its part** keeps them for the part;
**Set on this slot** sets them on this slot alone, over its part's. An empty table takes them away. **Terminals** says where
they come from: **From its part**, **Set on the slot** or **Counted** (the pins of [Channels](#channels), counted from the
channel numbers, which is what a slot has until somebody says otherwise).

A made-up safety input, two channels with a test pulse each and two supply groups:

```
1   signal      0
2   supply out  0
3   signal      1
4   supply out  1
9   common      0-1
A1  supply in   0    A
B1  supply in   1    B
```

- Channel 1's point is then `:3`, not `:2`, on the drawing, in the wiring and in every list. Giving the slot another part,
  or changing the terminals, moves the labels in the same step; the wires stay.
- Every terminal is a point a wire lands on. A supply out, a common, a shield and a supply in stand on the slot's edge
  like the channels, with their text, what they are for and the channels they serve.
- One that serves a single channel (its supply out, its shield, a relay output's own common) is drawn after that channel's
  points, with the channel. A
  wire that crosses the line of **PLC channels** there lands on it.
- One that serves several channels (a common, a group's supply) is one point in the project. A common is drawn after the last of
  its channels; a supply after the slot's last channel. On the slot's other pages the cell of its first channel says where it is, `9 common 0-3 (11-B-2)`, as a
  contact says where its coil is. Until it is drawn the cell says `9 common 0-3`.
- **Terminals not drawn** in the slot's Properties lists what is left, and **Draw them on this page** draws it: beside
  its channel where there is room, else at the right of the slot. `place` draws the next one
  at a place of your own (`{"symbol": "chterm", "at": [200, 180], "device": "-N01S04", "pin": "9"}`).
  With no slot named it asks for one while a slot has terminals left to draw; when none has, it starts a new slot, as a
  channel symbol does.
- A page made for the slot draws them all, and leaves out the general body with its `L+` and `M` when the part says what its
  own supplies and commons are.
- A supply group with channels and no `supply in` is fed **through the rail**, from the nearest slot before it in the node that
  has a group of the same name. No point is drawn for it. The slot says where it comes from, `24V supply: -N01S01 11-C1`, and
  the [PLC nodes](#plc-pages-and-lists) page says where it is wired and which slots it goes on to. A line of the table gives
  the channels such a group: `1  signal  0  24V`.
- They stand in the **Terminals** column of the PLC page and the **Terminal** column of the I/O list too, for a channel that is
  not drawn too. The I/O list's CSV says in **Terminals** where they come from.
- Where the slot's supply points have the names of its `supply in` terminals, an output counts in the load of its own
  supply group only.
- A common is the return of its channels: a cable core that lands on it with no potential of its own counts as the return
  in the supply and the volt drop. A potential typed on the wire wins. A relay output's common feeds its channels, so it is
  no return: what they switch counts in the [current](power.md#current) of what feeds that common.
- A common with no wire while a channel of it is used is a row in
  [Checks](checks/plc.md#plc-common-with-no-wire).
- By command: `plcterminals {"slot": "-N01S04", "rows": "1;signal;0\n2;supply out;0", "for_part": true}`; `rows` null takes
  them away, and the slot alone answers what they are and which are not drawn. `plcterminals {"slot": "-N01S04", "draw": ["9"], "at": [200, 180]}`
  draws terminals; an empty `draw` takes every one that is left.

`U+` is the voltage input, `U-` its return, `Uv` the sensor supply, `I+` the current input; `S+` and `S-`
sense an RTD that `I+` and `I-` feed; an IO-Link port's `C` is its communication point, `RES` reserved, `US` its
supply and `M` its ground. A cell lands its first point on a single wire. A point's role is stored with it (its key, `.3.U+`); its pin comes from
the slot's pin layout, below. Not channel points: the slot body's own supply (`L+`, `M`) and the pins' numbers.

## A channel's signal

Each channel is one kind of channel (DI, DQ, AI, AO, IOL, Position or Measurement) and carries one signal, by its exact
name. A slot's channels start with their slot's; any one can have its own, so a slot can mix inputs and outputs.

| Kind | Signals |
|---|---|
| DI | `24 V`, `48 V`, `120 V AC`, `230 V AC` |
| DQ | the same, and `relay` |
| AI | `4..20 mA`, `0..20 mA`, `0..10 V`, `-10..10 V`, `0..5 V`, `Pt100`, `Pt1000`, `Ni100`, `Ni1000`, `Thermocouple B`, `E`, `J`, `K`, `N`, `R`, `S` or `T` |
| AO | the currents and voltages |
| IOL | `IO-Link` |
| Position | `Encoder`, `SSI`, `Counter` |
| Measurement | `Power`, `Vibration`, `Strain gauge` |

Any other signal is yours to name, after `custom:` (`custom: 0..50 mV`). Pick a channel's **Channel type** and **Signal** in the
channels table (double-click the cell, or press Enter on it). The signal list has only what that type of channel
carries, an analogue input's in groups (current and voltage, RTD, thermocouples); type to narrow it, and pick **Custom**, last, for a
name of your own. To set several channels together, pick their rows (Ctrl or Shift and click) and click the cell on one of
them; a signal goes to those of its type. By command:
`plcchannel {"slot": "-N01S01", "channel": 6, "kind": "AI", "signal": "Pt100"}`, and for several
`plcchannel {"slot": "-N01S01", "channels": [4, 5, 6], "kind": "DQ"}`. The signal of every channel of a slot at
once is `setprop {"device": "-N01S04", "key": "plc.signal", "value": "0..10 V"}`, where they are all of one kind.

A channel already drawn whose kind changes stays as drawn, and Checks says so.

**Its range.** What the value of an AI, AO, Position or Measurement channel stands for: **Min**, **Max** and **Unit** in the
channels table, `0`, `10` and `bar` over `4..20 mA`. Type the whole of it in any of the three, `0..10 bar`, or each in its
own; on picked rows it goes to every one that can have a range. The **Unit** list has temperatures, pressures, flows and the
like, narrowed as you type, and ends in **Custom** for a unit of your own. A Pt100 or a thermocouple can have one as well, or a
unit alone. What is left blank stays blank. A range can run downwards (`100..0 %`), for a signal that acts in reverse. Checks says so where the minimum and maximum are the same. By command:
`plcchannel {"slot": "-N01S04", "channel": 0, "range": "0..10 bar"}`, or `min`, `max` and `unit` apart; a unit of your own is
`custom: pulses`, and `null` clears it.

**Its safety.** A channel of a safety-rated slot is a safety channel. Where the part has both kinds, pick **Safety** or
**Standard** for the channels that differ from their slot; **As its slot** takes that back. By command:
`plcchannel {"slot": "-N01S04", "channels": [6, 7], "safety": "standard"}`, or `safety` or `slot`.

A slot of several kinds is said by what it has, `4 DI, 2 DQ, 2 AI`. Its inputs and its outputs are addressed apart, each
from bit 0 of its own first byte (`I0.0`, `Q0.0`): the bits first, then the values, from an even byte. Where each channel
of the part can be set as an input or an output, pick **By the channel's place** under **Channel addresses** in the slot's
Properties, in place of **Each kind from bit 0** (`setprop {"device": "-N01S01", "key": "plc.groups", "value": "by_place"}`, or `separate`): channel 4 is then
bit 4 whichever it is.

**Not used.** Tick **Not used** on a channel nothing will be wired to (`plcchannel {"slot": "-N01S01", "channel": 7,
"not_used": true}`), or pick the channel, or several of one slot, and press **Channels ▸ Not used** in the ribbon; the same
button takes the mark off. It then reads `Not used` where a spare one reads `Spare` (Settings ▸ Content ▸ PLC, **Text under a
channel marked not used**), and none of the checks on a channel is raised for it. With a wire, a
description or a PLC variable on it it still counts as used or reserved; with nothing it is counted by itself,
`0 used, 4 reserved, 3 spare, 1 not used`.

## Channels

Channels are drawn as cells: `chdi`, `chdq`, `chai`, `chao`, `chrtd`, `chtc` (thermocouple), `chiol`, or
the compact `di` and `do`. Cells of one slot on one line read as the slot: they form one box (across a gap too, unless another slot's
cells sit in it), with the slot's name
block bottom left and its type (`DI 16`) bottom right. The box draws its top edge as one line from end to end. A dividing line
stands between two channels, never inside one: a channel's own terminals are together, and a common that several channels share is
the last of their group. The channel's number is at the left of its terminals; its address and its symbol are in the middle of
them. A relay output is a make contact between its terminal and its common; outputs that share a common hang on one line from
it. A cell outside any box (turned 90°, or with the frame hidden) draws its own share. A slot body is one power cell with `L+` and `M`;
placed at the end of the cells it closes the box.

- **Channel…** (Draw ▸ Place) places channels as a fence: a line across wires puts the
  slot's next channels on them, those wired like the first of them. A cell with N points takes N consecutive wires crossed, one per point, when
  they are 20 mm apart; otherwise each wire gets a cell of its own, landed on its signal
  point (its first: `C` for IO-Link), or on the point named with `point`. A new slot takes the `signal` its
  channels carry with its `plc_type` (`{"plc_type": "AI", "signal": "Pt100", …}`). Cells closer together than
  a cell is wide (20 mm for DI and DQ, 80 mm for AI and RTD) are refused before anything is written, saying
  both ways out: the cell's width between wires, or N wires 20 mm apart per cell. The same tool draws a slot's remaining channels as spares, each with the cell of its signal,
  continuing the line of its cells on the page, turned as they are, inside the same box, spaced as its last two cells
  are, or at the `pitch` given (`plcchannels {"slot": "-N01S01", "rest": true, "pitch": 50}`; at least a cell's width).
- **Draw the missing channels** in the slot's Properties does the same on the open page. Channels go down as far as the right side
  of the frame, and the rest stay: `Drew -N01S03 channels 1–3 (3 spare). Still to place: channels 4–7.`, and `4-7 to place` in Properties. Open
  another page and press it again: they go where a page made for the slot has them. When not one channel fits, or something is
  drawn in that place, nothing is drawn and it says why. **PLC** in Draw puts them where you click. One Undo takes back one press.
- Cells are turned 180° (the box above them) where their wires run down, so an output slot's texts stay clear
  of its wires. A cell placed into a slot without a rotation takes the rotation and line of that slot's cells
  near it, so it joins their box.
- **Flip**, on the right-click wheel of any cell of the slot and in the search, turns the slot over on that page: its terminals go
  from the top edge to the bottom one, or back. See [A slot turned over](#a-slot-turned-over).
- Each cell shows its channel number, its address and its description written upwards under it; a
  drawn spare reads `Spare`. The channel number hides on its own, leaving the pins, on a cell, a slot, a page or
  the project: `showtext {"kind": "channel_number", "show": "no", "device": "<slot id>"}`.
- A slot made by its first cell takes its channel count then:
  `place {"symbol": "chtc", "at": [40, 95], "channels": 8}` numbers channel 0 `1`/`9`. `plcadd` takes `channels` and the
  `signal` its channels carry: `plcadd {"plc_type": "AI", "signal": "Thermocouple K", "channels": 8}` makes an AI slot
  drawn with `chtc` cells.
- A channel point's label is its **pin** (`-N01S01:4`): the text printed on the part, where the slot has its
  [terminals](#terminals-of-a-slot), else numbered for the slot's channel count: role by role (on 8
  thermocouple channels, every `+` is `1`–`8` and every `-` is `9`–`16`), or
  channel by channel with the project default **Pin layout of a slot**, or the slot's own
  (`setprop {"device": "-N01S01", "key": "plc.pins", "value": "channel"}`).
- A slot that grows is numbered as if it had been made that long, whichever cell came first: raising its count, or
  drawing a channel beyond its count (Checks then offers to raise the count), moves the pins the layout gave its
  other channels, in the same step. A pin typed by hand (`plcchannel … "pins"`) stays, and no other pin takes its
  number. Changing the pin layout never moves a pin already drawn. The slot's tag, channel texts and addresses never move with it.
- A wire on a channel that goes on through the slot to another point is kept, never cut, and listed in
  Checks.

## Addresses

Addresses are automatic by slot and channel, over all the nodes of a CPU, in the project's **Address style**:

| Style | Example |
| --- | --- |
| `byte.bit` (built in) | `I2.3`, `IW4` |
| `iec` | `%IX2.3` |
| `percent` | `%I0.0`, `%IW64` |
| `slot` | `I:3/04` |
| `none` | no address |

A value is written by its width: `IB4` one byte, `IW4` two, `ID4` four. One of any other width, as an IO-Link port of
eight bytes, is written by its first byte (`IB4`).

A slot can have its own style over its node's, so one slot prints its addresses where the rest show none:
`plcaddress {"slot": "-N01S04", "style": "slot"}` (`null` follows the node's again).

A slot's style is also in its Properties, **Address style** (its node's first, then each style by an address it writes).

A whole node is addressed in one go in its Properties, under **Addresses** (**Node ▸ Addresses** on the ribbon goes there):
**Address style**, **First input byte** and **First output byte**; where the node sets none, it goes on after the CPU's nodes before it, and
the first counts from the project's. What would change is listed before it does, slot by slot (`-N01S01: I2.0 – I2.7 → I6.0 – I6.7`); **Change addresses** makes it, in one step, and
**Cancel** leaves everything as it is. An address typed by hand stays, and the list says how many do; tick **Replace
them too** to have them follow like the rest. A slot with a typed **First input byte** or **First output byte** stays where it is. An address that two channels of the CPU would share is named in the list, and
is a row in Checks (**Address given twice**) for as long as they do. `%I2.0` and `I2.0` are the same address.
`plcaddress` does the same: `dry_run` says what would change (`slots`, `typed`, `twice`) and writes nothing, and
`clear_typed` takes the typed addresses off too.

A typed address wins and shows `*` in lists. Fixing a whole node's addresses keeps them where they are
when slots move. The first input and output byte, bytes per analogue channel and per IO-Link port are
project defaults (Settings ▸ Standards ▸ **PLC**).

### The CPU of a node

A node with a CPU belongs to it. A node with a bus coupler names the CPU it belongs to: its **CPU**, in its Properties
under **Network connections**, is that CPU's node (`-N01`). A new coupler names the project's CPU while there is
only one. Left blank, the node is on its own.

The nodes of one CPU are one PLC:

- Their automatic addresses follow one another: the CPU's own slots first, then the other nodes by tag. A node with a
  **First input byte** or **First output byte** of its own counts from there.
- Checks finds blocks that overlap, an address given twice and a PLC variable given twice between any of them.
- A tag table goes out and in for the CPU with all its nodes.

Deleting a CPU leaves its other nodes on their own. `setprop {"device": "-N02", "key": "plc.cpu", "value": "-N01"}` says
the same; `none` leaves it blank.

## The PLC workspace

The **PLC** workspace (Ctrl+4) has two tabs, **PLC** and **Network**. The PLC tab is three panels, from the
node down to its channels. Each panel has a grip at its head's left (drag it up or down to reorder the
panels) and **…** at its right (**Move up**, **Move down**, **Fold**); the arrangement is remembered.

- **Node**: one small tile per node (its tag, its CPU or coupler, where it is and its slots' network addresses),
  then **Add a node**, which asks what its first slot is: **CPU** or **Bus coupler**. It is added on no page and listed under
  **Not on a page yet** until [**Add to project**](#add-slots-to-the-project) draws it. Pick a node to see its slots. An arrow at each end pages along when there are many.
- **Slots**: one tile per slot of the picked node, by number, its CPU or coupler included, and the next free slot last.
  **Add a slot** on the free slot (or **Add slot** on the ribbon) opens the list of PLC types and puts a slot
  of the one picked there on no page. Until it is drawn its **PLC type** in Properties can change to any other: it keeps its
  channels, or says why it cannot (a power supply has none).
  A tile has the colour of its PLC type down its left edge, and shows the slot number, the tag, its description, what
  it is (`16 outputs, relay`) and one square per
  channel, eight a row: filled when used, outlined when spare or not used, tinted when reserved, red while [Checks](checks.md) has
  an open row of that channel: not one that is ignored, nor of a check that is off. A slot with more than 16 channels ends in a count of the rest. The mark beside the tag goes to
  the slot's page, or asks to add it to the project when it is not drawn yet. Ctrl+click picks more slots, Shift+click all
  up to the one clicked: **Duplicate**, **Delete** and **Add to project** then take them all. **…** ▸ **Two rows** lays a long node out
  in two rows. The head line says how many slots are used of those the node has beside its
  CPU or coupler: a full node of 32 reads `32 / 32`.
- **Channels**: every channel of the picked slot, spare ones too. **Address**, **PLC variable**, **Description** and
  **Safe state** are set here (a safe state is typed as its word); **Channel type** (what
  the channel is, `DI`, whatever its slot's type) and **Signal** are
  picked from lists, and **Not used** is ticked: see [A channel's signal](#a-channels-signal); **Drives** shows the end device the channel reaches through terminal blocks and connectors, and
  **Page** goes to where the channel is drawn. Rows that do not fit go on further pages, chosen under the
  table. **Min**, **Max**, **Unit** and **Safety** are set here as well, as that part of this guide says. **Safety** reads `Safety` or `Standard`,
  the channel's own or else its slot's, and is blank where neither the slot nor the channel says: blank is not "no".

**Properties** follows the level picked last:

- A **node** shows its tag, description, location and function, its slots' **Network connections** and, with a bus coupler,
  its **CPU** (typed here), its [addresses](#addresses) and what it holds. **Slot limit** and **First slot** (the number it counts from) are typed here too. A node has no part
  and no symbol: they are its slots'.
- A **slot** shows the same layout as any device: **Identity** (**Tag**, **Description**, **PLC type**, **Channels**, **Channel addresses** for a slot of several kinds, **Safety**,
  **Node**, **Slot**, **First input byte** and **First output byte** (those the slot has), each typed as `%Q4.0` or `4`, empty for automatic, **Address style**, and **Backplane current drawn** or, on a CPU or a coupler, **Backplane capacity**), **[Test pulses](wires.md#test-pulses)** when it has a safety channel, **Parts (BOM)**, **[Network connections](devices.md#network-connections)** (above all the others on a CPU, a coupler and a communication slot, which come with one) and **Symbol** (how
  many of its channels are drawn, a go-to, those still to place, and [**Draw the missing channels**](#channels)). Tick **Safety-rated** for a safety-rated
  slot; unticked is "not stated", not "no". When its part (the library symbol it is made from) states it, the row
  reads **Safety-rated**, `from the part`, and cannot be taken off here.
- A **channel** has no panel of its own: it is a row of its slot, set in the Channels table, and Properties
  shows the slot.

The ribbon's **PLC** tab has a group for the node in view, **Node**, and one for the slots picked, **Slot**. Each has **Add**, **Add to
project**, **Duplicate**, **Delete**, **Import** and **Export**, and Node **Go to**. In the panel under its name Node has **Addresses** too, and Slot **Go to**, which the
mark on its tile does as well, and **On panel**. The hover of an
Import or an Export says what it is:

| | In **Node** | In **Slot** |
| --- | --- | --- |
| **Import** | [The PLC variables of its CPU](#plc-variables-in-and-out) | [An I/O list](#import-an-io-list) |
| **Export** | The same variables, as a tag table | The channels shown, as CSV or Excel |

After them: **Make PLC variables**, with **Not used** in the panel under **Channels** as it has a tick in the table; the group **PLC link** for [the names of your own PLC](#the-names-of-your-own-plc); **Columns** and **Labels**. The
**I/O list** tab has the same **Import** and **Export**.

A right-click on a node or a slot has the same: on its tile, in the Device browser and in Devices.

| | On a slot | On a node |
| --- | --- | --- |
| **Go to** | The first page it is drawn on | Its overview on a drawn page, else the PLC nodes page, else its first slot that is on a page |
| **Properties** | Shows its Properties | The same |
| **Add to project** | [Asks which slots](#add-slots-to-the-project) get their pages | Adds a page of the PLC nodes and shows it |
| **Duplicate** | A copy with the next tag and addresses of its own | A copy of the node with its slots |
| **Delete** | Goes at once, and one undo brings it back | The same; its slots stay, on no node |

With several slots picked, the menu of one of them is for all. What does not apply is grey, and its hover says why.

**Duplicate** (Ctrl+D, for what was picked last) copies the slot to the next free slot of its node, with the next tag and on no page yet. The copy has
the same PLC type, channels, signals and part; its channels' descriptions, addresses, ranges and PLC variables stay with the
first one. A node's copy takes its slots with it, and has no network address or start bytes of its own yet. **Delete** on a
node leaves its slots on no node. It has no key here: with a channel picked, Del would take the whole slot.

The **Network** tab draws every device that is on a network, PLC slots and others alike, by the network it is on, over a
table of the connections (device, type, location, network, address, ports, cables, the page it is drawn on, slots of its node). A device on two networks is
under both. A click on a slot's picks its node, and on another device's goes to its symbols. Nodes on no network come last.
Under each network are what its cables make of it (a line, a ring, a star) and a line for each cable. Cables are added at the
ports, in a device's [Network connections](devices.md#network-connections).

The ribbon's **Network** group acts on the row picked in the table, or on the node shown. **Add network** adds a
connection, for a node to its CPU or bus coupler, and goes to its **Network** in Properties; **Network cable** goes to the first
of its ports with no cable, or to **Ports** while none is named; **Addresses** goes to its address.

A channel with a wire on any of its terminals, its sensor supply included, is **used**; with no wire but a description
or a PLC variable, **reserved**; with none of them, **not used** when it is marked so, else **spare**. The workspace, the PLC nodes and I/O list pages and the
CSV count them the same way, over the channels the slot has.

**PLC variables** are unique within one PLC, ignoring case: a duplicate is refused
(`PLC variable "Valve_Inlet" is already -N01S02 channel 2 (%Q2.2).`). **Make PLC variables** fills the empty ones of used and
reserved channels from their descriptions (`Inlet valve open` → `Inlet_valve_open`), made unique with
`_2`, `_3`.

**Safe state**: a digital output defaults to `Off`, an analogue output to `Hold`; type `On`, `Off` or `Hold`, or for
an analogue output `Hold`, `Min`, `Max` or a value (`4 mA`). Inputs have none. A safety-rated digital output slot
(**Safety-rated** in its Properties, or `setprop {"device": "-N01S04", "key": "plc.safety_rated", "value": "yes"}`)
switches off, and nothing changes that (Off is the fixed safe state of every one): its channels read `Off (fixed)`,
whatever was typed before or the project's default says, and another value is refused. A channel of it stated to be **Standard**
is set as any other output.

## The names of your own PLC

While a TwinCAT program is connected its variables are offered where you give a channel its **PLC variable**, and a name that the program does not have is
marked. No value is read or written here: for that see [Your own PLC program](simulation.md#your-own-plc-program).

1. On the **PLC** tab press **Setup** in the group **PLC link**, say where the program runs, and press **Connect**, as [Connect](simulation.md#connect)
   says. After that **Connect** in the ribbon is enough.
2. **Connect** matches the names that are clear: a channel with no variable, or with one the program does not have, gets the one that is like its
   description. All channels of the project are looked at, drawn or not. A line says how many, and which: **Undo** takes all of them back in one step, and
   **Show** goes to them one after the other.
3. The line over the panels says how the names stand: `Connected`, `124 names`, `3 of 9 channels are not in the PLC`. The 9 are the channels that have a
   variable. It also counts variables of the wrong type, as a digital channel takes `BOOL` or `BIT` and an analogue one a number, and those that are a constant.
4. Such a name is orange in the list. Point at it to read why. **Match names** in the line goes to the next one and opens its list.
5. Click a **PLC variable**, or the arrow beside it. The free variables that fit come first, the likeliest on top. Those that another channel has are grey,
   with its address. For a name that is not there type it whole and press Enter. A spare channel can be given one too.

The **I/O list** tab offers and marks the names in the same way. Without a connection it is read only.

- It is one connection for this workspace and Simulation: connected in one is connected in the other. It stays until **Disconnect**, or until the project
  is closed. When the PLC goes away the line says so, and it connects again by itself.
- **It is no check:** what the PLC has is known only while you are connected. It is on no page, in no release and not counted in Checks.
- Safety channels are not compared, as their program is one of its own, and neither are IO-Link ports, position and measurement channels.
- While **PLC live** is on in Simulation no name can be changed. It ends when you leave Simulation.

## Import an I/O list

An I/O list kept in Excel fills the channels, before or after anything is drawn: **Slot ▸ Import** on the ribbon, or
**File ▸ Import a list…** with **One row is ▸ A PLC channel**. It is looked at first and imported in one step to undo, as
a [device list](devices.md#import-a-device-list) is.

What a list can have: Node, Slot, PLC type, Channel, Address, PLC variable, Description, Signal, Range and Safe state of
the channel; Tag, Symbol, Function and Location of the device it is for.

- **Which channel:** its Slot and Channel, and its Node when the project has several; or its Address, when the row names
  no slot. The preview shows it as node / slot / channel.
- **A slot the node has not** is added when its rows give one PLC type (`DI`, `DQ`, `AI` …). The preview lists the slots it
  adds, with their channels. Rows of one slot that say different types add nothing: add that slot first.
- **A node** is added by a row with its tag, the PLC type `CPU` (or `coupler`) and no Slot, together with that CPU or
  coupler as its slot 0.
- **The device** in the Tag column is made when the project has not got it, and waits to be placed. A channel with no
  description of its own takes the device's tag, so the drawing says what is wired to it. ECAD reads which device a
  channel belongs to from the wires, so that is the only place the list's pairing is kept.
- **A row with no slot and no address the PLC has** is not assigned: it says so, and only its device goes in.
- A list never changes the type of a slot or the kind of a channel that is there, and never gives a PLC variable twice.

Typed: `importlist {"path": "C:/lists/io.xlsx", "kind": "io", "dry_run": true}`. What each row and column becomes is set
out in [Importing a list](../design/lists.md).

## PLC variables in and out

- **Node ▸ Export** writes a CSV tag table (`<project> PLC variables.csv`) of the CPU of the node in view, with all its
  nodes; **Every CPU** for all of them. The
  echo counts channels left out (those without a PLC variable). Values a spreadsheet would run as a formula
  (starting `=`, `+`, `-` or `@`, as device tags do) are written with a leading `'`. Export changes
  nothing.
- **Node ▸ Import** reads a CSV of the PLC project's variables (comma, or `;` with a BOM). Each row's channel,
  found by address, takes the row's name as its PLC variable and its comment as its description, in one step. It fills
  the CPU of the node in view; **Every CPU** fills all of them, and is refused when an address of the table is on two of
  them. An IO-Link port is at two addresses, its input's and its output's: a row at either fills it. Where the table names the
  two otherwise, the input's name counts and the output's row is named in the echo, as are rows at an address no slot has. If the result would give two channels of one PLC the same PLC variable,
  nothing is imported.

This is a one-way exchange: nothing of an imported table is kept, and nothing is compared afterwards.

## Add slots to the project

**Add to project** of a slot (on the ribbon, on its tile or in its Properties) asks which slots get their pages. Each choice
says how many slots it is, and how many of those have nothing left to draw; one with none left is greyed.

| Choice | Slots |
| --- | --- |
| **This slot** | The one it was asked for |
| **The picked** | Those picked in the strip, or in the Devices list |
| **Those with no page** | Every slot of the node that no page shows |
| **All of the node** | Those too that a page shows in part: their missing channels are drawn |

**Folder** is where the pages go last; left as it is, they go after the node's last slot page. All pages are made in one step to
undo, a slot drawn already is never drawn twice, and you are then on the first page made.

Typed: `plcpage {"slot": "-N01S01", "with": ["-N01S02", "-N01S04"]}`, with `"folder"` for another folder.

## PLC pages and lists

- **A slot's page** ([**Add to project**](#add-slots-to-the-project), or **Detail page** in Draw ▸ Place): a new page after the node's last
  slot page, titled `-N01S02 DQ 16`, with every channel not yet drawn and the slot body. See
  [How a slot stands on its page](#how-a-slot-stands-on-its-page). A CPU or bus coupler is drawn the same way; a node has no page of
  its own, being only its slots.
- **PLC nodes** (generated): per node its tiles in ink, each slot's tag under it, and its place or `not drawn`. Under a node's
  name, a line for each supply group: `24V supply: wired to -N01S01, on through the rail to -N01S02, -N01S03`.
- **I/O list** (a [report](reports.md#device-list-terminal-list-and-io-list)): one ruled table per slot, to wire and test from. It is
  **PLC ▸ I/O list** on screen, which puts it on its page; its columns, filter, order and place are its own to choose.
  - Over each slot: its node, where that is, its network and address, then the slot: `-N01 · +CP1 · PROFINET Line 1 · 192.168.0.10 ·
    Slot 2 · -N01S02 · DQ 16 · Acme · <manufacturer part no> · 9 used, 1 reserved, 6 spare`; what is not set is left out. One of several
    kinds reads `4 DI, 2 DQ, 2 AI` in place of `DQ 16`. A slot
    longer than a sheet goes on with `(cont.)`.
  - Per channel: **Channel**, **Address** (`*` marks a typed one), **Output address** (a channel with both, such as an
    IO-Link port), **PLC variable**, **Description** (`Spare` for a spare channel, `Not used` for one marked so), **Signal** (after its kind in a slot of several, `AI Pt100`), **Range** (`0..10 bar`), **Safety** (`Safety` or `Standard`), **Safe state**
    (outputs only; `Off (fixed)` where the part fixes it), **Terminal**, **Wire** (the wire number), **Goes to** (each
    device and connection point on the wire, the terminals it passes through included; past eight devices or eight
    terminals on one wire, `and 3 more`) and **Page** (where it is drawn). A channel with several wired terminals has a line for
    each: the terminal, its wire and where that goes. A project with no output addresses, ranges or safety
    channels can leave those columns out in the page's Properties. A long text goes on in the next line of its cell: nothing is cut.
    **Terminal** and **Page** are blank until the channel is drawn.
- **Network** (generated, `newpage {"generated": "network"}`): see [The network page](#the-network-page).
- **I/O test sheet** (generated, `newpage {"generated": "iotest"}`): the same slots under their nodes, to test the panel from
  and sign.
  - Per channel, in address order, a slot's inputs before its outputs: **Address** (both of a channel that goes both ways),
    **PLC variable**, **Description**, **Device** (what its wire ends at), **Terminal**, **Wire**, **Signal** and **Safe state**, then a
    box to tick under **Tested**, and room for **Initials** and **Date**.
  - A slot with an analogue channel has **0 %**, **50 %** and **100 %** too, to write what was read at each.
  - After the last slot, **Signatures**: tested by, checked by and accepted by, each with a name, a signature and a date.
  - Spare channels, and those marked not used, are on it so that every address is tested; untick Settings ▸ Standards ▸ PLC ▸
    **Spare channels on the I/O test sheet** (`setdefault {"key": "plc.test.spares", "value": "no"}`) to leave them out.
  - It prints with the book, and a release has it as `IO test sheet.csv` and in the Excel workbook of its lists. What is
    written on paper is not read back.
- A release writes ` IO list.csv` and `PLC nodes.csv` beside the other lists, or leaves them out when the project has
  no PLC slots. `PLC nodes.csv` has a row for each slot, CPUs and couplers included: **Node**, **Slot**, **Tag**, **PLC type**
  (`DQ`), **Description** (its own, blank when it has none), its addresses, channel counts and place. ` IO list.csv`
  has a row for each channel with the page's columns, its node and its slot on every row to filter by, and **State**,
  **Typed**, **Drawn**, **Channel type** and **Marked not used** after them; a channel with several wires has their numbers in one cell, `12, 14`. See [Releases](releases.md).

### How a slot stands on its page

**Add to project** puts the slot in the middle of the sheet, at least 10 mm clear of each side of the frame. How many terminals a
sheet takes follows from its size and its margins: 19 across A3, fewer on a smaller sheet. Of those, 16 at most are
terminals of channels, so a slot of 16 inputs and two supplies is 360 mm wide on one A3 sheet.

What does not fit goes on a further sheet after it, never in a second row. A channel is never split between two sheets, and channels
that share a common stay together where a sheet takes them. Where the slot goes on, that side of its box has a break mark, and the
box says which channels are there with their page and place: `channels 4-7: 12-C1`. It follows when a page is renumbered or moved.

Inputs stand with their terminals on the top edge and outputs on the bottom one. **Terminals of input slots** and
**Terminals of output slots** in Settings ▸ Standards ▸ PLC change that for the pages made from then on
(`setdefault {"key": "plc.points.outputs", "value": "top"}`). A slot with both goes by the setting for inputs.

At least 40 mm stays clear over the terminals, for the wire's number, size and colour. The numbers of the wires on a slot stand in
one row, at one distance from it: see [Wire labels at a PLC slot](wires.md#wire-labels-at-a-plc-slot).

### A slot turned over

**Flip** (`plcflip {"slot": "-N01S01"}`) turns the slot over on the page that is open, in one step. Its box stays where it is.

- Every wire stays on its terminal. One that ends nowhere else, or on the slot again, turns over with it.
- One that goes on to something else keeps its other end, and its last leg is drawn on to the terminal's new place. Where the
  other end is still at the side the terminals were on, that leg runs through the box. The message counts them, `18 wires now cross the slot: move their devices
  below it.`, and Checks lists each as [Wire runs through a PLC slot](checks/plc.md#wire-runs-through-a-plc-slot).
- Flip again gives back what was there.

## Datasheet fields

A CPU or a coupler takes **Supply**, **Backplane capacity** and **Power**; any slot takes **Backplane current drawn**.
They show in Device properties and a BOM rating column; there is no rating line.

A node's slots are checked against what it can hold and what its CPU or coupler supplies, wherever the values are typed. A slot numbered
past the **Slot limit** is `Slot number its node does not have`. What the slots draw is summed under
**Backplane current drawn**: more than the node's backplane capacity is an error, and near it a warning, as for any supply
([Power](power.md)). While a slot's current is not known the sum reads `at least 220 mA of 300 mA, the slots whose current
is known`, and Checks says the node is not checked against its capacity. A slot that draws nothing, such as a power feed, says
so with `0 mA`. Only a slot's **Backplane current drawn** counts: what it draws
from its field supply is a load of that supply. The backplane is not a second source beside that supply: only a slot
wired to two supplies is a `Load fed by two sources`.

The top of a node's and a slot's Properties shows what Checks says of it, the worst first.

A slot's heat
loss is the **Heat loss** in the device's datasheet values, as for every device (see [Power](power.md)). A CPU also takes a family, and a slot its
network connections, a signal and yes/no attributes: safety-rated, Ex i, calibration
certificate.

## Checks

Slot number given twice in one node · Slot names a node that is not in the project · Slot number its node does
not have · PLC slots in no node · Channel drawn twice · Channel beyond the slot's count · Channel drawn as
another kind of channel · PLC common with no wire · Address blocks overlap · Address given twice · Address block past byte 65535 · Used
channels with no address · Wire runs through a PLC slot · PLC texts too large for their cells · No room for a wire's
number at a PLC slot · PLC variable given twice in one PLC · PLC variable an export leaves out. In the lists of channels, a check on one
channel is in its row's [Checks](workspace.md#the-checks-column), drawn or not, and an address given twice on the row of the typed one; what is
said of the slot is on the slot. Most offer a fix (**Move to slot n**, **Raise to
n channels**, **Clear the typed address**, …).

## The network page

**Add page ▸ Network** (`newpage {"generated": "network"}`) draws each network of the project from its
[network connections](devices.md#network-connections) and the cables between their ports. Nothing is typed on it.

- A network's heading says its name, what its cables make of it (**line**, **ring**, **star**, **tree**, or **mesh** when a
  tree has a cable too many), and how many devices and cables it has.
- Each device is a box with its tag, description, address on that network and the ports that are **free**. A click on it in the
  PDF goes to its symbol. A device on two networks is on both.
- Each cable is a line between two boxes with its tag, cable type and length, and the port at each end inside the box.
- A line of devices runs along the row and back on the next. A ring is two rows. A star or a tree starts at the device with most
  cables, whose box is as high as all it feeds; it goes on to the next sheet with `(continued)`.
- A cable that would cross the drawing is a line of text under its network: a second way between two devices, one to another
  network, one with an end at no port. So is one whose device is too far right for the sheet.
- Devices with no cable stand last. Cables whose ports are on no network are under **No network**.

The page prints with the book, on as many sheets as it needs. Two devices are joined only by a cable: nothing is guessed from
names or addresses.

## Command window

```
plcadd {"plc_type": "CPU"}
plcadd {"plc_type": "DQ", "node": "-N01", "slot_number": 2, "channels": 8}
plcadd {"plc_type": "MIXED", "node": "-N01", "channels": "4 DI, 2 DQ, 2 AI"}
plcadd {"plc_type": "custom: Weighing", "node": "-N01", "channels": "2 AI"}
plcslot {"slot": "<id>", "node": "-N01", "slot_number": 5}
plcnodes {}
plcchannels {"slot": "-N01S01", "from": [x0, y], "to": [x1, y]}
plcchannels {"slot": "-N01S01", "rest": true, "pitch": 50}
plcchannel {"slot": "-N01S01", "channel": 3, "text": "Pump 1 run", "plc_variable": "Pump_1_run", "safe": "off"}
plcaddress {"node": "-N01", "style": "iec"}
plcaddress {"node": "-N01", "fix": true}
plcaddress {"node": "-N01", "input_start": 4, "dry_run": true}
plcaddress {"slot": "-N01S04", "style": "slot"}
plcaddress {"slot": "-N01S05", "input_start": 100, "output_start": 200}
plctype {"slot": "<id>", "plc_type": "dq"}
plctype {"slot": "<id>", "plc_type": "safety logic"}
plcchannel {"slot": "-N01S01", "channels": [4, 5], "not_used": true}
plcmakevariables {"slot": "<id>"}
plcexport {"cpu": "-N01", "path": "C:/tmp/tags.csv"}
plcimport {"path": "C:/tmp/tags.csv", "dry_run": true}
plcplace {"slot": "-N01S01", "at": [40, 200]}
plcplace {"slot": "-N01S01", "at": [40, 200], "from": 0, "to": 15, "terminals": "bottom"}
plcoverview {"node": "-N01", "at": [30, 260]}
plcpage {"slot": "<id>"}
plcpage {"slot": "-N01"}
plcpage {"slot": "-N01S01", "with": ["-N01S02", "-N01S04"], "folder": "<id>"}
plcflip {"slot": "-N01S01"}
iolist {"state": "spare"}
newpage {"generated": "iolist"}
networkconnection {"device": "-N01S00", "network": "profinet", "address": "192.168.0.10", "ports": ["X1 P1", "X1 P2"]}
networkcable {"from": {"device": "-N01S00", "port": "X1 P2"}, "to": {"device": "-T01", "port": "X1 P1"}, "length": 15}
setprop {"device": "-N01", "key": "plc.slots", "value": "12"}
```

**A colour for each PLC type.** Settings ▸ Content ▸ PLC has **Colour of a DI slot** and one like it for every type:
`none`, `blue`, `green`, `teal`, `yellow`, `orange`, `brown`, `purple` or `grey` (`setdefault {"key": "plc.di.colour",
"value": "blue"}`). It marks the slot's tile, the lists of types, **PLC type** in Properties and the channels
table, always beside the type's words. It shows on screen only and is never printed.

**A node's or slot's own values.** The project defaults in Settings ▸ Standards ▸ PLC (slots in a node, first
slot, first input and output byte, first channel, pin layout, bytes per analogue channel or IO-Link port) apply to
every node and slot that has none of its own. A node's own slots, first slot and first input/output byte, and a
slot's own first channel, pin layout and bytes a channel, are set with `setprop` on that device under the same
keys (`plc.slots`, `plc.slot.first`, `plc.address.start.input`, `plc.address.start.output`,
`plc.channel.first`, `plc.pins`, `plc.address.analog.bytes` on a slot whose channels are not IO-Link ports,
`plc.address.iol.bytes` on an IO-Link master); an empty value goes back to the project's. `plcaddress` sets a
node's starts too (`input_start`, `output_start`), and with `slot` where a slot's inputs and outputs are pinned
(`plc.addr.start.input`, `plc.addr.start.output` on the slot). They are typed values of the node or slot, so
`setdefault` at object level refuses them and names `setprop`.

`plcnodes`, `iolist`, `plcexport`, and `plcaddress` and `plcimport` with `dry_run`, only read. `plcimport` also takes
`text` instead of `path` and `what` (`both`, `plc_variables` or `descriptions`). Both take `cpu`: the CPU's node, or any other node of it.

What each answers is its reply in `describe_command`. In `plcnodes`, each entry of a node's `slots` says
what it is in `entry`: `free` (an empty slot), `slot` (a slot in its place) or `outside` (a slot of the node
outside its slots), and `checks` counts the slot's open rows in Checks, as its tile does. `plcexport` says where the table went in `to`: `file` (with `path`) or `text`
(without it, the table is in `text`).

## Limits

- What the rail feeds is read from the supply groups. They cannot say that a slot with supply terminals of its own is fed through
  the rail all the same, nor that two groups of different names are one supply.
- The terminals of a manufacturer's parts are not shipped: they are typed or pasted, once for each part.
- Tag tables are generic CSV only.
- A tag table is read up to 16 MB and 20 000 rows; more is refused.
- The **Test** column and section show no tests yet.
- The **PLC nodes** page stays when the last node is deleted; it then says `No PLC nodes.`
- A backplane current drawn is more than 0 mA, so a slot that draws nothing from the backplane counts as not known.
