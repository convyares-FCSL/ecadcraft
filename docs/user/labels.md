# Labels: the files for the ferrule and label printer

**Release ▸ Labels** writes what the panel is marked with as CSV files, one label a row, for the label printer's program to read. The labels come from
the same lists as the reports, so they always match the drawings.

## Make the files

1. Open **Release ▸ Labels** (**Labels** in the ribbon of PLC goes there too).
2. **Labels of:** choose the whole project, or one location with the locations inside it.
3. **On a wire or core:** choose its number alone (`24V-01`), or its number and the connection point that end goes on (`24V-01 -K01:31`).
4. **Of each label:** type how many of every label, 1 to 99.
5. Tick the kinds. Each says how many labels it gives, and how many have no number or tag: those get no label, so number or tag them first.
6. Press **Export**. The files go to the project's `export` folder unless you choose another **Folder**.

There is one file for each kind, such as `demo wire labels.csv`, written over the one from last time. A kind with no label gets no file. What you
choose stays until you close the project.

## What each file holds

| Kind | Labels | Columns before Location and Qty |
| --- | --- | --- |
| Wires | One for each end of a wire: two a wire | Label, This end, Other end, Size, Colour |
| Cable cores | One for each end of a core in use | Label, This end, Other end, Cable, Core, Size, Colour |
| Cables | One for each end | Label, Type, From, To |
| Terminals | One for each terminal, in strip order | Label, Strip |
| Terminal strips | One each | Label, Description |
| Devices | One each | Label, Description |

- **Wires and cores** are in the order you wire in: by location, then device, then connection point. An end that is not on a device gets no label, and
  neither does a busbar's run.
- **A core** has its wire number when the project numbers cores, else its cable and core (`-W01:1`). A spare core has none.
- **Terminals** are named as on the terminal plan, each level of a block on its own (`1.L`). Spare terminals are included.
- **Strips and devices** show their function and location before the tag as the project's tags do ([Locations](locations.md)).

The files are UTF-8 with commas. Tags and numbers are written just as they print (`-K01:A1`). Only a cell that starts with `-`, `+`, `=` or `@` and
holds anything besides letters, digits, spaces and `- + = . : / _ ,` gets a `'` before it, so that a spreadsheet can't run it as a formula.
