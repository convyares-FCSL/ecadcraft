# Library

The symbols you place come from the library: the built-in IEC symbols, and the project's own
symbols that you draw in the symbol builder. A symbol is embedded in the project when it is
placed, so a project never depends on a library file.

## The Library workspace

**Library** in the workspace switcher (Ctrl+9) opens the browser.

- **Tabs** in the ribbon: **Symbols**, **Parts**, **Title blocks** and **Images**. Title blocks are described in
  [Pages](pages.md), images in [Images](images.md).
- **The ribbon** holds the commands: **Symbol** (a new one), **Edit** and **Place** for the picked symbol,
  **Symbol from drawing** (drawn lines on a page become a device with that drawing), **Find symbol**.
- **Search**, at the left of the filter row: "Find a symbol by name, tag letter or pin". A group's word finds the group:
  `protection`, `sensors`, `connectors`, `plc`. The project's own symbols are found by the same things.
- **Source**, beside the search, shows All, the Built-in symbols or the Project's own.
- **The category tree** at the left, with the sources and their counts at its foot (**IEC
  built-in**, read-only, and **This project**). A category counts and shows the project's symbols of that kind with the built-in
  ones, the project's first; **This project** shows all the project's own. Hover a tile for its connection points and text slots.
- **Groups:** the tiles stand under a heading for each category. A click on a heading folds or opens it, and what you fold stays
  folded the next time, in every project. What a search finds, and the one category picked at the left, are always open.
- **Right-click** a symbol for the same menu as in [the Symbol library panel](#the-symbol-library-panel), and a heading for
  **New symbol** in that group, **Fold all** and **Open all**.
- **Properties** on the right opens on the picked symbol and shows it: its picture, its name, what it is and where it comes
  from, then **Symbol** (category, tag letter, key, where it connects, its text slots) and **Used in this
  project**: the pages of a reference arrow or a cable's mark, and for any other where to find its devices. The picture names each text
  slot where there is room for the name. A draft shows **Resume** and **Discard** there. **Show in Library**, on a right-click in the Symbol library
  panel, opens Library on that symbol.

**Parts** lists the parts this project uses, read from its devices and enclosures: manufacturer, part
number, description, how many use it, its size and which tags use it. It is not a
catalogue: a part is typed on its device, in Properties under Parts (BOM), and nothing is made or changed here.
A device with no manufacturer part number is not listed; the panel's head counts them.

## The Symbol library panel

The **Symbol library** panel, on the left of a page, is the quick way to a symbol. **Device** opens it to choose from ([Devices](devices.md#place-a-device)); the symbol being placed is outlined in it.

- **Groups:** Contacts, Coils and actuators, Protection, Power supplies, Sensors, Signals and lamps, Terminals, Connectors,
  References, PLC and Other. A click on a heading unfolds or folds it, and any number can be open. The number at the right is how
  many symbols the group has, the same as in Library. The project's own symbols come first in their group: the one you gave the
  symbol, or that of the built-in symbol it was copied from; without either it is under Other.
- **Find a symbol** searches by name, key, search word, group or tag letter. What it finds stands under **This project** first,
  then **Built-in**. Enter starts placing the first symbol shown.
- **The two icons** beside the search show or hide the built-in symbols (the book) and this project's (the folder).
- **Connector**, first among the connectors, starts the [connector builder](connectors.md): a connector of any type, with its halves and
  pins. It is no symbol, so it is not counted.
- **A tile** shows the symbol and its name on up to two lines; rest the pointer on it for the whole name and where it comes from. A click, or Enter on
  the tile with the keyboard, starts placing it. The tiles keep their size: make the panel wider for more in a row.
- **Tab** reaches the search, the icons, the headings and the tiles; the arrows move between them.

**Right-click** a symbol for:

| Item | What it does |
| --- | --- |
| **Place** | Starts placing it, as a click does |
| **Add to Favourites**, **Remove from Favourites** | Favourites stand at the top of the list. They are yours, on this computer, in every project; one of a project's own symbols shows where the project has it |
| **Edit in the symbol builder** | Opens it to edit. A built-in symbol is the same in every project, so this is greyed on one: copy it and edit the copy |
| **New symbol from this…** | Opens the symbol builder on a new symbol that starts as this one. Give it a key and save |
| **Copy to this project** | Makes a built-in symbol one of the project's own at once, named "… (copy)", with a free key such as `coil-2` |
| **Show in Library** | Opens Library on it, in its group. In Library itself it is not listed |
| **Delete** | Deletes one of the project's own symbols, with its earlier versions. One that is used stays, and ECAD names the devices and arrows that use it, with their pages. **Undo** brings a deleted symbol back |

**Right-click** a heading for **New symbol**, which opens the symbol builder on an empty symbol of that group, **Fold all** and
**Open all**.

Some built-in symbols cannot be copied: most terminals, whose connection points are off the grid a project's symbol keeps to, a
channel's terminal, the reference arrows and a cable's marks. ECAD says why and changes nothing.

## Built-in symbols

The built-in set covers a control panel without hand-drawn boxes: coils and contacts (NO, NC,
change-over, 1- to 4-pole power contacts), a main isolator (switch-disconnector, 3-pole), MCBs (1-, 2- and
3-pole), motor circuit breakers and overload relays, RCBOs and RCDs, fuses, a fuse terminal and fuse
banks, power supplies, push buttons and switches (proximity, float, roller, interlock), lamps,
motors (3-phase, single-phase and DC), a transformer, solenoid valves, a thermocouple and a heater, SSRs, terminal blocks,
connector halves (plain, D-sub, M12) and RJ45 and USB bulkheads, PLC slot bodies and channels, and
the reference arrow. What controls a machine is [below](#emergency-stops-safety-relays-drives-and-earth). The **Built-in** filter shows how many there are.

Symbols are drawn at the size they print on A3, matched to printed reference schematics. A contact, coil, lamp or
push button is 10 mm from connection point to connection point, with poles 5 mm apart. A breaker (MCB, motor
circuit breaker) is 15 mm, an RCBO or RCD 20 mm, a motor Ø 12 mm and a terminal Ø 2 mm. Every connection point
sits on the 5 mm grid. Symbols with as many poles have them at the same places, so a breaker, a contactor, an
overload relay and a motor placed one below the other at the same x are joined by straight wires. PLC slots and channels and connectors keep their 20 mm and 5 mm pitches.

Each symbol brings its own tag prefix (a coil `K`, a fuse bank `F`). Change one in **Settings ▸
Tags and numbering** or with `tagsettings` ([Devices](devices.md#tag-settings)).

`symbols {"query":"-Q"}` in the command window lists the symbols and devices a search finds. Search knows the
everyday words too: "isolator" or "main switch" finds the switch-disconnector, "motor breaker" or "MPCB" the motor
circuit breaker, "overload" the overload relay. When nothing has the words as you typed them, each word is looked for by itself, in any
order: "normally open contact" finds the NO contact. The search words are English in every language.

A motor circuit breaker's or overload relay's auxiliary contacts are NO and NC contacts placed with the same tag
(`-Q12`): each shows where the breaker is drawn, and the breaker's contact table lists them. The breaker is rated by
its current setting range (`2.5–4 A, 50 kA`), and takes a rated current, trip class, breaking capacity, poles and rated voltage too
(`4 A, 2.5–4 A, class 10, 50 kA, 3P, 690 V AC`); the overload relay by its range and trip class
(`2.5–4 A, class 10`).

## Emergency stops, safety relays, drives and earth

| Symbol | Key | What to know |
| --- | --- | --- |
| Emergency stop, 2 NC | `estop2` | Stays in until it is turned. Also with 1 NC (`estop1`) and with 2 NC and an NO for a PLC (`estop3`) |
| Selector, 3 positions | `sel3` | 1-0-2: one contact is closed in 1, the other in 2, none in 0 |
| Safety relay, 3 NO + 1 NC | `safetyrelay` | Test pulses out at S11 and S21, inputs back at S12 and S22, reset at S34, signal out at Y32. Its contacts are 15 mm apart, so that a coil and its tag stand under each. `safetyhead` is the relay without its contacts: place NO and NC contacts with its tag |
| Drive | `drive3`, `drive1` | Fed by three phases or by one. `drivectl` has its control terminals: place it with the drive's tag, on another page if you like |
| Power supply | `psuok1`, `psuok3` | Two + and two -, and a contact that closes while the output is there (DC OK). For one phase and for three; `psu3` is the plain one for three |
| Earth | `earth`, `earthpe` | Where a wire ends at earth, without and with the ring |
| Earth bar | `earthbar5`, `earthbar10`, `earthbar20` | One device with 5, 10 or 20 screws, joined to each other |
| Black box | `blackbox` | For what has no symbol yet. **Edit symbol** changes its terminals |

**The emergency stop over its relay.** With 24 V at the top of the page and 0 V at the bottom, the emergency stop stands over the safety relay. Its
11 and 21 are at the top. Select it and press **Mirror Y** in Draw ▸ Modify to turn it over: 11 and 21 are then at the bottom, straight over
the test pulses S11 and S21. Or place it with `"rotation":180,"mirror":true`.

The reset is one terminal: 24 V at S34 through a button, or an output of a PLC. A relay whose reset has two terminals is a symbol of
your own. In the simulation the 24V terminal of `drivectl` gives nothing: feed EN and the safe stop from the drawing's 24 V.

## Place a symbol

- From the page: **Device** and the Symbol library panel ([Devices](devices.md#place-a-device)).
- From the Library: select a tile and click **Place** in the ribbon; then click on the page.
- From search: Ctrl+Space and a symbol's name.
- Typed: `place {"symbol":"<key>","at":[x,y]}`. A project symbol's key places its newest version.

## Draw a new symbol

1. **Library ▸ Symbol** (in the ribbon's New group). The builder opens on an empty sheet with a grid. The right panel's
   **Before it can be placed** list shows what is missing.
2. **Draw** (D): Line, Polyline, Rectangle, Circle, Arc, the tools of a page: they ask the same at the foot of the
   sheet, and a click on an option there, or its letter, answers. **Line** takes two clicks for one line;
   **Polyline** goes on until Enter. **Text** (T) adds fixed text such as a
   heading.
3. **Connection point** (C): click where a wire lands, usually a lead's end. A point goes on the
   5 mm grid; a click off it is refused at the cursor. Type a label (`L+`, `PE`) or press Enter
   for none. The label stands where a page writes it beside the symbol. In Details, each point's row also says how many wires it takes (two unless you change it) and
   whether it is the + or the - of a DC device, and, for a power supply, a transformer or a protective device, whether it is on the supply
   side or is an output: every copy you place starts with that side (left as **not set**, the point's marking says it,
   as for the built-in symbols). For a breaker or fuse whose points say neither, the builder asks which are its poles and
   offers the usual pairs as two buttons, one each way round. Switch **Has polarity** on when a device of the symbol works one way round
   only ([Which points are + and -](wires.md#which-points-are--and--)).
4. **Text slot** (S): where a device text goes on each placed copy (tag, description, rating,
   manufacturer part number, manufacturer, function, location…). A [reference arrow's symbol](references.md#the-arrows-symbol)
   has its own three: number, place and description. With a slot selected, **R** turns it 90° and **H**
   and **V** step its alignment.
5. **Origin** (O): the point the cursor holds when placing.
6. In Details, give a name, a key (`psu1`) and a tag prefix (`G`). Under the prefix, say what its letter
   stands for (`Power supplies`): the words are the project's, for every device with that letter, and are saved with the symbol. When every row is done,
   **Save to project** writes it. The tile shows under **This project**, and **Place** places it.

The builder's strip has **Select** (V) and the tools above, with Snap, Grid and Ortho at its foot;
the builder always snaps to its grid. Ctrl+Z and Ctrl+Y undo and redo inside the draft.

**Select** picks, and with Shift adds or takes away; a drag over nothing selects by a window, to the left also what it
only touches. What is selected is dragged, moved with the arrow keys, turned (**R**), mirrored (**X**), duplicated (Ctrl+D)
or deleted, and a single shape is stretched by its grips.

**Modify** (M; again for the next tool, or point at the button for the list) changes what is drawn, as on a page and in the
[title block editor](pages.md#title-blocks). With something selected a tool works on that and ends; with nothing selected, click what it is for,
and the tool stays on:

- **Move** and **Copy**: click what to move, then where it goes. **Copy** goes on until Enter.
- **Rotate**, **Mirror X** and **Mirror Y**: a quarter turn, or the sides change places. **Mirror in a line** asks for the line.
- **Trim** and **Extend**: click the part to take off, or near the end to bring on to the next line. The part is shown first.
- **Align in a row** and **Align in a column**: the one on the left, or the upper one, stays, and the others line up with it. A
  connection point stays on the 5 mm grid.
- **Array**: rows and columns, or round a point: it asks how many and how far apart. Copied points take the next numbers.
- **Match properties**: click a text, then the text that takes its height.
- **Fillet** and **Chamfer**: click the two sides of a corner, then type the radius, or how far back to cut.

**Drafts.** The builder keeps the draft while you work, also when you leave the Library or the
program stops. Drafts show in the browser under **Drafts**, with **Resume** and **Discard**. Save
is the only write to the project.

## Make a symbol from the page

Select plain lines and texts on a page (for example a box with leads and a text `-LS1`) and choose
**Make symbol** (the right slot of the wheel for several objects). The builder shows them on the
grid: free line ends are offered as connection points and tag-like text as the tag slot. Offers
are drawn dashed; nothing is applied until you accept them in Details.

**Accept all and save to project** replaces the drawing on the page with a device of the new
symbol; untick **Replace the drawing on page N with this symbol** to keep the lines.

A device drawn from plain lines ([Devices](devices.md#make-a-device-from-a-drawing)) has **Make
symbol** on its device wheel: saving keeps the device, its connection points and its wires.

## Edit a symbol

Right-click a placed copy ▸ **Edit symbol** (the device wheel's top-left slot), or **Edit symbol**
in the Library. Editing a built-in makes a project copy that remembers its source, and what it is: a CPU redrawn is
still a CPU, so placing it makes a [node](plc.md#nodes-and-slots). Points joined inside the built-in stay joined, so a terminal
redrawn with a third clamp is still one piece of metal. A symbol drawn on an empty sheet is a general device.

Saving an edit of a symbol with placed copies opens **Before saving** under the canvas: one row per
placed copy, by page and then by tag, and what changes there. A copy where the change would lose a connection (a wired point
removed) is a **clash**: its row is red, names the wire, and is unticked. Choose which copies to
update and **Save**: the new version and the updates are one undo step.

A copy left on the older version shows **update available** in Symbol properties, with **Update** and
**Compare**. An update keeps every device, connection point and wire ID; a wire end on a moved
point follows it. A connection point label or a number of wires that was the old default takes the new one; one set
by hand on the device stays. Which points are + and - is always the symbol's.

## Updating built-in symbols

A project keeps its own copy of every built-in symbol it uses, so a drawing does not change when a newer ECAD draws a
built-in differently. When the project's copy is older than the library's, the Symbol library shows **Update from
library (n)** under its filters, with how many built-in symbols are older, and the Checks list has a
**Built-in symbols older than the library** note with the same button (Ctrl+Space: **Update built-in symbols from
library**).

The update moves every copy of those symbols to the library's version in one step; undo puts the older drawing back.
Each copy keeps its place, its texts and its connection points, matched by key, so wires stay on. A symbol whose new
version no longer has a point a copy uses is refused, naming the copy, as editing a project symbol is. Project symbols,
and built-ins you edited into project symbols, are not touched: update those with **Update** in Symbol properties.

## Typed forms

| Command | Does |
| --- | --- |
| `symbolnew {name, key, graphics, points, slots?, defaults?}` | Saves version 1 of a project symbol |
| `symboledit {definition, …, update: all \| selected \| none \| new, copies?}` | A new version, and the chosen placed copies updated |
| `symbolimpact {definition, …}` | Read only: every placed copy, what changes and whether it clashes |
| `symbolupdate {copies \| lineage, to?}` | Brings copies to the newest (or `to`) version; refused while one clashes |
| `symboldelete {lineage}` | Deletes a project symbol with all its versions; refused, naming what uses it, while it is used |
| `starterupdate {preview?, keys?}` | Lists the built-in symbols older than the library's (key, both content hashes, copies) and, without `preview`, updates them in one step; `keys` limits it to those built-ins |
| `makesymbol {handles? \| component, name, key, …, replace?}` | A symbol from plain lines, arcs and texts, or from a drawn device |

Each of `points` is `{key, label?, at, wires?, polarity?, role?}`; `wires` is how many wires it takes, two when left out,
`polarity` is `plus` or `minus` on a DC device's point, and `role` is `supply` or `output`, the side of its device it is on.

A symbol's `defaults` are `prefix`, `description`, `rating`, `join` (`device` or `part`), `aliases`, `has_polarity` (`yes` or `no`) and `family`: its type,
one of `contacts`, `actuators`, `protection`, `supplies`, `sensors`, `signals`, `terminals`, `connectors`, `references`, `plc` or `other`; another word is
refused and the reply lists these. A copy of a built-in (`symbolnew` with `from`) takes the built-in's type unless it is
given one. A symbol is listed under its own type. One with no type is listed with the built-in it was copied from, else under Other.

## Limits

- No shared library files: a symbol lives in the project that
  made it.
- There is no parts catalogue: Parts only lists what the project uses.
