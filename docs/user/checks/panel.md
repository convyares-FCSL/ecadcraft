# Checks: panel layout

What each check on panel layouts means, in the order of the [list](../checks.md#panel-layout). How a layout is drawn is in [Panel
layout](../panel-layout.md) and [Panel layout in 3D](../panel-3d.md). Every size in the examples is made up.

Rails and trunking runs are named by their number on their enclosure, `Rail 2 on +CP1`: those of the plate, then the door, then the walls, on each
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

**The rule.** The footprints of two devices on the same rail share more than 1 mm: devices that butt have sizes some tenths apart in
a datasheet and in 3D. One row for each pair.

**Exceptions.** Devices that touch are right.

**What it leaves out.** Devices on different rails, and beside a rail: [footprints that overlap](#footprints-overlap).

**Fine.** -Q01 from 100 to 118 mm, -Q02 from 118 mm. **Not fine.** -Q02 from 110 mm: `-Q01 and -Q02 overlap on rail 1`.

**To put it right.** **Close up** puts the devices of the rail side by side from its start, with no gaps. Or move one of them.

**Settings.** None of its own.

## Off its side

**What it means.** Something reaches past the edge of the side it is on, the mounting plate, the door or a wall, or is on a door the enclosure does not have.

**The rule.** The edges of each device, rail, trunking run and cut-out are compared with those of its face. More than 0.5 mm past one of
them is a row, with how far. So is anything left on a door that was taken away.

**What it leaves out.** Dimensions and comb busbars. The edge of a door that cannot be used, for its seal and hinges.

**Fine.** A rail that ends 5 mm inside a plate of 530 mm. **Not fine.** One that ends at 550 mm: `Rail 1 is off the plate by 20 mm`.

**To put it right.** Move or shorten it, or make the enclosure larger. For what is on a door that is gone, move it to the plate or give the enclosure its
door again.

**Settings.** None of its own.

## Side on no page

**What it means.** Something stands on a side of the enclosure that none of its layout pages shows. Whoever builds the panel from the drawings
does not see it.

**The rule.** Each side with a device, a rail, a trunking run, a cut-out, a dimension or a comb busbar on it is looked for on the layout pages of its
enclosure, whole or in part. One row for each side that is on none, with how many devices and other items stand there.

**Exceptions.** A cut-out is seen from both sides: a side with nothing but cut-outs is fine while its other side is on a page. An
enclosure with no layout page has no row.

**What it leaves out.** Whether a page of a part of a side shows all that is on it.

**Fine.** 4 connectors on the right side (outside), and the page has that view. **Not fine.** The page shows the plate and the door
only: `+CP1: 4 devices on the right side (outside) are on no page`.

**To put it right.** **Show it on the layout page** adds the view to the overview, which steps to a smaller scale when it no longer fits. To
keep the scale, make [a second page](../panel-layout.md#sides) with that side. Or move what is there.

**Settings.** None of its own. A row can be ignored; the row of another side still comes.

## Things meet with the door shut

**What it means.** Two things on different sides of the enclosure need the same space once its door is shut: a device in the door and one on the
mounting plate behind it, for example. The door does not shut, or something breaks.

**The rule.** Every device, rail and trunking run is a box in the enclosure, by its size and its place; a device with a [shape](../panel-layout.md#shape) is a
box for each of its steps, so a device in the door over a breaker's terminals clears it where the breaker is shallow. The plate stands **Plate to door** behind the shut
door. A device starts at the front of its rail, else at its face, and reaches out by its depth; one that goes through a door or a wall reaches
**Depth behind** the other way too. Two boxes on different sides that share more than 1 mm in width, height and depth are a row, with how far they would have to come
apart. So is a box on the plate that reaches more than 1 mm through the shut door.

**Exceptions.** Nothing is guessed from a blank. With no Plate to door nothing on the plate is judged, and a device with no depth, or
one in a door or a wall with no Depth behind, is not judged. A device with a step whose depth is blank is judged as the box its size gives. None of these is a row: the
[depth view](../panel-layout.md#depth-does-the-door-shut) names them as not checked.

**What it leaves out.** A gap that is small: the depth view prints the smallest one. A device in the door that reaches the bare mounting plate: the depth view says
so. The swing of the door, room for wires to bend and clearance for heat. A device's true shape beyond the one you gave it: a box can meet where the device itself clears, and a round one is judged as the square round it.

**Fine.** Plate to door is 180 mm. -G01 is 120 mm deep on the plate, and -P01 in the door before it reaches 48 mm behind: 180 − 120 − 48 leaves 12 mm.
**Not fine.** -G01 is 140 mm deep: `-G01 on the plate and -P01 in the door meet by 8 mm with the door shut`.

**To put it right.** Move one of them up, down or sideways, choose a shallower device, or a deeper enclosure. When the two clear in truth, ignore the row
and say why.

**Settings.** None of its own. A row can be ignored; the row of another pair still comes.

## Footprints overlap

**What it means.** Two things are drawn in one place on the panel and cannot both be there.

**The rule.** The footprint of a device shares more than 1 mm with that of another on the same face, or with a rail or a trunking run it is not
mounted on. One row for each pair.

**Exceptions.** Two devices on one rail have [a row of their own](#devices-overlap-on-a-rail). A device on its rail is right. Two devices from 3D that stand one
before the other do not meet.

**What it leaves out.** Cut-outs. What is on different sides: that is [a check of its own](#things-meet-with-the-door-shut).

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

**The rule.** A device on the panel has no **Size**. A terminal strip needs its size and its **Pitch**: it is as wide as its
terminals together.

**What it leaves out.** Devices that are not on a panel. A strip with a size and no pitch is drawn at that size and has no row.

**Fine.** -K01 with a size of 45 × 90 × 75. **Not fine.** With none: `-K01 has no size; drawn 45 × 90`.

**To put it right.** Type the size from its datasheet in **On the panel ▸ Size**, in its Properties.

**Settings.** **Device with no size**, 45 × 90, in **Settings ▸ Panel and power ▸ Panel layout**: what it is drawn at meanwhile.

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

**Settings.** The scale a new panel page takes, 1:4, in **Settings ▸ Sheets ▸ Page types**.

## Mounting plate too large for its enclosure

**What it means.** The plate cannot go into the enclosure. One of the two sizes is wrong.

**The rule.** The plate is as wide or as high as the enclosure, or more.

**What it leaves out.** How much smaller it has to be: the thickness of the walls is not known, so a plate 1 mm smaller has no row.

**Fine.** An enclosure of 600 × 800 with a plate of 530 × 730. **Not fine.** With a plate of 630 × 730: `+CP1's mounting plate 630 × 730 is bigger than
the enclosure 600 × 800`.

**To put it right.** Type the sizes from the enclosure's datasheet.

**Settings.** None of its own. **Mounting plate margin**, 35 mm, in **Settings ▸ Panel and power ▸ Panel layout**, sets the plate of a new enclosure.

## A dimension lost its end

**What it means.** What the dimension measured to is gone, so it shows nothing you can use.

**The rule.** A dimension's end is on a rail, a run, a cut-out or a device that is no longer on the panel.

**What it leaves out.** An end on the plate or the door itself: those stay.

**Fine.** A dimension from the plate's edge to rail 1. **Not fine.** Rail 1 is deleted: `A dimension on page 301 lost its end`.

**To put it right.** **Delete** it, and draw a new one if it is still needed.

**Settings.** None of its own.

## Comb busbar not drawn: a device left its rail

**What it means.** The comb busbar lies across devices on one rail, and what it is to lie across is not there, so its length is not known and it is
not on the drawing. It is bought all the same; in metres it has no quantity.

**The rule.** One of the two devices picked for its ends is not on the comb busbar's rail. With **Auto** ends: none of its runs is on a device on
that rail.

**What it leaves out.** The devices between the two: they can change. A comb busbar on no panel, which is in [Devices not in the panel yet](#devices-not-in-the-panel-yet).

**Fine.** Comb busbar -WB1 from -Q01 to -Q06, all on rail 2. **Not fine.** -Q06 is moved to rail 3: `-WB1 on +CP1 is not drawn: -Q06 is not on its
rail`. Its runs are deleted and its ends are Auto: `-WB1 on +CP1 is not drawn: none of its runs is on a device on its rail`.

**To put it right.** Put the device back on the rail, pick other ends in the comb busbar's Properties, or lay it on the other rail (**2D Layout ▸ Mount ▸
Comb busbar**). **Delete** takes it off the panel; the device stays.

**Settings.** None of its own.

## Comb busbar on two rails, counted on one

**What it means.** One comb busbar joins devices on two rails. It lies in one place, so only its piece on one rail is drawn and counted. Whoever
buys from the BOM is a piece short.

**The rule.** A comb busbar is laid on a rail, and one of its runs ends at a device on another rail, of this enclosure or of another. One row for each
such rail.

**Exceptions.** A device that is on no rail, or not in the panel yet, has no row. A comb busbar that is not drawn has [the row that says
why](#comb-busbar-not-drawn-a-device-left-its-rail) instead.

**What it leaves out.** A comb busbar on no panel yet. The length of the piece that is not counted. Whether you left the comb busbar off the BOM.

**Fine.** -WB1 joins -Q01 to -Q03 on rail 1, each 45 mm wide: 3 × 45 = 135 mm, and the BOM has 0.135 m. -WB2 joins -Q04 and -Q05 on rail 2: 0.09 m
more. **Not fine.** -WB1 joins all five: the BOM still has 0.135 m, not 0.225 m, and the row says `-WB1 is counted for rail 1 on +CP1 only, but also joins devices
on rail 2 on +CP1: give the piece there its own tag`.

**To put it right.** Pick the lines between the devices on the other rail, make them a [busbar](../wires.md#busbars) of their own (-WB2), and lay that on
its rail. The line that goes from one rail to the other is a wire. Give both the same part: when they are cut from one length, see [Comb
busbars](../panel-layout.md#comb-busbars). Or move the devices to one rail.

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

**The rule.** The Manufacturer Part No of a loose part is that of an enclosure, a rail, a trunking run or a comb busbar on a panel, whatever its capital letters. One
row for each such line.

**What it leaves out.** The manufacturer, which is not compared. The quantities: some more of it may be meant, for spare or for the site.

**Fine.** Rail RL-35 drawn on +CP1 and no loose part with that number. **Not fine.** A loose part RL-35 of 2 m beside it: `Item RL-35 is also drawn as rail 1 on +CP1;
the BOM counts both`.

**To put it right.** Delete the loose part. If the extra is meant, ignore the row.

**Settings.** None of its own.

## Panel not as in 3D

**What it means.** The panel layout and the 3D design say different things, so a panel built from one is not the other.

**The rule.** Each device, rail, trunking run, cut-out and fitted plate that came from 3D is compared with what the last update said of it: its place, its
size and its part, and a run's length and type. So are the sizes of the enclosure, its plate and its door, and the room from the plate to the shut door. There is one row for each enclosure,
naming what differs: `+CP1 is not as in 3D: rail 1 (length), -K01 (place, size)`. It names ten and counts the rest.

**What it leaves out.** Lengths within 0.5 mm; what was added in ECAD and never was in 3D; a part 3D does not name; and a panel that is
detached. A drawing sent and not taken yet is not looked at.

**Fine.** `-K01` at 100.3 mm, and at 100 mm in 3D. **Not fine.** `-K01` moved 60 mm along its rail after the update.

**To put it right.** Export for 3D and move it there too, or update from 3D and answer with 3D's value. When the panel no longer follows the
design, press **Detach from 3D** in **Panels ▸ 3D** ([Detach](../panel-3d.md#detach)).

**Settings.** None of its own. An ignored row comes back when something else differs.

## Left out by the last update from 3D

**What it means.** The 3D design holds something the panel layout does not show, or shows plainer than asked.

**The rule.** One row for each enclosure, with each thing and why, as the last update had them: no device assigned, on a side, the top or the
bottom, on no face, behind the door, one device on two parts, not in the project, not in this enclosure now, too heavy to draw in detail, or an
unknown rail profile.

**What it leaves out.** Parts you marked in 3D as not a device.

**Fine.** Every part that is a device is assigned. **Not fine.** `The last update of +CP1 from 3D left out: Earth bar (no device assigned)`.

**To put it right.** Assign it in SolidCraft's panel **Devices**, or stand it on the plate or the door; export the panel and update again. For
what is meant to be left out, ignore the row.

**Settings.** None of its own. An ignored row comes back when something else is left out.

## Picture from 3D of another size

**What it means.** The device's picture was drawn for a size it no longer has. A picture is never stretched, so a plain rectangle of the new
size stands in for it.

**The rule.** One row for each device whose width or height now is not that of its picture from 3D.

**What it leaves out.** A change of depth alone, which the front does not show, and differences within 0.5 mm. A terminal strip that is
wider in 3D by its end brackets has its picture until its positions or their pitch change.

**Fine.** `-K01` with 45 × 90 mm and a picture of 45 × 90 mm. **Not fine.** `-K01` made 54 mm wide in ECAD.

**To put it right.** Give the part that size in 3D, export the panel and update again; or put the size in ECAD right.

**Settings.** None of its own.

## Picture from 3D missing or damaged

**What it means.** The project file does not hold a picture the panel layout needs, or holds other bytes. Every place, size and part is still
there.

**The rule.** One row for each enclosure, naming the plate, the door and the devices concerned. A missing picture is found when the project opens,
a damaged one when it is read.

**What it leaves out.** Pictures that only an earlier step or an issued revision shows.

**Fine.** A file copied whole. **Not fine.** `Pictures from 3D missing or damaged in the file, on +CP1: the plate, -K01`.

**To put it right.** Update from 3D: the same drawing puts them back, though nothing else changed. When that drawing is gone, export the panel
from 3D again.

**Settings.** None of its own.
