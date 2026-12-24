# Importing a device list

An instrument list or a motor list often exists as a spreadsheet before the drawing does. This says what each row, column
and cell of one becomes. How to do it is in [Devices](../user/devices.md#import-a-device-list).

## What a row is

- **One row is one device**, known by its Tag.
- **A row changes only what it says.** A blank cell changes nothing, and nothing is deleted because a row is missing.
- **A row is new, changes something, is the same, or is not read.** A row that is not read says why.
- **A bad cell is said by its row and column, and the rest of its row goes in.** Only a row whose device cannot be told is
  left out whole.
- **A tag twice in the list is one device said twice:** the first row counts, and each later one is not read and names the
  first.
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

- **A new device is an undrawn device.** It waits under **Not on a page yet** and is placed from there as any other is.
- **Its symbol is set only when its Symbol column names one of ours exactly**, by its name in any language or its key.
  Otherwise it is left blank and chosen when the device is placed. A device that has a symbol keeps it.
- **A location or function that is not in the project is added to its list**, as when it is typed.

## What has no place

A column with no field in ECAD goes nowhere, and is named. A device's own fields would be the place for it: a column is
matched to one variant of `ListField`, so an own field is one more variant.

## Limits

8 MB, 20,000 rows, 64 columns and 1,000 characters a cell; an `.xlsx` whose contents say they unpack to more than 256 MB is
refused. A file is read once and the plan goes through its rows once, so the time grows with the list.
