# Side views of a cabinet

A panel layout page shows any side of a cabinet, outside and inside, and the cabinet cut open from the side, which tells whether the shut door
clears what stands behind it.

**Built**, and tried by hand with a real cabinet; the work is PAN-33 on the [roadmap](../roadmap.md). The twelve faces and the views of them, by hand, are
built ([Panel layout](../user/panel-layout.md#sides)). So are fitted plates, by hand ([Fitted plates](../user/panel-layout.md#fitted-plates)), and the
depth views with their check, from sizes ([Depth](../user/panel-layout.md#depth-does-the-door-shut)). Walls and fitted plates go
to 3D and come back ([Panel layout in 3D](../user/panel-3d.md#other-sides)), and the depth views draw a device with its outline from 3D
([Outlines from the side](../user/panel-3d.md#outlines-from-the-side)). The plugin sends walls and outlines from version 0.2.16 on.

![An A3 layout page with a depth view, the plate, the door and the right side, the list that chooses them, and the depth view from sizes and from 3D](../images/panel-side-views.png)

## What holds

1. **A cabinet has twelve faces.** The plate; the door, the left, the right, the top and the bottom, each outside and inside; the back, outside only, since
   the plate stands in front of its inside. All work alike: rails, trunking, cut-outs, devices, dimensions and notes.
2. **There are two depth views**, from the left and from the right: the cabinet cut open, with the plate, the door and what stands on both. They are drawn
   from the other views. A click selects a device there; nothing is placed or moved in one.
3. **A page shows the views ticked for it, in one fixed order**, as the cabinet opens out, all at one scale and one level. A view is not dragged and has no
   scale of its own: that is what makes the views read together.
4. **A new page starts with the plate and the door.** A wall with something on it does not join a page by itself, as that could change the scale of a page
   somebody arranged. Checks names it, with a button that adds it.
5. **Whether the door clears comes from sizes and places**, never from a picture, so a project with no 3D gets the same answer.
6. **Checks says when things meet**, not when a gap is small. The depth view prints the smallest gap for the engineer to judge.

## On the page

- **Order**, left to right: depth from the left, left inside, **plate**, right inside, depth from the right, door inside, left outside, **door outside**,
  right outside, back outside. Top and bottom go above and below: the insides at the plate, the outsides at the door. A terminal 1200 mm up is at the same
  height in every view.
- **Choosing.** Properties ▸ Page ▸ **Views** is a list of ticks, each with what stands there (`4 devices`). **Views** in the 2D Layout ribbon opens the
  same list. **New page with these views** makes a second page, such as one for the side walls.
- **Scale.** When a tick no longer fits, the page steps to the next scale that does and says so, as when an enclosure grows. A 600 × 600 × 210 cabinet
  has a depth view, plate, door and one side on A3 at 1:5, without the column for notes and cable entry; a 2100 high one needs 1:10.
- **Dimensions.** Each view has its width, and the outermost ones their height. A depth view has the overall depth and the room from plate to door.
- **Seen from in front.** An outside is seen from outside, an inside from within the cabinet. A position is from the bottom-left corner of what one sees; on
  a wall that is the enclosure's outer corner.
- **Holes show on both sides.** A hole is stored once, on the side it was drawn from, and drawn mirrored on the other with the tag of the device in it,
  because connectors are wired from inside. Nothing else shows through a wall.
- **In a depth view the nearest thing covers the rest**, with no hidden lines. What is wholly covered has no tag.

## By hand, with no 3D

A rail, a cut-out or a device is clicked onto any view, or its face is given in the command (`"face":"right-outside"`). Wall sizes follow from the
enclosure's width, height and depth. Three things are new, all optional:

- **Plate to door (mm)**, on the enclosure: the room inside, from its datasheet. While it is blank a depth view draws the plate at the back, dashed, and says so.
- **Depth behind (mm)**, on a device that goes through a door or a wall. Its datasheet gives this as the installation depth. 0 is a device with nothing behind.
- **A fitted plate** on a wall: a gland plate, a connector plate or a side mounting plate. It is one kind of item with its use, size and part, so it is on the
  BOM. The opening behind it is an ordinary cut-out in the wall.

Without a picture, a device in a depth view is a box: its height by its depth, standing on its rail. One with no depth is dashed and marked `depth?`.

## What each thing is

```text
Face            plate | door-outside | door-inside | left-outside | left-inside | right-… | top-… | bottom-… | back-outside
View          = Face(Face) | Depth(Left | Right)

PanelView     { shows, cable_entry, device_detail, holes_from }                 in place of faces and crop
  shows       = Whole { views: set of View, overview: bool } | Part { face, crop }

PanelItemKind + FittedPlate { use: gland | connector | mounting, at, size, part }
PanelItem     + plate: the fitted plate a rail, trunking run or cut-out is on
PanelPlacement+ plate: the fitted plate the device is on, beside rail
Enclosure     + room                                                            EnclosureIn3d + room
Datasheet     + behind                                                          Mounting      + wall
ShapeIn3d     + from_left: Picture { view, fits }
```

- **Inside or outside is part of the face's own word.** Nothing is worked out from a position or a name. Each name says its side, so a second door can later
  have faces of its own, and no name here has to change.
- **One page record.** `Whole` is any number of views, uncropped. One such page of each enclosure is the `overview`: it holds the footprints of every face, also
  of those it does not show. That is a setting of the page, not worked out from which views are ticked. A cropped page is never the overview.
- **What stands on a fitted plate names it**, as a device names its rail, so moving the plate takes it along. A device on a rail names the rail alone, and the
  rail names the plate; a device never names both. The opening in the wall names no plate and stays where it is.
- **Depth and depth behind.** A device's depth is what stands in front of the face it is on, and `behind` what goes through. On the plate all of it is in front.
- **`elsewhere`** means not on this enclosure at all: walls and roof are `wall`.
- **Not stored:** wall sizes, the other side of a hole, gaps and clashes.

## The picture from the side

It is one outline of the part as it stands, seen from the cabinet's left. The view from the right is its mirror image, so one is enough. It has no inner
lines, which would be wrong when mirrored; an outline shows how far a device stands out, and that is what the view is for.

- **It has its own `fits`**, the device's whole depth by its height as it stands, so a changed depth does not put the picture from the front out of date.
- It is an asset named by its content, like the one from the front, so equal parts share one. When ECAD's size or turn is another than the one it was made for,
  the box stands in. A device with no depth in ECAD has no picture from the side.
- **Size**, worked out on made-up records of 500 devices of 60 kinds, compressed: 21 KB for the outlines and 2 KB for naming them. When one device moves, the
  step writes that device and the enclosure as before, 2.2 KB instead of 2.0 before compression, and no outline again.

## Clashes

Every device, rail and trunking run is a box in the cabinet, with the plate and the door centred on its front as in the
[panel exchange file](../reference/panel-exchange.md). A device on a rail starts at the rail's front. Two boxes on different faces that meet by more than
1 mm are a clash, and so is a box that reaches through the shut door. One rule covers the door, what stands behind it and the inner walls.

| Check | Says | Level |
| --- | --- | --- |
| `depth-clash` | `-G01 on the plate and -P01 in the door meet by 8 mm with the door shut` | Warning |
| `face-not-shown` | A face with something on it that no page shows. Its button adds the view | Warning |

- **A blank gives no result and no row.** With no room typed nothing on the plate is judged against the door or a wall, and a device with a blank depth, or one
  in a door or wall with a blank depth behind, is not judged. The depth view says `not checked` and what is missing, never that the door clears.
- Both can be turned off, and a row ignored, like any other, and each has its Help topic.
- **Not judged:** the swing of the door, room for wires to bend, and clearance for heat.

## With 3D

Both exchange files get a new version, once.

| File | New |
| --- | --- |
| To 3D ([panel exchange](../reference/panel-exchange.md)) | The twelve faces, `room`, `behind`, fitted plates with their ids, and which plate a thing is on |
| From 3D ([panel drawing](../reference/panel-drawing.md)) | The twelve faces for devices, runs and cut-outs; fitted plates; the measured `room`; the outline from the left of each device on the plate and the door |

What the plugin does:

- **Takes the face from the location the person sees and sets.** Each device, rail component and trunking component has one in the plugin's list. A device starts at
  the face ECAD has it on, and an export writes the location as the face and measures nothing to find it. With walls the locations are the twelve faces, so inside or
  outside of a wall is chosen, never worked out.
- **Auto locate proposes, when pressed**, and leaves what was set by hand. What stands more than 1 mm out of a wall's outer face is outside. What is wholly within, at most
  20 mm from the wall, is inside. When a part fits both, the face ECAD has it on decides.
- **Front rule.** `front` is how far the foremost point stands from the face, towards whoever looks at it. Of a part on an outside only what stands out of the
  wall is drawn and the rest is cut off, as on the door.
- **Draws one outline from the left** for each different part, and keeps it until the shape changes.
- **Rails and trunking on walls** are assigned as those on the plate are, in a component for each face, whose location says which. A fitted plate is assigned from the
  list, as the door is.

What an update from 3D holds to:

- **It never ticks a view.** What it puts on a side that no page shows is named by the check for that.
- **Fitted plates are compared, asked about and moved as rails are**, and take along what stands on them. Which plate a thing is on stays ECAD's: 3D does not say.
- **It splits a through device's depth.** 3D gives the whole depth, and `front` says how much of it is before the door. The two parts are compared with the
  depth and the depth behind; taken whole, an accepted size would stand the device out of the door by all of its depth. An export adds the two up again.
- **Size and depth behind are one question.** Answered apart, the whole depth of the datasheet could stay in front while 3D's part behind the door is added to it, and
  the device would count twice. As in 3D is preset when ECAD has the whole depth and no depth behind, as that is the same device, not split; also when all that
  differs is blank in ECAD, or changed in 3D alone. Else As in ECAD is: a blank depth behind then stays blank, and the depth view says it is not checked.
- **The parts follow the face the device ends on.** One taken to the plate has no depth behind any more. One that ECAD keeps in the door while 3D has it on the plate,
  or the other way round, takes the whole depth: ECAD's two parts stay when they add up to it, else it is not split.

## Left out

- A view from above: the plate and the smallest gap already say what is needed.
- The enclosure's own ribs, frame and feet: a wall is a rectangle.
- A second door: an enclosure has one.
- Cabinets bolted together (PAN-34).
