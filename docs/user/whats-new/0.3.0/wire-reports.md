## Reports and lists

- **The wire list is a report you can change**: its columns, filter, order, headings and the place it is of. Set the list as
  you want it and press **Add to project**, or **Update page** once it is in the book; or change them in the page's Properties.
  The page, its export and the file a release writes show the same rows. See
  [From a list to its page](../../reports.md#from-a-list-to-its-page).
- A list of one cabinet holds the wires with both ends in it. A new list, **Wires between cabinets**, has those that run from
  one to another in no cable.
- **The cable schedule is a report too**, with **Add to project**, **Update page** and the note beside **Wiring ▸ Cables**. In a
  place it has every cable with an end there, so a cable between two cabinets is on the list of both. `… cables.csv` of a
  release is the same list, and so is the page's own export (each cable's cores are in `… cable schedule.csv`, as before).
- **So are the cable type, wire type and fuse lists**: choose their columns, filter, order and place on the page's Properties.
  In a place, the first counts every cable with an end there, the second the wires with both ends there, and the third has the
  fuses of the devices there.
- **The parts list (the BOM) is a report**, with **Add to project**, **Update page** and the note beside **Devices ▸ Parts list**.
  The list, its page, its CSV and Excel files and the release's BOM have the same columns, ticked in **Columns** or on the page's
  Properties, where the ruled form and the level its locations roll up to are too. See
  [The parts list as a report](../../reports.md#the-parts-list-as-a-report). The settings `bom.column.…`, `bom.page.…` and
  `bom.roll_up` are gone, and so is the page kind **BOM by location**.
- **The purchase list** is new: one row for each part with its Qty, and no devices. Group it by manufacturer, supplier, location or
  function. Type a field on a row, and it is written wherever that part is used. See [The purchase list](../../reports.md#the-purchase-list).
- **The connector plan** is new: a row for each pin, what lands on the socket at its left and on the plug at its right, spare pins
  too. It is the list **Wiring ▸ Connectors**, a page, a file and part of a release (`… connector plan.csv`). See
  [Connector plan](../../reports.md#connector-plan).
- **Devices, terminals and PLC channels are reports too**: the **Device list**, the **Terminal list** and the **I/O list**, each with its page,
  its CSV and Excel files, **Add to project** and **Update page**. **Terminals ▸ Terminal list** and **PLC ▸ I/O list** are new on screen.
  Several wires on a clamp have a line each, so each reads across to its own target. A release writes `… devices.csv` and `… terminals.csv`. See
  [Device list, terminal list and I/O list](../../reports.md#device-list-terminal-list-and-io-list).
- The I/O list page is that report: each slot's heading says its node, location and network too, and its columns are yours to choose.
  `… IO list.csv` no longer repeats each slot's used, reserved, spare and not used counts on every row: each channel has its **State**.
- **Cable types** gives a type's manufacturer, part number and supplier only where its cables agree, and says when they differ.
- **Properties** beside the parts list says how the list is grouped and sorted now.
- The settings **Cable list columns** (`bom.cables.columns`), **Cable type list columns** (`bom.cable_types.columns`),
  **Supplier columns on the fuse list** (`bom.lists.supplier`) and **User field columns of the cable report**
  (`bom.column.cable_user`) are gone: the reports have the columns.
- The filter over **Wiring ▸ Cables** looks in every column the cable schedule can have, shown or not.
- **Wiring ▸ Cables** sorts every cable by the column you click, not only those of the page shown, and has one page bar.
- A report page says under its title what it covers, and keeps a group together on one sheet where it fits.
- **Add to project** offers the **Fuses** page.
- **Tick which reports a release writes** in the Release dialog, one tick for each report, your own too. What was written before is
  ticked. See [Releases](../../releases.md).
- A report page with more columns than fit says so in its Properties, and which to untick.
- An export of a list leaves out the columns you hid.
