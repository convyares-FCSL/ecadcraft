# Panel layout

Give a location an enclosure, then place its devices on the plate and the door. A **panel layout** shows the enclosure: its mounting plate, its door and any other of its [sides](#sides), side by side and to
scale, with the DIN rails, trunking, cut-outs, fitted plates and dimensions drawn on them and each device's footprint
where it sits. One enclosure belongs to one location (`+CP1`), and holds the devices of that location and of the
[locations under it](locations.md#levels) (`+CP1+DOOR`), down to one with an enclosure of its own.

Words used here are in the [glossary](../reference/glossary.md).

## Panels ▸ Manage

The **Manage** tab lists every location and what is in its enclosure, in three panels:

- **Enclosures:** a row for each location, five at a time: its **Location**, its **Description**, the **Function** of its layout page,
  its enclosure's size (`no enclosure` without one) and **IP rating**, how many devices are
  placed and still to place, its rails and the fullest one, its trunking, its **Heat load (%)**
  (its [heat loss](power.md#heat-of-an-enclosure) against its capacity, once its heat transfer is typed) and its layout page. A click
  or a double-click picks the location and leaves you here; its page number opens the page.
- **Detail:** the picked enclosure's plate and door, and each other side with something on it, as they are laid out, with the devices still to place listed
  beside them.
- **Contents:** its rails, trunking, fitted plates, cut-outs and devices: **Item**, **Description** (a device's own, or the
  [note](#labels) of the others), **Kind**, type or size, face, what it is **Mounted on**, length, how full a rail is and what it holds, and its state
  (`Placed`, `To place`, `Placed, no size`). **Search** finds any text in the rows; the buttons beside it, such as **Rails 2** and
  **To place 3**, leave only those rows. It has the room the other two leave; fold **Detail** to see more of it.

A list with more rows than fit has a page bar, or scrolls, as [Long lists](projects.md#project-info-and-project-settings) says for every list.

The ribbon has a group for each of the three, and a button acts on what is picked in its own list:

| Group | In the row | In its panel |
| --- | --- | --- |
| Enclosure | **New location** (typed in Devices ▸ Structure; it is a row here once added), **Enclosure** (gives a location with none an enclosure at the standard's size), **Panel page** (makes its layout page), **Its page** (opens it), [**Delete**](#delete-an-enclosure) | Drawing from 3D |
| Detail | **Plate**, **Door** and **Sides** (what the picture shows, on or off; the page is not changed), **Gland plate** (draws one on the layout page) | |
| Contents | **Place** (a device still to place), **On panel** (goes to it), **Duplicate**, **Delete**, **Columns** | |

- **Del** and **Ctrl+D** are for the list you clicked last. An enclosure is not duplicated.
- **Delete** in Contents removes a rail, a trunking run, a fitted plate or a cut-out, and takes a device off the panel: the device stays in the
  project and is to place again. Each is one step to undo.
- **Duplicate**, **Place** and **Gland plate** open the layout page, where a click says where it goes ([Draw by clicks](#draw-by-clicks)). The copy of a device is a new
  device with a tag of its own.
- **Right-click** a location or a row of Contents for the same, on that row. A greyed item says why when the pointer rests on it.

**Properties** shows the enclosure: its location's description, its location and function, its sizes, its IP rating, its [Heat](power.md#heat-of-an-enclosure) and its part. The function is
that of its layout page, changed in **Page properties**. Rails, trunking and devices are drawn on the layout page.

## What a panel layout page shows

![The top of a mounting plate: a rail with its devices, each named by its tag, and a trunking run](../images/guides/panel-layout-plate.png)

The page is drawn from the project's records on a locked layer. A new page has the plate at the left and the door at the
right, and [Views](#sides) adds the other sides; each has its width, and the outermost ones their height (the plate always has its own, on
its left), and a caption (`Mounting plate 530 × 730`), all inside the frame's drawing area, clear
of the title block. The frame has its grid references round it, as on a drawn page. Rails show their centre
line, trunking its hatch and size (`60×80`, moved along the run clear of any text drafted over it), cut-outs a dashed outline with a centre cross; both can be
[filled otherwise](#fills-of-trunking-and-cut-outs). A device's
footprint is its datasheet size, and it covers what it stands on: a rail or trunking run is not seen behind it, though a
cut-out's dashes are. A trunking run covers the plate behind it alike, with the plate's holes and edges, and has its hatch and size on top. Of two devices that overlap, the deeper one covers the other. What you draw on the page yourself is over the
devices, except a hatch, a fill or an image, which is behind them. No line of the layout runs through a text. A device with no size is drawn dashed at the
standard's placeholder size with `size?`, and while the page shows one a line under the plate's caption (or the first view's) says so
("Dashed, size?: no size yet, drawn 45 × 90. Give the device its size to draw it to scale."). A device in a door or a wall, with a
cut-out, has the cut-out's dashes on it.

A device is named by its **tag**, or by its number on the BOM, or both ([Labels](#labels)); its part number is on the BOM,
not on the panel. A tag stands on its device at the size set for it, never squeezed, on a blank patch: the one nearest
the device's middle where no line of its picture, no centre mark and no other text comes near it, turned to read from the right where only that
fits. A device with no such patch, as a narrow circuit breaker, a push button or a busy front, has its tag beside
it with a **leader line** to its outline. The rule is the same for a device drawn as a rectangle and one with a picture from 3D. Several in a row are
spread above the row (below it, or half each way, where that is nearer), so that none overlap and no leader runs through a
text or a device, except one that the tagged device stands before or behind. A trunking run's size and a rail's
name do the same where there is no room for them at their own place. The page places all of these itself, and again
when a device moves.

The drawing follows the records, so a change to an enclosure, an item or a device's size redraws it at once. A device, a
rail, a trunking run or a cut-out is one thing, box or picture from 3D alike: a click anywhere inside its outline takes all of
it, the one on top where several are. It has no grips: [drag it](#drag-it), or move it with **M**, or
Move in the ribbon or on its wheel; Rotate turns it ([Draw by clicks](#draw-by-clicks)). Mirror, Delete and
Duplicate are refused with the reason. A label is dragged [by its own grip](#labels).

## Sides

An enclosure has twelve sides to draw on: the **mounting plate**; the **door**, the **left side**, the **right side**, the **top** and the
**bottom**, each from the outside and from the inside; and the **back** from the outside. All work alike: rails, trunking, cut-outs, devices,
dimensions and notes go on any of them. The size of a wall follows from the enclosure's width, height and depth, so there is nothing to type.

![Views: a tick for each side the page shows](../images/guides/panel-layout-views.png)

**Choose what a page shows** in **Page properties ▸ Views**: a tick per side, in the groups **Inside** and **Outside**, with what stands on
each (`4 devices`). **Views** on the **2D Layout** or the **3D** tab opens the list. A side with something on it that no page shows says so in the warning
colour (`1 item · on no page`), and so does [Checks](checks/panel.md#side-on-no-page). Clearing a tick takes the view off the page; what is on
it stays on the enclosure. The last tick cannot be cleared.

- **Order.** The views stand in one order, whatever order they were ticked in, as the enclosure opens out: left inside, plate, right inside,
  door inside, left outside, door outside, right outside, back outside. The insides of the top and the bottom are above and below the plate, their
  outsides above and below the door. All have one scale, and their middles are on one level.
- **Scale.** When the views no longer fit, the page steps to the first scale at which they do and says so (`The page is now at 1:10: the
  views do not fit at 1:5.`). Clearing a tick keeps the scale; set it in **Page ▸ Scale**.
- **Seen from in front.** An outside is drawn as seen from outside, an inside as seen from within the enclosure. A position is from the
  bottom-left corner of what you see, so 50 mm from the left on the right side's outside is 50 mm from the right on its inside.
- **Holes show on both sides.** A cut-out, and the hole of a device in a door or a wall, is drawn on the other side too, mirrored, with the tag of
  the device in it: connectors are wired from inside. It is one hole; change it on the side it was drawn on. Nothing else shows through.
- **A device in a wall** has the mounting `wall`, as one in a door has `door`; its cut-out is then the hole it needs.

### Depth: does the door shut?

Tick **From the left** or **From the right** under **Depth**, the last group of Views, to see the cabinet cut open from that side: the plate, the
door and what stands on both, worked out from their sizes. It needs no 3D. The one from the left is the first view on the page, the one from the
right stands after the right inside.

Two lengths make it work, both from a datasheet:

- **Plate to door (mm)** in the enclosure's **Identity**: from the front of the mounting plate to the shut door.
- **Depth behind (mm)** in the **Datasheet values** of a device in a door or a wall: how far it reaches behind, which datasheets call the installation
  depth. Type 0 for a device with nothing behind. The depth in its size is then what stands in front.

Each device is a box of its size, or the steps of its [shape](#shape), on its rail or on its face, and the nearest one covers the rest. One that came [from 3D](panel-3d.md#outlines-from-the-side) has its true
outline instead. Under the view stands **the smallest gap** between the plate's
side and the door's, for you to judge (`Smallest gap 10.5: -G01 to -P01`), or what meets (`-G01 and -P01 meet by 8`). Only those devices have their tag here. The gap is always worked out from the sizes, never from an outline.

What is not known is dashed and marked `depth?`, and the caption names what is missing (`Not checked: no depth for -K04`). The gap is then the
smallest of what is known.

Things that meet are in [Checks](checks/panel.md#things-meet-with-the-door-shut) too, whether a page shows a depth view or not. The view also says when a device in
the door reaches the mounting plate itself. Not worked out: the swing of the door, the room wires need to bend, and clearance for heat.

A click on a device selects it, as on its own side. Nothing is placed or moved in a depth view: do that on the plate or the door and it follows.

### More pages

**New page with these views** makes another layout page of the enclosure with the views ticked now, such as one for the side walls: clear
and tick there what it is to show. The first page stays the overview.

The words are `plate`, `door-outside`, `door-inside`, `left-outside`, `left-inside`, `right-outside`, `right-inside`, `top-outside`,
`top-inside`, `bottom-outside`, `bottom-inside` and `back-outside`, and `depth-left` and `depth-right` for the two depth views. The door's are refused while the enclosure has none. All twelve go to 3D
and come back ([Panel layout in 3D](panel-3d.md#other-sides)).

## Fitted plates

A gland plate, a connector plate or a side mounting plate is a loose part screwed to a side: drawn with its use and size, and one
piece on the BOM once it has a part, as `Gland plate 200 × 100` until you describe it. It is an outline on its side and dashed on the other, with its
name on both (`Gland plate 1`). The opening in the wall behind it is an ordinary cut-out.

- **Draw one:** Layout ▸ Mount ▸ **Fitted plate**. The prompt says what a click draws (`Gland plate 200x100: centre or…`); **Gland**,
  **Connector**, **Mounting** and **Size** change it, and it starts with the last one on this panel.
- **What stands on it.** A rail, a trunking run, a cut-out or a device you draw or place by a click on a plate is on that plate, and the
  prompt says so before the click (`on gland plate 1`). For a cut-out, **Wall** puts it on the wall instead. A device on a rail is where its
  rail is. What only lies over a plate, because either was typed or moved there, is not on it.
- **Change your mind** in **On**, in the right panel of the rail, run, cut-out or device: the side itself or one of its plates. It moves
  nothing. The row is there when the side has a plate.
- **It moves together.** Move a plate, to the other face of its side as well, and all that is on it goes along, in one undo step. A thing
  moved by itself stays on its plate while its middle is over it; moved off, it is on the wall, and the message says so.
- **Delete** a plate and what stood on it stays where it was, on the wall: `2 cut-outs and 1 device stay on the bottom (outside), where
  they were.` **Copy** and **Array on panel** take a plate with its cut-outs.
- **Holes in a plate** are drilled on the bench, so the [drilling drawing](#drilling-drawing) of the side leaves them out and says so. The plate
  has [one of its own](#a-fitted-plate-by-itself).

A fitted plate goes to 3D and comes back as a rail does ([Panel layout in 3D](panel-3d.md#fitted-plates)).

## Drilling drawing

![The drilling drawing of a door: each hole with its size and tag, its place across and up from the corner](../images/guides/panel-layout-drilling.png)

A page of one side can be the drawing somebody drills from. Leave one tick in **Page ▸ Views**, then tick **Dimension the holes** under the
list and choose the corner in **Measured from** (Bottom left, Bottom right, Top left or Top right). The page then shows that side with its holes
alone: the devices, rails, trunking, labels and notes are left out, and the dimensions you drew stay. Clear the tick for the layout again.

- **What is a hole:** each cut-out on the side, and the **Cut-out** of each device in the door or the wall. The holes drawn from the other
  side are there too, mirrored, since a door or a wall is drilled through. A cut-out drawn where its device has the same one is one hole.
- **Where:** the middle of each hole, across and up from the corner, on one line along each edge: 0 at the corner, then every hole's place,
  then the whole width or height. Holes in one row or column share a figure. Figures are in mm, to a hundredth.
- **What:** each hole has its size (`Ø22.5` or `92 × 92`) with the device's tag over it, or the cut-out's note.
- **What is left out:** the holes in a [fitted plate](#fitted-plates), which is drilled by itself. The drawing says so under it, with the
  plate's own page when it has one (`The holes in gland plate 1 (page 7) are not on this drawing`).
- **What is missing:** a device in the door or the wall with no cut-out, and none drawn under it, is named under the drawing
  (`No hole given for -H09`), so a hole is not forgotten.
- **True size:** choose **1:1** in **Page ▸ Scale** and the PDF measures as the side does, printed at 100 %. The side has to fit the sheet at that
  scale: a 600 × 800 door needs a larger sheet than A3 (the page's own **Sheet**).

Holes that ECAD does not hold are not on it, such as the fixing screws of a rail or of a device screwed to the plate: draw each as a cut-out.

### A fitted plate by itself

A gland plate, a connector plate or a side mounting plate has a drilling drawing of its own: the plate with its holes alone, measured from its
own corner, with the same figures, sizes and names as a side's. It is as seen on the side the plate is on, and says which that is.

- **Make it** with **Drilling drawing** on the plate's wheel or in its Properties, or in **Page ▸ Views** of a layout page, where the fitted
  plates of the enclosure are listed. Once there is one, the same places open it: the button shows its page number.
- **Scale:** it starts at 1:1, or at the first scale at which the plate fits the sheet; change it in **Page ▸ Scale**.
- **Corner:** choose it in **Page ▸ Views ▸ Measured from**.
- **More holes:** draw a cut-out on the page and it is on the plate. A place typed there is measured from the plate's bottom left corner.
- **What is missing:** a device on a gland plate or a connector plate with no hole is named under the drawing. One on a side mounting plate is
  not, as it is screwed on.
- **It follows the plate:** a new size or a hole moved shows at once. Delete the plate and its page is deleted with it, with anything drawn on
  the page; the message says so, and one undo brings both back. The page can also be deleted by itself, like any drawn page.

## Dimensions

A dimension selected has its section in the right panel, each row one undo step:

- **From** and **To**: what each end holds on to (the side itself, a rail or a trunking run, a cut-out, a device), with the **Point** of it. The end
  moves with that thing. An end whose thing is deleted says **Gone: pick another**.
- **Direction**: Horizontal or Vertical, the way it measures.
- **Offset**: how far its line stands from the first point, in mm; a minus sign puts it on the other side.
- **Text**: grey while it is the measured length. Type over it (one line, up to 80 characters) and that is printed instead. The section then says it is
  typed over and what it measures, since such a text does not follow the panel. **Use the measured length** brings the length back, as an empty
  Text does.

## Fills of trunking and cut-outs

Select a trunking run or a cut-out, or several, and open **Page properties**. **Fill** has the same choices as for
[a shape drawn on a page](drawing.md#fills-and-what-lies-on-top): **None**, **Solid**, **Lines** at 45 degrees or **Dots**, with a colour and,
for lines and dots, their spacing in mm on the page. A trunking run also has **Hatched**, which is how it is drawn until you choose otherwise.

A filled run lies on the rails and under the devices, and a cut-out's fill under all of them. **Bring to front** puts the run or cut-out in
front of the devices, and its fill then covers them; **Send to back** puts it behind everything but the plate. A run's size, tags, labels
and dimensions are never covered: over a fill each has a blank patch behind it. What you draw on the page yourself keeps its own place.

A fill is the page's own, as its labels are: the same run on another page of the enclosure does not change. A copy or an array is filled as
the first one is. The page, the PDF, a print and a DXF show the same; in black and white a solid fill prints as a grey. The other side of
a wall and the [drilling drawing](#drilling-drawing) show no fills.

## Labels

The **2D Layout** tab's **Labels** group says how things on the page are labelled. Each label looks one of three ways:
**Inline** (in the device), **Leader** (beside it, with a line) or **Balloon** (in a circle, with a line). It prints and
exports as it shows.

- **Tag** and **BOM ref** open a list of the looks, and **Not shown**. With devices picked, the choice is theirs alone; with
  nothing picked, it is the whole page's. **BOM ref** also acts on a picked comb busbar, rail or trunking run.
- **Auto place** labels everything on the page with **Tags**, **BOM refs** or **Tags and BOM refs**, and spreads the
  labels so that none overlaps. Labels you placed or deleted yourself stay as you left them.
- A new panel layout page shows tags. A device added later is labelled as the page is.

**Move one** by dragging its text: click the label, then drag its grip. A label that lies on its device is taken by a second
click: the first takes the device. It keeps that place beside its device, wherever the
device goes. An inline label dragged out of its device gets a line to it. **Delete** takes one label off; **Tag** or **BOM
ref** on its device brings it back. With a device picked, **Properties** ▸ Device ▸ **Labels on this page** shows its two
labels, their looks and its Item on the BOM; **Place automatically** there lets go of one you dragged. Each of these is
one step to undo.

**The BOM ref** is the **Item** number of the row that lists the device on the [BOM page](reports.md#the-parts-list-as-a-report), and
follows it: change a part or how the BOM is grouped and the panel's numbers change with it. With no BOM page yet, it is the
number that page would print. A terminal strip lists all its rows (`10, 11`). A device with no part is on no row: its label
is `?`. One you took off the BOM (**Include in BOM**) has no BOM ref. A comb busbar has a BOM ref as a device does; an enclosure, a rail and a trunking run have one when they have a part, and
keep their name and size.

## Views

The pages of rails and areas are made in the [command window](#command-window).

An enclosure's first panel layout page is its **overview**: whole [sides](#sides), the plate and the door to begin with. It holds the
footprints of every side, also of those it does not show. Each rail can also have a **detail
page**: its face cropped to a window round the rail and the devices on it, 15 mm past them, drawn at 1:2 (change
the page's scale as on any panel layout page). It is titled with
the rail's name (`Panel layout +CP1 Rail 1`). A device placed on a detail page
goes on the overview, which holds the footprints; both pages draw it.

A page can also show **several rails**, as a printed pack puts two rails on each page. It shows the plate's whole width from halfway to the next rail
above and its devices (or the plate's top) to halfway to the next rail and its devices below (or its bottom), so pages of rails 1/2, 3/4 and 5/6
tile the plate; everything mounted in that band prints with them: trunking, cut-outs and devices fixed to the plate.
A trunking run along the rails, between the two rails and the next rails, prints whole, never cut at the halfway line, so the
runs above and below the two rails show on the page, and a run between two pages' rails shows whole on both.
Or any rectangle of the plate. Both are drawn at 1:2,
without the cable-entry list, and asking for the same view again opens its page. A page of rails keeps its top and
bottom rail, not a rectangle, so it follows them: move or lengthen one and its band moves with it. A page of an area
keeps its rectangle.

- **Rail names.** Each rail is named above its left end (`Rail 1`, top to bottom), or, with a device there, at the
  rail's end or under it, else beside it with a leader line. On the overview, a rail with a
  detail page says which (`Rail 1 · detail: page 6`); a rail with none names the first page of several rails or of an
  area that holds it. A rail's detail page names only its own rail; a page of an area names each rail in it.
- **Device fronts.** On a detail page each device on the rail shows its terminals along its top and bottom edges,
  each with its label. On **Auto** they are worked out from the device's symbols: a point above the
  middle of its symbol goes on top, one below at the bottom, and nothing is stored. To have them as they are printed on the
  device, [type them](#terminals-as-printed). A terminal strip's front numbers its positions in strip order
  (1, 2, 3 …) along both edges, however the schematics draw them, while its screws keep apart at the page's scale.
- **Notes.** A rail, trunking run, cut-out or comb busbar can have a note (one line, up to 80 characters): **Note** in the list under 2D Layout ▸ **Annotate**, click the thing and type (**Clear** takes the note away). Every view that shows any of the item prints its note. A cut-out's short note stands by the
  cut-out where nothing is in its way (`M5` beside its hole). Any other stands beside the view, level with the item where it
  can be and wrapped to fit, with a leader line to the item's nearer end: on a page of one side, in the margin nearer the
  item; on a page of several, beside the item's own view, the plate's at its left where there is room. A leader never crosses
  another view or runs through the figures of an overall height, and a note never stands on a text, a dimension, a device or a hole.
  A leader that would run through a device leads to the item's edge level with the note instead.
  A trunking run's note also prints on each page that shows another run of the same size with no note of
  its own, leading to that run, so `ALL TRUNKING 50x75 SLOTTED` prints on every page with trunking. On a page too
  narrow for both columns at full width, each column narrows and its notes wrap to it. Notes come first
  in the left column. A note that would run below the drawing area is not printed, and never without a word:
  the command that set a note answers with every note of the enclosure that a page has no room for (`not_shown`),
  `pageprops` names a page's, and Checks lists each (`panel-note-not-shown`) on its page.
- **Cable entry.** A view of the plate lists, at the foot of the same column, each cable with an end at the
  enclosure's location: its tag, type, gland size and the far end (`-W01  H07RN-F 4G1.5  M20  to +JB1`). The overview
  lists them; a rail's detail page does not until asked. The list keeps to its box beside the view: from the view's foot up to the lowest
  note, else the top of the drawing area, left of the view, so on a rail's detail page it never runs down the rest
  of the page. A list too tall for one column goes on in further columns to the left; when the box is full, its
  last line counts the rest and names the cable schedule's page (`and 12 more: Cable schedule, page 8`).
- **Device detail.** Whether devices with a picture from 3D or a [shape](#shape) are drawn with their lines or as outlines
  ([Panel layout in 3D](panel-3d.md#device-detail)).

Deleting an enclosure deletes its overview and its detail pages. A detail page whose rail is deleted shows its face
whole.

## Datasheet values

A device's footprint comes from its datasheet values, typed in its Properties, among them its [shape](#shape), its size and mounting also in
[the Devices list](devices.md#find-and-list-devices); a command (see [Properties](properties.md#typed-forms)) names them `size` (`45x90x75`, or `45x90` from a front view: the layout needs only the front), `mounting` (`rail`, `plate`, `door`, `wall` or
`elsewhere`, which is not on this enclosure), `cut_out` (`22.5` or `92x92`), `behind` (`48`, on a device in a door or a wall: [how far it reaches behind](#depth-does-the-door-shut)) and, on a terminal strip, `pitch` (a strip whose symbol is changed to
another type loses it). A strip with a pitch is as wide as its positions times the pitch; one that came from 3D takes the width of its model
there, end brackets included, while its positions stay the same, and its numbers stand in the middle of it.

## Add the page

In **New page** ([Pages](pages.md#add-rename-number-and-move-pages)) choose the type **Panel layout**, then the **Location**: the first
with no page yet is filled in. **New location…** (**No locations yet: add
one…** in a project with none) opens **Devices ▸ Structure** with a new location's line ready: type the tag
(`+CP1`) and press Enter, then come back to **New page**. A location box on a drawn page
adds its tag to the list too. **Create** makes the location's panel layout page and opens it: a
location with no enclosure gets one of the standard's sizes, and the page is added at its page type's scale
(`panel`, 1:4), in one transaction (`Added page 301 (Panel layout +CP1, 1:4).`). A location that has
its page shows its number and description there, and **Open page** opens it and records nothing.

A location with an enclosure is in use: it cannot be removed (`+CP1 has an enclosure. Delete it first …`), and **Remove unused** leaves it. Merged into another location, it
takes its enclosure along; the merge is refused when both have one.

## Delete an enclosure

**Delete enclosure** asks first, with what goes and what stays counted: `Delete +CP1's enclosure and its layout page?`, `14 devices
stay in the project, off the panel.`, `3 rails, 5 trunking runs and 2 cut-outs go.` Its link to 3D and the pictures from 3D
go too, and the question says so. **Delete** takes them in one step, and one undo brings all of it back; **Cancel** or Esc changes
nothing. A page with drawing on it besides the layout cannot go: the question says so instead.

Panels then shows no page: open another in the Page browser, or add one with **+** in the bottom bar.

It is in five places:

- in the panel under **Panels ▸ 2D Layout ▸ This panel**, for the page shown;
- **Panels ▸ Manage ▸ Enclosure ▸ Delete**, the Del key and the menu there, for the location picked in the list;
- at the foot of **Identity** in the right panel;
- on the wheel, with a right-click on the outline of any side (the Delete key with the outline selected does the same);
- in the Page browser: **Delete** on a panel layout page asks this too. Pages of one enclosure can be picked together, not with other
  pages.

## Draw by clicks

**Panels ▸ 2D Layout** has:

| Group | In the row | In its panel |
| --- | --- | --- |
| Views | Views | |
| Mount | Rail, Trunking, Cut-out, Fitted plate | Each kind of them: TS35 × 7.5, TS35 × 15, TS15; Slotted, Closed, Tray; Rectangle, Round; [Comb busbar](#comb-busbars) |
| Place | From list, By tag | |
| Labels | Tag, BOM ref, Auto place | |
| Annotate | Dimension, Text | Note, Line, Image, Horizontal, Vertical, and the other drawing and text tools |
| Modify | Move, Copy, Array on panel, Rotate | Mirror X, Mirror Y, Edit, Close up, Mirror in a line, Trim, Extend, Align in a row or a column, Array, Match properties |
| This panel | Drawing from 3D, Other views | In Panels, Delete enclosure |

A kind picked in a panel starts its form with that choice. The
wheel has:

| On | Top | Top right | Right | Bottom right | Bottom | Bottom left | Left | Top left |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| A device | Edit tag (Show tag or Hide tag, Show BOM ref or Hide BOM ref) | Rotate | Go to drawing | Show row | Properties | Remove from panel | Move | Close up |
| A rail or trunking | Edit length | Rotate | – | Show row, in the Parts list | Properties | Delete | Move | Copy |
| A comb busbar | Edit tag | – | Go to drawing | Show row | Properties | Delete, from the panel only | – | – |
| A fitted plate | Edit size | Rotate | Drilling drawing | Show row, in the Parts list | Properties | Delete | Move | Copy |
| A cut-out or dimension | Edit size (a cut-out) | Rotate | – | – | Properties | Delete | Move | Copy (a cut-out) |

**Edit length** and **Edit size** ask in a small box, in millimetres. **Close up** slides the devices on that device's rail together
from the rail's start, with no gaps; it is also in the panel of 2D Layout's **Modify**. Not on the wheel yet: showing the
wires in a trunking.

A click is read on the face under
it, in face millimetres, snapped to the standard's step (5 mm) while Snap is on. The X and Y beside the pointer are
face millimetres too. A typed point (`120,300`) is face millimetres on the plate, or on the door after the keyword
**Door** (**Plate** switches back), or on any side after its own word (`right-outside`); the prompt names it (`<right side (outside)>`).
A point off every view is refused: `That point is on none of the page's views.`
Each form writes one transaction per object, repeats until Enter or Esc, and Esc writes nothing.
On another page the forms refuse to start: `Panel items go on a panel layout page.`

- **Rail:** `Rail TS35 × 7.5: first end (on any view)`, then `Second end, or type a length`: click the
  second end, or type `500` and Enter; the run follows the axis nearer the cursor and the length so far shows
  beside it. **PRofile** changes the profile (`ts35x15`, `ts15`).
- **Trunking:** the same, with **Size** (`60x80`) and **Type** (`slotted`, `closed`, `tray`). It starts with
  the size and type of the last run on this panel.
- **Cut-out:** its centre; **Rectangle** or **Round** asks for its size (`120x120`, or a diameter `22.5`).
- **Fitted plate:** its centre, with its use and size in the prompt ([Fitted plates](#fitted-plates)).
- **Dimension:** click the first point (a face's corner, edge midpoint or centre, an item's end or point, a
  footprint's point; the one the click would take is ringed), the second, then where the dimension line goes.
  Select it to change it in the right panel ([Dimensions](#dimensions)).
  **Horizontal** or **Vertical** sets what it measures.
- **Place a footprint:** `Place -K01 (45 × 90 mm): click on a view.` The outline follows the cursor
  at real size; over a rail a rail device sits on its centre line and butts against the devices already on it
  (the rail is ringed): clicked anywhere along the rail, it closes up against its nearest neighbour, with no gap
  and no overlap; a device that goes through a door or a wall shows its cut-out there. When it would be off the face,
  overlapping or past the rail's end, the outline turns the warning colour and the prompt says why (`Past
  the end of the rail by 12 mm.`); it is still placed. The form goes on with the next device still to place,
  in tag order, until `All devices of +CP1 are on the panel.` (A location with no devices yet says so and how
  to give it some: its devices' Location row, or a location box round their symbols.) **Rotate** turns it 90°, **Next** skips to the
  next device, **Tag** places a device by its tag. A device of another enclosure, or at a location in none, asks
  `Location: -K01 is +CP2. Move it to +CP1? [Move/Leave] <Leave>`; Leave keeps its location.
- **Move:** pick a footprint, run or cut-out (what is selected is taken without asking), a base point and a second point;
  over another view it moves there. The second point can be typed: `3`, Tab, `0`, Enter is 3 mm to the right, and `3,0` is
  the same. Typed values count from the base point in millimetres of the panel, whatever the page's scale, and are not
  snapped. A device moved along its rail stays on it. A rail carries its devices. A move of nothing says `-K01 is already
  there.` and asks again.
  With several selected, all go as far, in one step ([Drag it](#drag-it)).
- **Copy** (2D Layout ▸ Modify): as Move, but the first one stays. A rail, trunking run or cut-out is copied with its sizes, its part, its
  note and its fill, and is one more on the BOM; a rail's copy has no devices on it, a fitted plate's has its cut-outs. A **device** on the panel is the real one, so its copy is a new
  device: the prompt asks first, by name (`Make -K05, a copy of -K04? [Yes/No] <Yes>`). It has the same type and part and the next free tag, and is on
  no schematic page yet, like a device added in the Devices list. A dimension or a comb busbar is not copied: draw another.
- **Array on panel** (2D Layout ▸ Modify; the **Array** lower in that list is for drawn lines and text): pick a rail, trunking run or cut-out, then type how many columns and how many rows, the first one among them,
  and how far it is from one to the next, across and up (minus goes left or down). All of it is one undo step.
- **Rotate**, **Remove from panel** and **Delete:** pick what they act on.

## Drag it

Press on a device, a rail, a trunking run, a cut-out or a fitted plate, drag, and let go where it is to stand. It need not be selected first. This
is Move with the mouse button held, and one step in History. It goes on the grid while **Snap** is on. Object snaps and polar do not pull it, as you hold it
anywhere; use **M** to line up two points.

- **While you hold it** you see the outline of where it will land, and the rail it will be on. The box by the pointer has the distance and the angle, clear of the outline. The panel itself changes when you let go.
- **On its rail** a device slides along, also when your hand drifts a little. Its middle more than half the rail's width away, it leaves the rail.
- **Over another rail** a device that mounts on a rail takes that one, on its centre line. The devices already there stay where they are; **Close up**
  closes the gaps.
- **A rail** brings its devices, and a **fitted plate** all that is on it. Press a rail where no device covers it.
- **Several:** select them with Shift+click or a box, then drag one of them. All go as far, and each takes the rail it comes to. One that is not among
  the selected goes alone. Lines and texts you drew on the page yourself stay.
- **Onto another side** it goes there, as with Move. Several on different sides go to another side one side at a time.
- **Esc** or the right button while you hold it, or letting go off the page, leaves it where it was.
- A click without moving still selects, and Shift with a drag draws a selection box or adds to the selection; it moves nothing. A box starts on an empty part of the
  panel.

What Move refuses is refused here in the same words: a dimension follows what it measures, and a comb busbar its devices. Nothing is moved in a
[depth view](#depth-does-the-door-shut), and a hole is moved on the side it was drawn on.

## Place devices

On a panel layout page the **Device browser** starts with **Not in panel yet**: the enclosure's devices
with no footprint that do not mount elsewhere, in tag order. **No location** follows, with the devices
whose location is unset. Each row shows the tag, the description and the size (`45 × 90`), or `size?` in the
warning colour when the device has none. Click a row to start placing that device; placed, it leaves the group.

- Placing (or moving) a device proposes the enclosure's location: an unset location is set in the same
  transaction (`Placed -K01 on +CP1 plate; -K01 is now in +CP1.`); a location under the enclosure's stays, unasked; about another ECAD
  asks ([Draw by clicks](#draw-by-clicks)).
- Making the enclosure larger than a page of whole sides holds at its scale steps that page down to the first scale at
  which the views, their dimensions and captions fit above the title block, in the same step, and says so
  (`Changed +CP1's enclosure. Its layout page is now at 1:10 so it fits.`). Making it smaller keeps the scale.

The panel rows in [Checks](checks.md) offer these as fixes: **Close up**, **Use 1:5**,
**Move to this panel**, **Show it on the layout page**, **Remove from panel** and **Delete**.

Rails and trunking runs are numbered in Checks as they lie on the enclosure (`Rail 2 on +CP1`): the plate's,
then the door's, then the walls', and on each top to bottom, then left to right.

Nothing is refused for being off a face, over a run or past a rail's end: Checks lists it. What is still on a
door after the door is taken away is listed too (`-S01 is on the door (outside), which +CP1 no longer has`).

## Comb busbars

A comb busbar feeds a row of breakers. It clips into the breakers and is not fixed to the rail. It is the same device in the circuit, where it is a
[busbar](wires.md#busbars), and on the panel: one tag, one size, one part, one row on the BOM. **Comb busbar**, in the list under 2D Layout ▸ **Mount**, lays it across devices on a rail:

1. Pick the comb busbar: those of this enclosure not in the panel yet, and those with no location, are offered. **New** makes the next one (`-WB02`); with
   none to offer it starts with that.
2. Click the rail, or a device on it.
3. Press Enter for **Auto**, or click the first and the last device.

**Auto** lies from the first to the last device on that rail that its runs join, and follows them: join another breaker, and the bar
reaches it. The prompt and Properties say which two devices it finds. Two devices you click stay, whatever the runs do.

- It is drawn on the tops of its devices, or on their bottoms (**Edge** in Properties), with its tag, and moves and stretches with them.
  How far it stands out from the devices is the **H** of its size and how deep it is the **D**; its width is worked out. With no size it is drawn 16 mm high and dashed, and says `size?`.
- On the BOM it is one piece. Counted in metres (**Unit** `m`), it is as long as the devices it lies across, and has no quantity while it is on no panel.
- **One length cut for several places** is a comb busbar, with a tag of its own, in each place. Give each the same part, **Unit** `m` and the **Stock length** it is
  sold in: the BOM then buys as many lengths as the cuts need ([Parts cut from stock](reports.md#parts-cut-from-stock)). In pieces, each tag is one bought.
- One comb busbar lies in one place. Lay it again to move it (**Tag** in the prompt offers those laid already); a second bar is a second tag. When its
  runs also join devices on another rail, [Checks](checks/panel.md#comb-busbar-on-two-rails-counted-on-one) says that the piece there is not counted.
- **Delete** on the panel takes it off the panel, and the device is still to place. Deleting the device takes both.
- When a picked end is not on the rail any more, or Auto finds none of its devices there, it is not drawn, and
  [Checks](checks/panel.md#comb-busbar-not-drawn-a-device-left-its-rail) says so.

## The right panel

With nothing selected on a panel layout page **Page properties** shows the enclosure, as the details beside Panels ▸ Manage do
and in Calculations ▸ Heat: **Identity** (its **Description**, its location, the function of its layout page, W × H × D, the plate's W × H, **Door** (Has a door or No door) and, with a door, its W × H and [Plate to door](#depth-does-the-door-shut), its **IP rating**), **Views** ([the sides the page shows](#sides)), **Heat** ([what is typed of its heat and the temperature inside](power.md#heat-of-an-enclosure)), **Parts (BOM)** (its one part line, typed there: Manufacturer, Manufacturer Part No, Description, Supplier, Supplier Part No and Pack size) and **Page** (the
page's **Scale**).

- **IP rating** is typed from the enclosure's datasheet (`IP65`, `IPX4`). It is printed with the enclosure's size on the BOM
  (`Enclosure 600 × 800 × 250 IP65`) unless its part has a description of its own. No check goes by it.
- **Description** is what the cabinet is for, and is its location's own description: change it here or in Devices ▸ Structure, it is the same text.

Select a rail, trunking run, cut-out or fitted plate to see its section:

- **Rail:** Profile, Length, Start X, Y, Axis, **Used** (`412 of 500 mm · 9 devices`) and its part.
- **Trunking:** Size W × D (one of the standard's sizes; a run's own size not among them shows first), Type (Slotted, Closed, Tray, or **Custom** and a Type name of your own, which the BOM then says: `Trunking 60 × 80 Halogen-free`; no drawing or check goes by a type), [Fill](#fills-of-trunking-and-cut-outs), Length, Start, Axis, Cut length and its part.
- **Comb busbar:** it is a device, so **Device properties** shows it: what every device has, and how it lies here: **From** and **To** (**Auto**, with
  the devices it finds, or two devices on the rail), **Edge**, and its **Length** with how many devices it lies across, worked out and never typed.
- **A run's part:** Manufacturer, Manufacturer Part No, Description, Supplier, Supplier Part No, [Datasheet and Link](devices.md#datasheet-and-link), **Stock length** (the length one piece is
  sold in: the BOM then buys whole pieces and lists the cuts) and the tick **Consumable**, on until it is cleared (see
  [Consumables](reports.md#consumables)). The BOM counts a run in metres or in pieces of its stock length, so it has no Pack size. **Include in BOM**, beside it, takes a run off the BOM.
- **Cut-out:** Size (`120x120` or a diameter `22.5`), Centre X, Y, [Fill](#fills-of-trunking-and-cut-outs) and Note.
- **Fitted plate:** Use (Gland plate, Connector plate or Side mounting plate), Size (`200x100`), Centre X, Y, Note and its part, listed on the
  BOM with the other parts until **Consumable** is ticked.
- **On:** what a rail, a run, a cut-out or a device stands on, where its side has a [fitted plate](#fitted-plates).

Each edit is one step to undo; a
value that does not read is refused under the section (`Start X, Y is a number in mm.`). An emptied part field is cleared, on the BOM too; an empty Description shows what the BOM says instead
(`Enclosure 600 × 800 × 250`).

A device's **Datasheet values** fold in Device properties holds its Size W × H × D (mm) (`45x90x75`, or `45x90` with no depth), Mounting, Cut-out (mm),
on a device in a door or a wall Depth behind (mm), and, on a terminal strip, Pitch (mm). Its rating rows say their units too
(**Rated current (A)**, **Rated power (W)**).

### Shape

Under its size a device has a **Shape**: **Plain box**, **Round**, **Stepped** or **Custom**. The size stays the size: the room on the rail and
butting go by it alone, and with no size there is no shape to choose.

- **Round** is a circle as wide as the size: a pilot light, a button, a socket.
- **Stepped** is for breakers and other modular devices, whose middle stands out. Two figures from the datasheet's drawing: **Raised middle, height**
  (`45` on most breakers) and **Depth at the terminals** (`44`). The middle is as deep as the size.
- **Custom** is 1 to 8 blocks, each its size, where its bottom-left corner is from the device's, and its depth:
  `45x90 at 0,0 depth 44; 45x45 at 0,22.5 depth 68`. It starts as the parts the device had. Where blocks lie over each other the deepest counts, and a
  block that reaches past the size is refused.

Several equal devices picked together take one choice and one typing. The panel shows the outline, and a line at each step where the page draws
[device detail](panel-3d.md#device-detail); the terminals stand along the outline. A [depth view](#depth-does-the-door-shut) shows the steps, and its check goes by them. A
length left blank is no error: while a depth is blank the device is judged as the box its size gives. A device with a [picture from 3D](panel-3d.md)
is drawn with that instead. The BOM and a drilling drawing do not change.

### Terminals as printed

Under the size, a device has a line for each edge of its front: **Terminals, top**, **bottom**, **left** and **right**. Each starts as
Auto: the field shows, faint, what its symbols give. Type the labels as they are printed on the device, from the left, or from the top
on a side edge:

`1/L1 3/L2 5/L3 13NO | A1 - - A2`

- `|` starts the next row inwards, `-` is a gap. A label with a space in it, or one that is only `-`, is typed in quotation marks: `"-"`.
- Rows across from each other, top and bottom or left and right, have their places in line once both are typed, so `- - 6` stands under
  the third label of the top.
- Each edge is by itself: the others stay on Auto. Empty the field and the edge is on Auto again.
- A point you left out is named under the line (`Not placed: 21 22`) and is not on the front. That is no error, and no check asks for it.
- A label the device does not have is named under the line and left as a gap. A line with no label of the device is refused.
- Pick several equal devices and type the line once for all of them.

The order is kept on the connection points, so a label you change in the circuit changes on the front too. A device with a
[picture from 3D](panel-3d.md) prints no labels over it. Where a line has more than 24 places, or a further row reaches past the middle of
the front, that is not drawn at any scale. A terminal strip has none of these fields: its order is that of its positions.

## In 3D

To lay the panel out in a 3D program, export it: see [Panel layout in 3D](panel-3d.md).

## Limits

- ECAD does not route wires, so it does not know which wires lie in a trunking run or how full it is.

## Command window

For a script or an agent, or typed in the [command window](drawing.md#the-command-window).

Positions are face millimetres from the face's bottom-left corner, `[x, y]`; the face is `plate` unless
`face` names another of the [sides](#sides), and the answer names it (`Placed -X11 on +CP1 right side (outside).`). A new item names its enclosure by `location`; a change names the `item` and sets only
the fields it gives. Each command is one transaction. Nothing new goes on a face the enclosure does not have:
with the door taken away, `face: "door-outside"` is refused (`+CP1 has no door.`).

**The enclosure and what is drawn on it**

- `enclosure {"location":"+CP1","room":180}` sets the plate to door and `setprop {"device":"<id>","key":"behind","value":"48"}` a depth behind; `null`
  and an empty value clear them.
- `enclosure {"location":"+CP1","size":"600x800x250"}` makes or changes the enclosure of a location. A new
  one takes the standard's size, a plate the plate margin smaller each side and a door of its width and
  height; `ip_rating` is its degree of protection (`IP65`); `plate`, `door` (`none` takes it away), `manufacturer_part_no`, `manufacturer`, `supplier`,
  `supplier_part_no`, `description` and `pack_size` set its part (an empty one is cleared).
  A plate or door still at its default size follows a new outer size. A plate bigger than the enclosure is
  taken as typed, and Checks says so (`+CP1's mounting plate 700 × 900 is bigger than the enclosure 600 × 800`).
  Its heat conditions are keys of the same command ([power](power.md), "Heat").
- `rail {"location":"+CP1","from":[20,600],"length":500}` draws a DIN rail; `axis` (`horizontal`,
  `vertical`) and `profile` (`ts35x7.5`, `ts35x15`, `ts15`) are optional. `rail {"item":…,"from":[20,560]}` moves a rail with
  everything mounted on it: its devices go by as much, and its comb busbars and the dimensions to them follow, in one
  transaction that one undo takes back. A rail with devices on it is turned with `panelrotate`, which turns them too.
- `trunking {"location":"+CP1","from":[20,500],"length":400,"size":"60x80"}` draws a trunking run; `type`
  (`slotted`, `closed`, `tray`, or `custom:` and a name of your own, `custom:Halogen-free`) is optional. With no
  `size` a new run takes the first of the standard's sizes. A rail and a trunking run take `manufacturer_part_no`, `manufacturer`,
  `supplier`, `supplier_part_no` and `description` for their part.
- `cutout {"location":"+CP1","face":"door-outside","at":[100,700],"size":"22.5","note":"Lamp"}` draws a cut-out by
  its centre: a diameter, or width x height.
- `modifyshapes {"panel_items":["<id>"],"fill":"lines","colour":"grey","spacing":2.5}` fills trunking runs and cut-outs on the page shown,
  or on `page`; `fill` is `usual`, `none`, `solid`, `lines` or `dots`, and `order` is `front` or `back`.
- `fittedplate {"location":"+CP1","face":"bottom-outside","at":[150,100],"size":"200x100","use":"gland"}` draws a fitted plate by its
  centre; `use` is `gland`, `connector` or `mounting`. It takes a `note` and the fields of a part. With `item` it changes one, and a new
  `at` carries what is on it.
- `"plate":"<id>"` on `rail`, `trunking`, `cutout` and `placefootprint` puts the thing on that fitted plate; `null` on the first three takes it
  off. `panelmove {"item":"<id>","by":[0,0],"plate":"<id>"}` does it for anything already there, a device as well.
- `dimension {"location":"+CP1","a":…,"b":…,"offset":15}` measures between two anchors: a face's point
  (`{"face":{"face":"plate","point":"bottom-left"}}`), an item's (`{"item":{"item":"<id>","point":"end"}}`)
  or a footprint's (`{"footprint":{"rep":"<id>","point":"centre"}}`). Points are `start`, `end`, `centre`,
  `left`, `right`, `bottom`, `top` and the corners (`bottom-left`…). Both ends are on the dimension's own face
  of its enclosure: an end on another face, or naming an item that is not there, is refused.
  `dimension {"item":"<id>","offset":25}` changes one, with `a`, `b`, `axis` or `text`.
- `panelbusbar {"device":"-WB1","rail":"<id>"}` lays a [comb busbar](#comb-busbars) on a rail with Auto ends. `{"device":"-WB1","from":"-Q1","to":"-Q3"}`
  lays it from one device to another (by tag or ID; both on the panel, on the same rail). With no `device` it makes a new comb busbar, tagged
  `tag` or the next free one. `edge` is `top` or `bottom` of the devices (their right or left edge on an upright rail).
  `{"item":"<id>", …}` changes how a laid one lies; `"from":null,"to":null` is Auto again.
- `panellabel {"page":"<id>","shows":"bom-ref","look":"balloon"}` sets how a page's labels look: `shows` is `tag` or
  `bom-ref`, `look` is `inline`, `leader`, `balloon` or `none`. `devices` (tags or IDs), `items` (IDs of rails and
  trunking runs) or `"enclosure":true` make it theirs alone, and then `"place":{"by_hand":{"x":12,"y":20}}` puts the label
  that many paper millimetres from the middle of what it labels; `"place":"auto"` lets it go again (for every such label of
  the page when none is named).
- `panelautoplace {"page":"<id>","labels":"both"}` labels everything on the page with `tags`, `bom-refs` or `both`.
- `deletepanelitem {"item":"<id>"}` deletes an item. The footprints on a deleted rail stay where they are, and its
  comb busbars come off the panel; the devices stay.

**Devices**

- `placefootprint {"device":"-K01","at":[100,610]}` places a device's footprint by its centre, on the page of
  the enclosure it is in (or `page`); `face`, `turn` (`0`, `90`, `180`, `270`) and `rail` are optional. A
  device that mounts on a rail goes on the rail under its centre, centred on the rail's line. A device already
  on the panel, or mounted `elsewhere`, is refused.
- `panelmove {"device":"-K01","by":[10,0]}` or `{"item":"<id>","by":[0,-100]}` moves a footprint or an item;
  `face` moves it to that face too. Only `panelmove` changes an item's face: `rail {"item":…,"face":…}`
  is refused, so a rail never leaves its devices behind. Moved along its rail, a footprint stays on it and as far off its
  centre line as it was; moved off it, it lies on the rail then under its centre, if there is one. A rail
  carries the devices on it. A dimension follows what it measures and is not moved. `"devices":["-K02"]` and `"items":["<id>"]` beside either move
  those as far in the same step, each landing as it would by itself; `plate` is for one thing alone.
- `panelrotate {"device":"-K01"}` turns a footprint 90° about its centre; `{"item":"<id>"}` turns a rail or
  trunking run a quarter anticlockwise about its start, a rail with its devices: a vertical rail then runs
  leftwards from its start, so its devices stay on it.
- `panelcopy {"item":"<id>","by":[0,-150]}` copies a rail, trunking run or cut-out, `face` onto that face; `{"device":"-K04","by":[45,0]}` makes a
  new device like it, there, and answers with its tag.
- `panelarray {"item":"<id>","rows":2,"columns":4,"spacing":[60,-80]}` makes rows and columns of one, itself among them: 1 to 100 each way.
- `removefootprint {"device":"-K01"}` takes a device off the panel; its location stays.
- `closeup {"item":"<rail id>"}` butts the devices on a rail: the first against the rail's start, each next
  against the one before it.
- `pageprops {"page":"<id>","scale":"1:5"}` changes a panel layout page's scale. Nothing stored moves: every
  position is in face millimetres, so the page redraws at the new scale. A scale at which the views would run past
  the drawing area is refused, naming the first that fits (`At 1:5 the panel does not fit the page's drawing area;
  1:10 is the first scale at which it does.`).

**Pages**

- `pageprops {"page":"<id>","show":["right-outside"]}` adds views to a page, `hide` takes them off, and `views` gives the whole set.
- `newpage {"location":"+CP1","views":["left-outside","right-outside"]}` makes a page of those views at the first scale at which they fit.
- The words for the sides are `plate`, `door-outside`, `door-inside`, `left-outside`, `left-inside`, `right-outside`, `right-inside`, `top-outside`,
  `top-inside`, `bottom-outside`, `bottom-inside` and `back-outside`, and `depth-left` and `depth-right` for the two depth views. The door's are refused while the enclosure has none.
- `pageprops {"page":"<id>","views":["door-outside"],"holes_from":"bottom-left","scale":"1:2"}` makes a page the drilling drawing of a side
  in one step; `"holes_from":null` ends it.
- `newpage {"location":"+CP1","plate":"<id>"}` makes or opens a fitted plate's own, and `pageprops {"page":"<id>","holes_from":"top-left"}`
  sets the corner.
- `newpage {"location":"+CP1"}` makes or opens the enclosure's page; with `"rail":"<id>"` a rail's detail page, with `"rails":["<id>","<id>"]` a page
  of several, and with `"area":{"lo":{"x":0,"y":100},"hi":{"x":530,"y":400}}` a rectangle of the plate, in millimetres from its
  bottom-left corner (one that runs off the plate is refused).
- `setprop {"device":"<id>","key":"shape","value":"stepped"}` gives a device its shape: `box`, `round`, `stepped` or `custom`. Then `nose` (the height of the
  raised middle) and `shoulder` (the depth at the terminals) of a stepped one, or `blocks` (`"45x90 at 0,0 depth 44; 45x45 at 0,22.5 depth 68"`) of a custom one.
- `setprop {"device":"<id>","key":"terminals_top","value":"1/L1 3/L2 5/L3 | A1 - A2"}` types the terminals along an edge of a device's front;
  `terminals_bottom`, `terminals_left` and `terminals_right` the others, and an empty value is Auto. `"devices":[…]` sets several.
- `panelnote {"item":"<id>","note":"Motor starters and incoming"}` gives a rail, run, cut-out or comb busbar its note; an empty one clears it.
  A cut-out's `note` sets the same note.
- `pageprops {"page":"<id>","cable_entry":"shown"}` (or `"hidden"`) sets page by page whether the cable entries are listed.
- `deleteenclosure {"location":"+CP1"}` deletes the enclosure with everything on it and its pages; the devices and their locations stay.
- A name with nothing after it (`rail`, `trunking`, `cutout`, `fittedplate`, `dimension`, `placefootprint`, `panelmove`, `panelcopy`,
  `panelarray`, `panelrotate`, `removefootprint`, `deletepanelitem`) starts drawing [by clicks](#draw-by-clicks).
