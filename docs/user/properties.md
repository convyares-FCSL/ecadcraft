# Properties

Three panels show what is selected and let you change it: **Page properties**, **Device properties** and **Symbol properties**. They stand at the
right in Draw.

| You select | You see |
| --- | --- |
| Nothing: click empty paper | [The page](#a-page) |
| A symbol | [Its device](#a-device), and [this one drawing of it](#a-symbol) |
| A wire, a cable, a box | [Its own fields](#wires-cables-and-other-objects) |
| A row of a list | The thing on that row |

- **Open a panel** with a click on its header; the same closes it. If it is not there, tick it in **View ▸ Panels** ([The panels](panels.md)).
- **Change a value:** type in its box and press Enter, or leave the box. A box can be changed; grey text is read from the drawing. Each change is one
  step of undo.
- **A section** folds to one line; click its title. With **Auto-collapse** on, opening one folds the others. The pin at the right of its title keeps
  it open.

What belongs to the whole project is in **File ▸ Settings**, on [its pages](projects.md#the-pages-of-settings).

## A device

Select a symbol of it, or pick it in **Devices ▸ Devices**. What you see is true of every symbol of the device.

| Section | What it has |
| --- | --- |
| At the top | **Tag**, **Description**, **Location** and **Function**. **Fixed** keeps the tag through a renumbering |
| **Parts** | Manufacturer, Manufacturer Part No ([picked from a library](library.md#parts), or typed), the part's own Description, and Supplier. **More** has Supplier Part No, [Datasheet and Link](devices.md#datasheet-and-link), Stock length, and the ticks **Include in BOM** and **Consumable** ([Consumables](reports.md#consumables)) |
| **Rating** | What it is rated for and what it takes: voltage, current, power and the rest ([Power](power.md)) |
| **On the panel** | Size, [shape](panel-layout.md#shape), [the terminals along each edge](panel-layout.md#terminals-as-printed), mounting, cut-out, a strip's pitch, and its heat |
| **Symbols** | Every symbol of it and its place (`2-A-5`); click one to go there. Then the contacts it offers, and the symbol type |
| **Texts shown** | Which texts all its symbols show |
| **User fields** | [Fields of your own](#user-fields) that have a name |
| **Notes and attributes** | Other values it has |
| **Network connections**, **Images**, **Linked devices** | Only for a device that has them. **Add**, under the sections, gives it the first. What it is a part of is under **Linked devices** |

- **A tag another device has** is not simply refused: **Swap** the two, **Make it the same** device, or **Use** the next free tag.
- **More than one part:** **+ Accessory** adds a line. Click the card of a line to type in it; **Remove** takes it off ([Part
  lines](reports.md#part-lines)). How many are bought is typed beside the [Parts list](reports.md#how-many-a-device-takes).
- **What Checks says** about it is in the Check panel in Draw, and at the foot of the panel in Devices.

A manufacturer, a part number and a supplier part number have 64 characters at most, a device's description 256, and a part's own description 255.

## A symbol

**Symbol properties** are about this one drawing of the device. The header says which: `coil A1–A2`, `contact 13–14`.

- **The symbol**, and its update when the library has a newer drawing of it.
- **Placement**: position, rotation and mirror, read from the drawing.
- **Tag and labels**: a tick for each text beside the symbol, and **Tag** or **Full tag** ([Show and hide text](styles.md#show-and-hide-text)). Beside
  each stands where that comes from.
  - **Position** names where the tag is now: `Auto`, one of the eight places round the symbol (`Above right`), or `Moved by hand`. Click it to pick
    another.
  - **Offset from the symbol** is how far the texts stand off ([The texts beside a symbol](styles.md#the-texts-beside-a-symbol)).
  - **Reset to standard** clears what is set here.
- **Contact table**, for a coil or another device with contacts: Below, Right or Hidden ([References](references.md)).
- **Connection points**: a row for each, with its label's tick and position, its wire and what it goes to. Click a device there to go to it.
  - **The arrow** at the start of a row has how many wires the point **Takes** and whether it is **Not used** ([Wires](wires.md)). On a power supply
    or a transformer it also has its **Side**: Supply side, Output or Not set ([Power](power.md)).
  - **Headings**, under the rows, put words over a group of points, such as **Encoder** over 1 to 5: type the words, choose the first and the last
    point, then **Add**. They are drawn inside the box and move with it. Empty the words to take a heading off.

While you place a symbol, the card describes the device about to be placed: its next tag, its symbol and what the click will change.

## A page

Click empty paper. **This page** is at the top on every page:

- **Number** and **Description**. A number another page has is refused.
- **Location**, **Function** and **Sheet**. A page with none of its own shows the project's, marked `(project)`.
- **Type**: the [page types](pages.md#page-types) this page can have. One with **Checks and references** off, such as **Plain**, takes the devices and
  wires on the page out of the checks, the cross-references and the numbering, so ECAD asks **Are you sure?** first.
- **Folder**: the page goes last in the one you pick, and keeps its number.

Then come sections that start folded, on the pages they apply to:

| Section | On | What it has |
| --- | --- | --- |
| **Texts shown** | A page you draw | A tick for each text beside its symbols, and Tag or Full tag |
| **Wires and references**, **Contact tables and PLC** | A page you draw | Which of their texts it shows |
| **Terminal plan** | A terminal plan | How it is drawn and what it shows |
| **Frame** | Every page | Its frame, and on a generated page its title block |

Beside each stands where its value comes from; **Reset** takes the page's own off again.

A cover has its blocks here, a report what it shows ([Reports](reports.md#change-what-a-report-lists)), and a panel layout page its enclosure.

## Wires, cables and other objects

- **Wire**: its number and potential, **From** and **To**, the cables it is in, and its net.
- **Cable**: the same as in Wiring ▸ Cables: tag, description, **Cores** (its own, else its cable type's, shown faint) and **Used / Spare**
  ([Cables](cables.md)).
- **Location box**, **device outline**, **reference arrow**, **reference**, **jumper bar**: their own fields; see the guide for each.
- **Several kinds at once**: a summary of what is selected.

## The project's own values

They are in **Settings** (**File ▸ Settings**, or the gear in the title bar):

- **Project** (Draw ▸ Pages ▸ **Project info**, or Settings ▸ **Project**): the title, numbers, customer, site, company and status, the default
  function and location, and **Other properties**, a name and a value each. A picture of the title block stands under them.
- **The other pages of Settings**: sheets, texts and tags, wires, terminals, PLC, panels, lists and checks
  ([Projects](projects.md#the-pages-of-settings)).
- **Revisions** are in Release ▸ **Revisions** ([Releases](releases.md)).

## User fields

Each type of object has five **user fields** for what your company or project needs to say that ECAD has no field for: a
panel row, an asset number, who checked it. Devices, connectors, PLC nodes and slots, terminals, wires, cables,
enclosures, loose BOM items, pages and locations have them. A connector's and a PLC node's or slot's are fields of their own,
not a device's; a channel has none.

- **Settings ▸ Your own fields** is one table, a row for each field that has a name. **+ Field** asks what the field is on and
  opens a row with the cursor in its name. Where all five of a type have a name, the choice is greyed and says so. The names
  are this project's or, at **Change at**, those of the company's standard. The project's own name wins; a name the company
  gives is shown faint.
- The **cross** takes a name off. It asks first where values are typed, and says how many. The values stay stored, out of sight:
  a line under the table says where there are some, and **Name it again** brings them back.
- **Kind**, beside the name, says what the field holds: **Text**, **Number**, or **One of a list** with the values you type under
  **List values**, a semicolon between them. A number may have a comma or a point. The panel offers a list's values. A value of
  another kind is **kept**, never refused: the panel says so under the field, and [Checks](checks/parts.md#value-does-not-fit-its-field)
  lists it. Change it when it suits you.
- **Prints** puts the field on paper without picking it anywhere: beside the symbol of a device or a connector; in a PLC slot's
  frame, under its part number; after the name on a location's box; and as a column of the ready-made list of wires, cables, terminals, enclosures and loose items.
  It is off from the start. A list whose columns you have chosen yourself keeps those. A symbol can say otherwise, as for its other
  [texts](styles.md). A page has no tick: its field prints where a [title block](pages.md) has it.
- A field shows once it has a name. It is then in the object's panel, under **User fields**: a device's, cable's,
  wire's, terminal's, location's, enclosure's and loose item's own panel, and the Page level of Properties for a page.
- A value is one line. Leave it blank if there is nothing to say: ECAD never asks for it.
- **Renaming a field** renames it everywhere and keeps every value. **Taking its name off** hides it and keeps
  the values.
- **In the lists**: Devices, Wires, Cables, Terminals, PLC, Structure and Panels each have a column for every named field of their type, off until you tick
  it (**Columns** in the ribbon, or right-click a column title); Devices, Wires, Cables, Terminals and Structure take a value in it, typed, or picked where the field is **One of a list**.
  Devices and the parts list have one column for a name, a connector's and a PLC slot's fields among them, and each row says its own. **Search** finds a value, ticked or not, and
  **Export** has the columns ticked. The BOM and the cable report have theirs under **Columns**
  ([Reports](reports.md)); a [title block](pages.md) can show a page's.
- Two devices made one keep both devices' values; where both have one, the device that stays keeps its own and ECAD says so. Two
  locations merged do the same.

## Device links

Two devices that belong together can be **linked**: a breaker and the motor it protects, a drive and its brake resistor.

1. Open **Linked devices** in Device properties. A device with no link has it under **Add**.
2. Choose what they are under **Linked as**: **Belong together**, **Auxiliary block** (a contact block fitted to a device) or **Mechanical interlock**
   (two contactors that must not close together).
3. Type the other tag in **Link to**.

Both devices show the link; click the other device to go to it. The cross on a row takes it off, on both. A link is a note for whoever reads the
drawing; only an auxiliary block is read, by the [Checks](checks.md) of contacts. Deleting a device removes its links, and undo brings them back.

## Limits

- A contact not drawn yet shows as "not used yet", with no button to place it.
- What can be typed is in [Commands and scripts](scripts.md#properties).
