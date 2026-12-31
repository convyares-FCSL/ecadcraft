# Terminal strips

A terminal strip (`-X01`) is one tagged device: a run of terminal blocks side by side on a rail, with its
accessories. Each terminal block is a **position** (`-X01:1`); a multi-level block has several levels,
each with its own connection points (`-X01:1.L`, `-X01:1.N`, `-X01:1.PE`). The terminal plan, the
graphical strip pages and the BOM rows are read off the drawing every time; none of them is stored.

Words used here are in the [glossary](../reference/glossary.md).

## Place terminal blocks

**Terminal** is in Draw ▸ Home and on **N**. It is in Draw ▸ Place too, with the rest:

| Tool | Does |
| --- | --- |
| **Terminal** | One terminal block at each click, or a line across wires that puts one on each wire it crosses |
| **Across wires** | The same tool, started with the line |
| **Jumper bar** | Click the positions of one strip; Enter makes the jumper bar (see [Jumper bars](#jumper-bars)) |
| **Renumber** | Renumber the positions in drawing order |
| **Terminal manager** | Opens Terminals ▸ Strips |

Its [card](drawing.md#the-tool-card) has everything it needs, and the page is ready for a click at once:

- **Strip**: the strip last used. Pick another from the list at its right, or type a tag. A tag that no strip has makes a new
  strip, and the card says so: **New strip -X3: made with its first terminal**. One undo takes both back.
- **The type**: feed-through, disconnect, fuse and PE are pictures; **All types** lists every type by its full name. A type of several
  levels has a **Level** line, with **Whole terminal** as its last choice.
- **Place**: **One** puts a terminal block at each click, on a wire or beside it, until Esc. **A line across wires** takes a click on one
  side of the wires and another on the other side: the line between them says how many wires it crosses, with a ring and the
  number it gives on each, and the tool ends when it is drawn. **Space** changes between the two.
- **Next number**: the number the next terminal block gets. Type another and the ones after it count on from there. A number the
  strip already has is refused.

The strip and the type are remembered for the next time, in the next session too. The keyboard stays with the page: a strip's tag, a
type, a level or a number can be typed there, in that order, with Enter after each; Enter alone takes what the card shows.

A terminal block placed on a wire splits it; both halves land on the block and keep one wire number.

On a wire that runs across the page the block lies along the wire, clamp 1 on the left and clamp 2 on the right, and its
number is below the wire. This holds for every type, for one block or many, and with **Place Symbol** too, unless you
turn the symbol yourself first. A **whole terminal** of several levels has its clamps left and right, so it is turned on
a wire that runs down the page instead: clamp 1 at the top, its levels side by side from left to right. Blocks
already placed stay as they are; to turn one, select it and use **Rotate** by 90° about its middle: its wires follow.

The strip's tag prints once per row or column of its blocks on a page, to the left of the first one (the leftmost of
a row, the top one of a column), or above it where its wires run level. It keeps that place whatever is near it:
Checks lists one that prints over a neighbour's wire or past the frame. A fuse strip's tag sits above
the first fuse's rating. One wire that passes the strip in two places shows the tag at both. A tag moved by hand
stays where it was put. Each block prints its position number once (a fuse, disconnect or multi-level block beside
clamp 2, at its lower right).

A given position is kept, also past a gap (`27` after `1`–`2`): the first wire takes it and the next ones
count on from it. A position the strip already has is refused. The reply names the positions used.

A feed-through or PE terminal block has a connection point on each side of its circle: top, right, bottom and
left. A wire stops at the circle on the side it comes from, never inside it, whether it is drawn by clicking,
typed to the block's centre or split by placing the block. The four points are one net, so the potential and wire
number pass through as before, and the terminal plan shows the block as one row. Its top and left points are its
**clamp 1**, its bottom and right points its **clamp 2**. A line across a wire's end at a device is refused: cross the wire along its length, away from its ends. Each
line is one step of undo. A strip with no function or location takes the ones where it is placed (the page's, or a location box's
there), as a placed device does; a value it already has is kept.

Types: feed-through, PE, two-level, two-level bridged, three-level, three-level bridged, L/N/PE, sensor, two-deck
sensor, disconnect, fuse. A bridged type (`x2B`, `x3B`) joins its levels inside the block: they are one net, need no
jumper bar, and the plan marks them joined.
For a multi-level type, place each level with its own line: for example `LNPE` with level `L` across the
L wires, then `N`, then `PE`. One strip results, with labels `1.L`, `1.N`, `1.PE` and so on. The
separator between position and level is a project default (`terminal_block.level.separator`, `.`). The levels of
one position may be drawn on different pages, each where its wires are (`2.1` on one page, `2.3` on another): give
the same `position` and each its `level`. They are one terminal in the plan and on the BOM.
A level's label names its level, so a level is drawn as its circle alone. Where a level's labels are hidden, short
ticks above its circle show the level instead (one for level 1, two for level 2, …).
A **two-deck sensor** terminal (`SEN2`, a double-deck 3-wire sensor terminal) has six levels: each deck's S, +
and −, named by deck number and role, so its labels are `1.1S`, `1.1+`, `1.1-`, `1.2S`, `1.2+`, `1.2-`. Renaming
the roles (`terminal_block.terminal_block_sensor2.levels`, `S,+,-`) renames them on both decks.

Every level has two **clamps**, the places a conductor lands: clamp 1 on the top or left of its symbol, clamp 2 on
the bottom or right. A level placed on a wire splits it there: the part from the top or left lands on clamp 1, the
rest on clamp 2. A terminal block has no inside or outside: the terminal plan lists each conductor, with its cable and core, under the
clamp it lands on (the printed plan has a Cable and a Core column each side of the terminal). Every built-in terminal has two clamps a level; a
symbol of your own edited from one may have more, its further connection point named `.1.3` (level 1, clamp 3). The clamps of one level stay
joined inside, a new one too; in a fuse or a disconnect it is joined to clamp 2. The wires there are listed on
clamp 2's side, each with the terminal's clamp before its number: `clamp 3: L1-01`. A level drawn with a symbol that has only one clamp is a Checks error (**Terminal level with one
clamp**): draw it with a symbol that has two.

Hovering a terminal block shows its label, its type and level, and what each clamp reaches (`clamp 1  -K01:A1
24V-07`, `clamp 2  -W01 core 3 → -M01:U1`).

- **Fuse and disconnect** positions break the net: clamp 1 and clamp 2 each have their own wire number. Give a fuse
  position its rating in its Properties in Terminals ▸ Strips, or in the **Rating** column there once it is ticked
  (`6,3A T` reads as **6.3 A, T**).
  Checks lists **Fuse positions without a rating** until each one has one. Each fuse terminal prints its rating to
  its left, at mid-height, in the drawing's short form (`6.3A T`: the current and the characteristic); a position
  with no rating prints nothing. Move it or hide it on one symbol as a tag is (drag it, Move text, or
  `textplace {"kind":"rating"}`).
- A fuse terminal placed as a device of its own shows in Checks (**Fuse terminals that are devices of
  their own**) with **Make strip position**: it becomes a fuse position of the nearest strip on the page,
  keeping its wires and rating. The fuse terminal's wheel has it too, beside **Edit symbol**.
  In **Terminals**, **Make strip position** (Strips ▸ Terminal) lists these fuse terminals, and the one you click becomes a
  position of the strip picked. Typed: `toposition`.
- A bridge is a wire between two terminal blocks of one strip, drawn with **Bridge** in the **Wire** group. On a fuse or disconnect terminal it is on the clamp its wire lands on: the strip page draws it
  there, and the terminal plan, the Reports table and the CSV name the clamp (`bridge 1 clamp 2`). On the schematic it
  leaves each clamp away from the fuse: above for clamp 1 and below for clamp 2 on wires down the page, left and right on
  wires across it. From clamp 1 of one to clamp 2 of the next it steps across between the two.

## The strip in Device properties

Select a terminal block or its strip:

- **Terminals offered** sets the positions the strip has, so spare positions count: `12`, `12+2PE`, or
  by type, `12+4x3`. Text that does not read is refused under the field. **Terminals** then reads, for
  example, `3 drawn, 6 spare`. Drawing more than the offer gives the Checks row **More terminals than
  the strip offers**, with **Offer drawn**.
- **Parts (BOM)** has a line for the strip's terminals of each type, each kind of accessory and its jumper bars, each under its own
  name with every field a part has (a test plug, a shield clamp and a part of your own once the strip has one) ([Accessories](#accessories)).
- **Accessories placed**, **markers per card** and **jumper bar size**. Where the strip has none, the project's value (Settings ▸
  Terminals and connectors) shows faint.
- **Numbering** says how its blocks number the wires through them: **pass_through** (one number on both clamps,
  the default) or **new_number** (the wires on each block's clamp 2, its bottom or right, take a number of
  their own from the potential's sequence; clamp 1 keeps the net's: `L1-01` on top, `L1-02` below). The
  terminal plan shows each wire under the clamp it lands on. One position can differ from the strip: select its
  terminal and set **This terminal's numbering** (**as_strip** goes back to the strip's), or type
  `setprop {"device":"<strip>","key":"numbering.3","value":"new_number"}`. A fuse or disconnect terminal has no such
  row: its two clamps have their own numbers anyway. Each change is one undo step, with the wire numbers it moves.
- **Show plan** opens Terminals ▸ Strips with the strip picked and its terminal plan under it.

A terminal block's wheel (right-click) has **Edit label**, which asks in a small box, **Jumper bar** with **Accessory** beside it,
**Go to strip plan**, and **Show row**, which picks its row there. At the top left stands **New number after** on a terminal that
one wire number goes through, and **One number through** on one that gives the wires after it a new number: one click turns it
over, for this terminal alone (the strip's own setting is in its Properties). Draw ▸ Place has **Swap top and bottom**, for the terminal selected on the page, and
**Reorder strip**, which opens the Terminals table to drag its rows.

## Terminals ▸ Strips

Every strip's terminals in one read-only list, for a page, CSV or Excel, are on **Terminals ▸ Terminal list**: see
[Reports](reports.md#device-list-terminal-list-and-io-list).

**Terminals ▸ Strips** lists every strip, with a go-to beside its **Plan page**, and under them every terminal of the strip picked, drawn
and spare, in the order it is wired:

- **Page**, with its go-to, then clamp 1's side: **From**, **Cable**, **Core**, **Wire** and the wire's **Size**.
- **Terminal**, its **Terminal size** (the sizes of wire its part takes) and its **Jumper bars, bridges**.
- Clamp 2's side: **Wire**, **Size**, **Core**, **Cable** and **To**.
- What it is: **Level**, **Terminal type**, **Manufacturer Part No**, **Accessory** and **Checks**.

A cable or single wires can be on either side: the drawing says. **Size** is what the wire list has: the wire's own cross-section, its wire
type's, or for a core its cable's. A size that nothing gives is blank. **Columns** adds **Label**, **Rating**, **Potential**, **State** (drawn, free or spare),
**Description**, **Manufacturer**, **Supplier** and **Supplier Part No** ([Columns](workspace.md#columns)).

What a terminal is, is set on its row or in Properties: see [Change a terminal](#change-a-terminal).

**Join it** stands under **From** or **To** where a line is drawn from that clamp and its other end is on nothing. If the end
lies on another line, the two are joined at once. Otherwise the page opens at the open end: click the connection point it goes
to. A supply's feed that ends open is meant, so it has no button.

The ribbon has a group for each thing you work on: **Strip** acts on the strips picked in the upper list, **Terminal** on the
terminals picked in the table, and **Accessory** on the accessories picked there, whichever list you clicked last. The keys
Ctrl+D and Del act on the list you clicked last. A greyed button says why when you point at it. Each edit is one undo step.
**Its page** of a strip and **Place by rule** are in the panel under **Strip**; **Paste**, **Remove jumper bar**, **Swap top and bottom**,
**Change number**, **Change type**, **Promote**, **Demote** and **Make strip position** are in the one under **Terminal**.

**Strip:**

- **New strip** makes a strip with the next tag and one spare position, before anything is drawn. Set how many
  positions it offers in Properties; draw its terminals on their wires later.
- **Renumber** opens the Renumber dialog for this strip.
- **Its plan** shows the page with the strip's terminal plan, and **On panel** the strip on its panel.
- **Duplicate** makes another strip with the next tag and the same terminals, all spare, with their fuse ratings, level
  labels, markers, accessories, jumper bars and parts. Each keeps its number or name and its type.
- **Delete** deletes every strip picked.
- **Its page** goes to where the strip is drawn.
- **Place by rule** puts end stops, end plates and partitions on the strips picked ([Place by rule](#place-by-rule)).

**Terminal:**

- **Add** adds a spare after each terminal picked, of the same type, or at the strip's end when none is picked. The numbers
  after it count up as far as the first gap.
- **Paste**, or Ctrl+V over the table, takes terminals copied from another strip or from a spreadsheet, a row each
  ([Copy terminals](#copy-terminals), [Paste terminals](#paste-terminals)).
- **Duplicate** does the same as Add: a terminal's wires are its own.
- **Its page** goes to where the picked terminal is drawn.
- **Delete** takes the terminals picked off the strip and their symbols off every page; the message names the pages. Their wires
  stay, with an open end that Checks lists. The numbers after them count down.
- **Move up** and **Move down** change places with the terminal before or after. To go further, drag the row onto the terminal
  whose place it takes; the pointer names it. The terminals between move by one. Drag one of several picked rows and they all
  go. An accessory goes with the terminal before it.
- **Swap top and bottom** changes the side the wires of the picked terminals land on: those on clamp 1 are on clamp 2, and the
  other way round. The terminal's symbol is turned over where it is and no wire moves on the page. A jumper bar on fuse or
  disconnect terminals goes to the other clamp with the wires it joins, so all its terminals are swapped together.
- **Change number** and **Change type** open the cell of the terminals picked, to type or pick in
  ([Change a terminal](#change-a-terminal)).
- **Demote** makes the picked terminal the next level of the terminal before it, and **Promote** makes the picked level a
  terminal of its own again, after the one it was on. With several picked, those side by side all become levels of the terminal before
  the first, and the same level is taken off each terminal. The numbers after it count down or up. Two feed-through terminals make a
  two-level one, a third makes a three-level one, and a PE terminal on a two-level one makes an L/N/PE one; ECAD refuses any
  other pair and names the types. The wires, jumper bars and accessories stay, and the symbols stay where they are on the page.
  A terminal with wires at its ends and at its sides is refused until they are at two opposite sides, because a level has one
  clamp at each end. A part chosen for the one terminal is not kept: it takes the part of its new type.
- **Promote** on a fuse terminal takes it off the strip as a device of its own with the next tag (`-F5`). Its symbol, wires,
  rating and part go with it. Take it off its jumper bar first. **Make strip position** puts it back.
- **Jumper bar** joins the terminals picked with one: hold Ctrl or Shift and click two or more. It joins exactly
  those picked, not one between them. As on the page, a jumper bar between two potentials is made, and Checks says so:
  an error when it is a short circuit ([Net joins two potentials](checks/nets.md#net-joins-two-potentials)).
- **Remove jumper bar** takes off the one on the terminals picked. Where several meet, pick every terminal of the one
  to remove.

**Accessory:**

- **Add** opens a menu: a partition, end plate, end stop, strip label, test plug or shield clamp after each terminal picked, a
  marker on it, the strip's own ends and markers, and a part under a name you type.
- **Delete** removes the accessories picked. Several go together when they are of one kind, or all at one place.

A terminal keeps its rating, marker, the accessory after it and its jumper bars when its number changes, and a part line stays with
the terminals it is for. An inserted spare never joins a jumper bar.

A spare keeps the number or name and the type it was inserted, typed or pasted as, also when there is a gap before it. A new one
takes the lowest free number. Where only the offer says how many there are of a type, feed-through comes first and then type by
type. A terminal placed with no number given is the next spare of its type. When the offer is made smaller, the last spares on the
rail go.

### Change a terminal

These are set on the terminal's row, drawn or spare, or in **Properties**. With several terminals picked, the first three are set for all
of them, in one undo step. What cannot be done is refused, and the message says why.

- **Terminal** is its position: another number or name (`N`, `PE1`, `20`). Several picked count on along the rail from what you type: `20`
  on three gives 20, 21 and 22, and `PE1` gives PE1, PE2 and PE3. To type for several, press F2 on them, or use **Change its number or
  name…** on their menu. A number another terminal has is refused.
- **Level** makes a terminal a level of the one before it, or a level a terminal of its own, as **Demote** and **Promote**
  do. Where neither is possible the level is only read.
- **Terminal type** is picked from a list. The terminal keeps its place, its number and its wires, and its symbol on the page is drawn as the
  new type. Its own part and a fuse's rating go with the old type, and the message says so. A type with fewer levels than are drawn is
  refused.
- **Label** renames one level; blank gives back the label its number gives it. **Rating** sets the rating of a fuse terminal that is drawn.
  Both are for one terminal at a time. In the table, tick their columns in **Columns** first.
- Your own [user fields](properties.md#user-fields) for a terminal, once they have a name. Each has a column to tick too.

### The menus of a strip, a terminal and an accessory

Right-click a row, or press the Menu key on it. An item that does not apply is greyed, and says why when you point at it. On one of
several picked rows, the menu works on them all; on a row that is not picked, on that row alone.

- **A terminal:** **Add a terminal before** and **after**; **Add an accessory…**, which opens the accessory menu there; **Jumper bar to
  the next terminal**, or **on the terminals picked** when there are several; **Remove jumper bar**; **Swap top and bottom**; **Change its
  number or name…**; **Change its type…**; what the terminal can become (**Make it a level of the terminal before it**, **Make it a terminal of its own** or **Make it a device**); **Go to
  its page**; and **Delete**. Where they apply it also has **Join it**, **Hide jumper bar** or **Show jumper bar** (see
  [Jumper bars](#jumper-bars)) and **Start a new sheet of the plan here** (see [Strip pages](#strip-pages)), for the terminal you
  clicked alone.
- **An accessory:** **Add an accessory…** and **Delete**.
- **A strip:** **Add a terminal**, a spare at its end; **Go to its terminal plan**, **its page** or **its place on the panel**;
  **Renumber…**; **Place by rule**; **Duplicate**; **Properties**, where you type its tag, description, location and function; and
  **Delete**.

The Reports window's **Terminals** tab shows the same plan per strip, with an **Accessories** switch and
the **Accessory ▾** menu for a strip's ends and markers.

### Copy terminals

Pick the rows in the strip's table (Ctrl or Shift and click, or Ctrl+A) and press Ctrl+C. The bottom bar says how many were
copied.

- **Into a spreadsheet** they go as cells, with the columns the table shows and their headings. A terminal of several levels is a
  row for each, with its number and its label (`4.1 4.L`), and a jumper bar is written on each terminal it joins (`1-3`).
- **Into a strip:** show it in **Terminals** and press Ctrl+V. Each terminal picked comes as a new spare with its number or name,
  type, part, fuse rating, numbering, marker, the labels given to its levels, and the accessories after it. A jumper bar comes with
  the terminals that were picked with it, when there are two or more. The strip's end stops, end plates and strip label come when
  their rows were picked, unless the strip has them.
- Where the strip has one of the numbers already, the numbers go on together from its highest, and a name it has takes the next number.
  The bottom bar says so: `-X2 has some of these numbers: 1 to 4 are now 13 to 16.` So Ctrl+C and Ctrl+V on one strip add the same
  terminals again at its end.
- Wires, wire bridges, pages and the place on the panel belong to the one terminal and are not copied. A jumper bar takes the
  part of the strip it comes to.

Rows picked from more than one strip, and cells changed in a spreadsheet, are pasted as a spreadsheet's (below). Ctrl+C takes the
rows picked in every other table too, as cells.

### Paste terminals

Copy the cells in the spreadsheet, show the strip in **Terminals** and press Ctrl+V or **Paste**
(`strippaste {"strip": "<id>", "text": "1\tPE\n2\tFUSE"}`). It is one undo step.

- The first row may be headings: **Terminal** (the number or name), **Type**, **Manufacturer**, **Manufacturer Part No**,
  **Supplier** and **Supplier Part No**, in any order, in English, German or French. With no headings the first column is the
  number and the second the type.
- These headings are read too, in English: **Rating** (`4 A`), **Level labels** (`1=24V`, a line in the cell for each level),
  **Numbering** (`pass_through` or `new_number`), **Jumper bars** (a number; the terminals with the same one are joined, `1.2` on
  level 2 and `1.2/2` on its clamp 2) and **Accessories** (`marker, end_plate`).
- A type is written as the strip's offer writes it (`PE`, `x2`, `x3`, `DIS`, `FUSE`, …) or by its name. A new terminal with no
  type is a feed-through terminal.
- A number or name the strip does not have (`20`, `N`, `PE1`) makes a new spare terminal. One it has takes what the row gives: the type of a spare,
  and the terminal's own part. A blank cell changes nothing.
- The bottom bar says what was added and changed, which rows were left out and why, and which columns were not read. A row
  is left out when it gives a drawn terminal another type (its type is its symbol's), when its type or number does not
  read, or when the number was in an earlier row.

### One strip out of two

Give a strip the tag of another and choose **Make it the same device**. The strip that had the tag keeps its terminals as they are
and the other's come after them, each with its wires, part, fuse rating, marker, the accessory after it and its jumper bars. When
the two have a number in common, the other's are numbered on from the highest there (a spare counts too), and the answer says so:
`-X02's terminals are numbered on from the others: its 1 is now 13, its 8 is now 20.` Numbers that do not meet stay.

- **Terminals offered** is what both offer together.
- A part only one strip has is the merged strip's.
- Where both have a part for the same terminal type or for their jumper bars, and it is another one, the terminals and jumper bars
  that move keep theirs as a part of their own.
- A strip buys one part for each kind of accessory. Where the two differ, the part of the strip that keeps its tag is used for all, and
  the answer names the one not kept.
- An end stop or end plate that both strips start or end with is there once, and so is the strip label.

One undo puts both strips back.

## Accessories

End stops, end plates, partitions, strip labels, test plugs, shield clamps and markers are parts you place where you want them, and so is
any other part on the rail, under a name you type (**Custom**).
ECAD adds none until you ask: place each by hand, or [by rule](#place-by-rule). They appear in the terminal plan where they are on the rail, and on the BOM. One keeps its
place when a terminal beside it is erased: a partition after 4 is after 3 once 4 is gone. A marker goes with its terminal.

- **End stop, start**, **End stop, end** and **End plate** are ticks on the strip's row in Terminals ▸ Strips. Tick one and the part is
  on the rail: a stop before the first terminal, a stop after the last, a plate after the last terminal and before its stop. What is at
  the end stays there when you add terminals. Take the tick off and it comes off the strip, whoever placed it. With several strips
  picked, one tick sets them all, in one undo step. A plate between two terminals has no tick.
- **Accessory** (Draw ▸ Place, or **Accessory** beside **Jumper bar** on a terminal block's wheel): pick a
  position and choose what goes after it, for example a partition. **cUstom** asks for the name.
- The Terminals tab's **Accessory ▾** menu places items at the strip's start or end (**At start: end
  stop**, **At start: strip label**, …) and **Marker on every position**. The ribbon's **Accessory** menu has a field at its foot for a part of
  your own: type its name and press Enter, and it goes after the picked terminal, or at the strip's end when none is picked.
- All of one name on a strip are bought as one part, once each. The strip page draws a test plug, a shield clamp and a part of your own as a
  narrow box with its name in it; the printed table names it in its row, between the terminals.
- Parts: what each accessory and each terminal type is bought as, on the strip in Device properties (**Parts (BOM)**: a line for each,
  with the fields every part has, the ticks **Include in BOM** and **Consumable** included), or for every
  strip of the project in **Settings ▸ Terminals and connectors** (`strippart {"project": true, "item": "end_stop",
  "manufacturer_part_no": "ES-1"}`). A field the strip leaves blank takes the project's, one field at a time, and Device properties shows it greyed in the empty field, Qty and Pack size too. The
  project's supplier, supplier part number, description, Qty and Pack size come with its manufacturer part number only: a strip with a part number of
  its own takes none of them. **Qty** is how many each terminal, accessory, marker card or jumper bar takes (one
  when blank: two screws to an end stop is `2`), and the BOM counts them for the strip; **Pack size** is how it is sold. Jumper bars of one
  part are cut together: where two of them name another supplier, the BOM's Supplier shows `?` and says which bar has which. An accessory without one is counted in Checks (**strip accessories
  have no Manufacturer Part No**) and left off the BOM.

### Place by rule

In **Settings ▸ Terminals and connectors**, tick what a strip gets: an end stop at each end, an end plate after each row of one
terminal type, a partition between two potentials, a partition between two terminal types. All four are off until you tick
them. A company standard can set them for every project, and one strip can have its own (`setprop` on the strip).

Pick one or more strips and press **Place by rule** on the Terminals tab (`placebyrule`). The ribbon says what was placed on
each strip, and one undo takes it all back.

- Nothing is placed until you press it. After you add terminals or change the rule, press it again: what the rule placed goes
  where it belongs now, and what is no longer wanted comes off.
- What you placed yourself is never moved or removed, and counts: with an end stop of yours at the start, only the other end
  gets one.
- Two neighbours are on different potentials when both potentials are known and they share none, so a fuse terminal beside
  its own feed gets no partition. A terminal with no known potential gets none either.
- No partition goes where a jumper bar passes, nor where an end plate stands or the rule places one: that side is closed
  already.

Checks lists **Strip without the accessories its rule places**, with what is missing and **Place them**. With no rule set
there is no such row, and it can be turned off or ignored like any other.

### Parts of one terminal

- **One terminal that is another part**: pick it in Terminals ▸ Strips and type its part in Device properties ▸ **Parts (BOM)**, such as
  a larger terminal for the incoming supply. The fields show its type's part until you type there, and again when you clear them.
  A part number of its own takes no supplier part number from the type. The BOM counts it as its own part and one fewer of
  the type's, and the printed terminal plan names it in the strip's heading (`terminal 5 (part: WDU 4)`). The part stays with the terminal
  when its number changes, and goes when you change its type. On the page, select the terminal: its part number and
  manufacturer are in Device properties.

## Jumper bars

A jumper bar joins positions of one strip into one net. It is a part owned by the strip, not a wire,
and is drawn, on every page, at its terminals, as a dashed line at their centre height. Two terminals of the strip
drawn side by side on a row, of any level, that the strip's jumper bars join (across positions, or between the levels
of one position, directly or through other bars) have the line run between them, so a row joined end to end is one
line. A terminal joined to one drawn elsewhere (another row or page, or past a terminal the bars do not join) shows
just a stub toward that side: toward the position before or after it, or to the right for another level of its
position. Nothing is drawn between rows or across the sheet. On a row with a line each position's label sits below
right of its circle, clear of the line (unless it was placed by hand). Terminals on wires that run across the
page have their line down the page, whole multi-level terminals too, unless two of those stand side by side.

On a fuse or disconnect terminal the line is at the clamp the bar joins, never across the break. A bar from clamp 1 of
one terminal to clamp 2 of another shows a stub at each.

Bars that meet on one terminal and clamp are joined and read as one line. Bars that are not joined never share a line:
where several run along one row (L, N and PE, for example), each has a line of its own beside the terminals, with a dot on
exactly the terminals it joins. A line that crosses a wire without a dot does not join it. Two bars side by side are
drawn at different heights. A bar that would run through a PE terminal's earth mark, or whose stub would reach a
terminal it does not join (the next level of a multi-level terminal placed whole), is drawn beside the terminals too,
with a dot on each it joins.

To keep a jumper bar but stop showing it on the drawn pages, hide it: right-click its line and pick **Hide jumper bar**,
or right-click one of its terminals in Terminals ▸ Strips and pick **Hide jumper bar 1-4 on the pages**. **Hide** in the
Jumper bar tool does it before you finish. A hidden jumper bar still joins its positions into one net and is still on the
parts list. The terminal plan and the strip page still show it, so the strip is built with it; in the Terminals table it says
**1-4 hidden**, and **Show jumper bar 1-4 on the pages** in the same menu draws it again. Typed: `jumperbar {"jumper_bar": {...}, "shown": false}`. Erasing a drawn jumper bar line deletes the jumper bar.

1. Choose **Jumper bar** in Draw ▸ Place, or on a terminal block's wheel,
   and click the positions; Enter ends. Consecutive picks take the positions between them.
2. Hovering the line shows its positions and the bars needed. Selecting it shows its **Positions** in the
   Device properties; type `1-5` to extend it. Erase the line to delete the jumper bar.

On a multi-level strip a jumper bar joins one level across positions (the `+` levels of a sensor strip,
for example) or the levels of one position. On a fuse or disconnect level a jumper bar is on clamp 1 unless its
positions say clamp 2: `1.1/2-4.1/2`, or `1, 2.1/2` for clamp 1 of terminal 1 and clamp 2 of terminal 2. To move a bar
back from clamp 2, type clamp 1 out: `1.1/1-4.1/1`; positions typed with no clamp keep the clamp the bar is on.
Levels are the same: `1.2-3.2` typed over `1-3` moves the bar to level 2, `1.1-3.1` moves it back, and positions typed
with no level keep the level the bar is on. A bar can't be made on, or moved to, a level its terminals lack, and the message says so. The terminal
plan, the Reports table and the CSV name the clamp on such a terminal (`clamp 2`). The BOM counts jumper bars as bought: jumper bars that meet in a lane on one
level are one run, and each part's runs are cut from bars of the bar size (10 unless the strip or project says
otherwise). A run longer than a bar is a row, bought as whole bars of its own (a 24-position row takes 3 bars of
10); its offcut stays with it, and two rows' offcuts never share a bar. The shorter runs are pieces, cut from the
rows' offcuts first, then from as few new bars as hold them. A row that fills its bars exactly leaves no offcut. A
jumper bar between the levels of one position, written as a range (`1.1-1.3`) or as its points (`1, 1.2, 1.3`, which reads back as the
range), is a piece one position long.

A jumper bar joins the terminals it was made on and no others, whatever their numbers become: a terminal placed later
between two of them is not on the bar until you extend it, and the bar then reads `1, 3` where it read `1-3`.

A jumper bar is strip data: typed positions may name a level that no page draws. To join 2.1 on one page to 3.2 on
another through 3.1, which is drawn nowhere, type `jumperbar {"strip": ..., "positions": "2-3, 3.1-3.2"}`, or make
two bars (`2-3` and `3.1-3.2`): bars that meet in one level join through it, drawn or not. On a bridged type
(`x2B`, `x3B`) a level no page draws is still part of its position, so `2-3` alone joins position 3 there. One range cannot run
across both positions and levels (`2.1-3.2` is refused), because it would not say which level joins them.

Checks: **Jumper bar crosses a partition** (fix: **Split jumper bar at** or **Remove partition**),
**Jumper bar names positions the strip lacks** (**Drop missing positions** or **Delete jumper bar**),
**Jumper bar names a level the position lacks** (**Drop missing levels** or **Delete jumper bar**). A jumper bar, a wire
bridge or a terminal that joins its own levels, where it joins two potentials, such as L1 to L3, is an error at its terminals, or a warning
where the two may be one supply: see [Net joins two potentials](checks/nets.md#net-joins-two-potentials).

## Strip pages

Add a generated page with **New page**, type `Report: Terminal plan` or `Report: Terminal strips`: its **Strip** picks every strip or one (see
[Pages](pages.md#generated-pages)). A book may hold both kinds, for
the same strips. Typed: `newpage {"generated": "terminal_blocks", "style": "table", "strip": "<id>"}` (`"style": "graphic"`
for the drawn strip; no `strip` for all of them). A page of one strip is described by it, `Terminal plan -X01` or
`Terminal strip -X01`, unless you give it a description, and that
follows when the strip's tag changes. A page you rename keeps your name.

- **Terminal plan**: the plan as a table, every strip or one. Each side of the terminal has its own cables: a cable's
  name is on its first core's line, and a line down the Cable column runs past every core of it that follows. A cable that runs on
  to a further sheet is named again there (`-W01 (cont.)`). In **Jumper bars, bridges** an `o` is a jumper bar on the
  terminal and `:` one that passes it; a wire bridge is named, `bridge 1`, with a dot and a line to its other terminal.
- **Terminal strips**: a picture of each strip as wired on the rail. One column per level, clamp 1's
  conductors up to their targets (a line ending in a reference with no other arrow of its name shows the reference's own name, `NAME >`; a counterpart's reference wins), clamp 2's down, each with its wire number; the terminal block's own place
  beside its label. PE levels are green and yellow, spare positions dashed, a fuse shows its break mark and
  rating. Each jumper bar is a line of its own, on whatever level it runs, with a dot on every terminal it joins and
  none where it only passes; bars that meet on one terminal read as one line. It is dashed where it skips a terminal
  of its level. On a fuse or disconnect terminal the dot is on the side of the break its clamp is on: above it for clamp 1,
  below it for clamp 2. A bar that joins clamp 1 of one terminal and clamp 2 of another steps from one side to the other
  between them. Each wire bridge is a line of its own too, with its number at its first terminal: in the lower half, or
  where a fuse or disconnect terminal is on it, at its clamps as a bar is, next to the bars. The name of the potential a terminal carries stands over it, once for a group of neighbours on the same potential, with a line on to the last of
  them; terminals with none have no name, and a net that joins two potentials names both (`L1 + L3`). Where a fuse's or
  disconnect's clamp 2 carries another potential, that one stands below. Accessories (end plates, end stops,
  partitions, test plugs, shield clamps, parts of your own) are columns of their own, drawn only where the strip has them; markers are small boxes on top.
  A cable is drawn on the side its cores land on, clamp 1's or clamp 2's: each core's lead names its colour
  (`BN`, from the core itself, a colour-code label, or its cable type in core order) and runs on to the
  cable's bar; a core the project gives no wire number prints its colour and far end only. A box past the bar holds the cable's
  tag, manufacturer part number and description (its own, else its cable type's), with an arrow on to the devices at its far
  end, each with its tag, description and location. Long strips run onto further sheets, never splitting a
  position: a sheet takes as many columns as fit its width (11 mm a column by default). Each sheet is a page of
  the book with its own number, titled by its strip and which of the strip's sheets it is: `-X01 <description> (2/5)`.

**Where a sheet starts.** Both kinds go on to a new sheet when one is full. To choose the place yourself, right-click the
terminal in Terminals ▸ Strips and pick **Start a new sheet of the plan here**: at the first terminal of the next voltage,
say, or of the next machine. The row then says **New sheet**, the choice stays with the terminal when its number changes, and
**No new sheet of the plan here** takes it back.

A terminal plan page's style is `table` or `graphic`: Settings ▸ Standards ▸ **Terminal strip pages ▸
Terminal plan style**, for the project or one page. The same group holds the layout lengths, the space between bars and a cable's box;
a company's standard may set them all. On A4 and
Letter landscape a graphic page has no room for the text of a cable's far end; the cable's box and each lead's target
stay. Text sizes follow the text styles (a terminal's number is the connection point label's, 1.8 mm). Everything prints in ink but
a PE level's green and yellow; printed black, a PE level's green stripes are an ink hatch and the yellow ones are
left out. A missing value prints as a `?` box on both. A cable core leaves its wire number empty, as cores carry none, unless the project
numbers them (**Number cable cores**); then one with no number yet is marked like any other wire.

Three display options sit in the same group, set for the project and changeable on one strip page as the plan style
is (typed: `setdefault {"key": "strippage.end_devices", "level": "page", "page": …, "value": "yes"}`):

- **Cable bar and box** (`strippage.cable_box`, on): each cable's bar and box.
- **Core colour names** (`strippage.core_colours`, on): each core lead's colour.
- **End devices beyond the targets** (`strippage.end_devices`, off): past each clamp's targets, a box with the far
  device's tag and the place where that end is drawn (`1/B1`), so you see where each wire goes; neighbouring
  positions whose wires go to the same device share one box that spans them. Nothing is stored for it.

## Checks

Besides those above: **Terminal drawn twice**, **Terminal level drawn twice**, **Terminal level with one clamp**, **Position mixes terminal
types**.

## Command window

```
terminalblocks {"from": [x, y], "to": [x, y]}
terminalblocks {"strip": "<id>", "type": "lnpe", "level": "N", "from": [x, y], "to": [x, y]}
terminalblocks {"strip": "<id>", "pe": true, "from": [x, y], "to": [x, y]}
bridge {"from": "<connection point id>", "to": "<connection point id>"}
strip {"strip": "<strip id>", "offer": "12+2PE"}
setprop {"device": "<strip id>", "key": "rating.<position>", "value": "2A"}
terminalblocklabel {"connection_point": "<id>", "text": "2N"}
terminalblocklabel {"connection_point": "<id>", "position": "2.1"}
terminalblocklabel {"strip": "<id>", "at": ["4", "5", "6"], "position": "20"}
toposition {"device": "<fuse terminal id>"}
todevice {"strip": "<id>", "position": "4"}
stripnew {"offer": "12+2PE"}
stripposition {"strip": "<id>", "edit": "insert", "at": "4"}
stripposition {"strip": "<id>", "edit": "insert_before", "at": "4"}
stripposition {"strip": "<id>", "edit": "delete", "at": "5"}
stripposition {"strip": "<id>", "edit": "up", "at": "6"}
stripposition {"strip": "<id>", "edit": "move", "at": ["2", "3"], "to": "8"}
stripposition {"strip": "<id>", "edit": "swap", "at": "4"}
stripposition {"strip": "<id>", "edit": "demote", "at": "5"}
stripposition {"strip": "<id>", "edit": "promote", "at": "4", "level": 2}
stripposition {"strip": "<id>", "edit": "type", "at": ["4", "5"], "type": "fuse"}
stripposition {"strip": "<id>", "edit": "new_sheet", "at": "20"}
stripposition {"strip": "<id>", "edit": "same_sheet", "at": "20"}
stripposition {"strip": "<id>", "edit": "fields", "at": ["4", "5"], "user": {"1": "Shop"}}
setdefault {"key": "terminal_block.rule.end_stops", "level": "project", "value": "yes"}
placebyrule {"strips": ["<id>"]}
stripends {"strips": ["<id>"], "end_stop_start": true, "end_stop_end": true, "end_plate": true}
accessory {"strip": "<id>", "at": "start", "items": ["end_stop"]}
accessory {"strip": "<id>", "at": "all", "on": true, "items": ["marker"]}
accessory {"strip": "<id>", "at": "2", "remove": ["partition"]}
accessory {"strip": "<id>", "at": "4", "add": ["shield_clamp", "custom:Cable foot"]}
jumperbar {"connection_points": ["<id>", "<id>"]}
jumperbar {"strip": "<id>", "positions": "7, 9, 11", "skip": true}
jumperbar {"jumper_bar": {"strip": "<id>", "n": 1}, "add": "5"}
strip {"strip": "<strip id>", "bar_length": 4, "marker_card": 10}
strippart {"strip": "<strip id>", "item": "PE", "manufacturer_part_no": "PE-4", "manufacturer": "Acme"}
strippart {"strip": "<strip id>", "at": "5", "manufacturer_part_no": "WDU 4"}
strippart {"strip": "<strip id>", "jumper_bar": 1, "manufacturer_part_no": "JB-10"}
strippart {"project": true, "item": "partition", "manufacturer_part_no": "TP-1"}
strippart {"strip": "<strip id>", "item": "custom:Cable foot", "manufacturer_part_no": "CF-1"}
stripplan {}
newpage {"generated": "terminal_blocks", "style": "graphic", "strip": "<strip id>"}
renumber {"kind": "terminal_blocks", "preview": true}
```

`terminalblocks` takes at most 200 crossings. `jumperbar` edits also take `remove`, `split_at` and
`delete`. `stripplan` only reads: each row has a `kind`, `terminal_block` or `accessory` (accessory rows only
with accessories, the default). Each edit is one transaction.

## Limits

- Marker text is not printed. A part of your own has a project default only once `strippart` with `project` sets one.
- A multi-level terminal drawn as one symbol with every level on it cannot be demoted or promoted; draw it level by level.
- Multi-level terminal blocks still have one connection point per level at the circle's centre; only feed-through
  and PE blocks have a point on each side.
