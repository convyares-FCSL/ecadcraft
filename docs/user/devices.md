# Devices

A **device** is a real part with a **tag** (`-K01`): its description, part, function `=`, location `+` and connection points. It is drawn by one or
more **symbols**, on one page or several: a contactor's coil on page 2 and its contacts on page 3 are all `-K01`.

| To | Go to |
| --- | --- |
| Draw a device, or one more contact of it | [Place a device](#place-a-device) |
| Change its tag, or number many | [Tags](#tags), [Numbering and renumbering](#numbering-and-renumbering) |
| Fill in what it is | [Properties](#properties) |
| Find one, or change many in a list | [Find and list devices](#find-and-list-devices) |
| Bring in a list from Excel | [Import a device list](#import-a-device-list) |

Symbols are in [Library](library.md), the wires between connection points in [Wires](wires.md).

## Place a device

1. Press **Device** on the ribbon (Draw ▸ Home), or **A**. The [Symbol library](library.md#the-symbol-library-panel) opens.
2. Type a few letters (`coil`, `cont`, `fuse`) and click a tile, or press Enter for the first one.
3. **Device properties** at the right shows what the click will make. Change what you want there (below).
4. Click on the page. Each further click places another; Esc ends.

| In Device properties | What it does |
| --- | --- |
| **Symbol** | **Change** (P) goes back to the library for another one |
| **Turned** | **Rotate** by 90°, **Mirror** |
| **Tag** | The next free one, or the one you type. For a tag there is already, ECAD asks whether the symbol joins that device |
| **Contacts offered** | The contacts the device has ([below](#set-the-contacts-while-placing)) |
| **Place as** | **New device**, or one of the devices that can take the symbol. **Another device…** takes any tag; **Node and slot…** says where a new PLC slot goes |
| **Function**, **Location** | What the device has after the click: its own, or for a new one those of the location box, the page or the project |

With **Snap** on a symbol stands on the grid, so wires run straight. **Connector** is a tile too: it starts the [connector
builder](connectors.md).

### Place a device from the Devices list

A device made with **Add** or **Duplicate**, or by an import, waits under **Not on a page yet** in Draw's **Device browser**. Click its row, then the page, or
drag it there. It comes with its tag, parts and location.

- **What it still has to draw:** the mark at the right of any row places the device's next symbol: the coil first, then its contacts, a connector's other half,
  a strip's next terminal, a slot's next channel. Rest on it to read which. A grey one says why there is none.
- **From the table:** pick the row in **Devices ▸ Devices** and press **Place** on the ribbon.

### Place a contact from the device's own list

1. Select a symbol of the device. **Symbols** in Device properties lists every contact it has, drawn or not.
2. Click one marked **not used yet**, then the page, or drag it there. 21/22 stays 21/22, whatever is free before it.

A click on a drawn one goes to it; a grey one says why it can't be placed. Main contacts are drawn together, up to four in one symbol. To draw them apart, one pole on each page, place the
1-pole or 2-pole symbol on the device from the Symbol library: each takes the next main contacts that are left.

A wire joins the contact it is drawn to, in whatever order the contacts of the list were placed.

### Set the contacts while placing

While a relay, a contactor, a switch, a sensor or a breaker is placed, type what it has at **Contacts offered**: `3P+1NO+1NC`, or `13/14 NO, 21/22 NC`. A new
device gets them with its first symbol. One that is there has them set at once, and they stay if you then press Esc. Choosing a part does not fill them in.

## Tags

A tag is written with two digits: `-K1` and `-K01` are the same, and ECAD writes `-K01`. It has no spaces; words go in the description. Any letters are accepted
(`-SR01`, `-TB01`). Devices and cables share one set of tags.

- **Change a tag:** press F2, or **Edit tag** on the wheel, or type it in Device properties or the Devices table. Every symbol on every page follows. It is then
  **fixed**: renumbering leaves it alone.
- **Swap two tags:** type a tag another device has, and press **Swap**.
- **Make two devices one:** type the other's tag, and press **Make it the same device** ([what happens to the parts](#when-two-devices-become-one)).
- **Take the next free one instead:** press **Use -K0n** beside it.

The drawing shows the function and location with a tag only where they differ from the box or page round it: `=PUMP+CP1-K01`
([How a tag shows it](locations.md#how-a-tag-shows-it)).

## Properties

**Device properties** shows the selected device: its tag, description, location and function, then **Parts**, **Rating**, **On the panel**, **Symbols** and **Notes and
attributes**. **Properties** on the wheel opens it, **Show row** opens its row in the list. Each field is in [Properties](properties.md#a-device), functions and
locations are in [Locations](locations.md).

A new device has no description; the lists and the BOM show its symbol's name until you type one. One with no part keeps its BOM row, and Checks counts it under
**No part chosen**.

### A motor's figures

Rated power, rated voltage, rated current, power factor and efficiency belong together. Type four and ECAD works out the fifth, shown faint: `14.7 A (worked
out)`.

- **What you type always wins.** No power factor and no efficiency is assumed; with two missing nothing is worked out.
- **The voltage** need not be typed: it is that of the potentials the motor's wires come from, `400 V (its supply)`. One not wired up takes the project's incoming supply.
  Behind a transformer, a drive or a soft starter, name the potential after it and give it a supply, or type the voltage.
- **A DC motor** (the symbol **Motor, DC**) has no power factor: three figures give the fourth. 250 W at 24 V and 80 % is 13 A.
- Figures that cannot go together, such as a power factor over 1, give nothing.

### A sensor's signal and range

In **Rating**. Every one may be blank, and each takes words of your own.

| Field | What it is |
| --- | --- |
| **Senses** | Pressure, flow, level, light, gas and the rest; first as its symbol says |
| **Output** | A contact, PNP, NPN, a thermocouple, or a signal |
| **Output signal** | What a [PLC channel](plc.md) for it reads: `4..20 mA`, `0..10 V`, `Pt100`, `IO-Link` |
| **Measuring range** | What the two ends of the signal stand for: `0..10 bar` |
| **Safety** | Whether its output is part of a safety function |

None prints on the page unless the sensor's rating line is told to show it (Standards ▸ Defaults). The BOM can have a column for each but the first two.

### Electronic circuit protectors

It takes one 24 V feed and gives several channels, each with a trip current of its own. It is one device, `-F01`; its channels are `-F01:3`.

1. **Place it** from the Protection symbols, with 2, 4 or 8 channels. For another number, or to draw each channel where its load is, place its **feed** and then a
   **channel** for that device, as often as needed.
2. **Set currents:** what each channel is set to, `1: 4 A; 2: 6 A`. Everything past a channel is sized for it, as after a breaker.
3. **Rating:** what its plate says, the range, the poles and the voltage: `1–10 A, 1P, 24 V DC`.
4. **Channels:** type a higher number than are drawn for spare ones.

Its 0 V is the point `M`. Its reset input is a symbol of its own, `RST`; a signal contact is any contact symbol of the device. A channel with a wire and no current
set is not judged, and the wire from the supply to the protector is then sized for all the supply can give
([Checks](checks/ratings.md#wire-or-cable-rated-below-its-protective-device)).

### Network connections

For a device on a network: a drive, a valve block, a panel PC, a PLC slot. It has one connection for each network it is on; a PLC node has its slots', the CPU's
or coupler's first.

1. **Add a connection**, and pick the **Network**: PROFINET, EtherCAT, EtherNet/IP, Modbus TCP, Ethernet, PROFIBUS, IO-Link, RS-232, RS-422, RS-485 and others, or **Custom**.
2. Type its **Name** (`Line 1`, where there are several), its **Address** (`192.168.0.10`, or `4`) and its **Ports** as printed on the device (`X1 P1, X1 P2`). **Connected by** says
   how: RJ45, M12, fibre, terminals or D-sub.
3. At each port pick the port at the cable's other end. That adds a cable between the two. **No cable** takes it off this port.

- **The cable** is one of the project's: set its type, length and tag in [Cables](cables.md). It is in the cable schedule and needs no wires. The BOM has premade ones
  only, unless [the BOM's **Cables** choice](reports.md) says **All**. The [network page](plc.md#the-network-page) is drawn from them.
- **A CPU, a bus coupler and a communication slot** come with one connection, on the network most of the project is on.
- **A copy** of a device is on the same networks, with no address yet.
- Every field may stay blank. Checks reports [an address given twice](checks/devices.md#network-address-given-twice), [one the network does not
  have](checks/devices.md#address-its-network-does-not-have), [two cables at one port](checks/devices.md#network-port-with-two-cables) and [a cable at a port that is
  gone](checks/devices.md#cable-at-a-network-port-that-is-gone).

All of them are listed in [PLC ▸ Network](plc.md#the-plc-workspace).

### Datasheet and Link

Every part has two web addresses: **Datasheet**, the manufacturer's page about it, and **Link**, your company's own place for it, such as SharePoint. Only the address
is kept, never the document.

- **Open one:** the small button beside it, or **Open datasheet** and **Open link** when you right-click a row of the Devices, Cables or Parts list.
- **Type one:** it starts with `http://` or `https://`; anything else is refused.
- **See them in a list:** tick their columns; they are then in the CSV too.
- A cable with none of its own has its type's, a strip's part the project's. Where devices of one BOM row give different ones it shows `?`.

## Sub-parts

A **sub-part** belongs to another device and is named by it: the plug `X01` of sensor `-B07` prints as `-B07 X01`, and its pin 3 as `-B07 X01.P:3`. Two sensors can
each have an `X01`.

- **Make one:** in Device properties, type the device it belongs to at **Part of**. Change its name in **Name there**.
- **Make it a device of its own again:** clear **Part of**, and give it a tag.
- **Function and location** are its device's, shown faint as *inherited*, wherever it is drawn. Type one on the sub-part to change it.
- **Rename or delete its device** and it follows.

It has no tag of its own, and Renumber leaves it alone. In the lists it stands after its device. A name has 1 to 16 characters, with no spaces, dots or colons. A sub-part
can have sub-parts: `-B07 X01 A1`. **Settings ▸ Text and tags ▸ Between a device and its part** changes the space to a mark: `-B07/X01`. A PLC slot can be named by its
node and number the same way ([PLC](plc.md#nodes-and-slots)).

## Symbols of one device

A device has one **head**: its coil, actuator, breaker or PLC slot body. A contact's reference points at the head, and the contact table is drawn under it
([References](references.md)). Change-over contacts take `11/12/14`, then `21/22/24`; a NO contact after them `33/34`.

### Additional main symbols

A heater with its sensor drawn apart, an earth bar drawn at several points: place the second drawing with the device's tag. It becomes an **additional main symbol**, and
the device stays one device with one BOM line.

- **The set and the reset coil** of a latching relay belong together: the second is offered for the relay, with no question and no row in Checks.
- **Any other second coil** is asked about first. Answer **Yes** and Checks keeps a row until you say it is right
  ([A second coil under one tag](checks/devices.md#a-second-coil-under-one-tag)). Enter goes back to the tag.
- **A point with a label the device has** is the same point, shown again: an earth bar's `PE` drawn at three places is one net. A new label adds a point.
- **Where the others are:** rest the pointer on one (**Also drawn on: 110/B3**), or click a row of **Where it is drawn**.
- **Make main symbol**, on the wheel beside **Edit symbol**, makes this one the main one. The contacts, the references and the numbering go by the main one.
- **To keep only your own symbol,** as for a PLC CPU placed from the list: delete the first drawing, and press **Make main symbol** on yours.

### Linking a device's symbols

An emergency stop's two contacts side by side can be joined by a **mechanical link**: a dashed line, with the tag shown once.

1. Press **Link symbols** (Draw ▸ Place) and click the symbol that keeps the tag.
2. Click the others, then press Enter.

**Unlink symbols**, when you right-click the dashed line, takes it away and brings the tags back; so does erasing the line. A deleted symbol leaves its link. Only symbols
of one device on one page are linked, at most 32, and each is in one link. Two devices that belong together have [Device
links](properties.md#device-links).

## Find and list devices

**The Device browser**, left of the page, has a search and four buttons: **By type**, **By location**, **By function** and **Not grouped**. A click goes to the device's
first symbol, or places one that has none. A right-click has **Go to**, **Properties**, **Rename…**, **Place its next symbol**, **Go to in Devices**, **Go to on the panel**, **Duplicate** and
**Delete**.

**Devices ▸ Devices** has a row for each device.

- **Show only some:** the buttons over the table, each with its count: **All**, **Provisional**, **Not on a page yet**, **No part**, **Not in panel**.
- **Change many at once:** pick the rows and type in one cell ([The lists](workspace.md#the-lists)).
- **Add, copy, delete:** press **Add**, **Duplicate** or **Delete** on the ribbon. **Duplicate** copies the description, parts, ratings, location, function and sub-parts, not the
  symbols or wires.
- **Go to it:** press **Its page** or **On panel**.
- **Put the list in the book:** press **Add to project** ([Reports](reports.md#device-list-terminal-list-and-io-list)).

Some columns need a word:

| Column | What it says |
| --- | --- |
| **Rating** | What it is rated or set at: `curve B, 16 A`, an overload relay's range, a contactor's AC-3 current. `- - -` for one that has none |
| **Current drawn** | The figure of [Power](power.md#current), typed or `0.125 A worked out`. Blank: rest on it to read what is missing. A breaker or a strip draws nothing of its own: `- - -` |
| **Symbols**, **On panel** | Where it is drawn, on a page and on the panel; **To place** while it is not |
| **Size W × H × D (mm)**, **Mounting** | What the [panel layout](panel-layout.md#datasheet-values) draws it by. Off until you tick them in **Columns** |

Beside it are **Devices ▸ Parts list** and **Purchase list** ([Reports](reports.md)) and **Devices ▸ Structure** ([Locations](locations.md)).

## Import a device list

An instrument list or a motor list kept in Excel comes in as devices, before anything is drawn.

1. Press **Import** on the ribbon of **Devices ▸ Devices**, then **Choose…** the `.csv` or `.xlsx`.
2. **Look at the columns.** Each is matched to a field by its heading, in English, German or French. Change any; **Not used** leaves it out.
3. **Look at the rows.** Each is **New**, **Changed**, **The same** or **Not read**, and says why. Untick one to leave it out.
4. Press **Import**. The whole list is one step to undo.

A list can have **Tag** (the one it must have), Description, Location, Function, Symbol, Manufacturer, Manufacturer Part No, Supplier, Supplier Part No, Rating, Rated
power, Rated voltage and Rated current.

- **A device the project has** is changed only where the row has a value. Nothing is deleted.
- **A new device** waits under **Not on a page yet**.
- **Symbol** is the exact name of one, such as `Motor, 3-phase`. Any other word is said and left: choose the symbol when you place it.
- **Rated power, voltage and current** need the symbol. Put the unit in the cell or the heading, `Rated power (kW)`: it is not guessed.
- **A full tag** in the Tag column, `=F1+CP1-K01`, gives the function and the location too.
- **A tag twice** counts once: the first row goes in.

A list may have 20,000 rows, 64 columns and 8 MB. Save an old `.xls` as `.xlsx` first. An I/O list comes in the same way ([PLC](plc.md#import-an-io-list)).

## Delete

- **The device:** click **Delete device** on its wheel. It goes with every symbol on every page, its sub-parts and its place on the panel. The wires stay, with a free end.
- **One symbol:** select it and press Del. The device stays, unless it was its last symbol.

Each is one step to undo, and ECAD says what went.

## Numbering and renumbering

1. Press **Renumber devices** (Draw ▸ Number).
2. Pick **What** (Devices, Cables, Wires, Terminal blocks, All), **Which** (All, the selection, Provisional, a Prefix, a Folder) and **Start**.
3. Read the preview, old → new, and press **Apply**. It is one step to undo.

They are numbered in **drawing order**: by page, then column, then row of the frame, by where the head is. **Fixed** tags, marked `F`, stay; clear the **Fixed** box beside
Tag to release one. For wires, **Which** has **Unnumbered** for those with no number, and **Clear fixed numbers too** takes the typed ones off first.

### Provisional tags

With **Settings ▸ Text and tags ▸ Provisional tags** on, new devices are `-K?1`, cables `-W?1` and nets `24V-?` until you press **Finalise numbering** (find it with Ctrl+Space, or on
the row in Checks). It numbers them after the highest number in use. Issuing a revision with provisional tags asks first.

### Tag settings

**Settings ▸ Text and tags ▸ How tags are written**: **Digits in a tag**, with an example of how `k5` is written, **Capitals in
tags** (Upper case or As typed) and **Leading - on tags**. **The letter of each symbol** is under
**More** of **Tag letters**; a busbar and a cable have theirs there too (built-in `WB` and `W`).

**Settings ▸ Text and tags ▸ Tag letters** is a table of every letter of the project's symbols and tags: a box for what it stands for (`K`,
Contactors and relays), how its tags are numbered, the next tag it gives and how many tags of devices and cables have it. A letter without words of
yours says in grey what its devices are (Contactor or relay). The Device browser heads its groups by type with your words, up to 60
characters; blank, it says the types of the devices under the letter. The last row adds a letter of your own: type it and what it stands for. The cross at its end takes it off again; where
tags have the letter it says how many and asks first, and the tags stay. As typed
commands: [Commands and scripts](scripts.md).

## Make a device from a drawing

Plain lines can become a device with connection points of its own.

1. Draw it: **Rectangle**, **Line** or **Polyline** in Draw ▸ Annotate.
2. Select it with a box round it, and press **Symbol from drawing** in Library ▸ Symbols.
3. Right-click it, rest on **Make symbol** and pick **Add connection point**. Click on the edges where the points go; Enter ends.
4. Type its tag in Device properties, and wire it as any device. Move it with **M** or **G**: the wires follow.

**Make symbol** on its wheel turns the drawing into a symbol of the project that you can place again ([Library](library.md)). To try the same by typing, see
[Commands and scripts](scripts.md#make-a-device-from-a-drawing-typed).

## Rare cases and limits

### When two devices become one

- The device that stays keeps its main part; with none it takes the other's.
- A part both have is listed once, with the larger quantity. Two different main parts are both kept: the other's becomes an accessory. Every other accessory is kept.
- A part of a connector that drew one half goes under that half.
- What was given differently and not kept, such as a supplier, is named in the answer.
- It is refused when the result would have two heads, and not offered between a terminal strip and another device. A fuse terminal that is a device of its own becomes a
  terminal of a strip with **Make strip position**. For two strips see [One strip out of two](terminal-strips.md#one-strip-out-of-two).

### Other rules

- **Which devices a contact is offered:** those that carry contacts (switching gear, protection, sensors, a part that offers contacts, or one that has a contact already), those with a
  coil first. A coil or a lamp is offered devices of its letter, or whose type has that symbol.
- **Where a label stands:** beside its lead. Where it would cross the symbol's own drawing it moves along the lead or to its other side. Move a tag with **Scoot** or **Move text**.
- **A busbar, a sub-part and a device with no numbered tag** are not duplicated. A copied strip has the same terminals, all spare; a copied PLC slot goes in the next free slot
  of its node, and a copied node takes its slots with it.
- **If the main symbol is deleted,** Checks lists *Additional main symbol without a main symbol*, with **Make main symbol** to put it right.
- **Typed commands** are in [Commands and scripts](scripts.md#devices).
