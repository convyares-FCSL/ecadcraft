# Reports: the BOM, lists and report pages

ECAD makes its lists from the drawing: the parts list (the bill of materials, BOM), the wire list, the cable list, the terminal plans. They follow
what you draw, and are never typed by hand. Each can be exported to CSV or Excel, or be a page of the book.

| To | Do this |
| --- | --- |
| See a list | [Where the lists are](#where-the-lists-are) |
| Get a part on the BOM, or off it | [What the BOM lists](#what-the-bom-lists) |
| Say how a part is bought: each, by the metre, by the pack | [How it is bought](#how-it-is-bought) |
| Order from it | [The purchase list](#the-purchase-list) |
| Put the parts in groups of your own | [An order of your own](#an-order-of-your-own) |
| Put a list in the book | [From a list to its page](#from-a-list-to-its-page) |
| Change its columns, rows or place | [Change what a report lists](#change-what-a-report-lists) |
| Give it to somebody | [Export as CSV or Excel](#export-as-csv-or-excel) |

## Where the lists are

| List | Where |
| --- | --- |
| Parts list (the BOM) | Devices ▸ Parts list |
| Purchase list | Devices ▸ Purchase list |
| Device list | Devices |
| Terminal plans | Terminals |
| Terminal list | Terminals ▸ Terminal list |
| Wire list | Wiring ▸ Wires |
| Wire types, with their metres | Wiring ▸ Wire types |
| Cable list | Wiring ▸ Cables |
| Connector plan | Wiring ▸ Connectors |
| PLC nodes | PLC |
| I/O list | PLC ▸ I/O list |
| [Labels](labels.md) | Release ▸ Labels |

**A missing value** is a yellow `?` on the screen and a black `?` in print. Nothing is refused for it. Checks lists the same gaps, such as **No part
chosen** ([Checks](checks.md)).

## The BOM

**Devices ▸ Parts list** has a row for each part the job buys.

- **Search**, and the chips **All** and **Marked ?**, narrow it.
- **Group** puts it by location (the default), by part for the whole project, or by manufacturer, supplier, function, device type or [your own
  groups](#an-order-of-your-own).
- **Columns** adds supplier, Supplier Part No, unit, web addresses, part type, ratings, and each [user field](properties.md#user-fields) that has a
  name. **Lines under devices** shows each device's part lines under it, marked `↳`.
- **Add item** adds something that is on no page ([Items](#items)).
- **BOM setup…** says whether wires and cables are on it ([Wires and cables on the BOM](#wires-and-cables-on-the-bom)).

A part has who makes it (Manufacturer, Manufacturer Part No), who it is bought from (Supplier, Supplier Part No), a description, how many, the unit
and the pack size. Any can be blank while you design.

### What the BOM lists

**What is bought.** A device, connector or connector half, terminal type, strip accessory, enclosure, rail, trunking or busbar is on the BOM once its
part names something to buy: a manufacturer, a Manufacturer Part No, a supplier or a Supplier Part No. A description alone names nothing.

- **With no part,** a device, connector half, enclosure, rail, trunking or busbar is at the end of the BOM page, under **No part chosen**, with its
  tag and what it is. Checks lists it too, and **Type its part…** there goes to it.
- **Before it is drawn,** a device is on the BOM already, a copied connector with both its halves. One with no tag is listed for the parts it holds.
- **A half of a connector** at another location is listed there, with its part lines.
- **Take something off:** clear **Include in BOM** in its Properties. Checks then does not ask for its part. A device, a part line, an item, an
  enclosure, a run, a cable, a wire type and a cable type have the tick.
- **Part lines and items** are always listed: you added them on purpose.

**One part is one row,** whatever uses it: the same Manufacturer and Manufacturer Part No, in upper or lower case, in the same unit. By location that
is one row in each location. With no manufacturer the description must be the same too.

- **The description** is the part's own. With none, it is the devices' when they all say the same, else empty.
- **A `?` in Supplier Part No or a rating** means that the devices of the row have different values, or some have none. Rest on it to read which has
  which.

### How many a device takes

Click a row of the Parts list. Properties shows, for each device that uses the part, **Qty** (`2`, or `2.5 m` for a length), **Unit** and **Pack
size**. With more than one device, choose which at the top. What you type is for that device alone.

### Part lines

A device or a terminal strip can have more parts than its own: an auxiliary contact block, a memory card, fuse inserts. Each is an **accessory**.

1. Press **+ Accessory** under **Parts** in the device's Properties.
2. Click the line's card and type its part.

| Field | What it is |
| --- | --- |
| **Qty**, **Unit** | How many of it the device takes. `2.5 m` counts metres. The total the BOM buys stands under it when it is another number (`1 each, 3 in all`) |
| **For** | On a fuse bank or a strip: the fuses or terminals it is for (`1-3, 5`). Its Qty is then for each of them. A terminal given another number keeps its place in it |
| **Kit** | The kit it belongs to |
| **Part type** | What it is: Contact block, Suppressor, Operator or handle, Fuse, Memory card, Plug or connector, Marker or label, Cover or barrier, Mounting, Spare, or **Custom** with a name you type. **Save as type** puts that name on the list. It changes nothing that is bought |
| **Include in BOM**, **Consumable** | [What the BOM lists](#what-the-bom-lists), [Consumables](#consumables) |

- **Make main part** makes a line the device's main part, and the main part a line. What is bought stays the same. A main part has no part type, kit,
  **For** or half, so those go. A strip has no main part: its terminals are.
- **Remove** takes a line off.
- **Your own part types** are in **Settings ▸ Lists and release ▸ Part types of your own**. Rename one and every accessory follows; delete one and
  they keep its name.

### Items

Material that belongs to no device, such as cable ties, crimps or a licence, is an **item**.

1. Press **Add item** in Devices ▸ Parts list.
2. Type what it is, and press Enter. Esc closes the line.
3. Click its row and fill in its part, **Qty** (`3 m` counts metres), and if wanted a tag, location and function.

- Two items may have the same tag, and numbering never changes it.
- **Delete item** is in the row's right-click menu.
- **Do not add what a panel layout draws:** a rail, trunking or enclosure is on the BOM by itself, and would be counted twice. Checks says so.

### What a panel layout draws

An enclosure, and the rails and trunking on its page, are on the BOM at the enclosure's location once they have a part.

- **An enclosure** or a fitted plate with a part is one piece.
- **Rails and trunking** are in metres of their cut length. Runs of one part add up, to the millimetre; those with no Manufacturer Part No add up by
  what they are.
- **A comb busbar** has the one row of its device: one piece, or in metres as long as the devices it lies across ([Comb
  busbars](panel-layout.md#comb-busbars)).
- Cut-outs and dimensions are not on the BOM.

### Consumables

What is cut or used up has a group of its own, **Consumables**, after the devices, wires and cables and before **No part chosen**. By location, each
location has its own.

- **DIN rail, trunking and busbar** are there by themselves. Clear **Consumable** under the part of one, and it is listed with the devices.
- **Ferrules** are there when the wire's size has one in its [wire type](styles.md#wire-types): one for each end of every wire of that size, whether
  or not the wire is on the BOM. They are in one row for the whole project. The cores of a cable, the runs of a busbar and a line with a free end are
  not counted.
- **Anything else** is there when you tick **Consumable** on it: a part, a part line, an item, an enclosure, a strip's terminals and accessories (on
  the strip, or for every strip in **Settings ▸ Terminals and connectors ▸ Strip parts**), or a gland type.
- A part ticked in one place and not in another has a row in each group.

### Wires and cables on the BOM

**BOM setup…** over the Parts list asks two things. **Keep as the company's defaults** has every project on the standard start from them.

| Choice | Offers | Built in |
| --- | --- | --- |
| **Cables** | **Premade only**, **All** or **None** | Premade only |
| **Wires** | **Left out** or **Listed, in metres** | Left out |

A cable's own **Include in BOM** wins over its type's, and its type's over this. A wire follows its type, then this. They are in one group, **Wires
and cables**, for the whole project, however the BOM is grouped.

- **Wire** has a row in metres for each part number, manufacturer, colour and size. A wire with a length typed counts that; one with none counts its
  type's **allowance**, and the row says how many: `12 wires, 3 estimated`. With an estimate in it, the Qty is rounded up to 0.5 m. A wire with
  neither is said: `2 without length`. When no length is known at all, the Qty is empty and an Order qty can still be typed.
- **Its part number** is the one the wire type has for that size and colour. With none for them, the row has none either, so a thinner wire or another
  colour is never bought in its place.
- **Cables** of one part have one row with their tags. **Supplied**, on the cable or its type, says how it is bought: **Premade** in pieces, **From a
  reel** (what it is until you say) in metres.
- A cable's cores are bought with the cable, never as wire.

## How it is bought

**Qty** is what the design needs, and is always counted: 12 terminals. **Order qty** beside it is what to buy: `3 packs of 5`.

### Each, by the metre or by the pack

Double-click **Unit** on a row of the Parts list or the Purchase list, and pick:

- **each**: one by one.
- **m**: by the metre.
- **How many in a pack**: type `10`, or all the sizes it is sold in, `1, 5, 10`. The Unit then says **pack**, and **Pack size** beside it can be
  changed. `1` means that it is sold singly too. For a part in metres a size is a reel's length: `25, 100`.

They belong to the part, so they count wherever it is used. Pick several rows to change them together. Wires and cables are bought as their types say.

### The Order qty

ECAD orders each row in one pack size, in whole packs, enough for its Qty: 12 in packs of 5 is `3 packs of 5`, and 130.5 m in reels of 100 m is `2 ×
100 m`. It takes the smallest size the part comes in until you pick another. A part sold singly, or with no pack size, is ordered as its Qty.

- **Pick a size:** double-click **Order qty**. The list has a line for each: `12 each`, `3 packs of 5`, `2 packs of 10`. The row stays with that size
  when the Qty changes.
- **Type your own:** a number (`14`) or any words (`1 x 25 m reel`).
- **Go back:** **Order as worked out**, in the same list.

**What you typed stays when the design changes.** The Qty cell then shows both, `14 (was 8)`, the page and the CSV say `(typed for 8)`, and Checks
lists **Order qty typed for another Qty**. Type the order again to say that it is still right.

- **Each row is ordered on its own.** Two panels with 4 terminals each, sold in fives: by location two orders of `1 pack of 5`, by part one of `2
  packs of 5`.
- **An order belongs to the way the BOM is grouped.** One typed by location comes back when you group by location again.
- A row with neither a Manufacturer Part No nor a description cannot have one.

### Parts cut from stock

Give a part in metres its **Stock length**, the length one piece is sold in, such as `2 m`. The BOM then buys whole pieces, with the lengths to cut:
`2 × 2 m`, cut to `1.2 m, 0.45 m, 0.45 m`.

- **A cut** is a rail or trunking run as it is drawn, up to the next whole millimetre; a comb busbar as long as the devices it lies across; or the Qty
  of a part line or an item.
- **How the pieces are counted:** the longest cut first, each from the first piece with room for it, else from a new one. It is always enough. With
  many cuts of mixed lengths it can be a piece more than the best plan, never one less.
- **By location,** each location buys its own pieces. **By part,** all cuts come from the same pieces.
- **The saw cut** is not counted until you type its loss: **Settings ▸ Lists and release ▸ Parts list ▸ Lost at each saw cut**. It is then taken off
  a piece for each further cut from it.
- **A cut longer than the stock length** cannot be one piece, and ECAD never joins two. The BOM buys the pieces that cover it, used for nothing else,
  and Checks lists **Cut longer than its stock length**.
- Runs of one part with different stock lengths have rows of their own.

### Rolled up to a level

With [locations inside locations](locations.md#levels), **Roll up to level** in the Properties of the parts list's page gathers them. At level 2 of
`+SITE+ROOM+CP1` everything under a room is listed as the room's, at level 1 as the site's. A location above that level keeps its own block. The Parts
list, its page, the files and the labels on the panel all follow.

- One part in two cabinets of a room is one row, and its packs are counted once: 4 and 4 in packs of 10 are `1 pack of 10`.
- An **Order qty** typed for one cabinet is not added to the room's. Checks says which is not counted, and it is there again when every location is
  listed.

## The purchase list

**Devices ▸ Purchase list** is what to order: one row for each part, with its Qty for the whole project. It names no devices unless you tick **Tags**
in its **Columns**.

- **By supplier** on the ribbon groups it by who it is bought from; **By part** gives each part one row. **Group** also has My groups, Manufacturer,
  Location and Function. A part from two suppliers, or at two locations, has a row under each with the quantity that belongs there.
- **Type in a row** and it is written wherever that part is used: Manufacturer, Manufacturer Part No, Supplier, Supplier Part No, Description,
  Datasheet or Link. Empty clears it. A row with no Manufacturer Part No, and the wires and cables, are typed where they are kept.
- **A `?`** means that the part has two values; rest on it to read which device has which.

It has a page, files, **Add to project** and **Update page**, as the parts list has.

## An order of your own

Give the parts list the order you build or buy in, under groups you name: Enclosure, AC, DC, PLC. It is one order for the Parts list and the Purchase
list.

1. In **Devices ▸ Parts list** press **New group** on the ribbon, type its name and press Enter. The list is then shown by **My groups**.
2. Drag a part onto the heading of a group: it goes last in it. Or right-click the row and pick **Move to** the group.
3. Drag a part onto another to give it that Item number, or type the number in its **Item** cell. The parts after it move down one, and it joins the
   group of the part that had the number.

- **What you have not placed** waits under **Not grouped**, or under **Consumables** if it is one. So does a new device or item.
- **Several rows** picked move together, in the order they have.
- **Take one out:** empty its **Item** cell, or pick **Take out of its group**.
- **Right-click a heading** to rename the group, move it up or down, or delete it.
- **The Item number** is the same on every list, page and file and on the panel's BOM labels, however the list is grouped.
- **On the page:** press **Update page** with **My groups** shown, or pick **Item group** as its Group.

## Report pages

A report can be a page of the book, which ECAD keeps up to date: **Parts list**, **Purchase list**, **Device list**, **Terminal plan**, **Terminal
list**, **Connector plan**, **Cable schedule**, **Cable types**, **Wire list**, **Wires between cabinets**, **Wire types**, **Fuses**, **PLC nodes**,
**I/O list**, **I/O test sheet** and **Network**. [Generated pages](pages.md#generated-pages) says how they are numbered and printed, and has the
cover, the contents and the revision history.

### From a list to its page

Search, sort, group and hide columns in a list as you like: no page changes. When it is as you want it in the book:

- **Add to project**, on the ribbon and beside the list, adds a page of it. A small box shows what you have chosen: **Search**, **Sort**, **Group**,
  **Columns**. Leave the tick on what the page should have. **Where** is the whole project, one location, or, for wires, between cabinets. With
  nothing chosen there is no box.
- **Update page** takes its place once a page shows the list, and says what would change. With several pages it asks which. **Add to project** is then
  under its arrow.
- **`Page 12 shows a different sort`**, beside the list, says that no page shows the list as you have it. Click it to open the nearest.

Some things are on the screen alone, and the box says so when you use one: **Checks** in every list, the wires' **Rating**, the cables' web addresses,
and on **Devices** the chips, **Qty**, **Current drawn** and **On panel**. The search on Devices finds `-K01` by `k1`; a page has only the rows with
the words as typed.

### Change what a report lists

Open the page. **Page properties ▸ What it shows** has:

- **Where**: the whole project, or one location with all in it. For wires also between cabinets.
- **Filter**: only the rows where a column is, is not or contains something, or is blank or not blank. Several lines must all hold. A value that is
  not known, `(no type)` and [`- - -`](workspace.md#blank-cells) count as blank.
- **Sort**: up to three columns, blanks last.
- **Group**: a heading for each device, strip, supplier or other column. A group can start on a sheet of its own.
- **Columns**: which, in what order, each with a heading of your own if you like. Each list offers more than it starts with, such as supplier,
  location, potential or your [user fields](properties.md#user-fields).
- **Rows**: those that say the same [as one line](#rows-that-say-the-same).

The page, its **Export** and the file a release writes all follow. The list on screen stays as it is, and so do other pages: a page that shows a list
as it came, or one another page shows too, gets its own. The parts list's page is the exception: its columns are the project's, for the list on screen
and the files too.

- **Where counts both ends or one:** the wire list and the wire types have the wires with **both** ends there. The cable schedule, the cable types and
  the connector plan have those with **an** end there, so a cable between two cabinets is on the list of both, and each installer sees it.
- **Under the title** a page says what it covers: `+CP1 and all in it. Size is 0.75. 64 of 212 wires`.
- **Too many columns** for the sheet makes the texts narrower, and Properties says which to untick. No text is cut: a long one goes on over more
  lines.

### Rows that say the same

Tick **Join rows that say the same** in **What it shows**, and rows that say the same in every column shown print as one line. It is off until you
tick it, and is the page's own, like its columns.

- **How many:** each line says how many it stands for. Cable types have that under **Cables**, wire types under **Wires** and a parts list under
  **Qty**. Any other list gets a **Qty** column at its end.
- **Quantities and lengths are added up.** Two wires of 2 m and 3.5 m are one line with Length 5.5 and Qty 2: the length is that of all of them
  together, not of each.
- **What stays apart:** a row with no length, or with a value that is not known (`?`), joins only others without it. So do pieces and metres. Rows
  under two headings are never joined. In a parts list, a part cut from stock with its cuts shown, a further part under its device, and a row whose
  shown Order qty you typed keep a line each.
- **Hidden columns do not count.** To join the wires of one size and colour, untick their numbers, ends and pages. With **Tag** shown, each device
  has its own line.
- **Under the tick**, and under the title of the page, it says how many rows were joined into how many lines. Point at a line of the page to see how
  many it stands for; double-click it to go to the first of them.
- A parts list adds its parts up already, so it offers the tick only when two of its rows are alike.

### The parts list as a report

It comes with **Item**, **Tags**, **Description**, **Qty**, **Order qty**, **Manufacturer** and **Manufacturer Part No**, under a heading for each
location.

- **Columns** over the list are for the page and the files too. Their order and headings are in the page's Properties.
- **Group** over the list is yours; the page keeps its own until you press **Update page**.
- **Form**, in the page's Properties, is **Plain** or **Ruled**: a table for each group with its own header row, as a drawing pack prints it.
- With a **Unit** column, Qty is a plain number. Without one it says its unit when that is not pieces (`2.5 m`).
- A list of one location leaves out the wires and cables, which are counted for the whole project.

**Item numbers.** Until you give it [an order of your own](#an-order-of-your-own), **Item** numbers the rows 1, 2, 3… in the order the page prints
them. Add or take off a part and the numbers after it move. A part at two locations has a number at each; grouped another way than the page, a row
lists them all (`7, 19`). What is cut from stock, and a device with no part, have none.

### A report page's own tools

With a report page shown, the first tab of Draw's ribbon is about it:

- **Open its list** opens the list it is made from.
- **Row of this line** opens that list at one line: click the line first, or double-click it. A line that counts several things, as a wire type does,
  picks them all.
- **Export ▸ CSV** puts the rows on the clipboard, and **Export ▸ Excel** saves them as a workbook. A cover and a network page have no rows.
- **Columns**, **Group** and **Filter** go to that line in Properties.

You cannot draw on a report page.

### Sheets and their numbers

- **A long report** takes further sheets, numbered on from its own: `400`, `401`. Each says which it is, `Sheet 2 of 3`.
- **Pages after a report keep their numbers while you draw.** They move the next time the report is opened, printed, exported or released.
- **When it grows onto another page's number,** Checks names both pages, with **Renumber pages**. Nothing is renumbered by itself.
- **On the BOM page** a group that fits on one sheet starts on the next rather than breaking off. A longer one runs on, with its heading as `+CP1
  (cont.)`.

## The other lists

### Wire list and wire types

**Wire list** is the list a panel is wired from: a row for each wire with its number, the location, device and terminal at each end, size, colour,
potential, wire type, length, ferrule and page, and its cable and core.

- **It is in the order you wire in:** location by location, then device by device, then terminal by terminal, by the **From** end. Wires whose From
  end has no location are last.
- **Type, size and colour** are the wire's own, else [its potential's](wires.md#the-wire-a-potential-takes). For a core with none of its own they are
  its cable's, and so is its length.
- **`loose end`** is an end that lands nowhere. A value that is not known is empty.
- **Cores of cables** are on it, and on the cable lists too. To leave them out, filter on **Cable** blank.
- **A wire bridge** of a terminal strip is a wire, and says so under **Cable** (`Bridge -X01`). The runs of a busbar are not listed.

**Wires between cabinets** has the wires that run from one cabinet to another in no cable: the ones to pull on site. A cabinet is a location with an
enclosure, and holds the locations under it that have none of their own. A wire with an end in no cabinet is not on it.

**Wire types** says what wire to buy: a row for each wire type, size and colour, with how many wires and two lengths.

- **Run length (m)** adds up the lengths typed, and says how many wires have none (`12.5 + 3 without length`).
- **Estimate (m)** is what the BOM counts: the typed lengths, and the type's **allowance** for each wire with none, rounded up to 0.5 m when an
  allowance is in it. The BOM rounds once for each part, size and colour, so it can be up to 0.5 m less where two types are the same part.
- The cores of cables are on **Cable types**, not here. Wires with no type are last, `(no type)`.

### Cable schedule

A row for every cable, drawn or not: its cable type, description, manufacturer and part number, its cores with how many are used and spare, from, to,
and length in metres.

- **From** and **To** are the location and the devices at each end: `+CP1 -X01`. A cable no core of which ends at a device shows the ends you planned.
- **Spare** is the cores less the used ones. It is blank when the number of cores is not known.

### Cable types and fuses

**Cable types** has a row for each cable type in use, with its part, how many cables have it and the length used. A cable with no length typed is
never counted as 0: the row says how many are left out (`90 + 2 without length`), and Checks lists each (**Cable with no length**). Where the cables
of a type name different manufacturers or parts, the cell names them: `differ: Copperline, Fieldbus Co`. Cables with no type are last, `(no type)`.

**Fuses** has a row for every fuse: a single fuse or fuse terminal (`-F01`), and each output of a fuse bank (`-F11:1`).

- **Description** is what the fuse supplies. Until somebody says, it is what the wiring says, and marked so: `(feeds -K01, -H01)`. The device's own
  description is not used. Say it under **Rating** in the fuse's Properties: **Supplies**, for a bank one for each output (`1: Supplies`).
- **Device type** and the part are those of the fuse insert: for a bank, of the part line whose **For** names the output.
- **An output with a designation of its own**, typed as a [command](scripts.md#reports), has that after the bank's tag: `-FB01 F01`.

### Connector plan

What you wire a plug and socket from: a row for each pin of each connector with a socket and a plug, the pin in the middle, what lands on the socket
at its left and on the plug at its right. Read across to follow a wire through.

- **Every pin is there,** drawn or not, so the spare ones show.
- **`loose end`** is a line that lands on nothing. One that ends at an arrow with no other end has the arrow's name (`24V >`).
- **Several wires on one side** of a pin are in one cell, in the same order in each column, with `—` where one has no value.
- A bulkhead has no halves, so it is not on it.

**Wiring ▸ Connectors** is the same list on screen. Double-click a row to go to its pin. Nothing is typed there: the drawing says what is on a pin.

### Device list, terminal list and I/O list

**Device list** has a row for every device: tag, description, location, function, part, rating, and each place it is drawn at, or `not drawn`.

**Terminal list** has a row for every terminal under a heading for each strip, with what lands on clamp 1 at its left and on clamp 2 at its right:
where the wire goes, its cable, core and number. Several wires on one clamp have a line each. A three-level terminal has a row for each level. For the
strip drawn, or every accessory and marker, add a [terminal plan or terminal strips page](terminal-strips.md#strip-pages).

**I/O list** has a row for every channel of every slot, wired or not ([PLC](plc.md#plc-pages-and-lists)).

**Terminals ▸ Terminal list** and **PLC ▸ I/O list** are the same lists on screen. Double-click a row to go to where it is drawn. Terminals are
changed on **Terminals ▸ Strips**, channels on **PLC**.

## Export as CSV or Excel

**Export** on the ribbon of a list has **CSV** and **Excel**, with the rows and columns the list shows.

- **CSV** copies the rows to the clipboard. The parts list and the purchase list also have **CSV file**, which saves them.
- **Excel** asks for the file, and starts in the project's `export` folder. The headings stay in view and each has a filter. Numbers are numbers, with
  the unit in the heading, so they add up; a value with another unit (`18 AWG`) stays text.
- **A tag in a CSV** has a `'` before it, `'-K01`, so that a spreadsheet does not read it as a formula. In Excel it is plain text, without.
- **The BOM's file** has more columns than the page: the functions, Unit (`each`, `m` or `length of 2 m`), Pack size, Consumable, Stock length and Cut
  lengths. For a part cut from stock its Qty is the number of pieces.
- **A list with no Export** on its ribbon has **Copy as CSV** and **Save as Excel…** over it.
- **A release** writes the lists as one workbook too, a sheet for each ([Releases](releases.md)).

## Limits

- The terminal plans, the PLC nodes, the I/O test sheet and the network page have one built-in layout: their columns cannot be changed.
- There is no parts catalogue: a part is typed on its device.
- What can be typed is in [Commands and scripts](scripts.md#reports).
