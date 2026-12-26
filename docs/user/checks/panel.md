# Checks: panel layout

What each check on panel layouts means, in the order of the [list](../checks.md#panel-layout). How a layout is drawn is in [Panel
layout](../panel-layout.md) and [Panel layout in 3D](../panel-3d.md). Every size in the examples is made up.

Rails and trunking runs are named by their number on their enclosure, `Rail 2 on +CP1`: those of the plate before those of the door, then
from top to bottom, then from left to right.

## Rail too full

**What it means.** The devices on the rail need more room than it has. They cannot all be snapped on.

**The rule.** The widths of the devices on the rail are added up. More than the rail's length is a row, and so is any device that
reaches past one of its ends.

**What it leaves out.** Room for end clamps, and the gaps a manufacturer asks for between devices: count them yourself.

**Fine.** 9 devices of 45 mm on a rail of 500 mm: 405 mm used. **Not fine.** 12 of them: 12 × 45 = 540 mm, `Rail 1 on +CP1: 540 of 500 mm used`.

**To put it right.** Move devices to another rail, or make the rail longer. When the sum is within the length, a device stands past the end: move
it back.

**Settings.** None of its own.

## Devices overlap on a rail

**What it means.** Two devices on one rail are drawn in the same place. Together they need more room than the drawing shows.

**The rule.** The footprints of two devices on the same rail share more than an edge. One row for each pair.

**Exceptions.** Devices that touch are right.

**What it leaves out.** Devices on different rails, and beside a rail: [footprints that overlap](#footprints-overlap).

**Fine.** -Q01 from 100 to 118 mm, -Q02 from 118 mm. **Not fine.** -Q02 from 110 mm: `-Q01 and -Q02 overlap on rail 1`.

**To put it right.** **Close up** puts the devices of the rail side by side from its start, with no gaps. Or move one of them.

**Settings.** None of its own.

## Trunking fill over its limit (estimated)

**What it means.** The wires likely take more of the trunking than they should. It is hard to close, hard to add to, and the wires in it
get warmer.

**The rule.** ECAD does not route wires, so it estimates. A wire counts for a run when a device at either of its ends stands within the reach of
the run (100 mm unless changed) on the same face. Its area is that of a circle of its outer diameter. The areas together, over the width
times the depth of the run, are the fill, in whole percent. Over the limit is a row.

**Exceptions.** A run with a **Fill limit** of its own goes by that.

**What it leaves out.** The sheath of a cable: its cores are counted as wires of their size. The wires that only pass through on their way between two other places, so a main run can be fuller than it reads. A wire counts for every
run it is near.

**Fine.** 60 wires of 3 mm outer diameter near a run of 40 × 60: 60 × 7.07 = 424 mm² of 2400 mm², 18 %. **Not fine.** 200 of them: 1414 mm², `Trunking 1 on +CP1: 59 %
of 50 %; use 60 × 60`, where it would be 39 %.

**To put it right.** The row's button, **Use 60 × 60**, takes the smallest size in the standard's list that is within the limit: of the same depth if there is one, else
deeper. Make room round it, or lead some of the wires another way.

**Settings.** **Trunking fill limit (%)**, 50, **Reach of a trunking run**, 100 mm, **Trunking sizes** and the outer diameters of the wires, in **Settings ▸ Standards
▸ Panel**. A run can have a limit of its own.

## Trunking fill not known: type outer diameters in Standards ▸ Panel

**What it means.** The fill cannot be estimated: nothing says how thick some of the wires are.

**The rule.** A wire that counts for the run has a cross-section with no outer diameter in the standard's table, or has no cross-section. The row
lists those sizes, `none` for a wire with none or with a size in AWG.

**What it leaves out.** A run no wire counts for: its fill is 0. ECAD brings no diameters with it, as they differ from one wire to the
next.

**Fine.** The table has 0.75 and 1.5 mm², and all the wires near the run are of those. **Not fine.** A wire of 2.5 mm² among them: `Trunking 1 on
+CP1: no outer diameter for 2.5 mm²`.

**To put it right.** Type the outer diameter for each size from the wire's datasheet, and give a wire with no size its size.

**Settings.** The outer diameters, in **Settings ▸ Standards ▸ Panel**.

## Off the plate or door

**What it means.** Something reaches past the edge of the mounting plate or of the door, or is on a door the enclosure does not have.

**The rule.** The edges of each device, rail, trunking run and cut-out are compared with those of its face. Past one of them is a row, with
how far. So is anything left on a door that was taken away.

**What it leaves out.** Dimensions and busbars. The edge of a door that cannot be used, for its seal and hinges.

**Fine.** A rail that ends 5 mm inside a plate of 530 mm. **Not fine.** One that ends at 550 mm: `Rail 1 is off the plate by 20 mm`.

**To put it right.** Move or shorten it, or make the enclosure larger. For what is on a door that is gone, move it to the plate or give the enclosure its
door again.

**Settings.** None of its own.

## Footprints overlap

**What it means.** Two things are drawn in one place on the panel and cannot both be there.

**The rule.** The footprint of a device shares more than an edge with that of another on the same face, or with a rail or a trunking run it is not
mounted on. One row for each pair.

**Exceptions.** Two devices on one rail have [a row of their own](#devices-overlap-on-a-rail). A device on its rail is right.

**What it leaves out.** Cut-outs. The depth: a device on the door that meets one on the plate when it is shut is not seen.

**Fine.** -T01 beside trunking run 2, 10 mm away. **Not fine.** -T01 over its edge: `-T01 overlaps trunking 2`.

**To put it right.** Move one of them.

**Settings.** None of its own.

## Placed in another location's panel

**What it means.** The device is drawn in one enclosure and its location says it is in another. The BOM and the drawing send it to two
places.

**The rule.** An enclosure holds the devices of its location and of those under it, down to one with an enclosure of its own. A footprint in it whose device is not one of
those is a row.

**What it leaves out.** Devices with the right location that are not placed yet: [they are counted](#devices-not-in-the-panel-yet).

**Fine.** -K01 at +CP1+DOOR, on the door of +CP1. **Not fine.** -K01 at +CP2, on +CP1's plate: `-K01 is in +CP2 but placed on +CP1's panel`.

**To put it right.** **Move to this panel** gives the device the enclosure's location. **Remove from panel** takes its footprint away.

**Settings.** None of its own.

## Placed device with no size

**What it means.** ECAD does not know how large the device is, and draws it at a stand-in size, dashed. The room it takes is a guess.

**The rule.** A device on the panel has no **Size** among its datasheet values. A terminal strip needs its size and its **Pitch**: it is as wide as its
terminals together.

**What it leaves out.** Devices that are not on a panel. A strip with a size and no pitch is drawn at that size and has no row.

**Fine.** -K01 with a size of 45 × 90 × 75. **Not fine.** With none: `-K01 has no size; drawn 45 × 90`.

**To put it right.** Type the size from its datasheet in **Datasheet values ▸ Size**.

**Settings.** **Size of a device with no size, W × H**, 45 × 90, in **Settings ▸ Standards ▸ Panel**: what it is drawn at meanwhile.

## Devices not in the panel yet

**What it means.** Devices of the enclosure are not on its layout. The panel builder does not see where they go.

**The rule.** The devices of an enclosure with no footprint are counted, one row for each enclosure. It is a note while you draw, and a
warning in the release check.

**What it leaves out.** Devices whose **Mounting** is `elsewhere`, and those at a location with no enclosure.

**Fine.** Every device of +CP1 is on its plate or door. **Not fine.** Three are not: `+CP1: 3 devices not in panel yet`.

**To put it right.** Open the enclosure's page and place them from **Not in panel yet**. For one that does not go in the panel, set its **Mounting** to
elsewhere.

**Settings.** None of its own.

## Panel does not fit the sheet at its scale

**What it means.** At the page's scale the plate and the door are larger than the room inside the frame, so part of the drawing runs out of it.

**The rule.** The plate and the door, side by side with their dimensions and captions, are larger than the drawing area of the page at its **Scale**.

**What it leaves out.** Pages of one rail or of a part of the panel: only the page that shows the whole of it is compared.

**Fine.** A plate of 730 mm at 1:5 is 146 mm high on an A3 page. **Not fine.** The same plate at 1:1 is 730 mm high, and the sheet is 297 mm: the row names
the sheet, the scale and the first scale that fits.

**To put it right.** The row's button uses that scale. Or give the page a larger sheet.

**Settings.** The scale a new panel page takes, 1:4, in **Settings ▸ Page types**.

## Mounting plate too large for its enclosure

**What it means.** The plate cannot go into the enclosure. One of the two sizes is wrong.

**The rule.** The plate is as wide or as high as the enclosure, or more.

**What it leaves out.** How much smaller it has to be: the thickness of the walls is not known, so a plate 1 mm smaller has no row.

**Fine.** An enclosure of 600 × 800 with a plate of 530 × 730. **Not fine.** With a plate of 630 × 730: `+CP1's mounting plate 630 × 730 is bigger than
the enclosure 600 × 800`.

**To put it right.** Type the sizes from the enclosure's datasheet.

**Settings.** None of its own. **Mounting plate margin**, 35 mm, in **Settings ▸ Standards ▸ Panel**, sets the plate of a new enclosure.

## A dimension lost its end

**What it means.** What the dimension measured to is gone, so it shows nothing you can use.

**The rule.** A dimension's end is on a rail, a run, a cut-out or a device that is no longer on the panel.

**What it leaves out.** An end on the plate or the door itself: those stay.

**Fine.** A dimension from the plate's edge to rail 1. **Not fine.** Rail 1 is deleted: `A dimension on page 301 lost its end`.

**To put it right.** **Delete** it, and draw a new one if it is still needed.

**Settings.** None of its own.

## Busbar not drawn: a device left its rail

**What it means.** The busbar lies across the devices between two ends on one rail. One of those is not there any more, so its length is not
known and it is not on the drawing.

**The rule.** The first or the last device of the busbar is not on the busbar's rail.

**What it leaves out.** The devices between the two: they can change.

**Fine.** A comb busbar from -Q01 to -Q06, all on rail 2. **Not fine.** -Q06 is moved to rail 3: `A busbar on +CP1 is not drawn: -Q06 is not on its rail`.

**To put it right.** Put the device back on the rail, or **Delete** the busbar and draw it between the devices that are there.

**Settings.** None of its own.

## Panel note does not fit its page

**What it means.** A note was typed for a rail, a run or a cut-out, and there is no room to print it.

**The rule.** The notes of a page are put one under the other beside the panel. One that would run below the drawing area is not printed, and is
a row on that page.

**What it leaves out.** Another page that shows the same item and has room: the note prints there.

**Fine.** Three notes beside a plate. **Not fine.** Twenty long ones: a row for each of the last, `The note of the … on +CP1 does not fit this page; shorten it or the notes
above it`.

**To put it right.** Shorten it or the notes above it, or put some of the rails on a page of their own.

**Settings.** None of its own. The height of the notes is the **description** text style's.

## Loose part also drawn on a panel

**What it means.** One part is on the BOM twice: once as a loose part, and once for the rail, trunking or enclosure that is drawn.

**The rule.** The Manufacturer Part No of a loose part is that of an enclosure, a rail, a trunking run or a busbar on a panel, whatever its capital letters. One
row for each such line.

**What it leaves out.** The manufacturer, which is not compared. The quantities: some more of it may be meant, for spare or for the site.

**Fine.** Rail RL-35 drawn on +CP1 and no loose part with that number. **Not fine.** A loose part RL-35 of 2 m beside it: `Item RL-35 is also drawn as rail 1 on +CP1;
the BOM counts both`.

**To put it right.** Delete the loose part. If the extra is meant, ignore the row.

**Settings.** None of its own.

## Drawing from 3D out of date

**What it means.** The drawing that came back from the 3D program no longer shows the panel as it is in ECAD.

**The rule.** The map that came with the drawing says what the 3D program was given. When the panel in ECAD is not as it was given, it is a row: a device
added, removed, renamed, moved, resized or given another part, or the enclosure gone. So it is when a device has another size or part in 3D.

**Exceptions.** A device that was only moved in 3D has no row: laying a panel out there is the usual way. It is listed in **Changes** on
the page.

**What it leaves out.** Lengths within 0.5 mm of each other. A DXF file that changed or is missing: the page says that itself. A drawing
placed with no map.

**Fine.** The panel is as it was exported. **Not fine.** Two devices were resized in ECAD since: `+CP1's drawing from 3D: Out of date: 2 devices changed;
export again`.

**To put it right.** Export the panel again and place the new drawing. When the change was made in 3D, decide which side is right and change the
other ([Keep it up to date](../panel-3d.md#keep-it-up-to-date)).

**Settings.** None of its own.

## Drawing from 3D names a device not in the project

**What it means.** The 3D model has a device that ECAD does not: it was added there, or deleted here.

**The rule.** The map lists the devices in the drawing. Each that is not in the project is a row, with its tag as the map gives it.

**What it leaves out.** A drawing placed with no map.

**Fine.** Every device of the map is in the project. **Not fine.** -K07 was deleted in ECAD: `The drawing from 3D names -K07, which is not in the
project`.

**To put it right.** Take it out of the 3D model and export again, or draw the device in ECAD.

**Settings.** None of its own.
