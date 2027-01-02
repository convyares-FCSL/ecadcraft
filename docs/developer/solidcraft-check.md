# Trying the plugin in SolidCraft

The steps one person goes through to see that the [ECAD plugin](../../plugins/solidcraft/README.md) works in a version of SolidCraft: a small
cabinet of plain boxes goes from the demo project to SolidCraft and back. It takes about 15 minutes, and some ten more the first time, when you
draw the cabinet.

**When to do it:**

- before a release of ECADCraft;
- when SolidCraft changes something big, or the plugin stops working in it.

SolidCraft comes out nearly every night, so not every version is tried. The
[table in the plugin's README](../../plugins/solidcraft/README.md#versions-of-solidcraft-tried) says which was tried last. Newer ones usually work.

**You need** SolidCraft in the version to try, ECADCraft, and the plugin's package: `cargo xtask release-plugin` makes
`target/release/solidcraft-plugin/ecad-panel.zip`. Write down the version of SolidCraft and of the plugin before you start.

No maker's model is needed, and none belongs in this repository.

## Draw the cabinet, the first time

In SolidCraft, start a new design and make five components in it, called as below, with these boxes in them. Sizes are in millimetres: along X, Y and Z.
The corner is the one with the smallest X, Y and Z. The front of the cabinet looks to minus Y, which is what the view **Front** shows in a new design.

| Component | Box | Corner |
| --- | --- | --- |
| `Enclosure` | 600 × 250 × 800, then **Shell** with its front face open and walls of 2 | −35, −246, −35 |
| `Door` | 600 × 2 × 800 | −35, −248, −35 |
| `Mounting plate` | 530 × 2 × 730 | 0, 0, 0 |
| `Rails` | 450 × 7.5 × 35, two of them | 50, −7.5, 632.5 and 50, −7.5, 282.5 |
| `Trunking` | 490 × 60 × 40 | 30, −60, 540 |

Save it in a folder of your own. For each later try, open it and save it under another name first, so that it stays empty of ECAD's data.

## The steps

Stop at the first step where you see something else, write down what, and go on only if the rest still makes sense.

| | Do | See |
| --- | --- | --- |
| 1 | **Install.** In ECADCraft, open a new copy of the demo (`cargo xtask demo <path>`) and go to **Panels ▸ 3D**. In SolidCraft, open **Preferences ▸ Plugins**. Remove an older ECAD plugin, install the `.zip` with **Install plugin…**, and restart SolidCraft | The install screen names the plugin's version and asks for the folder `panel` and the **File** commands |
| 2 | **Approve.** Give it the folder behind the **i** of ECADCraft's card (**Copy**), and the **File** commands | A group **ECAD** in the tabs **Assemble**, **View** and **Insert**, each button with its icon |
| 3 | **Import.** In ECADCraft press **Export for 3D**. In SolidCraft open your cabinet, press **Devices** in **View**, then **Import/Refresh** in **Assemble** | `Imported panel +CP1 …`, and the list with **Cabinet** and **All devices** |
| 4 | **Assign.** Press **Auto assign**. Then select `Rails`, click the row **Rails** and press **Assign/Unassign**; the same with `Trunking` | Full circles at Enclosure, Door, Mounting plate, Rails and Trunking. `1 part, 2 rails` and `1 part, 1 piece`, both with the location `Plate` |
| 5 | **Rails.** Press **Rails** in **View** and click `Rail 1` | Two rails of `35 × 7.5, 450`. The upper one is selected, and the door and the enclosure are out of the way |
| 6 | **Make boxes.** Open the groups in **Devices**. For `-Q01`, `-K01`, `-F11`, `-S01` and `-H01`: click the row, press **Make box** in **Insert** | Each says that the box stands at its place in ECADCraft: three on the upper rail, two through the door |
| 7 | **Put on rail.** Click `-Q01`, hold the left button still on it and choose its back face, and press **Put on rail**. Click **Rail**, then the upper rail near its left end. Press **OK**. Drag the device sideways | It moves in the preview, then stands where you clicked. Dragged, it slides along the rail and stops at its end |
| 8 | **Locate.** Press **Auto locate** | `Located 5 devices: 3 on the mounting plate, 2 on the outside of the door` |
| 9 | **Tags.** Click any device. Press **Tags** twice | The tag of each device seen stands at its part, that of `-Q01` where it is now. They go and come back |
| 10 | **Export.** Round one edge of the box of `-K01` with **Fillet**, so that there is something to draw. Press **Export**, then **Export** again | The first says how many views were drawn now, and nothing of views exported before. The second says that every view is the one exported before |
| 11 | **Update from 3D.** Press it in ECADCraft | A dialog. It asks whether the rails and trunking of 3D take the place of ECADCraft's, with **As in 3D** chosen, for the distance from the plate to the door and for how far `-S01` and `-H01` go through the door, and for the devices with no part in 3D whether they stay, with **Keep** chosen. **Moved on both sides** is not there. Press **Update** |
| 12 | Look at the layout page | `-Q01` stands where you dragged it, `-K01` has its rounded edge, and all else is where it was |
| 13 | **Move in 3D only.** Drag `-Q01` some 20 mm along the rail. **Export**, then **Update from 3D** | It moves on the page, and nothing is asked about it |
| 14 | **Move on both sides.** Move `-F11` by 5 mm in ECADCraft and by 10 mm along the rail in SolidCraft. **Export**, then **Update from 3D** | `-F11` is asked about under **Moved on both sides**, with both places. Choose one and press **Update**: it stands there |
| 15 | **A cabinet that looks another way.** In SolidCraft select the whole cabinet and turn it by 90° about its height with **Move** (press **Ground** first when it is grounded). Press **Export**. Then look straight at the door, choose **Set as Front** in the menu of the axes, turn the view a little, select `-K01` and press **Export** again. In ECADCraft press **Update from 3D** | The first **Export** says that the mounting plate does not lie across the front, with **Set as Front** as the way. The second exports, and says that every view is the one exported before. The view has not moved, `-K01` is still selected, and Undo has no step of it. **Update from 3D** changes nothing on the layout page |
| 16 | **Undo.** In ECADCraft press Undo twice. In SolidCraft undo back to before **Put on rail** | Each goes back by one step |

## Write down the result

Add a row to [the table in the plugin's README](../../plugins/solidcraft/README.md#versions-of-solidcraft-tried): the version of SolidCraft, the
system, the plugin's version, the date, and `All steps`, or the number of each step that failed and what was seen instead. A fault gets an item on the
[roadmap](../roadmap.md) the same day.

When the plugin no longer runs in the new SolidCraft at all, say so in the table too, with the last version it does run in. The plugin itself says
[what it can know of that](../../plugins/solidcraft/README.md#a-solidcraft-that-does-not-fit).

The [end-to-end tests](../../plugins/solidcraft/README.md#tests) go the same way without a window and are quicker, so run them first. They see
neither buttons, forms and panels nor a drag with the mouse, which is what this page is for.
