# The user interface: why it is shaped this way

ECAD's window is built around one idea: the drawing comes first, and everything else is a view of the same
project that never gets in its way. This note gives the rules the interface follows and the reasons for them.
How each screen is used is in the user guides ([`../user/workspace.md`](../user/workspace.md),
[`../user/drawing.md`](../user/drawing.md)); the value controls are in
[`../developer/ui-components.md`](../developer/ui-components.md); sizes and colours are in
[`../reference/tokens.md`](../reference/tokens.md).

## Principles

- **The drawing comes first.** Nothing permanent sits over the sheet. Panels open beside it, or float over it
  only until you start drawing.
- **The suite's shell.** The title bar is for the project and the app; under it the ribbon (the workspace tile,
  the workspace's tabs, its tools in captioned groups) floats over the backdrop, and on a page over the
  canvas, which runs up to the title bar. The bottom bar is for status, pages and the view.
- **One workspace per job.** Ten workspaces under four headings (Design: Draw, Panels, Simulation; Data: Devices,
  Terminals, PLC, Wiring, Calculations; Release: Release; Library), each with its own ribbon tabs and every one
  ending with View. Panels ▸ 2D Layout is for panel layout pages, Draw for any other: chosen, each shows
  the last page of its kind. Simulation shows Draw's pages with the circuit working on them: a click there works a device and changes
  nothing of the project, and leaving it ends the trial. What is set up, tested and found stands in its tab Manage, with all the width.
- **Only the person changes workspace.** They choose one, or press what leads somewhere (**Go to**, a link, a pick in
  Search commands). A page picked in the Browser or the bottom bar, the next or previous check, a page added, undo and an agent
  open the page where the person is, whatever its kind, with the tools that do not apply greyed. A workspace with no page to show has
  its empty screen.
- **Every titled section in a side panel folds**, and a folded section shows a one-line summary of what is set.
- **Grey text is read from the drawing; an input box is something you set here.** A read value never looks
  like an input, and clicking it goes to where it is set.
- **One name for one thing.** A tagged item (`-K01`, `-X10`, `-M01`) is a **device** everywhere: the Devices
  panel, the Device tool, the Device tab, Project ▸ Devices. Words come from the glossary
  ([`../reference/glossary.md`](../reference/glossary.md)).
- **Little text.** An on/off is a toggle with a short name; detail goes in a tooltip.
- **Calculations are checks, not separate tools.** A result shows where the item is, with the basis it used and
  a fix, in the Checks tab and the bottom bar's counter.
- **Ink prints; overlay never does.** Symbols, wires, text and the frame are the document. Rings, dots,
  outlines and markers are the app talking: they use overlay colours and never reach a PDF or a print.
- **A quiet page is a finished page.** Healthy things carry no marker; colour appears only where there is
  something to do (an open end, an error, a provisional number).
- **Standards fill in; the designer decides.** A value arrives filled in from the standard, shows where it came
  from, and is overridden where it is shown.
- **Every change has an author and an undo.** A person's edit and an agent's call are the same command,
  recorded the same way (see [`agent.md`](agent.md)).

## No new panels, screens or dialogs

A feature may add a column set, a page type, a wheel table, a Standards catalogue or a tool. It may not add a
panel, a dialog or a toolbar. If a feature seems to need one, the shell is missing a slot, and that is what to
fix.

Why: every feature that brought its own window would bring its own rules, its own way of selecting and its own
way of being out of date. The shell's slots, the one table and the wheel are where every feature lives, so a
person learns them once.

## The shell

The layout is pure arithmetic from the window's size and the shell state to a rectangle per slot
(`ecad-app` `shell/layout.rs`), so every size rule is a plain unit test. At 1920 × 1080:

| Slot | Size | Holds |
| --- | --- | --- |
| Title bar | 34 px | ECAD, Home, File, undo, redo, `project › page`, the agent icon, Preferences, Help, the version, the window's buttons where ECAD draws the frame (always on Windows, so there is one bar and not two; `shell/window_edges.rs` resizes that window) |
| Ribbon | 100 px in two rows, 64 px in one row (a window under 1020 px tall, or Preferences ▸ Layout) | The workspace tile (its switcher, Ctrl+1 to Ctrl+9, then Ctrl+0), the tabs with Search commands (Ctrl+Space) at the right, the tools in captioned groups; floats over the backdrop |
| Left cards | one card wide | Browser, Devices, Symbol library and History: one open at a time, at the left, on a page |
| Canvas | the rest; on a page from the title bar down, under the ribbon | The sheet, fitted with frame and title block clear of the ribbon |
| Right panel | 320 px on a page, wider in the table workspaces; a 56 px rail when closed | The selection, or in Simulation ▸ Live the cards **Operate**, **Watch**, **Script** and **Check** (Manage has none); the Agent panel while agent access is on |
| Graph | 290 px at first, in Simulation ▸ Live and hidden until it is asked for | What things did over time, over the foot of the page |
| Bottom bar | 32 px | Status at the left, the page well in the centre, the view at the right |

- **Cards float and stay open.** The left cards float over the drawing with a shadow; the drawing never moves for
  them. A card stays open while you draw until you close it (its header or its "…" menu). **View ▸ Panels** turns any
  panel off and on; an off panel keeps its place and state, and only something that asks for it by name brings it back.
- **The right panel starts closed.** At the start only its pinned cards are open, however it was left, and no page
  shown or symbol picked opens it; a pin, a card's or a section's, outlasts a restart. The four cards of Simulation are open at first and
  then as they were left: they are what the workspace is worked with.
- **The right panel is details only, never navigation.** Its rail has one labelled button per tab (Device,
  Layout, Checks); Checks carries a dot when there are problems. While a symbol is being placed, the panel
  describes the device about to be placed and what the click changes.
- **Themes are one list of tables** (`ecad_widgets::tokens::THEMES`). Each says its name, whether it is light or dark, its colours and
  the page it goes with; nothing asks for a theme by name, so the bottom bar, Settings and the defaults offer a new one as it
  is added. The bottom bar lists them all, and Auto. The button at the top right switches between the person's default light and
  default dark theme, and Auto uses the same two. The page's colour is on screen only: PDFs and prints are always on white.
- **Settings is a place you visit, not a workspace.** It opens from the project menu over the window, keeps the
  same top and bottom bars, and Esc goes back.
- **Workspaces change only the main view and the ribbon.** Everything else stays where it is, so nothing is
  relearned on switching (Ctrl+1 to Ctrl+9, Ctrl+0). A go-to from a row, a check or a reference switches for you, and
  Back (Alt+Left) returns.
- **The window's own state is not the project's.** Which workspace and panels are open, and each page's zoom,
  are kept in the app's own storage per user, never in the `.ecadproj` file: a view is how one person looks at a
  project, not part of it.

**One answer says which drawing is on the screen** (`ecad-app` `shell/view_shown.rs`): the page, a symbol in the builder or a title block. Grid, Snap and Ortho, the
zoom, Fit and its key, the View tab and the line of what a tool asks all ask it for that drawing's canvas session, and act on that one, never on a page
that is hidden behind. A symbol and a title block have no such session: there the switches are grey, and each says why.

The app draws the whole window except the drawing area itself. The page view (`ecad_canvas::view`) draws the page
(rendering, picking, snapping, grips, zoom and pan, a running command's rubber band) into the rectangle the app gives
it. It has no menus of its own, and letters typed while no command runs start nothing on it.

## Tools start new things; the wheel acts on existing things

The ribbon's tabs hold the tools in captioned groups (`ecad-app` `commands/ribbon/`, a file for each workspace). In Draw the first
tab, Home, holds what is used all day. Place, Wire, Cable, Number, Modify and Annotate each hold every command of their kind as
a button; Pages, Check and View follow. So no command of Draw is in a list alone, and a group's caption opens nothing until the
window is too narrow for its row. A command on two tabs is one button in the table: the same name, icon and key. A key
works on every drawing tab, whichever has its button. A report page, where nothing is drawn, has one tab, Report, in place of the seven.
A button shows its icon, its label and its key; in Panels a button bound to a tool group starts that group's
last-used tool, and the group's caption opens the rest of it. On every list the groups stand in one order: Rows, Go to, the list's own, Show,
Data, Report; a button that could never do anything on a list is not on its ribbon. Snap, Grid
and Ortho are on View, with their popouts on hover. When the groups do not fit they fold into their caption
button, in a set order, and nothing is cut. While a symbol is open in the Library, its tools stand in the Symbols tab in place of the browser's buttons
([the symbol builder](symbol-builder.md#where-its-buttons-are)). What is not built is
not shown; its roadmap row brings it. A button that does not apply just now stays in place, greyed, with its hover saying why.

Everything done to an existing object is on its **wheel**: a right-click on the page while no tool runs opens
the wheel for the kind of thing under the cursor. Slots mean the same on every wheel: bottom deletes, right goes
to what the object relates to, bottom-right shows its row, the left side copies, turns or changes it. A slot
that cannot run stays in place, greyed; an empty slot stays empty, so nothing shifts. While a tool runs, a
right-click is Enter.

Why: a small number of groups that only start things, and one wheel per kind of thing, replace forty buttons.
Fixed positions let the hand learn the wheel.

### The tool card

A tool that asks something besides a click asks it in **one card** (`ecad-app` `shell/tool_card.rs`), never in a box of its own.

- `tool_card_frame` picks the running tool's lines. A tool with none of its own gets them from its prompt: the question, the options
  and a field. A new tool that is content with those writes no window code.
- A tool with settings gives a function that draws its lines, one `control::row` for each setting, from the shared controls. It
  draws no frame, head, close cross or Enter, and never asks where the card stands.
- `asked` adds what the prompt still asks under them; the tool names the options its own lines already have.
- Two to four choices are buttons side by side, more are a list, by full names (`tool_card::pick`). A prompt's option that is a short
  form gets its name with `Prompt::named`.
- Enter and Cancel come by themselves where a prompt takes no click. Enter is the page's Enter; Cancel and the cross end the tool, where Escape first takes back a step.
- The card never takes the keyboard: lines never call `request_focus`. What is typed over the page goes to the prompt.
- Place and size are the card's, kept for each person (`ShellState::tool_card`). Lines ask how much room they have (`Lines`).
- The line at the top of the page says what the next click does, what it made and what was refused; the card holds what can be set.

Why: a person looks in one place, and a tool added later cannot put its questions somewhere else.

## One command registry, many ways in

A command (in the engine's registry) says **what** happens; an **action** says where a person finds it: in a
tool group's flyout, in a wheel slot, on a key, and under which words Ctrl+Space finds it. The action table is data
(`ecad-app` `commands/actions/`, a file for each subject). A test checks that every action names a registered command, and that every
command a person can reach appears in an action or in an explicit list of commands that are for programs only.

The ribbon, the wheel, keys, Ctrl+Space, the command line, MCP and the control channel all run the same
commands, so a person and an agent get the same result and the same refusal. MCP exposes commands, not
actions. See [`interaction.md`](interaction.md) for how an interactive tool commits.

## One table for every list

Every manager (Devices, Terminals, PLC, Wires, Cables, Reports, the Checks list) is a column set and a data
source on one table component (`ecad-widgets` `table/`), never a panel of its own. The same table appears full
width in its data workspace (Devices, Terminals, PLC, Wiring, Calculations, Release ▸ Reports) and, with **Open beside the page**, beside the page in Draw.

- **A row and its object are the same thing.** Rows are keyed by the object's ID, so selection, sorting and the
  change tint survive updates, and selecting a row selects the object on the page and back. There is nothing to
  synchronise.
- **The table never runs a command.** It reports what happened (selected, go-to, an edited cell), and its owner
  runs the same command the page would run. An inline edit is the same transaction, and gets the same refusal,
  as on the page.
- **It never holds its own copy of a value.** After a commit the source names the keys that changed, and the
  table re-reads those cells.
- **Rows are virtualised**, so a frame lays out only the visible rows; sort, filter, group, multi-select,
  inline edit, go-to and CSV export are the table's, not each manager's.

Why: tables are faster than graphics for terminal strips, cables and I/O, but only if they are another view of
the drawing and just as editable. One component means one way to select, sort, edit and export.

## Live, without refresh buttons

No refresh, update or retag control exists anywhere. Every view keeps an update map: it is built whole only on
first show, on reload, or when the change feed has rolled over, and otherwise patches only what a commit
touched. Where an edit changes something elsewhere, that place acknowledges it: the changed cell is tinted for
1.2 seconds and fades, and counts in pills and tabs tick over. An idle window repaints nothing.

Why: a refresh button is a confession that the view can be wrong. If every view follows the change feed, there
is never anything to wonder about. When a view keeps an update map at all is decided by its cost (see
[`views.md`](views.md) and [`decisions.md`](decisions.md)).

## Refusals and checks

- A refusal is never a modal dialog. It appears where the attempt was made: in the intent line at the top of
  the canvas (at its foot where the tool's card or the pointer is in the way) while a tool runs, or beside the field or row that was edited.
- A refusal says what was refused, why in the designer's terms, and offers a way forward where one exists.
- A refusal stays until it is dismissed, the next line replaces it or another tool starts. A result line (what
  a tool made: "Placed -K01", or a note such as Show net's count) is gone after 8 seconds, sooner when the next
  line replaces it or it is dismissed: nothing sits over the sheet for longer than it is news. The next result
  always replaces the one shown, also from a command that starts and ends at once (a typed line, a one-click
  placement).
- Problems in the drawing are not refusals. They go to Checks, each with a go-to and a fix where one exists,
  and stay until fixed. Checks never stop you drawing; errors block only a release.
- A program gets the same refusal as data.

## Fonts

The interface font is IBM Plex Sans; the sheet font is Barlow Semi Condensed. Both are embedded in the
binary, so they are always present and nothing is read from disk at run time. The files live in
`assets/fonts/`, unmodified, with their OFL-1.1 licences, their sources and checksums in the folder's
README and rows in `ATTRIBUTION.md`; a test checks every file against its checksum. `ecad-widgets` embeds the
interface faces and `ecad-model`'s palette the sheet faces. Text sizes on the sheet are cap heights, not font
sizes.

## Performance targets

Measured on a release build at 1920 × 1080 on the medium bench project:

- an idle frame over a page within 8 ms (p95 within 16 ms), the shell's own share within 2 ms whatever the
  project's size;
- an edit shows in every open view in the same frame as its commit, with view work in proportion to what the
  commit touched;
- scrolling a 10 000-row table within 3 ms per frame for the table body;
- no repaints while nothing changes.

## Parts not built

Where a part of the shell is not built yet, it is shown disabled with the reason, or not at all. What is
planned for the interface is in the [roadmap](../roadmap.md).
