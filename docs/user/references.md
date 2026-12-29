# References

Double-click a reference to go to the place it names. It is text on a page that points at another page (or elsewhere on the
same one): where a contact's coil is, which contacts a coil has, where a cable carries on, and where a reference
arrow's other ends are. ECAD works every reference out from the drawing each time the page is drawn.
Nothing is typed and nothing is stored for it, so moving a symbol, renumbering a page or reordering the
book never leaves a reference wrong.

Words used here are in the [glossary](../reference/glossary.md).

## How a reference reads

A reference names a page number and a zone of that page's frame. The project chooses the style in
**Settings ▸ References and contacts ▸ Style**:

| Style | Example | Means |
| --- | --- | --- |
| page and zone (new projects) | `105/B3` | page 105, zone B3 (the letter first, whichever axis is lettered) |
| page and zone, dashed | `105-B-3` | page 105, then the zone's letter and number |
| page and column | `/105.3` | page 105, column 3 |

The built-in A3 sheet numbers its columns `1`–`8` and letters its rows `A`–`F`; see
[Pages](pages.md#sheets-frames-and-zones). An end that cannot be found shows `?` (`/?` in the page and
column style). Changing the sheet's grid changes reference texts on every page; the project's settings say so.

**Lettered columns and numbered rows.** A sheet's grid can letter its columns and number its rows instead: the
sheet `A3 letters numbers` (columns `A`–`H` across, rows `1`–`6` down). With the dashed style a reference then reads
`110-B-5` (page 110, column B, row 5) on every symbol, contact table, reference arrow, cable reference, report page and
command answer.

A frame drawn for a sheet of its own (its **Frame** setting in the title block editor) gives that sheet's grid
instead of the project's, so give it the same labels (`A3 letters numbers`).

## Move a reference

The place under a contact and the one at a reference arrow move on their own: drag the text, or right-click it for **Scoot**
and **Position**. It keeps its place beside the symbol when the symbol moves, and **Reset** (in Move text) puts it back.

## Follow a reference

**Double-click** a reference to go where it points: a contact's place goes to its coil, a row of a contact table to that
contact, a reference arrow (or its text) to the arrow it goes on at, a cable reference to the cable's other end. Double-click
where you land to come back. **Go to the other end** on the reference's wheel does the same, and nothing is recorded.

**Rest the pointer** on a reference and its hover text has a picture under it of the other page, with a ring round the place. There is
no picture when the place is on the page you are on.

## Contacts and coils

![A coil with its contact table under it: each contact's numbers and the place it is drawn at](../images/guides/references-contact-table.png)

A contact shows where its device's head is (its coil, actuator or breaker): the place sits under the
contact, beside its lower connection point. The head shows a **contact table** under it: one row per
pole, power poles first, then the auxiliary contacts, each with the place where it is drawn. Its
title is the device's tag; a head symbol, a page or the project can hide it.

A solid state relay is one device in the same way: its input is the head and its output a contact with one
normally-open power pole (`1/2`). Place the output with the input's device and it
shows where its input is, while the input's table lists the output. A part whose output points are named otherwise
offers them as one power pole, `L/T P`: the output then takes points `L` and `T`, joined or placed first with the offer.

- **Contacts offered** (Device properties) is what the part has: `3P+1NO+1NC`, or contacts with
  their own labels, `13/14 NO, 21/22 NC`. A change-over contact is `CO` (`1CO`, or `11/12/14 CO`: common, NC side, NO side):
  it is one row in the table, with its three labels. Poles the part offers that nobody has drawn yet show as grey
  rows with `—`. A contact drawn beyond the offer shows as a red row, and Checks lists **More contacts
  than the part offers**. Text that does not read is refused under the field:
  `"3X" is not a contact list. Write it like 3P+1NO+1NC+1CO, or 13/14 NO, 21/22 NC, 11/12/14 CO.`
  A contact joining the device takes the next offered contact of its kind with its numbers as offered: blocks
  marked alike keep them, so an emergency stop offered `1/2 NC, 1/2 NC` is drawn 1-2 and 1-2. A contact past the
  offer takes the next free numbers. The offer can come with the device's first symbol, which then takes its numbers from it: at
  Place Symbol's insertion point type the offer in Device properties, or choose **Contacts**, before clicking
  ([Set the contacts while placing](devices.md#set-the-contacts-while-placing)). The **Device Properties** command has **Contacts** too, for a device that exists, as Device properties' **Contacts offered**.
- **Contacts from the part.** Each part under **Parts (BOM)** has **Contacts** too: what one of it has, written the same way. The
  device then has those of its main part and of every accessory together, so adding an auxiliary contact block adds its contacts; a
  Qty of 2 adds them twice, and an accessory of part type Spare adds none. **Contacts offered** shows them added up (`3P+2NO+1NC`
  for a part of `3P+1NO` with a block of `1NO+1NC`) and faint, marked **the part's**, until you type one there: a list typed on the device wins, and clearing it brings the parts' back.
- **Contact table** (Symbol properties) places the table: Project default, Below, Right or Off. Off hides
  the table; the places under the contacts stay. The project default is **Settings ▸ References and contacts ▸
  Contact tables**.
- **Below** always puts it in the same spot: its title starts 10 mm under the coil's lower connection point (under a
  breaker's or a switch's lowest one), so a 0 V wire run from coil to coil has room above it. Set the distance for the whole
  project in **Settings ▸ References and contacts ▸ Contact table below its coil**, in the project's length unit. ECAD moves
  no table to find room: where one lies on something, drag it. A table you placed stays where you put it.
  A table over the title block is a [check](checks/devices.md#contact-table-over-the-title-block).
- The table is **one object**: a click selects all of it, and dragging it (or MOVE) keeps it where it is dropped,
  as **Move contact table** does (search with Ctrl+Space, pick the head, then click the new place). One of its lines or
  texts on its own cannot be moved. The table moves with its head after that.
- Selecting the head lists its **Contacts** in Device properties, each with a **Go to** button; selecting a
  contact shows its **Coil** with **Go to coil**.
- A switch worked by hand (a push button, an emergency stop, a selector) has no head: its contact blocks are the
  device. Its first block in book order **leads**, and each block on another page prints the lead's place under it
  (`12/B2` under the 13/14 block of an emergency stop drawn on page 14, its first block on page 12). Blocks on the
  lead's own page print nothing: they are drawn beside it. The lead has no table.
  To go from a block to the lead, select the block and click the **first block** row of **Where it is drawn** (Device
  card), or choose **Go to the other end** on the printed place's wheel. Hovering a block gives its first block's place.
- Hovering a contact adds the coil's place to the hover text; hovering a head adds its contacts.

### What a table is drawn with

A contact table is built from four base symbols in the library: a **header** (`contact_header`) and one row
symbol per kind of contact, `contact_no`, `contact_nc` and `contact_co`. The header's `tag` text slot places the title.
Each row symbol says where the row's
labels (`contact_label.1` to `.3`), its place (`contact_place`) and its description go with its text slots. A
project symbol with one of those keys replaces the built-in one, so a company's own header or rows change
the look of every table in the project. They need no tag prefix and no connection point.

### Used contacts only, or all

**Rows** in the coil's Symbol properties (Contact table) says which contacts its table lists:

- **All contacts** (new projects): every contact the device has. One that is not drawn is a grey row with its numbers, its
  symbol and `—` for its place: it is free. A device whose contacts nobody has typed lists the drawn ones.
- **Used only**: the drawn contacts, each with its place. A device with none drawn has no table.
- **Project** follows the project's choice: Settings ▸ References and contacts ▸ **Contact table rows**.

It changes what is printed, on the page, in the PDF and DXF files and in the preview. The device's own list of contacts
in its panel, its hover and Checks always know them all.

A **change-over contact** is one row with its three numbers, however you draw it. Drawn whole, or only the side the
circuit uses as an NC 11/12 or an NO 11/14, it is the device's `11/12/14 CO`: the row shows 11, 12 and 14 and where it is,
and Checks does not count it as a contact too many.

### Contact descriptions

A drawn contact can say what it switches (`Kills supply 1`, `Stops the pump`): select the contact and type
it in Symbol properties' **Description** (one line, at most 40 characters; clear it to remove it). The
contact table prints it once to the right of the places, level with that contact's row (a three-pole
contact: its middle row). It belongs to that drawn contact: it moves and copies with it, and goes when
the contact is deleted. Spare rows have none. Hovering the row shows it.

A table can hide its descriptions; the project default is **Contact table descriptions** in Settings
(`print.contact_table_descriptions`).

Neither the places nor the table can be edited or erased on their own: ECAD answers
`The contact table is derived; move it with Move Mirror Table, or set it in Properties.`

## Add a reference

A wire or a cable that goes on elsewhere, on another page or further along the same one, says so with a **reference** at each end.
**Add reference** makes both and joins them. It is the same tool for a wire and for a cable: in the ribbon's **Wire** group, in the panel of
its **Cable** group, on the wheel of a cable and of a wire's free end, and in the search (also under
cross-reference, continue and off-page).

The [card](drawing.md#the-tool-card) starts on **One end** and keeps your last choice while you work.

**One end.** One click places it, and it waits for its other end with a red `?` for its place.

1. In the card choose **To**, it leaves here, or **From**, it arrives here.
2. Click a wire near its loose end, a cable or a free place. The arrow goes on the wire's end; a cable's end goes just past the loose
   ends of its wires, on the side you clicked. Where a cable has no loose end on the page, click where it goes as well.

Wires or a cable you selected first get their ends when you press Enter, so that you can choose in the card before that.

To finish one that waits, start **Add reference** and:

- click the end that waits, then where the other one goes; or
- pick it in the card's list, then click the other place. Type part of its number, name, description, place or page to find it.

**Join two ends.** Click one end, then the other, on any page. While the tool runs you can open another page: the first end is kept.

1. Click a wire near its loose end, a cable or a free place. On a wire the arrow goes on its end. For a cable, click where its reference goes as well.
2. Click the other end the same way. Nothing is made until then, and both ends are one step to undo.

The first end leaves its page (**To**) and the other arrives (**From**).

**Description.** What the end is for, such as `TO PSU`: type it in the card before you click that end. It stands in front of the arrow, or past
the flag of a cable. Each end has its own.

**Symbol.** The pictures in the card are the arrows you can use: open, filled, hexagon and the project's own. The card starts on the
project's arrow; the one you click is used for every end you place from then on. The button after them opens the one chosen in the
Library, to look at it or [change it](#the-arrows-symbol). **Back to Add reference** there, or any way back to a page, goes on with the tool
as you left it. A cable's end is a flag and has no arrow.

**Two potentials.** Where the two wires carry different potentials, ECAD says which before it joins them, and joins them if you say **Yes**:
they are one net then.

Esc goes back to the first end, and again ends the tool. Joining two ends, a wire or cable you selected first is the first end, several wires one after the other.

**Join by name.** Type a name, such as `24V`, instead of clicking the first end: the arrow then belongs with every arrow of that name, two or more. Type a
cable's tag to take the cable.

**A cable that arrives with its wires.** Take the end that waits (Enter takes the latest), click where the cable arrives, then point the way its wires run.

**Go to reference** is the way across: click a reference, of a wire or of a cable, and its other end is shown. Where there are
several, it lists them. It stands in the panels of **Wire** and **Cable** and on a reference's wheel.

**In Properties** a reference shows its **Direction**, To or From, its **Description** and what it is **Linked to**, and a wire's also its
**Symbol**. All can be changed there:

- Turning a wire's reference turns its arrow, and the wire stays where it is. Turning a cable's end turns the end it is linked to
  as well, as one of the two leaves and the other arrives.
- **Linked to** takes another waiting end, or **none**; a cable's takes one of the same cable. The wires of a cable that ran on through the old link then stop at each end,
  and Undo joins them again.

## Cables across pages

A **cable reference** (more about [cables](cables.md)) marks where a cable's wires leave a page, and the one it is linked to shows where they arrive. To show one cable on
other wires of another page (its signal cores on one page, its power cores on another), you need no
reference: slash those wires with the cable's tag ([Cables](cables.md#make-a-cable-with-a-slash)).

1. On the first page choose **Add reference**, **One end** and **To**, and click the cable. Until it is linked it shows `?`.
2. On the other page choose **Add reference** and press Enter to take the cable that waits. Click
   where the cable arrives, then point the way the wires should run. ECAD draws short wires that are the same wires as on the
   first page, and a slash across them.
3. Attach each short wire to its connection point with **Connect**. There is no automatic routing.

![A cable that arrives from another page: its flag names the place it comes from, and its wires run on](../images/guides/references-cable.png)

A From reference with **None yet** at its link, or both ends clicked one after the other, draws no wires. Link the two in Properties later, or delete it and
add it again with the link to have the wires drawn.

A cable that runs on over a third page, or leaves one page for two others, takes one reference for each place it leaves.
Each reference shows only the page its own wires go on to, so a wire is followed page by page. Where two references on a page both wait, a
loose wire goes with the nearer one.

Each linked end shows the other end's place. **Preview** on a reference's wheel shows the other page
read-only. Hovering a reference lists both ends and, for each wire, the connection point it reaches.
Erasing one end turns the one it joined into an orphan (`?`) and Checks lists **Cable reference with no other
end**; undo brings it back.

## Reference arrows

A reference arrow joins its net to the arrow it is linked with, or else to every arrow with the same name, on any page (see
[Wires](wires.md)). Three texts stand on it, where [its symbol](#the-arrows-symbol) puts them, on screen, in the PDF and in print:

- **Behind the arrow, above the line**, the wire's number; a wire with no number shows its potential.
- **Behind the arrow, below the line**, where its other end is, in the project's reference style: `102/C2`. Arrows joined by name show up to three places in
  book order (`102/C2, 103/B5`), then `+n`. It is red, as the place beside a contact is, and black when printed in Black. One that waits shows `?`.
- **In front of the arrow**, its description: `TO PSU`.

On an upright wire they read up the page, the number to its left. The texts never move or drop by themselves to find room: where one runs into something, move
the arrow or the thing it meets. To hide the number, see [Show and hide text](styles.md#show-and-hide-text).

![Two reference arrows, each with the places its other ends are at](../images/guides/references-arrows.png)

- Place one with [**Add reference**](#add-a-reference). To points away from the wire, From points into it.
- An arrow is a drawing aid, not a device: it has no tag and is not in the device list, the BOM or
  numbering.
- Selecting an arrow shows the **Reference** section in Properties: **Name**, **Direction**, **Caption**, **Symbol**, **Description**, **Linked to** and
  **Other ends**, each other end with a **Go to** button.
- **Go to the other end** on the reference's wheel opens the first other end; again, the next. **Edit name** at the
  top of the wheel asks for its name in a small box, **Preview** shows the other end's page read-only, **Show row** opens Wiring ▸
  Potentials with its potential picked, and **Arrow head** changes the [symbol](#the-arrows-symbol) it is drawn with.
- A **caption** (`TO CONTROL SUPPLY`) says where a group of arrows goes; for one arrow use its description. Arrows on one page with the same caption
  and direction, close together, share one bracket with the caption under it. The caption joins
  nothing. Set it in Symbol properties or with **Caption References** (`contcaption`): select the arrows,
  press Enter, type the caption (Enter keeps the last one, `R` removes it).
- The reference text goes with its arrow, so deleting it is refused: hide it or move it ([below](#move-a-reference)).

Settings ▸ Standards ▸ **Reference arrows** holds how many places show before `+n` (3), the gaps, and the
most space between arrows under one caption (20 mm). The caption's text style is **reference
caption**.

### The arrow's symbol

An arrow is drawn with a symbol of the library. Three are built in: **open**, **filled** and **hexagon**, a flag with the description
inside it. The project's setting says which one new arrows take (Settings ▸ **References and contacts**).

To make your own, open **Library ▸ Symbols**, find the one nearest to it under **References** and edit it: a built-in one
is saved to the project as a copy. In the [symbol builder](library.md#draw-a-new-symbol) it has:

- two connection points: `1`, where the wire lands on an arrow that leaves (**To**), and `2`, the tip, where it lands on one that arrives (**From**);
- a text slot for each of its three texts, **Number**, **Place** and **Description**. Drag one to where the text should stand. A text without a slot
  stands where the open arrow has it.

It has no tag, prefix or other values of a device. When you save a change to a symbol of the project, the arrows drawn with it follow, in one
step to undo. An arrow drawn with another symbol keeps its place on the wire.

## Limits

- A cable has at most 64 references.
- A cable cannot be continued on a page it is already drawn on.
- A wire attached at both ends is not continued; the reply names it. To show the cable on such wires
  of another page, slash them with its tag.
- The two sides of a change-over contact cannot be drawn as two contacts in two places: draw one side, or the whole.
- A row of a contact table does not move on its own; the whole table does. A cable's reference moves with its flag.

## Command window

For a script or an agent, or typed in the [command window](drawing.md#the-command-window).

- **How a reference reads:** `projectprops {"reference_style": "page-column-row"}` (`page-zone`, `page-column-row` or
  `page-column`), and with the lettered sheet
  `projectprops {"sheet": "A3 letters numbers", "reference_style": "page-column-row"}`.

- **Move a reference:** `textplace {"representation": "<contact>", "kind": "reference", "anchor": "e"}`, with `at`, `shown` or
  `reset` as for a tag; an arrow's takes `rotation` too.

- **Follow a reference:** `refgoto {"source": "<id>"}` goes to the other end; from a contact block, to its first block.

- **Contacts and coils:** `place {"symbol": "pbnc", "contacts": "1/2 NC, 1/2 NC"}` makes a device with its offer, and
  `place {"symbol": "ssrout", "device": "-K01"}` the output of a relay that is there.
- `partset {"device": "-K01", "contacts": "3P+1NO"}` and
  `partline {"device": "-K01", "add": {"manufacturer_part_no": "AB-11", "contacts": "1NO+1NC"}}` say what a part has.
- `showtext {"representation": "<head>", "kind": "table_header", "show": "no"}` hides a table's title, and
  `setprop {"device": "-K01", "key": "contact_descriptions", "value": "hidden"}` its descriptions (`shown`, or null for the
  project's).

**Contact descriptions**

```
setprop {"device": "<device id>", "key": "contacts", "value": "3P+1NO+1NC"}
setprop {"device": "<device id>", "key": "mirror", "value": "below"}
setprop {"device": "<device id>", "key": "contact_rows", "value": "used"}
setdefault {"key": "print.contact_table_rows", "value": "used"}
setdefault {"key": "print.contact_table_gap", "value": "15"}
mirrormove {"device": "<device id>", "at": [x, y]}
contactdescription {"representation": "<contact symbol id>", "text": "Stops the pump"}
contacts {"device": "<device id>"}
references {"device": "<device id>"}
projectprops {"contact_mirror": "off"}
```

`contact_rows` takes `used`, `all`, or `null` for the project's; `contacts` answers the choice in `contact_rows`, whose it
is in `contact_rows_from`, and every contact in `rows` whatever is printed. `mirror` takes `below`, `right`, `off` or `at dx,dy` (millimetres from the head; `null` follows
the project). `contacts` and `references` only read. What each answers is its reply in `describe_command`:
a `references` row says what it is in `kind` (`cable`, `contact`, `mirror`, `half`, `pin` or
`continuation`); `contacts` says whose placement the table follows in `placement_from` (`device` or
`project`).

**Add a reference**

```
addreference {"cable": "<id>", "direction": "to", "at": [x, y]}
addreference {"cable": "<id>", "direction": "from", "link": "<reference id>", "at": [x, y], "toward": [x, y]}
addreference {"direction": "to", "at": [x, y], "description": "TO PSU"}
addreference {"direction": "from", "at": [x, y], "link": "<reference id>"}
addreference {"direction": "to", "at": [x, y], "other": {"page": "<page id>", "at": [x, y], "description": "FROM PLC"}}
addreference {"name": "24V", "direction": "to", "at": [x, y]}
addreference {"direction": "to", "at": [x, y], "symbol": "continuation_hexagon"}
setprop {"reference": "<id>", "key": "direction", "value": "from"}
setprop {"reference": "<id>", "key": "link", "value": "none"}
setprop {"aids": ["<aid>"], "key": "direction", "value": "from"}
setprop {"aids": ["<aid>"], "key": "link", "value": "<reference id>"}
setprop {"aids": ["<aid>"], "key": "description", "value": "TO PSU"}
```

With no `cable` it is a wire's. `symbol` is `continuation_open`, `continuation_filled`, `continuation_hexagon` or a project symbol's key, and the
project's arrow when left out. `other` makes both ends in one step and links them; `page` is the active page when left out. Of a cable, `link` can be
`auto`, the end that waits; it is refused when none does. Joining two potentials is said in `messages`, not refused.

**Cables across pages**

```
cablegoto {"reference": "<id>"}
cablereferences {}
```

`addreference` takes `"members": [...]` to continue only some wires. `cablereferences` lists every
reference with its text, its direction, its partner and whether it is an orphan; it only reads.

**Reference arrows**

```
contcaption {"continuations": ["<aid>", ...], "caption": "TO CONTROL SUPPLY"}
setprop {"aids": ["<aid>"], "key": "name", "value": "0V"}
references {"aid": "<aid>"}
refgoto {"source": "<representation id>"}
```

`textplace {"representation": "<arrow>", "shown": false}` hides an arrow's reference text.
