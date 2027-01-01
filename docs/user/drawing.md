# Drawing

How to pick a tool, answer it, and select, move and change what is on the page. What each tool makes has its own guide:
[Devices](devices.md), [Wires](wires.md), [Cables](cables.md), [Terminal strips](terminal-strips.md), [Locations](locations.md).

- **Start a tool:** press its button on the ribbon, or its key.
- **Answer it:** click, or type; the line over the page says what it asks.
- **Do something with a thing on the page:** right-click it.
- **Stop:** Esc.

## The ribbon's tools

Draw has a tab for each kind of work. **Home** has what is used all day. What is on two tabs is the same tool.

| Tab | Its buttons |
| --- | --- |
| Home | Device, Terminal, PLC slot, Connector; Wire, Multi-wire, Add reference; Cable, Cable view; Number wires, Align; Move, Scoot, Rotate; Text, Location, Function |
| Place | **Symbols:** Device, Connector, Link symbols. **Terminals:** Terminal, Across wires, Jumper bar, Accessory, Swap top and bottom, Reorder strip, Renumber, Terminal manager. **PLC:** PLC slot, Nodes and slots, Detail page, Slot…, Channel…, Outline |
| Wire | **Draw:** Wire, Multi-wire, Bridge. **References:** Add reference, Go to reference. **Potential:** Potential line, Make busbar. **Join:** Join, Connect, Disconnect. **Order:** Wire order, Turn, Dot / Angle. **Tidy:** Tidy wires |
| Cable | **Draw:** Cable, Join. **Look:** Cable view, As text, As a slash. **Cores:** Core labels, Add to cable, Take off cable, Twist or screen. **References:** Add reference, Go to reference |
| Number | **Wires:** Number wires, This page only, Renumber all, Edit number, Copy number. **Keep:** Fix number, Free number, Take numbers off, Not used. **Position:** Align, Above / Inline. **Devices:** Renumber devices |
| Modify | **Move:** Move, Grab, Scoot, Rotate. **Mirror:** Mirror X, Mirror Y, In a line. **Lines:** Trim, Extend. **Align:** In a row, In a column, Array. **Symbol:** Lock, Unlock, Match, Edit |
| Annotate | **Text:** Text, Move text, Show or hide, Find and replace. **Boxes:** Location, Function, Outline. **Draw:** Line, Polyline, Rectangle, Circle, Arc, Cloud. **Insert:** Image, Background |

**Pages**, **Check** and **View** follow. **Pages ▸ Project info** has the project's name, number, customer and the rest of the title block. A
report page has one tab, **Report**, in place of the seven above. In a narrow window a group shows a small arrow or becomes one button: click
it for the rest.

**The keys of the tools:** **A** Device, **N** Terminal, **W** Wire, **B** Bridge, **H** Add reference, **C** Cable, **M** Move, **R** Rotate,
**T** Text, **L** Location, **V** select, **D** the drawing tools. **D**, **T** and **C** start the tool of their kind used last; press again to
step to the next one.

## Tools and prompts

![Drawing a wire: the line over the page asks for the next point and says what a click will join](../images/guides/drawing-prompt.png)

- **What it asks** stands in the line at the top of the page, with what a click will join (`joins A1 of -K01`) and what **Esc** does next. Beside
  the pointer stands what a click there would do (`-> 3 wires`), in red when it is refused.
- **Answer** with a click, or type a point (`40,10`, or `@40,0` from the last one) or an option's first letter, and press Enter.
- **Finish a step:** Enter, Space or a right-click.
- **Go back:** Esc cancels what is not done yet; in Wire and Multi-wire it takes back one click at a time, as Ctrl+Z does in any tool.
- **A refusal** says what and why, with **Show it**. It stays until you dismiss it or go on.

### The tool card

What a tool asks besides a click is in its **card**: its options, its settings and a field for what you type. There is one card for every tool,
always in the same place. (**Device** asks most in the panels beside the page: [Place a device](devices.md#place-a-device).)

- **Move it:** drag it by its head, or pick a corner under **…**. **View ▸ Panels ▸ Reset layout** puts it back.
- **Make it larger:** drag the corner at its foot; double-click the corner to fit it again. Each tool keeps its own size.
- **Type** without a click into the card. Click into a field to change its text.
- **Enter** and **Cancel** do the same as the keys Enter and Esc.

### Snap, Grid, Ortho and Points

The switches are in the bottom bar and in **View ▸ Display**. A click turns one on or off; rest the pointer on it in **View ▸ Display** for
its settings.

| Switch | What it does |
| --- | --- |
| **Snap** | Off, **Snap to grid** or **Own spacing**. To start with, Snap and Grid share one spacing, 5 mm |
| **Grid** | Shown or hidden, as **Dots** or **Lines**, with its spacing and major lines |
| **Ortho** | 90° only, 45° steps, or free |
| **Points** | The green rings on the connection points, all the time. Off, they show under the pointer and while a tool uses them. They never print |

ECAD's own tools always snap to connection points.

## Select

- **One:** click it, anywhere inside a symbol. It replaces what was selected.
- **Several:** drag a box from an empty place. Left to right takes what is inside it, right to left what it touches.
- **Add or take out:** Shift+click, or Shift and a box.
- **None:** click an empty place, or press Esc.
- **Only some kinds:** the funnel in the bottom bar, **Filters**: symbols, wires, texts, shapes and cables, each with a tick and **Only**.
  While a kind is left out the funnel is lit, and a click goes through that kind to what lies under it. **All** ends it, and so does
  closing ECAD.

Selecting a symbol draws a dashed outline round the device's other symbols on the page. With no tool running, rest the pointer on a thing
and a tooltip names it.

## The wheel

![The wheel of a coil](../images/guides/drawing-wheel.png)

With no tool running, right-click a thing. Click a slot, or press, move and release over one. Esc closes the wheel. A greyed slot says why
when you rest on it, and one with a small mark has a list of more.

A slot means the same on every wheel:

| Slot | Does |
| --- | --- |
| Top | Edits its tag, number, name or text |
| Right | Goes to what it relates to |
| Bottom right | Shows its row in the list it is in |
| Bottom | **Properties**: opens the right panel on it |
| Bottom left | Deletes it, or hides a tag or a wire's number |
| Left | **Scoot** along its wires; **Move** on a panel layout; **Print…** on an empty place |
| Top left, top right | What is its own |

What is on the wheel of each thing is under [The wheel of each thing](#the-wheel-of-each-thing).

## Move, turn, copy, delete

**With the mouse:** press on a symbol or a reference arrow, drag, and let go. Its wires follow. Several go together when they are selected first.
Type while you hold it to give the distance and the angle. Esc or the right button leaves everything where it was.

| Key | Does |
| --- | --- |
| G | **Grab**: move what is selected by two points, with its wires drawn again, square and round other symbols where there is room |
| M | **Move**: by two points too, but only the ends of the wires follow, so a wire can end up slanted |
| R | **Rotate**: click the point to turn about, then type the angle (`90`) and Enter, or click it |
| X | **Mirror X**: swap left and right where it stands. **Mirror Y** and **In a line** are in Draw ▸ Modify |
| Del | Delete |
| Ctrl+C, Ctrl+V | Copy, paste; also on another page |
| Ctrl+D | Duplicate |
| F2 | Edit the tag of the device |
| Ctrl+Z, Ctrl+Y | Undo, redo; also while a tool runs |

- **To slide a symbol along its wires** without bending them, use [Scoot](wires.md#scoot).
- **No wire changes when things move:** every wire stays joined and keeps its type, its number and
  [its order](wires.md#the-order-they-are-wired-in).
- **A copied device** takes the next free tag and has the same parts. Its symbols copied together are one new device; a symbol copied by
  itself is a device of its own. One with no location or function takes those of the page it is pasted on; one that has another keeps it, and
  ECAD asks whether to move it.
- **To keep a symbol where it is:** press **Lock** in Draw ▸ Modify, or right-click, **Rotate ▸ Lock in place**. Move, Grab, Align and Array leave it
  there and say so; it can still be wired and edited. **Unlock** is in the same places.

## Trim, line up, copy in rows

In Draw ▸ **Modify**. Each works on wires, symbols and plain lines, and is one step to undo.

- **Trim** takes off the part you click, up to the lines that cross it. The dot of a T is no line to trim to: the wire that ends there is.
- **Extend** brings an end on to the next line.
- **In a row** and **In a column** bring the selected symbols level with the leftmost, or under the topmost. Their wires follow. It is refused
  when two would land on each other.
- **Array** copies what is selected in rows and columns, or round a circle. Each copied device is a new one.
- **Match** gives other wires the type, size and colours of one, or other texts the style of one; never the number or the words.
- **Tidy wires**, in Draw ▸ Wire, draws wires again with fewer corners ([Tidy wires](wires.md#tidy-wires)).

## Notes and texts

1. Press **Text** (T), click, and type the words where they stand. Enter starts a new line.
2. Click beside the words, or press Ctrl+Enter, to finish. Esc leaves them out.

- **Change the words:** double-click the text.
- **Change how it looks:** select it. Device properties has its **Height**, **Width** and **Align**. With a width the lines wrap. A new text is as
  high as the project's **Free text** (**Settings ▸ Text and tags**, 2 mm at first).
- **Find and replace** (Ctrl+F, or Draw ▸ Annotate) looks in the notes and texts of every page. Tick the rows and press **Replace**: one
  step to undo. Tags and wire numbers are not looked in.

## Tables

- **A list that follows the project** (devices, cables, terminals): add it as a page with **New page**, one of the `Report:` types.
- **Any other table:** there is no table tool on the ribbon yet. Draw it with lines and texts, or [with a command](scripts.md#drawing-and-texts), which draws the same: plain
  lines and texts, not a table you can edit as one.

## Revision clouds

**Cloud** (Draw ▸ Annotate) draws a cloud round a change: by two corners, point by point, freehand, or round an object you pick.

- **The triangle** names the revision it marks: the next one to be issued when you drew it.
- **Older clouds** show and print too, unless you tick **Only this revision's clouds** in Publish, under **On every page**.
- [Clouds round what changed](releases.md#clouds-round-what-changed) draws them for you.

## Fills, and what lies on top

Select a closed line, a rectangle or a circle, or several, and open **Device properties**.

- **Fill:** pick **Solid**, **Lines** at 45 degrees or **Dots**, with a colour and a spacing. A fill lies under the whole drawing and hides nothing.
- **Bring to front** puts it in front of symbols, wires and texts, so that its fill covers them; **Send to back** puts it behind everything.
  Both work on lines, arcs and texts too.

Prints, the PDF and a DXF show the same; in black and white a solid fill is grey. On a panel layout, see
[Fills](panel-layout.md#fills-of-trunking-and-cut-outs).

## Measure

- **A distance:** press **View ▸ Distance** (Q), and click two points. The length, its level part and its upright part show on the page and in the bottom
  bar. **Multiple points** adds up several.
- **An area:** press **View ▸ Area** (Shift+Q), click the corners, then Enter. At the first corner **Object** takes a circle or a closed line. **Add area**
  and **Subtract area** keep a total, such as a plate less its holes.

Nothing is drawn or recorded. On a panel layout every length you measure or type is the true size on the plate, whatever the scale; on other
pages it is the paper's. The height of a text and the thickness of a line are always the printed size.

## The canvas

- **Zoom:** press **Fit** (F), − and + in the bottom bar; click the % to type one. Each page keeps its zoom.
- **Zones:** the frame numbers its columns and letters its rows. References read page, then zone (`2/B5`; [Pages](pages.md) has other
  styles).
- **Light or dark:** the theme changes the screen only ([Themes](#themes)).
- **Marks that never print:** a connection point is a ring, the end of a wire on it a green dot, a loose end a grey square, a warning a triangle
  with `!`, an error a disc with `!`, and a provisional tag is underlined with dots.

## Themes

| Theme | The window | The page on screen |
| --- | --- | --- |
| **Light** | Light | White |
| **Dark** | Dark blue-grey | White |
| **Full dark** | Near black | Dark |

- **Pick one:** the theme button in the bottom bar. **Auto** follows the computer.
- **Switch between light and dark:** the sun or moon at the top right.
- **Say which are your light and dark ones:** open **Settings ▸ Look**. A click on a picture tries a theme; **Light** and **Dark** under it make it yours.
  **Use now** picks one of the two, or **As the computer**.

PDFs and prints are always on white. Themes are kept for this computer, not in the project.

## Other keys

| Key | Does |
| --- | --- |
| Ctrl+1 … Ctrl+9, Ctrl+0 | The workspaces: Draw, Devices, Terminals, PLC, Wiring, Panels, Calculations, Simulation, Library, Release |
| Ctrl+Space | Search pages, tags, symbols and actions |
| Ctrl+N, Ctrl+O, Ctrl+, | New project, Open project, Settings |
| Ctrl+P | [Print](publish.md#print-on-paper) the page shown, or in Release the ticked pages |
| Ctrl+F | Find and replace |
| Ctrl+S | Says how the work is kept: it saves by itself ([Saving](saving.md)) |
| Ctrl+Shift+S | Save As: the project under a new name |
| Ctrl+/ | The [command window](#the-command-window) |
| PgUp, PgDn | The previous or next page |
| Alt+Left, Alt+Right | Back and forward over pages and workspaces (in a list of locations they [move the entry](locations.md#move-an-entry)) |
| F3, F4 | The [previous or next check](checks.md) |
| F, Shift+F | Fit the sheet, or what is selected |
| Q, Shift+Q | [Measure](#measure) a distance or an area |
| ], [ | Fold the panels on the right, or on the left; again to open them |
| Ctrl+=, Ctrl+-, Ctrl+Shift+0 | Make the whole interface larger, smaller, or the system's size |
| Esc | Close the wheel or a list; clear the selection |

**Change a key:** open **Settings ▸ Keys**, then **Change**, **Add** or **Reset**, and press the new key. A key another row has is refused.
**Restore this page's defaults** gives all of them back. They are kept for this computer.

**What has the keys:** the text box you type in, then a dialog that is open, then the part you clicked last. The keys for drawing work on the page once you
click it or start a tool; where the mouse points makes no difference. Copy, Paste, Delete and Duplicate act on the part you clicked last. Save As (Ctrl+Shift+S),
Undo, Redo and Ctrl with a number work everywhere but behind a dialog, and a text box keeps its own undo.

A line along its top edge and round both top corners marks the part that has the keys: a list, a panel, or the ribbon when it is the drawing. There is none where the window has only one part, or behind a dialog.
[Undo asks first](saving.md#getting-back-to-an-earlier-state) when the last change was made on another screen.

## The wheel of each thing

What is in brackets is in the slot's list.

| Object | Top | Top right | Right | Bottom right | Bottom | Bottom left | Left | Top left |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Device | Edit tag | Rotate (Mirror X, Mirror Y, Duplicate, Lock in place or Unlock). A PLC slot has Flip here | Go to contacts | Show row | Properties | Delete device | Scoot (Move, Grab) | Edit symbol, or Make symbol on a drawn device (what else can be done to it, such as Link symbols) |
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

A hidden tag or number comes back with **View ▸ Show hidden text**, whose texts have **Show** where the others have **Hide**, and from the
Properties of its device or wire. A page button in the bottom bar opens the page's wheel.

## Rare cases and limits

- **A drag** of a symbol that is not selected moves that one alone. With Shift or Ctrl held nothing moves. A drag on a wire or a text moves no
  symbol. A device you drew from lines moves with **G** or **M**.
- **Rotate** by mouse and key turns in steps of 90°.
- **A typed point** joins a connection point only when it is exactly on it.
- **A cloud** is one closed line once it is drawn: its arc size is not kept. Giving its revision another rev changes the cloud with it. Hidden
  clouds stay in the project.
- **A table** pasted or imported from another drawing is refused.
- **A computer that does not say** whether it is light or dark is taken as light.

## The command window

**Ctrl+/** opens a window where what the buttons do can be typed: [Commands and scripts](scripts.md#the-command-window). You never need it to draw.
