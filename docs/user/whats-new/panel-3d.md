## Panel layout in 3D

- A drawing from 3D names each device that was moved, resized or given another part, with the old value and the new (`-K01 moved from rail 1 to rail 2`, `-Q02 was 18 × 90 mm, now 36 × 90 mm`), whether it was changed in ECAD since the export or in 3D. Differences of half a millimetre or less are left out as rounding.
- Panels go to SolidCraft and back through one folder, `ECADCraft/3D link` in your home folder, so you approve it there once for all your projects. ECAD makes it; there is no file name to type.
- SolidCraft's **ECAD** workspace lists the panels waiting, with their project, and a drawing sent back goes to the project its panel came from.
- In SolidCraft, the panel **ECAD Devices** lists every device of the cabinet and the 3D part it is linked to. Click a device to go to its part, and assign, reassign or unassign parts, your own included.
- Import a panel again into the design that holds it: new devices, tags, sizes, rails and cut-outs come in, and nothing you laid out moves. The message names what differs.
- In SolidCraft, cut-outs are holes in the plate and the door, and each rail and trunking run is a part of its own.
- **Send to ECADCraft** in SolidCraft writes every place, rail, trunking run and cut-out and one view of each part, and draws a part again only when its shape changed. The command `panelfrom3d` takes that file; the window has no button for it yet, so there **Send drawing** is still the way back.
- `panelfrom3d` updates a panel layout from 3D in one undo step: moved devices, rails, trunking and cut-outs go across, and it asks before a size or a part changes. `panelfrom3dinfo` says first what it would do, new pictures included. `paneldetach` leaves the panel as it is, and `panelfollow` takes updates again.
- Checks names what is not as in 3D, what an update left out, a picture of another size, and a picture the file has lost. Two devices from 3D of which one stands clear before the other are no longer an overlap,
  nor are two that butt: an overlap is one of more than 1 mm.
- A terminal strip from 3D is drawn as its model and takes the room it has there, end brackets included.
- Rails and trunking have the same names in SolidCraft as in ECAD (`Rail 2`), and take ECAD's new numbers when you import the panel again.
- In **ECAD Devices** you choose which parts are drawn in detail and which as an outline.
- A drawing from 3D that is only half sent is refused, and ECAD says to send it again.
