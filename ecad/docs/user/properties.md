# The Properties panel

The **Properties** card shows what is selected and lets you change it. It starts in the right column of the
Draw workspace; drag it elsewhere as any panel ([The panels](panels.md)). Grey text is read from the drawing;
an input box is something you set here. Every edit is one undoable step and goes through the same commands an
agent or a script uses (`setprop`, `pageprops`, `projectprops`).

## Opening it

Click the card's header, use View ▸ Panels ▸ Properties, or press `]`; the same closes it. The card holds three
levels, top to bottom: **Page**, **Device** and **Symbol**. Each level's band names what it is about
(`03 · Control`, `-K01 · Pump contactor`, `coil A1–A2 · 3/C1`) and folds with a click; its pin keeps it open.
A level with nothing selected says so in one line, such as `No device selected`.

Every titled section folds to a one-line summary; click its title. With **Auto-collapse** on, opening a
section folds the other sections of the card; pin a section (the pin at the right of its title) to keep it
open.

## A device

Select a symbol of a device. **Page** folds to one line, and **Device** shows what is true of every symbol of
the device:

- **Identity**: Tag, Function, Location, Description, the symbol type and its tag prefix;
- **Parts**: Manufacturer, Manufacturer Part No, **Qty** (how many of its main part the device takes: `2`, or `2.5 m` for a
  length), Supplier, Supplier Part No, Pack size, Stock length (for a length) and the ticks **Include in BOM** and **Consumable** (see
  [Consumables](reports.md#consumables)). **+ Accessory** adds a part line; with accessories, a click on a
  line's card shows its fields to type in, and **Remove** takes it off (see [reports.md](reports.md#part-lines));
- **Rating and datasheet** (folded): size, mounting, cut-out, a strip's pitch and the power values;
- **Notes and attributes** (folded): the device's other values, such as its user fields;
- **Connections**: how many of its connection points are wired, and **On the symbol**, which goes to the
  Symbol level's list;
- **Symbols**: every symbol of the device and its place (`2-A-5`); click a row to go there. Under it, the
  contacts it offers and, folded, which texts every symbol shows;
- the checks about the device, each once, under **Checks on -K01** (or `No checks on -K01`),
- and a **Row** button that opens the device's row in **Project ▸ Devices**.

**Symbol** shows this one drawing of it. Its header names the symbol and its points: `coil A1–A2`, `contact 13–14`,
or for anything else the symbol's name (`Power supply L, N, PE, +, -`):

- the symbol and its library update;
- **Placement**: position, rotation and mirror, read from the drawing;
- **Texts**: for each text (the tag, the pin labels, the description, the Manufacturer Part No) its **On** box, its
  **Position** and its size as a text style ([styles.md](styles.md)). The position is one box that names
  where the text is now: `Auto` (the symbol's place), one of the eight places around it (`Above right`), or
  `Moved by hand` after you drag it away from them. Click it to pick another place. Under the pin labels,
  each labelled point has its own On box and Position. **Reset to standard** clears what is set here;
- **Connections**: each connection point of this symbol, its wire and what else is on that wire;
- **Connection points** (folded): how many wires each point **Takes** ([wires.md](wires.md)) and, on a power supply or a
  transformer, its **Side**: Supply side, Output or Not set ([power.md](power.md));
- the **Contact table** of a coil, or of another device with contacts drawn or offered (Below, Right, Hidden;
  [references.md](references.md));
- **Line and colour** (folded), from the symbol;
- the checks about this symbol's connection points.

A tag that another device already has is not simply refused: the field offers **Swap**, **Make it
the same** device, or **Use** the next free tag.

While Place Symbol runs, the card describes the device about to be placed: its next tag, its symbol and what
the click will change.

## A page

Click empty paper (nothing selected). **Page** opens with the page's properties: **Number**, **Title**,
**Folder** (read only), **Function**, **Location** and **Sheet**. A page with no function, location or sheet of
its own shows the project's value, marked `(project)`. A page number that another page already has is refused
under the field. **Defaults on this page** (folded) lists the defaults that apply to it, then come the checks
about the page.

On a generated page the Page level shows the page's blocks with **Edit…** (on a cover), the generated pages with
their toggles, and the **Sheet** read from the page's type. See [pages.md](pages.md).

## Wires, cables and other objects

A wire or another object fills the Device level with its own fields, and the Symbol level says it has no
symbol. A cable shows the same editor as Wiring ▸ Cables.

- **Wire**: its number and potential, **From** and **To**, the cables it is in, and its net.
- **Cable**: Tag, Description, **Cores** (its own, else read from its cable type, shown faint) and
  **Used / Spare**, with a button to show the cores. See [cables.md](cables.md).
- **Location box**, **continuation**, **reference**, **jumper bar**: their own fields; see the guide
  for each.
- Several objects of different kinds: a summary of the selection.

## The project's own values

Project values are not in the panel: they are in **Settings** (project menu, the project name at the
top left):

- **Project info** (Settings ▸ **Project info**): Name, Title, Drawing no., Customer, Status, the
  functions and locations list, the defaults for new pages, and **Other properties** (free name and
  value pairs), with a preview of the title block. **Save** writes, **Cancel** writes nothing.
- **Topic pages** (Settings ▸ **Sheet and frame**, **Tags and numbering**, **References and contacts**, **Wires and
  cables**, **Revisions** and the rest): the sheet, tags, references, wires and revisions, each with its defaults (see
  [projects.md](projects.md#project-info-and-project-settings)).
- **Revisions** (Release ▸ **Revisions**): see [releases.md](releases.md).

## User fields

A project can define its own **user fields**: each has a name (unique, ignoring case) and a kind:
text, a number with an optional unit, yes/no, or a choice from a fixed list. A device stores a value
per field. A value is read as the field's kind, so `twelve` in a number field or a word that is not
one of the choices is refused. An empty value clears it.

There is no panel for defining user fields yet; use the command line (or an agent):

- `userfield {"name":"Row","kind":"number","unit":"mm"}` adds a field;
  `userfield {"name":"Side","kind":"choice","options":["Left","Right"]}` a choice field;
  `userfield {"name":"Row","remove":true}` removes it and clears its values. The answer says in
  `how` which: `added` (with the field's ID) or `removed` (with how many devices' values it
  cleared).
- `setprop {"device":"<id>","key":"user.Row","value":"12.5 mm"}` sets a device's value.

## Device links

Two devices that belong together can be **linked**: a breaker and the motor it protects, a drive and its brake resistor.
Both show it in the Device panel under **Linked devices**, and a click on the other device goes to it. Type a tag in **Link
to** to make a link; the cross on a row takes it off, on both devices. A link is a note for whoever reads the drawing: no
check or report reads it. Deleting a device removes its links in the same step, and undo brings them back. Linking a device
to itself, or the same link twice, is refused.

Typed: `linkdevices {"devices":["-Q01","-M01"]}` (answers the link's ID); `kind` can also be `mechanical_interlock` (a
reversing pair) or `auxiliary_block`. `unlinkdevices {"link":"<id>"}` removes it.

## Typed forms

- `setprop {"device":"<id>","key":"description","value":"Pump contactor"}`; several devices at
  once with `"devices":[…]` (each value is checked as it would be on one device).
- A device's datasheet values are `setprop` keys too: `size` (`45x90x75`, width x height x depth in mm, or `45x90` when the depth is not known; it shows as `—`,
  never invented), `mounting` (`rail`, `plate`, `door` or `elsewhere`), `cut_out` (`22.5` for a round hole, `92x92` for a
  rectangle) and, on a terminal strip only, `pitch` (`5.2`). An empty value clears it. The
  [panel layout](panel-layout.md) draws a device's footprint from them. The Device tab's **Datasheet values**
  fold edits them.
- Its [power](power.md) values are keys of the same kind: `dissipation` (`12`, W), `supply_current`,
  `peak_current` and `peak_limit` (`1.1`, A), `derating` (`40C 2.5%/K`), `climate` (`fan 100` in m³/h or
  `heater 150` in W) and `diversity_group` (a group's name). A value out of its range is refused in words.
- `pageprops {"page":"<id>"}` reads a page's properties; add fields to set them.
- `projectprops {}` reads the project's; add fields to set them.

A device's tag, description, manufacturer part number, manufacturer, supplier part number and type text are fields of the
device: a part number, manufacturer or type text is at most 64 characters, a description
at most 256, and a part's own description (on the BOM, a strip part, a cable type or a loose item)
at most 255.

## Limits

- No panel yet for user fields: they are commands.
- **From catalogue** under Parts, and **Variant** and **Lock** under Placement are shown but do nothing yet.
- A contact not drawn yet shows as "not used yet", with no button to place it.
