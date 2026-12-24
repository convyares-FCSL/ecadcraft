# Reports: the BOM, lists and report pages

ECAD works out its reports from the drawing: the bill of materials (BOM), the wire list, the cable
list and the terminal plans. They are never stored, never edited by hand and stay live: there is no
refresh button. A report can be exported as CSV, or added to the book as a report page that prints
with the drawings.

## Where the reports are

Each list lives in the workspace of what it lists, as that workspace's own table:

| Report | Where | Reads | Exports |
| --- | --- | --- | --- |
| Parts list (the BOM) | Devices ▸ Parts list | Devices, part sets | CSV |
| Terminal plans | Terminals | Terminals, cables | CSV |
| Cable list | Wiring ▸ Cables | Cables, cores | CSV |
| PLC node overview | PLC | PLC slots, channels | CSV |
| Wire list, wire types | Wiring ▸ Wires | Wires | CSV |

**Devices ▸ Parts list** is a table like the others: a filter box, the chips **All** and **Marked ?** with
their counts, and **Columns** (the Supplier Part No, rating columns, part lines under their device). **Columns ▸ Rating** offers
the rating fields some device has a value for; another shows there once a device has one (set it in the
device's Properties, under Rating). The
ribbon has **Item** (an item on no page), **By part** (group by part and not by location), **Export**
(it asks where to save the CSV) and **Add to project** (its page in the book). **On the sheet** is shown
greyed.

## Missing values

A value that is missing is shown as a yellow `?` and counted; nothing is refused for it. On a
report page on screen the `?` sits in a thin yellow box; in print and in Publish it is a black `?` with no box. The Checks list counts the
same gaps (for example **No part chosen**); see [checks.md](checks.md).

## The BOM

Every part has one shape: who makes it (manufacturer and manufacturer part number), who it is bought from (supplier
and supplier part number), what it is, how many, in what unit, and the pack size. A device has a main part and
accessories; a loose item, a cable and a cable type each have one. Any field may be blank while the design is being
built: a blank shows as `?` on the BOM, so the gap is visible (a Description nobody typed is an empty cell), and whether a part is complete is a Check (see
[Fields](../reference/fields.md)).

**What the BOM lists: what is bought.** A device, connector, connector half, terminal type, strip accessory, enclosure,
rail, trunking run or busbar is on the BOM once its part names something to buy: a manufacturer, a manufacturer part number, a supplier
or a supplier part number (words alone name nothing to order). A device, connector half, enclosure, rail, trunking run or
busbar with no such part has no row to order; the BOM page lists it at its end under **No part chosen**, with its tag and
what it is, and it is a Checks row, **No part chosen** (`no-part`, a note), whose
**Choose part…** goes to the device with its Parts (BOM) section open, or to the enclosure or run on its panel page,
selected. Part lines and items are always listed: they are added on purpose. In **Lines under devices**, a part-less
device's lines are listed under its tag, and a line of a connector half at another location is listed there.
A device is bought before it is drawn too: one not on a page yet is listed, a copied connector with both its halves.
One with no tag, such as a sub-part taken off its device, is listed for the parts it holds, with an empty Tags cell.
Enclosures, rails and trunking with no manufacturer part number yet add up by manufacturer and description.

- **One part is one row**, whatever each device that uses it is called, and whether a device, a strip's terminals or
  accessories, a connector half or an item needs it: the same manufacturer and the same manufacturer part number, in
  upper or lower case, in the same unit. The row prints the spelling most of its lines have. By location, that is one row
  in each location. With no manufacturer, the description must agree too. **Lines under devices** keeps each device's own rows.
- Devices are listed with their quantity, tags, description, manufacturer and manufacturer part number. The description is the part's
  own (`partset {"description": "Stack light, 1 segment"}`), which says what is bought. With none, it is
  the devices' description (else their symbol's name) when they all say the same, and empty when they do not.
- A device's main part is set with `partset {"device": "-K01", "made_by": {"company": "Generic", "part_number":
  "CT-9A"}, "bought_from": {"company": "…", "part_number": "…"}}` (only the fields given change; `"remove": true`
  clears the part), or one field at a time: `setprop {"device": "-K01", "key": "maker", "value": "Generic"}` (also
  `part_number`, `supplier`, `article_number`). `"quantity": "2"`, `"unit": "m"` and `"pack": 10` say how many of it
  the device takes, as on a part line; with none given, one. The quantity is also the **Qty** field under Parts in the
  device's panel, in Draw and in Project ▸ Devices (`2`, or `2.5 m` for a length). A device has one main part, so a second `partset` edits the same
  line; its answer counts the device's accessories and names `partline`, which adds another line
  ([Part lines](#part-lines)).
- **Group** chooses **By location** (one block per location, the default) or **By part** (the
  whole project together).
- **Columns ▾** adds **Supplier Part No**, **Rating ▸** (one column per rating field, such as Rated
  current), and, by location, **Lines under devices** (each device's part lines under it, marked
  `↳`). These choices are project defaults, also listed in Settings ▸ Standards.
- A supplier part number or rating is shown only when every device in the row has the same one. When
  they differ (another value, or none), the cell shows `?` and its flag says which devices have
  which value.

### Part lines

A device or terminal strip can carry more parts than its own: an auxiliary contact block, a
memory card, fuse inserts. Each is an **accessory** (a part line) with a manufacturer part number, manufacturer, description, supplier,
supplier part number, pack, quantity, unit, stock length, the tick **Consumable**, kit and, for a fuse bank or a strip, `for` (the fuses or positions it
serves, such as `1-2`: its quantity is per fuse). An accessory may come from another manufacturer than the device's main
part. Line `n` is the device's `n`th accessory: removing one closes the gap. They are added, edited and removed in both of the device's panels: Draw's
Device card (**+ Accessory** under Parts; a click on a line's card shows its fields) and Project ▸ Devices' right panel
(**+ Blank**; the list at the top of Parts picks the line). **Qty** is the line's own quantity (per fuse for a `for`
line; `2.5 m` counts metres, and a bare number keeps the unit), and the total the BOM buys is shown under it when the
two differ (`1 each, 3 in all`).
A terminal given another number, typed or by Renumber, keeps its place in a part line's `for`, as in a jumper bar.

Typed: `partline {"device":"<id>","add":{"part_number":"AB-1NO","maker":"Generic","description":"Aux block 1NO"}}`;
`"set"` or `"remove"` with the line's number edits or removes one. `partline {"device":"<id>","line":0,"repeats":"merge"}`
makes the lines that repeat one part one line with their quantities added up (`"remove"`: with the kept line's own);
line 0 is the main part. It is what the two buttons of the Checks row **Same part listed twice on one device** run.

### Items

Material that belongs to no device (trunking and DIN rail in metres, crimps, cable ties) is an
**item**: one part, a quantity, a unit (pieces or metres), a location (its own, else the
project's) and, when it has one, a function (what it is for). It is on no page. In Devices ▸ Parts list, **Item** opens a line over the list: type what the
item is and press Enter (or **Add**) to add it, one step (left blank, it is added without a description and Checks
lists it with the required-blank row for an item's description until one is typed); Esc or **Cancel** closes the line. A row
that is one item shows that item in Properties: its part, with Qty (`3 m` counts metres), Pack size, Stock length and the tick
**Consumable**. Its location and function are set typed (`bomitem {"item":…, "set":{"function":"=PUMP"}}`). A row's right-click **Delete item** removes
it. Clicking an item row says
`Items are on no page.`

Typed: `bomitem {…}`; `bomitem {"item":"<id>","delete":true}` removes one.

### What a panel layout draws

An enclosure and the rails and trunking runs drawn on its panel layout page are on the BOM by
themselves once their part names something to buy (with none, Checks lists them as **No part chosen**), as items at
the enclosure's location: the enclosure by its part (`Enclosure 600 × 800 × 250`,
one piece), and each rail or trunking run by its part in metres of its cut length (`DIN rail TS35 × 7.5`,
`Trunking 60 × 80 slotted`); a busbar is in metres of the devices it spans, tagged with them and named by its
part's description (see [panel-layout.md](panel-layout.md)). Their part is a part line like an item's: manufacturer and manufacturer part number,
supplier and supplier part number, each cleared on its own. Supplier,
Supplier Part No and Description are fields beside Manufacturer Part No in the right panel, and an enclosure has a pack too.
Runs of one part add up, to the millimetre; runs with no manufacturer part number (a supplier or supplier part number only) add up
by what they are. Cut-outs and dimensions are not on the BOM. Keep items for what is not drawn: an item
with the part number of a drawn run or enclosure is counted twice, and Checks lists it as
`loose-and-drawn`. In `bom {}` such a row's `entries` name the `enclosure` or the `panel_item`.

### Consumables

What is cut or used up is in a group of its own, **Consumables**: after the devices and the wires and cables, and before **No
part chosen**, on screen, on the BOM page and in the CSV, however the BOM is grouped. By location, each location's consumables
stand together (`Consumables, +CP1` on the page).

- **DIN rail, trunking and busbar** are there by what they are. The tick **Consumable** under their part is on; clear it, and
  that run is listed with the devices.
- **Anything else** is there when somebody ticks **Consumable**: on a device's part line or on an item (ferrules, labels, cable
  ties). It is off until then.
- A part that is ticked in one place and not in another has a row in each group.
- On screen a **Consumable** column shows as soon as a row has one, and a **Cut lengths** column as soon as a part is cut from stock. The CSV always has both (`yes` or empty), so a buyer can
  filter on it.

Typed: `partline {"device":"<id>","line":1,"set":{"consumable":true}}`, `partset {"device":"-WB1","consumable":true}`,
`bomitem {"description":"Ferrules","consumable":true}`, `rail {"item":"<id>","consumable":false}`; `null` goes back to what the
thing is. A strip's accessories, an enclosure and a gland have no tick.

### Parts cut from stock

A part counted in metres can have a **Stock length**: the length one piece is sold in, `2` or `2 m`. The BOM then buys whole
pieces, with the lengths to cut beside them: `2 × 2 m`, cut to `1.2 m, 0.45 m, 0.45 m`. Without one it is listed in metres.
A rail or trunking run is one cut, as long as it is drawn, up to the next whole millimetre; a busbar as long as the devices it
spans; a part line or an item in metres is one cut of its Qty.

**How the pieces are counted.** The cuts are taken longest first, each from the first piece that still has room for it, else from
a new piece. What the BOM buys is the number of pieces that plan uses, so it is always enough. The plan is not always the best
one there is: with many cuts of mixed lengths it can ask for a piece more than the best plan would, never for one less.

- **By location**, each location buys its own pieces. **By part**, the cuts of every location are taken from the same pieces, so
  the total can be lower.
- **A saw cut's loss** is not counted unless somebody types one: Settings ▸ Standards ▸ BOM ▸ **Lost at each saw cut**
  (`bom.saw_cut`, 0 mm built in). It is then taken off a piece for each further cut from it.
- **A cut longer than the stock length** cannot be made in one piece, and ECAD never joins two. The BOM buys the pieces that
  cover it, used for nothing else, and Checks lists it: **Cut longer than its stock length** (`cut-too-long`).
- Runs of one part with different stock lengths are rows of their own.

The CSV has a **Stock length** and a **Cut lengths** column; its `Qty` is then the number of pieces and its `Unit` `length of 2 m`. On
the page the cuts are listed under the description.

Typed: `rail {"item":"<id>","stock_length":2}` (also `trunking`, `panelbusbar`, `partset`, `partline`, `bomitem`), `null` to clear it. A part counted in
pieces is refused one.

### Supplier part numbers

A supplier part number can be set on a device, a part line or an item.
`article {"part_number":"AB-1NO","article_number":"A-0110"}` sets it on every entry of that part
at once. Terminal strip parts (terminal types, accessories, jumper bars) take supplier part numbers the
same way, read from the level their part number comes from.

### Suppliers and packs

A device, a part line, an item, an enclosure, a rail or a trunking run can name its **supplier** (who it is ordered from) and its supplier part number, and a part line, an item or an enclosure can come in **packs**: `pack` is the pieces per pack, and its
quantity then counts packs (`2`, `pack of 10`). A pack is whole pieces, 1 to 10000, and never of metres. Single
pieces, and packs of each size, are rows of their own on the BOM. A strip's terminals and accessories show their supplier too. With
**Supplier Part No** among the BOM's columns, a **Supplier** column shows beside it (and in the CSV); the CSV's Unit
reads `each`, `m` or `pack of 10`. On a device and its part lines, all three are fields under Parts in both of the
device's panels.

Typed: `setprop {"device":"<id>","key":"supplier","value":"Example Supplies"}`,
`partline {"device":"<id>","add":{"part_number":"MS-10","qty":2,"supplier":"Example Supplies","pack":10}}`,
`bomitem {"description":"Cable ties","qty":2,"supplier":"Example Supplies","pack":100}`.

### Wire by the metre

A wire type with a part number adds one BOM row in metres per part number, manufacturer, colour and size: each
wire's allowance from its type, added up and rounded up to 0.5 m, marked "estimate". A cable's core adds none: it is
bought with its cable. See [styles.md](styles.md) and [Wire list and wire types](#wire-list-and-wire-types).

## Wires and cables

- **Wires** lists each wire with both ends (`-Q02:2`), their locations, size, colour, potential,
  wire type and cable. Size and colour are the resolved ones (the wire's own, else its type's). A wire with no number yet
  shows `?`; a cable core leaves the number empty, as cores carry none, unless the project numbers them (**Number cable
  cores**). In the Reports window **Group** ▸ **By wire type** shows the wire types instead of each wire.
- **Cables** lists each cable with its cable type, description, manufacturer and part number (its own, else its cable type's) and ends; a cable not drawn shows the ends it was planned with. **Include not-drawn cables** adds cables
  built in Project ▸ Cables that are not in the drawing yet.
- **Terminals** shows the terminal plan, per strip or all; see
  [terminal-strips.md](terminal-strips.md).

## Export as CSV

**Export CSV…** on a tab writes the rows shown. **Choose…** the file in the system's Save dialog (**Save as**), then **Save**. The
result says `Wrote n rows to … (m cells marked ?).` The file is UTF-8 with commas; a cell that a
spreadsheet would read as a formula (a tag such as `-K01`) is written with a leading `'`. The BOM's
CSV has a `Function` column (the functions of the devices and items in the row), a `Unit` column after `Qty` (`each`, `m` or
`pack of 10`), a `Pack size` column (the pieces in one pack; empty when it is not sold in packs), `Consumable`, `Stock length` and `Cut lengths` columns ([Consumables](#consumables)), a `Line` column when lines are nested, and
`Supplier Part No` and rating columns when they are on.

**Copy as CSV** in the head of each Project workspace tab copies the rows shown to the clipboard.

Typed: `bom {}`, `bom {"group":"part"}`, `bom {"columns":["article","rating.current"]}`,
`bom {"path":"C:/tmp/bom.csv"}`, `wirelist {}`, `wiretypes {}`, `cablelist {}`. They read only; `reports {}` opens
the window.

## Report pages

A report can be a page of the book, drawn by ECAD and kept up to date: in the Book panel, **New
page ▾** lists the page kinds. Report pages are **BOM by location**, **Terminal plan**, **Cable
schedule**, **Cable types**, **Wire list**, **Wire types**, **Fuses**, **PLC nodes** and **I/O list**; front pages are **Cover**, **Contents** and **Revision
history** (see [pages.md](pages.md)).

- Nothing can be drawn on a report page: `Page 5 is generated (BOM by location). Draw on another
  page, or add one after it with +.`
- A long report runs onto further sheets of the same page, as many rows a sheet as fit between the frame's top and
  its title block (a taller block moves rows to the next sheet). The page is numbered and counted once;
  its later sheets take the next numbers (`400`, `401`): the report page's own number starts its block, and a new
  report page in a folder with a start number takes that start. A number that another page's sheet holds is refused.
  When a report grows onto another page's number, Checks warns, naming both pages (`Terminal plan (400) runs to 408
  and meets page 403 (Field wiring)`), with **Renumber pages** as the fix; nothing is renumbered by itself.
- **Which sheet it is.** Each sheet of a table that runs onto more than one says so above it at the right, `Sheet 2 of 3`.
- **Groups stay together** on the BOM page: a group (a location, a function, …) that fits on one sheet starts on the next
  rather than breaking off. One longer than a sheet runs on, its heading repeated as `+CP1 (cont.)`.
- The cable list is a ruled table, its header row on every sheet.
- **Each sheet is a page of the Book.** The Book lists every sheet of a report as a page row of its own, by its own
  number and the report's title (`401  Terminal plan`); click one to show it. The report's own row (its first
  sheet) carries its tick and menu for the whole report; each later sheet shows the report's tick. The page bar at the
  bottom shows the page's number and its place among the book's pages (`402 · 8 of 14`), with a button for each other
  sheet; the Page card, the title bar and Home's page count count each sheet as a page too. The page remembers its sheet while the project is open. PgUp and PgDn step through the sheets, then to the page before or after. Going to a row from Reports, a
  list or Checks shows the right sheet.
- Print Book prints every sheet of every page, in order. Each sheet is a page of the book: its number in the Pages
  field prints that sheet (`401`), and a range runs over sheets (`400-402`).

Typed: `newpage {"generated":"contents"}`, `openpage {"page":"<id>","sheet":2}` (1 for the first;
the reply adds `sheet` and `sheets`; it records nothing).

### Cable types and fuses

**Cable types** (`newpage {"generated": "cable-types"}`) lists each cable type the project's cables take, by its name,
with its description, manufacturer, manufacturer part number, the used length (the sum of its cables' typed lengths, in metres) and how
many cables have it; cables with no type share a last row, `(no type)`. A cable with no typed length
(`cableedit {"cable": "-W01", "set": {"length": 12}}`) is never summed as 0: the used length sums the lengths that are
known and says how many cables it leaves out (`90 + 2 without length`; `2 without length` when none has one), and
each such cable is a Checks row of its own (**Cable with no length**).

**Fuses** (`newpage {"generated": "fuses"}`) lists every fuse: a single fuse or fuse terminal (`-F01`), and each output
of a fuse bank (`-F11:1`, `-F11:2` …), with its **Description** (what it supplies), its **Device type** (what the fuse insert is: its part line's description, else the device's description), its **Rating**, **Manufacturer**,
**Manufacturer Part No** and location. What a fuse supplies is typed: `setprop {"device": "-F01", "key": "serves", "value": "Panel lights"}` on a
single fuse or fuse terminal, `setprop {"device": "-F11", "key": "serves.1", "value": "PLC supply"}` on a bank's output
(null clears it). A bank output may have a designation of its own, `setprop {"device": "-FB01", "key": "mark.1", "value": "F01"}`, which the list shows after the bank's tag (`-FB01 F01`). A bank output's Device type and part are its insert's: the part line whose `for` names it (blank when none does). Location prints its code and description (`+CP9 - Control Panel`). The device's description is never read for Description. When nothing is typed, the
cell shows the devices the fuse feeds, worked out from the wiring and marked so: `(feeds -K01, -H01)`, and stays empty
when the wiring reaches none.

The three lists name the part as the BOM page does: **Manufacturer** and **Manufacturer Part No**. **Supplier columns on
the fuse list** (Settings ▸ Standards ▸ BOM, `bom.lists.supplier`, off by default) adds **Supplier** and **Supplier
Part No** to the fuse list (its device's supplier and supplier part number). The two cable lists take them as columns (below):
a cable's are its own `supplier` and `article_number` (`cableedit {"cable": "-W01", "set": {"supplier": "…"}}`), else
its cable type's.

### Wire list and wire types

**Wire list** (`newpage {"generated": "wires"}`) is the list a panel is wired from: one row per wire with its number, where
it goes from and to (each end as its location, device and terminal: `+CP1 -K01:A1`), size, colour, wire type, length, and
its cable and core when it is a core.

- **The order** is the order you wire in: location by location, then device by device, then terminal by terminal, by the
  **From** end. All the wires that start at one device stand together, so you connect that device and move to the next
  one beside it, and tick the rows off in turn. Wires whose From end has no location are last. The From and To ends are the
  same way round as in **Wiring ▸ Wires**, which sorts by wire number.
- **Size** and **Colour** of a core that has none of its own are its cable's.
- **Length** is the run length typed on the wire, or for a core its cable's. Not typed, it is empty. So is any other value
  not known yet. An end that lands nowhere reads `loose end`.
- A wire bridge of a terminal strip is a wire, and says so under **Cable** (`Bridge -X01`). A busbar's runs are no wires to
  connect and are not listed.

**Wire types** (`newpage {"generated": "wire-types"}`, or as rows `wiretypes {}`) says what wire to buy: a row per wire
type, size and colour, with its description, manufacturer, manufacturer part number, how many wires, and two lengths.

- **Run length (m)** sums the lengths typed on its wires and says how many have none (`12.5 + 3 without length`).
- **Estimate (m)** is what the BOM lists: each wire at the type's **allowance**, rounded up to 0.5 m. It does not use the typed
  lengths. It is empty when the type has no allowance. The BOM rounds once for each part, size and colour, so where two types are the
  same part it can be up to 0.5 m less than their rows together; and it lists only types with a part number.
- A cable's cores are not loose wire: they are counted on **Cable types**, with their cable. Wires with no type are the last rows,
  `(no type)`.

### Cable list columns

The cable schedule and the cable-type list each print the columns the project chooses, in its order, as words
separated by commas (Settings ▸ Standards ▸ BOM), as the BOM page does. Description is one of them and takes the room
the others leave; each word once.

- **Cable list columns** (`bom.cables.columns`): `tag` (**Tag**), `type` (**Cable type**), `description`, `maker`
  (**Manufacturer**), `part_number` (**Manufacturer Part No**), `supplier`, `article` (**Supplier Part No**), `cores`,
  `used`, `spare`, `from` and `to` (each end as its location and the devices there), `from_location` and
  `to_location` (**From location**, **To location**: the location's code, then ` - ` and its description when the
  location list has one, `+CP1 - Control panel`), `length` (**Length (m)**) and `designation`. Built in: `tag, type,
  description, maker, part_number, cores, used, spare, from, to, length, designation`. A drawing pack's set:
  `setdefault {"key": "bom.cables.columns", "value": "tag, description, from_location, to_location, maker,
  part_number, length"}`.
- **Cable type list columns** (`bom.cable_types.columns`): `type` (**Cable type**), `description`, `maker`,
  `part_number`, `supplier`, `article`, `used_length` and `cables`. Built in: `type, description, maker, part_number,
  used_length, cables`.

**Spare** is the cable's cores less the ones it uses; it stays blank when its core count is unknown (set its cores or
a type such as `7G1.5`). A text wider than its column (a description, an end) wraps onto more lines in that column,
never shrunk and cut; the numbers stay on one line.

### BOM page form

The BOM page is a list (the default) or a **ruled** table as a drawing pack prints it: Settings ▸ Standards ▸ BOM ▸
**BOM page form**. The ruled form gives each group a heading (a location's code, then ` - ` and its description when the
list has one) and its own ruled table with a header row. A row lists one part with every tag that uses it; a long
list of tags wraps onto more lines in its cell. A sub-part follows its device.

**Item numbers.** The BOM page's first column, **Item**, numbers its rows 1, 2, 3… in the order it prints them, through
every location or group, in both forms. The numbers are worked out, not stored: add or remove a part and the rows after it
move up or down. A part listed at two locations has a row, so a number, at each. The cuts under a row, and a device with no
part chosen, have none. The BOM table in Devices and
Reports, its CSV and the `bom` command start with the same **Item**: the number the BOM page gives that row. Grouped
another way than the page, a row lists every number its part has there (`7, 19`).

- **BOM page columns:** the columns and their order, as words separated by commas. Built in: `item, tag,
  description, maker, part_number, supplier, article, qty, unit` (**Item**, **Tag**, **Description**, **Manufacturer**, **Manufacturer Part
  No**, **Supplier**, **Supplier Part No**, **Qty**, **Unit**: `m`, `each`, `pack of 10`); `location` and `function`
  can be added. Each word once, and `description` among them (it takes the width the others leave). A drawing pack's
  set without supplier and unit: `tag, description, maker, part_number, article, qty`. The headings are English words
  the translation system takes, and a field renamed in Settings ▸ Checks heads its column by that name (so
  Manufacturer Part No can read Reference).
- **BOM page grouped by:** `location` (the default), `function`, `type` (the device group) or `none` (one table). The
  [Consumables](#consumables) follow in a group of their own, then what has no part, whatever the grouping.
- **BOM page tags:** `each` (every tag) or `runs` (three or more tags of one prefix in a row read `-X01…-X05`).

The BOM table and its CSV keep their own columns, with Supplier beside Supplier Part No ([Suppliers and packs](#suppliers-and-packs)). Typed:
`setdefault {"key": "bom.page.form", "value": "ruled"}` (and `bom.page.columns`, `bom.page.group`, `bom.page.tags`).

## Limits

- The report generator is not built: each report has one built-in table layout; its layout, place
  in the book and settings show a dash or are greyed in Project ▸ Reports.
- No XLSX export.
- A part line's kit and `for` have no field yet, nor has a length's way back to pieces: they are the `partline`
  command; the parts catalogue comes later.
- Import in the Project workspace is greyed: there is no importer yet.
