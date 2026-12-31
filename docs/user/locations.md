# Locations and functions

A device's **location** (`+CP1`, `+FIELD`) says where it physically is; its **function** (`=F1`,
`=PUMPS`) says what it is for. These are the IEC 81346 `+` and `=` aspects. Both are stored on the device
and set by you. Boxes, pages and the project only **propose** a value; they never change a device by
themselves.

Words used here are in the [glossary](../reference/glossary.md).

## Set a device's location and function

Select a device. In Device properties, type in **Location** (`+CP1`) or **Function** (`=F1`).
A new tag is added to the project's list in the same step (`New location +CP1 added to the project's
list.`); one undo removes both. The chevron at the box's right opens the project's list (see
[Pick from the list](#pick-from-the-list)). A device with none shows `?`. When the selected symbol sits inside a box,
or on a page with a location, the empty row offers **Use +CP1**.

Parts of a device may have their own location:

- a connector: **Location (socket)** and **Location (plug)**, so each half's BOM row is at its own
  location;
- a device with terminal symbols that are not a strip: **Terminals in**.

An unset part shows the device's value faint, `+CP1 (device)`.

## Pick from the list

The same list opens wherever a location or function is picked: on a device, a page, a box, a connector's half and a
cable's end, and for **Move to…** and **Merge into…** in Devices ▸ Structure.

- The entries stand as in the tree, indented, each with the levels above it in grey: `+EAST+CP1` and `+WEST+CP1` are told
  apart at a glance.
- Type any part of any level, or of a description, to narrow it (`cp1`). An entry found stays with those it is in.
- Up and Down move along the list, Enter picks and Esc closes it. A click picks too.
- Where a value may be typed, a designation that is not in the list yet is offered as **Add**, and adds the levels that
  are missing.

## How a tag shows it

A symbol in a box, or on a page, of its own location shows no location: on a page of `+CP1`, everything in
`+CP1` reads `-K01`. The same goes for the function. The box decides where the symbol is in one; else its page does.

Where they differ, the symbol says so on the last line beside it, the location and then the function: a contact of
`-K01` (`=F1+CP1`) drawn on a page whose function is `=F2` and location `+CP2` has `+CP1 =F1` there. It is the full
designation, `+SITE+ROOM+CP1`.

A project can print them in the tag instead, in Settings ▸ Text and tags, **Tag at a symbol**:

| Choice | A device in `+SITE+ROOM+CP1`, drawn elsewhere |
| --- | --- |
| `tag` (the start value) | `-K01`, with `+SITE+ROOM+CP1` on its last line |
| `full` | `+SITE+ROOM+CP1-K01`, and no line for it |

Typed: `setdefault {"key": "text.tag.form", "value": "full"}`. Whether each is printed at all is a choice of its own:
`text.device_location.show` and `text.function.show`, each `differs` (the start value), `yes` (also where the page or box
says the same) or `no`. Only what is printed changes, never where a device is. Box labels,
title blocks, lists, reports and the card you see over a symbol always give the whole of it.

## Levels

A location can be inside another: a cabinet `+CP1` in a room `+ROOM` on a site `+SITE`. A function can too
(`=PLANT=PUMPS`). Each is an entry with a tag for its own level, and its **full designation** is the tags from the
top down, `+SITE+ROOM+CP1`. That is what is shown everywhere.

- **Type** the full designation in any Location or Function box. Levels that are not there yet are added in the same
  step; one undo takes them away with the value.
- Typing one level alone (`+CP1`) finds the entry with that tag while there is only one. With two, ECAD asks for the
  full designation: `+CP1 is at +R1+CP1 and +R2+CP1. Type the full designation.`
- Two entries can have the same tag under different parents, never under the same one. There are at most 8 levels.
- **Renaming** an entry changes its own level: everything at it and under it shows the new tag.
- **Moving** an entry takes everything under it along. Devices keep the location they have: a device in a cabinet
  stays in that cabinet, wherever the cabinet goes.
- **Merging** `+R1` into `+R2` moves every user, and puts what is under `+R1` under `+R2`. Where both have a `+CP1`,
  those two are merged as well, and so on down; the answer lists every pair. An enclosure goes along with its location;
  the merge is refused when two locations merged both have one. The entry kept takes the descriptions in the languages it
  has none in.
- **On two branches:** a tag that both added is one entry after the merge of the branches
  ([History](history.md#one-tag-on-both-branches)).
- **Removing** an entry with others under it needs you to say so, and is refused while any of them is used.

All of it is done in Devices ▸ Structure (below), or typed (see [Command window](#command-window)).

### A location holds what is under it

- **Panels:** an [enclosure](panel-layout.md) holds the devices in its location and in the locations under it, so a device in
  `+CP1+DOOR` is placed on `+CP1`'s panel and counts in its heat. A location under it with an enclosure of its own,
  `+CP1+JB1`, keeps its own devices.
- **The Device browser**, grouped by location or function, lists each one in the one above it, in the order of the tree, with how many
  devices are in it and under it. Folding one folds what is under it. The Devices and Terminal strips tables, grouped by either, do the
  same.
- **A search** for a whole location or function (`+SITE+ROOM`) finds the devices that have it and those under it. **Show devices** on
  an entry in Structure is that search.
- **The BOM** by location has a block for each location, in the order of the tree, or one for each room or site: **Roll up to level**
  ([Reports](reports.md#rolled-up-to-a-level)).

## The project's list

**Devices ▸ Structure** shows the two trees side by side, **Locations** and **Functions**, each entry followed by
those under it: its tag, description, how many devices have it, how many pages are in it, and what uses it. Hover a tag
for its full designation. Once a location has an enclosure its size is shown too; click it to go to its layout page. A page is counted in the entry it names, else in the one it takes:
a panel layout page its enclosure's location, any other page the project's default; a page that shows a device with the
entry is counted in it too (once). `Default` marks the project's default, which is set in Settings ▸ Project.
The ribbon acts on the list you last clicked in.

- **Location** and **Function** (ribbon ▸ Add) open a line over that list: type the tag, or a whole path, and press Enter.
- Click a tag and type a new one (`+CP1` → `+CP10`): that level changes, and every tag, box label and BOM row follows at
  once. A description is typed the same way.
- An entry with others under it has an arrow: click it to **fold** them away. A folded entry counts what is under it
  apart: `2 + 12` is two at the entry itself and twelve under it. Without a fold, every count is of the entry itself.
- **Merge into** opens the list to pick the entry the picked one goes into (every user moves, then the entry is removed).
- What uses an entry is counted beside it: devices, boxes, pages, planned cable ends and items of the BOM (parts bought with
  no device).
- **Remove** removes the picked entry, only when nothing uses it. With others under it, it asks once over the list, saying
  how many go; while any of them is used it is greyed, with what uses them. **Remove unused** removes every entry of that
  list nothing uses, in one step. An entry above one in use stays.
- A location with an enclosure (see [Panel layout](panel-layout.md)) is in use: it is not removed.
- **Properties** shows the picked entry: its tag and description, a location's enclosure and your own
  [user fields](properties.md#user-fields) for it, and the devices that have it.
- Each list has its own search (**Find a location**, **Find a function**): it keeps the entries whose designation or
  description (or a named user field) holds what you type, with those they are in, folded away or not.
- Right-click an entry, or press the Menu key, for all that can be done with it: the moves below, **Merge into…**,
  **Make default** (the project's default), **Show devices** (Devices, searched for that entry: the devices that
  have it or one under it) and **Remove**. What cannot be done now is greyed, with why.

### Descriptions in more than one language

A description belongs to the language it is typed in: English, German or French, the languages ECAD can draw in. The
drawings, the reports, the PDF, the box labels and the lists show the one in the project's
[drawing language](pages.md#drawing-language), else the first there is in that order, never nothing.

- The **Description** column of a list, and **Description** in **Properties**, are the drawing language's. While it has none,
  the one shown stands there, faint in Properties; what you type is added beside it, not over it.
- Once the project has a description in another language than the one it prints in, **Properties** has **Other languages**,
  folded, with a field for each. A project with one language shows nothing more.
- Changing the drawing language moves and translates nothing: each description stays under the language it was typed in. One
  that has the new language is shown in it at once; the others go on showing the text they have until you type one.

### Move an entry

A move takes everything under the entry along and is one undo step. Entries of one level always stand in the order of
their tags (`+CP2` before `+CP10`), so a move says what an entry is under, never its place in a row.

- **Drag** a row onto another to put it under that one, or onto the column titles for the top level. The pointer says
  where it will go, or why it cannot; Esc lets go of it.
- **Move up a level** and **Move under +ROOM** (the entry just above it) are in the row's menu, and on Alt+Left and
  Alt+Right.
- **Move to…** in the row's menu opens the list to pick where it goes, **Top level** first.

Where the new place already has that tag, the move is refused: merge the two instead.

### Keys

They work on the picked entry while its list has the keyboard (click a row, or Tab to the list).

| Key | Does |
| --- | --- |
| ↑, ↓ | The entry above or below |
| ←, → | Fold or unfold; then to the entry it is in, or the first under it |
| Insert | Add an entry under it |
| Alt+Insert | Add an entry beside it |
| Alt+Left, Alt+Right | Move it up a level, or under the one above it (elsewhere these go back and forward) |
| F2, Enter | Type its tag or description |
| Del | Remove it |
| Menu, Shift+F10 | Its menu: arrows and Enter pick from it |

## Location boxes and function boxes

One box marks a place, a purpose or both: an outline labelled with a location (`+…`), a function (`=…`) or the two
together. **Properties** says which it is. It is drawn in the box's location style: by default a fine dash-dot (a 1.2 mm dash, then a dot, 2 mm in all), which
reads as dash-dot even round a small assembly box on the printed page. The style's line type can be dashdot, dashed (a
fine 2 mm dash) or continuous (Settings ▸ Text and tags ▸ **Location box styles**, or `setstyle {"catalogue": "location", "id": "box",
"fields": {"line_type": "dashed"}}`); wire types draw the same patterns. Boxes are drawing aids, not devices. Where boxes
nest, the innermost wins.

A box's label shows the tag, the description from the project's list, or both (`+CP1 - Control panel`, as built in).
**Location boxes show** in Settings ▸ Text and tags sets it for the project, and **Shows** in Properties for one
box. An entry with no description shows its tag.

Draw one with **Location** or **Function** (Draw ▸ Home or Annotate; **L** for Location): press at one corner, drag to the
other and let go, or click the two corners. The [tool card](drawing.md#the-tool-card) then asks what the box is:

1. **Box for**: **Location** or **Function**.
2. Click one in the project's list, or type a new one with its sign (`+CP3`, `=PUMP`) in the field above it and press
   Enter. A new one can be given its **Description** there. It is added to the project's list with the box.
3. **Where the name goes**: one of the four corners, **Inside** or **Outside** the box, **Horizontal** or **Vertical**. The
   page shows the name there at once.
4. **Enter** makes the box, its name and a new location or function in one step of undo. **Cancel** makes nothing. Esc goes back
   to the last corner, to draw the box otherwise.

The next box starts with the name in the same place; what the box is for is asked each time. You can also type the location or function over
the page and press Enter: that makes the box straight away. Typed without a sign, it is of the kind chosen in **Box for**.
The box stays selected.

A box can have a location and a function together: type both (`=PUMP+CP1`), or give the other one in Properties. An agent can
draw a box that says neither: it is labelled `?` and proposes nothing until Properties gives it one.

**Move the name later.** **Name corner**, **Name side** and **Name direction** in Properties are the same choices for a box
that is there. A typed command can also put the name in the middle of a side:
`textplace {"representation":"<box>","kind":"box_label","anchor":"e","rotation":90}`, with `"outside":true` for outside the
box; `"reset":true` puts it back inside the top-left corner (with `"rotation":0`, upright).

At the first prompt you can also type what the box is before drawing it (`+CP1`, `=PUMP`, or `=PUMP+CP1`): nothing is asked
then, and the name goes inside the top-left corner. `P` switches to a polyline outline (click the points, then `C` to close)
and `S` takes an existing closed polyline. A box smaller than 10 × 10 mm is refused and the prompt stays open.

**Size and place.** A selected box has a grip at each corner and in the middle of each side. Drag a corner and its two
sides follow; drag a side and it moves alone; the box stays a rectangle. **Move** (**M**) moves the box alone: what
is inside stays where it is unless you pick it too.

**What is inside.** A symbol is inside a box when its own point is: the point it was placed by, or for a drawn component
its first connection point. A point on the outline counts as inside. So a symbol lying across the edge belongs to the box
that holds that point, however much of it sticks out.

Selecting a box's outline or label shows its section in Device properties: **Function**, **Location**,
**Shows**, the three choices of where the name goes, **Panel temperature (°C)** (used by the [rating checks](circuits.md); [Heat](power.md#heat-of-an-enclosure) says
when the temperature worked out is used instead), **Style**, **Vertices** and
**Devices inside**. An unset Shows, panel temperature or style shows the project's, faint. Box styles are in
Settings ▸ Text and tags ▸ **Location box styles**.

## Outline of a device or a PLC card

An outline is a frame round what belongs to one device on a page: a drive drawn in pieces, or the channels of a PLC card.
It carries the device's tag. It is the same device's frame, not a second device: it adds nothing to the parts list, the
contact table or the tag's count, and it gives no location to what stands inside it.

Select a symbol of the device, then **Outline** in Draw ▸ Annotate, and drag the frame as for a box.
With nothing selected it first asks for the device: click a symbol of it, or type its tag. You choose the device; ECAD
does not work it out from what stands inside. Its grips and moving it work as a box's do.

**Device** in Properties shows whose outline it is; type another tag there to give it to another device. The label shows
the tag as a symbol at the frame's first corner would (`-A01` where the page or a box already says `+CP1`), and it moves
round the frame as a box's label does. The frame is drawn in the project's location box style. Change the
device's tag and the label follows. Make the device part of another, and the outline goes round that one. Delete the
device and its outline stays, labelled `?`, with a row in Checks
([Outline of a device that is gone](checks/devices.md#outline-of-a-device-that-is-gone)).

## Proposals and the conflict list

A box, a page or the project proposes its location (or function) where you place or move a symbol:

- A device with no value takes the proposal at once. Undo removes the symbol and the value together.
- A device that already has another value is never changed silently. It is listed in the [tool card](drawing.md#the-tool-card)
  (`-K05  +CP2 → +CP1`), under **Another location** or **Another function**, with **Move all**, **Leave all** and a **Move** per row;
  its symbols are ringed.
  For a connector half the row also offers **Half**, which sets only that half. Leave is the default:
  Esc, the card's **×** or any other edit leaves them.
- Drawing a box round existing devices, or typing a new tag in a box's Location row, proposes the same
  way.
- A page's own location or function (its page properties) proposes itself for the unset devices on that
  page outside every box.

A value you type is **fixed**; a value taken from a proposal is not. When a box's value changes later,
only devices that took it from a proposal are offered the new one.

## Checks

| Check | Means |
| --- | --- |
| Location used by none of its symbols | `-K01 is +CP2, but none of its symbols is in +CP2`; offers **Use it** when they share one. A footprint on +CP2's panel layout page is in +CP2 |
| Function used by none of its symbols | The same for a function |
| Symbol tied to multiple locations (or functions) | Error: one symbol sits where two values apply |
| Function or location no longer in the list | A device, a box, a page, a cable's end, an enclosure, a loose part or the project names an entry the list no longer has |
| Devices without a location / without a function | Counts |
| Location box outline crosses itself | The outline is not a simple shape |
| Location boxes overlap without nesting | Two boxes overlap partly |
| Location box inside a box of another branch | A box of `+R2+CP4` is drawn inside one of `+R1`, which is not above it: the cabinet is listed in another room than it is drawn in. Move the location, or draw the box where it belongs. One row a box; nothing is said of locations that have none above or under them, such as a `+FIELD` box in a `+CP1` box |

## Command window

```
setlocation {"device": "<device id>", "value": "+CP1"}
setlocation {"device": "-X10.P", "value": "+FIELD"}
setfunction {"device": "<device id>", "value": "=F1"}
locationbox {"location": "+JB2", "corners": [[110, 60], [150, 90]]}
locationbox {"location": "+CP3", "description": "Pump yard", "label": {"anchor": "ne", "outside": true, "rotation": 90}, "corners": [[20, 40], [90, 90]]}
locationbox {"function": "=F1", "points": [[x, y], ...]}
setprop {"aids": ["<aid>"], "key": "location", "value": "+CP2"}
setprop {"aids": ["<aid>"], "key": "shows", "value": "description"}
setprop {"aids": ["<aid>"], "key": "name_corner", "value": "bottom right"}
setprop {"aids": ["<aid>"], "key": "name_side", "value": "outside"}
setprop {"aids": ["<aid>"], "key": "name_direction", "value": "vertical"}
setdefault {"key": "tags.box_shows", "value": "tag"}
deviceoutline {"tag": "-A01", "corners": [[60, 40], [180, 160]]}
setprop {"aids": ["<aid>"], "key": "device", "value": "-A02"}
setprop {"aids": ["<aid>"], "key": "panel_temperature", "value": "45"}
pageprops {"location": "+FIELD"}
conflicts {}
conflicts {"answer": "move"}
designations {}
designations {"aspect": "location", "under": "+SITE", "search": "CP"}
designationadd {"aspect": "location", "tag": "+SITE+ROOM+CP1"}
designationadd {"aspect": "location", "tag": "+CP2", "parent": "+SITE+ROOM"}
designationedit {"aspect": "location", "tag": "+CP1", "to": "+CP10"}
designationedit {"aspect": "location", "tag": "+CP1", "description": "Pumpenrahmen", "language": "german"}
designationedit {"aspect": "location", "tag": "+CP1", "user": {"1": "Room 3"}}
designationmove {"aspect": "location", "from": "+SITE+ROOM+CP2", "parent": "+HALL"}
designationmove {"aspect": "location", "from": "+HALL+CP2", "parent": null}
designationmerge {"aspect": "location", "from": "+R1", "into": "+R2"}
designationremove {"aspect": "location", "tag": "+R1", "children": true}
```

`locationbox` takes a `location`, a `function`, both or neither. `description` is for a new one of them, and `label` says where
the name goes: `anchor` (`nw`, `ne`, `sw`, `se`, or `n`, `e`, `s`, `w` for the middle of a side), `outside` and `rotation` (0 or
90). It also takes `item` (a closed polyline to take the outline from), `page` and `proposal` (`propose`, the default, `move` or `keep`). `deviceoutline` takes the device by
`tag` or `device` (its id), and `corners`, `points` or `item`. `place`, `pageprops` and `projectprops` take
`location` and `function` too. JSON calls never prompt: `conflicts {}` lists what waits.

## Limits

- An outline is not checked against what stands inside it.
