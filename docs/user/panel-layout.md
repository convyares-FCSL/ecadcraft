# Panel layout

Give a location an enclosure, then place its devices on the plate and the door. A **panel layout** page shows the enclosure to scale: its
[sides](#sides) with the DIN rails, trunking, cut-outs, fitted plates, dimensions, and each device where it sits.

| To | Do this |
| --- | --- |
| Start a panel | [Add the page](#add-the-page) |
| Draw rails, trunking and cut-outs | [Draw by clicks](#draw-by-clicks) |
| Put the devices on it | [Place devices](#place-devices), [Datasheet values](#datasheet-values) |
| See which panels there are and what is left to place | [Panels ▸ Manage](#panels--manage) |
| Show the door, the walls or a depth view | [Sides](#sides) |
| Give the workshop a drawing to drill from | [Drilling drawing](#drilling-drawing) |
| Number the devices as the BOM does | [Labels](#labels) |

One enclosure belongs to one location (`+CP1`). It holds the devices of that location and of the [locations under it](locations.md#levels)
(`+CP1+DOOR`), down to one with an enclosure of its own. For the panel in a 3D program see [Panel layout in 3D](panel-3d.md).

## Add the page

1. Open **New page** ([Pages](pages.md#add-rename-number-and-move-pages)) and choose the type **Panel layout**.
2. Choose the **Location**; the first with no page yet is filled in. **New location…** (**No locations yet: add one…** in a new project) opens
   **Devices ▸ Structure** with a new line ready: type the tag, press Enter and come back.
3. Press **Create**. A location with no enclosure gets one of the standard's size, and the page opens at 1:4. Where the location has its page already,
   **Open page** opens it.
4. Set the size of the enclosure, its plate and its door in **Page properties ▸ Identity** ([The right panel](#the-right-panel)).

- A location with an enclosure cannot be removed: delete the enclosure first. Merged into another location it takes its enclosure along; the merge is
  refused when both have one.
- **A larger enclosure** that no longer fits its page steps the page to the first scale that does, and says so. A smaller one keeps the scale.
- A plate and a door still at their first size follow a new enclosure size. A plate bigger than the enclosure is taken as typed, and Checks says so.

## Draw by clicks

**Panels ▸ 2D Layout** has the tools:

| Group | In the row | In its panel |
| --- | --- | --- |
| Views | Views | |
| Mount | Rail, Trunking, Cut-out, Fitted plate | Each kind of them: TS35 × 7.5, TS35 × 15, TS15; Slotted, Closed, Tray; Rectangle, Round; [Comb busbar](#comb-busbars) |
| Place | From list, By tag | |
| Labels | Tag, BOM ref, Auto place | |
| Annotate | Dimension, Text | Note, Line, Image, Horizontal, Vertical, and the other drawing and text tools |
| Modify | Move, Copy, Array on panel, Rotate | Mirror X, Mirror Y, Edit, Close up, Mirror in a line, Trim, Extend, Align in a row or a column, Array, Match properties |
| This panel | Drawing from 3D, Other views | New page, In Panels, Delete enclosure |

- **Rail** or **Trunking:** click the first end, then the second, or type a length (`500`) and press Enter. It runs across or up, whichever is nearer
  the pointer. The prompt changes the profile, or the size and type; a new trunking run starts as the last one on this panel.
- **Cut-out:** choose **Rectangle** or **Round** and its size (`120x120`, or a diameter `22.5`), and click its centre.
- **Dimension:** click the first point, the second, then where its line goes. A ring shows the point a click takes. **Horizontal** and **Vertical**
  say what it measures. Change it in [Dimensions](#dimensions).
- **Move:** pick a thing, then a base point and a second point. `3`, Tab, `0`, Enter is 3 mm to the right. A rail takes its devices along; a device
  moved along its rail stays on it. Over another view it moves there. Or [drag it](#drag-it).
- **Copy:** as Move, but the first one stays. A rail, trunking run or cut-out is copied with its sizes, part, note and fill, and is one more on the
  BOM; a rail's copy has no devices, a fitted plate's has its cut-outs. The copy of a **device** is a new device, of the same type and part with the
  next free tag and on no schematic page yet, so ECAD asks first. A dimension or a comb busbar is not copied: draw another.
- **Array on panel:** pick a rail, trunking run or cut-out, then type how many columns and rows, the first one among them (1 to 100 each way), and the
  distance across and up; minus goes left or down. (**Array**, lower in that list, is for drawn lines and text.)
- **Rotate** turns a device 90° about its centre, and a rail or trunking run a quarter anticlockwise about its start, a rail with its devices.
- **Close up** slides the devices on a rail together from its start, with no gaps.

**Positions** are in millimetres on the side you click, from its bottom-left corner, and go by the standard's step (5 mm) while **Snap** is on; typed
values do not. A typed point (`120,300`) is on the plate; type **Door**, **Plate** or another side's name first for that side. A point off every view
is refused. A tool repeats until Enter or Esc, and each thing is one step to undo.

**The wheel** (right-click) has:

| On | Top | Top right | Right | Bottom right | Bottom | Bottom left | Left | Top left |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| A device | Edit tag (Show tag or Hide tag, Show BOM ref or Hide BOM ref) | Rotate | Go to drawing | Show row | Properties | Remove from panel | Move | Close up |
| A rail or trunking | Edit length | Rotate | – | Show row, in the Parts list | Properties | Delete | Move | Copy |
| A comb busbar | Edit tag | – | Go to drawing | Show row | Properties | Delete, from the panel only | – | – |
| A fitted plate | Edit size | Rotate | Drilling drawing | Show row, in the Parts list | Properties | Delete | Move | Copy |
| A cut-out or dimension | Edit size (a cut-out) | Rotate | – | – | Properties | Delete | Move | Copy (a cut-out) |

Mirror, Delete and Duplicate are refused for a device, with the reason: use **Remove from panel**. The devices on a deleted rail stay where they are;
its comb busbars come off the panel.

### Drag it

Press on a device, rail, trunking run, cut-out or fitted plate, drag, and let go where it is to stand. It need not be selected first. Any place inside
its outline will do; of several, the one on top is taken.

- **You see** the outline where it will land and the rail it will be on, with the distance and the angle beside the pointer.
- **It goes on the grid** while **Snap** is on. To line up two points use **M**: object snaps do not pull what you drag.
- **On its rail** a device slides along. It leaves the rail once its middle is more than half the rail's width away.
- **Over another rail** a device for a rail takes that one. The devices already there stay; **Close up** closes the gaps.
- **A rail** brings its devices, a **fitted plate** all that is on it. Press a rail where no device covers it.
- **Several:** select them with Shift+click or a box, then drag one. All go as far, and each takes the rail it comes to. A thing that is not among
  them goes alone; your own lines and texts stay. Things on different sides go to another side one side at a time.
- **Esc**, the right button, or letting go off the page leaves it where it was.

A dimension follows what it measures and a comb busbar its devices, so neither is dragged. Nothing moves in a [depth view](#depth-does-the-door-shut),
and a hole is moved on the side it was drawn on. Shift with a drag draws a selection box; so does a drag from an empty part of the panel.

## Place devices

1. Open the **Device browser** beside the layout page. **Not in panel yet** lists the enclosure's devices still to place, with their size, or `size?`
   when there is none; **No location** lists those whose location is not set.
2. Click a row. The outline follows the pointer at real size.
3. Click on a side. Over a rail, a device for a rail sits on its centre line and closes up against its nearest neighbour. One for a door or a wall
   shows its cut-out.
4. The tool goes on with the next device in tag order. **Rotate** turns it 90°, **Next** skips it, **Tag** places another by its tag.

- **Off the side, overlapping, or past the end of the rail,** the outline turns the warning colour and the prompt says why. It is still placed:
  nothing is refused for that, and [Checks](checks.md) lists it, with **Close up**, **Use 1:5**, **Move to this panel**, **Show it on the layout
  page**, **Remove from panel** or **Delete** to put it right.
- **Its location:** a device with none takes the enclosure's, in the same step. One in a location under the enclosure's keeps its own. One of another
  enclosure, or in a location with none, is asked about: **Move** it here or **Leave** its location.
- **None to place?** Give the devices their **Location**, or draw a location box round their symbols.

### Datasheet values

A device is drawn at its size, from **On the panel** in Device properties; size and mounting can also be typed in [the Devices
list](devices.md#find-and-list-devices).

| Value | What to type |
| --- | --- |
| **Size W × H × D (mm)** | `45x90x75`, or `45x90`: the layout needs only the front |
| **Mounting** | Rail, plate, door, wall, or elsewhere, which is not on this enclosure |
| **Rail above lower edge (mm)** | On a device for a rail: from the lower edge of its front up to the middle of the rail. Blank, the rail is behind its middle |
| **Cut-out (mm)** | The hole it needs: `22.5` or `92x92` |
| **Depth behind (mm)** | On a device in a door or a wall: how far it [reaches behind](#depth-does-the-door-shut) |
| **Pitch (mm)** | On a terminal strip: it is as wide as its positions times the pitch. One that came from 3D has the width of its model, end brackets included |

What a device leaves blank comes from its [symbol](library.md#panel), and is shown faint.

A device with no size is drawn dashed, 45 × 90, with `size?`, and a line under the view says so. A strip changed to another type loses its pitch.

### Shape

Under its size a device has a **Shape**; pick several equal devices to choose it once. The size stays the size: the room on the rail goes by it alone.

- **Plain box**.
- **Round:** a circle as wide as the size, for a pilot light, a button or a socket.
- **Stepped:** for breakers and other modular devices, whose middle stands out. Type **Raised middle, height** (`45` on most breakers) and **Depth at
  the terminals** (`44`) from the datasheet. The middle is as deep as the size.
- **Custom:** 1 to 8 blocks, each its size, where its bottom-left corner is, and its depth: `45x90 at 0,0 depth 44; 45x45 at 0,22.5 depth 68`. Where
  blocks lie over each other the deepest counts. A block that reaches past the size is refused.

The panel shows the outline, with a line at each step where the page draws [device detail](panel-3d.md#device-detail). A [depth
view](#depth-does-the-door-shut) and its check go by the steps; while a depth is blank the device counts as a box of its size. A device with a
[picture from 3D](panel-3d.md) is drawn with that instead. The BOM and a drilling drawing do not change.

A shape can come from the symbol, and is then shown faint. For a plain box on such a device choose **Custom** with one block as large as the device.
Blocks that come from the symbol get wider or narrower with a device of another width; a device of another height or depth is then a plain box.

### Terminals as printed

A device is a box of its size with its tag. When you also want its terminals, for its wiring, the [page of a rail](#pages-of-rails) shows them on its
front. They come from its [symbol](library.md#panel), for every device that uses it; or type them for one device as they are printed on it: under the
size, in **Terminals, top**, **bottom**, **left** and **right**. Type from the left, or from the top on a side edge:

`1/L1 3/L2 5/L3 13NO | A1 - - A2`

- `|` starts the next row inwards, `-` is a gap. A label with a space in it, or one that is only `-`, goes in quotation marks: `"-"`.
- Rows across from each other have their places in line once both are typed: `- - 6` at the bottom stands under the third label of the top.
- Until a device has any, the fields show faint what its drawing suggests. That is not printed: type it to have it.
- Once it has some, each terminal with no place is named under a line (`Not placed: 21 22`) and is not on the front; that is no error.
- A label the device does not have is named and left as a gap. A line with no label of the device is refused.
- Pick several equal devices to type the line once for all.

A label you change in the circuit changes on the front too. A device with a picture from 3D prints no labels over it. A line of more than 24 places,
or a row that reaches past the middle of the front, is not drawn. A terminal strip has none of these fields: its front numbers its positions in strip
order.

## Sides

An enclosure has twelve sides to draw on: the **mounting plate**; the **door**, the **left side**, the **right side**, the **top** and the **bottom**,
each from the outside and from the inside; and the **back** from the outside. The size of a wall follows from the enclosure's.

![Views: a tick for each side the page shows](../images/guides/panel-layout-views.png)

**Choose what a page shows** in **Page properties ▸ Views** (**Views** on the 2D Layout or the 3D tab opens it): a tick for each side, with what
stands on it. Clearing a tick takes the view off the page; what is on it stays on the enclosure. The last tick cannot be cleared. A side with
something on it that no page shows is marked there and in [Checks](checks/panel.md#side-on-no-page).

- **New page with these views** makes another page of the enclosure, such as one for the side walls. The first page is the overview.
- **Scale.** When the views no longer fit, the page steps to the first scale at which they do and says so. Clearing a tick keeps the scale; set it in
  **Page ▸ Scale**. One at which the views do not fit is refused, and the first that does is named.
- **An outside is seen from outside, an inside from within.** A position is from the bottom-left corner of what you see, so 50 mm from the left on the
  right side's outside is 50 mm from the right on its inside.
- **Holes show on both sides,** mirrored, with the tag of the device in them: connectors are wired from inside. It is one hole; change it on the side
  it was drawn on. Nothing else shows through.
- **A device in a wall** has the mounting wall, and its cut-out is the hole it needs.

The views stand as the enclosure opens out: left inside, plate, right inside, door inside, left outside, door outside, right outside, back outside.
The top and the bottom are above and below the plate, and their outsides above and below the door.

### Depth: does the door shut?

Tick **From the left** or **From the right** under **Depth**, the last group of Views, to see the cabinet cut open from that side: the plate, the door
and what stands on both. It is worked out from two lengths, both from a datasheet; it needs no 3D:

- **Plate to door (mm)** in the enclosure's **Identity**: from the front of the mounting plate to the shut door.
- **Depth behind (mm)** of each device in the door or a wall, which datasheets call the installation depth. Type 0 for a device with nothing behind.
  The depth in its size is then what stands in front.

Under the view stands **the smallest gap** between the plate's side and the door's, for you to judge (`Smallest gap 10.5: -G01 to -P01`), or what
meets (`-G01 and -P01 meet by 8`). Only those devices have their tag here. The view also says when a device in the door reaches the plate itself. What
meets is in [Checks](checks/panel.md#things-meet-with-the-door-shut) too, whether a page shows a depth view or not.

- **What is not known** is dashed and marked `depth?`, and the caption names it (`Not checked: no depth for -K04`). The gap is then the smallest of
  what is known.
- **Each device is a box of its size**, or the steps of its [shape](#shape). One from 3D is drawn with its [true
  outline](panel-3d.md#outlines-from-the-side), but the gap always goes by the sizes.
- **Not worked out:** the swing of the door, the room wires need to bend, and clearance for heat.

A click selects a device; place and move it on the plate or the door.

## Fitted plates

A gland plate, a connector plate or a side mounting plate is a loose part screwed to a side: one piece on the BOM once it has a part. It is an outline
on its side and dashed on the other. The opening in the wall behind it is an ordinary cut-out.

- **Draw one:** 2D Layout ▸ Mount ▸ **Fitted plate**. **Gland**, **Connector**, **Mounting** and **Size** in the prompt change it; click its centre.
- **What stands on it:** a rail, trunking run, cut-out or device you draw or place by a click on a plate is on that plate, and the prompt says so
  before the click. For a cut-out, **Wall** puts it on the wall instead. A device on a rail is where its rail is. What was typed or moved there only
  lies over the plate.
- **Change your mind** in **On**, in the right panel of the thing: the side itself or one of its plates. It moves nothing.
- **It moves together.** Move a plate and all that is on it goes along, to the other face as well. A thing moved by itself stays on its plate while
  its middle is over it; moved off, it is on the wall, and the message says so.
- **Delete** a plate and what stood on it stays where it was, on the wall. **Copy** and **Array on panel** take a plate with its cut-outs.

Its holes are drilled on the bench, so they are on [a drawing of its own](#a-fitted-plate-by-itself). It goes to 3D and back as a rail does ([Panel
layout in 3D](panel-3d.md#fitted-plates)).

## Drilling drawing

![The drilling drawing of a door: each hole with its size and tag, its place across and up from the corner](../images/guides/panel-layout-drilling.png)

1. Leave one tick in **Page ▸ Views**: the side to drill.
2. Tick **Dimension the holes** under the list.
3. Choose the corner in **Measured from**.

The page then shows that side with its holes alone, and the dimensions you drew. Clear the tick for the layout again.

- **A hole** is each cut-out on the side and the **Cut-out** of each device in the door or the wall. Those drawn from the other side are there too,
  mirrored. A cut-out drawn where its device has the same one is one hole.
- **Where:** the middle of each, across and up from the corner, on one line along each edge: 0 at the corner, every hole's place, then the whole width
  or height. Holes in one row or column share a figure. Figures are in mm, to a hundredth.
- **What:** its size (`Ø22.5` or `92 × 92`) with the device's tag over it, or the cut-out's note.
- **Left out:** the holes in a [fitted plate](#fitted-plates). The drawing says so, with the plate's own page when it has one.
- **Missing:** a device in the door or the wall with no cut-out, and none drawn under it, is named under the drawing (`No hole given for -H09`).
- **True size:** choose **1:1** in **Page ▸ Scale** and print the PDF at 100 %. The side has to fit the sheet: a 600 × 800 door needs a larger one
  than A3 (the page's own **Sheet**).

Holes that ECAD does not hold are not on it, such as the fixing screws of a rail or of a device screwed to the plate: draw each as a cut-out.

### A fitted plate by itself

A fitted plate has a drilling drawing of its own, measured from its own corner and seen on the side the plate is on.

- **Make it** with **Drilling drawing** on the plate's wheel or in its Properties, or in **Page ▸ Views**, where the fitted plates are listed. The
  same places open it afterwards.
- **Scale and corner:** it starts at 1:1, or the first scale at which it fits. Change them in **Page ▸ Scale** and **Page ▸ Views ▸ Measured from**.
- **More holes:** draw a cut-out on the page and it is on the plate, measured from the plate's bottom left corner.
- **Missing:** a device on a gland or connector plate with no hole is named under the drawing. One on a side mounting plate is not: it is screwed on.
- **It follows the plate.** Delete the plate and its page goes with it, with anything drawn on the page; the message says so, and one undo brings both
  back.

## Labels

A device is named by its **tag**, its number on the BOM (**BOM ref**), or both. In 2D Layout ▸ **Labels**:

- **Tag** and **BOM ref** choose how each looks: **Inline** (in the device), **Leader** (beside it, with a line), **Balloon** (in a circle, with a
  line) or **Not shown**. With devices picked it is for them alone, else for the whole page. **BOM ref** also acts on a picked comb busbar, rail or
  trunking run.
- **Auto place** labels everything on the page with **Tags**, **BOM refs** or **Tags and BOM refs**, so that none overlaps. Labels you placed or
  deleted stay as you left them.
- **Move one:** click the label, then drag its grip. On a device, the first click takes the device and the second the label. It keeps that place
  beside its device; dragged out of it, it gets a line to it. **Place automatically**, in Properties ▸ Device ▸ **Labels on this page**, lets go of
  it.
- **Take one off** with Delete; **Tag** or **BOM ref** on its device brings it back.

**The BOM ref** is the **Item** number of the device's row on the [BOM page](reports.md#the-parts-list-as-a-report), or the one that page would print,
and changes with it. A terminal strip lists all its rows (`10, 11`). A device with no part shows `?`; one taken off the BOM (**Include in BOM**) has
none. An enclosure, a rail and a trunking run have one when they have a part.

### Notes

A rail, trunking run, cut-out or comb busbar can have a note, one line of up to 80 characters: **Note** in the list under 2D Layout ▸ **Annotate**,
then click the thing and type. **Clear** takes it away. Every view that shows the thing prints its note, beside the view with a leader line; a
cut-out's short note (`M5`) stands by its hole. A trunking run's note also prints on each page that shows another run of the same size with no note of
its own, so `ALL TRUNKING 50x75 SLOTTED` is on every page with trunking.

A note the page has no room for is not printed, and Checks lists it.

## Dimensions

Select a dimension; its section in the right panel has:

- **From** and **To**: what each end holds on to, and the **Point** of it. The end moves with that thing. When the thing is deleted it says **Gone:
  pick another**.
- **Direction**: Horizontal or Vertical.
- **Offset**: how far its line stands from the first point, in mm; minus puts it on the other side.
- **Text**: grey while it is the measured length. What you type over it (one line, up to 80 characters) is printed instead and does not follow the
  panel; the section says so, and what it measures. **Use the measured length** brings the length back.

## Fills of trunking and cut-outs

Select trunking runs or cut-outs. **Fill** in **Page properties** has the choices of [a shape drawn on a page](drawing.md#fills-and-what-lies-on-top):
**None**, **Solid**, **Lines** or **Dots**, with a colour and a spacing. A trunking run also has **Hatched**, as it is drawn until you choose
otherwise.

- A filled run lies on the rails and under the devices, a cut-out's fill under all of them. **Bring to front** puts it over the devices; **Send to
  back** behind everything but the plate. Tags, sizes, labels and dimensions are never covered.
- A fill is this page's own: the same run on another page does not change. A copy or an array is filled as the first one.
- It is the same in the PDF, print and DXF; in black and white a solid fill prints grey. The other side of a wall and the drilling drawing show none.

## Comb busbars

A comb busbar feeds a row of breakers and clips into them. It is the same device in the circuit, where it is a [busbar](wires.md#busbars), and on the
panel: one tag, one part, one row on the BOM.

1. Press **Comb busbar**, in the list under 2D Layout ▸ **Mount**, and pick one that is not in the panel yet, or **New**.
2. Click the rail, or a device on it.
3. Press Enter for **Auto**, or click the first and the last device.

**Auto** lies from the first to the last device on that rail that it is joined to in the circuit, and follows: join another breaker, and the bar
reaches it. Two devices you click stay.

- It is drawn on the tops of its devices, or their bottoms (**Edge** in Properties), and moves with them. How far it stands out is the **H** of its
  size, how deep it is the **D**; its width is worked out. With no size it is drawn 16 mm high, dashed, with `size?`.
- On the BOM it is one piece. Counted in metres (**Unit** `m`), it is as long as the devices it lies across, and has no quantity while it is on no
  panel.
- **One length cut for several places** is a comb busbar, with a tag of its own, in each place. Give each the same part, **Unit** `m` and the **Stock
  length** it is sold in: the BOM then buys as many lengths as the cuts need ([Parts cut from stock](reports.md#parts-cut-from-stock)).
- One lies in one place. Lay it again to move it (**Tag** in the prompt offers those laid already). When it also joins devices on another rail,
  [Checks](checks/panel.md#comb-busbar-on-two-rails-counted-on-one) says that the piece there is not counted.
- **Delete** on the panel only takes it off the panel. Deleting the device takes both.
- When a picked end is not on the rail any more, or Auto finds none of its devices there, it is not drawn, and
  [Checks](checks/panel.md#comb-busbar-not-drawn-a-device-left-its-rail) says so.

## Panels ▸ Manage

The **Manage** tab lists every location and what is in its enclosure:

- **Enclosures:** a row for each location, with its size, IP rating, devices placed and still to place, rails and the fullest one, trunking, **Heat
  load (%)** (its [heat loss](power.md#heat-of-an-enclosure) against its capacity) and its layout page. Click a row to pick it, its page number to
  open the page.
- **Detail:** the picked enclosure as it is laid out, with the devices still to place beside it.
- **Contents:** its rails, trunking, fitted plates, cut-outs and devices, with size, face, what each is **Mounted on**, how full a rail is, and its
  state (`Placed`, `To place`, `Placed, no size`). **Search** and the buttons beside it, such as **To place 3**, narrow the rows.

The ribbon has a group for each, and a button acts on what is picked in its own list:

| Group | In the row | In its panel |
| --- | --- | --- |
| Enclosure | **New location** (typed in Devices ▸ Structure), **Enclosure** (gives a location one at the standard's size), **Panel page** (makes its layout page), **Its page** (opens it), [**Delete**](#delete-an-enclosure) | Drawing from 3D |
| Detail | **Plate**, **Door** and **Sides** (what the picture shows; the page is not changed), **Gland plate** (draws one on the layout page) | |
| Contents | **Place** (a device still to place), **On panel** (goes to it), **Duplicate**, **Delete**, **Columns** | |

- **Delete** in Contents removes a rail, trunking run, fitted plate or cut-out, and takes a device off the panel: the device stays in the project.
- **Duplicate**, **Place** and **Gland plate** open the layout page, where a click says where it goes. The copy of a device is a new device.
- **Del** and **Ctrl+D** are for the list you clicked last. An enclosure is not duplicated.
- **Right-click** a row for the same. A greyed item says why when the pointer rests on it.

A long list has a page bar, or scrolls ([Long lists](projects.md#the-pages-of-settings)).

## The right panel

With nothing selected on a layout page, **Page properties** shows the enclosure, as Panels ▸ Manage and Calculations ▸ Heat do too:

- **Identity:** **Description** (what the cabinet is for: it is the location's own), its location, the function of its layout page, W × H × D, the
  plate's W × H, **Door** and its W × H, [Plate to door](#depth-does-the-door-shut), and **IP rating** (`IP65`, `IPX4`) from its datasheet. The BOM
  prints the rating with the size unless the part has a description of its own; no check goes by it.
- **Views** ([Sides](#sides)), **Heat** ([Heat of an enclosure](power.md#heat-of-an-enclosure)), **Parts (BOM)** (its one part) and **Page** (the
  page's **Scale**).

Select a thing to see its section. Each edit is one step to undo; a value that does not read is refused under the section.

- **Rail:** Profile, Length, Start X, Y, Axis, **Used** (`412 of 500 mm · 9 devices`) and its part. A rail moved here takes its devices along.
- **Trunking:** Size W × D, Type (Slotted, Closed, Tray, or **Custom** and a name of your own, which the BOM then says; no check goes by a type),
  Fill, Length, Start, Axis, Cut length and its part.
- **The part of a rail or trunking run** also has its [Datasheet and Link](devices.md#datasheet-and-link), its **Stock length** (the length it is sold
  in: the BOM then buys whole pieces and lists the cuts), and **Consumable**, on until you clear it ([Consumables](reports.md#consumables)). The BOM
  counts it in metres or in pieces of its stock length, so it has no Pack size. **Include in BOM** takes it off.
- **Cut-out:** Size, Centre X, Y, Fill and Note.
- **Fitted plate:** Use, Size, Centre X, Y, Note and its part, on the BOM with the other parts until **Consumable** is ticked.
- **Comb busbar:** as any device, with **From**, **To**, **Edge** and its **Length**, which is worked out.
- **On:** what the thing stands on, where its side has a [fitted plate](#fitted-plates).

## Delete an enclosure

**Delete enclosure** asks first, and counts what goes and what stays: `14 devices stay in the project, off the panel.`,
`3 rails, 5 trunking runs and 2 cut-outs go.` Its pages, its link to 3D and the pictures from 3D go too. One undo brings all of it back. While a page
has other drawing on it, it cannot go, and the question says so.

It is in five places:

- in the panel under **Panels ▸ 2D Layout ▸ This panel**, for the page shown;
- **Panels ▸ Manage ▸ Enclosure ▸ Delete**, the Del key and the menu there;
- at the foot of **Identity** in the right panel;
- on the wheel of the outline of any side (or select the outline and press Delete);
- in the Page browser: **Delete** on a panel layout page. Pages of one enclosure can be picked together, not with other pages.

## Views

![The top of a mounting plate: a rail with its devices, each named by its tag, and a trunking run](../images/guides/panel-layout-plate.png)

A page is drawn from the project, so a change to the enclosure, an item or a device's size shows at once.

- **What covers what:** a device covers the rail or trunking it stands on, but not a cut-out's dashes; of two that overlap, the deeper is on top. What
  you draw yourself is over the devices, except a hatch, a fill or an image, which is behind them.
- **Tags** stand on their device where there is a clear place, turned to read from the right where only that fits. Else they stand beside it with a
  **leader line**, spread so that none overlap. A trunking run's size and a rail's name do the same. ECAD places them again when a device moves.

### Pages of rails

Besides its overview an enclosure can have a page of one rail, of several, or of any rectangle of the plate, drawn at 1:2. A device placed on one shows
on the overview too.

1. On the panel's page, open **New page** (**This panel ▸ New page** on the ribbon, or the **+** of the bottom bar). The type and the location are
   those of the panel shown.
2. Under **Shows**, tick the rails; or tick **An area of the plate** and type its corners, across and up from the plate's bottom left. A corner left
   blank is the plate's.
3. Press **Create**. A part that has its page already opens it.

- **One rail:** the rail and its devices, and 15 mm past them, with the terminals of each device that has them ([Terminals as printed](#terminals-as-printed)).
- **Several rails:** the plate's whole width, from halfway to the next rail above to halfway to the next below, so pages of rails 1/2, 3/4 and 5/6
  cover the plate. A trunking run between two pages' rails is whole on both. The band follows its rails; a rectangle stays as it is.
- **Rail names:** each rail is named, `Rail 1` at the top. On the overview it says which page has it (`Rail 1 · detail: page 6`). Checks numbers rails
  and runs the same way: the plate's, then the door's, then the walls', each top to bottom, then left to right.
- **Cable entry:** a page of the plate lists at its left each cable that ends at the enclosure's location: tag, type, gland size and the far end. When
  there is no room the last line counts the rest and names the cable schedule's page. The page of a rail leaves it out until you ask, and one of
  several rails or a rectangle has none.
- A page whose rail is deleted shows the whole side.

## Limits

- ECAD does not route wires, so it does not know which wires lie in a trunking run or how full it is.
- What Checks says about panels is in [Checks: panel](checks/panel.md), and typed commands are in [Commands and scripts](scripts.md#panel-layout).
