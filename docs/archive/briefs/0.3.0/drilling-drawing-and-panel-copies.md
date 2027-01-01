Historical record (2026-12-27). Not current; see [user/panel-layout.md](../../../user/panel-layout.md).

# A drilling drawing, dimensions, and copies on a panel

Roadmap rows: PAN-2, PAN-7, PAN-8.

`docs/design/panel-side-views.md` is the design of the views these stand on.

- **PAN-2, a drilling drawing.** The person who drills measures from the paper. A page of one view (a door, a plate or a side) at a scale they pick, true size (1:1) among them when the sheet holds it, with every hole and cut-out dimensioned from one corner they pick (across and up, running dimensions), its size (diameter, or width x height) and, where it is a device's hole, the device's tag. The printed length is right: check it in the PDF's own units in a test. What is the least that is needed: a tick "Dimension the holes" on the view with the corner, and the scale. Holes in one row share a dimension line; nothing written over something else.
- **PAN-7.** A dimension picked on a panel shows what it measures in the right panel: its two ends (what it holds on to), its direction, its offset, its text if typed over (said as typed over, with a way back to the measured one). Each is changed there, one undo step each.
- **PAN-8.** Copy, and Array (rows, columns, spacing), for rails, trunking, cut-outs and notes: real copies, one undo step. For devices: a device on the panel is one real device, so a copy of it would be a second picture of the same thing. Copy on a device makes a NEW device of the same type, with its part and the next free tag, and says so before it does ("Make -K05, a copy of -K04?" is one line in the strip, not a dialog); it is on no schematic page yet, as any device added in the Devices list. The wheel's place for it is the top left of a rail, trunking and cut-out.
