# Devices

A **device** is a real part with a **tag** (`-K01`), its properties (description, manufacturer, manufacturer part
number, function `=`, location `+`) and its connection points. It is drawn by one or more
**symbols**, on one page or several: a contactor's coil on page 2 and its contacts on pages 2 and
3 are all `-K01`. Where symbols come from is in [Library](library.md); wires between connection
points are in [Wires](wires.md).

## Place a device

1. Press **Device** on the ribbon (Draw ▸ Home), or **A**. The [Symbol library](library.md#the-symbol-library-panel) opens where it
   stands, also when it was shut or hidden, with its search empty and the group of the symbol used last open.
2. Type a few letters (`coil`, `cont`, `fuse`, `protection`), without a click into the search, and click a tile, or press Enter for
   the first one shown; the project's own symbols come before the built-in ones. With no match, Enter places nothing and the symbol
   used before leaves the cursor. **Connector** is a tile among them: it starts the [connector builder](connectors.md).
3. The symbol is on the cursor, and **Device properties** at the right shows what the click will make. Click on
   the page; each further click places another. With **Snap** on, a symbol always stands on the grid, whatever the pointer has rested
   on or is near, also when it is moved, copied or pasted, so wires between symbols run straight. Press **P**, or **Change** in the
   Device panel, for another symbol. Esc ends the tool.

What you can set in Device properties before the click:

| Row | What it does |
| --- | --- |
| **Symbol** | **Change** (P) goes back to the Symbol library for another one |
| **Turned** | **Rotate** turns the symbol by 90°, **Mirror** flips it |
| **Tag** | The next free one, or the one you type. Emptied, it is the next free one again. The tag of a device there is: ECAD asks whether the symbol joins it |
| **Contacts offered** | The contacts of the device, where it can have some |
| **Place as** | **New device (-K02)** first, then the devices that can take the symbol: a contact lists the devices with a coil first, and only devices that carry contacts (switching gear, protection, sensors, a part that offers contacts, or a device that has one already; never a motor or a lamp), a coil or a lamp only devices with its letter, or whose type has that symbol. **Another device…** asks for the tag of any other. **Node and slot…** asks where a new PLC slot goes |

What ECAD has to ask beyond that comes in the tool's [card](drawing.md#the-tool-card). When the tool ends, the panels it opened, and the
search, are as they were before; a panel you opened or closed meanwhile stays as you left it.

Ctrl+Space finds symbols too. **Place on page N** in the Library places the selected symbol. A new
device takes the next free number of its prefix. Tags and connection point labels are drawn
beside every symbol. A label sits beside its lead; where it would cross the symbol's own drawing (the bar of a normally
closed contact), it moves along the lead, or to the lead's other side, until it is clear.

Typed, in the command window:
`place {"symbol":"coil","at":[0,0]}` makes a new device;
`place {"symbol":"no","at":[40,0],"device":"<the device's id>"}` adds a contact to it;
`place {"symbol":"coil","at":[0,0],"tag":"-K05"}` names the new device, or adds the symbol to the
device that already has that tag;
`place {"device":"-K05","at":[40,0]}`, with no symbol, draws what the device has still to draw, and names the choices when
there are several; `"pin":"21/22"` beside the device draws that contact of its list. `"rotation"` (degrees) and `"mirror"` turn it. The answer says
what was placed in `placed` (`symbol`, `continuation`, `level`, `channel`, `half`, `project_symbol`
or `definition`), with the device, its tag and its connection points.

### Place a device from the Devices list

A device made with **Add** or **Duplicate**, or by an import, waits under **Not on a page yet** in Draw's **Devices**
panel. Click its row, then the page, or drag the row onto the page: its own symbol goes there, with its tag, parts and
location as they are. Rest the pointer on the row to read which symbol. It is one undo step, and Esc, or letting go off the page, leaves everything as it was.

- The mark at the right of a row places the device's next symbol, by click, drag, or Tab and Enter, and its tip says which
  (`Place -K01: NO contact 13/14`, or a connector's other half); a click on the row itself goes to the device.
- The main symbol comes first (a contactor's coil), then the contacts its part offers. When more than one could be
  next, the symbol search opens with those to choose from.
- A terminal strip places the next terminal it offers that no page draws, a gap before the end, and a PLC
  slot its next channel, as the symbol its signal is wired as. Typed: `place {"device":"-X01","at":[100,50]}`, or with
  `pin` the one you want (`"pin":"4"`).
- A device with nothing left to draw has its mark greyed, and its tip says why: it is fully drawn, its part
  lists no contacts, or every terminal its strip offers is drawn.
- In **Devices ▸ Devices**, the ribbon's **Place** places the next symbol of the row picked, and is greyed when there is none.
- What is still to draw, such as a connector's other half, is said by the mark and its tip in the Device browser and by the device's own
  **Symbols** list in its properties.

### Place a contact from the device's own list

Select a symbol of the device: Device properties' **Symbols** section lists every contact its part offers, drawn or not.

- Click a contact marked **not used yet**, then the page, or drag its row onto the page. With the keyboard: Tab to the row,
  Enter, then type the point. The contact you pick is the one drawn, with its own numbers: 21/22 stays 21/22, whatever is
  still free before it.
- A click on a contact that is drawn goes to its symbol.
- Main contacts are drawn together, up to four in one symbol, so picking one places the symbol that draws all that are left:
  a two-pole contactor's as **Power contacts, 2-pole**, the fourth pole beside a 3-pole symbol as **Power contact, 1-pole**.
  To draw them apart (one pole on each page), place the 1-pole or 2-pole symbol on the device from the Symbol library, as
  often as needed: each takes the next main contacts the device has left.
- A greyed row cannot be placed; rest the pointer on it to read why.

At the command line: `PLACE`, the device's tag, then the contact's numbers (`21/22`).

### What Device properties shows while placing

While a symbol is placed, Device properties is about the device the click makes or adds to, whatever is selected: its tag is
in the panel's header, and its **Function** and **Location** are the ones it has after the click.

- A device that exists keeps its own. One it has no value of is taken from the page. A sub-part's are its
  device's, marked *inherited*.
- A new device takes the page's, else the project's. With the pointer inside a location box, it takes the box's.

### Set the contacts while placing

While a relay, a contactor, a switch, a sensor or a breaker is placed, Device properties shows **Contacts offered**, the
same field as afterwards. Type what the device has (`3P+1NO+1NC`, or `13/14 NO, 21/22 NC`) before you click the page:

- A new device gets them with its first symbol, in one step, and a first contact takes its numbers from them.
- A device that exists has them set at once, as its own undo step: they stay if you then press Esc.
- Enter confirms them and the tool goes on; a click on the page takes them too. Text that does not read is refused under
  the field.

Contacts are typed on the device: choosing a part does not fill them in.

## Symbols of one device

Every symbol of a device is equal: what it is for the device (head, contact, pole, channel, pin)
comes from the symbol, not from the order it was placed in. A device's **head** is its coil,
actuator, breaker or PLC slot body.

- A device has one head. Joining a second head draws it as an **additional main symbol** (below).
- A contact's reference text points at the head's page, and the contact table is drawn under the
  head, wherever the head was placed ([References](references.md)).
- Change-over contacts join as `11/12/14`, then `21/22/24`; a NO contact after them as `33/34`.
- Renumbering follows the head's place on the drawing.

### Additional main symbols

A device can be drawn more than once as a main symbol: a heater with its sensor drawn apart, a PLC CPU
drawn apart from its node, an earth bar drawn at several points. Place the second drawing with the
device's tag (typed at the place prompt, or `place {"symbol": …, "tag": "-E01"}`): it becomes an **additional main symbol** of that device, and the
command line says so.

A second **coil** is asked about first: `-K05 has a coil already, at 101/B3. Is this a second coil of -K05? [Yes/Choose another]`. Enter
is **Choose another**, which goes back to the tag. After **Yes** the coil is drawn, the next click makes a new device, and Checks has a
row until you say it is right ([A second coil under one tag](checks/devices.md#a-second-coil-under-one-tag)).

- The device stays one device: one tag, one BOM line. Its contacts, contact table, references and
  numbering stay with the main symbol.
- A connection point label the device already has is the **same point**, shown again: an earth bar's
  `PE` drawn at three places is one point and one net. A new label adds a point (the sensor's own
  terminals).
- Hovering any of its main symbols says where the others are (**Also drawn on: 110/B3**). A row of **Where it is
  drawn** goes to one, and so does `refgoto {"source": "<symbol id>"}` from a main symbol with no contacts (with them,
  give the `target`).
- **Make main symbol** (on the symbol's wheel beside **Edit symbol**, in Properties under **Symbol**, or `mainsymbol {"representation": id}`) makes an additional main symbol
  the main one; the main one it had becomes additional.
- An additional main symbol never removes a drawing: a PLC CPU placed from the PLC list and then drawn
  again with a symbol of your own is drawn twice. To keep only your symbol, delete the first drawing and
  use **Make main symbol** on yours. A CPU added on no page has no first drawing: drawn with your symbol, it is drawn
  once.
- Like every placement, `place` answers with the new symbol's own points, in its order, by its keys
  and labels.
- If the main symbol is deleted, Checks lists *Additional main symbol without a main symbol*, with
  **Make main symbol** as its fix.

### Linking a device's symbols

Two or more symbols of one device that work together, such as an emergency stop's two contacts drawn side by side,
can be joined by a **mechanical link**: a dashed line between them, with the tag shown once.

- **Link symbols** (Draw ▸ Place, or `linksymbols`): click the symbol that keeps the tag, then the others,
  then Enter. From a symbol's wheel, beside **Edit symbol**, that symbol keeps the tag. The others' tags are hidden. `linksymbols {"symbols": [id, …]}` does the same, the first ID leading.
- The line runs from one symbol's edge into the next one as far as its blade, straight across when they sit side by
  side or one above the other, with one bend when they are offset both ways. It is drawn on the `ECAD-LINKS` layer
  and follows the symbols when they move; it is never stored as drawing.
- Linking from a symbol already leading a link adds the others to that link. A symbol in another link is refused:
  unlink it first.
- **Unlink symbols** (right-click the link's dashed line, or `unlinksymbols {"representation": id}` with any symbol of the link), or erasing the
  dashed line, removes the link and brings the tags back. Deleting a linked symbol takes it out of the link in the
  same step; a link left with one symbol goes.
- Symbols of different devices are not linked this way: that is `linkdevices`, a link between two devices (below).
- Only symbols on one page are linked, at most 32 at a time.

## Tags

Tags are written with two digits by default (`-K01`, `-Q03`); `-K1` and `-K01` are the same tag. A short tag typed
in Properties is written with the project's digits and says so under the field (`Tag -Q7 is written -Q07: tags here
have 2 digits`). A tag has no spaces: `-CONVEYOR MOTOR` is refused; put the words in the description.
Any letters are accepted (`-SR01`, `-TB01`): IEC 81346 is the default, never the law. Devices and
cables share one set of tags, so a device `-W01` and a cable `-W01` clash.

**The tag on the drawing.** A symbol's tag carries its function and location only where the symbol's box or
page says otherwise (`=PUMP+CP1-K01`). Settings ▸ Text and tags has a choice for each: the full designation, its own
level alone, or none ([How a tag shows it](locations.md#how-a-tag-shows-it)).

**Change a tag** with F2 (the selected device), the device wheel's **Edit tag**, or the Tag field
in Device properties or in Devices ▸ Devices. Every symbol on every page follows; one undo puts it
back.

**A tag another device has** is never a dead end. Under the field ECAD says who holds it and
offers **Swap** (both tags change in one step), **Make it the same device** (merge; refused with
the reason when the result would have two heads, and not offered between a terminal strip and another device) and **Use -K0n** (the next free one). Typed:
`setprop {"device":"<id>","key":"tag","value":"-K02","conflict":"swap"}` (or `"merge"`,
`"next"`); `setprop` without `conflict` refuses and lists the ways forward.

**The parts when two devices become one.** Nothing bought is lost, and nothing is bought twice:

- The device that stays keeps its main part. With none, it takes the other's.
- A part both have, main part or accessory, is listed once, with the larger quantity.
- Two different main parts are both kept: the other's becomes an accessory, which you delete if it is not needed.
- Every other accessory of both is kept. A part or accessory of a connector that drew one half goes under that half.
A terminal strip and a coil, a breaker or any other device do not become one: a coil's A1 and A2 are no terminals, and the BOM
would buy a terminal block for each. Give each its own tag, and use [Linked devices](properties.md#device-links) to show that they belong together. A fuse
terminal that is a device of its own becomes a terminal of a strip with **Make strip position**.

Two terminal strips become one the same way: see [One strip out of two](terminal-strips.md#one-strip-out-of-two).

The answer on the command line says which of these happened, and names what was given differently and not kept (a supplier,
a pack size).

**Naming a device or a pin in a command.** Every command that takes a device, or a list of devices, takes its ID or
any tag ECAD prints for it: its own tag (`-K01`), a sub-part's `-B07 X01`, a slot tagged by its number (`-N01S03`, as
`plcnodes` lists it), and any of them with its function and location in front (`=F1+CP1-K01`). A connector half's tag
(`-X10.P`) names that half where a half has a value of its own (its location, its part, a part line, the pins you add), and the whole connector everywhere else. A connection point
goes the same way: `-K01:A1`, a terminal `-X01:3`, a connector pin `-X10.P:3` or `-B07 X01.P:3`. A terminal's sides
share one name, which gives its first side; give the ID for another side. Case and the leading `-` do not matter. A
name the project does not have, or one that two points share, is refused and nothing changes. The rule that a tag has
no spaces is for a tag you give, not for one you name.

A cable goes by its tag (`"cable": "-W01"`) and a wire by its number (`"wire": "24V-05"`) the same way. Wires joined to
each other share a number: when more than one has it, the command is refused and lists each one's ends with the ID that
names it alone.

## Sub-parts

A **sub-part** is a device that belongs to another device and is named by it: a connector on a sensor, a plug on
a cable-end device. Sensor `-B07`'s connector `X01` prints as `-B07 X01`, its plug half as `-B07 X01.P` and its pin
3 as `-B07 X01.P:3`, on the drawing, in the hover, the BOM, the strip plan and every answer. Two sensors can each
have an `X01`.

- **Make one**: in Device properties' Identity, type the device it belongs to in **Part of**. It keeps its name
  there, or is named by its own tag (`-X03` becomes `X03`); change it in **Name there**. Typed:
  `subpart {"device": "-X03", "of": "-B07", "name": "X01"}`.
- A sub-part has **no tag of its own**: a tag it had is dropped, its Tag field shows the full name and cannot be
  typed, and Renumber leaves it alone. Rename its device and it follows.
- A name is 1 to 16 characters with no spaces, dots or colons, and one device uses a name once (`x01` and `X01`
  are the same). A sub-part can have sub-parts of its own: a module `A1` in that connector prints as `-B07 X01 A1`. No
  device belongs to itself or to one of its own sub-parts.
- **Make it a device of its own again**: clear **Part of** (`subpart {"device": "-B07 X01"}`). It then has no tag
  until one is given; its parts stay on the BOM, under no tag.
- **Delete** its device and its sub-parts go with it, in one undo step: `Deleted -B07 with its sub-parts -B07 X01`.
- Commands take a sub-part by its printed name (`"device": "-B07 X01"`) or its ID ([Tags](#tags)).
- In the BOM, in Draw's **Device browser** and in **Devices ▸ Devices** a sub-part follows its device, under its full name;
  either list finds it by that name. The table's Tag cell is read, not typed. One on no page yet, such as the plug
  **Duplicate** copies with a sensor, waits under **Not on a page yet** and is
  [placed from there](#place-a-device-from-the-devices-list).
- **Where it is and what it is for**: a sub-part has its device's location and function. A plug drawn on a panel page,
  or inside a location box, still lists its device's in reports, cable lists and the tag it prints; Properties shows them
  faint, marked *inherited*. A location or function typed on the sub-part itself (in Properties, or with `setlocation` and
  `setfunction`) wins, for it and for its own sub-parts.

Settings ▸ Text and tags ▸ **Between a device and its part** (`tags.sub.separator`): `space`
(the default, `-B07 X01`) or 1 to 3 marks that are not letters, digits, dots, colons or commas (`/` gives
`-B07/X01`). A PLC slot can be named by its node and number the same way ([PLC](plc.md#nodes-and-slots)): both
Devices lists then show it by that name, after its node, and find it by that name or its own tag. Its Tag cell is then
read; its own tag is typed in the device's panel.

A terminal level (`-X01:1.L`) and a connector half (`-X10.S`) already print with their device: they are not
sub-parts.

## Properties

**Device properties** shows the selected device, with the same sections in Draw and beside the Devices list: its tag,
description, location and function, then **Parts**, **Rating**, **On the panel**, **Symbols** (a click goes to that symbol)
and **Notes and attributes**. The device wheel's **Properties** opens it;
**Show row** opens its row in Devices ▸ Devices. Fields are in [Properties](properties.md#a-device);
function and location, and how boxes propose them, are in [Locations](locations.md).

Typed: `setprop {"device":"<id>","key":"description","value":"Main contactor"}`. A new device has no
description: its symbol's name is not typed data. Until one is typed, the device lists, the hover and the BOM
show its symbol's name, and nothing is drawn for it on the page. A device with no part keeps its BOM row and is
counted by the Checks row **No part chosen**.

### A motor's figures

Rated power, rated voltage, rated current, power factor and efficiency belong together. Type four of them, in any
mix, and ECAD works out the fifth. It is shown faint in its field, `14.7 A (worked out)`, and used where the current is
needed: **Current drawn**, Power, and the loads of wires and cables.

- What you type always wins, and typing over a figure worked out replaces it.
- No power factor and no efficiency is assumed. With two figures missing nothing is worked out.
- The voltage need not be typed. It is that of the potentials the motor's wires come from, through terminals, plugs,
  contactors and breakers, and is shown as `400 V (its supply)`. A motor that is not wired up takes the project's incoming
  supply. Behind a transformer, a drive or a soft starter
  (with a bypass or not), name the potential after it and give it a supply, or type the voltage.
- Figures that cannot go together (a power factor over 1) give nothing.
- A **DC motor** (the symbol **Motor, DC**) has no power factor: power, voltage, current and efficiency belong together, and three of
  them give the fourth: 250 W at 24 V and 80 % is 13 A. It has no frequency, efficiency class, winding connection or way of
  starting to fill in either.

### A sensor's signal and range

The library's sensors are proximity, float, position, interlock, pressure and flow switches, a photoelectric sensor,
pressure, flow and level transmitters, a gas detector, a thermocouple and a resistance thermometer. Device properties'
**Rating** has what the sensor is and gives:

- **Senses**: pressure sensor, flow sensor, level sensor, light sensor, gas sensor and the rest, first as its symbol says.
  Type anything that is not in the list and it is kept as your own.
- **Output**: a contact, PNP, NPN, a thermocouple, or a signal.
- **Output signal**: what a PLC channel for it reads, by the names the [PLC channels](plc.md) have: `4..20 mA`, `0..10 V`,
  `Pt100`, `IO-Link`. One of your own is kept as typed. A sensor with a switched output can have a signal too.
- **Measuring range**: what the two ends of the signal stand for, as `0..10 bar`.
- **Safety**: whether its output is part of a safety function. A light curtain's two safety outputs are PNP and Safety.

A sensor that gives a signal can have a supply voltage; nothing asks for one. None of these prints on the page unless the
sensor's rating line is told to show it (Standards ▸ Defaults); the BOM can have a column for each but the first two.
Typed: `setprop {"device":"-B01","key":"rating.signal","value":"4..20 mA"}`, with `rating.sensing`, `rating.output`,
`rating.range` and `rating.safety` the same way.

### Electronic circuit protectors

An electronic circuit protector takes one 24 V feed and gives several channels out, each with an electronic trip set to a
current of its own. It is one device, `-F01`, and its channels are named as its terminals are: `-F01:3`.

- **Place it** from the Protection symbols, with 2, 4 or 8 channels. For any other number, or to draw each channel on the
  page where its load is, place its **feed**, then place a **channel** for that device for each one: it takes the next free
  number. The feed lists its channels and where each is drawn, and a channel shows where its feed is, as a relay and its
  contacts do. **Channels** is then as many as are drawn; type a higher number for spare ones.
- **Set currents** is what each channel is set to, written beside it on the page: `1: 4 A; 2: 6 A`. A feed has the row once
  it has channels. One channel:
  `setprop {"device": "-F01", "key": "rating.3", "value": "4 A"}`. Everything past a channel is sized for that current, as
  after a breaker, and [Power](power.md#current) counts the loads of each channel by themselves.
- **Rating** is what its plate says: the range a channel can be set to, its poles and its voltage (`1–10 A, 1P, 24 V DC`).
  Typing it leaves the set currents as they are.
- Its **0 V** is the point `M` and its **reset input** a symbol of its own, `RST`, placed for the same device. A **signal
  contact** is drawn as any NO, NC or change-over contact of the device, and listed under **Contacts offered**.

A channel with a wire and no current set is not known: what is past it is not judged, and the wire from the supply to the
protector is sized for all the supply can give
([Checks](checks/ratings.md#wire-or-cable-rated-below-its-protective-device)).

### Network connections

A device that is on a network says so in **Network connections**: a drive, a valve block, a panel PC, a PLC slot. It has one
connection for each network it is on. A PLC node has none of its own: they are its slots', the CPU's or the coupler's first.

- **Network**: PROFINET, EtherCAT, EtherNet/IP, Modbus TCP, PROFIBUS, IO-Link and others, or **Custom**.
- **Name**: which one it is, where the project has several of a type (`Line 1`), or what a custom one is.
- **Address**: an IP address (`192.168.0.10`) or a number (`4`).
- **Ports**: the names printed on the device, with a comma between them (`X1 P1, X1 P2`).
- **The cable at each port**: a line for each port, with the port at the cable's other end. Picking one adds a cable between the
  two, with the next free tag; picking another moves its far end, and **No cable** takes it off this port.

A network cable is a cable of the project like any other: its cable type, length and tag are set in
[Cables](cables.md), it is in the cable schedule, and it is on the BOM by its part, premade ones only
unless [the BOM's **Cables** choice](reports.md) says **All**. It needs no wires on a schematic. The cables
between the ports are what the [network page](plc.md#the-network-page) is drawn from. A port given another name keeps its
cable. Two cables at one port is [a row in Checks](checks/devices.md#network-port-with-two-cables), and so is a cable at [a port that is
gone](checks/devices.md#cable-at-a-network-port-that-is-gone).

A CPU, a bus coupler and a communication slot come with one connection when they are added, at the top of their Properties. Its
network is the one most connections of the project have, IO-Link not counted, and blank when the project has none yet. Change it,
add to it or take it away like any other.

**Add a connection** adds one and **Remove** takes it away. Every field may stay blank. Checks says when an address is
[given twice on one network](checks/devices.md#network-address-given-twice) or is [one that network does not
have](checks/devices.md#address-its-network-does-not-have). A copy of a device is on the same networks and has no address there yet.
The project's connections are listed in [PLC ▸ Network](plc.md#the-plc-workspace).

```
networkconnection {"device": "-T01", "network": "profinet", "name": "Line 1", "address": "192.168.0.20", "ports": ["X1 P1"]}
networkconnection {"device": "-T01", "connection": 1, "address": "192.168.0.21"}
networkconnection {"device": "-T01", "connection": 1, "remove": true}
networkcable {"from": {"device": "-N01S00", "port": "X1 P1"}, "to": {"device": "-T01", "port": "X1 P1"}, "length": 15}
networkcable {"cable": "-W12", "to": {"device": "-T02", "port": "X1 P1"}}
networkcable {"cable": "-W12", "to": null}
```

### Datasheet and Link

Every part has two web addresses: **Datasheet**, the manufacturer's page or document about it, and **Link**, your
company's own place for it, such as SharePoint. They are with the part's other fields: on a device, its accessories, a
strip's parts, a connector half, an item, an enclosure, a rail or trunking run and a cable, and on the wire, cable and gland types and
the ferrule. Only the address is kept, never the document.

- The small button beside an address opens it in your browser. A row of the Devices, Cables and Parts lists that has one
  offers **Open datasheet** and **Open link** in its menu (right-click).
- An address starts with `http://` or `https://`; anything else is refused as you type it, and is not opened.
- **Datasheet** and **Link** are columns of the three lists, off until you tick them, and are in the CSV while they show.
- A cable with none of its own has its type's, as the rest of its part does; a strip's part has the project's.
- On the BOM a row shows the address its devices give. When two of them give different ones it shows `?`.

Only a click opens an address: no command does, so an agent cannot. It can read and set them:
`partset {"device": "-K01", "datasheet": "https://example.com/ct-9a.pdf"}` (`null` clears one).

## Find and list devices

- The **Device browser**, left of the page: a search and, on the same line, four buttons that group the devices **By type**,
  **By location** or **By function**, or list them **Not grouped**. **Not on a page yet** comes first. A type is the letter
  of the tag with what it stands for (`K Contactors and relays`), typed in [Tag settings](#tag-settings) or with a symbol in the
  Library; until it is typed, with the types of the devices under it (`K Switching`); a location or function has its description beside it. A
  row says the tag, the description and where the device is drawn. A right-click has **Go to**, **Properties**, **Rename…**,
  **Place its next symbol**, **Go to in Devices**, **Go to on the panel**, **Duplicate** and **Delete**. A click goes to the device's first symbol, or places a device that has none
  ([Place a device from the Devices list](#place-a-device-from-the-devices-list)).
- **Devices ▸ Devices**: one row per device with Tag, Description, Manufacturer, Manufacturer Part
  No, Location, Function, Qty (how many of its main part), Include in BOM, Rating, Current drawn, Heat loss (in W, at rated load), then two pages to go to:
  **Symbols**, where it is drawn ("not yet" for a device drawn nowhere), and **On panel**, the page of its place on the panel (To place while it has none, or `- - -`
  when its location has no enclosure). **Symbol name** and **Parts** (how many lines its parts have) are off until you tick them. The chips
  over the table each say how many rows they hold: **All**, **Provisional**, **Not on a page yet**, **No
  part**, **Not in panel**. **Group** in the ribbon groups by the next groupable column in turn. Many
  devices can be edited at once ([Workspace](workspace.md#the-lists)).
- **Size W × H × D (mm)** and **Mounting** in that table are what the [panel layout](panel-layout.md#datasheet-values) draws the
  device by, and both are edited in place: a size typed as `45x90x75` (or `45x90`), a mounting picked from its list. They
  are off until you tick them: right-click a column title, or **Columns**. An empty cell clears the value. A part
  carries no size of its own: each device has the one typed for it or accepted from 3D.
- **Rating** in that table is what the device is rated or set at: a breaker's or fuse's rated current and an overload
  relay's setting range, with the curve or class (`curve B, 16 A`), a contactor's AC-3 current, a power supply's output
  current, a transformer's power. It is [`- - -`](workspace.md#blank-cells) for a device that has none, such as a terminal strip. **Search** finds it (`16 A`).
- **Current drawn** is what a motor, lamp, coil, sensor, PLC slot or power supply takes, the same figure
  as in [Power](power.md#current). One that is typed is shown as it is; one worked out from a power says so
  (`0.125 A worked out`), and its tooltip says from what. One that is not known is blank, and its tooltip says why: a
  motor needs its rated current or [what it is worked out from](#a-motors-figures), and a lamp or coil with only a power needs the voltage of the potential it is
  on. No voltage is assumed. A breaker or a terminal strip draws nothing of its own: `- - -`.
- The ribbon's **Add**, **Place**, **Duplicate**, **Delete**, **Its page** and **On panel** act on what is picked
  ([Workspace](workspace.md#the-lists)). **Duplicate** copies the device's description, parts, ratings,
  location, function and [sub-parts](#sub-parts), not its symbols, wires or links. A copied terminal strip has the same
  terminals, all [spare](terminal-strips.md#terminals--strips); a copied PLC slot goes in the next
  free slot of its node, and a copied node takes its slots with it ([PLC](plc.md)). A busbar, a sub-part and a device with
  no numbered tag are not duplicated.
- **Devices ▸ Parts list** is the bill of materials as a table, and **Devices ▸ Purchase list** what to order (see [Reports](reports.md)).
- **Devices ▸ Structure** is the project's locations and functions (see [Locations](locations.md)).
- The device wheel's **Go to contacts** goes to its symbol on another page; it is greyed when
  there is none.

The list goes on a page of the book by **Add to project**, and **Update page** gives that page the list's search, order, headings and
columns: see [Reports](reports.md#device-list-terminal-list-and-io-list).

## Import a device list

An instrument list or a motor list kept in Excel comes in as devices, before anything is drawn.

1. **Import** on the ribbon of **Devices ▸ Devices**. **Choose…** the `.csv` or `.xlsx`; a
   workbook with several sheets asks which.
2. **Look at the columns.** Each is matched to a field by its heading, in English, German or French, with its first value
   beside it. Change any of them; a column that is **Not used** goes nowhere.
3. **Look at the rows.** Each is **New**, **Changed** (with what it was and what it becomes), **The same** or **Not read**,
   and why. Untick a row to leave it out; one that is **Not read** does not go in, so it has no tick.
4. **Import.** The whole list is one step to undo.

What a list can have: **Tag** (the one column it must have), Description, Location, Function, Symbol, Manufacturer,
Manufacturer Part No, Supplier, Supplier Part No, Rating, Rated power, Rated voltage and Rated current.

- **A device the project has** is changed only where the row has a value. A blank cell changes nothing, and nothing is
  deleted because it is not in the list.
- **A new device is on no page yet.** It is under **Not on a page yet**, and is placed from there
  ([Place a device from the Devices list](#place-a-device-from-the-devices-list)).
- **Symbol** (or Type) sets the symbol when it is the exact name or key of one, such as `Motor, 3-phase` or `motor3`.
  Any other word is said and left: choose the symbol when you place the device. A device that has a symbol keeps it.
- **Rated power, voltage and current** need the device's symbol, which says what ratings it has. Put the unit in the
  cell or in the heading, `Rated power (kW)`: a power with no unit is not guessed.
- **A full designation** in the Tag column, `=F1+CP1-K01`, gives the function and the location too.
- **A tag twice** counts once: the first row goes in and the later one says which row has it.

A list may have 20,000 rows, 64 columns and 8 MB. An old `.xls` is saved as `.xlsx` first. Typed: `importlist {"path":
"C:/lists/motors.csv", "dry_run": true}` shows the same preview; an agent gives the list as `text` (CSV), never a path.
What each row and column becomes is set out in [Importing a list](../design/lists.md). An I/O list comes in the same way
([PLC](plc.md#import-an-io-list)).

## Delete

- The device wheel's **Delete device** deletes the device with every symbol on every page, in one
  undo step. The typed tool (`devicedelete`) asks first: `Delete -K01 and its 2 symbols on page 1?`
- Deleting one symbol removes only that symbol: `Removed -K01's NC contact 21/22 (page 2); -K01 is
  still shown on page 1.`
- Deleting a device's last symbol deletes the device: `Deleted -K01 with its last symbol; U brings
  it back.`
- A device deleted either way takes its [sub-parts](#sub-parts) with it.

Typed: `devicedelete {"device":"<id>"}` answers what went (`Deleted -K01 with its 3 symbols on pages 2, 3 and its
place on the panel; 6 wires now end free.`). `ecadduplicate {"device":"<id>"}` (or `cable`, a tag) makes the copy,
and `devices` and `cables` take lists: one copy each, in one undo step.
`ecaddelete` deletes a wire, device or cable (`wire`, `device` or `cable`), or lists of them together (`wires`, `devices`,
`cables`); its answer says in `how` what else happened: `deleted`, `kept_wires` (a cable's wires stay, with how many),
`released_cards` (a node's slots left it, with how many) or `several`. What each device command takes and
answers is in `describe_command`.

## Numbering and renumbering

**Renumber devices** (Draw ▸ Number, or **Renumber** in Draw ▸ Place) opens the Renumber
dialog: **What** (Devices, Cables, Wires, Terminal blocks, All), **Which** (All, the selection,
Provisional, a Prefix, a Folder), **Start**, and a preview of every row, old → new, in
**drawing order**: page in book order, then column, then row of the sheet grid. **Apply n** writes
it as one undo step.

- **Fixed.** Typing a tag fixes it: Renumber and Finalise never change it. The **Fixed** box beside
  Tag releases it (the tag stays). A fixed tag is marked `F` in the lists, never on the sheet.
- **Wires.** Which's Provisional reads **Unnumbered**: the nets with no number yet, fixed numbers left alone.
  **Clear fixed numbers too** (Which: All) takes every wire number off first, typed ones included, then numbers
  every wire; the preview lists each fixed number it changes.
- Typed: `renumber {"kind":"devices","scope":"all","preview":true}` previews;
  `renumber {"kind":"devices","scope":{"prefix":"-K"},"start":1,"digits":2}` applies. `"clear_fixed":true` with
  `"kind":"wires","scope":"all"` clears and renumbers the wires. The answer
  says which in `how`: `preview` (the rows, each with `old`, `new`, `at` and `change`: `change`,
  `fixed`, `same`; the counts; and `change_count`, which an Apply passes back as `based_on`),
  `renumbered` (how many devices, cables, wires and terminal blocks changed) or `unchanged`.

### Provisional tags

**Settings ▸ Text and tags ▸ Provisional tags** gives new devices
`-K?1`, cables `-W?1` and new nets `24V-?` until you finalise. Checks lists each provisional tag
and the provisional wire numbers, each with **Finalise**. **Finalise numbering** (Ctrl+Space) numbers
them after the highest number in use, in drawing order. Issuing a revision with provisional items
asks first: **Finalise numbering now**, **Issue anyway** or **Cancel**.

Typed: `numbering {"provisional":true}` (answers `provisional`, `padding` and `cable_prefix`),
`finalise {}` (answers as `renumber` does).

### Tag settings

**Settings ▸ Text and tags ▸ How tags are written**: **Digits in a tag**, with an example of how `k5` is written, **Capitals in
tags** (Upper case or As typed) and **Leading - on tags**. **The letter of each symbol** is under **More**. Typed:
`tagsettings {"padding":3,"prefixes":{"coil":"KA"}}` (`null` for a symbol goes back to its
built-in prefix; `tagsettings {}` lists them). A busbar and a cable have no symbol: their prefixes (built-in
`WB` and `W`) are the keys `busbar` and `cable` (`tagsettings {"prefixes":{"busbar":"WS","cable":"WC"}}`).

**Tag letters**, on the same page, is a table of every letter of the project's symbols and tags: a box for what it stands for (`K`,
Contactors and relays), how its tags are numbered, the next tag it gives and how many tags of devices and cables have it. The Device browser heads
its groups by type with the words; blank, it says the types of the devices under the letter. The words are the project's, up to 60
characters. The last row adds a letter of your own: type it and what it stands for. The cross at its end takes it off again; where
tags have the letter it says how many and asks first, and the tags stay. Typed:
`tagsettings {"letter_words":{"K":"Contactors and relays"}}` (`null` takes them away).

## Make a device from a drawing

Plain lines can become a device of their own, with connection points you add. This is also the
fastest way to check the basics by typing. Type each line in the command window (Ctrl+/) and press
Enter or **Run**.

1. **Draw a rectangle.** `line 0,0 40,0 40,20 0,20 c` draws four lines.
2. **Make it a device.** Select the four lines by dragging a box around them, then type
   `convertcomponent` (or click **Symbol from drawing** in Library ▸ Symbols). The reply is
   `Device <id> created from 4 objects.` Note the ID. The rectangle now selects as one.
3. **Give it a connection point.**
   `addconnectionpoint {"handle":"<handle of the right-hand line>","at":[40,10]}` puts connection
   point `1` at 40,10 on the right-hand edge. Or type `addconnectionpoint` alone, then `40,10`,
   Enter, and Enter again to finish; clicking on an edge works too, and `N` names the next point. The device's wheel has
   **Add connection point** beside **Make symbol**.
4. **Place a coil.** `place {"at":[100,0],"rotation":90}` places the coil turned 90°; its
   connection points land at 95,0 and 105,0.
5. **Wire them.** `wire {"points":[[40,10],[70,10],[70,0],[95,0]]}`. Both ends land on connection
   points, so the line is a wire.
6. **Move it.** Move the rectangle with its connection point 5 mm down (select it, then `move` and
   two points, or the wheel's **Move**). The wire's end follows to 40,5 and stays attached.
7. **Undo and redo.** `u` three times, then `redo` three times: the drawing steps back and
   forward exactly, with the same IDs. `undo {"mode":"mark"}` is refused as not supported.
8. **A second page.** `newpage {"title":"2"}`, then `wire {"points":[[0,0],[30,0]]}`. Its ends are
   free, so it is a line with no wire yet and no label. Switch to page 1 and back: page 2 still
   holds it.
9. **Close and reopen.** Close the project and open the file again. The drawing, the
   connections and the undo history are as they were.
10. **The ID survived.** `setprop {"device":"<the ID you noted>","key":"tag","value":"-K1"}` is
    accepted (an ID that does not exist is refused). `u` undoes it; `u` again steps back into the
    history from before the close; `redo` brings it forward.

A device made this way has no tag until you give it one. Its device wheel offers **Make symbol**,
which turns the drawing into a project symbol you can place again ([Library](library.md)).

## Limits

- Tag texts and connection point labels are placed automatically; move a text with
  **Scoot** or **Move text** on its wheel. A tag text cannot be edited on its own: change the tag.
- Links between devices are set by command only (`linkdevices`, `unlinkdevices`); no panel shows them yet.
- On a panel layout page, the Device browser's
  **Not in panel yet** rows place footprints; see [Panel layout](panel-layout.md#place-devices).
- A strip's undrawn terminals and a PLC slot's undrawn channels are not offered by the Devices list.
