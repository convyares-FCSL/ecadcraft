# Connectors

A connector is one device (`-X10`) with up to two halves that mate: a socket half and a plug half. Pin 3 of the socket (`-X10.S:3`) and pin 3 of the
plug (`-X10.P:3`) are one net, on any pages. A **bulkhead** is a one-piece connector through a panel wall: no halves, and one connection point for
each pin, reached by wires from both sides.

| To | Do this |
| --- | --- |
| Place one | **Connector** in Draw ▸ Home: [Place a connector](#place-a-connector) |
| Draw its other half on another page | [The other half](#the-other-half) |
| Use the same connector again | [A type of your own](#a-type-of-your-own) |
| Say what each pin carries | [Pin descriptions](#pin-descriptions) |
| Give it a part, a hood, a coding pin | [Parts and the BOM](#parts-and-the-bom) |
| See what is on every pin | Wiring ▸ Connectors ([Connector plan](reports.md#connector-plan)) |

## Place a connector

1. Press **Connector** in Draw ▸ Home. The connector builder opens in the tool's [card](drawing.md#the-tool-card).
2. Answer its questions, or press Enter for the answer offered:
   - **Connector**: Enter for a new one. Type the tag of one there is to add a half or more pins to it.
   - **Halves**: socket only, plug only, or both.
   - **Type**: one [saved in this project](#a-type-of-your-own), one of the [listed types](#types), or **Custom** and a name of your own.
   - **Pins**: the usual counts are offered; any from 1 to 64 can be typed. **Pin names**: the usual ones (`L1, L2, L3, N, PE`), numbers, letters, or
     your own.
   - **Draw**: **Row** for all pins in a row, or **Pins** for a pin on each wire.
3. Once the pins have names there is a box for each to say what it carries (`CAN H`), and a tick for each piece to buy with each half: **Hood**,
   **Housing**, **Crimp contact** (one for each pin), **Coding pin** and **Dust cap**. All can stay blank.
4. **Row:** click where it goes. **Pins:** draw a line across the wires; it names the wires it takes before you click. Enter ends the tool.

![The connector builder with an M12 connector: what each pin carries, and the pieces to buy](../images/guides/connectors-builder.png)

With **Pins** each wire is split at its pin, and both parts keep one number: they are one net through the connector. The names of the halves (`S`,
`P`) show at each wire while you draw. The socket goes above the plug, or left of it on a wire across the page. **X** swaps the halves; **R** turns
the pins end for end.

![One connector drawn across four wires: a pin pair on each, the socket above the plug](../images/guides/connectors-across-wires.png)

- **One half only:** each wire runs through its pin, so the circuit and the wire list go on past it.
- **More pins later:** give the connector's tag at **Connector**. They take the next free pins, or the names you give, on the wires from left to
  right. Fewer names than wires is refused.
- **Two leads on one terminal:** a wire that ends on two of the wires stays on both after they are split.
- **A single pin or a pin pair** is in the Symbol library too. On a wire it lies along that wire; 180 or 270 turns it end for end.

### The other half

Press **Connector** on the other page and type the first half's tag at **Connector**. **Halves** then offers the missing one. A half that is there
already is refused.

**Two halves drawn as two connectors** (`-X10` and `-X11`) are made one: give the second the first's tag and choose **Merge**. Pin 3 of one then mates
with pin 3 of the other. The half keeps its wires, its part and its location; a second part on the whole connector becomes an accessory of the half
([Devices](devices.md#tags)). When both draw the same pin of the same half, it is refused, and the pin is named.

## Types

| Group | Types |
| --- | --- |
| Plain | Plain |
| M8 | M8, M8 B-coded, M8 D-coded |
| M12 | M12, and A, B, D, X, S, T, K and L-coded |
| Circular | 7/8", M16, M23 signal, M23 power, Circular push-pull |
| Heavy-duty | Heavy-duty, Heavy-duty modular |
| Automotive | Sealed automotive |
| Panel | Plug-in terminal block, DIN rail bus |
| Power | IEC 60309, IEC 60320 C13/C14, IEC 60320 C19/C20, Domestic mains |
| D-sub | D-sub, D-sub high-density |
| Data | RJ45, RJ45 plug and socket, USB-A, USB-B, USB-C |
| Coaxial | Coaxial, BNC, SMA |
| Fibre | Fibre LC, SC, ST and MPO |
| Not listed | **Custom**: any name |

The type gives the pin counts and names offered first, and what each half is called on the BOM. None of them is a limit. A half that has no
ready-drawn symbol for its count is drawn as single pins, 5 mm apart.

## A type of your own

Save a connector you use again, under a name:

- **In the builder,** once the pins have names: **Save as type**, at the bottom. You can go on and place the connector.
- **From one that is drawn:** **Save as type** in its Properties, under **Notes and attributes**. This keeps its part numbers too.

It keeps the type, the pin names, what each pin carries, the pieces ticked and how it is drawn. Next time it stands first among the types, under
**This project**. With one half, only that half's parts are taken.

- **A connector takes a copy** when it is placed. Renaming, replacing or deleting a type changes no connector already drawn.
- **To change a type,** save again under its name: the button then says **Replace**. The name of a listed type (`M12`, `Plain`, `Custom`) is refused.

Settings ▸ **Terminals and connectors** ▸ **Connector types** lists them: pick one, then **Rename** or **Delete…**. On the tab **Connectors**, under
**A new connector starts as**, the type first offered is picked from the list of types, yours included, or **Custom…** and a name. When a type is
deleted that is the one first offered, Plain is offered again.

In the same table **Promote to standard** moves one into the project's standard ([Styles](styles.md#style-catalogues)).

## Pin descriptions

What a pin carries (`CAN H`, `24 V supply`) is one text for the pin, on both halves.

- **Type it** in the builder; or later in Properties, at **Description** of a pin's symbol, or at **Pin descriptions** of a whole half, a row for each
  pin.
- **Read it** when you rest on the pin, and in the [connector plan](reports.md#connector-plan). It stays with the pin when the pin is renamed.
- **Print it:** turn on Settings ▸ **Terminals and connectors** ▸ **Connectors** ▸ **Pin descriptions on the drawing**. Each pin's name is
  then followed by its description, along its wire.

## Read and change it

- **Rest on a pin** to read its name with its half: `-X10.S:1`.
- **Each half shows where the other is drawn,** as a [reference](references.md) under it, or right of it when its wires leave downwards. Two halves
  drawn together show none.
- **Rename a pin:** **Rename pin** on its wheel, on both halves. It can also move one drawn pin to its half's next free pin.
- **Location:** each half can have its own, at **Location (socket)** and **Location (plug)** in Device properties. One left blank shows the device's,
  faint.
- **Ratings:** **Rated current per contact**, **Rated voltage**, **IP rating (mated)** and **Largest cross-section** are in Device properties, and can
  be a column of the BOM.
- **A sensor's own plug** is a [sub-part](devices.md#sub-parts) of the sensor: `-B07 X01`, its half `-B07 X01.P`.
- **The names of the halves** (`S`, `P`), the mark between the tag and the half (`.`), and the descriptions are in Settings ▸ **Terminals and
  connectors** ▸ **Connectors**. A change there changes every half's tag at once.

### Parts and the BOM

The BOM has a row for each half, at its own location, such as `D-sub socket, 9-way`. Under **Parts** in the connector's Properties each half has a
line of its own, named by its tag (`-X10.S`, `-X10.P`).

- **Bought as one part,** both halves under one number: give the part to the connector itself. It is then one row, and the halves need no part.
- **Not both.** With a part on the connector and one on a half, everything typed is listed, and Checks says so (**Part on a whole connector and on its
  halves**): it may be bought twice.
- **A half that is not drawn** is listed once it has a part. Without one it is what the connector plugs into, and nobody asks for it. A half left out
  of the BOM is not asked for a part either.
- **A hood, a coding pin** or another accessory is for one half: pick it at **Connector half**. The BOM lists it under that half's tag, at its
  location. Until you pick, it goes with the first half drawn.

## Checks

| Check | Means |
| --- | --- |
| Connector pin drawn twice on one half | Two symbols draw the same pin of one half, on one page (whatever its wires) or with no wire on one of them |
| Connector pin drawn on two pages with different wires | One pin of a half has a wire on each page and they are not the same wire. There is a row for each drawing, and **Move to next free** gives that one the next free pin |
| Connector halves of two families | The halves are of different types (D-sub and M12) |
| Connector halves of two sizes | The halves have different pin counts |
| Connector pins without a mate | A pin is drawn on one half only |
| Connector pin beyond its pin count | A pin number is past the connector's pin count |

A pin drawn again on another page with the same wire or net is fine and has no row. Two types or sizes that are meant, with an adapter between them,
can be [ignored](checks.md#ignoring-a-row). Each is explained in [Checks: connectors](checks/connectors.md).

## Limits

- A type you save is in this project, or in its standard. There is no library of them to share yet.
- A bulkhead cannot be saved as a type, and is not on the connector plan.
- The builder asks for descriptions and pieces for a new connector's first pins. Give those of pins added later in Properties.
- A half of a type other than Plain, M12 and D-sub is drawn with the plain pin symbols.
- There are no cordsets.
- What can be typed is in [Commands and scripts](scripts.md#connectors).
