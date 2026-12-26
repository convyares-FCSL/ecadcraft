## Panel layout in 3D

- A drawing from 3D names each device that was moved, resized or given another part, with the old value and the new (`-K01 moved from rail 1 to rail 2`, `-Q02 was 18 × 90 mm, now 36 × 90 mm`), whether it was changed in ECAD since the export or in 3D. Differences of half a millimetre or less are left out as rounding.
- Panels go to SolidCraft and back through one folder, `ECADCraft/3D link` in your home folder, so you approve it there once for all your projects. ECAD makes it; there is no file name to type.
- SolidCraft's **ECAD** workspace lists the panels waiting, with their project, and a drawing sent back goes to the project its panel came from.
- In SolidCraft, the panel **ECAD Devices** lists every device of the cabinet and the 3D part it is linked to. Click a device to go to its part, and assign, reassign or unassign parts, your own included.
- In SolidCraft, cut-outs are holes in the plate and the door, and each rail and trunking run is a part of its own.
- **Send to ECADCraft** in SolidCraft writes every place, rail, trunking run and cut-out and one view of each part, and draws a part again only when its shape changed. ECADCraft does not take that file yet: **Send drawing** is still the way back.
- In **ECAD Devices** you choose which parts are drawn in detail and which as an outline.
- A drawing from 3D that is only half sent is refused, and ECAD says to send it again.
