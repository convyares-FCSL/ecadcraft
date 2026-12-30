# Labels: the files for the ferrule and label printer

**Labels** writes what the panel is marked with as CSV files, one label a row, for the label printer's program to read. The
labels come from the same lists as the reports, so they always match the drawings.

They are made in one place, **Release ▸ Labels**: the labels of wires, cable cores, cables, terminals, terminal strips and
devices, whichever list they stand in. What you choose there stays until you close the project. **Labels** in the ribbon of PLC
goes there too.

## Choosing what to print

- **Labels of:** the whole project, or one location with the locations inside it.
- **On a wire or core:** its number alone (`24V-01`), or its number and the connection point that end
  goes on (`24V-01 -K01:31`).
- **Of each label:** how many of every label, 1 to 99. It is the Qty column of the files.
- **The ticks:** each kind says how many labels it gives. A kind also says how many have no number or tag (`2 without a
  number`): those have no label, so number or tag them first.
- **Folder:** where the files go: the project's `export` folder until you choose another.

**Export**, there or in the ribbon, writes one file for each kind ticked, such as `demo wire labels.csv`, over the one from last time. A kind with no
label gets no file.

## What each file holds

| Kind | Labels | Columns before Location and Qty |
| --- | --- | --- |
| Wires | One for each end of a wire: two a wire | Label, This end, Other end, Size, Colour |
| Cable cores | One for each end of a core in use | Label, This end, Other end, Cable, Core, Size, Colour |
| Cables | One for each end | Label, Type, From, To |
| Terminals | One for each terminal, in strip order | Label, Strip |
| Terminal strips | One each | Label, Description |
| Devices | One each | Label, Description |

- **Wires and cores** are in the order you wire in: by location, then device, then connection point. An end that is not on a
  device gets no label, and neither does a busbar's run.
- **A core** has its wire number when the project numbers cores, else its cable and core (`-W01:1`). A spare core has none.
- **Terminals** are named as on the terminal plan, each level of a block on its own (`1.L`). Spare terminals are included.
- **Strips and devices** show their function and location before the tag as the project's tags do
  ([Locations](locations.md)).

## The files

Tags, wire numbers and targets are written just as they print (`-K01:A1`). Only a cell that starts with `-`, `+`, `=` or `@` and
holds anything besides letters, digits, spaces and `- + = . : / _ ,` gets a `'` before it, so that a spreadsheet can't run it as a
formula.

The files are UTF-8 with commas. Nothing in the project changes. An agent reads the same rows with `labels`; it writes no file.
