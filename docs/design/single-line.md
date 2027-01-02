# Single-line drawings

How a single-line page stands for the project's devices and cables without being read as wiring. The guide is
[Single-line drawings](../user/single-line.md).

## Why an aid

What is on the page is an aid (`Aid::SingleLine`): a symbol that names its device, a feed that names its cable, a busbar, the incoming
supply, or a way. Its
representation has the aid as its subject, as a PLC node's overview has. It is not a representation of the device, and it makes no
connection point. What works out nets, wires, tags, lists, checks or the circuit reads the representations of devices and their connection
points, so none of it has to leave a single line out. A role that each reader must skip would be forgotten by the next reader.

It is drawn with derived text from the device and the cable, so nothing of theirs is stored twice.

## What is stored

- **Symbol:** the device. Its picture is a symbol of the page, with its definition kept in the project as any.
- **Feed:** its two ends, the cable, and the conductors its mark shows. An end is a point of a symbol, or a place along a
  busbar. The line stored is the one drawn by hand; the ends are read from what they are on, so moving a symbol edits the symbol only.
- **Busbar:** its name, supply and rated current.
- **Supply:** a name. Its voltage is the project's Incoming supply, which the schematic's potentials take theirs from.
- **Way:** a name, a power and a current, or that it is spare. They are stored because no device stands for the load. Where one does, its symbol is
  used.

The ratings beside a symbol are read from its device. Which fields are shown, and in which order, is a setting for each group of devices
(`rating.single_line.<group>`), as a rating's line is. The library gives the usual ones.

The conductors are read from the cores of the cable where each says what it is, by its name or its colour. Where one does not, as in a
cable of numbered black cores, the picked ones are shown, or no mark. They are never taken from the number of cores.

## Rules

- Everything a page needs follows in the step of the edit that causes it (`single_line::edit::follow`): a deleted device takes its
  symbols, a symbol or busbar its feeds, and a removed cable leaves a feed with none. A merge gives the symbols to the device that stays.
- A copied symbol stands for a new device. Two pictures of one device on two copied pages would otherwise say that one motor is fed twice.
- A single-line symbol is refused in the schematic, where its points would join wires, and a symbol of the schematic on this page.
- A definition says itself which drawing it is for (`drawn_for`), and `single_line::is_for_single_line` is the one place that asks.
