# Connectors

A connector is one device (`-X10`) with up to two halves that mate: a socket half and a plug half. Pin 3
of the socket half (`-X10.S:3`) and pin 3 of the plug half (`-X10.P:3`) are one net, on any pages. Each
pin is a connection point. A bulkhead is a one-piece connector through a panel wall: one connection point
per pin, reached by wires from both sides, with no halves.

Words used here are in the [glossary](../reference/glossary.md).

## Place a connector

1. In the tool strip, open the **Device** group and choose **Connector** (or type `connector` in the
   command window). The connector maker opens beside the drawing.
2. Answer its questions, or press Enter for the offered answer:
   - **Connector**: Enter for a new one, or type an existing connector's tag to add a half to it.
   - **Halves**: socket only, plug only, or plug and socket.
   - **Type**: Plain, M12, D-sub, RJ45, USB-A or USB-B.
   - **Pins**: how many (1 to 64). **Pin names**: numbers, letters, or your own names (`L, N, PE`).
   - **Draw**: **Row** (all pins in a row, placed with one click) or **Pins** (pin by pin across wires).
3. With **Pins**, draw a line across the wires: the intent line names the wires it cuts before you click.
   One pin pair lands on each wire. Each wire is split, and both parts keep one wire number, since they
   are one net through the mate. Enter ends the tool.
   The names of the halves (`S`, `P`) show at each wire while you draw the line: the socket goes above the plug, or left
   of it on a wire across the page. **X** swaps the halves and **R** turns the pins end for end, before the first point
   or after it; either puts the plug where the socket was, and the next line keeps it so.
   With one half (socket only or plug only), each wire runs through its pin: both parts land on the pin, so
   the circuit and the wire list carry on past it. A half is drawing; it never breaks a circuit.

A single pin placed from **Symbol** (or `place`) on a wire lies along that wire too, whatever its rotation: 180 or 270
turns it end for end, 0 and 90 leave it.

A later group of pins on the same connector (give its tag at **Connector**, or `device`) takes the next free pins,
or the names you give in order: `pin` and `names` `["7", "5", "2", "12"]` put 7, 5, 2 and 12 on the wires the
line cuts, left to right. Fewer names than wires is refused. A wire teed onto two of the wires (two leads sharing a
terminal) stays on both after they are split.

To draw the second half on another page, run **Connector** again there and type the first half's tag at
**Connector**: **Halves** then offers the missing half. A half that already exists is refused:
`-X10 already has a socket half. Place a plug half, or Enter for a new connector.`

Two halves drawn as two connectors (the socket as `-X10`, the plug as `-X11`) are made one by giving the second the
first's tag and choosing **Merge** (`setprop {"device": "-X11", "key": "tag", "value": "-X10", "conflict": "merge"}`): pin 3
of one then mates with pin 3 of the other. The half keeps its wires, its own part and its own location; a second part typed
on the whole connector becomes an accessory of the half ([devices](devices.md#tags)). When both draw
the same pin of the same half, it is refused with that pin named.

Single pins and pin pairs can also be placed from the symbol picker (`socket4`, `plug4`, `pinpair`,
`pins`, `pinp`, and others); give **Device** to join an existing connector.

## Read and change it

- Hovering a pin shows its name with its half: `-X10.S:1`.
- Each half shows where the other half is drawn, as a reference in the project's style (see
  [References](references.md)): under it, or right of it when its pins and wires leave it downwards. Two halves drawn
  together show none.
- The inspector shows the pin count and, for each half, its
  own location: **Location (socket)** and **Location (plug)**. An unset half shows the device's location
  faint.
- From the datasheet, a connector takes **Rated current per contact**, **Rated voltage**, **IP rating
  (mated)** and **Largest cross-section**, one field at a time. They show in the inspector's Device tab
  and in a BOM rating column; a connector draws no rating line.
- **Rename pin** (on the pin's wheel beside **Edit symbol**: it asks for the name in a box; or `pinlabel`) renames a pin on both halves, or moves one drawn
  pin to its half's next free pin.
- The BOM has one row per half, each at its own location, with its own description (`D-sub socket,
  9-way`, `D-sub plug, 9-way`). A connector bought as one part, both halves under one number, takes that part itself
  (**Parts (BOM)** in the inspector, or `partset`): it is one row under the connector's own tag, and its halves then need
  no part of their own. Each half is a line of its own under **Parts (BOM)**, named by its tag (`-X10.S`, `-X10.P`), with the fields
  every part has: supplier, Qty, pack sizes and the two ticks included. A half left out of the BOM is not asked for a part. A half that has one keeps its row too:
  everything typed is listed, and Checks says so (**Part on a whole connector and on its halves**), since the connector may
  then be bought twice. A half that is
  not drawn is listed once it has a part; without one it is what the connector plugs into, and nobody is asked for it.
- An accessory of a connector (a hood, a coding pin) is for one half: **Connector half** in its fields picks `-X10.S` or `-X10.P`
  (`partline {"device": "-X10", "line": 1, "set": {"half": "p"}}`), and the BOM lists it under that half's tag, at its location. Until
  one is picked it goes with the first half drawn.

Settings ▸ Standards ▸ **Connectors** holds the separator between the tag and the half (`.`), the names
of the socket and plug halves (`S`, `P`), the description of each family's
halves, and the answers the maker offers first. Changing a half name changes every half tag, the hover,
the wire report and the BOM at once.

A connector that belongs to a device (a sensor's own plug) is that device's [sub-part](devices.md#sub-parts):
`subpart {"device": "<connector id>", "of": "-B07", "name": "X01"}` prints it `-B07 X01`, and its half `-B07 X01.P`.

## Checks

| Check | Means |
| --- | --- |
| Connector pin drawn twice on one half | Two symbols draw the same pin of one half, on one page (whatever its wires) or with no wire on one of them |
| Connector pin drawn on two pages with different wires | One pin of a half has a wire on each page and they are not the same wire: a row for each drawing, naming the pages, and **Go to** opens that one. **Move to next free** gives that drawing the next free pin |
| Connector halves of two families | The halves are of different types (D-sub and M12) |
| Connector halves of two sizes | The halves have different pin counts |
| Connector pins without a mate | A pin is drawn on one half only |
| Connector pin beyond its pin count | A pin number is past the connector's pin count |

A pin drawn again on another page with the same wire or net is fine and has no row. ECAD never draws a pin a second
time itself; two branches that each drew it give one when they are merged.

A family or size row that is meant (an adapter between them) can be ignored like any other
([Checks](checks.md#ignoring-a-row)).

## The connector plan

**Terminals ▸ Connectors** lists every pin with what lands on its socket and on its plug, spare pins too, and puts the list on a page
of the book: see [Connector plan](reports.md#connector-plan).

## Command window

```
connector {"halves": "both", "family": "m12", "pins": 4, "names": "numbers", "layout": "pins",
           "line": [[x, y], [x, y]]}
connector {"device": "-X10", "halves": "plug", "layout": "row", "at": [x, y]}
connector {"device": "-X10", "layout": "pins", "line": [[x, y], [x, y]], "pin": "7", "names": ["7", "5", "2", "12"]}
place {"symbol": "pinpair", "device": "<connector id>", "pin": "3", "at": [x, y]}
pinlabel {"device": "<connector id>", "pin": "3", "to": "PE"}
setprop {"device": "<connector id>", "key": "pins", "value": "9"}
partset {"device": "-X10.S", "manufacturer": "Example Ltd", "manufacturer_part_no": "EX-9S"}
setlocation {"device": "-X10.P", "value": "+FIELD"}
setprop {"device": "<connector id>", "key": "rating.current", "value": "16 A"}
```

`connector` also takes `rotation` (0, 90, 180 or 270; pins on wires lie along their wire, so 0 or 180, which turns
them end for end), `swap` (the halves swapped, in a row or on each wire), `wire` (the one wire a pin lands on) and
`page`. A half's tag (`-X10.P`) sets that half alone: its location, and its part, whole (`partset {"device":"-X10.P","supplier":"Example Supplies","qty":"2","pack_size":"1, 5"}`); a half is counted in
pieces. Each call is one transaction.

## Limits

- The maker offers more types (M8, heavy-duty, coded M12 variants, USB-C and others), hoods and
  housings, and saving a type; these are greyed: not in the connector library yet.
- Pin descriptions are not set in the maker; names are.
- There are no cordsets.
- A bulkhead is not on the [connector plan](reports.md#connector-plan), which has a socket side and a plug side.
