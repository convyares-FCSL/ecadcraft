## Devices, parts and symbols

### Parts

- Every part has one shape: manufacturer and part number, supplier and supplier part number, description, quantity, unit and pack, for a device's main part and accessories, a loose item, a cable, a cable type, an enclosure and a drawn rail or trunking run.
- Any field may be left blank while the design is being built; a blank shows as `?` on the BOM.
- `partset` sets a device's main part; `setprop` still sets one field of it. Its answer names `partline` for a device's further part lines.
- A cable's run length is typed metres; the length ordered follows it until another is typed.
- A cable takes its part from its cable type field by field: a blank manufacturer or part number fills from the type; a cable with no part number of its own also takes the type's supplier, supplier part number and description, and one with its own part number takes them only when it is the type's. The cable's Properties show those fields as `inherited`, and `cablenew` and `cableedit` answer with them.
- A loose item may be added with no description; Checks lists it under the item's required description (a `required-blank` row) until one is typed.
- A new device stores no description; lists, the hover and the BOM show its symbol's name until one is typed, and a device with no part keeps its BOM row.
- Required fields: each field's Required switch and display name, at the company's level (the project's standard) and the project's own (`fieldrule`, `fieldrules`, `applyfielddefaults`). A required field left blank is one Checks row (`required-blank`), worded with the field's name; it replaces the part number, location, function, core count, item and strip accessory rows. A field's name heads the reports, their CSV, the BOM, cable and I/O list pages, the Wires and PLC tabs, and labels the device, cable and panel part editors. Settings ▸ Checks sets them: a table per object type with each field's Required switch, the name it is shown by, where the value comes from, Reset, and Apply company defaults.
- A part's description (on the BOM, a strip part, a cable type or a loose item) takes up to 255 characters, room for a full catalogue description.
