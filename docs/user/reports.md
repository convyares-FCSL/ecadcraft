# Reports: the BOM, lists and report pages

ECAD works out its reports from the drawing: the bill of materials (BOM), the wire list, the cable
list and the terminal plans. They are never stored, never edited by hand and stay live: there is no
refresh button. A list or report page on screen follows your edits a moment after them; any other is worked out when you
open it, and always before a print, an export or a release. A report can be exported as CSV or Excel, or added to the book as a report page that prints
with the drawings.

## Where the reports are

Each list lives in the workspace of what it lists, as that workspace's own table:

| Report | Where | Reads | Exports |
| --- | --- | --- | --- |
| Parts list (the BOM) | Devices ▸ Parts list | Devices, part sets | CSV, Excel |
| Purchase list | Devices ▸ Purchase list | Devices, part sets | CSV, Excel |
| Terminal plans | Terminals | Terminals, cables | CSV, Excel |
| Terminal list | Terminals ▸ Terminal list | Terminals, what lands on their clamps | CSV, Excel |
| Device list | Devices | Devices, their parts | CSV, Excel |
| Cable list | Wiring ▸ Cables | Cables, cores | CSV, Excel |
| Connector plan | Wiring ▸ Connectors | Connectors, what is drawn to them | CSV, Excel |
| PLC node overview | PLC | PLC slots, channels | CSV, Excel |
| I/O list | PLC ▸ I/O list | PLC channels, where their wires go | CSV, Excel |
| Wire list, wire types | Wiring ▸ Wires | Wires | CSV, Excel |
| [Labels](labels.md) | Release ▸ Labels | Wires, cables, terminals, devices | CSV, a file for each kind |

**Devices ▸ Parts list** is a table like the others: a **Search** box, the chips **All** and **Marked ?** with
their counts, **BOM setup…** ([How it is bought](#how-it-is-bought)), and **Columns** (rating columns, web addresses, part lines under their device).
It always has the supplier, the Supplier Part No and the unit; tick them under **Columns** to have them on the list's page too. **Columns ▸ Rating** offers
the rating fields some device has a value for; another shows there once a device has one (set it in the
device's Properties, under Rating); **Part type** shows what each part is on its device; a [user field](properties.md#user-fields) with a name has a tick too: one
column for each name, filled by every device, item, enclosure and cable with a field of that name (values that differ in a row are
listed, `C100, C200`). A cable's own are columns of the [cable schedule](#change-what-a-report-lists) you can add. The
ribbon has **Add item** (an item on no page), **By part** (group by part and not by location), **Export**
([CSV or Excel](#export-as-csv-or-excel)) and **Add to project** (its page in the book). **Devices ▸ Purchase list** is
[what to order](#the-purchase-list), with the same buttons and **By supplier**.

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
**Type its part…** goes to the device with its Parts (BOM) section open, or to the enclosure or run on its panel page,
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
- A device's main part is set with `partset {"device": "-K01", "manufacturer": "Generic", "manufacturer_part_no":
  "CT-9A", "supplier": "…", "supplier_part_no": "…"}` (only the fields given change; `"remove": true`
  clears the part), or one field at a time: `setprop {"device": "-K01", "key": "manufacturer", "value": "Generic"}` (also
  `manufacturer_part_no`, `supplier`, `supplier_part_no`). `"qty": "2"` and `"unit": "m"` say how many of it
  the device takes, as on a part line; with none given, one. The quantity is typed beside the Parts list
  ([How many a device takes](#how-many-a-device-takes)). A device has one main part, so a second `partset` edits the same
  line; its answer counts the device's accessories and names `partline`, which adds another line
  ([Part lines](#part-lines)).
- **Group** chooses **By location** (one block per location, the default) or **By part** (the
  whole project together).
- **Columns ▾** adds **Supplier Part No**, **Datasheet** and **Link** ([web addresses](devices.md#datasheet-and-link)), **Rating ▸** (one column per rating field, such as Rated
  current), and, by location, **Lines under devices** (each device's part lines under it, marked
  `↳`). These choices are project defaults, also in Settings ▸ Lists and release ▸ Parts list.
- A supplier part number or rating is shown only when every device in the row has the same one. When
  they differ (another value, or none), the cell shows `?` and its flag says which devices have
  which value.

### How it is bought

The device list says what the design needs: 12 terminals. The BOM also says how to buy them. **Qty** is the first and is
always counted; **Order qty**, beside it, is the second: `3 packs of 5`.

**BOM setup…** over the Parts list asks two things:

| Choice | Offers | Built in |
| --- | --- | --- |
| **Cables** | **Premade only**, **All** or **None** | Premade only |
| **Wires** | **Left out** or **Listed, in metres** | Left out |

They are kept in the project. With **Keep as the company's defaults** ticked they go to the company standard, and every project on
that standard starts from them. They are also in Settings ▸ Lists and release ▸ Parts list (`bom.cables`, `bom.wires`).

#### Each, by the metre or by the pack

**Unit**, on a row of the Parts list or the Purchase list, says how the part is bought. Double-click it and pick:

- **each**: one by one. Qty counts pieces.
- **m**: by the metre. Qty is a length.
- **How many in a pack**: type `10`, or the sizes it is sold in, `1, 5, 10`. The Unit then says **pack**, and **Pack size**
  beside it can be changed. Only a part bought by the pack has a pack size.

Qty goes on counting pieces or metres; the **Order qty** is the whole packs that cover it. Pick several rows and change one of
them, its Unit, Pack size or Order qty, and all of them change in one step. The Unit and the Pack size are the part's, so they are
written wherever it is used. Wires and cables are bought as their types say. The page and the files say **each** or **m** under
Unit, which is what Qty counts.

**Pack sizes.** A part can be sold in several sizes: type them in **Pack size** as a list, `1, 5, 10`. `1` says that it
is sold singly too. For a part in metres a size is a reel's length, `25, 100`. A part line, an item, an enclosure, a cable, and a
wire or cable type each have the field. Two of one part are one row whatever sizes each of them names: the row knows them all.

**What ECAD orders.** A row is ordered in one pack size, in whole packs, enough for its Qty: 12 in packs of 5 is `3 packs of 5`, and
130.5 m in reels of 100 m is `2 × 100 m`. Until you pick a size it is the smallest the part comes in, so a part that is sold singly
is ordered as its Qty, and so is one with no pack size known. A part cut from [stock lengths](#parts-cut-from-stock) is ordered
in those.

It is worked out for each row of the BOM as it is grouped. By location, two panels with 4 terminals each, sold in fives, are two
orders of `1 pack of 5`, so each panel's box can be put together on its own; by part, they are one order of `2 packs of 5`.

**Picking a size.** Double-click the **Order qty** cell, or press Enter on it. Its list has a line for each size the part comes in: `12
each`, `3 packs of 5`, `2 packs of 10`. Pick one, and the row is ordered in that size from then on: when the design needs 21,
it says `5 packs of 5`. While the part no longer comes in that size, the row is ordered in the smallest again.

**Typing your own.** Type in the cell instead: a number (`14`) or any words (`1 x 25 m reel`), even where the Qty is not known. It is
your own order, whatever packs there are. (`packs of 5` typed picks that size, when the part comes in it.) **Order as worked out**, in
the list once you have, takes back what you picked or typed. Each takes one step and Undo takes it back.

- What you typed stays when the design changes. When the row's Qty is no longer the one you typed it for, the Parts list
  shows both in the Qty cell (`14 (was 8)`), the printed page and the CSV say `(typed for 8)` after the order, and Checks lists
  **Order qty typed for another Qty** (`order-qty-changed`, a note). Type the order again to say that it is still right.
- It belongs to the row as the BOM is grouped: an order picked or typed by location shows by location, and comes back when you
  group that way again. By part has its own.
- A row with neither a manufacturer part number nor a description cannot take one: nothing says which row it is.

#### Rolled up to a level

With [locations inside locations](locations.md#levels) the BOM by location has a block for each one, in the order of the tree. **Roll up
to level**, in the Properties of the parts list's page, gathers them: at level 2 of `+SITE+ROOM+CP1` everything under a room is listed as that room's, at level 1 as the site's. A
location above that level keeps its own block. The Parts list, the BOM page, the CSV and the references on panel labels all follow. **By
part** and the other groupings do not change.

- One part in two cabinets of a room is then one row, with the Qty of both, and its packs are counted once for the row: 4 and 4 in packs
  of 10 are `1 pack of 10`, not two.
- An **Order qty** picked or typed for a cabinet's row stays that row's: it is not added to the room's, which was not what was typed. It
  is there again when the BOM lists every location. Until the room's row has an order of its own, Checks says which order is not
  counted and for which location (`order-qty-changed`).

**On the BOM or not.** Under Parts (BOM) in Properties, one row, **BOM**, has the tick **Include in BOM**. Clear it on a device, a
part line, an item, an enclosure, a run or a cable, and it is not listed, and Checks does not ask for its part. A wire type and a
cable type have **Include in BOM** too. For a cable: its own tick wins over its type's, and its type's wins over BOM setup. A wire
follows its type, then BOM setup.

Typed: `bomsetup {"cables":"all","wires":"in"}` (with `"level":"standard"` for the company's defaults; `null` clears
one), `bought {"row":…,"by":"pack","pack_size":"1, 5, 10"}` (or `"by":"each"`, `"by":"m"`; `row` can be a list),
`bomorder {"row":…,"order":"packs of 5"}` (`row` as `bom` answers it; `packs of 1` is singly, `14` or `1 x 25 m reel` an
order of your own, `null` as worked out), and `on_bom` on
`partset`, `partline`, `bomitem`, `enclosure` and `rail` (`"listed"`, `"consumables"` or `"left_out"`).

**What is stored.** A part holds its pack sizes and where it is listed; the project holds the two choices, over the
standard's, and the parts list's report its level. A row's Order qty keeps the pack size picked, or the order typed and the Qty it was typed for, with the row it is on
(the section, the group and the part).
A row is known by its part and location, not by its place in the list, so nothing moves when rows are added. How many
packs that makes is never stored.

### How many a device takes

Click a row of the Parts list. Beside [the row's own Unit and Pack size](#each-by-the-metre-or-by-the-pack), Properties shows, for each device that uses the part, **Qty** (`2`, or `2.5 m` for a length),
**Unit** and **Pack size**; with more than one device, choose which at the top. What is typed is the device's own, one undo step
each, and the list counts it at once. A device's own properties do not have them.

### Part lines

A device or terminal strip can carry more parts than its own: an auxiliary contact block, a
memory card, fuse inserts. Each is an **accessory** (a part line) with a manufacturer part number, manufacturer, description, supplier,
supplier part number, pack sizes, quantity, unit, stock length, the ticks **Include in BOM** and **Consumable**, kit and, for a fuse bank or a strip, `for` (the fuses or positions it
serves, such as `1-2`: its quantity is per fuse). An accessory may come from another manufacturer than the device's main
part. Line `n` is the device's `n`th accessory: removing one closes the gap. They are added, edited and removed in the device's
properties, in Draw and in Devices alike: **+ Accessory** under Parts, and a click on a line's card shows its fields. **Make main part**, under a picked accessory, makes it the device's main part and puts the main part in its place, in one step; what is
bought stays the same (a main part has no part type, kit, `for` or half, so those go). A terminal strip has none: its terminals are its main part. The main part's **Description** is its own, and shows the
device's while it is blank. **Qty** is the line's own quantity (per fuse for a `for`
line; `2.5 m` counts metres, and a bare number keeps the unit), **Unit** makes a length pieces again (`each`) or pieces a length (`m`), and the total the BOM buys is shown under it when the
two differ (`1 each, 3 in all`). **Kit** names the kit an accessory belongs to, and **For**, on a fuse bank or a strip, the fuses or
terminals it serves (`1-3, 5`).
**Part type** says what an accessory is: Contact block, Suppressor, Operator or handle, Fuse, Memory card, Plug or connector, Marker
or label, Cover or barrier, Mounting, Spare, or **Custom** with a name you type. **Save as type** under that name puts it on
the list for the next one (Settings ▸ Lists and release ▸ **Part types of your own** lists yours: rename one there and every accessory that has it follows; delete one and they keep the name). Left alone it reads **Accessory**, and nothing asks for
it. The main part reads **Main part**. A part type changes no quantity, no tick and nothing that is bought. **Columns ▸ Part type** shows it on the BOM, where the
**Search** box and the sort work on it as on any column; a part that is a contact block here and a spare there is still one row, and lists both.

A terminal given another number, typed or by Renumber, keeps its place in a part line's `for`, as in a jumper bar.

Typed: `partline {"device":"<id>","add":{"manufacturer_part_no":"AB-1NO","manufacturer":"Generic","description":"Aux block 1NO"}}`;
`"set"` or `"remove"` with the line's number edits or removes one. `partline {"device":"<id>","line":0,"repeats":"merge"}`
makes the lines that repeat one part one line with their quantities added up (`"remove"`: with the kept line's own);
line 0 is the main part. `partline {"device":"<id>","line":1,"main":true}` makes line 1 the main part. `"type"` in `add` or `set` is the part type: `contact_block`, `"custom:Brake"`, a saved one's name, `null` for
none; `partline {"device":"-K01"}` answers the lines and the type of each, and `customtype {"device":"-K01","line":1,"save_as":"Brake"}` saves one. `repeats` is what the two buttons of the Checks row **Same part listed twice on one device** run.

### Items

Material that belongs to no device (trunking and DIN rail in metres, crimps, cable ties) is an
**item**: one part, a quantity, a unit (pieces or metres), a location (its own, else the
project's) and, when it has them, a function (what it is for) and a tag. It is on no page. In Devices ▸ Parts list, **Add item** opens a line over the list: type what the
item is and press Enter (or **Add**) to add it, one step (left blank, it is added without a description and Checks
lists it with the required-blank row for an item's description until one is typed); Esc or **Cancel** closes the line. A row
that is one item shows that item in Properties: its part, with Qty (`3 m` counts metres), Pack size, Stock length and the ticks
**Include in BOM** and **Consumable**, and its Tag, Location and Function. The last two are typed as their tags (`=PUMP`); a new tag joins the
project's list. A tag (`-WD1` on a trunking) is optional: the BOM lists the item under it, two items may have the same one,
and numbering never changes it. A row's right-click **Delete item** removes
it. Clicking an item row says
`Items are on no page.`

Typed: `bomitem {…}`; `bomitem {"item":"<id>","delete":true}` removes one.

### What a panel layout draws

An enclosure and the rails and trunking runs drawn on its panel layout page are on the BOM by
themselves once their part names something to buy (with none, Checks lists them as **No part chosen**), as items at
the enclosure's location: the enclosure by its part (`Enclosure 600 × 800 × 250`,
one piece), and each rail or trunking run by its part in metres of its cut length (`DIN rail TS35 × 7.5`,
`Trunking 60 × 80 slotted`). A comb busbar has the one row of its device, one piece, or in metres as long as the devices it lies across (see
[Comb busbars](panel-layout.md#comb-busbars)). The part of an enclosure, a rail or a trunking run is a part line like an item's: manufacturer and manufacturer part number,
supplier and supplier part number, each cleared on its own. Supplier,
Supplier Part No and Description are fields beside Manufacturer Part No in the right panel, and an enclosure has pack sizes too.
Runs of one part add up, to the millimetre; runs with no manufacturer part number (a supplier or supplier part number only) add up
by what they are. A fitted plate with a part is one piece (`Gland plate 200 × 100`). Cut-outs and dimensions are not on the BOM. Keep items for what is not drawn: an item
with the part number of a drawn run or enclosure is counted twice, and Checks lists it as
`loose-and-drawn`. In `bom {}` such a row's `entries` name the `enclosure` or the `panel_item`.

### Consumables

What is cut or used up is in a group of its own, **Consumables**: after the devices and the wires and cables, and before **No
part chosen**, on screen, on the BOM page and in the CSV, however the BOM is grouped. By location, each location's consumables
stand together (`Consumables, +CP1` on the page).

- **DIN rail, trunking and busbar** are there by what they are. The tick **Consumable** under their part is on; clear it, and
  that run is listed with the devices.
- **Ferrules** are there when the wire's size has one in its [wire type](styles.md#wire-types): one for each end of every wire of
  that size, so two for each wire, in the packs it is sold in. Sizes and types that name the same part add up in one row, which is the
  whole project's, at no location. They are listed whether or not the wire itself is on the BOM. A cable's core and a
  busbar's run are not counted, nor is a line with a free end, which is no wire yet. A ferrule goes by the wire's size,
  whatever its colour.
- **Anything else** is there when somebody ticks **Consumable**: on a device's part or part line, an item (labels, cable
  ties, ferrules you count yourself), an enclosure, a strip's accessories and terminal types (on the strip, or for every strip in Settings ▸ Terminals and
  connectors ▸ Strip parts) or a gland type (Settings ▸ Wires and cables ▸ Gland types). It is off until then.
- A part that is ticked in one place and not in another has a row in each group.
- On screen a **Consumable** column shows as soon as a row has one, and a **Cut lengths** column as soon as a part is cut from stock. The CSV always has both (`yes` or empty), so a buyer can
  filter on it.

Typed: `partline {"device":"<id>","line":1,"set":{"on_bom":"consumables"}}`, `partset {"device":"-WB1","on_bom":"consumables"}`,
`bomitem {"description":"Ferrules","on_bom":"consumables"}`, `rail {"item":"<id>","on_bom":"listed"}`; `null` goes back to what the
thing is. A gland has no tick.

### Parts cut from stock

A part counted in metres can have a **Stock length**: the length one piece is sold in, `2` or `2 m`. The BOM then buys whole
pieces, with the lengths to cut beside them: `2 × 2 m`, cut to `1.2 m, 0.45 m, 0.45 m`. Without one it is listed in metres.
A rail or trunking run is one cut, as long as it is drawn, up to the next whole millimetre; a comb busbar in metres as long as the devices it
lies across; a part line or an item in metres is one cut of its Qty.

**How the pieces are counted.** The cuts are taken longest first, each from the first piece that still has room for it, else from
a new piece. What the BOM buys is the number of pieces that plan uses, so it is always enough. The plan is not always the best
one there is: with many cuts of mixed lengths it can ask for a piece more than the best plan would, never for one less.

- **By location**, each location buys its own pieces. **By part**, the cuts of every location are taken from the same pieces, so
  the total can be lower.
- **A saw cut's loss** is not counted unless somebody types one: Settings ▸ Lists and release ▸ Parts list ▸ **Lost at each saw cut**
  (`bom.saw_cut`, 0 mm built in). It is then taken off a piece for each further cut from it.
- **A cut longer than the stock length** cannot be made in one piece, and ECAD never joins two. The BOM buys the pieces that
  cover it, used for nothing else, and Checks lists it: **Cut longer than its stock length** (`cut-too-long`).
- Runs of one part with different stock lengths are rows of their own.

The CSV has a **Stock length** and a **Cut lengths** column; its `Qty` is then the number of pieces and its `Unit` `length of 2 m`. On
the page the cuts are listed under the description.

Typed: `rail {"item":"<id>","stock_length":2}` (also `trunking`, `partset`, `partline`, `bomitem`), `null` to clear it. A part counted in
pieces is refused one.

### Supplier part numbers

A supplier part number can be set on a device, a part line or an item.
`partfield {"manufacturer_part_no":"AB-1NO","manufacturer":"Generic","field":"supplier_part_no","value":"A-0110"}` sets it wherever that part is used,
at once, as typing it on the [purchase list](#the-purchase-list) does. Terminal strip parts (terminal types, accessories, jumper bars) take supplier part numbers the
same way, read from the level their part number comes from.

### Suppliers

A device, a part line, an item, an enclosure, a rail or a trunking run can name its **supplier** (who it is ordered from) and its supplier part number.
A strip's terminals and accessories show their supplier too. With
**Supplier Part No** among the BOM's columns, a **Supplier** column shows beside it (and in the CSV); the CSV's Unit
reads `each`, `m` or `length of 2 m`. On a device and its part lines, all three are fields under Parts in both of the
device's panels.

Typed: `setprop {"device":"<id>","key":"supplier","value":"Example Supplies"}`,
`partline {"device":"<id>","add":{"manufacturer_part_no":"MS-10","qty":2,"supplier":"Example Supplies","pack_size":"1, 10"}}`,
`bomitem {"description":"Cable ties","qty":2,"supplier":"Example Supplies","pack_size":100}`.

### Wires and cables on the BOM

What [BOM setup](#how-it-is-bought) and the ticks list is a group of its own, **Wires and cables**, after the parts. It is the
whole project's, however the BOM is grouped.

- **Wire** is one row in metres per part number, manufacturer, colour and size, for each wire type with a part number in any size. A wire with a
  length typed counts that length; one with none counts its type's **allowance**. The row says how many: `12 wires, 3
  estimated`. With an estimate in it the Qty is rounded up to 0.5 m; without one it is the typed lengths as they are. A wire with neither is
  said (`2 without length`), and when no length is known at all the Qty is empty: an Order qty can still be typed there. A
  cable's core adds none: it is bought with its cable.
- **The part number** is the one the wire type has for the wire's size and colour. Where it has none for them, the row stands by
  size and colour with its length and no part number, so a thinner wire or one of another colour is never bought in its place. The wire
  types list and the CSV files go by the same rule.
- **Cables** of one part are one row with their tags. **Supplied**, on the cable or its type, says how: **Premade** is counted in
  pieces, **From a reel** (what a cable is until somebody says) in metres of the typed lengths. The row says how many have none.

See [styles.md](styles.md) and [Wire list and wire types](#wire-list-and-wire-types).

## Wires and cables

- **Wires** lists each wire with both ends (`-Q02:2`), their devices and locations, size, colour, potential,
  wire type, length, ferrule, page, cable and core. Type, size and colour are the wire's own, else [its potential's](wires.md#the-wire-a-potential-takes). A wire with no number yet
  shows `?`; a cable core leaves the number empty, as cores carry none, unless the project numbers them (**Number cable
  cores**). In the Reports window **Group** ▸ **By wire type** shows the wire types instead of each wire.
- **Cables** lists each cable with its cable type, description, manufacturer and part number (its own, else its cable type's) and ends; a cable not drawn shows the ends it was planned with. **Include not-drawn cables** adds cables
  built in Wiring ▸ Cables that are not in the drawing yet.
- **Terminals** shows the terminal plan, per strip or all; see
  [terminal-strips.md](terminal-strips.md).

## Export as CSV or Excel

**Export CSV…** on a tab of the Reports window writes the rows shown. **Choose…** the file in the system's Save dialog (**Save as**), then **Save**. The
result says `Wrote n rows to … (m cells marked ?).` The file is UTF-8 with commas; a cell that a
spreadsheet would read as a formula (a tag such as `-K01`) is written with a leading `'`. The BOM's
CSV has a `Function` column (the functions of the devices and items in the row), an `Order qty` column after `Qty`, a `Unit` column (`each`, `m` or
`length of 2 m`), a `Pack size` column (the sizes it is sold in; empty when none is known), `Consumable`, `Stock length` and `Cut lengths` columns ([Consumables](#consumables)), a `Line` column when lines are nested, and
`Supplier Part No` and rating columns when they are on.

**Excel** writes the rows and columns shown as an `.xlsx` workbook. The headings stay in view when you scroll and
each has a filter. A number is a number, with its unit in the heading (`Size (mm²)`), so it adds up and sorts; a value with
another unit (`18 AWG`) stays text. A tag such as `-K01` is text as you typed it, with no leading `'`, and nothing in the file
is a formula. A cell marked `?` is written `?`.

Every list has both, with the rows and columns it shows (a column you hid is left out): **Export** on the
ribbon has **CSV** and **Excel**, the one you used last first. CSV copies the rows shown to the clipboard; Excel asks for the
file, which starts in the project's `export` folder. The parts list and the purchase list have **CSV file** too: type the file over the list,
then **Save**. A table with no Export on its ribbon has **Copy as CSV** and **Save as Excel…** over it. A release writes all its lists as one workbook too, a sheet for each
([Releases](releases.md)).

Typed: `bom {}`, `bom {"group":"part"}`, `bom {"columns":["supplier_part_no","part_type","rating.current"]}`,
`bom {"path":"C:/tmp/bom.csv"}`, `bom {"path":"C:/tmp/bom.xlsx"}` (Excel, by the name), `wirelist {}`, `wiretypes {}`, `cablelist {}`. They read only; `reports {}` opens
the window.

## Report pages

A report can be a page of the book, drawn by ECAD and kept up to date: in the Page browser, **New
page ▾** lists the page kinds. Report pages are **Parts list** (the BOM), **Purchase list**, **Device list**, **Terminal plan**, **Terminal list**, **Connector plan**, **Cable
schedule**, **Cable types**, **Wire list**, **Wires between cabinets**, **Wire types**, **Fuses**, **PLC nodes**, **I/O list**, **I/O test sheet** and **Network**; front pages are **Cover**, **Contents** and **Revision
history** (see [pages.md](pages.md)).

- Nothing can be drawn on a report page: `Page 5 is generated (Parts list). Draw on another
  page, or add one after it with +.`
- A long report runs onto further sheets of the same page, as many rows a sheet as fit between the frame's top and
  its title block (a taller block moves rows to the next sheet). The page is numbered and counted once;
  its later sheets take the next numbers (`400`, `401`): the report page's own number starts its block, and a new
  report page in a folder with a start number takes that start. A number that another page's sheet holds is refused.
- **Pages after a report keep their numbers while you draw.** An edit can make a report longer or shorter; its number of
  sheets, and so the numbers of the pages after it and the book's page count, move together the next time a report is
  opened, printed, exported or released.
  When a report grows onto another page's number, Checks warns, naming both pages (`Terminal plan (400) runs to 408
  and meets page 403 (Field wiring)`), with **Renumber pages** as the fix; nothing is renumbered by itself.
- **Which sheet it is.** Each sheet of a table that runs onto more than one says so above it at the right, `Sheet 2 of 3`.
- **Groups stay together** on the BOM page: a group (a location, a function, …) that fits on one sheet starts on the next
  rather than breaking off. One longer than a sheet runs on, its heading repeated as `+CP1 (cont.)`.
- The cable list is a ruled table, its header row on every sheet.
- **Each sheet is a page of the book.** The Page browser lists every sheet of a report as a page row of its own, by its own
  number and the report page's description (`401  Terminal plan`); click one to show it. The report's own row (its first
  sheet) carries its tick and menu for the whole report; each later sheet shows the report's tick. The page bar at the
  bottom shows the page's number and its place among the book's pages (`402 · 8 of 14`), with a button for each other
  sheet; Page properties, the title bar and Home's page count count each sheet as a page too. The page remembers its sheet while the project is open. PgUp and PgDn step through the sheets, then to the page before or after. Going to a row from Reports, a
  list or Checks shows the right sheet.
- Printing prints every sheet of every page, in order. Each sheet is a page of the book: its number in the Pages
  field prints that sheet (`401`), and a range runs over sheets (`400-402`).

Typed: `newpage {"generated":"contents"}`, `openpage {"page":"<id>","sheet":2}` (1 for the first;
the reply adds `sheet` and `sheets`; it records nothing).

### Cable schedule

**Cable schedule** (`newpage {"report": "Cable schedule"}`) lists every cable, drawn or not, by its tag: its cable type,
description, manufacturer and manufacturer part number, its cores, how many are used and how many are spare, where it runs
from and to, and its length in metres. It is a ruled table.

- **From** and **To** are each end's location and the devices there: `+CP1 -X01`, or `-X01` alone while it has no location. A cable no core of which ends at a device shows the ends
  you planned. **From location** and **To location**, which you can add, are the location's tag, then ` - ` and its
  description when the location list has one (`+CP1 - Control panel`).
- **Spare** is the cable's cores less the ones it uses; it stays blank when its core count is unknown (set its cores or
  a type such as `7G1.5`).
- A text wider than its column (a description, an end) goes on in more lines in that column, never shrunk and cut; the numbers
  stay on one line.
- In a place, it has the cables with **an** end there: a cable between two cabinets is on the list of both, so each cabinet's
  installer sees it.

### Connector plan

**Connector plan** (`newpage {"report": "Connector plan"}`) is what you wire a plug and socket from: a row for each pin of each
connector that has a socket and a plug, the pin in the middle, what lands on the socket at its left and on the plug at its right.
Read a row across to follow a wire through the connector.

- Each side has its other end (**Socket: from**, **Plug: to**), wire number, size, colour, cable and core. You can add each half's
  location, the pin's potential and where it is drawn. The pin's description, what it carries, is beside the pin.
- **Every pin is listed**, drawn or not, so the spare ones show. A pin with nothing drawn on it is blank on that side.
- A line that lands on nothing reads `loose end`, and one that ends at an arrow with no other end reads the arrow's name (`24V >`).
- Several wires on one side of a pin are in one cell, in the same order in each column (`1.5, 0.75`), `—` where one has no value.
- In a place, it has the connectors with **either** half there.
- A bulkhead has no halves, so it is not on it.

**Wiring ▸ Connectors** is the same list on screen, with **Add to project** and **Update page**. Double-click a row to go to where
its pin is drawn; the connector picked is in Properties. Nothing is typed in the list: the drawing says what is on a pin.

### Device list, terminal list and I/O list

**Device list** (`newpage {"report": "Device list"}`) has a row for every device: its tag, description, location, function,
manufacturer, manufacturer part number, rating, and each place of the circuits it is drawn at, once, or `not drawn`. You can add the device type, supplier, how many parts it
has, heat loss, size, how it is mounted, whether the parts list has it, its symbol, web addresses and [user fields](properties.md#user-fields). It is the list in **Devices**.
What a device draws, whether it is in its panel and what is still to draw are on the screen alone: they are work to do.

**Terminal list** (`newpage {"report": "Terminal list"}`) has a row for every terminal, under a heading for each strip with its location
and how many of its terminals are drawn. The terminal is in the middle, with what lands on clamp 1 at its left and on clamp 2 at its right: where the wire
goes, its cable, core and wire number. **Several wires on one clamp** have a line each, so a wire reads across to its own target. A
file has them in one cell, in the same order in each column. A three-level terminal has a row for each level. To see the
strip drawn, or to give every accessory and marker, add a [terminal plan or terminal strips page](terminal-strips.md#strip-pages).

**I/O list** (`newpage {"report": "I/O list"}`) has a row for every channel of every slot, wired or not: see
[PLC](plc.md#plc-pages-and-lists).

- In a place, the device list has the devices there, the terminal list the strips there and the I/O list the nodes there.
- **Terminals ▸ Terminal list** and **PLC ▸ I/O list** are the same lists on screen. Nothing is typed in them: terminals are
  changed on **Terminals ▸ Strips**, channels on **PLC**. Double-click a row to go to where it is drawn; its strip or slot is in Properties.
- A file has what the page says in its headings and marks in columns of its own: the strip and its location, the node, its network and slot, and each row's **State**.

### Cable types and fuses

**Cable types** (`newpage {"report": "Cable types"}`) lists each cable type the project's cables take, by its name,
with its description, manufacturer, manufacturer part number, the used length (the sum of its cables' typed lengths, in metres) and how
many cables have it; cables with no type share a last row, `(no type)`. A cable with no typed length
(`cableedit {"cable": "-W01", "set": {"length": 12}}`) is never summed as 0: the used length sums the lengths that are
known and says how many cables it leaves out (`90 + 2 without length`; `2 without length` when none has one), and
each such cable is a Checks row of its own (**Cable with no length**). Manufacturer, Manufacturer Part No and the two supplier columns
are what its cables agree on, their own else the type's. Where they name different ones the cell says so and names them
(`differ: Copperline, Fieldbus Co`); a cable that names none does not count. In a place, it counts the cables with **an** end there: a
cable between two locations is on the list of both.

**Fuses** (`newpage {"report": "Fuses"}`) lists every fuse: a single fuse or fuse terminal (`-F01`), and each output
of a fuse bank (`-F11:1`, `-F11:2` …), with its **Description** (what it supplies), its **Device type** (what the fuse insert is: its part line's description, else the device's description), its **Rating**, **Manufacturer**,
**Manufacturer Part No** and location. What a fuse supplies is typed: `setprop {"device": "-F01", "key": "serves", "value": "Panel lights"}` on a
single fuse or fuse terminal, `setprop {"device": "-F11", "key": "serves.1", "value": "PLC supply"}` on a bank's output
(null clears it). A bank output may have a designation of its own, `setprop {"device": "-FB01", "key": "mark.1", "value": "F01"}`, which the list shows after the bank's tag (`-FB01 F01`). A bank output's Device type and part are its insert's: the part line whose `for` names it (blank when none does). Location prints its code and description (`+CP9 - Control Panel`). The device's description is never read for Description. When nothing is typed, the
cell shows the devices the fuse feeds, worked out from the wiring and marked so: `(feeds -K01, -H01)`, and stays empty
when the wiring reaches none. **Item** numbers the rows as they are listed. In a place, it has the fuses whose device is there.

The three lists name the part as the BOM page does: **Manufacturer** and **Manufacturer Part No**. **Supplier** and **Supplier
Part No** are columns you can add in [their report](#change-what-a-report-lists), and in the cable schedule's. A fuse's are its device's. A cable's are its own `supplier` and `supplier_part_no`
(`cableedit {"cable": "-W01", "set": {"supplier": "…"}}`), else its cable type's.

### Wire list and wire types

**Wire list** (`newpage {"report": "Wire list"}`) is the list a panel is wired from: one row per wire with its number, the
location it goes from and the device and terminal there (`+CP1`, `-K01:A1`), where it goes to, its size, colour, potential,
wire type, length, ferrule and page, and its cable and core when it is a core.

- **The order** is the order you wire in: location by location, then device by device, then terminal by terminal, by the
  **From** end. All the wires that start at one device stand together, so you connect that device and move to the next
  one beside it, and tick the rows off in turn. Wires whose From end has no location are last. The From and To ends are the
  same way round as in **Wiring ▸ Wires**.
- **Size**, **Colour** and **Length** of a core that has none of its own are its cable's.
- A value that is not known is empty. An end that lands nowhere reads `loose end`.
- A cable's cores are on the list with their cable and core, and on the cable lists too. To leave them out, filter on
  **Cable** blank.
- A wire bridge of a terminal strip is a wire, and says so under **Cable** (`Bridge -X01`). A busbar's runs are no wires to
  connect and are not listed.

**Wires between cabinets** (`newpage {"report": "Wires between cabinets"}`) lists the wires that run from one cabinet to
another in no cable: the ones to pull on site. A cabinet is a location with an enclosure, and holds the locations under it
that have none of their own. A wire with an end in no cabinet is not on it. **Add to project** offers it once there is such a
wire.

**Wire types** (`newpage {"report": "Wire types"}`, or as rows `wiretypes {}`) says what wire to buy: a row per wire
type, size and colour, with its description, manufacturer, manufacturer part number, how many wires, and two lengths. The part
is the one [the BOM lists](#wires-and-cables-on-the-bom), blank when the wire type has none for that size and colour. In a place, it counts the wires
with **both** ends there.

- **Run length (m)** sums the lengths typed on its wires and says how many have none (`12.5 + 3 without length`).
- **Estimate (m)** is what the BOM counts: the typed lengths, and the type's **allowance** for each wire with none, rounded up to
  0.5 m when an allowance is in it. It is empty when neither is known. The BOM rounds once for each part, size and colour, so where two types are the
  same part it can be up to 0.5 m less than their rows together; and it lists only types with a part number.
- A cable's cores are not loose wire: they are counted on **Cable types**, with their cable. Wires with no type are the last rows,
  `(no type)`.

### From a list to its page

The lists in **Devices**, **Terminals ▸ Terminal list**, **PLC ▸ I/O list**, **Wiring ▸ Wires**, **Wiring ▸ Cables** and **Wiring ▸ Connectors** are yours to search, sort and hide columns in, and all but the cables to group; the parts list
and the purchase list to search, sort and group:
that changes nothing in the project and no page. When the list is as you want it in the book, put it there:

- **Add to project** (on the ribbon and beside the list) adds a page of it. When something is chosen on the list, a small box
  says what, one line each: **Search**, **Sort**, **Group**, **Columns**. Leave the tick on what the page should have.
  **Where** is the whole project, one location, or, for wires, between cabinets. With nothing chosen there is no box, and the page is
  added at once.
- **Update page** takes its place once a page shows the list; Add to project stays under its arrow, for another page. The box
  says what would change on the page. With several pages it asks which, by number and description. The page keeps its place, its own
  headings and whether a group starts a sheet. One undo takes it back.
- A note beside the list, `Page 12 shows a different sort`, says when no page shows the list as you have it, and names the
  nearest. Click it to open the page. It is only a note, and goes once they agree. The grouping the list opens with does not
  count until you choose one.

A page finds, sorts and groups as the list does, with blanks last. A search looks in every column a report can have, shown or
not: a cable's name finds its cores in the wires, a manufacturer its cables. **Checks** is on the screen alone in every list, and so are the wires' **Rating** and the cables' web addresses: when the list is sorted by one, or the
search finds wires by one, the box says so and leaves it out. The cable schedule has columns the list on screen has not
(Description, Manufacturer, Spare): they stay on the page. A user field ticked in the list goes on the page too.
On **Devices**, the chips, **Qty**, **Current drawn** and **On panel** are on the screen alone, and the box says so of any in use. The search there finds `-K01` by `k1`; a page has only the rows that contain
the words as typed, and the box says that too.

**On the page itself**, **Page properties ▸ What it shows** has the choices in words: where, filter, sort, group and columns, each
changed there. The ribbon's **Columns**, **Group** and **Filter** go to their line. The list on screen stays as it is, and the
other pages too: a page that shows a list as shipped, or one another page shows as well, gets its own. The [parts list](#the-parts-list-as-a-report)'s page
is the project's BOM: its columns, grouping, form and roll-up are the list's, the files' and the BOM refs' too, while it lists the whole
project.

### Change what a report lists

**Parts list**, **Purchase list**, **Device list**, **Terminal list**, **I/O list**, **Wire list**, **Wires between cabinets**, **Wire types**, **Cable schedule**, **Cable types**, **Connector plan** and **Fuses** are **reports**: which columns, which rows, in what order, under which
headings and of which place. Its
page, that page's **Export** and the file a release writes all read it, so they always agree. The lists in **Wiring ▸ Wires**
and **Wiring ▸ Cables** are yours to search and sort as you like: that changes no report, and their own **Export** writes the
rows and columns you see.

By command:

- `report {"report": "Wire list", "where": {"location": "+CP1"}}`: the wires with **both** ends in `+CP1` or in a location
  under it. `"where": "project"` is the whole project again, and `"between_cabinets"` the wires between cabinets.
- `"filter": [{"field": "cross_section", "test": {"is": "0.75"}}]`: only those rows. Several lines must all hold. The tests
  are `is`, `is_not`, `contains`, `is_blank` and `is_not_blank`. A value that is not known, `(no type)` and [`- - -`](workspace.md#blank-cells) are blank.
- `"sort": [{"field": "wire_number"}]`: up to three, the first first; `"descending": true` turns one round. Blanks are last.
- `"group": {"field": "from_device"}`: a heading for each device. A group that fits on one sheet is kept on one; `"new_sheet":
  true` starts each on a sheet of its own. `"no_group": true` takes the headings off.
- `"columns": [{"field": "wire_number"}, {"field": "from", "heading": "Connect"}]`: the columns in order, each with a heading
  of its own if you like.
- A filter line with no `field` is of any column: `[{"test": {"contains": "W01"}}]`.
- `"roll_up": "2"` shows its locations to that level.
- `"form": "ruled"` boxes its columns on the page; `"list"` does not.
- `"release": true` has a release write it, `false` not: the tick of the [Release dialog](releases.md).

`"page"` in place of `report` changes what one page shows, and no other page. `newpage {"new_report": {…}}` makes a page with a
report of its own, with the same choices.

Leave `report` out to make a new one (`{"name": "Loom 1", "copy": "Wire list"}`; `copy` says which list it is of), and
`reportremove {"report": "Loom 1"}` removes it. Those that come with ECAD are there in every project; removed, they are as they came. `wirelist {"report":
"Loom 1"}` gives a report's rows, and with a `path` writes them; `wiretypes` does it for a list of wire types, `cablelist` for one of cables.

Each list has columns of its own, which Properties offers and a refusal names:

- **Parts list** and **Purchase list:** `item`, `tags`, `tag_runs` (**Tags in runs**, `-X01…-X05`), `description`, `part_type`,
  `manufacturer`, `manufacturer_part_no`, `supplier`, `supplier_part_no`, `qty`, `order_qty`, `unit`, `pack_size`, `location`,
  `function`, `device_type`, `item_group`, `datasheet`, `link`, `consumable`, `stock_length`, `cut_lengths`, each rating (`rating_current`), and the
  user fields of a device, item, enclosure or cable that have a name (`device.user_1`).
- **Cable schedule:** `tag`, `type` (**Cable type**), `description`, `manufacturer`, `manufacturer_part_no`, `supplier`,
  `supplier_part_no`, `cores`, `used`, `spare`, `from`, `to`, `from_location`, `to_location`, `length`, `glands`, `shield`,
  `planned_from`, `planned_to`, `drawn`, and `cable.user_1` to `cable.user_5`, the [user fields](properties.md#user-fields) that
  have a name. The two suppliers, the two locations and those after `length` are off until you add them.
- **Cable types:** `type` (**Cable type**), `description`, `manufacturer`, `manufacturer_part_no`, `supplier`, `supplier_part_no`,
  `used_length` and `cables`. Supplier and Supplier Part No are off until you add them.
- **Connector plan:** `connector`, `socket_location`, `socket_from`, `socket_cable`, `socket_core`, `socket_size`, `socket_colour`,
  `socket_wire_number`, `pin`, `pin_description`, `plug_wire_number`, `plug_colour`, `plug_size`, `plug_core`, `plug_cable`, `plug_to`,
  `plug_location`, `potential` and `page`. It is grouped by `connector`; the two locations, `potential` and `page` are off until you
  add them.
- **Device list:** `tag`, `description`, `device_type`, `function`, `location`, `manufacturer`, `manufacturer_part_no`, `supplier`,
  `supplier_part_no`, `parts`, `rating`, `heat_loss`, `size`, `mounting`, `in_parts_list`, `symbol`, `page`, `datasheet`, `link` and `device.user_1` to `device.user_5`. A
  connector or a PLC node or slot is in the column that has the name of its own field, here and in a parts list.
- **Terminal list:** `strip`, `location`, `clamp1_target`, `clamp1_cable`, `clamp1_core`, `clamp1_wire`, `terminal`, `jumper_bars`, `bridges`,
  `clamp2_wire`, `clamp2_core`, `clamp2_cable`, `clamp2_target`, `potential`, `terminal_type`, `state`, `rating`, `manufacturer`,
  `manufacturer_part_no`, `supplier`, `supplier_part_no`, `page` and `terminal_block.user_1` to `terminal_block.user_5`. It is grouped by `strip`.
- **I/O list:** `node`, `location`, `network`, `network_address`, `slot`, `slot_tag`, `plc_type`, `manufacturer`, `manufacturer_part_no`,
  `channel`, `address`, `output_address`, `plc_variable`, `description`, `signal`, `range`, `safe_state`, `safety`, `terminal`, `wire`,
  `goes_to`, `page`, `state`, `typed`, `drawn`, `channel_type`, `not_used` and `terminals_from`. It is grouped by `slot_tag`.
- **Wire types:** `wire_type` (**Wire type**), `description`, `manufacturer`, `manufacturer_part_no`, `size`, `colour`, `wires`,
  `run_length` and `estimate`.
- **Fuses:** `item`, `fuse`, `description`, `device_type`, `rating`, `manufacturer`, `manufacturer_part_no`, `supplier`,
  `supplier_part_no` and `location`. Supplier and Supplier Part No are off until you add them.

The text of a report page is as high whatever columns it has, and none of it is cut: a long text goes on over more lines. When
the columns ticked need more width than the sheet has, their texts are drawn narrower too, and the page's Properties say so under
**Columns**, with the columns to untick to make room.

Under its title a page says what it covers: `+CP1 and all in it. Size is 0.75. 64 of 212 wires`. With more than one sheet,
each says which it is: `Sheet 2 of 5`. A page whose report was removed says so. Its title block's
**Location** is the place the report is of, and blank for the whole project or between cabinets, unless you set the page's own.

### The parts list as a report

The BOM is the report **Parts list**. **Devices ▸ Parts list**, its page, the CSV and Excel files and the release's BOM all have its
columns. It comes with **Item**, **Tags**, **Description**, **Qty**, **Order qty**, **Manufacturer** and **Manufacturer Part No**,
under a heading for each location. A file has no headings, so it has the location as its first column.

- **Columns** over the list ticks a column on or off, for the page and the files too. Their order and headings are in the
  page's **Properties**, or `report {"report": "Parts list", "columns": […]}`.
- **Group** over the list is yours: None, [My groups](#an-order-of-your-own), Manufacturer, Supplier, Location, Function or Device
  type. The columns stay where they are. The page keeps its own until you press **Update page**.
- **Form**, in the page's Properties, is **Plain** or a **Ruled** table as a drawing pack prints it: each group with its own ruled
  table and header row, a location's heading with its description (`+CP1 - Control panel`).
- With a **Unit** column, Qty is a plain number; without one it says its unit when that is not pieces (`2.5 m`).
- The [Consumables](#consumables) follow in a group of their own, then what has no part, when the list is of the whole project
  and not filtered. Grouped by supplier or manufacturer, consumables, wires and cables are under theirs.
- A list of one location leaves out the wires and cables, which are counted for the whole project.

**Item numbers.** Until you give the list [an order of your own](#an-order-of-your-own), **Item** numbers the rows 1, 2, 3… in the order the parts list's page prints them, through every group. The numbers are
worked out, not stored: add or remove a part and the rows after it move up or down. A part listed at two locations has a row, so a
number, at each. The cuts under a row, and a device with no part chosen, have none. The list on screen, the `bom` command and the
BOM refs on panel labels give the same number. Grouped another way than the page, a row lists every number its part has
there (`7, 19`).

### An order of your own

Give the parts list the order you build or buy in, under groups you name: Enclosure, AC, DC, PLC. It is one order for the Parts
list and the Purchase list.

1. In **Devices ▸ Parts list**, press **New group** on the ribbon, type its name and press Enter. The list is then shown by **My
   groups**.
2. Drag a part onto the heading of a group: it goes last in it. Or right-click the row and pick **Move to** the group.
3. Drag a part onto another to give it that Item number, or type the number in its **Item** cell. The parts after it move down one.
   A part given a number joins the group of the part that had it.

- **What you have not placed waits** under **Not grouped**, or under **Consumables** if it is one. A new device or item waits there
  too, and one that is no device, such as a licence, is placed as any other.
- **Several rows** picked are moved together, in the order they have.
- **Empty the Item cell**, or pick **Take out of its group**, and the part waits again.
- **Right-click a heading** to rename the group, move it up or down, or delete it. Its parts then wait again.
- The **Item** number follows on every list, page and file and on the panel's BOM labels, however the list is grouped. A part used
  at two locations has one number.
- The page has your groups once you press **Update page** with **My groups** shown, or pick **Item group** as its Group.

Typed: `bomgroup {"name": "DC"}`, then `bomplace {"row": …, "group": "DC"}` or `bomplace {"row": …, "item": 3}`, with `row` as
`bom` gives it, or a list of them. `bomplace` with `"group": null` makes it wait again. `bomgroup {"group": "DC", "to": 1}` makes the
group the first, `"name"` renames it and `"delete": true` takes it away.

### The purchase list

**Devices ▸ Purchase list**, the tab beside **Parts list**, is what to order: one row for each part, with its Qty for the whole project.
It names no devices unless you tick **Tags** in its **Columns**.

- **Group** by My groups, Manufacturer, Supplier, Location or Function. A part bought from two suppliers, or used at two locations, has a row
  under each with the quantity that belongs there. With **None** it has one row with the total.
- **By supplier** on the ribbon groups it by who it is bought from, and **By part** gives each part one row.
- When a part has two values, the cell reads `?`, and resting on it says which device has which.
- **Type a field** on a row, and it is written wherever that part is used, in one step: Manufacturer, Manufacturer Part No, Supplier,
  Supplier Part No, Description, Datasheet or Link. Empty clears it. **Unit** and **Pack size** are changed
  [as in the Parts list](#each-by-the-metre-or-by-the-pack). A row with no manufacturer part number, and the wires and
  cables, are typed where they are kept.
- Grouped by supplier, a supplier typed on one row is still the whole part's: its other rows join it.

It has a page, files, **Add to project** and **Update page** as the parts list has. Typed: `newpage {"report": "Purchase list"}`.

## A report page's own tools

With a report page shown, Draw's first ribbon tab is about that page:

- **Open its list** opens the list the page is made from: the parts list for a BOM, the strip for a terminal plan, Cables,
  Wires, PLC or its **Network** tab, Devices for the fuses, Release ▸ Revisions, and the Page browser for the contents.
- **Row of this line** opens that list at one line of the page. Point at a line and it lights; click it and it is picked. Then
  **Row of this line**, on the ribbon or on the right-click wheel, opens the list with that row picked and in view. A
  double-click on the line does the same. A line that counts several things, as a wire type or a cable type does, picks all of
  its wires or cables. On a terminal plan drawn as a strip, a line is a terminal with its leads; on the node overview it is a
  slot, and on the network page a device. A heading, a row that only the page has at its end, and a cover have no row.
- **Export ▸ CSV** puts the page's rows on the clipboard, and **Export ▸ Excel** saves them as a workbook, under the names the
  project gives its fields. They are the rows of the release's list of that kind; a page of one strip gives that strip's.
  A cover and a network page have no rows.
- **Columns**, **Group** and **Filter** go to that line in the Properties of a [wire list page](#from-a-list-to-its-page). On the
  other report pages they are greyed.

## Limits

- The terminal plans and the PLC lists cannot be changed as [a report](#change-what-a-report-lists): each has one built-in table layout.
- There is no parts catalogue: a part is typed on its device.
