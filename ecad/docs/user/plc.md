# PLC racks, cards and signals

ECAD keeps a PLC as devices: a **rack** is its CPU or head module, a **card** sits in one of the rack's
numbered **slots**, and each card has **channels**. Every channel has an address, a pin per role, a
description, a PLC tag and a safe state. The rack overview, the I/O list and the PLC pages are read off
the project; nothing on them is stored.

Words used here are in the [glossary](../reference/glossary.md). The PLC workspace calls a rack a **node** and
the card in a slot a **slot**; the commands and their echoes still say rack and card.

## Racks and cards

1. Place a CPU from the symbol picker (search `rack`, or `plccpu`). It is a rack (`-A01`). A head module
   (`plcim`) makes a remote I/O rack of its own, with a coupler head. No page is added by itself:
   while the book has no **PLC racks** page, the place line says where to add it (**Project ▸ PLC ▸
   Add to project**, see [Pages](pages.md#generated-pages)).
2. Place a card body (search `card`: `plcdi`, `plcdq`, `plcai`, `plcao`, `plcrtd`, `plciol`, `plcps`,
   `plcpm`, `plccm`). ECAD asks **Rack** (the rack of the last card placed, else the only rack; `None`
   for no rack) and **Slot** (the next free one): Enter, Enter takes both. A taken slot is refused with
   the card that is there and the next free slot.
3. A card in a slot has a caption under its body, `-A01 slot 2`.

A card is named by its own tag (`-A03`) unless the project names cards by their slot: Settings ▸ Standards ▸ PLC
▸ **A card is named by** `slot` (`setdefault {"key": "plc.card.tag", "value": "slot"}`). A card in a slot then
prints everywhere as its rack's tag and its **Card name in its slot** (`plc.card.slot_name`, `Slot{slot:02}`):
`-N01 Slot02`, with the separator of [sub-parts](devices.md#sub-parts), on its name block too (without the slot caption,
which would repeat it). A card in no slot keeps its own tag.

Moving a card to another slot shifts the automatic addresses of the cards after it; the echo says how
many change. Deleting a rack keeps its cards and takes them out of it in the same step
(`Deleted -A01; 6 cards are now in no rack.`); undo puts both back.

A card's type is DI, DQ, AI, AO, RTD, IOL (IO-Link), PS, PM or CM. Once drawn it can change among the I/O types
only (their bodies' points are the same); drawn nowhere yet, to any of them. It keeps its channel count, drawn or not; a
type without channels is refused while a channel is in use or described. A new card takes the project's channel count for
its type (16 for DI and DQ, 4 for the others) when it is placed. **Channels** in its Properties, or
`setprop {"device": "-A05", "key": "plc.channels", "value": "8"}`, sets the count: fewer is refused, naming the channels,
when one of those left out is wired or has a description, a PLC variable or a typed address.

## Channel points

A channel's **points** are the terminals one channel has on the hardware, in the order its cell draws them.
Which points a channel has is **its card type's data**, never worked out from the drawing: each card type
lists its channel points, and may list other points for a signal its channels carry (the card's signal, in
Properties). A cell draws exactly its card's points, 10 mm apart, and is 10 mm wide per point (20 mm at
least). The built-in card types:

| Card | Signal | Points |
|---|---|---|
| DI | any | `in` |
| DQ | any | `out` |
| AI | any | `U+` `U-` `Uv` `I+` |
| AO | any | `+` `-` |
| RTD | RTD | `I+` `S+` `S-` `I-` |
| RTD | thermocouple | `+` `-` |
| IOL | IO-Link | `C` `RES` `US` `M` |

`U+` is the voltage input, `U-` its return, `Uv` the sensor supply, `I+` the current input; `S+` and `S-`
sense an RTD that `I+` and `I-` feed; an IO-Link port's `C` is its communication point, `RES` reserved, `US` its
supply and `M` its ground. A cell lands its first point on a single wire. A point's role is stored with it (its key, `.3.U+`); its pin comes from
the card's pin layout, below. Not channel points: the card body's own supply (`L+`, `M`), the pins' numbers
and a per-channel choice of signal (the card's signal decides for all its channels).

## Channels

Channels are drawn as cells: `chdi`, `chdq`, `chai`, `chao`, `chrtd`, `chtc` (thermocouple), `chiol`, or
the compact `di` and `do`. Cells of one card on one line read as the card: they form one box (across a gap too, unless another card's
cells sit in it), with the card's name
block bottom left and its type (`DI 16`) bottom right. The box draws its top edge as one line from end to end and one divider
midway between two cells, whatever their pitch; a cell outside any box (turned 90°, or with the frame hidden) draws its
own share. A card body is one power cell with `L+` and `M`;
placed at the end of the cells it closes the box.

- **Channel…** (PLC group in the tool strip) places channels as a fence: a line across wires puts the
  card's next channels on them. A cell with N points takes N consecutive wires crossed, one per point, when
  they are 10 mm apart (its point pitch); otherwise each wire gets a cell of its own, landed on its signal
  point (its first: `C` for IO-Link), or on the point named with `point`. Cells closer together than
  a cell is wide (20 mm for DI and DQ, 40 mm for AI and RTD) are refused before anything is written, saying
  both ways out: the cell's width between wires, or N wires at the pitch per cell. The same tool draws a card's remaining channels as spares,
  continuing the line of its cells on the page, turned as they are, inside the same box, spaced as its last two cells
  are, or at the `pitch` given (`plcchannels {"card": "-A02", "rest": true, "pitch": 50}`; at least a cell's width).
- Cells are turned 180° (the box above them) where their wires run down, so an output card's texts stay clear
  of its wires. A cell placed into a card without a rotation takes the rotation and line of that card's cells
  near it, so it joins their box.
- Each cell shows its channel number, its address and its description written upwards under it; a
  drawn spare reads `Spare`. The channel number hides on its own, leaving the pins, on a cell, a card, a page or
  the project: `showtext {"kind": "channel_number", "show": "no", "device": "<card id>"}`.
- A card made by its first cell takes its channel count then:
  `place {"symbol": "chtc", "at": [40, 95], "channels": 8}` numbers channel 0 `1`/`9`. `plcadd` takes `channels` and the
  `signal` its channels carry: `plcadd {"symbol": "plcrtd", "signal": "thermocouple", "channels": 8}` makes an RTD card
  drawn with `chtc` cells.
- A channel point's label is its **pin** (`-A02:4`), numbered for the card's channel count: role by role (on 8
  thermocouple channels, every `+` is `1`–`8` and every `-` is `9`–`16`), or
  channel by channel with the project default **Pin layout of a card**, or the card's own
  (`setprop {"device": "-A02", "key": "plc.pins", "value": "channel"}`).
- A card that grows is numbered as if it had been made that long, whichever cell came first: raising its count, or
  drawing a channel beyond its count (Checks then offers to raise the count), moves the pins the layout gave its
  other channels, in the same step. A pin typed by hand (`plcchannel … "pins"`) stays, and no other pin takes its
  number. Changing the pin layout never moves a pin already drawn. The card's tag, channel texts and addresses never move with it.
- A wire on a channel that goes on through the card to another point is kept, never cut, and listed in
  Checks.

## Addresses

Addresses are automatic by slot and channel, per rack, in the project's **Address style**:

| Style | Example |
| --- | --- |
| `byte.bit` (built in) | `I2.3`, `IW4` |
| `iec` | `%IX2.3` |
| `percent` | `%I0.0`, `%IW64` |
| `slot` | `I:3/04` |
| `none` | no address |

A card can have its own style over its rack's, so one card prints its addresses where the rest show none:
`plcaddress {"card": "-A05", "style": "slot"}` (`null` follows the rack's again).

A typed address wins and shows `*` in lists. Fixing a whole rack's addresses keeps them where they are
when cards move. The first input and output byte, bytes per analogue channel and per IO-Link port are
project defaults (Settings ▸ Standards ▸ **PLC**).

## The PLC workspace

The **PLC** workspace (Ctrl+4) has two tabs, **PLC** and **Network**. The PLC tab is three panels, from the
node down to its channels. Each panel has a grip at its head's left (drag it up or down to reorder the
panels) and **…** at its right (**Move up**, **Move down**, **Fold**); the arrangement is remembered.

- **Node**: one small tile per node (its tag, what its head is, where it is and its network address),
  then **Add a node**, which asks what heads it: **CPU** or **Bus coupler**. It is added on no page and listed under
  **Not on a page yet** until **Make its page** draws it. Pick a node to see its slots. An arrow at each end pages along when there are many.
- **Slots**: one card per slot of the picked node, the head first (its place is called **Head**) and the next free slot last.
  **Add a slot** on the free slot (or **Add slot** on the ribbon) asks for its PLC type, `DI` to `CM`, and puts a slot
  of that type there on no page. Until it is drawn its **Type** in Properties can change to any other: it keeps its
  channels, or says why it cannot (a power supply has none).
  A card shows the slot, the tag, its description, what it is (`16 outputs, relay`) and one square per
  channel, eight a row: filled when used, outlined when spare, tinted when reserved, red when it has a
  check. A slot with more than 16 channels ends in a count of the rest. The mark beside the tag goes to
  the slot's page, or makes its page when it is not drawn yet. **…** ▸ **Two rows** lays a long node out
  in two rows. The head line says how many slots are used of those the node has beside its
  head: a full node of 32 reads `32 / 32`.
- **Channels**: every channel of the picked slot, spare ones too. **Address**, **Tag**, **Description** and
  **Safe state** are set here (a safe state is typed as its word); **Type** and **Signal** come from the
  slot; **Drives** shows the end device the channel reaches through terminal blocks and connectors, and
  **Page** goes to where the channel is drawn. Rows that do not fit go on further pages, chosen under the
  table. **Safety** reads `yes` on every channel of a safety-rated slot and is blank where the slot does not say:
  blank is not "no". **Min**, **Max**, **Unit** and **Not used** are placed but hold nothing yet.

**Properties** follows the level picked last:

- A **node** shows its tag, description, location and function, its **Network** and **Address** (typed
  here), the address rule and what it holds.
- A **slot** shows the same layout as any device: **Identity** (**Tag**, **Description**, **Type**, **Channels**, **Safety**,
  **Node**, **Slot**, **Start**, typed as `%Q4.0` or `4`, empty for automatic), **Parts (BOM)** and **Symbol** (how
  many of its channels are drawn, a go-to, and **Draw the missing channel**). Tick **Safety-rated** for a safety-rated
  slot; unticked is "not stated", not "no". When its part (the library symbol it is made from) states it, the row
  reads **Safety-rated**, `from the part`, and cannot be taken off here.
- A **channel** has no panel of its own: it is a row of its slot, set in the Channels table, and Properties
  shows the slot.

The ribbon's **PLC** tab has **Add node**; **Add slot**; **Make its page** and **Go to its page** for the
picked slot, or for the node when the node was picked last; **Make tags**; **Import I/O list** and **Export tags**; **Columns**, **Export** and **Add to
project**.

The **Network** tab draws the nodes by the network each is on, over a table of them (node, type,
location, network, address, slots). A node holds one network connection; ports, cables between nodes and
further connections are not there yet.

A channel with a wire on any of its terminals, its sensor supply included, is **used**; with no wire but a description
or a PLC variable, **reserved**; with none of them, **spare**. The workspace, the PLC racks and I/O list pages and the
CSV count them the same way, over the channels the slot has.

**Tags** are unique within one PLC, ignoring case: a duplicate is refused
(`Tag "Valve_Inlet" is already -A03 channel 2 (%Q2.2).`). **Make tags** fills empty tags of used and
reserved channels from their descriptions (`Inlet valve open` → `Inlet_valve_open`), made unique with
`_2`, `_3`.

**Safe state**: a digital output defaults to `Off`, an analogue output to `Hold`; type `On`, `Off` or `Hold`, or for
an analogue output `Hold`, `Min`, `Max` or a value (`4 mA`). Inputs have none. A safety-rated digital output slot
(**Safety-rated** in its Properties, or `setprop {"device": "-A05", "key": "plc.safety_rated", "value": "yes"}`)
switches off, and nothing changes that (Off is the fixed safe state of every one): its channels read `Off (fixed)`,
whatever was typed before or the project's default says, and another value is refused.

## Tags in and out

- **Export tags** writes a CSV tag table (`<project> PLC tags.csv`; **All racks** for every rack). The
  echo counts channels left out (those without a tag). Values a spreadsheet would run as a formula
  (starting `=`, `+`, `-` or `@`, as device tags do) are written with a leading `'`. Export changes
  nothing.
- **Import an I/O list** reads a CSV (comma, or `;` with a BOM). Each row's channel, found by address,
  takes the row's name as its tag and its comment as its description, in one step. Rows at an address no
  card has are named in the echo. If the result would give two channels of one PLC the same tag, nothing
  is imported.

This is a one-way exchange: nothing of an imported table is kept, and nothing is compared afterwards.

## PLC pages and lists

- **Make its page** (on a tile, or **Detail page…** in the PLC group): a new page after the rack's last
  card page, titled `-A03 DQ 16`, with every channel not yet drawn and the card body. Output cards are
  drawn upside down, points on the bottom edge. A node's page has its CPU or bus coupler, and goes after the last
  page one of its slots is drawn on.
- **PLC racks** (generated): per rack its tiles in ink and each card's place or `not drawn`.
- **I/O list** (generated): one ruled table per slot, laid out for A3, to wire and test from.
  - Over each node's slots: `Node -A01 · Head CPU · Location +CP1 · Network Line 1 · Address 192.168.0.10 ·
    Manufacturer Acme`, said again at the top of each sheet the node goes on to; what is not set is left out.
  - Over each slot: `Slot 2 · -A03 · DQ 16 · Acme · <manufacturer part no> · 9 used, 1 reserved, 6 spare`. A slot
    longer than a sheet goes on with `(continued)`.
  - Per channel: **Channel**, **Address** (`*` marks a typed one), **Output address** (a channel with both, such as an
    IO-Link port), **PLC variable**, **Description** (`Spare` for a spare channel), **Signal**, **Safe state**
    (outputs only; `Off (fixed)` where the part fixes it), **Terminal**, **Wire** (the wire number), **Goes to** (each
    device and connection point on the wire, the terminals it passes through included; past eight devices or eight
    terminals on one wire, `and 3 more`) and **Page** (where it is drawn). A channel with several wired terminals has a line for
    each: the terminal, its wire and where that goes. A slot whose channels have no output address of their own
    leaves **Output address** out. A long text goes on in the next line of its cell: nothing is cut on A3.
    **Terminal** and **Page** are blank until the channel is drawn.
- A release writes ` IO list.csv` and `PLC racks.csv` beside the other lists, or leaves them out when the project has
  no PLC cards. `PLC racks.csv` has a row for each node head and slot: **Node**, **Slot**, **Tag**, **PLC type**
  (`DQ`), **Description** (its own, blank when it has none), its addresses, channel counts and place. ` IO list.csv`
  has a row for each channel with the page's columns, its node and its slot on every row to filter by, and **State**,
  **Typed** and **Drawn** after them; a channel with several wires has their numbers in one cell, `12, 14`. See [Releases](releases.md).

## Datasheet fields

A rack takes **Supply**, **Backplane current supplied** and **Power**; a card takes **Backplane current**.
They show in the inspector's Device tab and a BOM rating column; there is no rating line. A card's heat
loss is its **Dissipation** in the device's datasheet values, as for every device (see [Power](power.md)). A rack also takes a CPU family, a network and network address (`192.168.0.10`), and a card a
signal, a protocol (communication modules) and yes/no attributes: safety-rated, Ex i, calibration
certificate.

## Checks

Two cards in one slot · Card names a rack that is not in the project · Card in a slot its rack does not
have · PLC cards in no rack · Channel drawn twice · Channel beyond the card's count · Channel drawn as
another card type · Address blocks overlap · Address given twice · Address block past byte 65535 · Used
channels with no address · Wire runs through a PLC card · PLC texts wider than their cells · PLC tag
given twice in one PLC · PLC tag an export leaves out. Most offer a fix (**Move to slot n**, **Raise to
n channels**, **Clear the typed address**, …).

## Command window

```
plcadd {"plc_type": "CPU"}
plcadd {"plc_type": "DQ", "rack": "-A01", "slot": 2, "channels": 8}
plcslot {"card": "<id>", "rack": "-A01", "slot": 5}
plcracks {}
plcchannels {"card": "-A02", "from": [x0, y], "to": [x1, y]}
plcchannels {"card": "-A02", "rest": true, "pitch": 50}
plcchannel {"card": "-A02", "channel": 3, "text": "Pump 1 run", "tag": "Pump_1_run", "safe": "off"}
plcaddress {"rack": "-A01", "style": "iec"}
plcaddress {"rack": "-A01", "fix": true}
plcaddress {"card": "-A05", "style": "slot"}
plccardtype {"card": "<id>", "type": "dq"}
plcmaketags {"card": "<id>"}
plcexport {"rack": "-A01", "path": "C:/tmp/tags.csv"}
plcimport {"path": "C:/tmp/tags.csv", "dry_run": true}
plcpage {"card": "<id>"}
plcpage {"card": "-A01"}
iolist {"state": "spare"}
newpage {"generated": "iolist"}
setprop {"device": "<id>", "key": "plc.protocol", "value": "modbus_tcp"}
setprop {"device": "-A01", "key": "plc.slots", "value": "12"}
```

**A rack's or card's own values.** The project defaults in Settings ▸ Standards ▸ PLC (slots in a rack, first
slot, first input and output byte, first channel, pin layout, bytes per analogue channel or IO-Link port) apply to
every rack and card that has none of its own. A rack's own slots, first slot and first input/output byte, and a
card's own first channel, pin layout and bytes a channel, are set with `setprop` on that device under the same
keys (`plc.slots`, `plc.slot.first`, `plc.address.start.input`, `plc.address.start.output`,
`plc.channel.first`, `plc.pins`, `plc.address.analog.bytes` on a card whose channels are not IO-Link ports,
`plc.address.iol.bytes` on an IO-Link master); an empty value goes back to the project's. `plcaddress` sets a
rack's starts too (`input_start`, `output_start`). They are typed values of the rack or card, so
`setdefault` at object level refuses them and names `setprop`.

`plcracks`, `iolist`, `plcexport` and `plcimport` with `dry_run` only read. `plcimport` also takes
`text` instead of `path` and `what` (`both`, `tags` or `descriptions`).

What each answers is its reply in `describe_command`. In `plcracks`, each entry of a rack's `cards` says
what it is in `entry`: `free` (an empty slot), `card` (a card in a slot) or `outside` (a card of the rack
outside its slots). `plcexport` says where the table went in `to`: `file` (with `path`) or `text`
(without it, the table is in `text`).

## Limits

- Tag tables are generic CSV only.
- A tag table is read up to 16 MB and 20 000 rows; more is refused.
- The **Test** column and section show no tests yet.
- The **PLC racks** page stays when the last rack is deleted; it then says `No PLC racks.`
- A rack's supplied backplane current and its cards' draw are not compared.
