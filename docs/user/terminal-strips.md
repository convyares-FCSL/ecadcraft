# Terminal strips

A terminal strip (`-X01`) is one device: terminal blocks side by side on a rail, with their accessories. Place the blocks on the wires; ECAD draws the terminal plan and the strip pages from them.

| To | Go to |
| --- | --- |
| Put terminals on wires | [Place terminal blocks](#place-terminal-blocks) |
| Order, renumber or change them, add spares | [Terminals ▸ Strips](#terminals--strips) |
| Join terminals | [Jumper bars](#jumper-bars) |
| Add end stops, plates and partitions | [Accessories](#accessories) |
| Print the plan or a picture of the strip | [Strip pages](#strip-pages) |

A block is a **position** (`-X01:1`). One of several levels has a label for each (`-X01:1.L`, `-X01:1.N`, `-X01:1.PE`). Each level has two **clamps**, the places a wire lands: clamp 1 at the top or left of its
symbol, clamp 2 at the bottom or right. The other words are in the [glossary](../reference/glossary.md).

## Place terminal blocks

1. Press **Terminal** in Draw ▸ Home, or **N**.
2. In its [card](drawing.md#the-tool-card) pick the **Strip**, or type a new tag, and the type. **All types** lists every type.
3. Pick **Place**:
   - **One:** click a wire, or an empty place, for each block. Esc ends.
   - **A line across wires:** click on one side of the wires and on the other. The line says how many it crosses and the number each block gets.
4. **Next number** is the number the next block gets. Type another to count on from there.

**Space** changes between One and the line. The strip and the type are remembered. A block on a wire splits it; both halves land on the block and keep one number.

- **A type of several levels:** pick **Whole terminal**, or one **Level** and draw a line for each: `L` across the L wires, then `N`, then `PE`. The levels of one block may be drawn on different pages:
  type the same number.
- **On a wire that runs across the page** the block lies along it. To turn one that is placed, select it and use **Rotate**: its wires follow.
- **A bridge** is a wire between two blocks of one strip: press **Bridge** in Draw ▸ Wire, or **B**.

The other tools are in Draw ▸ Place: **Across wires** (the same tool, started with the line), **Jumper bar**, **Accessory**, **Swap top and bottom**, **Reorder strip**, **Renumber** and **Terminal manager**.

### Fuse and disconnect terminals

They break the wire: each clamp has its own wire number. Give a fuse its **Rating** in Properties, or in the **Rating** column of the table (`6.3A T`); it prints to the left of the terminal.
Checks lists those without one.

A fuse terminal that is a device of its own shows in Checks. **Make strip position**, there or on its wheel, makes it a terminal of the nearest strip, with its wires and rating.

### Number the wires through a terminal

- **For one terminal:** click **New number after** on its wheel. It gives the wires on clamp 2 a number of their own (`L1-01` before, `L1-02` after). **One number through** goes back.
- **For the whole strip:** set **Numbering** in its Properties.

A fuse or disconnect terminal has two numbers anyway.

## The strip in Device properties

Select a terminal block or its strip:

- **Terminals offered** is how many the strip has, spares counted: `12`, `12+2PE`, or by type `12+4x3`. **Terminals** then reads `3 drawn, 6 spare`. With more drawn than that Checks offers **Offer drawn**.
- **Parts (BOM)** has a line for the terminals of each type, for each kind of accessory and for the jumper bars.
- **Accessories placed**, **markers per card**, **jumper bar size** and **Numbering**. Blank ones show the project's, from **Settings ▸ Terminals and connectors ▸ Strips**.
- **Show plan** opens the strip in Terminals ▸ Strips.

## Terminals ▸ Strips

The upper list has every strip. Under it are the terminals of the one picked, drawn and spare, in the order they are wired: clamp 1's side at the left (**From**, **Cable**, **Core**, **Wire**, **Size**),
the terminal in the middle, clamp 2's side at the right. A cable can be on either side: the drawing says. **Columns** adds more, such as **Label**, **Rating** and **Description**. Take the
tick off **Accessories** over it to see the terminals alone.

- **Make a strip before anything is drawn:** press **New strip**, then set how many terminals it offers in Properties.
- **Add a spare:** press **Add**. It goes after each terminal picked, or at the end. The numbers after it count up as far as the first gap.
- **Take terminals off:** press **Delete**. Their symbols go from every page; the wires stay with an open end.
- **Change the order:** drag a row onto the terminal whose place it takes, or use **Move up** and **Move down**. Several picked go together.
- **Join an open line:** press **Join it**, under **From** or **To**, where a line from that clamp ends on nothing.
- **Go to it:** press **Its page**, **Its plan** or **On panel**.
- **Copy a strip:** press **Duplicate**. It makes one with the next tag and the same terminals, all spare.

The ribbon has a group for each: **Strip** acts on the strips picked, **Terminal** on the terminals, **Accessory** on the accessories; the arrow by the group's name has the rest. Ctrl+D and Del act on the
list you clicked last. A grey button says why. Each edit is one step to undo. The same list for a page or Excel is on **Terminals ▸ Terminal list** ([Reports](reports.md#device-list-terminal-list-and-io-list)).

### Change a terminal

Set these on the row, or in **Properties**. With several picked, the first three are set for all.

- **Terminal**: its number or name (`N`, `PE1`, `20`). Several count on from what you type: press F2 on them and type `20` for 20, 21, 22.
- **Level**: makes it a level of the one before, or a terminal of its own, as **Demote** and **Promote** do.
- **Terminal type**: from a list. The terminal keeps its number and wires, and its symbol changes on the page. Its own part and a fuse's rating go.
- **Label** renames one level; blank goes back. **Rating** is a fuse's.
- Your own **[user fields](properties.md#user-fields)** for a terminal, once they have a name. Each has a column to tick.

**Swap top and bottom** changes the side the wires land on; no wire moves on the page. **Demote** makes levels out of terminals: two feed-through make a two-level one, a third a three-level one, and a PE on a
two-level one an L/N/PE. **Promote** takes a level off again, or takes a fuse terminal off the strip as a device of its own (`-F5`).

### The menus of a strip, a terminal and an accessory

Right-click a row, or press the Menu key. On one of several picked rows it works on them all.

- **A terminal:** add one before or after, add an accessory, join it with a jumper bar, change its number or type, make it a level or a device, start a new sheet of the plan, go to its page, delete.
- **An accessory:** **Add an accessory…** and **Delete**.
- **A strip:** add a terminal, go to its plan, its page or its place on the panel, **Renumber…**, **Place by rule**, **Duplicate**, **Properties** and **Delete**.

### Copy terminals

Pick rows and press Ctrl+C.

- **Into a spreadsheet** they go as cells, with the columns shown and their headings.
- **Into a strip:** show it in **Terminals** and press Ctrl+V. Each comes as a new spare with its number, type, part, rating, marker, level labels and the accessories after it, and a jumper bar with the terminals that
  were picked with it. Numbers the strip has already go on from its highest, and ECAD says so.

Wires and the place on the panel are not copied. Ctrl+C and Ctrl+V on one strip add the same terminals again at its end.

### Paste terminals

Copy the cells in the spreadsheet, show the strip and press Ctrl+V, or **Paste**. The bottom bar says what was added, changed and left out, and why.

- **With no headings** the first column is the number and the second the type.
- **Headings** may be **Terminal**, **Type**, **Manufacturer**, **Manufacturer Part No**, **Supplier** and **Supplier Part No**, in any order, in English, German or French.
- **A number the strip does not have** makes a new spare. One it has takes what the row gives. A blank cell changes nothing.
- **A type** is written as in the offer (`PE`, `x2`, `x3`, `DIS`, `FUSE`) or by its name. With none it is feed-through. A drawn terminal keeps its type.

### One strip out of two

Give a strip the tag of another and choose **Make it the same device**. The strip that had the tag keeps its terminals, and the other's come after them with their wires, parts, ratings, markers, accessories and jumper
bars. Numbers both have are counted on, and ECAD says so: `-X02's terminals are numbered on from the others: its 1 is now 13.`

- **Terminals offered** is what both offer together. An end stop, end plate or strip label that both have is there once.
- Where the two have another part for the same type or the jumper bars, those that move keep theirs. For an accessory the part of the strip that keeps its tag is used, and the answer names the other.

## Accessories

End stops, end plates, partitions, strip labels, test plugs, shield clamps and markers, and any other part under a name you type. ECAD adds none until you ask.

- **At the ends:** tick **End stop, start**, **End stop, end** or **End plate** on the strip's row in Terminals ▸ Strips. They stay at the end when you add terminals.
- **After a terminal:** press **Accessory** in Draw ▸ Place or on its wheel, or **Add** in the ribbon's **Accessory** group. A part of your own goes in the field at the foot of that menu.
- **On every terminal:** pick **Marker on every position** in the **Accessory** menu.
- **Take one off:** pick it in the table and press **Delete**.

One keeps its place when a terminal beside it goes: a partition after 4 is after 3 once 4 is gone. A marker goes with its terminal.

### Place by rule

1. In **Settings ▸ Terminals and connectors ▸ Strips** tick what a strip gets: an end stop at each end, an end plate after each row of one type, a partition between two potentials, a partition between two types.
2. Pick the strips and press **Place by rule**. Press it again after you add terminals: what the rule placed moves to where it belongs.

What you placed yourself is never moved, and counts. No partition goes where a jumper bar passes or an end plate stands, nor where a terminal's potential is not known or the neighbours share one. Checks lists **Strip without the accessories
its rule places**. A company's standard can set the rule for every project.

### Parts of the strip

- **For one strip:** use **Parts (BOM)** in Device properties, a line for each terminal type and accessory. **Qty** is how many each takes: two screws to an end stop is `2`.
- **For every strip of the project:** use **Settings ▸ Terminals and connectors ▸ Strip parts**: each terminal type and accessory on a line, **None** where it has no part. Click a line, or Tab into it, to fill it in; its **Datasheet** and **Link** are under it then, and a line that has one has an arrow at its end. A field the strip leaves blank takes the project's; the supplier, supplier part number, description, Qty and Pack size come only with the
  project's own part number.
- **For one terminal that is another part,** such as a larger one for the incoming supply: pick it in the table and type its part. The BOM counts it by itself. It goes when you change its type.

An accessory with no part number is left off the BOM and counted in Checks.

## Jumper bars

A jumper bar joins terminals of one strip into one net. It is a part on the strip, not a wire.

- **On the page:** press **Jumper bar** in Draw ▸ Place or on a terminal's wheel, click the terminals, and press Enter.
- **In the table:** pick two or more terminals (Ctrl or Shift) and press **Jumper bar**. It joins exactly those picked.
- **Extend it:** select its line and type its **Positions** in Device properties: `1-5`, or `7, 9, 11`.
- **Take it off:** erase its line, or **Remove jumper bar** in the table with its terminals picked.
- **Hide it on the pages:** press **Hide jumper bar** on its line's wheel. It still joins, and is still in the plan and the parts list. **Show jumper bar** in the terminal's menu draws it again.

It is drawn as a dashed line through the terminals. Where one is drawn elsewhere a short stub points that way. Bars that are not joined have lines of their own beside the terminals, with a dot on each
terminal they join. It joins the terminals it was made on, whatever their numbers become.

**On levels and clamps**, type the positions so:

| Typed | Joins |
| --- | --- |
| `1.2-3.2` | Level 2 of terminals 1 to 3 |
| `1.1-1.3` | The levels of terminal 1 |
| `1.1/2-4.1/2` | Clamp 2 of fuse or disconnect terminals 1 to 4; clamp 1 when nothing is said |
| `1, 2.1/2` | Clamp 1 of terminal 1 with clamp 2 of terminal 2 |

Positions with no level or clamp keep those the bar has. One range cannot run across both positions and levels: `2.1-3.2` is refused. Type `2-3, 3.1-3.2`, which also joins through a level that no page draws.

A bar that joins two potentials is made, and Checks says so ([Net joins two potentials](checks/nets.md#net-joins-two-potentials)). It also lists one that crosses a partition or names a position or level the strip lacks,
with the ways to put it right.

## Strip pages

Press **New page** and pick `Report: Terminal plan` or `Report: Terminal strips`; **Strip** picks one strip or all ([Generated pages](pages.md#generated-pages)).

- **Terminal plan** is a table: a line for each terminal, with the cable, core, wire and target at each side, and the jumper bars and bridges.
- **Terminal strips** is a picture of the strip as wired on the rail: the wires of clamp 1 upwards and of clamp 2 downwards, each with its number and target, the cables with their boxes, the jumper bars, the potentials and
  the accessories.

**To start a new sheet at a terminal,** right-click it in Terminals ▸ Strips and pick **Start a new sheet of the plan here**. **No new sheet of the plan here** takes it back.

In **Settings ▸ Terminals and connectors ▸ Strip pages**, for the project or one page:

| Setting | Does |
| --- | --- |
| **Terminal plan drawn as** | Table or picture |
| **Cable bar and box** | Each cable's bar and box, on to start with |
| **Core colour names** | Each core's colour, on to start with |
| **End devices beyond the targets** | A box with the far device's tag and place, off to start with |

What the signs on them mean is under [How to read a strip page](#how-to-read-a-strip-page).

## The exact rules

### Types

Feed-through, PE, two-level, three-level, L/N/PE, sensor, two-deck sensor, disconnect and fuse. A **bridged** two- or three-level type joins its levels inside: they are one net and need no jumper bar. A **two-deck sensor** has six levels:
`1.1S`, `1.1+`, `1.1-`, `1.2S`, `1.2+`, `1.2-`.

- A feed-through or PE block has a point on each side of its circle: top and left are clamp 1, bottom and right clamp 2. The four are one net.
- The PE level of an L/N/PE block is protective earth, as a PE block is; its L and N levels are not.
- Every built-in terminal has two clamps a level. A symbol of your own may have more (`.1.3`: level 1, clamp 3), listed on clamp 2's side as `clamp 3: L1-01`. A level with one clamp is an error in Checks: draw it with a symbol that has two.
- A project has its own copy of each type it uses. [A command](scripts.md#terminal-strips) changes that copy: its names, levels and
  bridges, its symbol, its rated current and voltage, and the wire sizes a clamp takes. Every terminal of the type follows, in this project only.
  It can also make a type of the project's own, which is in the lists beside the others. There is no window for it yet.
- The levels and bridges of a type are those of its symbol, so a type has to have a built-in symbol that fits them. A level that is drawn or
  bridged is never taken away.
- The wire sizes of a type count where its part says none: a wire that is too thin or too thick for the clamp is then in Checks.
- A bridge on a fuse or disconnect terminal is on the clamp its wire lands on, and the plan names it: `bridge 1 clamp 2`.

### Numbers and spares

- A number the strip already has is refused. The first wire of a line takes the number typed and the next ones count on.
- A spare keeps its number and type, also after a gap. A new one takes the lowest free number. A terminal placed with no number is the next spare of its type. When the offer is made smaller, the last spares go.
- A terminal keeps its rating, marker, own part, jumper bars and the accessory after it when its number changes. A new spare never joins a jumper bar.
- A strip with no function or location takes those where it is first placed.
- A line across a wire's end at a device is refused: cross the wire along its length.

### Where the texts stand

The strip's tag prints once for each row or column of its blocks: left of the first, or above it where the wires run level. A fuse strip's stands above the first fuse's rating. It keeps that place whatever is near;
Checks lists one that prints over a wire or past the frame. Move it by hand and it stays. Where the labels of the levels are hidden, short ticks above the circle show the level.

### Promote, demote and swap

- **Demote** takes the pairs named above and refuses others. A terminal with wires at its ends and at its sides is refused until they are at two opposite sides. A part of its own is not kept.
- With several picked, **Demote** makes those side by side levels of the terminal before the first, and **Promote** takes the same level off each.
- **Swap top and bottom** takes a jumper bar on fuse or disconnect terminals to the other clamp, so all its terminals are swapped together.
- Take a fuse terminal off its jumper bar before you promote it.

### How jumper bars are bought

Bars that meet on one level are one run. Runs are cut from bars of the bar size, 10 unless the strip or project says otherwise. A run longer than a bar is bought as whole bars of its own: 24 positions take 3 bars of 10. Shorter runs are cut from
what is left over first, then from new bars. A bar between the levels of one terminal is a piece one position long.

### How to read a strip page

**Terminal plan:** a line down the Cable column runs past every core of the cable, and one that goes on to a further sheet is named again (`-W01 (cont.)`). `o` is a jumper bar on the terminal, `:` one that passes it.

**Terminal strips:**

- PE is green and yellow, spares are dashed, and a fuse shows its break and rating.
- A jumper bar is a line with a dot on each terminal it joins. On a fuse or disconnect terminal the dot is above the break for clamp 1 and below it for clamp 2.
- The potential stands over the first of the terminals that carry it. `L1 + L3` is a net that joins two.
- A cable's box has its tag, part number and description, with an arrow to the devices at its far end. On A4 and Letter there is no room for the far end.
- A line that ends in a reference with no partner shows the reference's name, `NAME >`.
- A long strip runs on to further sheets and never splits a terminal: `-X01 <description> (2/5)`. A sheet takes as many as fit, 11 mm each.
- A missing value prints as `?`. A core has no wire number unless the project numbers them.

A page of one strip is named after it, and follows its tag, unless you name it yourself.

### More headings for a pasted list

In English: **Rating** (`4 A`), **Level labels** (`1=24V`, a line in the cell for each), **Numbering** (`pass_through` or `new_number`), **Jumper bars** (a number: the terminals with the same one are joined; `1.2` on level 2, `1.2/2` on its
clamp 2) and **Accessories** (`marker, end_plate`). A row is left out when its type or number does not read, or the number was in an earlier row.

## Limits

- The text of a marker is not printed.
- A terminal drawn as one symbol with every level on it cannot be demoted or promoted: draw it level by level.
- Checks also lists **Terminal drawn twice**, **Terminal level drawn twice** and **Position mixes terminal types** ([Checks: terminal strips](checks/terminals.md)).
- Typed commands are in [Commands and scripts](scripts.md#terminal-strips).
