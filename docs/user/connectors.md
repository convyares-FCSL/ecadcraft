# Connectors

Answer the connector builder's questions, then click where the pins go. A connector is one device (`-X10`) with up to two
halves that mate: a socket half and a plug half. Pin 3 of the socket half (`-X10.S:3`) and pin 3 of the plug half (`-X10.P:3`) are one net, on any pages. Each
pin is a connection point. A bulkhead is a one-piece connector through a panel wall: one connection point
per pin, reached by wires from both sides, with no halves.

Words used here are in the [glossary](../reference/glossary.md).

## Place a connector

1. Press **Connector** on the ribbon (Draw ▸ Home). The connector builder opens in the tool's [card](drawing.md#the-tool-card).
2. Answer its questions, or press Enter for the offered answer:
   - **Connector**: Enter for a new one, or type an existing connector's tag to add a half to it.
   - **Halves**: socket only, plug only, or plug and socket.
   - **Type**: one [saved in this project](#a-type-of-your-own), which stand first, one of the [listed types](#types), or **Custom** and a name
     of your own. A saved type answers the questions after it, so only **Draw** is left.
   - **Pins**: the type's usual counts are offered; any from 1 to 64 can be typed. **Pin names**: the type's usual names where it has
     some (`L1, L2, L3, N, PE`), numbers, letters, or your own names (`L, N, PE`).
   - **Draw**: **Row** (all pins in a row, placed with one click) or **Pins** (pin by pin across wires).

   ![The connector builder with an M12 connector: what each pin carries, and the pieces to buy](../images/guides/connectors-builder.png)

   Once the pins have their names, the builder has a box for each to say what it carries (`CAN H`), and under **Hood and housing** a
   tick for each piece to buy with each half: **Hood**, **Housing**, **Crimp contact** (one for each pin), **Coding pin** and
   **Dust cap**. A tick is a line under that half's parts, with no part number yet: fill it in under **Parts (BOM)**. Nothing is
   added that is not ticked, and nothing has to be filled in.
3. With **Pins**, draw a line across the wires: the intent line names the wires it cuts before you click.
   One pin pair lands on each wire. Each wire is split, and both parts keep one wire number, since they
   are one net through the mate. Enter ends the tool.
   The names of the halves (`S`, `P`) show at each wire while you draw the line: the socket goes above the plug, or left
   of it on a wire across the page. **X** swaps the halves and **R** turns the pins end for end, before the first point
   or after it; either puts the plug where the socket was, and the next line keeps it so.
   With one half (socket only or plug only), each wire runs through its pin: both parts land on the pin, so
   the circuit and the wire list carry on past it. A half is drawing; it never breaks a circuit.

![One connector drawn across four wires: a pin pair on each, the socket above the plug](../images/guides/connectors-across-wires.png)

A single pin placed from **Symbol** on a wire lies along that wire too, whatever its rotation: 180 or 270
turns it end for end, 0 and 90 leave it.

A later group of pins on the same connector (give its tag at **Connector**) takes the next free pins,
or the names you give in order, on the wires the line cuts, left to right. Fewer names than wires is refused. A wire teed onto two of the wires (two leads sharing a
terminal) stays on both after they are split.

To draw the second half on another page, run **Connector** again there and type the first half's tag at
**Connector**: **Halves** then offers the missing half. A half that already exists is refused:
`-X10 already has a socket half. Place a plug half, or Enter for a new connector.`

Two halves drawn as two connectors (the socket as `-X10`, the plug as `-X11`) are made one by giving the second the
first's tag and choosing **Merge**: pin 3
of one then mates with pin 3 of the other. The half keeps its wires, its own part and its own location; a second part typed
on the whole connector becomes an accessory of the half ([devices](devices.md#tags)). When both draw
the same pin of the same half, it is refused with that pin named.

Single pins and pin pairs can also be placed from the Symbol library (`socket4`, `plug4`, `pinpair`,
`pins`, `pinp`, and others); give **Device** to join an existing connector.

## Types

| Group | Types, with the word a command takes |
| --- | --- |
| Plain | Plain `plain` |
| M8 | M8 `m8`, M8 B-coded `m8b`, M8 D-coded `m8d` |
| M12 | M12 `m12`, M12 A-coded `m12a`, M12 B-coded `m12b`, M12 D-coded `m12d`, M12 X-coded `m12x`, M12 S-coded `m12s`, M12 T-coded `m12t`, M12 K-coded `m12k`, M12 L-coded `m12l` |
| Circular | 7/8" `seven_eighths`, M16 `m16`, M23 signal `m23`, M23 power `m23_power`, Circular push-pull `push_pull` |
| Heavy-duty | Heavy-duty `heavy_duty`, Heavy-duty modular `heavy_duty_modular` |
| Automotive | Sealed automotive `automotive` |
| Panel | Plug-in terminal block `terminal_plug`, DIN rail bus `rail_bus` |
| Power | IEC 60309 `iec_60309`, IEC 60320 C13/C14 `iec_c13`, IEC 60320 C19/C20 `iec_c19`, Domestic mains `domestic` |
| D-sub | D-sub `dsub`, D-sub high-density `dsub_hd` |
| Data | RJ45 `rj45`, RJ45 plug and socket `rj45_mated`, USB-A `usba`, USB-B `usbb`, USB-C `usbc` |
| Coaxial | Coaxial `coaxial`, BNC `bnc`, SMA `sma` |
| Fibre | Fibre LC `fibre_lc`, Fibre SC `fibre_sc`, Fibre ST `fibre_st`, Fibre MPO `fibre_mpo` |
| Not listed | **Custom**: any name, typed (`custom:Hopper plug`) |

The type gives the pin counts and the pin names offered first, and what each half is called on the BOM. None of them is a limit.
A row of a count that has no ready-drawn half is drawn as single pins, 5 mm apart.

## A type of your own

A connector you use again can be saved as a type, under a name, in the project:

- In the connector builder, once the pins have their names: **Save as type**, at the bottom. It keeps the type, the pin names, what each
  pin carries, the pieces ticked and how it is drawn. The builder goes on, so the connector can still be placed.
- In Properties, on any symbol of a connector, under **Notes and attributes**: **Save as type**. It keeps the part numbers filled in under **Parts (BOM)** as well.

Next time it stands first among the types, under **This project**. Pick it and the builder shows its pins, descriptions and pieces, to
change for this connector before it is placed. With one half, only that half's parts are taken.

A type is a pattern: a connector takes a copy of it when it is placed. Renaming, replacing or deleting a type changes no connector already
drawn. To change a type, save again under its name: the button then says **Replace**.

Settings ▸ **Terminals and connectors** ▸ **Connector types** is a tab that lists them: pick one, then **Rename** or **Delete…**. On the tab **Connectors**, under **A new connector starts as**, the
type first offered is picked from the list of types, yours included, or **Custom…** and a name. When a type is deleted
that is the one first offered, Plain is offered again.

A name that is a listed type's already (`M12`, `Plain`, `Custom`) is refused. In the same table **Promote to
standard** moves one into the project's standard ([styles](styles.md#style-catalogues)).

## Pin descriptions

What a pin carries (`CAN H`, `24 V supply`) is one text for the pin, on both halves. Type it in the builder, or later in Properties: on a
pin's symbol, **Description**; on a whole half, **Pin descriptions**, a row for each pin. It shows when you hover the pin and in the
[connector plan](reports.md#connector-plan). It stays with the pin when the pin is renamed. A blank one is left blank; no check asks for it.

It is not on the drawing until you turn on Settings ▸ **Terminals and connectors** ▸ **Connectors** ▸ **Pin descriptions on the drawing**: each pin's name is
then followed by its description, along its wire.

## Read and change it

- Hovering a pin shows its name with its half: `-X10.S:1`.
- Each half shows where the other half is drawn, as a reference in the project's style (see
  [References](references.md)): under it, or right of it when its pins and wires leave it downwards. Two halves drawn
  together show none.
- Device properties shows the pin count and, for each half, its
  own location: **Location (socket)** and **Location (plug)**. An unset half shows the device's location
  faint.
- From the datasheet, a connector takes **Rated current per contact**, **Rated voltage**, **IP rating
  (mated)** and **Largest cross-section**, one field at a time. They show in Device properties
  and in a BOM rating column; a connector draws no rating line.
- **Rename pin** (on the pin's wheel beside **Edit symbol**: it asks for the name in a box) renames a pin on both halves, or moves one drawn
  pin to its half's next free pin.
- The BOM has one row per half, each at its own location, with its own description (`D-sub socket,
  9-way`, `D-sub plug, 9-way`). A connector bought as one part, both halves under one number, takes that part itself
  (**Parts (BOM)** in Device properties): it is one row under the connector's own tag, and its halves then need
  no part of their own. Each half is a line of its own under **Parts (BOM)**, named by its tag (`-X10.S`, `-X10.P`), with the fields
  every part has: supplier, Qty, pack sizes and the two ticks included. A half left out of the BOM is not asked for a part. A half that has one keeps its row too:
  everything typed is listed, and Checks says so (**Part on a whole connector and on its halves**), since the connector may
  then be bought twice. A half that is
  not drawn is listed once it has a part; without one it is what the connector plugs into, and nobody is asked for it.
- An accessory of a connector (a hood, a coding pin) is for one half: **Connector half** in its fields picks `-X10.S` or `-X10.P`, and the BOM lists it under that half's tag, at its location. Until
  one is picked it goes with the first half drawn.

Settings ▸ **Terminals and connectors** ▸ **Connectors** holds the separator between the tag and the half (`.`), the names
of the socket and plug halves (`S`, `P`), the description of each family's
halves, and the answers the builder offers first. Changing a half name changes every half tag, the hover,
the wire report and the BOM at once.

A connector that belongs to a device (a sensor's own plug) is that device's [sub-part](devices.md#sub-parts). It
prints as `-B07 X01`, and its half `-B07 X01.P`.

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

**Wiring ▸ Connectors** lists every pin with what lands on its socket and on its plug, spare pins too, and puts the list on a page
of the book: see [Connector plan](reports.md#connector-plan).

## Limits

- A type you save is in this project; there is no library of them to share between projects yet. The listed types are the same in every
  project.
- A one-piece type (a bulkhead) cannot be saved as a type: it has no pin names, descriptions or halves to keep.
- The builder sets descriptions and pieces to buy for a new connector's first pins; a group added later, or a connector that is there
  already, takes them in Properties.
- A half of a type other than Plain, M12 and D-sub is drawn with the plain pin symbols.
- There are no cordsets.
- A bulkhead is not on the [connector plan](reports.md#connector-plan), which has a socket side and a plug side.

## Command window

For a script or an agent, or typed in the [command window](drawing.md#the-command-window).

```
connector {"halves": "both", "family": "m12", "pins": 4, "names": "numbers", "layout": "pins",
           "line": [[x, y], [x, y]]}
connector {"device": "-X10", "halves": "plug", "layout": "row", "at": [x, y]}
connector {"device": "-X10", "layout": "pins", "line": [[x, y], [x, y]], "pin": "7", "names": ["7", "5", "2", "12"]}
place {"symbol": "pinpair", "device": "<connector id>", "pin": "3", "at": [x, y]}
pinlabel {"device": "<connector id>", "pin": "3", "to": "PE"}
setprop {"device": "<connector id>", "key": "pins", "value": "9"}
setprop {"device": "<connector id>", "key": "pin.3.description", "value": "CAN H"}
connector {"family": "m12a", "pins": 5, "layout": "row", "at": [x, y], "descriptions": {"4": "CAN H", "5": "CAN L"},
           "parts": {"socket": ["dust_cap"], "plug": ["hood", "crimp_contacts"]}}
connectortype {"name": "Level sensor", "family": "m12a", "pins": 4, "descriptions": {"4": "Level signal"}, "parts": {"plug": ["hood"]}}
connectortype {"name": "Level sensor", "device": "-X10", "replace": true}
connector {"family": "Level sensor", "halves": "plug", "at": [x, y]}
setstyle {"catalogue": "connector", "name": "Level sensor", "rename": "Tank sensor"}
deletestyle {"catalogue": "connector", "name": "Tank sensor"}
setprop {"device": "-X11", "key": "tag", "value": "-X10", "conflict": "merge"}
subpart {"device": "<connector id>", "of": "-B07", "name": "X01"}
partline {"device": "-X10", "line": 1, "set": {"half": "p"}}
partset {"device": "-X10.S", "manufacturer": "Example Ltd", "manufacturer_part_no": "EX-9S"}
setlocation {"device": "-X10.P", "value": "+FIELD"}
setprop {"device": "<connector id>", "key": "rating.current", "value": "16 A"}
```

`connector` with a saved type takes all of it; what the call gives itself wins: `descriptions` stand in place of the type's, `parts` are added to
its own, and `leave_out` (`[1]`) leaves out its pieces by their number.

`connector` also takes `rotation` (0, 90, 180 or 270; pins on wires lie along their wire, so 0 or 180, which turns
them end for end), `swap` (the halves swapped, in a row or on each wire), `wire` (the one wire a pin lands on) and
`page`. A half's tag (`-X10.P`) sets that half alone: its location, and its part, whole (`partset {"device":"-X10.P","supplier":"Example Supplies","qty":"2","pack_size":"1, 5"}`); a half is counted in
pieces. Each call is one transaction.
