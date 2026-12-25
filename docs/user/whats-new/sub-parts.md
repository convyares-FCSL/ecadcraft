## Devices

- A device can belong to another device as its sub-part: a sensor's own connector prints as -B07 X01 on the drawing, in the BOM and on the strip plan, set in the inspector's Part of field.
- Deleting a device takes its sub-parts with it, in one undo step.
- A PLC slot is tagged by its node and number (-N01S02), or by its own tag: Settings ▸ Standards ▸ PLC ▸ A slot is tagged by.
- A sub-part is where its device is: a plug drawn on a panel page lists its device's location in reports and cable lists, shown as inherited in Properties; a location typed on the plug itself still wins.
