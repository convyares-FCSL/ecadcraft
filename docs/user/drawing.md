# Drawing

Pick a tool on the ribbon, or press its key, and answer the line over the page. Right-click a thing on the page for all that
can be done with it. What each tool makes is in its own guide ([Devices](devices.md), [Wires](wires.md),
[Cables](cables.md), [Terminal strips](terminal-strips.md), [Locations](locations.md)).

## The ribbon's tools

Draw has a tab for each kind of work. **Home** has what is used all day; the others have everything of their kind, so nothing is
hidden in a list. What is on two tabs is the same tool.

| Tab | Its buttons |
| --- | --- |
| Home | Device, Terminal, PLC slot, Connector; Wire, Multi-wire, Add reference; Cable, Cable view; Number wires, Align; Move, Scoot, Rotate; Text, Location, Function |
| Place | **Symbols:** Device, Connector, Link symbols. **Terminals:** Terminal, Across wires, Jumper bar, Accessory, Swap top and bottom, Reorder strip, Renumber, Terminal manager. **PLC:** PLC slot, Nodes and slots, Detail page, Slot…, Channel…, Outline |
| Wire | **Draw:** Wire, Multi-wire, Bridge. **References:** Add reference, Go to reference. **Potential:** Potential line, Make busbar. **Join:** Join, Connect, Disconnect. **Order:** Wire order, Turn, Dot / Angle. **Tidy:** Tidy wires |
| Cable | **Draw:** Cable, Join. **Look:** Cable view, As text, As a slash. **Cores:** Core labels, Add to cable, Take off cable, Twist or screen. **References:** Add reference, Go to reference |
| Number | **Wires:** Number wires, This page only, Renumber all, Edit number, Copy number. **Keep:** Fix number, Free number, Take numbers off, Not used. **Position:** Align, Above / Inline. **Devices:** Renumber devices |
| Modify | **Move:** Move, Grab, Scoot, Rotate. **Mirror:** Mirror X, Mirror Y, In a line. **Lines:** Trim, Extend. **Align:** In a row, In a column, Array. **Symbol:** Lock, Unlock, Match, Edit |
| Annotate | **Text:** Text, Move text, Show or hide, Find and replace. **Boxes:** Location, Function, Outline. **Draw:** Line, Polyline, Rectangle, Circle, Arc, Cloud. **Insert:** Image, Background |

What Modify's tools do is under [Trim, line up, copy in rows](#trim-line-up-copy-in-rows).

**Pages**, **Check** and **View** follow. **Pages ▸ Project info** opens the project's details: its name, number, customer and the rest
that the title block prints. A report page, on which nothing is drawn, has one tab, **Report**, in place of the seven above.

On a window narrower than 1920 a group that does not fit shows a small arrow by its name, or becomes one button: click it for the
rest of the group. On Home the buttons at the right go first, and **Wire** and **Move** always stay.

**PLC** places a PLC slot with its channels: see [Place a slot](plc.md#place-a-slot).

A button with a key shows it: **A** Device, **N** Terminal, **W** Wire, **B** Bridge, **H** Add reference, **C** Cable,
**M** Move, **R** Rotate, **T** Text, **L** Location. These keys work on every one of these tabs. **V** selects. **D** (the drawing tools), **T** and **C** start the tool of their kind used last;
pressed again while it runs, they step to the next one.

**Snap, Grid and Ortho.** A click flips the mode. Hover a toggle in **View ▸ Display** for its popout:

- **Snap** is **Off**, **Snap to grid** or **Own spacing**. A page starts on **Snap to grid**: there is one spacing, 5 mm at first, and changing
  it for Snap or for Grid changes it for both. With **Own spacing** Snap has a spacing apart from the grid's.
- **Grid** is shown or hidden, with its spacing, **Dots** or **Lines** and major lines.
- **Ortho** is 90° only, 45° steps or free.

A **spacing** is typed, slid or picked, in the project's length unit. The popout stays open while you type in it.

ECAD's own tools always snap to connection points. The green rings on the points, with a dot where a wire ends, are hidden to start with. One shows under
the pointer, and all of them while a tool that uses them runs, such as Wire or Device. **View ▸ Points**, or **Points** in the
bottom bar, shows them all the time. They never print. The bottom bar has the other toggles too: there a click only switches, and hovering
names the toggle.

## Tools and prompts

![Drawing a wire: the line over the page asks for the next point and says what a click will join](../images/guides/drawing-prompt.png)

A running tool prompts in the **intent line** at the top of the canvas, or at its foot where the tool's card or the pointer is in the way: the prompt, what you are typing, and, for Wire and
Connect, what the click will join ("joins A1 of -K01"). It ends with what **Esc** does next: **one step back**, **put it back** while what you move hangs on the pointer, or **finish**. It shows only while a tool prompts or a message waits. A refusal says what
was refused, why, and offers **Show it**; it stays until you dismiss it or go on. What a tool made
("Placed -K01 …") shows for a few seconds, then the prompt comes back. The line names the tool by
its name ("Device Properties"). A prompt that only takes text, such as a new tag, shows nothing
beside the cursor.

Beside the pointer stand the prompt with its value boxes, above it, and under it what a click there would do
(`-> 3 wires`, or in red why it is refused), the snap and the tracking path. None covers another; near an edge
they move to where there is room.

- Answer by clicking, or type a point (`40,10`, `@40,0`) or an option's first letter and press
  Enter. Typing goes to the running prompt.
- Enter, Space or a right-click finishes the step; Esc cancels what is not done yet, and in Wire
  and Multi-wire takes back one click at a time. While a tool
  runs, a right-click is Enter and opens no wheel.
- Ctrl+Z inside a tool takes back its last point (for example the last bend of a wire).

### The tool card

What a tool asks besides a click is in its **card**: its options as buttons, its settings, and a field for an answer you type.
**Device** has a card only for what the panels beside the page do not have ([Devices](devices.md#place-a-device)).
There is one card for every tool, always in the same place.

- **Where it stands**: top left beside the left panels at first. Its **…** menu has **Top left**, **Top middle**, **Top right** and **Floating**, and
  dragging it by its head makes it float. It stays as you chose, for every tool and in the next session, and moves along when
  the panels beside it open, close or change width. **View ▸ Panels ▸ Reset layout** puts it back.
- **Larger**: drag the corner at its foot. A double-click on the corner fits the card to what
  it asks again. Each tool keeps its own size.
- **Enter** and **Cancel** are there when there is an answer to confirm; **Enter** does the same as the key. **Cancel** and the **×** end the tool.
- **Options**: two to four are buttons side by side; more are a list. Each has its full name, and the letters typed for it at the prompt stay as
  they are.
- **Wire** and **Multi-wire** have the potential, wire type, colour and size of what you draw next ([Wires](wires.md#several-wires-at-once)).
- **Typing** goes to the tool without a click into the card: the field shows what you type. Click into a field to change its text.

## Notes and texts

**Text** (T): click, and type the words where they stand. Enter starts a
new line, Ctrl+Enter or a click beside the words finishes, and Esc leaves them out. The text is level and as high as the
project's **Free text** ([Settings ▸ Text styles](styles.md), 2 mm at first). Change its height afterwards in the Device card, and turn it
with **Rotate**. A double click on a text opens its
words again the same way. A text left with no words is taken away.

With one text selected, Device properties has its words, **Height**, **Width** and **Align**. With a width the lines wrap
between words so that none is wider; without one they are as long as they were typed. Aligned left, centre or right, the
text stays in the room it had. A print, a PDF and a DXF (one MTEXT for each text) break the lines where the page does.

**Find and replace** (Ctrl+F, or Draw ▸ Annotate) looks in the notes and texts drawn on every page. Each row has the page and the
field, the line with the words, and the line as it would read; a click goes there. **Replace** changes the ticked rows in
one step, so one undo takes it all back. Tags, wire numbers and the other texts ECAD writes are not looked in: change those
on the device or the wire.

## Revision clouds

**Cloud** (Draw ▸ Annotate) draws a cloud round a change: a rectangle by two corners, an outline point by point, a
freehand line, or round an object you pick. The page keeps it as one closed polyline of arcs: it moves, copies,
mirrors and erases as one object, and prints as drawn. The arc length it was drawn with is not kept, so editing it
later changes the outline, not the arc size.

The triangle on its top edge names the revision the cloud marks: the next one to be issued when you drew it. Giving that
revision another rev changes its clouds with it. Every revision's clouds are shown, in print too. **Only this revision's
clouds** (Publish, under **On every page**, or **Settings ▸ Sheet and frame**, `print.current_clouds`) hides the older ones:
an issued book then shows the clouds of its own revision. Hidden clouds stay in the project.

[Cloud what changed](releases.md#clouds-round-what-changed) draws them for you.

## Tables

Type `drawtable` in the [command window](#the-command-window) to draw a table on the page: its top-left corner, each
column's width, each row's height, and the cells' texts row by row.
It draws, in one step you can undo, a line along every row and column edge and one single-line text per filled cell,
left-aligned in its cell and centred on its row, in the free text style. A text that does
not fit its cell is refused, so the printed table never runs one cell into the next.

The result is plain lines and texts, **not an editable table**: nothing remembers they were a table. To change one,
edit its lines and texts, or erase it and draw it again. A table pasted or imported from a drawing is refused
(draw it with `drawtable`). Lists that follow the project (devices, cables, terminals) are generated pages
(**New page**, a `Report:` type), not drawn tables.

## The wheel

![The wheel of a coil](../images/guides/drawing-wheel.png)

With no tool running, right-click an object on the page. Click a slot, or press, move and release over one. A right-click that does not
move only opens the wheel, also near an edge of the window, where the wheel is moved in to be seen whole. Esc, or a click or release
outside, closes the wheel. A greyed slot's tooltip says why and may offer the next step.

A slot means the same on every wheel:

| Slot | Does |
| --- | --- |
| Top | Edits its tag, number, name or text |
| Right | Goes to what it relates to |
| Bottom right | Shows its row in the list it is in |
| Bottom | **Properties**: opens the right panel if it is shut, folded or behind another tab, on what you clicked |
| Bottom left | Deletes it. A tag or a wire's number is hidden there instead, as the project makes it |
| Left | **Scoot** along its wires; **Move** on a panel layout; **Print…** on an empty place |
| Top left, top right | What is the object's own |

An empty slot stays empty. A slot with a small mark has a list of more: rest on it and the list opens beside it. In the
table the list is in brackets.

| Object | Top | Top right | Right | Bottom right | Bottom | Bottom left | Left | Top left |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Device | Edit tag | Rotate (Mirror X, Mirror Y, Duplicate, Lock in place or Unlock). A PLC card has Flip here | Go to contacts | Show row | Properties | Delete device | Scoot (Move, Grab) | Edit symbol, or Make symbol on a drawn device (what else can be done to it, such as Link symbols) |
| Wire | Edit number (Fix number or Free number, Copy number, Align) | Add to cable, or Take off cable on a wire in one | Show net | Show row | Properties | Delete | Inline, or Above where the number is inline | Set potential |
| Cable | Edit tag (Core labels) | Cable view | Go to reference | Show row | Properties | Delete | Scoot | Add reference (Join) |
| Tag of a device | Edit tag | Position (the eight places round its symbol) | Go to contacts | Show row | Properties, of its device | Hide | Scoot, straight up, down, left or right (Move text, Reset) | Align |
| Number of a wire | Edit number (Fix number or Free number) | Inline, or Above where it is inline (Copy number) | Show net | Show row | Properties, of its wire | Hide | Scoot, along its wire (Reset) | Align |
| Text you typed | Edit | – | – | – | Properties | Delete | Move | – |
| Terminal | Edit label | Jumper bar (Accessory) | Go to strip plan | Show row | Properties | Delete | Scoot | New number after, or One number through |
| Line of a jumper bar | – | – | Go to strip plan | – | Properties | Hide jumper bar | – | – |
| Arrow to another page, or its text | Edit name | Preview | Go to the other end | Show row, of its potential | Properties | Delete | Scoot | Arrow head |
| Mark of a cable that goes to another page | Edit tag | Preview | Go to the other end | Show row, of its cable | Properties | Delete | Scoot | – |
| Place printed at a contact or a coil | – | Preview | Go to the other end | Show row, of its device | Properties | – | Scoot (Move text, Reset) | Position |
| Location or function box | – | – | – | – | Properties | Delete | Move | – |
| Wire end | Connect | Disconnect | Show net | Show row | Properties | Delete | – | Add reference |
| Several objects | – | Rotate (Mirror X, Mirror Y, Lock in place or Unlock) | Make symbol | – | Properties | Delete | Move (Scoot, Grab) | Duplicate |
| Several wires | – | – | – | – | Properties | Delete | Inline or Above (Align) | Make busbar |
| Empty page | Rename | New page | Row of this line, on a line of a report page | Show page in Pages | Page properties | – | Print… | Paste |
| Outline of a plate or door on a panel layout page | – | – | – | – | Page properties | Delete enclosure | – | – |

A hidden tag or number comes back with **View ▸ Show hidden text**, whose texts have **Show** where the others have **Hide**, and
from the Properties of its device or wire. A page button in the bottom bar opens the page's wheel. See the guide for each.

## Picking and selecting

Click an object to select it; drag a window to select several. With no tool running, Esc clears
the selection. Selecting a symbol of a device draws a dashed outline round the device's other
symbols on the same page.

Rest the pointer on an object with no tool running: a tooltip names it (a device's tag and
type, a connection point and its wire, a wire's number, net and ends, a cable's view and cores).
Hovering never changes anything. On what you have just dragged it waits until the pointer is at rest, so that the wires stay in sight.

## Select

With no tool running, click an object to select it: a plain click **replaces** the selection, and
a click anywhere inside a symbol picks it, also where another symbol's text prints over it. **Shift+click** adds an object, or takes out one already
selected. A click on empty paper clears the selection. To select several at once, **press and drag**
a box on empty paper (left to right: what is inside it; right to left: what it touches); it replaces
the selection, and with Shift held it adds instead.

**Filters**, the funnel in the bottom bar (also View ▸ Panels ▸ **Filters**), sets what clicks, boxes and Ctrl+A take:
symbols, wires, texts, shapes and cables, each with a tick and an **Only** beside it. While a kind is left out the funnel is
lit and says so (`Only: Wires`, `Without: Texts`), and a click goes through that kind to what lies beneath. The filter
stays on from page to page until **All** is pressed or ECAD is closed. A tool that asks for one certain object still
finds it.

## Move, turn, copy, delete

Keys act on the selection while the pointer is over the page and nothing prompts:

| Key | Does |
| --- | --- |
| Del | Delete |
| R | Rotate: click the point to turn about, then type the angle (`90`) and Enter, or click it |
| X | Swap left and right of the selection where it stands, as **Mirror X** in Draw ▸ Modify does; **Mirror Y** beside it swaps top and bottom. To mirror in a line you give by two points, use **In a line** there |
| G | Grab: move the selected symbols and have their wires follow |
| Ctrl+C, Ctrl+V | Copy, paste |
| Ctrl+D | Duplicate |
| F2 | Edit the selected device's tag: the command line asks for the new tag at once (with no device selected it says so) |
| Ctrl+Z, Ctrl+Y (or Ctrl+Shift+Z) | Undo, redo; also while a tool runs |
| Ctrl+S | Says in the bottom bar how the work is kept; it saves by itself ([Saving](saving.md)) |

A copied device takes the next free tag and has the same parts. Its symbols copied together are one new device; a symbol
copied by itself is a device of its own.

A copy can be pasted onto another page of the project: open the page, then Ctrl+V. Symbols, the wires between them, texts and
images all come. A device with no location or function of its own takes that page's, as one placed there does; one that has
another keeps it, and the command line asks whether to move it.

To move, select the objects and press **M** or **Move** on the ribbon (or right-click for **Move**, on the wheel of several
objects), then give a base point and a second point. The end of a wire attached to a moved
connection point follows it and the rest of the wire stays as drawn, so a wire can end up slanted. That goes for a reference
arrow's wire too.

To move symbols and reference arrows with their wires, select them and press **G**, or use **Grab** in Draw ▸ Modify, then give the same
two points. The wires are drawn again as you go: straight where they can be, with square corners, and round other symbols where
there is room. Every wire stays joined, also at a T, and keeps its type, its number and what you typed on it. The wires still run
between the same terminals [in the same order](wires.md#draw-a-wire), unless the lines come to meet in another order than before.

**With the mouse:** press on a symbol or a reference arrow, drag, and let go where it is to stand. This is Grab with the button held: the same wires, the same snaps,
and one step to undo. It need not be selected first.

- **Several:** select them, then drag one of them: all that is selected goes. A symbol that is not among the selected goes alone.
- **Esc** or the right button while you hold it, or letting go off the page, leaves everything where it was. So does a place Grab refuses, and the line over
  the page says why.
- **While you hold it** the box by the pointer has the distance and the angle, clear of the symbols and wires that move. Type in it
  to give them.
- A click without moving still only selects. With Shift or Ctrl held nothing moves.
- A drag that starts on empty paper draws the selection box, and one on a wire or a text moves no symbol. While a tool runs, a press
  answers the tool.
- A device you drew yourself from lines is moved with **G** or **M**.

To slide a symbol along its wires without bending them, use [Scoot](wires.md#scoot).

## Trim, line up, copy in rows

Draw ▸ **Modify** has the edit tools. Each works on wires and symbols as well as on plain lines, and each is one
step to undo.

- **Trim** takes off the part you click, up to the lines that cross it. The dot of a T is no line to trim to: the wire that ends
  there is. A wire keeps its number and the ends you leave.
  A piece cut out of the middle leaves a line at each side, to finish or to join again.
- **Extend** brings an end on to the next line.
- **In a row** and **In a column** bring the selected symbols to the height of the leftmost, or under the topmost.
  Their wires follow as with Grab. It is refused when two would land on each other.
- **Array** copies what is selected in rows and columns, or round a circle. A copied device is a new device with the next free tag,
  as Duplicate makes it.
- **Tidy wires**, in Draw ▸ Wire, draws the selected wires again, clear and with fewer corners: see [Wires](wires.md#tidy-wires).
- **Match** gives other wires the type, size and colours of one, or other texts the style of one. A number, a tag or
  the words themselves are never copied.

**Lock in place** keeps a symbol where it is: right-click it and hold the pointer over **Rotate**, press **Lock** in Draw ▸ Modify, or switch **Lock** on in its
card, under Placement. Move, Grab, Align and Array leave it there and say so. It can still be wired and edited. **Unlock** is in the same place.

## Fills, and what lies on top

Select a closed polyline, a rectangle or a circle, or several, and open **Device properties**. **Fill** gives them one colour
(**Solid**), **Lines** at 45 degrees or **Dots**, with a colour and, for lines and dots, their spacing in mm on the page.

A fill lies under the whole drawing, so it hides nothing: a grey area behind part of a circuit stays readable. **Bring to front**
puts the shape in front of the symbols, wires and texts, and its fill then covers them; **Send to back** puts it behind
everything. These two also work on lines, arcs and texts selected with others. The page, the PDF, a print and a DXF show the
same. In black and white a solid fill prints as a grey. Trunking and cut-outs on a panel layout page are filled the same way:
see [Fills on a panel layout](panel-layout.md#fills-of-trunking-and-cut-outs).

## Measure

**View ▸ Distance** (Q) measures from one point to another: click the two points. **View ▸ Area** (Shift+Q) measures an area:
click its corners, then press Enter; at the first corner, **Object** takes a circle or a closed line by a click, and **Add area** and
**Subtract area** keep a total, such as a plate less its holes. Clicks snap as they do for a line.

A distance is drawn as you go: the line, its level part and its upright part, dotted in blue, each with its length on it, in the
project's length unit. A line that is itself level or upright has the one length. The bottom bar says the same: `Distance 45.28 mm,
horizontal 40, vertical 21.21`. **Multiple points** adds up a line through several, and that total and an area show beside the pointer.
The value stays after the last click, until you begin the next measure or press Esc. On a panel layout it is the true size, whatever the
page's scale. Nothing is drawn and nothing is recorded, so it works in a project open read-only too.

A length you type is read the same way. On a panel layout, at any scale, `500` typed for a line, a move, a circle's radius or an
offset is 500 mm on the plate, and the values beside the pointer are the plate's own. On every other page a length is the
paper's. The height of a text and the thickness of a line are always the printed size.

## Other keys

| Key | Does |
| --- | --- |
| Ctrl+1 … Ctrl+9, Ctrl+0 | The workspaces, in switcher order (Draw, Devices, Terminals, PLC, Wiring, Panels, Calculations, Simulation, Library, Release) |
| Ctrl+N, Ctrl+O, Ctrl+, | New project, Open project and Settings, as in **File** and the gear |
| Ctrl+P | [Print](publish.md#print-on-paper) the page shown, or in Release the ticked pages |
| Ctrl+Space | Search pages, tags, symbols and actions; Enter or a click runs an action on the selection or starts its tool; Esc closes it |
| Ctrl+F | Find and replace in the notes and texts on the pages |
| Ctrl+/ | Open or close the command window (the Text panel) |
| PgUp, PgDn | The previous or next page of the workspace, Draw or Panels (a report's sheets in turn) |
| Alt+Left, Alt+Right | Back and forward over pages and workspaces (in a list of locations or functions they [move the entry](locations.md#move-an-entry)) |
| F3, F4 | The [previous or next check](checks.md), in every workspace |
| F | Fit the whole sheet, frame and title block, between the panels at both sides, as View ▸ Fit does (wherever the pointer is) |
| Q, Shift+Q | [Measure](#measure) a distance or an area |
| Shift+F | Fit what is selected, as View ▸ Zoom to selection does |
| ], [ | Fold the panels that stand on the right, or on the left; again: open the ones that were open |
| Ctrl+=, Ctrl+- | Make the whole interface larger or smaller (Ctrl+Shift+0: the system's size); kept for next time |
| Esc | Close the wheel or an open list; clear the selection |

Single-letter keys count only while no text field has the keyboard, and, but for F, only while the pointer is over the
page or the title bar. **Settings ▸ Shortcuts** lists every key, and **Change**, **Add** and **Reset** rebind it: press the new key (Esc cancels); a key another row has is refused and says which. **Restore this page's defaults** gives all of them their defaults again. Ctrl+=, Ctrl+- and Esc are fixed. The changes are a program setting for this computer, kept in `keys.json` in the settings folder (`%APPDATA%\ECAD` on Windows), which can be edited by hand: `{"format": "ecad-keys/1", "keys": {"search": ["Ctrl+Space", "F9"]}}` lists only the keys that differ from the default; an empty list unbinds. A project never holds them.

## The canvas

- **The sheet.** A page opens fitted, frame and title block in view. After that it keeps the zoom
  you leave it at. The bottom bar has **Fit**, zoom out, the zoom % and zoom in. − and + go to the next
  zoom step (… 50, 67, 75, 100, 125, 150, 200 … %); click the % to type a zoom and press Enter.
- **Zones.** The frame numbers its columns across the top and letters its rows down the sides.
  References read page, then zone (`2/B5`); see [Pages](pages.md) for other styles.
- **Theme.** The bottom bar's theme button lists **Auto**, **Light**, **Dark** and **Full dark**. The page goes with the
  theme: white in Light and Dark, dark in Full dark. It changes the screen only: PDFs and prints are always on white.
  See [Themes](#themes).
- **Markers.** Drawn over the page at a fixed screen size and never printed: a connection point
  is a ring, an attached wire end a green dot, a loose end a grey square, a warning a triangle
  with "!", an error a disc with "!", and a provisional tag a dotted underline.
- **Wire colours.** A wire with a colour is drawn in it; one of two or three
  colours (`GN/YE`) in the first with dashes of the others. See [Wires](wires.md).
- **Page text** uses Barlow Semi Condensed; heights are cap heights.

## Themes

| Theme | The window | The page on screen |
| --- | --- | --- |
| **Light** | Light | White |
| **Dark** | Dark blue-grey | White |
| **Full dark** | Near black | Dark |

- **Settings ▸ Appearance** shows a picture of every theme, in the theme's own colours. A click on a picture tries it. **Light** and
  **Dark** under it make it your light or your dark theme; any theme can be either. The arrows at the ends go along the
  pictures when there is no room for all.
- **Use now**, above the pictures, picks your **Light** theme, your **Dark** one, or **As the computer**. None of the three is lit while
  you try a theme that is neither of yours.
- **As the computer** (**Auto** in the bottom bar) follows the computer: when it turns dark, ECAD does too, while it runs. Settings and
  the button's tip say what the computer is now. A computer that does not say whether it is light or dark is taken as light, and
  that is said too.
- **The sun or moon at the top right** switches between your light theme and your dark one. A click on it while ECAD follows the
  computer stops that.
- **The theme button in the bottom bar** picks any theme. It does not change your light and dark themes. All of this is kept for this
  computer, not in the project.

## Limits

- Rotate by mouse and key turns in steps of 90°; other angles go through the JSON form
  (`"rotation"` on `place`).
- Tab does not cycle through connection points under the cursor. A typed point attaches only when
  it is exactly a connection point's point.
- Markers are drawn only in the main drawing area.

## The command window

**Ctrl+/** opens the Text panel over the panels on the right. Its **Commands** tab holds the command window:
the **ECAD command** field, **Run**, and the reply under it, plus the read-only developer tools.

- Type a command's name alone (`wire`, `addconnectionpoint`) to start its prompts, as its tool
  does.
- Type `name {json}` to run its JSON form with no prompts, as scripts and agents do:
  `wire {"points":[[0,0],[40,0]]}`.
- Plain drawing commands work too (`line 0,0 40,0`, `move`, `u`, `redo`).
- Each command's parameters are described in [Agent commands](../agents/commands.md).
- Some actions (Set property, Add to cable, Delete electrical object, Rename pin…) put an editable
  line here with the selected object's ID filled in. Replace each `<placeholder>`; a line that
  still holds one is refused, never run.
- `ui.theme auto|light|dark|full-dark` picks the theme from here; `ui.theme default full-dark` makes one your light or dark
  theme, by its own kind, and `ui.theme default full-dark light` says which; `ui.theme` alone says which are set.
- `drawtable {"at": [20, 200], "columns": [30, 60], "rows": [8, 8], "cells": [["Rev", "Change"], ["A", "First issue"]]}` draws a
  [table](#tables); `height` sets its texts' height.
