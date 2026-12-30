# Workspace

The window has one bar at each edge, and the drawing comes first. This guide names each part and
what it is for. Tools and keys are in [Drawing](drawing.md).

## Top bar

From the left:

- **The ECAD mark**, **Home** (F12: the start page over the project, [Projects](projects.md#home)) and **File**: New
  project, Open project…, Save As…, Close project; **Print…** (it opens [Publish](publish.md)), **Release** (it opens [Revisions](releases.md)) and Settings ([Projects](projects.md)). Then **Undo**
  and **Redo**, and the project and the page shown (`demo › 2 Motor starter`).
- **Search commands** (Ctrl+Space), centred: pages, tags, symbols and actions. Enter or a click on an
  action runs it on the selection or starts its tool.
- At the right: while an agent changes the project, who has control and **Take back control** (F6,
  [Agent access](agent-access.md#who-has-control)); the agent icon, whose colour and mark say the state of agent access; click it (or F10) to open or
  close the Agent panel ([Agent access](agent-access.md)). Then the sun or moon, which switches between
  your default light and dark [themes](drawing.md#themes), **Settings**, and **?**,
  whose menu has **Help (F1)** (the guides), **Keyboard shortcuts** (Settings ▸ Shortcuts), **What's new** and
  **About ECAD** (both on Home), **Report a problem…** ([Quick start](quick-start.md#reporting-a-problem)) and the build (`v0.3.3 · build 1a2b3c4d5`).
- On Windows and Linux the top bar is the window's own title bar: minimize, maximize and close are at its right end, dragging its free part
  moves the window, and a double click there maximizes or restores it. The window is resized from any side or corner. A tiling desktop on
  Linux keeps its own frame. To have the desktop's title bar back, start ECAD with `ECADCRAFT_TITLEBAR=system`.

## The workspaces

The **Workspace** tile at the left of the ribbon opens the switcher; Ctrl+1 to Ctrl+9 and Ctrl+0 go to the workspaces in its
order: **Draw**, **Devices**, **Terminals**, **PLC**, **Wiring**, **Panels**, **Calculations**, **Simulation**,
**Library** and **Release**. Each line in the switcher says what the workspace is for and names its tabs.

| Workspace | Shows |
| --- | --- |
| **Draw** | The page and the panels |
| **Devices**, **Terminals**, **PLC**, **Wiring**, **Calculations** | Lists of the whole project, one tab each ([below](#the-lists)) |
| **Panels** | Panel layout pages, their way to 3D, and the list of enclosures with what is in them ([Panel layout](panel-layout.md)) |
| **Library** | The symbol library and the symbol builder ([Library](library.md)) |
| **Release** | **Publish** (output sets, the pages to print, PDF and DXF: [Publish](publish.md)), **Revisions** ([Releases](releases.md)), **Labels** (the files for the label printer: [Labels](labels.md)) and **Checks** ([Checks](checks.md)) |
| **Simulation** | The pages of Draw with the circuit working on them, what to operate and watch, a graph, and tests ([Simulation](simulation.md)) |

ECAD never changes workspace by itself, and a page opens where you are. Pick a panel layout page in the Page browser or the bottom bar while
you are in Draw and it opens in Draw; Draw's tools that do not apply to it are greyed, and their hover says where its own are
(`This is a panel layout page. Its tools are in Panels (Ctrl+6).`). A drawn page opens in Panels the same way. The next and the previous
check (F4 and F3), a page you add, undo and an agent stay where you are too.

What names a workspace takes you there: the switcher and its keys, **Go to**, a link and Search commands; Alt+Left goes back. Ctrl+1 shows
the last drawn page you had open, and Ctrl+6 the last panel layout page. With none, the workspace says so, and how to open or add one.
PgUp, PgDn and the arrows in the bottom bar step through the drawn pages in Draw and the panel layout pages in Panels.

A command that runs ends when you leave its page: for another workspace, back, or a tab without the page. While the page is hidden it takes
no keys, so Ctrl+C and Ctrl+V in a list are the list's own. An edit refused because a command runs names it
(`Wire is still running: finish or cancel it first`).

Simulation shows the pages of Draw. Leaving it ends the trial that runs there. Library and Release ▸ Publish keep their own right column, and Simulation has cards of its own there. In the list workspaces, Library and Release the bottom bar keeps only
its status.

## The panels

Nine panels float over the page as cards; [Simulation](simulation.md) has four of its own in place of the properties and **Check**. **Page browser**, **Device browser**, **Symbol library** and **History** start in the left
column; the four of [Properties](#properties) and **Agent** in the right one. Open one from its
header; its header or its "…" menu closes it. **View ▸ Panels** turns panels off and on and puts each at the left or the right. Drag a card by the grip in its header to the
other column or anywhere over the page; double-click the grip to send it home. Where each card sits is
remembered. Drag the inner edge of a side's cards to make them wider or narrower. See [The panels](panels.md).

- **Auto-collapse** (on by default, Settings ▸ Appearance): opening a card folds the other cards in the same
  column, whichever cards you put there. A card floating over the page folds nothing.
- **Pin** (the pin in a card's header, or its "…" menu): a pinned card stays open when another opens. The
  panels at the right start closed, showing their headers, except the pinned ones.

- **Page browser** lists the pages in folders, as thumbnails or a list, with **Find a page**, several
  picked and moved at once, **New page** and **New folder** ([Pages](pages.md)).
- **Device browser** lists the devices with a search and, on the same line, a button for each grouping (**By type**, **By
  location**, **By function**, **Not grouped**; by location at first). **Not on a page yet** comes first. A group shows
  eight devices, then **n more**, and **Show fewer** folds it again. A location or function group follows its entry: renamed, it keeps its
  place and its fold under the new tag. A click goes to the device's first symbol and selects its symbols
  on that page; a device on no page, or drawn in part, is placed from here by click or drag
  ([Devices](devices.md#place-a-device-from-the-devices-list)). **Project →** opens the list in Devices ▸ Devices ([Devices](devices.md)).
- **Symbol library** lists every symbol in the group of its kind, each heading with its count at the right. How it is searched,
  its favourites and what a right-click offers are in [Library](library.md#the-symbol-library-panel).
- **History** shows the pending revision, branches, changes and named versions
  ([History](history.md)).

An open card takes the height its content needs, up to the room there is; its "…" menu and its resize bar set
another. One too short for its list and the buttons at its foot keeps the list: New page is on the ribbon too. The **?** menu at the top right ([above](#top-bar)) names the build: the version and the commit it is built
at (`v0.3.3 · build 1a2b3c4d5`), as Home ▸ About ECAD does.

## Properties

Four panels show what is selected, top to bottom ([The panels](panels.md)). A value in a box can be typed or picked there; a value
with no box is only read there, and what stands at its right says where it comes from, such as `from the drawing`:

- **Page properties**: the open page, its fields and defaults. Open, it folds itself while something is selected.
- **Device properties**: the device's tag, description, location and function, its **Parts**, **Rating**, **On the
  panel**, **Symbols** (a click goes to that symbol) and **Notes and attributes**, the same beside the Devices list
  ([A device](properties.md#a-device)). Wires and cables show their own fields here
  ([Wires](wires.md), [Cables](cables.md)).
- **Symbol properties**: this drawing of it: **Placement**, **Tag and labels** (each text's On box, its position and its text
  style, and how far they stand off), the **Contact table** and **Connection points**.
- **Check**: the checks about the page, the device and the symbol, each once.

The pages and the lists each keep which of these panels are open. Picking a row in a list opens **Device properties** beside the list; back
in Draw or Panels the four are as they were left there.

With nothing selected for a panel it says so in one line (`No device selected`). Every field is described in
[Properties](properties.md). **Agent** is a panel of its own under these four
([Agent access](agent-access.md#the-agent-panel)). `]` folds the panels on the right and `[` those on the left; pressed again,
each opens the ones it folded ([The panels](panels.md#fold-a-whole-side)). Beside a list **Device properties** is always open, in a narrow window too, and
**Agent** stands under it while it is open.

The project's checks are on Release ▸ **Checks**; the bottom bar's checks counter opens it ([Checks](checks.md)).

## The bottom bar

- **Status** at the left: the save state and time ([Saving](saving.md#the-save-state)), the revision (**Rev C D\***, opens History) and
  the checks counter (opens the Checks tab).
- **The page well** in the centre: the page shown (number, "/ total", description) between `« ‹` and
  `› »`, the page buttons before it on the left and after it on the right (the open group's pages,
  the other groups folded), and **+** to add a page after this one. Hover a page button for a
  preview; right-click it for the page's wheel.
- **The toggles** left of the view: **Grid**, **Snap**, **Ortho** and **Points** (every connection point's ring),
  lit while on, as in View ▸ Display; and **Join in line**, which wires a symbol you place to the free points it faces
  ([Wires](wires.md)).
- **The view** at the right: the standard (opens Settings ▸ Standards), the sheet size, the
  [theme](drawing.md#themes) (Auto, Light, Dark or Full dark), **Fit**, zoom out, the zoom % (click it to type a zoom) and zoom in.
- **Moving it:** drag the grip at its left up or down: it docks at the bottom or under the ribbon, or stays
  where you leave it; Esc during the drag puts it back, and a double-click sends it to the bottom. From the
  keyboard, Tab to the grip and press Up (under the ribbon) or Down (at the bottom).

## The lists

**Devices**, **Terminals**, **PLC**, **Wiring** and **Calculations** show the whole project as lists, one tab each, and
Release ▸ **Checks** is one too.

- A list's head has its **Search** box and chips, and its counts; while either is in use, Devices counts what
  it shows of all (`4 of 11 devices`). When no row is left the list says `No rows match.`
- **Search** shows the rows that have what you type in any cell.
- **Chips** (**Errors**, **No part**) show the rows of their kind. With two or more on, the switch beside them reads **All of these** (only rows that are
  of every one) or **Any of these** (rows that are of at least one). The search narrows either further.
- View is the last tab of every workspace.
- The panel at the right is headed by what it shows: **Potential**, **Enclosure**, **Revision**, **Symbol**. In a list with several
  kinds of row it is headed by the kind picked, and by nothing until you pick one.
- Click a row: Properties shows that item only, with where it is drawn (a go-to), its own
  checks and its sections. Devices keeps the property editor (Tag, Description, Manufacturer, Manufacturer Part
  number…), which runs the same commands as editing on the page.

The ribbon's groups stand in one order on every list: **Rows**, **Go to**, the list's own groups, **Show** (**Group**,
**Columns**), **Data** (**Import**, **Export**) and **Report** (**Add to project** or **Update page**). A list has only the
buttons that do something on it. A group whose name has a small arrow has more in its panel: click the name.
Terminals ▸ Strips has two lists, so in place of **Rows** and **Go to** it has a group for each thing you work on: **Strip**,
**Terminal** and **Accessory** ([Terminal strips](terminal-strips.md)).

**Rows** and **Go to** act on what is picked. **Duplicate** and **Delete** take every row picked, in one undo step; the
others take one row:

- **Add** makes a row: a device by placing its symbol, a cable or a terminal strip (**New strip**) before it is drawn.
- **Place** (Devices) draws what the device has still to draw, on the page beside the list or on Draw's.
- **Duplicate** (Ctrl+D) makes another like each, with the next tag and on no page yet, and picks the copies. A sub-part, or
  a slot of a node, picked with what it belongs to is copied once, with it.
- **Delete** (Del; **Remove** in Cables) takes the rows away. Rest the pointer on the button to read what goes with them
  (symbols and their pages, places on the panel, sub-parts) and what is left with a free end; the bottom bar
  says it again afterwards.
- **Its page** opens the page it is drawn on, **On panel** its place on the panel layout page.

A button that does nothing for the row picked is greyed, and its tooltip says why. With a
picked row hidden by the search, a chip or a folded group, or a drawn cable among several, nothing is deleted. The keys do not
act on the list while you type in a cell or while the pointer is over the page beside it.

The tables sort (click a header), filter (the [Search box and chips](#the-lists)), group, select several rows
(Shift-click, Ctrl-click, Ctrl+A while no cell is being edited, ↑ ↓; in a tree, ← and → fold and unfold a row, or go to
the row it is under and the first row under it) and edit in place: click a field and
type (what you type replaces it), or Enter or F2 (or double-click) to change it; Enter writes it as one undo step, Esc puts it back, Tab writes it and moves
on. A refused edit shows its reason under the cell. A value you set looks like a field; a value
read from the drawing is grey and, when it has a target, a click goes there. A change made anywhere
tints the changed cells for a moment.

### Blank cells

A cell that reads `- - -` does not apply to its row: the rating of a terminal strip, the range of a digital input, the cable of a wire that is in none. A
**blank** cell is still to be filled, or nothing is known for it.

- The page of a list, its print, and **Export** have `- - -` as the list shows it. A report's `.csv` has a `'` before it, as before any text a spreadsheet could take for a formula. Reading such a file back in takes it as nothing.
- `- - -` is not a value: a search does not find it, and it sorts, groups and filters as a blank does.
- Where a value can be typed all the same, type it in Properties, and the cell shows it: a push button with a current typed has a rating.

The columns that say so are, in **Devices**, Qty, Rating, Current drawn and On panel, and for a PLC node its part, its heat loss, its symbol and its page; in **PLC**, the range and
the safe state; in **Wires**, the cable and core of a wire in no cable, and the wire type and ferrule of a cable's core; in a cable's cores, the ends of a core marked spare; in **Terminals**, the rating of a
terminal with no fuse and the cable and core of a wire in none; in the parts lists, the cut lengths of what is not bought by the metre; and in **Potentials**, where an earth's supply comes from.

### The Checks column

Every list has a **Checks** column, but for lists of what no check names (the parts of a library, the revisions, the tests of a simulation) and the short tables of a form:

- It shows the worst mark of the row: `Error`, `Warning` or `Note`. Point at it for how many there are: `2 errors, 1 warning`.
- **Click** it to open the [Checks screen](checks.md#where-to-see-them) with that row's checks alone. **Whole project** there lists them all again.
- A tick means that the checks looked at the row and found nothing. The cell is blank while the checks are being read, just after a project opens, and
  `- - -` on a row that no check looks at: a location with no enclosure, or a wire or terminal that is only on pages
  whose type has checks off.
- It sorts with the worst first, and can be hidden like any other column.

The count over a list (`5 with a check`) is the number of its rows with a mark, and a slot's tile in PLC has the count its row would.

The marks count what is on a thing as [the panels do](checks.md#where-to-see-them): a terminal strip has those of its terminals, a cable those of its cores, a
line of the Parts list those of the devices it counts. A check that counts over the project (`22 wires have no Size`) is on each of the things it counts. An ignored check and one that is off are not counted. A kind left out with **Show** is counted all the
same, and is not in the list that opens.

### Columns

Every list starts with its columns in one order: the tag or the item, description, manufacturer, part number, location, function and
quantity; then what is special to the list; then its checks; then the page, with its go-to. The lists of **Terminals** have an order of
their own, as they read across a terminal or a pin from one side to the other.

From there the columns are as you want them, kept for you on this computer and in no project's history:

- **Move** a column: drag its heading. A line shows where it lands; let go to put it there, or press Esc to leave it. The first column, which names
  the row (the tag), keeps its place.
- **Width:** drag the line at a heading's right.
- **Hide or show:** right-click a heading, or **Columns** in the ribbon or at the right end of the headings, and tick the columns you want.
- **Reset columns**, on the same menu, gives back the order, the widths and the columns the list came with.

A list wider than its place scrolls sideways: with the bar under its rows, a sideways wheel, or Shift and the wheel. The column that names
the row stays at the left edge. ← and → take the keyboard from cell to cell along a row (in a tree they fold it), Tab goes to the next cell you can
set, and the list scrolls to the cell.

**Export** and Ctrl+C have the columns shown, in your order. A report page keeps the order of its own.

What each tab holds: [Devices](devices.md), [Terminal strips](terminal-strips.md), [PLC](plc.md),
[Wires](wires.md), [Cables](cables.md#the-cable-manager), [Power](power.md), [Reports](reports.md). The project's
checks are Release ▸ Checks; the mark in a row's **Checks**, and a PLC slot's `1 check`, open it on that item alone.

## Settings

Settings is a place you visit, opened from **File** or the gear in the title bar. It is described in
[Projects](projects.md#project-info-and-project-settings).

## Zoom

**Fit** shows the whole sheet. **Zoom to selection** (**View ▸ Navigate**) fits what is selected on the page, with some of the
drawing round a small thing; it is greyed while nothing is.

## What is remembered

Where each panel sits, how wide each side is, its pin, the pins of the sections in it, Auto-collapse, where the [tool card](drawing.md#the-tool-card) stands and each project's page zooms are
kept in the program's own settings on this computer, not in the `.ecadproj` file. At the start the right panel is
closed but for its pinned panels, however it was left; the left panels are as you left them. A setting that
cannot be read starts with the default. A project always opens on **Draw**, whichever workspace was shown last.

The window opens at the size and place it had, also when it was closed while minimised, and maximised on the screen it was maximised on. A saved size smaller than the
window can be is not used: it then opens in the middle of the screen, as at the first start.

## Limits

- Accounts are not built yet.
- The Page browser's **Delete** takes any page with everything drawn on it, without asking, except a panel layout page, which
  asks about its enclosure ([Pages](pages.md#add-rename-number-and-move-pages)). Undo brings the page back.
- The page thumbnails and the well's preview are sketches of a page, not renders of it.
- The saved time is the time the project became saved in this session; a project opened already
  saved shows **Saved** with no time until it is saved again.
