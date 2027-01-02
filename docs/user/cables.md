# Cables

A **cable** (`-W01`) groups wires that run together; each wire is one of its **cores**. Draw a short line, the **slash**, across the wires, or build the cable first
in Wiring ▸ Cables and assign wires later. The wires themselves do not change.

| To | Do this |
| --- | --- |
| Make a cable from wires on the page | **Cable** (C): [Make a cable with a slash](#make-a-cable-with-a-slash) |
| Add or take off a wire | [Add a wire, take one off](#add-a-wire-take-one-off) |
| Make cables before they are drawn, or change many | [The cable manager](#the-cable-manager) |
| Choose glands | [Glands](#glands) |
| Show shields, pairs and lengths | [Screen, pairs and length](#screen-pairs-and-length) |
| Draw it as a fan, or with no slash | [Traditional and fan view](#traditional-and-fan-view), [Drawn as text](#drawn-as-text) |

A cable that goes on to another page is in [References](references.md#cables-across-pages); the cable schedule is in [Reports](reports.md).

## Make a cable with a slash

1. Press **C**, or **Cable** in Draw ▸ Home.
2. Click on one side of the wires and move across them. A ring marks each wire it takes, and the line over the page counts them.
3. Click on the other side. The tool's [card](drawing.md#the-tool-card) asks what the cable is:
   - **Name**: the next free tag, or yours.
   - **Cable type**: one of the project's, or **New type…** and its name, such as `H07RN-F 4G1.5`: its cores are read from it.
   - **Length**, in metres.
   - The cores, each with its colour and wire. Pick another wire for a core and the two change places. One left over is **Spare**.
4. Press **Enter**. **Cancel** or Esc takes the slash away again.

- **Never ask:** tick **Don't ask again** in the card. **Settings ▸ Drawing ▸ Ask after a cable is drawn** turns the question on again.
- **One cable for each wire.** A slash across a wire of another cable is refused. For two cables between the same points see [Cables side by
  side](#cables-side-by-side).
- **The line** of a cable is dashed, its cores solid; **Settings ▸ Wires and cables ▸ Cables ▸ Cable line** makes it solid.

### An existing cable

Pick it in the card, or in Device properties, while the tool runs, and draw the slash.

- **One not drawn yet** takes the wires as its cores.
- **One drawn already** is shown again, on any page and as often as you need: its power cores on one page, its signal cores on another. Wires in no cable become its next spare
  cores. Each slash [shows its own cores](#which-cores-a-slash-shows).

More new wires than spare cores is refused.

## Work with a cable

Right-click the slash for its wheel; click it for its Properties.

| Slot | Does |
| --- | --- |
| **Edit tag** (top) | Asks for the tag. **Core labels** beside it names the cores |
| **Cable view** | Traditional, fan or text |
| **Go to reference** (right) | The cable's other end on another page |
| **Show row** | Its row in Wiring ▸ Cables |
| **Delete** (bottom left) | Deletes the cable; its wires stay |
| **Scoot** (left) | Slides its mark along the wires |
| **Add reference** (top left) | It goes on to another page ([References](references.md#add-a-reference)). **Join** beside it moves where a fan's trunk joins |

Erasing the slash removes only the drawing: the cable stays.

### Add a wire, take one off

- **Add:** rest on **Add to cable** on the wire's wheel. The list has each cable with its spare cores (`-W05  H07RN-F 5G1.5 · 3 spare`); click one for its next spare core,
  or rest on it to pick the core. A click on the slot itself makes a new cable. For several wires, pick them and press **Add to cable** in Draw ▸ Cable.
- **Take off:** click **Take off cable** on the wire's wheel. The wire stays, and its core is spare again. One that goes on to another page with the cable stays in it until the
  cable's reference there is deleted.

### Core labels

**Core labels** on the wheel, then click a wire, type its number or colour (`1`, `BK`) and press Enter; go on with the next. Enter alone leaves a label, a single `.` clears it. A label
is free text, 32 characters at most.

## Screen, pairs and length

The slash shows what the cable is, from its own values:

| Shown | From |
| --- | --- |
| Tag and type (`-W01`, `H07RN-F 4G1.5`) | The cable; with no type its cores and size. **Cable type at the slash** in Settings turns the type off |
| `LEN = 2m` | Its **Length**. **Cable length at the slash** turns it off |
| A dashed oval round each pair, round all the cores, or both | Its **Shield**, or its type's |
| Crossed wires past the slash | Its cores are in pairs (`2x2x0.5`). Only the drawing bends |
| `Shield earthed at -X1 only` | **Shield earth** at each end |
| A dashed grey line to one wire | Its drain core, with the label `SLD` (**Name of a screen or drain core**) |

- **Put cores in one shield:** a type such as `4x2x0.25` has pairs already. For another cable pick the cores in the **Cores** table and press **Pair** (two) or **Group** (two or more) on
  the ribbon; **Ungroup** takes them out.
- **Say where the shield is earthed:** at each end in Properties, **Shield earth**: *Not said*, *Earthed here* or *Not earthed here*, for the overall shield and the pairs' each. While nobody said,
  the drawing says nothing.

### Drain core

The bare conductor touching the screen is a core of the cable. Tick it **Drain** in the **Cores** table; if the cable does not have the core yet, that adds it. It is listed after the
others, is never counted as a core too many, and must land at both ends. Where several drains meet at one shell, slash each cable where its own core is drawn
([Cores that meet at one point](#cores-that-meet-at-one-point)).

### Twist and screen marks

A twist or a screen can also be drawn by hand along a cable's cores, on a cable drawn as text or away from the slash.

1. Press **Twist or screen** in Draw ▸ Cable.
2. Pick **Twist**, **Screen** or **All cores**, and click between the two cores. Enter ends.

A long screen is drawn in pieces: **Start**, as many **Middle** as it takes, and **End** or **Earthed end**.

It takes the pair or group of the nearest core, or with none the two nearest. The cores, their nets and the wire list stay as they were. The screens at one end are joined by a line, with a drain line
that ends in an earth sign where **Shield earth** says so. To remove one, select it and press Del.

## Cores of more than one size

A motor cable has four cores of 2.5 mm² and two of 1.5 mm² for the brake.

- **All at once:** type `4G2.5+2x1.5` in **Cores**, on the cable or on its cable type. `G` is the size with the green/yellow core; pairs are `2x2x0.5+3x1.5`.
- **Some cores:** in **Wiring ▸ Cables** pick them in the **Cores** table and type or pick the size in one of their **Size** cells. **As the cable type** gives the cable's size back.

**Which size counts:** a size set by hand on the core's wire, else the core's own, else the size in the cable's **Cores**, else its cable type's.

- A cable is rated by the thinnest core that comes from its protective device; with no device, by the cores with the most current. It needs no cable type for that.
- It is written by size at the slash and in the lists: `4G2.5+2x1.5`, or `Motor cable (4G2.5+2x1.5)` when the type's name does not say it. The drain is not counted.
- One size typed in **Cores**, `6G4`, is the size of every core. Another cable type leaves a core its own size.
- Cores with names (`BN, BK, GY`) stay named; their sizes are in the **Cores** table. A core renamed on the cable has no size from the type.

## Cables side by side

Two cables can run between the same two points, such as two screens between two shells. Draw a line for each core and slash each with its own cable. Each core then has its own line in the
wire list, the cable schedule and the reports. The wires share their net and number, and a terminal counts them all.

- **Two lines with no cable** between the same points are one wire, however often they are drawn.
- **Erase a core's line** and the core comes off its wire. It stays in its cable, not placed.
- **Move or bend the line** and the core stays on it. A terminal put on it parts it: the core stays on the piece its slash crosses.
- **Two cores put on by name,** with no line of their own, cannot be told apart by the drawing: slash their lines.

What still has no line is named by Checks: [Line missing from the wire list](checks/cables.md#line-missing-from-the-wire-list).

## Traditional and fan view

**Cable view** on the wheel changes how it is drawn:

- **Traditional:** every wire, and the slash.
- **Fan:** a box with the tag and type on a thick trunk, which spreads at each end into the cores with their labels and wire numbers.
- **As text:** no slash ([below](#drawn-as-text)).

Fan and traditional are only a view: nothing is written to the project, and undo skips it. With several cables selected all change together. To change a fan's drawing, go back to
traditional. **Join** on the wheel moves where the trunk joins an end; **Middle** puts it back. At another page it stops at the **flag**, the arrow box with the page, as wide as
the cable's cores there.

A cable of one wire has no fan, and one with a single wire on a page, or with ends too near each other, is drawn traditional there.

### Drawn as text

Each core has its line along the wire: `-W05 / BK 1 / 1.5`, the cable's tag, the core's colour and label, and the size. This is part of the project and undoes.

- **For one cable:** pick **Cable view ▸ As text**, or **As text** in Draw ▸ Cable. A text cable has no slash to right-click: select one of its cores, and press **As a slash** to go back.
- **For the project:** set it at **Settings ▸ Wires and cables ▸ Cables ▸ Cables drawn as**.
- **Leave out the size:** turn off **Core size in a cable's text** there.
- **The length** shows once a page, `LEN = 1m`, when it is typed on the cable. Drag it along the cores, or use **Move text**; **Reset** puts it back.
- **A core over several long legs** has its text on each leg of 60 mm or more. For one text on each line, set **Shortest wire with a cable text of its own**, under **More**, to 1000 mm.
  Drag a text along its leg.

### Remembered views

Which cables you see as a fan is kept for you on this computer, not in the project: someone else who opens the file sees them traditional. The same project in two windows
remembers what was switched last.

## The cable manager

**Wiring ▸ Cables** lists every cable, drawn or not, and builds cables before they are drawn.

1. Press **Add cable**. A new row, `not drawn`, opens in Properties.
2. Pick its **Cable type**. **New type…** makes one from the name you type, `H07RN-F 4G1.5`; **Custom** is for [a cable on no list](#custom-cables-and-glands).
   Or type its number in **Manufacturer Part No**, and the rest comes [from your libraries](library.md#cables-and-wires).
3. Type its **Length** and **Shield**, and for each end the planned **Function**, **Location** and **Gland**.
4. Press **Assign**. Draw opens on the page of the planned From end with the slash started: draw it across the wires.

It has three panels, which can be reordered and folded:

| Panel | What it has |
| --- | --- |
| **Cables** | A row for each cable. Take the tick off **Include not-drawn cables** for the drawn ones alone, on a page made from the list and in its file too; **Marked ?** has those with a value missing. Type the tag, the cable type or the length in its cell; click a heading to sort. **…** sets how many a page |
| **Detail** | The cable picked, end to end, with an open end in red |
| **Cores** | Its cores, each with colour, size, **Pair or group**, both ends, the wire, and **Spare** |

On the ribbon:

- **Add core** adds one. **Remove** takes out the core picked, or a cable that is not drawn. A drawn cable is deleted on its page.
- **Mark spare** keeps a core free on purpose: no wire takes it. Press it for a core of a cable with a type, where **Remove** is grey.
- **Duplicate** makes another of the same type, part and length. **Swap ends** changes From and To.
- **Its page** goes to its first drawing. **Export**, **Add to project** and **Columns** are as in every list ([The lists](workspace.md#the-lists)).

The **Cores** of a cable are typed as a count (`7`, `7G` with a green/yellow earth, `5X` without), with a size (`7G1.5`), as pairs (`4x2x0.25`) or by name (`BN, BK, GY, BU`). Fewer
than are in use is refused.

**Colour** of a core is picked in its cell, for that core alone ([Choosing a colour](wires.md#choosing-a-colour)). **Rating** in Properties has the cable's volt drop, or what is missing for one
([Circuits](circuits.md#volt-drop)).

### Cable types

A cable type gives its cables their cores, size, shield, part and ratings; what you type on a cable wins. They are in **Settings ▸ Wires and cables ▸ Cable types** ([Styles](styles.md)).
One in use cannot be deleted.

- **Rated voltage** (`300/500 V`: a core to earth, then between cores), **Sheath** (`PVC`, `PUR`) and **Approval** (`VDE`, `UL/CSA`). Checks warns when a cable's supply is above its rated voltage. A
  voltage typed in the cable's **Rating** is used in place of its potentials'.
- **Part:** a blank **Manufacturer** or **Manufacturer Part No** on the cable shows the type's, `inherited`. The type's supplier, supplier part number and description come only with its own part
  number. Type another part number and they stay blank until you type them. **Supplied**, premade or from a reel, and **Include in BOM** are in **Parts (BOM)** ([How it is
  bought](reports.md#how-it-is-bought)).

### Glands

Each end has a gland **chosen by rule**, one you picked, or **No gland at this end**. Pick it at **Gland** in the end's Properties.

**To have them chosen:**

1. In **Settings ▸ Wires and cables ▸ Gland types** give the glands you buy their **Cable diameter from** and **to** and their part, and tick **For shielded cable** or **For armoured cable**. The standard
   sizes, M12 to M63 and PG7 to PG48, are there as a size only.
2. Give the cable type its **Outer diameter**, its **Shield** and the **Armoured** tick.

An end then takes a gland whose diameters fit the cable and whose ticks are just what it needs: first one with a part, then the smallest. It follows when something changes.

- **One you picked** stays. When it no longer suits, the end and Checks say so.
- **Shield connected inside:** tick it when the shield is earthed on a clamp or a terminal inside, not in the gland. A gland for cable without a shield is then right.
- **None chosen:** the end says why: the cable type has no outer diameter, or no gland type suits.
- **On the BOM:** one for each end, under the cable's tag. One with no part is in Checks under **No part chosen**.

### Custom cables and glands

For one on no list, choose **Custom** at the end of the **Cable type** or **Gland** list and type its values under it, for that one cable or that one end. Leave blank what you do not know. **Save as type**
puts it on the list for the next one. A wire's **Wire type** has it too ([Styles](styles.md#wire-types)).

## Import a cable list

**Import** on the ribbon of **Wiring ▸ Cables** takes a list from CSV or Excel. You look at it first, as with a [device list](devices.md#import-a-device-list).

A list can have **Tag** (the one it must have), Description, Type, Cores, Size, Length, Shield, From location, To location, Manufacturer, Manufacturer Part No, Supplier and Supplier Part No.

- **A cable the project has** is changed only where the row has a value; another tag is a new cable, not drawn yet.
- **Type** is the cable type of that name, or a new one with the cores and size the name says.
- **Size** goes with **Cores**: `4G` and `1.5` are `4G1.5`. `5` and `1.5` are `5x1.5`, which does not say whether one is the earth.
- **From** and **To** are locations. A device there is said and left: a cable's end goes to a device when it is drawn.

## Which end is which

A cable has two ends, **From** and **To**, each the devices its cores land on there. From is the end planned as From, else the end nearer what feeds the first core, else the one higher on the page, then further
left. **Swap ends** changes them, and that stays. The way a core is drawn does not matter.

## A core moved away from its cable

Move one end of a core to a device in another location and the cable keeps the core, but ECAD says so at once: `-W01 core 1, wire 24V-05, runs -F11:2 (+CP1) to -H02:X1 (+FIELD); the cable's other
cores run +CP1 to +JB1.` Checks lists it as **Cable cores do not run between the same two places** until you move it back, or erase and redraw the wire to take it off the cable. A device with
no location is not judged.

## The exact rules

### What a slash takes

- A wire counts when the slash crosses it, passes through one of its bends, or ends on it. One it meets only at the wire's own end, or runs along, is not taken. Other lines and symbols are
  ignored.
- The cores go in the order the slash crosses them, from its first point.
- A line with no wire yet can be slashed: its core is on the wire when the line is finished.
- A slash is one straight line, for one cable.

### Which cores a slash shows

A slash remembers the cores of the wires it was drawn across.

- **Move a wire** and it stays with its slash, which is drawn on until it meets the wire. **Move the slash** and it shows the same cores. When it cannot meet one, Checks says so.
- **Delete a wire** and the slash stops showing its core. **Add to cable** on a wire the slash crosses adds the core to it.
- **To show fewer,** erase the slash and draw it again. A copied slash is a plain line.
- Erasing one of several slashes also takes off the cores that only that page shows.

### Cores that meet at one point

Where the 0 V cores or the drains of several cables meet at one pin or shell, each core runs between its own cable's two ends, wherever the T is and whichever cable was slashed first. A drain
goes by all the other cores; any other core by those whose lines leave no choice, and with none by [the order of its net](wires.md#the-order-they-are-wired-in).

The label on each side of the joint is that of the cable whose core runs there. The short piece down to the pin belongs to both cables: it has no label of its own when it is part of a longer line, and
drawn as a line by itself it names one of the two.

### Cores and their numbers

- **Remove** on a core of a cable with no type changes nothing on the others: `4G1.5` without its core 2 has the cores `1, 3, GNYE`.
- The green/yellow earth stays, and so does a core that carries a wire. A cable keeps at least one.
- Cores named by hand that a new count does not name (`BK1`, `BK2` against `2X1.5`) are refused: label them as the count does, or type the cores by name.
- ECAD never checks a core's label against its colour.

## Limits

- A cable whose last wire is deleted stays, empty.
- One gland for each end: a gland that takes several cables is not known.
- An end that reaches more than one place gives a row in Checks: a cable has two ends.
- What Checks says about cables is in [Checks: cables](checks/cables.md), and typed commands are in [Commands and scripts](scripts.md#cables).
