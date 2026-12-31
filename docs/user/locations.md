# Locations and functions

A device's **location** (`+CP1`, `+FIELD`) says where it is; its **function** (`=F1`, `=PUMPS`) says what it is for. These are the IEC 81346 `+` and
`=` aspects. You set both. A box, a page or the project only **proposes** a value: it never changes a device by itself.

| To | Do this |
| --- | --- |
| Say where one device is | [Set a device's location and function](#set-a-devices-location-and-function) |
| Say it for all devices in an area of a page | [Location boxes and function boxes](#location-boxes-and-function-boxes) |
| Add, rename, move or merge locations | [The project's list](#the-projects-list) |
| Put a cabinet in a room, a room on a site | [Levels](#levels) |
| Print the location with the tag, or leave it out | [How a tag shows it](#how-a-tag-shows-it) |
| Frame a drive or a PLC card on a page | [Outline of a device or a PLC card](#outline-of-a-device-or-a-plc-card) |

## Set a device's location and function

1. Select the device.
2. In Device properties type its **Location** (`+CP1`) or **Function** (`=F1`), or open the list with the arrow at the box's right.

- **A new tag** is added to the project's list in the same step, and one undo removes both.
- **A device with none** shows `?`. When the selected symbol is in a box, or on a page with a location, the empty row offers **Use +CP1**.
- **Parts of a device** may have their own: a connector has **Location (socket)** and **Location (plug)**, so each half's BOM row is at its own; a
  device with terminal symbols that are not a strip has **Terminals in**. An unset one shows the device's, faint: `+CP1 (device)`.

### Pick from the list

The same list opens wherever a location or function is picked: on a device, a page, a box, a connector's half and a cable's end.

- Type any part of a tag or a description to narrow it (`cp1`). Each entry has the levels above it in grey: `+EAST+CP1` and `+WEST+CP1` are told
  apart.
- Up and Down move, Enter or a click picks, Esc closes.
- A tag that is not in the list yet is offered as **Add**, with the levels that are missing.

## Location boxes and function boxes

A box marks a place, a purpose or both: an outline with its name. The symbols in it take its location or function
([Proposals](#proposals-and-the-conflict-list)).

1. Press **Location** (**L**) or **Function** in Draw ▸ Home or Annotate.
2. Press at one corner, drag to the other and let go, or click the two corners.
3. In the [card](drawing.md#the-tool-card) pick one of the project's list, or type a new one with its sign (`+CP3`, `=PUMP`) and press Enter. A new
   one can have its **Description** there. **Box for** says which kind it is.
4. Under **Where the name goes** pick a corner, **Inside** or **Outside**, **Horizontal** or **Vertical**.
5. **Enter** makes the box, its name and a new location in one step to undo. **Cancel** makes nothing; Esc goes back to the last corner.

- **Quicker:** type what the box is before you draw it (`+CP1`, `=PUMP`, or `=PUMP+CP1` for both): nothing is asked, and the name goes inside the
  top-left corner.
- **Another outline:** at the first prompt `P` draws one with more corners (click the points, then `C` to close), and `S` takes a closed polyline that
  is there. A box smaller than 10 × 10 mm is refused.
- **What is inside:** a symbol whose own point is, the one it was placed by (for a drawn component its first connection point); on the outline counts
  as inside. Where boxes nest, the innermost wins.
- **Size and place:** drag a corner or a side by its grip. **Move** (**M**) moves the box alone; what is inside stays.
- **Properties** of a box has **Function**, **Location**, **Shows** (its tag, the description or both: `+CP1 - Control panel`), **Name corner**,
  **Name side**, **Name direction**, **Panel temperature (°C)**, **Style**, **Vertices** and **Devices inside**. An unset one shows the project's,
  faint. A box that says neither place nor purpose is labelled `?` and proposes nothing.
- **Panel temperature** is used by the [rating checks](circuits.md); [Heat](power.md#heat-of-an-enclosure) says when the temperature worked out is
  used instead.
- **For the project,** Settings ▸ Text and tags has **Location boxes show** and **Location box styles**: the line is a fine dash-dot (a 1.2 mm dash,
  then a dot, 2 mm in all), dashed (2 mm) or continuous.

### Proposals and the conflict list

A box, a page or the project proposes its location (or function) where you place or move a symbol:

- **A device with none** takes it at once. Undo removes the symbol and the value together.
- **A device that has another** is never changed silently. The [card](drawing.md#the-tool-card) lists it (`-K05  +CP2 → +CP1`) under **Another
  location** or **Another function**, with **Move all**, **Leave all** and a **Move** per row, and its symbols are ringed. For a connector half the
  row also offers **Half**. Esc, the card's **×** or any other edit leaves them.
- **A box drawn round devices that are there,** or a new tag typed in a box's Location row, proposes the same way.
- **A page's own location or function** (its page properties) proposes itself for the unset devices on that page outside every box.

A value you type is **fixed**; one taken from a proposal is not. When a box's value changes later, only devices that took it from a proposal are
offered the new one.

## The project's list

**Devices ▸ Structure** shows two trees side by side, **Locations** and **Functions**: each entry with its description, how many devices have it, how
many pages are in it, and what uses it. The ribbon acts on the list you last clicked in.

- **Add:** **Location** or **Function** on the ribbon opens a line: type the tag, or a whole path, and press Enter.
- **Rename:** click the tag and type a new one (`+CP1` → `+CP10`). Every tag, box label and BOM row follows. A description is typed the same way.
- **Merge into** moves every user to the entry you pick, then removes this one.
- **Remove** takes out the picked entry, only when nothing uses it. With others under it, it asks once and says how many go. **Remove unused** removes
  every entry of that list nothing uses. A location with an [enclosure](panel-layout.md) is in use.
- **Find a location** and **Find a function** narrow each list by tag, description or a named [user field](properties.md#user-fields). **Properties**
  has the picked entry's own.
- **Right-click** an entry for all of this, **Make default** (the project's default, marked `Default`) and **Show devices** (those that have it or one
  under it). What cannot be done now is greyed, with why.

**The counts:** a folded entry counts what is under it apart: `2 + 12` is two at the entry itself and twelve under it. A page is counted in the entry
it names, else in the one it takes: a panel layout page its enclosure's location, any other the project's default. A page that shows a device with the
entry is counted in it too, once. What uses an entry is devices, boxes, pages, planned cable ends and items of the BOM with no device. A location's
enclosure shows its size; click it for its layout page.

### Move an entry

A move takes everything under the entry along and is one step to undo. Entries of one level stand in the order of their tags (`+CP2` before `+CP10`),
so a move says what an entry is under, never its place in a row.

- **Drag** a row onto another to put it under that one, or onto the column titles for the top level. The pointer says where it will go, or why it
  cannot; Esc lets go.
- **Move up a level**, **Move under +ROOM** (the entry just above it) and **Move to…** are in the row's menu.

Where the new place already has that tag, the move is refused: merge the two instead.

### Descriptions in more than one language

A description belongs to the language it is typed in: English, German or French. The drawings, reports, PDF and lists show the one in the project's
[drawing language](pages.md#drawing-language), else the first there is in that order, never nothing.

- **Description**, in a list or in **Properties**, is the drawing language's. While it has none, the one shown stands there, faint in Properties; what
  you type is added beside it, not over it.
- Once there is a description in another language than the one the project prints in, **Properties** has **Other languages**, with a field for each.
- Changing the drawing language moves and translates nothing: each description stays under the language it was typed in.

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

## Levels

A location can be inside another: a cabinet `+CP1` in a room `+ROOM` on a site `+SITE`. A function can too (`=PLANT=PUMPS`). Its **full designation**
is the tags from the top down, `+SITE+ROOM+CP1`. There are at most 8 levels.

- **Type** the full designation in any Location or Function box. Levels that are not there yet are added in the same step.
- **One level alone** (`+CP1`) will do while there is only one with that tag. With two, ECAD asks for the full designation. Two entries can have the
  same tag under different parents, never under the same one.
- **Renaming** an entry changes its own level: everything at it and under it shows the new tag.
- **Moving** one takes everything under it along. A device in a cabinet stays in that cabinet, wherever the cabinet goes.
- **Merging** `+R1` into `+R2` moves every user, and puts what is under `+R1` under `+R2`. Where both have a `+CP1`, those two are merged as well, and
  so on down. An enclosure goes along; the merge is refused when two locations merged both have one. The entry kept takes the descriptions in the
  languages it has none in.
- **On two branches:** a tag that both added is one entry after the merge of the branches ([History](history.md#one-tag-on-both-branches)).

**A location holds what is under it:**

- **Panels:** an [enclosure](panel-layout.md) holds the devices in its location and in those under it, so a device in `+CP1+DOOR` is placed on
  `+CP1`'s panel and counts in its heat. A location under it with an enclosure of its own, `+CP1+JB1`, keeps its own devices.
- **The Device browser**, and the Devices and Terminal strips tables, grouped by location or function, list each one in the one above it, with how
  many devices are in it and under it.
- **A search** for a whole location or function (`+SITE+ROOM`) finds the devices that have it and those under it.
- **The BOM** by location has a block for each location, or one for each room or site: **Roll up to level**
  ([Reports](reports.md#rolled-up-to-a-level)).

## How a tag shows it

A symbol in a box, or on a page, of its own location shows no location: on a page of `+CP1`, everything in `+CP1` reads `-K01`. The same goes for the
function. The box decides where the symbol is in one; else its page does.

Where they differ, the symbol says so on the last line beside it, the location and then the function, each in full: a contact of `-K01` (`=F1+CP1`)
drawn on a page of `=F2` and `+CP2` has `+CP1 =F1` there.

A project can print them in the tag instead, in **Settings ▸ Text and tags**, **Tag at a symbol**:

| Choice | A device in `+SITE+ROOM+CP1`, drawn elsewhere |
| --- | --- |
| The tag alone (new projects) | `-K01`, with `+SITE+ROOM+CP1` on its last line |
| In full | `+SITE+ROOM+CP1-K01`, and no line for it |

Whether the location and the function are printed at all is chosen at **Shown at a symbol** there: where they differ (new projects), always, or never.
Only what is printed changes, never where a device is. Box labels, title blocks, lists, reports and the hover text always give the whole of it.

## Outline of a device or a PLC card

An outline is a frame round what belongs to one device on a page: a drive drawn in pieces, or the channels of a PLC card. It is not a second device:
it adds nothing to the parts list, the contact table or the tag's count, and gives no location to what stands inside it.

1. Select a symbol of the device and press **Outline** in Draw ▸ Annotate. With nothing selected it asks for the device: click a symbol of it, or type
   its tag.
2. Drag the frame as for a box. Its grips and moving it work as a box's do.

- **Device** in Properties shows whose outline it is; type another tag to give it to another device.
- The label shows the tag as a symbol at the frame's first corner would, and moves round the frame as a box's name does. It follows the device's tag;
  the frame is in the project's location box style.
- Make the device part of another, and the outline goes round that one. Delete the device and its outline stays, labelled `?`, with a row in Checks
  ([Outline of a device that is gone](checks/devices.md#outline-of-a-device-that-is-gone)).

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

## Limits

- An outline is not checked against what stands inside it.
- Typed commands are in [Commands and scripts](scripts.md#locations-and-functions).
