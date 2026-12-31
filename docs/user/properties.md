# Properties

Three panels show what is selected and let you change it: **Page properties**, **Device properties** and **Symbol properties**. They
start in the right column of the Draw workspace; drag them elsewhere as any panel ([The panels](panels.md)). Grey text is read from the drawing;
an input box is something you set here. Every edit is one undoable step and goes through the same commands an
agent or a script uses (`setprop`, `pageprops`, `projectprops`).

## Opening it

Click a panel's header; the same closes it. If the panel is turned off, tick it in **View ▸ Panels**. Each header names what the
panel is about (`03 · Control`, `-K01 · Pump contactor`, `coil A1–A2 · 3/D2`); its pin keeps the panel open.
A panel with nothing selected says so in one line, such as `No device selected`.

Every titled section folds to a one-line summary; click its title. With **Auto-collapse** on, opening a
section folds the other sections of the panel; pin a section (the pin at the right of its title) to keep it
open.

## A device

Select a symbol of a device, or pick the device in **Devices ▸ Devices**: **Device** shows what is true of every symbol of
it, with the same sections in both places.

- At the top, always in view: Tag, with a **Fixed** tick that keeps it through a renumbering, Description, Location and
  Function.
- **Parts**: Manufacturer, Manufacturer Part No, the part's own Description and Supplier. **More** has the rest: Supplier Part
  No, [Datasheet and Link](devices.md#datasheet-and-link), Stock length (for a length) and the ticks **Include in BOM** and
  **Consumable** (see [Consumables](reports.md#consumables)). **+ Accessory** adds a part line; with accessories, a click on a
  line's card shows its fields to type in, and **Remove** takes it off (see [reports.md](reports.md#part-lines)). How many are
  bought is not here: it is typed beside the [Parts list](reports.md#how-many-a-device-takes).
- **Rating**: what the device is rated for and what it takes: voltage, current, power and the rest
  ([power.md](power.md)).
- **On the panel** (folded): size, [shape](panel-layout.md#shape), the [terminals along each edge](panel-layout.md#terminals-as-printed),
  mounting, cut-out, a strip's pitch, and its heat.
- **Symbols**: every symbol of the device, each once, and its place (`2-A-5`); click a row to go there. Under them, the contacts
  it offers and the symbol type.
- **Texts shown** (folded): which texts every symbol of it shows.
- **User fields**: the [fields of your own](#user-fields) that have a name (none has one: no section).
- **Notes and attributes** (folded): the device's other values, where it has any.
- **Network connections**, **Images** and **Linked devices**: only for a device that has them. **Add**, under the sections, opens one
  to give the device its first. What it is a part of is under **Linked devices**.
- The checks about the device, each once: in the Check panel in Draw, at the foot of the panel in Devices.

**Symbol** shows this one drawing of it. Its header names the symbol and its points: `coil A1–A2`, `contact 13–14`,
or for anything else the symbol's name (`Power supply L, N, PE, +, -`):

- the symbol and its library update;
- **Placement**: position, rotation and mirror, read from the drawing;
- **Tag and labels**: a tick for each text beside the symbol: the tag, the description, the place of its coil (at a contact), the
  manufacturer, the Manufacturer Part No, the location, the function, the pin labels, and each [user field](#user-fields) your
  project has named. The tick says whether it is drawn here; beside it stands where that comes from, and **Reset** when it is set
  here ([show and hide text](styles.md#show-and-hide-text)). Under the tag are **Tag** or **Full tag**, its **Position** and its
  size as a text style ([styles.md](styles.md)). The position is one box that names where the text is now: `Auto` (the symbol's
  place), one of the eight places around it (`Above right`), or `Moved by hand` after you drag it away from them. Click it to pick
  another place. **Offset from the symbol** is how far the whole block stands off
  ([the texts beside a symbol](styles.md#the-texts-beside-a-symbol)). **Reset to standard** clears what is set here;
- the **Contact table** of a coil, or of another device with contacts drawn or offered (Below, Right, Hidden;
  [references.md](references.md));
- **Connection points**: one row for each point of this symbol, with its label's tick and position, its wire, and what the point
  goes to. A point with several devices on it names them all; click one to go to it. The arrow at the start of a row opens what is
  set on the point: how many wires it **Takes** and whether it is **Not used** ([wires.md](wires.md)) and, on a power supply or a
  transformer, its **Side**: Supply side, Output or Not set ([power.md](power.md)).
  The **Headings** under the rows put words over a group of points, such as **Encoder** over 1 to 5: type the words, choose the
  first and the last point, then **Add**. They are drawn inside the box beside those points, with a line across the group, and
  move with it. Change the words in the heading's row; empty them to take it off;
- the checks about this symbol's connection points.

A tag that another device already has is not simply refused: the field offers **Swap**, **Make it
the same** device, or **Use** the next free tag.

While Place Symbol runs, the card describes the device about to be placed: its next tag, its symbol and what
the click will change.

## A page

Click empty paper (nothing selected). **Page** opens with **This page**, the same on every page, all of it changed there:

- **Number** and **Description**. A number that another page already has is refused under the field.
- **Location**, **Function** and **Sheet**. A page with none of its own shows the project's value, marked `(project)`.
- **Type**: the [page types](pages.md#page-types) this page can be. A page you draw can be any type to draw on; a generated page any type
  for what it shows; a panel layout page **Panel layout** or a type the project added. With only one to choose it is read, not a
  list. A type with **Checks and references** off, such as **Plain**, leaves the devices and wires on the page out of the checks,
  the cross-references and the numbering, so ECAD says so and asks **Are you sure?** first.
- **Folder**: the page goes last in the folder you pick and keeps its number, as when you drag it there in the Page browser.

Each change is one step of undo. Then come groups that start folded, on the pages they apply to:

- **Texts shown**: a tick for each text beside the page's symbols, and Tag or Full tag, on a page you draw. Beside each stands where it comes
  from, and **Reset** when the page sets it.
- **Wires and references** and **Contact tables and PLC**: which of their texts it shows, on a page you draw.
- **Terminal plan**: how a terminal plan is drawn and what it shows, on a terminal plan.
- **Frame**: the frame style, on every page; on a generated page also its title block, with **Edit…** to its page type.

Each default says where its value comes from; **Reset** takes the page's own off again.

A generated page has its own part between these: a cover's blocks with **Edit…** and the generated pages with their switches, or what a
report shows. A panel layout page has its enclosure under them. See [pages.md](pages.md).

## Wires, cables and other objects

A wire or another object fills the Device level with its own fields, and the Symbol level says it has no
symbol. A cable shows the same editor as Wiring ▸ Cables.

- **Wire**: its number and potential, **From** and **To**, the cables it is in, and its net.
- **Cable**: Tag, Description, **Cores** (its own, else read from its cable type, shown faint) and
  **Used / Spare**, with a button to show the cores. See [cables.md](cables.md).
- **Location box**, **device outline**, **reference arrow**, **reference**, **jumper bar**: their own fields; see the guide
  for each.
- Several objects of different kinds: a summary of the selection.

## The project's own values

Project values are not in the panel: they are in **Settings** (**File ▸ Settings**, or the gear in the title bar):

- **Project info** (Draw ▸ Pages ▸ **Project info**, or Settings ▸ **Project info**): Name, Project title, Project number, Drawing number, Customer, Site, Company, Status, the
  functions and locations list, the defaults for new pages, and **Other properties** (free name and
  value pairs), with a picture of the title block. **Save** writes, **Cancel** writes nothing.
- **Topic pages** (Settings ▸ **Sheet and frame**, **Tags and numbering**, **References and contacts**, **Wires and
  cables**, **Revisions** and the rest): the sheet, tags, references, wires and revisions, each with its defaults (see
  [projects.md](projects.md#project-info-and-project-settings)).
- **Revisions** (Release ▸ **Revisions**): see [releases.md](releases.md).

## User fields

Each type of object has five **user fields** for what your company or project needs to say that ECAD has no field for: a
panel row, an asset number, who checked it. Devices, connectors, PLC nodes and slots, terminals, wires, cables,
enclosures, loose BOM items, pages and locations have them. A connector's and a PLC node's or slot's are fields of their own,
not a device's; a channel has none.

- **Names** are set in **Settings ▸ User fields**: five boxes for each type of object, for this project or, at
  **Change at**, for the company's standard. The project's own name wins; a box left blank in the project takes the
  company's, shown faint. Under each box is how many objects are filled in there.
- **Kind**, beside the name, says what the field holds: **Text**, **Number**, or **One of a list** with the values you type,
  a semicolon between them. A number may have a comma or a point. The panel offers a list's values. A value of another kind is
  **kept and pointed out**, under the field and in Settings (`2 do not fit`), never refused: change it when it suits you.
- **Prints** puts the field on paper without picking it anywhere: beside the symbol of a device, a connector or a PLC slot; after
  the name on a location's box; and as a column of the ready-made list of wires, cables, terminals, enclosures and loose items.
  It is off from the start. A list whose columns you have chosen yourself keeps those. A symbol can say otherwise, as for its other
  [texts](styles.md). A page has no tick: its field prints where a [title block](pages.md) has it.
- A field shows once it has a name. It is then in the object's panel, under **User fields**: a device's, cable's,
  wire's, terminal's, location's, enclosure's and loose item's own panel, and the Page level of Properties for a page.
- A value is one line. Leave it blank if there is nothing to say: ECAD never asks for it.
- **Renaming a field** renames it everywhere and keeps every value. **Clearing its name** hides it and keeps the values:
  name it again and they are back.
- **In the lists**: Devices, Wires, Cables, Terminals, PLC, Structure and Panels each have a column for every named field of their type, off until you tick
  it (**Columns** in the ribbon, or right-click a column title); Devices and Cables take typing in it. **Search** finds a value, ticked or not, and
  **Export** has the columns ticked. The BOM and the cable report have theirs under **Columns**
  ([Reports](reports.md)); a [title block](pages.md) can show a page's.
- Two devices made one keep both devices' values; where both have one, the device that stays keeps its own and ECAD says so. Two
  locations merged do the same.

Typed: `fieldrule {"field":"device.user_1","name":"Panel row"}` names a device's first field (`"level":"standard"` for the
company's name, `""` for none), with `connector`, `plc`, `terminal_block`, `wire`, `cable`, `enclosure`, `item`, `page` and
`location` for the other types. `"kind":"number"`, `"kind":"list","choices":["Shop","Site"]` and `"prints":"yes"` say the
rest, and `inherit` gives either back. `fieldrules
{"object":"device"}` lists them, with how many objects have a value in each. A value is set by the field's number or its
name: `setprop {"device":"<id>","key":"user.Panel row","value":"3"}` (or `"cable":"<id>"`, `"wires":["<id>"]`), and `"user":{"1":"3"}` in
`pageprops`, `enclosure`, `bomitem`, `designationedit` and `stripposition` with `"edit":"fields"`.

## Device links

Two devices that belong together can be **linked**: a breaker and the motor it protects, a drive and its brake resistor.
Both show it in Device properties under **Linked devices**, and a click on the other device goes to it. Type a tag in **Link
to** to make a link; the cross on a row takes it off, on both devices. A link is a note for whoever reads the drawing: no
check or report reads it. Deleting a device removes its links in the same step, and undo brings them back. Linking a device
to itself, or the same link twice, is refused.

Typed: `linkdevices {"devices":["-Q01","-M01"]}` (answers the link's ID); `kind` can also be `mechanical_interlock` (a
reversing pair) or `auxiliary_block`. `unlinkdevices {"link":"<id>"}` removes it.

## Typed forms

- `setprop {"device":"<id>","key":"description","value":"Pump contactor"}`; several devices at
  once with `"devices":[…]` (each value is checked as it would be on one device).
- A device's datasheet values are `setprop` keys too: `size` (`45x90x75`, width x height x depth in mm, or `45x90` when the depth is not known; it shows as `—`,
  never invented), `mounting` (`rail`, `plate`, `door`, `wall` or `elsewhere`), `cut_out` (`22.5` for a round hole, `92x92` for a
  rectangle), `behind` (`48`, mm: how far a device in a door or a wall reaches behind it) and, on a terminal strip only, `pitch` (`5.2`). An empty value clears it.
  `shape` (`box`, `round`, `stepped` or `custom`), `nose`, `shoulder` and `blocks` are its [shape](panel-layout.md#shape), and
  `terminals_top`, `terminals_bottom`, `terminals_left` and `terminals_right` are the [terminals as printed](panel-layout.md#terminals-as-printed). The
  [panel layout](panel-layout.md) draws a device's footprint from them. Device properties' **Datasheet values**
  fold edits them.
- Its [power](power.md) values are keys of the same kind: `heat_loss` (`12`, W), `current_drawn`,
  `inrush` and `boost` (`1.1`, A), `derating` (`40C 2.5%/K`), `climate` (what it is of a
  cooler or heater: `fan`, `filter_fan`, `heater`, `air_conditioner`, `heat_exchanger` or `custom`), then the figures of that kind,
  `airflow` (m³/h), `heater_power` and `cooling_power` (W), `cooling_inside` and `cooling_ambient` (°C, the temperatures the cooling power
  is stated at), `cooling_per_kelvin` (W/K) and a custom one's `climate_name`; and `diversity_group` (a group's name). A value out of its range is refused in words.
- `pageprops {"page":"<id>"}` reads a page's properties; add fields to set them.
- `projectprops {}` reads the project's; add fields to set them.

A device's tag, description, manufacturer part number, manufacturer and supplier part number are fields of the
device: a part number or manufacturer is at most 64 characters, a description
at most 256, and a part's own description (on the BOM, a strip part, a cable type or a loose item)
at most 255.

## Limits

- A contact not drawn yet shows as "not used yet", with no button to place it.
