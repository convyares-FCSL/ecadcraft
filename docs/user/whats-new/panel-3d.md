## Panel layout in 3D

- **Update from 3D** brings a panel laid out in SolidCraft onto its layout page: places, sizes, rails, trunking and cut-outs, each device drawn as it looks in 3D. It asks before a size or a part changes, and it is one undo step.
- Panels go to SolidCraft and back through one folder, `ECADCraft/3D link` in your home folder, so you approve it there once for all your projects. ECAD makes it; there is no file name to type.
- In SolidCraft you work in the finished cabinet. **Import/Refresh** brings the tags, part numbers, sizes and places of your devices into its design and draws nothing. Press it again whenever ECAD or the design has changed: every part keeps its device and nothing moves.
- The plugin's buttons are a group **ECAD** in SolidCraft's tab **Assemble**, beside Move and Joint. **Show inside/outside**, **Devices**, **Rails**, **Messages** and **Tags** are in the tab **View**, and **Make box** in the tab **Insert**. There are fourteen, each with its own icon. **Devices** and **Rails** show or hide a list each, and **Messages** what the last button said in full, which is open at first.
- Each device's tag stands at its part in SolidCraft's 3D view. The tags follow at the next click in a list or **Import/Refresh**, and your own notes are left alone. The button **Tags** turns them off and on.
- You assign everything from one list in SolidCraft, **Devices**: first the cabinet, with the enclosure, the door, the mounting plate, the rails and the trunking, then the devices, grouped by letter code, with part number and location. Each heading says how many are assigned. Select a part, click its row, press **Assign/Unassign**; the same button takes a device off its part. **Auto assign** takes every part that is called as its device is, and **Make box** makes a box for a device with no model.
- The rails have a list of their own, as `Rail 1`, `Rail 2`, by the names ECAD gives them, with profile, length and location. A click shows the whole rail and what is on it.
- **Put on rail** seats a device on a DIN rail by the face you pick, at the place where you click the rail, and from then on you drag it along the rail to its ends. You see it move while you type a height or a depth, and **Keep open** lets you try several. The faces and offsets are remembered for the part number: for the next one, any face of it will do.
- A click on a device shows its part from the front, with the door and the enclosure out of the way.
- Each device in SolidCraft has a location: inside, on the door, or on the left, right, top or bottom. **Location** sets it, **Auto locate** measures it for all of them, and **Export** writes the device on that face.
- **Export** in SolidCraft writes every place, rail, trunking run and cut-out and one view of each part, and draws a part again only when its shape changed. It is the one way back: there is no DXF of the panel to place any more.
- The commands are `panelfrom3d`, and `panelfrom3dinfo`, which says first what it would do, new pictures included. **Detach from 3D** (`paneldetach`) leaves the panel as it is, and **Follow 3D again** (`panelfollow`) takes updates again.
- Checks names what is not as in 3D, what an update left out, a picture of another size, and a picture the file has lost. Two devices from 3D of which one stands clear before the other are no longer an overlap,
  nor are two that butt: an overlap is one of more than 1 mm.
- A terminal strip from 3D is drawn as its model and takes the room it has there, end brackets included.
- Rails and trunking are assigned like any other part, in the rows **Rails** and **Trunking** of **Devices**: any number of components, several in one press. Each body in them is one rail or one piece of trunking, whatever they are called.
- **Detail/Outline** chooses whether a part is drawn in detail or as an outline, and **Devices** shows it on each row: a filled hexagon or an empty one.
- A drawing from 3D that is only half written is refused, and ECAD says to export it again.
- **Background**, after **Image** in the Draw tools, puts a DXF from any program under any page. It has no link to devices.
- Going to a device's place on the panel, from its symbol's wheel, **On panel** or a list, selects the device and puts it in the middle of the view.
- The file for 3D carries a trunking type of your own, the enclosure's IP rating, comb busbars, and each device's shape and printed terminals. In SolidCraft it needs the plugin from this version, 0.2.18.
- **Make box** in SolidCraft makes gland plates, connector plates and side mounting plates too, of the size they have in ECAD, and **Auto locate** finds a gland plate that lies in the opening of a wall.
- **Export** in SolidCraft stops and names rails, trunking or a fitted plate you assigned that have no body.
- The cabinet may stand any way round in SolidCraft, or lie. The plugin goes by the design's own Front and Top, as SolidCraft's **Set as Front** and **Set as Top** have them, and says so when the mounting plate does not lie across that front.
- The plugin's **Devices** shows the location of a whole group, of the rails and of the trunking, or `various` when they differ.
- The first **Update from 3D** lists a device that stands elsewhere in 3D under **In another place in 3D**, and no longer as moved on both sides. A first **Export** no longer says that views are as before.
- The plugin says so when it and your SolidCraft do not fit together, and what to update.
