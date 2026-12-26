## Reports

- **The wire list is a report you can change**: its columns, filter, order, headings and the place it is of. Set the list as
  you want it and press **Add to project**, or **Update page** once it is in the book; or change them in the page's Properties.
  The page, its export and the file a release writes show the same rows. See
  [From a list to its page](../reports.md#from-a-list-to-its-page).
- A list of one cabinet holds the wires with both ends in it. A new list, **Wires between cabinets**, has those that run from
  one to another in no cable.
- **The cable schedule is a report too**, with **Add to project**, **Update page** and the note beside **Wiring ▸ Cables**. In a
  place it has every cable with an end there, so a cable between two cabinets is on the list of both. `… cables.csv` of a
  release is the same list, and so is the page's own export (each cable's cores are in `… cable schedule.csv`, as before).
- **So are the cable type, wire type and fuse lists**: choose their columns, filter, order and place on the page's Properties.
  In a place, the first counts every cable with an end there, the second the wires with both ends there, and the third has the
  fuses of the devices there.
- The settings **Cable list columns** (`bom.cables.columns`), **Cable type list columns** (`bom.cable_types.columns`),
  **Supplier columns on the fuse list** (`bom.lists.supplier`) and **User field columns of the cable report**
  (`bom.column.cable_user`) are gone: the reports have the columns.
- The filter over **Wiring ▸ Cables** looks in every column the cable schedule can have, shown or not.
- A report page says under its title what it covers, and keeps a group together on one sheet where it fits.
- **Add to project** offers the **Fuses** page.
- An export of a list leaves out the columns you hid.
