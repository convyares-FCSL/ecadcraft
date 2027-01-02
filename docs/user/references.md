# References

A **reference** is the text on a page that names another place: where a contact's coil is, which contacts a coil has, where a cable or a wire carries
on. ECAD works each one out from the drawing, so moving a symbol or renumbering a page never leaves one wrong.

| To | Do this |
| --- | --- |
| Go where a reference points | Double-click it: [Follow a reference](#follow-a-reference) |
| Carry a wire or a cable on to another page | [Add a reference](#add-a-reference), [Cables across pages](#cables-across-pages) |
| See or change the table under a coil | [Contacts and coils](#contacts-and-coils) |
| Move the text | [Move a reference](#move-a-reference) |
| Choose how places are written | [How a reference reads](#how-a-reference-reads) |
| Change the arrow | [The arrow's symbol](#the-arrows-symbol) |

## Follow a reference

**Double-click** it: a contact's place goes to its coil, a row of a contact table to that contact, an arrow (or its text) to the one it goes on at, a
cable reference to the cable's other end. Double-click where you land to come back.

- **Go to the other end** on its wheel does the same; again, the next one. **Go to reference**, on the ribbon in the panels of **Wire** and **Cable**,
  lists them where there are several.
- **Rest the pointer** on it for a picture of the other page with a ring round the place. There is none when the place is on the page you are on.
- **Preview** on the wheel of a cable reference or an arrow shows the other page, to look at only.

## Add a reference

A wire or a cable that goes on elsewhere, on another page or further along the same one, has a reference at each end. **Add reference** makes both and
joins them. It is in the ribbon's **Wire** group and the panel of its **Cable** group, on the wheel of a cable and of a wire's free end, and in the
search. Its [card](drawing.md#the-tool-card) keeps your last choices while you work.

**One end at a time**

1. In the card choose **One end**, then **To** (it leaves here) or **From** (it arrives here).
2. Click a wire near its loose end, a cable or a free place. The end waits for its other one with a red `?`.
3. For the other end, on any page, start **Add reference** again. Click the end that waits, or pick it in the card's list, then click where the other
   one goes.

**Both ends at once**

1. In the card choose **Join two ends**.
2. Click the first end, open the other page if need be, and click the second. The first leaves (**To**), the other arrives (**From**).

- **On a wire** the arrow goes on its end. **A cable's** end goes just past the loose ends of its wires, on the side you clicked; where it has no
  loose end on the page, and always when you join two ends, click where it goes as well.
- **Description,** such as `TO PSU`: type it in the card before you click that end. Each end has its own.
- **Symbol:** click the arrow to use in the card, open, filled, hexagon or one of the project's own. The button after them opens it in the Library;
  **Back to Add reference** there goes on with the tool. A cable's end is a flag and has no arrow.
- **By name:** type a name, such as `24V`, instead of clicking the first end: the arrow then belongs with every arrow of that name, two or more. Type
  a cable's tag to take the cable.
- **What you selected first** gets its end when you press Enter. Joining two ends it is the first end; several wires go one after the other.
- **Two potentials:** where the two wires carry different ones, ECAD says which and joins them if you say **Yes**: they are one net then.
- **Esc** goes back to the first end, and again ends the tool. Two ends joined are one step to undo.

**Change one later** in Properties: its **Direction**, **Description**, what it is **Linked to**, and an arrow's **Symbol**.

- Turning a wire's reference turns its arrow; the wire stays. Turning a cable's end turns the one it is linked to as well.
- **Linked to** takes another waiting end, or **none**; a cable's takes one of the same cable. The wires of a cable that ran on through the old link
  then stop at each end.

## Cables across pages

1. On the first page choose **Add reference**, **One end** and **To**, and click the cable. It shows `?` until it is linked.
2. On the other page choose **Add reference** and press Enter to take the end that waits last. Click where the cable arrives, then point the way its
   wires run. ECAD draws short wires, the same wires as on the first page, and a slash across them.
3. Join each short wire to its connection point with **Connect**. There is no automatic routing.

![A cable that arrives from another page: its flag names the place it comes from, and its wires run on](../images/guides/references-cable.png)

- **Other wires of the same cable on another page** (its signal cores here, its power cores there) need no reference: slash them with the cable's tag
  ([Cables](cables.md#make-a-cable-with-a-slash)).
- **No wires drawn:** a From end with **None yet** at its link, or two ends clicked one after the other, draws none. Link the two in Properties, or
  delete it and add it again with the link to have them drawn.
- **On over a third page,** or to two others: one reference for each place it leaves. Each shows only the page its own wires go on to. Where two on a
  page both wait, a loose wire goes with the nearer one.
- **Rest the pointer** on one for both ends and the connection point each wire reaches.
- **Erase one end** and the other shows `?`; Checks lists **Cable reference with no other end**.

## Reference arrows

An arrow joins its net to the arrow it is linked with, or else to every arrow of the same name, on any page. **To** points away from the wire,
**From** into it.

![Two reference arrows, each with the places its other ends are at](../images/guides/references-arrows.png)

Three texts stand on it:

- **behind it, above the line:** the wire's number, or its potential when it has none;
- **behind it, below the line:** where its other end is, `102/C2`, in red (black when printed in Black). Arrows joined by name show up to three places
  in book order, then `+n`. One that waits shows `?`;
- **in front of it:** its description, `TO PSU`.

On an upright wire they read up the page, the number to its left. They never move by themselves to find room: where one runs into something, move the
arrow or what it meets. To hide the number, see [Show and hide text](styles.md#show-and-hide-text).

- **The wheel** also has **Edit name** (top), **Arrow head** (its symbol) and **Show row** (its potential in Wiring ▸ Potentials).
- **Properties** has its name, direction, caption, symbol, description and link, and each other end with a **Go to** button.
- **A caption** (`TO CONTROL SUPPLY`) is for a group of arrows: those on one page with the same caption and direction, close together, share one
  bracket with it. It joins nothing. Set it in Symbol properties, or with **Caption References**: select the arrows, press Enter and type it (Enter
  keeps the last one, `R` removes it).
- **It is a drawing aid,** not a device: it has no tag and is not in the device list, the BOM or the numbering.

**Settings ▸ Sheets** has how many places show before `+n`, the gaps, and the most space between arrows under one caption (20 mm). The caption's text
style is **reference caption**.

### The arrow's symbol

Three arrows are built in: **open**, **filled** and **hexagon**, a flag with the description inside it. **Settings ▸ Sheets** says which one new
arrows take.

To make your own, open **Library ▸ Symbols**, find the nearest one under **References** and edit it: a built-in one is saved to the project as a copy.
In the [symbol builder](library.md#draw-a-new-symbol) it has:

- two connection points: `1`, where the wire lands on an arrow that leaves (**To**), and `2`, the tip, where it lands on one that arrives (**From**);
- a text slot for each of its three texts, **Number**, **Place** and **Description**. Drag one to where the text should stand. A text without a slot
  stands where the open arrow has it.

It has no tag, prefix or other values of a device. Save a change to it and the arrows drawn with it follow, in one step to undo. An arrow drawn with
another symbol keeps its place on the wire.

## Contacts and coils

![A coil with its contact table under it: each contact's numbers and the place it is drawn at](../images/guides/references-contact-table.png)

A contact shows where its device's head is (its coil, actuator or breaker). The head has a **contact table** under it: a row for each pole, power
poles first, then the auxiliary contacts, each with the place where it is drawn.

- Select the head for its **Contacts** in Device properties, each with a **Go to** button; select a contact for **Go to coil**. The hover text has
  them too.
- **A switch worked by hand** (a push button, an emergency stop, a selector) has no head and no table. Its first block in book order **leads**, and
  each block on another page prints the lead's place (`12/B2`). Blocks on the lead's own page print nothing. To go to the lead, use the **first
  block** row of **Where it is drawn**, or the wheel.
- **A solid state relay's** input is the head and its output a contact with one normally-open power pole (`1/2`). For an output with other names offer
  one power pole, `L/T P`: the output then takes `L` and `T`.

### Say what contacts a device has

Type it in **Contacts offered** (Device properties): `3P+1NO+1NC`, or with the labels, `13/14 NO, 21/22 NC`. A change-over contact is `CO`: `1CO`, or
`11/12/14 CO` (common, NC side, NO side).

**A delayed contact** of a timer has `delayed` after it: `17/18 NO delayed`, `1NO+1CO delayed`. A counted one is numbered 7-8 (NO), 5-6 (NC) or 5-6-8 (change-over)
after its place in the list. The numbers alone never say it: `17/18 NO` is a plain contact.

- **Whether it is on-delay or off-delay** is not in the list: it is the timer's, at **Timer function** in Device properties, or as its coil's symbol says.
- **Placed from the list,** it is drawn with the symbol for that. While nothing says what the timer does, you are asked which symbol, and the device keeps the
  answer.
- **In the contact table** it has the sign of its delay. Two lines with no arc are a delay that nothing has said the kind of yet.

- **Poles nobody has drawn** are grey rows with `—`. A contact beyond the offer is a red row, and Checks lists **More contacts than the part offers**.
  Text that does not read is refused, with how to write it.
- **A contact joining the device** takes the next offered one of its kind, with its numbers. Blocks marked alike keep them: an emergency stop offered
  `1/2 NC, 1/2 NC` is drawn 1-2 and 1-2. One past the offer takes the next free numbers.
- **While placing** the first symbol you can type the offer too ([Set the contacts while placing](devices.md#set-the-contacts-while-placing)).
- **From the part:** each part under **Parts (BOM)** has **Contacts**, written the same way. The device has those of its main part and of every
  accessory together, so an auxiliary contact block adds its own: `3P+1NO` with a block of `1NO+1NC` is `3P+2NO+1NC`. A Qty of 2 adds them twice; an
  accessory of part type Spare adds none. **Contacts offered** shows the sum faint, marked **the part's**. A list typed on the device wins; clear it
  and the parts' is back.
- **A change-over contact** is one row with its three numbers, however you draw it: whole, or only the side the circuit uses (NC 11/12 or NO 11/14).
  Checks does not count that as a contact too many.

### Where the table stands

**Contact table** in the Symbol properties of the coil, or of a breaker with auxiliary contacts: Project default, **Below**, **Right**
or **Off**. Off hides the table; the places under the contacts stay. The project's is in **Settings ▸ Sheets ▸ Contact table**.

- **Below** is always the same spot: its title starts 10 mm under the lowest connection point, so a 0 V wire from coil to coil has room above it.
  Change that for the project at **Contact table below its coil** there.
- **Drag the table** anywhere; it is one object, and moves with its head after that. **Move contact table** does the same.
- **ECAD moves no table to find room:** where one lies on something, drag it. One over the title block is a
  [check](checks/devices.md#contact-table-over-the-title-block).
- Its title, the device's tag, can be hidden for a head symbol, a page or the project ([Show and hide text](styles.md#show-and-hide-text)).

### Used contacts only, or all

**Rows** in the coil's Symbol properties (Contact table):

- **All contacts** (new projects): one that is not drawn is a grey row with `—`: it is free. A device whose contacts nobody has typed lists the drawn
  ones.
- **Used only**: the drawn contacts. A device with none drawn has no table.
- **Project**: as Settings ▸ Sheets ▸ **Contacts listed**.

It changes what is printed, in the PDF and DXF too. The device's own list, its hover text and Checks always know them all.

### Descriptions in the table

A description belongs to the device: type it in **Device properties**. A contact has none of its own. The table leaves it out, as the coil above
prints it. Choose **Shown** under **Descriptions** in the coil's Symbol properties (Contact table) to print it beside each drawn contact; the
project's choice is **Descriptions in the contact table** in Settings ▸ Sheets.

### What a table is drawn with

A contact table is built from four symbols of the library: a **header** (`contact_header`) and a row for each kind of contact, `contact_no`,
`contact_nc` and `contact_co`. A project symbol with one of those keys replaces the built-in one in every table of the project. The header's `tag`
text slot places the title; a row's slots place its labels (`contact_label.1` to `.3`), its place (`contact_place`) and its description. They need no
tag prefix and no connection point.

## Move a reference

Drag the place under a contact or the one at an arrow, or right-click it for **Scoot** and **Position**. It keeps its place beside the symbol when the
symbol moves; **Reset** (in Move text) puts it back. A reference is never typed over or deleted by itself: hide it or move it.

## How a reference reads

It names a page and a zone of that page's frame. The project chooses the style in **Settings ▸ Sheets ▸ Reference reads**:

| Style | Example | Means |
| --- | --- | --- |
| page and zone (new projects) | `105/B3` | page 105, zone B3 (the letter first, whichever axis is lettered) |
| page and zone, dashed | `105-B-3` | page 105, then the zone's letter and number |
| page and column | `/105.3` | page 105, column 3 |

An end that cannot be found shows `?` (`/?` in the page and column style).

The built-in A3 sheet numbers its columns `1`–`8` and letters its rows `A`–`F` ([Pages](pages.md#sheets-frames-and-zones)). The sheet
`A3 letters numbers` does it the other way: columns `A`–`H`, rows `1`–`6`, so the dashed style reads `110-B-5` (page 110, column B, row 5). Changing
the sheet's grid changes the references on every page.

A frame drawn for a sheet of its own (its **Frame** setting in the title block editor) gives that sheet's grid instead of the project's: give it the
same labels.

## Limits

- A cable has at most 64 references, and cannot go on to a page it is already drawn on.
- A wire attached at both ends is not continued; ECAD names it. To show the cable on such wires of another page, slash them with its tag.
- The two sides of a change-over contact cannot be drawn as two contacts in two places: draw one side, or the whole.
- A row of a contact table does not move on its own; the whole table does. A cable's reference moves with its flag.
- Typed commands are in [Commands and scripts](scripts.md#references).
