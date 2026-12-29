# Workspace

The window has one bar at each edge, and the drawing comes first. This guide names each part and
what it is for. Tools and keys are in [Drawing](drawing.md).

## Top bar

From the left:

- **The ECAD mark**, **Home** (F12: the start page over the project, [Projects](projects.md#home)) and **File**: New
  project, Open project…, Save As…, Close project; Import a list…; Print…, Release, Settings ([Projects](projects.md)). Then **Undo**
  and **Redo**, and the project and the page shown (`demo › 2 Motor starter`).
- **Search commands** (Ctrl+Space), centred: pages, tags, symbols and actions. Enter or a click on an
  action runs it on the selection or starts its tool.
- At the right: while an agent changes the project, who has control and **Take back control** (F6,
  [Agent access](agent-access.md#who-has-control)); the agent icon, whose colour and mark say the state of agent access; click it (or F10) to open or
  close the Agent panel ([Agent access](agent-access.md)). Then the sun or moon, which switches between
  your default light and dark [themes](drawing.md#themes), **Settings**, and **?**,
  whose menu has **Help (F1)** (the guides), **Keyboard shortcuts** (Settings ▸ Shortcuts), **What's new** and
  **About ECAD** (both on Home), **Report a problem…** ([Quick start](quick-start.md#reporting-a-problem)) and the build (`v0.3.0 · build 1a2b3c4d5`).
- On Windows and Linux the top bar is the window's own title bar: minimize, maximize and close are at its right end, dragging its free part
  moves the window, and a double click there maximizes or restores it. The window is resized from any side or corner. A tiling desktop on
  Linux keeps its own frame. To have the desktop's title bar back, start ECAD with `ECADCRAFT_TITLEBAR=system`.

## The workspaces

The **Workspace** tile at the left of the ribbon opens the switcher; Ctrl+1 to Ctrl+9 go to the workspaces in its
order: **Draw**, **Devices**, **Terminals**, **PLC**, **Wiring**, **Panels**, **Calculations**, **Library** and
**Release**. The tenth, **Simulation**, has no key. Each line in the switcher says what the workspace is for and names its tabs.

| Workspace | Shows |
| --- | --- |
| **Draw** | The page and the panels |
| **Devices**, **Terminals**, **PLC**, **Wiring**, **Calculations** | Lists of the whole project, one tab each ([below](#the-lists)) |
| **Panels** | Panel layout pages and the enclosure in 3D ([Panel layout](panel-layout.md)) |
| **Library** | The symbol library and the symbol builder ([Library](library.md)) |
| **Release** | **Publish** (output sets, the pages to print, PDF and DXF: [Publish](publish.md)), **Revisions** ([Releases](releases.md)) and **Checks** ([Checks](checks.md)) |
| **Simulation** | The pages of Draw with the circuit working on them, what to operate and watch, a graph, and tests ([Simulation](simulation.md)) |

ECAD never changes workspace by itself, and a page opens where you are. Pick a panel layout page in the Browser or the bottom bar while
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

## The panels: Browser, Devices, Symbol library, History and Properties

Eight panels float over the page as cards; [Simulation](simulation.md) has four of its own in place of the right ones. **Browser**, **Devices**, **Symbol library** and **History** start in the left
column; the four of [Properties](#properties) (**Page**, **Device**, **Symbol** and **Checks**) in the right one. Open one from its
header; its header or its "…" menu closes it. **View ▸ Panels** turns panels off and on. Drag a card by the grip in its header to the
other column or anywhere over the page; double-click the grip to send it home. Where each card sits is
remembered. Drag the inner edge of a side's cards to make them wider or narrower. See [The panels](panels.md).

- **Auto-collapse** (on by default, Settings ▸ Appearance): opening a card folds the other cards in the same
  column, whichever cards you put there. A card floating over the page folds nothing.
- **Pin** (the pin in a card's header, or its "…" menu): a pinned card stays open when another opens. Properties'
  panels start closed, showing their headers, except the pinned ones.

- **Browser** lists the pages in folders, as thumbnails or a list, with **Find a page**, ticks for
  several pages, **New page** and **New folder** ([Pages](pages.md)).
- **Devices** lists the devices with a search and a grouping (**None**, **Location**,
  **Function**, **Type**; Location by default). **Not on a page yet** comes first. A group shows
  eight devices, then "n more". A location or function group follows its entry: renamed, it keeps its
  place and its fold under the new tag. A click goes to the device's first symbol and selects its symbols
  on that page; a device on no page, or drawn in part, is placed from here by click or drag
  ([Devices](devices.md#place-a-device-from-the-devices-list)). **Project →** opens the list in Devices ▸ Devices ([Devices](devices.md)).
- **Symbol library** lists every symbol grouped by type (Basic, Contacts, Protection, Sensors, Actuators,
  Connectors, PLC, Other), each heading with its count; one type is unfolded at a time. **Find a symbol** searches by
  name, key, alias, type or tag letter and unfolds every type with a match. The **Built-in** and **Project** chips
  under it show or hide the built-in symbols and the project's own (their newest versions; one given no type is
  under Other). Enter in the search starts placing the first match shown. A tile shows the symbol, its name (the whole name on hover) and where it comes from; a click,
  or Enter on the tile with the keyboard, starts placing it, as choosing it in the Place picker does. Tab reaches
  the search, the chips, the headings and the tiles; the arrows move between tiles.
- **History** shows the pending revision, branches, changes and named versions
  ([History](history.md)).

An open card takes the height its content needs, up to the room there is; its "…" menu and its resize bar set
another. One too short for its list and the buttons at its foot keeps the list: New page is on the ribbon too. The **?** menu at the top right ([above](#top-bar)) names the build: the version and the commit it is built
at (`v0.3.0 · build 1a2b3c4d5`), as Home ▸ About ECAD does.

## Properties

Four panels show what is selected, top to bottom ([The panels](panels.md)). A value in a box can be typed or picked there; a value
with no box is only read there, and what stands at its right says where it comes from, such as `from the drawing`:

- **Page**: the open page, its fields and defaults. Open, it folds itself while something is selected.
- **Device**: the device's **Identity**, **Parts**, **Rating and datasheet**, **Notes and attributes**, how
  many of its connections are wired and its **Symbols** (a click goes to that symbol), with a **Row** button
  that opens its row in Devices ▸ Devices. Wires and cables show their own fields here
  ([Wires](wires.md), [Cables](cables.md)).
- **Symbol**: this drawing of it: **Placement**, **Texts** (each text's On box, its position and its text
  style), **Connections**, the **Contact table** and **Line and colour**.
- **Checks**: the checks about the page, the device and the symbol, each once.

The pages and the lists each keep which of these panels are open. Picking a row in a list opens **Device** beside the list; back
in Draw or Panels the four are as they were left there.

With nothing selected for a panel it says so in one line (`No device selected`). Every field is described in
[Properties](properties.md). While agent access is on, the Agent panel opens in the Device panel (with Auto-collapse on, the other unpinned
panels on its side fold, so it has their room)
([Agent access](agent-access.md#the-agent-panel)). `]` folds the panels on the right and `[` those on the left; pressed again,
each opens the ones it folded ([The panels](panels.md#fold-a-whole-side)). Beside a list **Device** is always open, in a narrow window too.

The project's checks are on Release ▸ **Checks**; the bottom bar's checks counter opens it ([Checks](checks.md)).

## The bottom bar

- **Status** at the left: the save state and time ([Saving](saving.md#the-save-state)), the revision (**Rev C D\***, opens History) and
  the checks counter (opens the Checks tab).
- **The page well** in the centre: the page shown (number, "/ total", title) between `« ‹` and
  `› »`, the page buttons before it on the left and after it on the right (the open group's pages,
  the other groups folded), and **+** to add a page after this one. Hover a page button for a
  preview; right-click it for the page's wheel.
- **The toggles** left of the view: **Grid**, **Snap**, **Ortho** and **Points** (the connection points' rings),
  lit while on, as in View ▸ Display.
- **The view** at the right: the standard (opens Settings ▸ Standards), the sheet size, the
  [theme](drawing.md#themes) (Auto, Light, Dark or Full dark), **Fit**, zoom out, the zoom % (click it to type a zoom) and zoom in.
- **Moving it:** drag the grip at its left up or down: it docks at the bottom or under the ribbon, or stays
  where you leave it; Esc during the drag puts it back, and a double-click sends it to the bottom. From the
  keyboard, Tab to the grip and press Up (under the ribbon) or Down (at the bottom).

## The lists

**Devices**, **Terminals**, **PLC**, **Wiring** and **Calculations** show the whole project as lists, one tab each, and
Release ▸ **Checks** is one too.

- A list's head has its filter and chips, and its counts; while a filter is on, Devices counts what
  it shows of all (`4 of 11 devices`). A filter that hides every row says `Nothing matches the filter.`
- View is the last tab of every workspace.
- The panel at the right is headed by what it shows: **Potential**, **Enclosure**, **Revision**, **Symbol**. In a list with several
  kinds of row it is headed by the kind picked, and by nothing until you pick one.
- Click a row: Properties shows that item only, with where it is drawn (a go-to), its own
  checks and its sections. Devices keeps the property editor (Tag, Description, Manufacturer, Manufacturer Part
  number…), which runs the same commands as editing on the page.

The ribbon's groups stand in one order on every list: **Rows**, **Go to**, the list's own groups, **Show** (**Group**,
**Columns**), **Data** (**Import**, **Export**) and **Report** (**Add to project** or **Update page**, **Labels**). A list has only the
buttons that do something on it. A group whose name has a small arrow has more in its panel: click the name.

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
picked row hidden by the filter, or a drawn cable among several, nothing is deleted. The keys do not
act on the list while you type in a cell or while the pointer is over the page beside it.

The tables sort (click a header), filter (the search field and chips), group, select several rows
(Shift-click, Ctrl-click, Ctrl+A while no cell is being edited, ↑ ↓; in a tree, ← and → fold and unfold a row, or go to
the row it is under and the first row under it) and edit in place: click a field and
type (what you type replaces it), or Enter or F2 (or double-click) to change it; Enter writes it as one undo step, Esc puts it back, Tab writes it and moves
on. A refused edit shows its reason under the cell. A value you set looks like a field; a value
read from the drawing is grey and, when it has a target, a click goes there. A change made anywhere
tints the changed cells for a moment.

What each tab holds: [Devices](devices.md), [Terminal strips](terminal-strips.md), [PLC](plc.md),
[Wires](wires.md), [Cables](cables.md#the-cable-manager), [Power](power.md), [Reports](reports.md). The project's
checks are Release ▸ Checks; a row's "1 check" opens it, filtered to that item.

## Settings

Settings is a place you visit, opened from **File** or the gear in the title bar. It is described in
[Projects](projects.md#project-info-and-project-settings).

## Zoom

**Fit** shows the whole sheet. **Zoom to selection** (**View ▸ Navigate**) fits what is selected on the page, with some of the
drawing round a small thing; it is greyed while nothing is.

## What is remembered

Where each panel sits, how wide each side is, its pin, the pins of the sections in it, Auto-collapse and each project's page zooms are
kept in the program's own settings on this computer, not in the `.ecadproj` file. At the start the right panel is
closed but for its pinned panels, however it was left; the left panels are as you left them. A setting that
cannot be read starts with the default. A project always opens on **Draw**, whichever workspace was shown last.

The window opens at the size and place it had, also when it was closed while minimised, and maximised on the screen it was maximised on. A saved size smaller than the
window can be is not used: it then opens in the middle of the screen, as at the first start.

## Limits

- Accounts are not built yet.
- The Browser's **Delete** takes any page with everything drawn on it, without asking, except a panel layout page, which
  asks about its enclosure ([Pages](pages.md#add-rename-number-and-move-pages)). Undo brings the page back.
- The page thumbnails and the well's preview are sketches of a page, not renders of it.
- The saved time is the time the project became saved in this session; a project opened already
  saved shows **Saved** with no time until it is saved again.
