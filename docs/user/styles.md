# Styles, wire types and project defaults

How ECAD decides the size, weight and colour of every text it draws, which texts are shown, how a
wire gets its colour and size, and where each default comes from. Words are as in the
[glossary](../reference/glossary.md).

## Where a value comes from

Every default (a tag prefix, a text height, whether a tag is shown, a wire's type…) is looked up
along one chain, and the nearest level that holds a value wins:

**Built-in → Standard → Project → Page → Object** (an object is a device, a symbol or a wire).

- **Built-in** values are ECAD's own data, the same on every machine. No company file is read from
  the computer, so a project reads the same everywhere.
- A project that chose a value keeps it, even when it equals today's built-in. A project that chose
  none follows the built-in.
- Not every default allows every level: text heights have no page level, for example. A level the
  default does not allow is refused, and the refusal names the levels it does allow.

To see the chain: open **Settings ▸ Standard** (**File ▸ Settings**, or click the
standard's name in the bottom bar). The list shows each setting, its value, a badge
for where the value comes from (Built-in, Standard, Project, Page, Object, Symbol) and its key.
Search, group, or show only **Overridden** rows. Select a row to see its chain with the level
**In use** marked. The list is read only: a double-click, Enter or **Set it in …** at the right opens the place
where the default is set.

Typed: `defaults {}` lists every default, its value and where it comes from
(`defaults {"group":"Text"}` for one group); `setdefault {"key":"symbol.coil.prefix","value":"Q"}`
sets a project value; add `"level":"page"` or `"level":"object"` with the page, symbol or device;
`{"key":…,"reset":true}` removes it. `restoredefaults {"keys":["tags.padding"],"settings":["checks"]}`
takes the project's own values off many at once, as **Restore this page's defaults** does, and answers
each value as it was and as it is.

## Standards: a house style

A project uses at most one **standard**: a named copy of a house style that holds values for any
default at the Standard level, and its own styles. Without one it uses **IEC (built in)**.

In **Settings ▸ Standard** the header names the standard and offers **Make a standard…**,
**Rename**, **Copy from project…** (reads another `.ecadproj` file, which is not changed) and
**Back to IEC**. Each says what it will do before anything is written. The bottom bar shows
`Standard: <name>`.

Typed: `standard {}` (read), `standard {"new":"House"}`, `standard {"from":"<other .ecadproj>"}`,
`standard {"remove":true}` (back to IEC, one undoable step).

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

Select a style to see each field's chain (Built-in → Standard → Project), change it at **Project**
or **Standard** level, and **Reset** a level. While you type, a line says what the change
touches; it is saved when you leave the box, and Esc puts the old value back. **Used by** names what
uses the style.
**New style from this** makes your own copy; your own styles can be renamed and deleted
(**Delete…** asks for a replacement when the style is in use, a wire type also when a potential takes it; the accessories of a part type keep its name instead); **Promote to standard** moves a
project style into the standard.

An object may choose its own style: a device a text style per kind, a location box its box style, a
page its frame style. Its properties show the choice (see
[properties.md](properties.md)). A choice that names a style that no longer exists is drawn with
the next level's style and listed in Checks.

Typed: `styles {"catalogue":"text"}`,
`setstyle {"catalogue":"text","id":"tag","fields":{"colour":"RD","height":3}}`,
`setstyle {"catalogue":"text","new":true,"name":"Tag large","copy_of":"tag","fields":{"height":5}}`,
`deletestyle {"catalogue":"text","name":"Tag large","replace_with":"tag"}`,
`promote {"catalogue":"text","name":"Tag large"}`.

## Text styles

Every text ECAD draws (tags, connection point labels, references, wire labels, title block fields,
table text, PLC texts…) takes its **font**, **cap height**, **weight** and **colour** from the text
style of its kind. Change a style and every text of that kind follows.

| Text | Built-in cap height | Weight |
| --- | --- | --- |
| Tag | 2.5 mm | bold |
| Tag on a panel layout or a PLC sheet (`panel_tag`) | 2 mm | bold |
| Connection point label | 1.8 mm | regular |
| Terminal text (a terminal block's `1`, `1.PE`) | 1.2 mm | regular |
| Description, rating | 2 mm | regular |
| Manufacturer and Manufacturer Part No, location and function | 1.5 mm | regular |
| Reference name | 1.5 mm | regular |
| Reference (cross-references, contact tables, reference arrows, cable reference ends) | 1.5 mm | regular |
| Wire label | 1.5 mm | regular |
| Cable text (core labels, the cable's label box) | 1.5 mm | regular |
| Location label | 1.5 mm | regular |
| Title block caption / value / title / page number / revision | 1.5 / 2.5 / 2.5 / 2.5 / 2.5 mm | regular (title bold) |
| Frame grid label | 2.5 mm | regular |
| Table text and header / table heading | 2 / 2.5 mm | regular (header bold) |
| Free text | 2 mm | regular |
| PLC channel text, PLC address | 1.5 mm | regular |

The built-in heights match printed A3 reference schematics: sizes are judged on paper, not on screen. Terminal
text is shown with the connection point labels (one show rule for both).

The project font is **Barlow Semi Condensed** unless the project names another. Sheet text is drawn in the
font's **SemiBold** face where it has one, on screen and in print, so small text stays readable; bold text uses
the font's Bold face, else that SemiBold. Publish's **Text weight** can print and export in the regular face
instead ([Publish](publish.md)). A font the
computer does not have falls back to ECAD's stroke font, where bold is drawn as a heavier line; the
project's stored font name is kept. A sign ECAD writes that the font lacks is drawn, on screen and on paper, with signs it
has: an arrow as `>`, `cos φ` as `cos phi`. Text you draw on a page yourself is left as you wrote it.

**Settings ▸ Text and tags ▸ Texts** has the font of the project, typed or picked from the list, and under it a table with a
row for each kind of text:

- **Shown** says whether it is drawn, for every page: the texts beside a symbol, the tags of strip terminals and PLC channels, the
  wire labels. **Always** stands where a text cannot be hidden. A user field has a row once it has a name.
- **Height** and **Bold** are its size and weight. The manufacturer, the location, the function and the user fields print in the size of
  the Manufacturer Part No, so they say it and have no box.
- **As it prints** is the text itself, drawn as a page draws it, on white paper, with words of your project. It changes as you type.

Where the rows do not all fit, the table has pages.

Each change is saved as you leave it, one step to undo; Esc in a box puts the old value
back. A height outside 0.5–10 mm says `A text height is 0.5 to 10 mm.` and is not written. A font for one kind alone, and its colour,
are in **Text styles**, under **More** on the same tab.

Typed: `textstyle {}` (the font, what draws it, every kind),
`textstyle {"kind":"tag","height":3,"weight":"regular"}`, `textstyle {"font":"Arial"}`,
`textstyle {"kind":"wire_label","height":2}` (the height of every
wire label), `textstyle {"kind":"wire_label","height":null}` (back to "not chosen").
`projectprops`, `pageprops` and `setprop` refuse `text.` keys: text goes through `textstyle`,
`showtext` and `setdefault`.

## The texts beside a symbol

Every symbol has its texts in the same places, on its left with their right edges in one line, from the top down. Where its
wires run level (a terminal turned, a coil across) they stand above it and its terminal labels instead, centred, so that no tag
lies on its own wire. One with wires both ways goes by the way it is placed. The lines:

1. the tag, the largest;
2. the description;
3. for a contact, the place of its coil, in red;
4. the manufacturer and the Manufacturer Part No, on one line;
5. the location and the function, on one line, each only where it is not the page's or the box's
   ([locations](locations.md#how-a-tag-shows-it));
6. its [user fields](properties.md#user-fields) you ask for, each on a line of its own in the smallest size. They are off
   from the start, and **Prints** in Settings puts one on for the whole project.

A text with nothing to say, such as an empty user field, prints nothing and leaves no gap.

**How far they stand off** the symbol is one length, 1.5 mm from the start, in the project's unit. Set it for the project in
**Settings ▸ Text and tags**, or for one symbol under **Tag and labels** in Symbol properties (**Offset from the
symbol**). It moves the whole block away on the side where it stands: left, right, above or below. The terminal labels and the
rating stay, and so does a block you put somewhere by hand.

- A **contact** of a device with a coil prints the tag, the description and the place of the coil. A contact with no coil to
  point to, as a push button's, prints everything, and so does the coil.
- A symbol joined to another of its device by the **dotted line** prints its terminal labels alone; the leading symbol has the
  texts.
- These are start values. What you turn on or off for a symbol, a page or the project holds for a contact too. A symbol on the dotted line
  takes only what you turn on for it, or for its device: a page or the project leaves it with its terminal labels.
- ECAD never moves a text to find room, never changes its side and never leaves a line out. Where one runs over
  something, move the symbol or the text, or make the description shorter; Checks lists it. A text you moved stays where
  you put it.
- The places of coils and contacts are red on the screen and in a Colour print, and black in a Black print.

| Typed with `setdefault` | Values | |
| --- | --- | --- |
| `text.tag.show`, `text.description.show`, `text.reference.show`, `text.manufacturer_part_no.show`, `text.manufacturer.show` | `yes`, `no` | the tag, the description, the place of the coil, the Manufacturer Part No, the manufacturer |
| `text.device_location.show`, `text.function.show` | `differs`, `yes`, `no` | the location, the function |
| `text.place.side` | `under`, `across` | the place of the coil: under the description, or on the symbol's other side |
| `text.tag.form` | `tag`, `full` | the tag alone, or the full tag with the function and location in it |
| `text.user_1.show` to `text.user_5.show` | `yes`, `no` | the user fields of the device, connector or PLC slot |
| `text.offset` | a length, 0 to 50 mm | how far the block stands off its symbol, for the project or one symbol |
| `text.line_pitch` | a number | from one line to the next, in heights of the text |

## Show and hide text

Every text beside a symbol, and the wire number behind a reference arrow, can be shown or hidden on one symbol, one device, one page or
the whole project. All but the user fields are shown from the start, by the rules above. A PLC cell's channel number is a kind of its own
(`channel_number`): hiding it leaves the cell's pin numbers. A terminal strip's tag is drawn once per run, beside the first block of each row or column
of its blocks on a page, however far apart they are (another device's symbol between them, or one wire running from
block to block, starts a new run);
a PLC device's once per run of its channels (at most `text.run.gap` apart). A terminal block prints its
position number once: a block with two clamps (fuse, disconnect, each level of a multi-level block) beside clamp
2, at its lower right; a feed-through or PE block beside its first side.

- **Show or hide text** (type it in the search, or use **Hide**, the bottom left slot of a
  text's wheel): click a tag or label to hide it; click a symbol to show its hidden texts. At the
  prompt choose **Device**, **Page** or **Project** first to act wider. Hiding keeps the data: only
  the drawing changes.
- **Show hidden text** (View ▸ Display, on or off): draws hidden texts dimmed. It records nothing and never prints.
- The same ticks are in three places: **Symbol properties ▸ Tag and labels** for the one symbol, **Page properties ▸ Texts
  shown** for every symbol of the page, and **Settings ▸ Text and tags** for the project. **Device properties ▸
  Texts shown** has them for every symbol of the device. Beside each stands where its value comes from (Built-in, Standard, Project,
  Page, Object, Symbol); click that to open it in Settings, or **Reset** to take off what is set here.
- Under the tag choose **Tag** or **Full tag** (with the function and location in it).
- A user field has the name your project gave it. On a symbol, on a page and in Settings it is there once it has a name.
- The location and the function show by themselves only where they are not the page's or the box's. Tick one to show it always.

Typed: `showtext {"kind":"tag","show":"no"}` (the project; add `"page"`, `"device"`,
`"representation"` or `"wire"` with an ID for narrower), `"show":"first"` (once per run, tags
only), `"show":null` (inherit). The kinds beside a symbol are `tag`, `description`, `reference`, `manufacturer`,
`manufacturer_part_no`, `device_location`, `function`, `user_1` to `user_5` and `point_label`; the location and the function also take `"show":"differs"`. The tag's form at
one symbol: `setdefault {"key":"text.tag.form","level":"object","representation":"<id>","value":"full"}`, and its offset the same way with `"key":"text.offset","value":"4"`.
`hiddentext {}` toggles the dimmed view; `pagetexts {}` lists every
derived text on the page, hidden ones too.

## Where texts sit, and moving them

A tag and the texts under it have a [fixed place](#the-texts-beside-a-symbol) beside their symbol, whatever is near it. Where one
prints over something else, or past the frame, Checks lists it, and you make room or move the text. A terminal block's four sides
show its label once. Where a wire leaves on the label's side, the label stands off it: below the wire, or at another corner when
that is taken. A device's connection point label keeps off a wire that bends beside it in the same way. A label you moved stays.

Four ways move a tag or label, and each takes one step to undo:

- **Drag it.** Select the text and drag its grip (or click the grip and click where it goes, or MOVE). Dropped near one of the eight anchors around its
  symbol (below), it snaps there and its position in the Texts section reads that anchor; dropped anywhere else, it
  stays where you dropped it and no anchor is ticked. The symbol stays selected after the drag, so its Texts and
  Show Tag stay in reach. History lists the step as **Move text**.
- **Scoot** (the left slot of its wheel) slides it straight up or down, or left or right, whichever way the pointer goes further, in
  steps of 1 mm: it shows where it will go, and a click sets it. **Move text** and **Reset** are in the list beside it.
- **Move text** (search, or beside **Scoot** on its wheel): pick the tag or label, then click where it goes.
  A click near an anchor snaps to it; **Shift**-click places it exactly where you click (**Justify** first to give
  its alignment, such as `LT`). Start Move text again and choose **Reset** to put it back to its default place.
- **Symbol properties** of a selected symbol: for its tag under **Tag and labels**, and for each label under **Connection points**, a compass of the eight anchors around
  **Auto** (its default place), and **Show**. The text's wheel also has **Position** (the eight anchors).

The text then follows its symbol. Free text is moved with MOVE; texts ECAD derives cannot be edited on their own.

A tag or label can also be put on one of eight **anchors** around its symbol (a label: around its connection
point): `n`, `ne`, `e`, `se`, `s`, `sw`, `w`, `nw`. An anchor is a side of the symbol as it was drawn, so it turns
and mirrors with the symbol: a tag on `e` of a contact sits above it once the contact is turned 90° counter-clockwise.
The text itself reads upright, or upwards when it is **turned** a quarter (`rotation: 90`): a turned tag takes its
description and part number lines with it, side by side, and never reads upside down whatever way the symbol is turned.
A symbol's own text slot drawn at 90° reads upwards the same way. A text can also be **hidden** on its own symbol: it is not drawn or printed,
and reports, the wire list, search and `pagetexts` still list it.

Typed: `textplace {"representation":"<id>","kind":"tag","anchor":"ne"}`;
`{"representation":"<id>","at":[130,170],"justify":"lt"}` puts it at a page point (kept in the symbol's frame);
`{"representation":"<id>","kind":"point_label","connection_point":"<id>","shown":false}` hides a label;
`{"representation":"<id>","rotation":90}` turns the tag to read upwards (`0` turns it back);
`{"representation":"<id>","kind":"rating","shown":false}` hides a rating (a fuse terminal's, or the rating line of a motor or an indicator, each moved on its own like a tag);
`"reset":true` puts it back at its default place. `pagetexts` marks a placed text `moved`.

### Line tags up

**Align** brings tags level with one of them: a wire's number slides along its own wire, a device's tag goes straight up or
down, or left or right. Three places start it: **Align** in Draw ▸ Home, **Align** on the top left
of a tag's wheel, and the search.

1. Click the tag to line up with. From a tag's wheel it is that one.
2. Click the others, or draw a box round them: they show at their new places. A second click on one leaves it out. When the first
   is a wire's number, a box takes the numbers of the wires in it; when it is a device's tag, the devices' tags.
3. Press Enter. All of them move in one step of undo. Esc leaves them where they were.

With several selected before you start, it asks only which of them to line up with, and that click sets them. Wire numbers line up
by the end that is lower or further left. For device tags the prompt offers **Height**, **Side**, and **Auto**, which takes the
shorter way for each. **Side** lines up the end the first is written from: the right-hand one for a tag that stands left of its symbol.

A wire's number whose wire does not reach stays where it is, as does one whose wire runs the other way, and the message says how
many. Tags may overlap: nothing else moves out of the way. An aligned tag counts as moved by hand, so it keeps its place;
**Reset** in Move text gives it back to the program. Typed: `aligntags {"first":{"representation":"<id>"},
"others":[{"representation":"<id>"}],"way":"height"}`, with the line's drawing for a wire's number and the symbol for a tag.

## Wire types

A wire type is the wire on the reel, as its maker sells it: one insulation, in many sizes, each size in several colours. It
does not say where it is used; the [potential](wires.md#the-wire-a-potential-takes) says that.

**The type** has its **insulation** (`pvc`, `xlpe`, `epr`, `rubber`, `silicone`, `ptfe`, `lszh`), its **manufacturer** and **supplier**,
description, web addresses, **rated voltage**, **conductor material** and **class**, and what its amps are for:

- **Amps are for** `continuous` or `peak`. Peak amps are shown and never used: Checks says there are no continuous amps.
- **Rated at (°C)** and **Max conductor temperature (°C)**. Left blank, there is no rated current, and Checks names the blank one.

It also has its drawn line (line colour: `wire` for the wire's own colour, `ink`, or a colour, picked or typed; line type `continuous`, `dashed`
or `dashdot`, in ECAD's fine patterns that location boxes use too, short enough to read on a short wire; line weight), its
**label rule** (`project`, `net`, `each`, `none`) and form, and how it is bought: **allowance** in metres per wire with no length typed,
**pack size** as the reels it is sold in, and **Include in BOM**, which wins over the BOM's setup (see
[reports.md](reports.md#how-it-is-bought)). A potential's own look comes before its wire type's, each part on its own.

**Each size** has its amps, its resistance in Ω/km at 20 °C, outside diameter, weight and copper, once, whatever the colour; the
**colours** it is sold in with the manufacturer part number and the supplier part number of each; a **datasheet** of its own, where it is
not the type's; and the **ferrule** for it. `14 AWG` and `2.5` are two sizes, each
with figures of its own. A wire of a size its type has no line for has no figures and no part number. The BOM buys one ferrule
for each end of every wire of the size; see [Consumables](reports.md#consumables). A size with none is asked for nothing. Typed:
`wiresize {"wire_type":"Panel wire","size":"0.5","amps":5,"colours":[{"colour":"BU","manufacturer_part_no":"W-05-BU"}],"ferrule":{"manufacturer_part_no":"FE-05"}}`.
What is left out stays, `null` clears it, and `"remove":true` takes the size out.

**Panel wire** is the one built-in type. It has no figures: give it those of the wire you use, or make a type of your own. A new type
starts empty: its figures and part numbers are not those of another wire. **Copy** takes over all of the one picked.

**A wire's type** is the one set on it (**Wire type** under Draw ▸ **Device** with the wire selected on its page, or `wiretype`;
Wiring ▸ Wires only shows it), else its potential's, else none. Its colour and size go the same way, each on its own. Choosing a type
never sets or changes a potential.

**Custom**, at the end of the **Wire type** list (Draw ▸ **Device**, with a wire selected), is for a wire on no list: its size, colours,
insulation, part and ratings are typed under it, for that wire alone. What is left blank gives no result where it would be
used, and no check asks for it. **Save as type** keeps the values as a wire type for the next wire. Typed:
`wiretype {"wire":"<id>","value":"custom"}`, `customtype {"wire":"<id>","fields":{"size":"2.5","colours":"BU"}}`,
`customtype {"wire":"<id>","save_as":"Control 2.5"}`.

The Wire tool asks `[Potential/Wire type/Join]`; **Wire type** chooses the type for new wires for
that run of the tool.

Types and their sizes are edited in **Wiring ▸ Wire types** ([The Wire types table](wires.md#the-wire-types-table)). **Cable types** are in
**Settings ▸ Standard**, and can name a core colour scheme (`harmonised`, `numbered`, `din47100`, `icea_k2`); see
[cables.md](cables.md).

Typed: `styles {"catalogue":"wire"}`, `setstyle {"catalogue":"wire","id":"panel","fields":{"insulation":"pvc"}}`,
`wiretype {"wire":"<id>","value":"Signal"}`, `wiretype {"net":"<id of a wire on the net>","value":null}`,
`wire {"points":[[10,150],[60,150]],"wire_type":"Panel wire"}`.

## Project defaults on the pages of Settings

Every default is on one page of Settings, beside the project's own values of the same subject
([Projects](projects.md#the-pages-of-settings)). Its line shows the value and where it comes from: **Built-in**,
**Standard** or **This project**. A click on that opens Standard at the default, level by level; **Put back** takes the project's own value away.

Turning off **Leading - on tags** rewrites every device and cable tag in one undoable step. Case
**As typed** keeps the letters of tags typed from then on; existing tags stay as they are.

Typed: `projectprops {"tag_dash":false}`, `projectprops {"tag_case":"typed"}`,
`tagsettings {}` (tag padding and each symbol's prefix).

### What a printed page looks like

The sizes ECAD prints with are defaults too: for one project here, or for the company in its standard. Leave them alone and
every page prints as it always has.

| Page of Settings | What you set |
| --- | --- |
| **Sheets ▸ Frames** and **Sheets ▸ Cover**, under **Sizes** | The built-in title block's rows and columns, its Rev box and how many revisions it lists; the cover's lines, symbols, logo and text sizes |
| **Lists and release ▸ Reports** | The rows, heading and line weight of report tables |
| **Terminals and connectors ▸ Strip pages**, under **Sizes** | A strip page's column width, body, leads and margins, the space between jumper bars and between cable bars, and the box of a cable |
| **Wires and cables ▸ Wires**, under **More** | The line weight of a whole cable and of a busbar, and the diameter of a junction's dot |

- The built-in title block stays 40 mm high, so the drawing above it keeps its room: its bottom row takes what the two above
  it leave. A block of your own is drawn as you made it.
- The cover's sizes are for A3 and follow the sheet. A legend with too many symbols for the page draws them smaller, and
  says how many more there are.
- Taller table rows put fewer on a sheet, so a report may take more sheets, and the numbers of the pages after it may need another look.
- A length is in the project's unit; type another with it (`0.5 in`, `12.5 mm`). Line weights are always in millimetres. A
  size outside its range is refused, and the range is said.

## Limits

- A device's own text style changes the height, weight and colour of its texts; the font stays the
  kind's project style's.
- An agent cannot run `standard {"from":…}`: it names another file.
- A wire type chosen in the Wire tool lasts for that run of the tool.
- Named standards other than IEC (US, one from a library file) are not available yet.
