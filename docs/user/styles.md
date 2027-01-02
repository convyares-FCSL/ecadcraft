# Styles, wire types and project defaults

How the texts on a page look, which of them are shown and where they stand; what a wire type says about a wire; and where a default comes from.

| To | Do this |
| --- | --- |
| Make a kind of text larger, bolder or another colour | [Text styles](#text-styles) |
| Hide a text, or show one | [Show and hide text](#show-and-hide-text) |
| Move a tag or a label | [Move a text](#move-a-text) |
| Bring tags level with each other | [Line tags up](#line-tags-up) |
| Set up a wire you buy | [Wire types](#wire-types) |
| Use your company's settings in every project | [Standards: a house style](#standards-a-house-style) |
| Know why a value is what it is | [Where a value comes from](#where-a-value-comes-from) |

## Text styles

**Settings ▸ Text and tags ▸ Texts** has the font of the project and a table with a row for each kind of text.

1. Find the kind of text. Where the rows do not all fit, the table has pages.
2. Change it: **Shown** (drawn or not, on every page), **Height** and **Bold**. **As it prints** shows it on white paper, with words of your project,
   as you type.
3. Leave the box. Every text of that kind follows. Esc puts the old value back.

- **Always** under **Shown** means that the text cannot be hidden. A user field has a row once it has a name.
- **The manufacturer, the location, the function and the user fields** print in the size of the Manufacturer Part No, so they have no box of their
  own.
- **A height** is 0.5 to 10 mm.
- **A font or a colour for one kind alone** is in **Text styles**, under **More** on the same tab.

The built-in heights match printed A3 drawings: judge a size on paper, not on the screen.

| Text | Built-in height | Weight |
| --- | --- | --- |
| Tag | 2.5 mm | bold |
| Tag on a panel layout or a PLC sheet | 2 mm | bold |
| Connection point label | 1.8 mm | regular |
| Terminal text (a terminal block's `1`, `1.PE`) | 1.2 mm | regular |
| Description, rating | 2 mm | regular |
| Manufacturer and Manufacturer Part No, location and function | 1.5 mm | regular |
| Reference name | 1.5 mm | regular |
| Reference (cross-references, contact tables, reference arrows, cable reference ends) | 1.5 mm | regular |
| Wire label | 1.5 mm | regular |
| Cable text (core labels, the cable's label box) | 1.5 mm | regular |
| Location label | 1.5 mm | regular |
| Title block caption / value / title / drawing number / page number / revision | 1.8 / 2.5 / 5 / 4 / 2.5 / 4 mm | bold (value regular) |
| Frame grid label | 2.5 mm | regular |
| Table text and header / table heading | 2 / 2.5 mm | regular (header bold) |
| Free text | 2 mm | regular |
| PLC channel text, PLC address | 1.5 mm | regular |

**The font** is **Barlow Semi Condensed** unless the project names another; it comes with ECAD. Texts are in its SemiBold face, so that small ones stay
readable, and those with **Bold** ticked in its Bold face, which is a little heavier and one or two percent wider: on screen, in print, in a PDF and in
a DXF. Another font is used the same way where it has those faces. **Text weight** in [Publish](publish.md) can print the SemiBold texts in the
Regular face; bold ones stay bold.

- **A font this computer does not have** is drawn in ECAD's own line font. The project keeps the name of its font.
- **A sign the font lacks** is written another way: an arrow as `>`, `cos φ` as `cos phi`. Text you typed on a page is left as you wrote it.

## The texts beside a symbol

Every symbol has its texts in the same place: on its left, their right edges in one line. Where its wires run level (a terminal turned, a coil across)
they stand above it, centred, so that no tag lies on its own wire. A symbol with wires both ways goes by the way it is placed. From the top down:

1. the tag, the largest;
2. the description;
3. for a contact, the place of its coil, in red;
4. the manufacturer and the Manufacturer Part No, on one line;
5. the location and the function, on one line, each only where it is not the page's or the box's ([Locations](locations.md#how-a-tag-shows-it));
6. the [user fields](properties.md#user-fields) you ask for, a line each. They are off from the start; **Prints** in Settings turns one on for the
   whole project.

A text with nothing to say leaves no gap.

- **A contact** of a device with a coil has the tag, the description and the place of the coil. The coil has everything, and so has a contact with no
  coil to point to, such as a push button's.
- **A terminal strip** has its texts once, beside the first block of a row. Where some of its terminals are another part than the strip's own, as the
  PE terminals usually are, the part number names them with their own: `T4; 5: T4-PE`. A row of those alone has just their number.
- **A symbol joined by the dotted line** to another of its device has its terminal labels alone; the leading symbol has the texts. It takes only what
  you turn on for it or for its device, not what a page or the project turns on.
- **ECAD never moves a text to find room,** never changes its side and never leaves a line out. Where one runs over something, move the symbol or the
  text, or make the description shorter. Checks lists it.
- **The places of coils and contacts** are red on the screen and in a Colour print, and black in a Black print.

**How far they stand off the symbol** is 1.5 mm from the start. Change it for the project in **Settings ▸ Text and tags**, or for one symbol at
**Offset from the symbol** in Symbol properties. The whole block moves away on the side where it stands. The terminal labels and the rating stay, and
so does a block you moved by hand.

## Show and hide text

The same ticks are in four places, from wide to narrow:

| For | Tick it in |
| --- | --- |
| The whole project | **Settings ▸ Text and tags** |
| One page | **Page properties ▸ Texts shown** |
| Every symbol of a device | **Device properties ▸ Texts shown** |
| One symbol | **Symbol properties ▸ Tag and labels** |

The nearest one wins: a symbol's own tick over the page's, the page's over the project's. Beside each stands where its value comes from; **Reset**
takes off what is set there. Under the tag choose **Tag** or **Full tag**, with the function and location in it.

- **On the page:** press **Hide** on a text's wheel, or type **Show or hide text** in the search, and click a text to hide it or a symbol to show its
  hidden texts. Choose **Device**, **Page** or **Project** first to act wider.
- **See what is hidden:** **Show hidden text** (View ▸ Display) draws it dimmed. It never prints.
- **Hiding loses nothing.** Reports, the wire list and the search still have it.
- **The location and the function** show by themselves only where they are not the page's or the box's. Tick one to show it always.
- **A terminal strip's tag** is drawn once for each row or column of its blocks on a page, beside the first, however far apart they are. Another
  device between them, or one wire running from block to block, starts a new one. A PLC device's tag is once for each run of its channels.
- **A terminal's number** is printed once: beside clamp 2, at its lower right, for a block with two clamps (fuse, disconnect, each level of a
  multi-level block), and beside the first side of a feed-through or PE block.
- **A PLC channel's number** can be hidden by itself; the pin numbers stay.

## Move a text

A text keeps its [place](#the-texts-beside-a-symbol) until you move it. Then it follows its symbol from there. Each way takes one step to undo.

- **Drag it:** select the text and drag its grip. Near one of the eight places round the symbol it snaps there; anywhere else it stays where you drop
  it.
- **Scoot**, on its wheel, slides it up or down, or left or right, in steps of 1 mm.
- **Move text**, beside **Scoot** or in the search: click the text, then where it goes. Hold **Shift** to put it exactly there, without the snap;
  **Justify** first gives its alignment, such as `LT`.
- **Symbol properties:** pick one of the eight places, or **Auto**, for the tag under **Tag and labels** and for a label under **Connection points**.
  **Position** on the text's wheel has them too.
- **Put it back:** **Reset**, beside **Scoot** and in **Move text**.

Good to know:

- A place goes with the symbol as it was drawn, so it turns and mirrors with it: a tag at the right of a contact is above it once the contact is
  turned a quarter to the left.
- A text reads upright, or upwards when it is turned a quarter; never upside down. A turned tag takes its description and part number with it.
- A label that would lie on a wire stands off it by itself, below the wire or at another corner. One you moved stays.
- The texts ECAD writes cannot be edited on the page. Free text is moved with **Move**.

### Line tags up

**Align** brings tags level with one of them. It is in Draw ▸ Home, on a tag's wheel (top left) and in the search.

1. Click the tag to line up with. From a tag's wheel it is that one.
2. Click the others, or draw a box round them: they show at their new places. A second click on one leaves it out.
3. Press **Enter**. Esc leaves them where they were.

- **Selected first?** Then it asks only which of them to line up with, and that click sets them.
- **A wire's number** slides along its own wire; numbers line up by the end that is lower or further left. One whose wire does not reach, or runs the
  other way, stays, and the message says how many.
- **A device's tag** goes straight up or down, or left or right. **Height**, **Side** and **Auto** at the prompt choose which; Auto takes the shorter
  way for each. **Side** lines up the end the first is written from: the right-hand one for a tag at the left of its symbol.
- **A box** takes wire numbers when the first is a wire's number, and devices' tags when it is a tag.
- Nothing else moves out of the way, so tags may overlap. An aligned tag counts as moved by hand.

## Wire types

A wire type is the wire on the reel, as its maker sells it: one insulation, in many sizes, each size in several colours. It does not say where it is
used; the [potential](wires.md#the-wire-a-potential-takes) says that. They are made and changed in **Wiring ▸ Wire types** ([The Wire types
table](wires.md#the-wire-types-table)).

**Panel wire** is the one built-in type. It has no figures: give it those of the wire you use, or make a type of your own. A new type starts empty;
**Copy** takes over all of the one picked.

### What a type says

| | |
| --- | --- |
| The wire | **Insulation** (PVC, XLPE, EPR, rubber, silicone, PTFE, LSZH), **manufacturer** and **supplier**, description, web addresses, **rated voltage**, **conductor material** and **class** |
| **Amps are for** | Continuous or peak. Peak amps are shown and never used: Checks says there are no continuous amps |
| **Rated at (°C)**, **Max conductor temperature (°C)** | With one left blank there is no rated current, and Checks names it |
| Its line | Colour (the wire's own, ink, or one you pick), continuous, dashed or dash-dot, and its weight |
| Its label | One for each net, one for each wire, none, or as the project; and above the wire or in it |
| How it is bought | **Allowance**: metres for each wire with no length typed. **Pack size**: the reels it is sold in. **Include in BOM**, which wins over the BOM's setup ([Reports](reports.md#how-it-is-bought)) |

A potential's own look comes before its wire type's, each part on its own.

**Each size** has, once for all colours, its amps, its resistance in Ω/km at 20 °C, outside diameter, weight and copper; the colours it is sold in,
each with its manufacturer part number and supplier part number; a datasheet of its own; and its ferrule.

- **`14 AWG` and `2.5` are two sizes,** each with figures of its own.
- **A size the type has no line for** has no figures and no part number.
- **The ferrule:** the BOM buys one for each end of every wire of the size ([Consumables](reports.md#consumables)). A size with none is asked for
  nothing. Type its part number under **Ferrule**, and the wire sizes it takes (`0.5-1`) under **Ferrule takes**.

### Which type a wire has

The one set on it, else its potential's, else none. Its colour and size go the same way, each on its own. Choosing a type never changes a potential.

- **For one wire:** select it on its page and pick **Wire type** in its Properties.
- **For the wires you draw next:** **Wire type** at the Wire tool's prompt, for that run of the tool.
- **A wire on no list:** pick **Custom** at the end of the list and type its size, colours, insulation, part and ratings, for that wire alone. What is
  left blank gives no result where it would be used, and no check asks for it. **Save as type** puts it on the list.

**Cable types** are in **Settings ▸ Wires and cables ▸ Cable types**. One can name a colour scheme for its cores: harmonised, numbered, DIN 47100 or ICEA K-2
([Cables](cables.md#cable-types)).

## Standards: a house style

A **standard** is a [library](library.md#libraries) that gives every project on it its settings, styles and symbols. A new project has **ISO**, which
is built in. The bottom bar shows which one a project has.

### Pick the standard

1. Open **Settings ▸ Standard**. The list beside **STANDARD** has every library of this computer that can be one. A grey one says what is missing when you
   rest on it: a library that it stands on, or values that it has to give. **Open a library** goes to [Library ▸ Libraries](library.md#libraries).
2. Pick one. A question shows what changes, with a place of your drawing now and after.
3. Press **Use it**. It is one step of undo.

What the library stands on comes with it, and the line under the list names them all. The project takes its own copy of the values, so it opens, prints and
is edited the same on a computer without the library. Symbols already drawn stay, and so does what was set in the project. Which groups of it
count is in [In this project](library.md#in-this-project).

### A standard of the project's own

- **Make a standard…** starts one in this project, on top of the picked one; **Rename** names it. It stays when you pick another standard.
- **Copy from project…** takes the standard of another project's file, which is only read.
- **Back to ISO**, with the name of the picked standard, takes it off.

When two [branches](history.md) changed the standard differently, the merge asks once which of the two to keep, and says what differs.

Each says what it will do before anything is written.

**A project keeps the look it was made with.** It has its own copy of what IEC and a standard say: tag letters, text heights, line weights, the
colours of conductors, which checks are on. A newer ECAD with other defaults changes nothing in a project you have.

## Style catalogues

Each table of styles is on the page of **Settings** its subject has, on a tab with its name, or under its name, where a click on the name opens it:

| Page | Tables |
| --- | --- |
| **Sheets** | **Page types**; the frame styles are [pictures](pages.md#frames) |
| **Text and tags** | **Text styles** under **More** of **Texts**, **Location box styles** under **More** of **How tags are written** |
| **Wires and cables** | **Cable types** and **Gland types**, a tab each |
| **Terminals and connectors** | **Connector types**, a tab (saved from the [connector builder](connectors.md#a-type-of-your-own); renamed and deleted here, changed by saving again) |
| **PLC** | **PLC part types**, a tab |
| **Panel and power** | A tab each: **Rating tables**, **Heat an enclosure loses** (the W/m²K entries [Power](power.md) uses for an enclosure; empty until you add one: type its name, then **New heat-transfer entry**, then its W/m²K and source) |
| **Lists and release** | **Part types of your own**, a tab |

[Wire types](wires.md#the-wire-types-table) are in **Wiring ▸ Wire types**.

- **Change one:** select it, and change a field at **Project** or **Standard**. A line says what the change touches. It counts when you leave the box;
  Esc puts the old value back, and **Reset** takes off what is set at that level.
- **Used by** names what uses it.
- **New style from this** makes a copy of your own, which can be renamed and deleted. **Delete…** asks for another in its place when the style is in
  use, a wire type also when a potential takes it. The accessories of a part type keep its name instead.
- **Promote to standard** moves a style of the project into the standard.

A device can have a text style of its own for each kind of text, a location box its box style and a page its frame, in their
[Properties](properties.md). One that names a style that is gone is drawn as if it had none, and Checks lists it.

## Where a value comes from

Every default, such as a text height or a wire's type, is looked up in this order, and the nearest one that is set wins:

**Standard → Project → Page → Object** (a device, a symbol or a wire). The standard is itself one or more libraries: the base, then ISO, then a company's.

- A value you chose stays, even when it is the same as the standard's. A project that chose none follows its standard.
- Not everything can be set at every level: a text height has none for a page, for example.

**Settings ▸ Standard** lists every setting with its value and where it comes from. Search or group it, or show only **Overridden** rows. Select one
to see it level by level, each library by its name, with the one **In use** marked. The list is read only: a double-click, or **Set it in …** at the right, opens the place
where it is set.

## Project defaults on the pages of Settings

Every default is on one page of Settings, beside the project's own values of the same subject ([Projects](projects.md#the-pages-of-settings)).

- Turning off **Leading - on tags** rewrites every device and cable tag, in one step of undo.
- **As typed**, for the case of tags, keeps the letters of tags typed from then on; the tags there are stay as they are.

### What a printed page looks like

The sizes ECAD prints with can be changed for one project, or for the company in its standard. Leave them alone and every page prints as it always
has.

| Page of Settings | What you set |
| --- | --- |
| **Sheets ▸ Frames** and **Sheets ▸ Cover**, under **Sizes** | The built-in title block's rows and columns, its Rev box and how many revisions it lists; the cover's lines, symbols, logo and text sizes |
| **Sheets ▸ Frames**, under **Sizes**: **Line weights of computed pages** | Five weights: see [below](#the-five-line-weights) |
| **Sheets ▸ Frames**, under **Sizes**: **Line weight of symbols** | The lines of every symbol on a drawing, 0.25 mm built in. Wires, clouds and lines drawn by hand stay as they are |
| **Sheets ▸ Contact tables**, under **Sizes** | The height of a row, and the room between power and auxiliary contacts |
| **Lists and release ▸ Reports** | The rows, heading and line weight of report tables; under **Sizes**, the boxes of the network page and the room between them |
| **Lists and release ▸ Revisions**, under **Sizes** | How large the arcs of a cloud are, for the clouds **Cloud what changed** draws from then on |
| **Lists and release ▸ Printing**, under **Sizes** | The height of the watermark, as a share of the page's shorter side |
| **Panel and power ▸ Panel layout**, under **Sizes** | The room between views, the room round a rail shown by itself, and the distance between the hatch lines of trunking |
| **PLC ▸ Slots**, under **Sizes** | A slot's tile on the PLC nodes page and in a node's overview, and the room between tiles |
| **PLC ▸ Channels**, under **Sizes** | On the I/O test sheet, the height of a line to sign on and the least height of a channel's row, in rows of text |
| **Terminals and connectors ▸ Strip pages**, under **Sizes** | A strip page's column width, body, leads and margins, the space between jumper bars and between cable bars, the box of a cable and of an end device, and the room for the text at a lead |
| **Wires and cables ▸ Wires**, under **More** | The line weight of a whole cable and of a busbar, and the diameter of a junction's dot |

- The built-in title block keeps its height: its bottom row takes what the two above it leave. A copy of it follows these sizes too; a block you
  start empty is drawn as you made it.
- The order of the cover's blocks and the side of its logo are set in **Sheets ▸ Cover** ([The cover](pages.md#the-cover)).
- The cover's sizes are for A3 and follow the sheet. A legend with too many symbols for the page draws them smaller, and says how many more there are.
- Taller table rows put fewer on a sheet, so a report may take more sheets. Look at the numbers of the pages after it.
- A length is in the project's unit; type another with it (`0.5 in`, `12.5 mm`). Line weights are always in millimetres. A size outside its range is
  refused, and the range is said.
- With more room between views, a panel layout may need a smaller scale. **Checks** says when one no longer fits its page.

#### The five line weights

| Weight | Built in | Drawn in it |
| --- | --- | --- |
| **Fine** | 0.13 mm | Rails, trunking, dimensions and hatching of a panel layout; hidden and thin lines of a background drawing; rules in test results |
| **Thin** | 0.25 mm | Terminal strip drawings, the views of a layout, the triangle of a revision cloud, symbols in the cover's legend, frames in test results |
| **Medium** | 0.35 mm | Devices of a layout, visible lines of a background drawing |
| **Thick** | 0.5 mm | The lines of a graph in test results |
| **Heavy** | 0.7 mm | The bridge inside a terminal, a failed result |

## Limits

- A device's own text style changes the height, weight and colour of its texts, not the font.
- The only built-in standard is IEC.
- What can be typed is in [Commands and scripts](scripts.md#styles-and-texts).
