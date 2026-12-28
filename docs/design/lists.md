# Importing a list

An instrument list, a motor list, an I/O list, a cable list or a wire list often exists as a spreadsheet before the drawing does. This says what each
row, column and cell of one becomes. How to do it is in [Devices](../user/devices.md#import-a-device-list),
[PLC](../user/plc.md#import-an-io-list), [Cables](../user/cables.md#import-a-cable-list) and
[Wires](../user/wires.md#import-a-wire-list).

## What a row is

| List | One row is | Known by |
| --- | --- | --- |
| **Device list** | One device | Its Tag |
| **I/O list** | One PLC channel, and the device in its Tag column when it names one | Its Node, Slot and Channel; or its Address, when the row names no slot |
| **Cable list** | One cable | Its Tag |
| **Wire list** | One drawn wire | Its From and To; or its Wire number, when the row has not both |

- **A row changes only what it says.** A blank cell changes nothing, and nothing is deleted because a row is missing.
- **A row is new, changes something, is the same, or is not read.** A row that is not read says why.
- **A bad cell is said by its column, and the rest of its row goes in.** Only a row whose device or channel cannot be told
  is left out whole.
- **A tag twice in a device list is one device said twice:** the first row counts, and each later one is not read and
  names the first. In an I/O list a device may have many channels, so its tag may come again; a channel may not.
- **A full designation** (`=F1+CP1-K01`) is read as its function, its location and its tag.
- **The whole import is one step to undo.**

## What a column is

- Each column is matched by its heading to a field in [Fields](../reference/fields.md), by its shown name in each language
  ECAD has, or by one of a short list of other words in use (`BMK`, `Repère`, `Designation`). Only a whole heading
  matches; part of one does not.
- **Nothing is matched in silence.** The preview shows each column with its field, and any of them can be changed. A
  column with no field is **Not used**, and is named.
- A field is taken from one column: the first that matches.
- The headings are in the row, among the first 20, where most columns match. Rows above it are titles.
- A unit in a heading, `Power (kW)`, belongs to every bare number under it. A power with no unit anywhere is not read:
  7.5 may be watts or kilowatts.
- A decimal comma is read as one. `1,234` could also be a thousand, so where the list's own separator does not settle it,
  the cell is not read.

## What is made

- **A new cable is an undrawn cable,** and is drawn from the Cables list. Its Type is the cable type of that name, else a new
  one, as when it is typed.
- **A wire is never made.** It joins two connection points, and a list does not say where they are drawn.
- **A new device is an undrawn device.** It waits under **Not on a page yet** and is placed from there as any other is.
- **Its symbol is set only when its Symbol column names one of ours exactly**, by its name in any language or its key.
  Otherwise it is left blank and chosen when the device is placed. A device that has a symbol keeps it.
- **A location or function that is not in the project is added to its list**, as when it is typed.
- **A slot that is not in its node is added when the list says its PLC type**, with the channels that type starts with,
  or up to the highest the list names if that is more. Rows of one new slot that say different types add nothing: a slot
  of several kinds is added in PLC first. A list never changes the type of a slot that is there.
- **A node is added when a row gives it a PLC type of CPU or coupler.**
- **A PLC variable is one channel's in its PLC.** Where two would have it, the channel that has it already keeps it, else
  the first row does, and the other is said. Two channels may change names with each other.
- **A channel does not hold which device it belongs to.** ECAD reads that from the wires. An I/O row with no description
  of its own gives its channel the device's tag as its description, so the drawing says what to wire to it.
- **A row with neither a slot nor a known address is not assigned.** PLC has no place for a channel without a slot, so the
  channel is left out and said. Its device still goes in.

## What has no place

A column with no field in ECAD goes nowhere, and is named. A device's [user field](object-model.md#user-fields) would
be the place for it: a column is matched to one variant of `ListField`, so a user field is one more variant.

## Limits

8 MB, 20,000 rows, 64 columns and 1,000 characters a cell; an `.xlsx` whose contents say they unpack to more than 256 MB is
refused. A file is read once and the plan goes through its rows once, so the time grows with the list.
