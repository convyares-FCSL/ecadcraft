# Single-line drawings

A single-line drawing shows how a plant is fed: the incoming supply, the busbars, and a line to each load. One line stands for a whole
cable or circuit. ECAD draws it on a page of the type **Single-line**, with the devices, cables and locations the project has. A device
there is the same device as in the schematic, with two pictures, so a tag changed in one place is changed in both.

## Start a page

**New page**, with the type **Single-line**. On such a page Draw ▸ Home has the group **Single-line**: **Symbol**, **Supply**, **Feed**,
**Busbar**, **Way** and **Other picture**. Location boxes, notes, the title block, print, PDF and DXF work as on any page.

## Place a symbol

**Symbol** puts a device on the page. Its card has:

| Line | What it does |
|---|---|
| **Single-line symbol** | The single-line symbols of ECAD, of the project and of the open libraries |
| **Device** | **New** makes a device. **Of the project** lists the devices there are, those not on a single-line page yet first |
| **Tag** | A new device's tag. Empty, it is the next free one |

A new device is a real one: it is in Devices and in every list once, with the location of the box or page it stands in. It is still to
draw in the schematic. Place a symbol of the schematic for it there, as for any device not drawn yet.

A device can stand on more than one single-line page, and is one device.

At the prompt: `Symbol`, `Device`, `NewDevice`, and `Turn` for a quarter turn.

A single-line symbol goes on a Single-line page only, and no other symbol is offered there. In the
[symbol builder](library.md), **Drawn for** makes a symbol of your own one of them.

### The ratings beside a symbol

Under the tag and the description stand the ratings of the device, one to a line:

| Device | Lines, in this order |
|---|---|
| Breaker, fuse, motor protection, overload relay | Rated current or setting, residual current, breaking capacity |
| Contactor | Rated current |
| Motor, heater and other loads | Voltage, power, full-load current |
| Transformer, power supply | Voltages, kVA or power, current, impedance, vector group |
| Current transformer, meter | Ratio |

They are the device's own, typed as its **Rating** in Properties or read from its part. Nothing is typed on the page. A value the device
does not have prints nothing and leaves no gap. A rating that is only a note, such as `200/5 A cl. 1` of a current transformer, is shown as
it was typed. A cooling class has no field yet.

These are typed in Properties with the other ratings, and are blank until you type them:

- **Voltages** of a transformer, up to 1000 kV: `11 kV / 400 V`. Above 1000 V they are written in kV. A power supply's stay at 1000 V or less.
- **Vector group** of a transformer: `Dyn11`. In the Rating it goes with the rest: `11 kV / 400 V 250 kVA uk 4 % Dyn11`.
- **Ratio** of a current transformer, and of a meter that reads through one: `400/5 A`.

A moulded-case breaker is rated by its current and breaking capacity: `250 A 36 kA`. It has no trip curve.

**Settings ▸ Panel and power ▸ Power and heat ▸ Lines on a single-line page** says which values are shown, and in which order.

## Place the incoming supply

**Supply** puts the symbol of the incoming supply at the top of the page. Its card has its **Name**. Under the name stand the voltage, the
phases and the frequency of the project's [Incoming supply](wires.md#the-incoming-supply), and a change there changes the page. The
supply is not a device. Its **Fault level** is typed in Properties, as a current (`25 kA`) or a power (`500 MVA`), and stands under the
voltage. It is what the network operator gives: ECAD calculates nothing from it.

## Draw a feed

**Feed** draws the line between two symbols, or from a busbar to a symbol. It starts and ends on a point of a symbol or anywhere along a
busbar; a click between the two is a bend. Its card has:

| Line | What it does |
|---|---|
| **Cable** | **New** makes a cable, with its **Cable type** and **Length**. **Of the project** picks one. **No cable** is a link or a bar |
| **Conductors** | The mark on the line: one stroke for each phase, then one for N and one for PE. Where the cores of the cable say what they are, by their names (`L1`, `N`, `PE`) or their colours (brown, black and grey are phases, blue is N, green-yellow is PE), ECAD reads it from them. Where they do not, you pick it; until you do there is no mark |

A dot marks where a feed joins a busbar. Beside the feed stand the cable's tag and its type with the size. It follows its ends: move a symbol or the busbar, and the feed
goes with it.

At the prompt: `Cable`, `NewCable`, `Type`, `Feed` for no cable, and `Conductors`.

## Draw a busbar

**Busbar** draws a thick line from one click to the next, level or upright. Its card has its **Name** (`Main busbar`), its
**Supply** (`400/230 V 3~ 50 Hz`, `24 V DC`) and its **Rated current** (`400 A`), which are written over it.

## End a feeder that goes elsewhere

**Way** puts down an arrow, for a feeder that leaves the page or feeds something drawn nowhere else. Its card has a **Name**
(`Workshop`), a **Power** and a **Current**, which stand under the arrow. **Spare** marks a way that is kept free: the page then says
Spare. Draw a feed to it as to any symbol. A way is not a device, so it is in no list. Where the load is a device of the project, place its
symbol instead.

## Change it

- **Pick** a symbol, a feed or a busbar, and Properties shows it: a symbol shows its device, a feed its cable and conductors, a busbar
  its name, supply and rated current, the supply its name and fault level, a way its name, power and current.
- **Erase** a symbol, and its feeds go with it. Its device and the cables stay in the project.
- **Delete a device**, and its single-line symbols go too. **Remove a cable**, and its feed stays, with no cable.
- **Copy** a page or a part of it, and the copies stand for new devices of the same kind, with the next tags. A copied feed has no cable,
  as a cable runs once: give it one in Properties.

## Go to the other picture

**Other picture**, or **Go to** in the right-click menu, goes from a single-line symbol to its device in the schematic and back. For a feed
it goes to its cable. Where there is only one picture, ECAD says so.

## What it is not

A feed is never a wire. It joins nothing: no net, no wire number, no row in the wire list, no check of wires and nothing in the
simulation. Those come from the schematic alone, and are the same with the page and without it. What a page adds is the devices and
cables you made on it.

ECAD does not draw the page from the schematic, and does not work out loads or faults on it.
