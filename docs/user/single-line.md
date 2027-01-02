# Single-line drawings

A single-line drawing shows how a plant is fed: the incoming supply, the busbars, and a line to each load. One line stands for a whole
cable or circuit. ECAD draws it on a page of the type **Single-line**, with the devices, cables and locations the project has. A device
there is the same device as in the schematic, with two pictures, so a tag changed in one place is changed in both.

## Start a page

**New page**, with the type **Single-line**. On such a page Draw ▸ Home has the group **Single-line**: **Symbol**, **Feed**,
**Busbar** and **Other picture**. Location boxes, notes, the title block, print, PDF and DXF work as on any page.

## Place a symbol

**Symbol** puts a device on the page. Its card has:

| Line | What it does |
|---|---|
| **Single-line symbol** | The single-line symbols of the project and of the open libraries |
| **Device** | **New** makes a device. **Of the project** lists the devices there are, those not on a single-line page yet first |
| **Tag** | A new device's tag. Empty, it is the next free one |

A new device is a real one: it is in Devices and in every list once, with the location of the box or page it stands in. It is still to
draw in the schematic. Place a symbol of the schematic for it there, as for any device not drawn yet.

The symbol shows the tag and the description of its device. A device can stand on more than one single-line page, and is one device.

At the prompt: `Symbol`, `Device`, `NewDevice`, and `Turn` for a quarter turn.

ECAD has no single-line symbols of its own yet, and the symbol builder has no field yet that says a symbol is one. Until then they come
from a library that has them, or from a [script](scripts.md#single-line-drawings). A single-line symbol goes on a Single-line page only, and no
other symbol is offered there.

## Draw a feed

**Feed** draws the line between two symbols, or from a busbar to a symbol. It starts and ends on a point of a symbol or anywhere along a
busbar; a click between the two is a bend. Its card has:

| Line | What it does |
|---|---|
| **Cable** | **New** makes a cable, with its **Cable type** and **Length**. **Of the project** picks one. **No cable** is a link or a bar |
| **Conductors** | The mark on the line: one stroke for each phase, then one for N and one for PE. Where the cores of the cable say what they are, by their names (`L1`, `N`, `PE`) or their colours (brown, black and grey are phases, blue is N, green-yellow is PE), ECAD reads it from them. Where they do not, you pick it; until you do there is no mark |

Beside the feed stand the cable's tag and its type with the size. It follows its ends: move a symbol or the busbar, and the feed
goes with it.

At the prompt: `Cable`, `NewCable`, `Type`, `Feed` for no cable, and `Conductors`.

## Draw a busbar

**Busbar** draws a thick line from one click to the next, level or upright. Its card has its **Name** (`Main busbar`) and its
**Supply** (`400/230 V 3~ 50 Hz`, `24 V DC`), which are written over it.

## Change it

- **Pick** a symbol, a feed or a busbar, and Properties shows it: a symbol shows its device, a feed its cable and conductors, a busbar
  its name and supply.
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
