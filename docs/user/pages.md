# Pages

A project is a book of pages. Each has a number, a description, a type and a place in the book, in a folder or not. You draw on some pages; ECAD fills
others from the project, such as the contents and the parts list.

| To | Do this |
| --- | --- |
| Go to a page, or look at one | [Find and open pages](#find-and-open-pages) |
| Add, number, move, copy or delete pages | [Add, rename, number and move pages](#add-rename-number-and-move-pages) |
| Add a parts list, a contents, a terminal plan | [Generated pages](#generated-pages) |
| Change the paper, the grid or the border | [Frames](#frames), [Which pages use which](#which-pages-use-which) |
| Change the title block | [Title blocks](#title-blocks) |
| Fill in the cover | [The cover](#the-cover) |
| Print in German or French | [Drawing language](#drawing-language) |

## Find and open pages

- **Page browser**, at the left of the page, lists the pages as thumbnails or as a list (the two buttons beside the search). **Find a page** takes a
  number or a description. Click a folder to fold it; its **+** makes a page in it.
- **The bottom bar** has the open page between `« ‹` and `› »`, with the pages before it and after it, and **+** for a new page. Rest on a page there
  for its preview.
- **Preview**, in a page's menu, shows another page without leaving yours. Nothing can be changed in it.
- **Pick pages** as in any list: Ctrl+click adds or takes off one, Shift+click picks the range. The foot of the Page browser counts them. A drag,
  **Move to folder** and **Delete…** take them all; **Duplicate** takes one. Esc, or a click on the empty space under the pages, picks none.
- **Right-click a page** for its menu. **Right-click its button** in the bottom bar for its wheel, which opens, renames and duplicates it.

| Key in the Page browser | Does |
| --- | --- |
| Up, Down | Move; with Shift, pick the range |
| Enter | Opens |
| F2 | Renames |
| Space | Previews |
| Alt+Up, Alt+Down | Move the page |

Undo and redo bring the page they change to the front.

## Add, rename, number and move pages

### Add a page

1. Press the **+** of a folder or of the bottom bar, or **Pages ▸ Page** on the ribbon (**S** while that tab shows). **New page** is also at the foot
   of the Page browser and in its menus.
2. Type the **Description**. It has the keyboard; until you type, it is the type's name.
3. Change the **Type**, the **Number** or the **Folder** if they are not what you want.
4. Press **Enter**. Esc leaves without a page.

- **Number** is the next one of the folder, and follows when you choose another folder, until you type one. The first page of a folder takes its
  **Start number**. A number in use is said under the field, and **Create** waits for another.
- **Type** has the page types to draw on, **Panel layout**, then the pages ECAD fills, such as `Cover sheet: Contents` or `Report: Wire list`. A
  terminal plan or terminal strips also ask the **Strip**: all, or one. A panel layout asks the **Location**; for one that has its page, **Open page**
  goes there ([Panel layout](panel-layout.md#add-the-page)).
- **Where it goes:** last in the folder. From the bottom bar's **+** it goes right after the open page, unless you choose another folder.

### Rename and number

- **Rename:** F2 or a double-click. A description has 1 to 200 characters.
- **Number one page:** double-click its number, or type **Number** in its Properties: 1 to 12 letters, digits or `_` (`105`, `105a`). A number another
  page has is refused. A page keeps its number when it moves, so references do not change.
- **Number a folder:** right-click it, **Start number…** (`100`; empty clears it), then **Renumber pages**.
- **Number the whole book:** **Pages ▸ Renumber** on the ribbon. It counts from 1; a folder with a start number counts from that, and one with `–`
  goes on from the page before it. After `200` and `201`, a folder with `–` has `202` and `203`. The step between numbers is in **Settings ▸ Text and
  tags**.

Numbers are never rewritten until you press it and answer **Yes** to **Are you sure?**

### Folders

- **Make one** with **New folder** at the foot of the Page browser, or in its menus.
- **Drag** pages onto a folder, or between two others. Folders nest up to 8 deep; in a folder, its pages come before its folders.
- **Delete** a folder and its pages move up a level.

### Duplicate

**Duplicate** is on the ribbon, on a page's wheel and in its menu. The copy goes right after the page, with the next free number and the same
description, and opens.

- Each device on the copy takes the next free tag and keeps its parts. Wires, texts and images come along ([Paste](drawing.md#move-turn-copy-delete)).
- **Not copied:** cables, reference arrows, location boxes, device outlines and the background drawing. The message says so.
- A copy of a report page or a terminal plan is one more view of it. A panel layout page is not duplicated.

### Delete

**Delete…** in the menu names the pages picked and asks **Are you sure?** **Yes** takes them with everything drawn on them. A device drawn on other
pages too stays there; one whose only symbols were on the page goes. A wire that ran on to another page ends free there.

A panel layout page goes with its enclosure, and ECAD [asks about that](panel-layout.md#delete-an-enclosure). **Delete…** is grey while one is picked
together with others.

In **Are you sure?** Enter is **Yes** and Esc is **No**. Each change here is one step of undo.

## Page types

A type is how a page looks and which rules it follows: **Cover sheet**, **Schematic**, **Network**, **Single-line**, **Panel layout**, **Report**,
**Plain**, or one of your own. It brings the page's sheet, frame, title block and zones. Change it at **Type** in the [page's
properties](properties.md#a-page).

- **A page you never gave a type** has the one of what it shows: a cover, revision history or contents is a **Cover sheet**; a parts list, terminal
  plan, cable schedule, PLC or network page is a **Report**; anything else is a **Schematic**.
- **What a page shows** never changes: a drawn page stays drawn, a parts list stays a parts list. Its type can change.
- **A sheet given to the page itself** is used in place of the type's.
- **Single-line** is for a [single-line drawing](single-line.md): its own symbols, and lines that are no wires.
- **Plain** is for imported drawings and notes: its **Checks and references** is off. The pages of such a type get no electrical checks, no
  cross-references and no device or wire numbers.

**Settings ▸ Sheets ▸ Page types** lists them ([Which pages use which](#which-pages-use-which)). The panel at the right edits the one picked. **+ Page
type** copies it. A new panel layout page takes its scale from its type, 1:4 as built in.

## Sheets, frames and zones

The built-in sheet is A3 landscape. Its frame has columns `1` to `8` and rows `A` to `F`, on all four sides, and [references](references.md) name a
place by them: the zone. The zones run over the whole frame, title block included.

- **Sizes:** A4 to A0, Letter (ANSI A), Legal, Tabloid (ANSI B) and ANSI C to E, landscape or portrait, each with its own grid, or a size of your own
  from 210 to 2400 mm a side.
- **Set it** for the project in **Settings ▸ Sheets**, for a type in **Settings ▸ Sheets ▸ Page types**, or for one page in its Properties. Another
  grid changes the reference texts on every page that has it.
- **Mixed sizes** are fine: each page of a PDF is the size of its sheet, and a printer gets each on its own paper.
- **On a sheet narrower than A3** a table's columns are as wide as their texts need, a long text goes on in the next line, and the table takes more
  sheets.

The frame and title block are not drawn by hand: a click on one of their lines selects nothing and says how to change it.

### Settings of the sheets

**File ▸ Settings ▸ Sheets** has a tab for each subject: **Frames**, **Page types**, **References**, **Contact tables** and **Cover**. It opens at the
tab you left it at, and what the search in Settings finds opens on its own tab. **Restore this page's defaults** is for all the tabs.

### Frames

**Frames** starts with a small picture of each frame, with its size and its columns × rows. **This project** is on the one your pages have. Three are
ready-made: A4 with 6 × 4, A3 with 8 × 6 and A2 with 12 × 8.

1. **Click a frame** to see its settings beside a larger picture. This changes nothing in the project.
2. **Use for this project** gives it to every page that has none of its own. The line under the heading says first how many pages change, and how many
   stay because they, or their page type, have their own.
3. To change one, press **New from this**: a frame of your own, with a copy of the title block. No page has it until you use it.

| Setting | What it is |
| --- | --- |
| **Sheet** | **The project's**, or the frame's **Its own**. Then the paper, and the columns and rows, each as numbers or **Letters** |
| **Margins**, **Border line**, **Inner lines** | In mm |
| **Colour** | Left empty, the lines print black |
| **Labels on all sides**, **Centre marks** | On or off |
| **Block position** | For the built-in frame |
| **Title block ▸ Edit in Library** | Opens the frame's own block in [Library ▸ Title blocks](#title-blocks) |

- **A change is drawn at once** on the pages that use the frame, as soon as you leave the box. The line under its name says which. Esc puts the old
  value back; **Reset** gives the built-in one.
- **Change at**, when the project has a standard, says whether a change is the project's or the standard's.
- **A frame of your own** can be renamed, promoted to the standard and deleted. **Delete** says where it is used and asks which frame those pages get
  instead.

A page takes a frame of its own in its [properties](properties.md#a-page).

### Which pages use which

**Settings ▸ Sheets ▸ Page types** has a row for each type of page: its **Frame**, which is **The project's** or another you pick, its **Zones** and
how many pages it has. The type picked is at the right with the rest of it. A sheet size or a title block of its own is an exception to its frame, and
its row says so under the frame.

## Texts of a page

**Page properties ▸ Texts shown** has a tick for each text beside the symbols of the page: the tag, the description, the manufacturer, the location
and the others, and the choice between **Tag** and **Full tag**. A tick is for this page only, whatever the project says. One symbol can still say
otherwise ([Show and hide text](styles.md#show-and-hide-text)). **Reset** gives the page the project's value again.

## Title blocks

The title block fills itself in, from **Settings ▸ Project** and the page's properties. The built-in one is a strip over the
whole width of the frame. From the left it has:

- the revisions, the newest at the top, and under them the company's notice, such as who owns the drawing
- who drew, checked and approved the newest revision, and when
- the logo over the Company
- the Project title, Project number, Status, Customer and Site
- the page's Title, its Function, Location and Size, the Sheet (`2 of 14`, or the number alone where it is higher than the number of
  pages) and the Next one, the Drawing no. and Rev.

A value left blank prints blank. One that is too long goes on over a second line, and is made narrower only when two lines do not hold it.

**Settings ▸ Project** shows the title block as it prints now, also while you type. A field that prints is lit: click it to go to its box. One that no
title block of the project has says so under its box.

On A4, Letter and Legal portrait the block is higher, with all the same: the three newest revisions are over the rest. A Revision history page lists
them all. On A4 and Letter landscape, and on A3 and Tabloid portrait, there is no room for the
revisions.

The revisions have the columns Rev, Date, Description, Drawn and Approved. Another, such as Checked or ECR, is added in **Settings ▸ Lists and release ▸
Revisions** ([Revisions page](releases.md#revisions-page)).

The rows, the columns and the number of revisions of the built-in one are set in **Settings ▸ Sheets**.

### Make your own

1. Open **Library ▸ Title blocks** and pick one in the list at the left. The project's own are first, then the standard's, then the built-in ones.
2. A built-in block stays as it is: press **Copy to edit**. Or press **+ New**: give a name, what it starts from and its paper. **Import DXF** takes
   one drawn elsewhere at 1:1.
3. Drag fields from the strip under the block onto it, or double-click one. Draw the lines and shapes with the tools of the ribbon.
4. Press **Save**. It says how many pages change, and is one step of undo. A dot after a name in the list means that it has changes not saved.
5. Right-click it in the list and choose **Use for this project**.

**Rename**, **Copy** and **Delete** are over the block, and in the same menu with **Promote to standard**. A copy is for the same paper. **Delete**
names the page types and pages that use the block; they get the built-in one, and Undo brings it all back.

### The sheet it is shown on

The editor draws the block as it prints, with what it says of the page that is open. **Show on**, over the block, draws it on another paper: pick A4, or
ANSI B, to see what moves, what is narrower and what has no room there. It changes no page.

- What you move, draw or type is in millimetres on the paper shown. ECAD keeps it in the block so that it stands right on the others too.
- What the paper has no room for stays in the block. Pick a wider paper to see it again.
- A block that has another arrangement for narrow sheets, as the built-in one has for A4 portrait, shows that one there, and what you change is
  changed in that one alone.

### Columns and rows

The ruler over the block shows its columns, and the one beside it its rows, each with its size on the paper shown and where that comes from. `76 of 80`
is a column made narrower, as the paper has no room for all of it. Click one, and Properties has:

- **As drawn**: the size you type. What lies in it keeps its share of it, and what is beyond it moves along.
- **From Settings**: one of the title block's sizes in **Settings ▸ Sheets**. **Change in Settings** goes there.
- **Takes what is left**: what the others leave of the frame's width, or of the block's height. One column and one row can have that. A column can be
  **Left out below** a width, with all that is in it; the others then share the paper. On the ruler it stands at the side, with dashes round it, so that
  you can still pick it.
- **Split in two** and **Remove**. Nothing that is drawn is moved or taken away: a column that is removed becomes part of the one beside it.

A new block is one column and one row. Split them, then drag the edge between two on the ruler to a line of the block. An
edge beside a size from Settings stays where that size puts it.

### What a text looks like

Pick a field or a text on the block. In Properties, under **Style**:

- **Caption** of a field is **Its own**, which is printed in the language of the drawings, one that is **Typed**, or **None**.
- **Size** is a **Text style**, which follows the title block's text styles in **Settings ▸ Text styles**, or a **Height** of its own: one of those
  offered, or any that you type.
- **Lines at most** lets a long value go on over more lines before it is made narrower.

A revision table has as many **Rows** as Settings says, or as you type.

### Fields and tools

- **Fields** are those of the project, the page and the revision. **Project field…** is a project property of your own, and **Notice** a text that is
  the same on every page. A field's **Filled from**, in Properties, also has the page's **User field 1** to **5** ([User
  fields](properties.md#user-fields)); one with no name prints nothing. A new field has the caption of its own.
- **Field** and **Logo** are placed by dragging a box. A logo is a PNG or JPEG, kept with the project's [images](images.md#as-a-logo), or a drawing
  from a DXF. It is fitted to its box and keeps its shape. An empty logo box shows the project's logo.
- **Line** and **Polyline** go straight across or up; hold Shift to slope them. A line is **Thin** or **Thick**. **Match properties** gives that, or a
  text's size and colour, to another.
- **Sample values** fills the fields with examples, and **Snap** keeps to whole millimetres. **Frame** says for which sheet the block is drawn.
- **Zoom** with the wheel, move the view with the middle button. F or **Fit** shows the whole block, Shift+F what is selected. The other keys are
  those of a page and of the [symbol builder](library.md#draw-a-new-symbol).

**For a drawing pack** take a low block with a revision table that has the columns of the project ([Releases](releases.md)): drawn, checked and
approved, with their dates. Add **Status** in red, **Page number**, **Next page** and **Total pages**, the company and project fields and a **Logo**.
Its **Frame** sets the grid too, such as `A3 letters numbers` for lettered columns ([How a reference reads](references.md#how-a-reference-reads)).

## Generated pages

A generated page is filled by ECAD from the project, and follows it. ECAD never adds one by itself.

**Add one** with [New page](#add-a-page), or with **Add to project** on the ribbon of a list ([From a list to its
page](reports.md#from-a-list-to-its-page)). **Add to project** asks:

- **Page**: which kind.
- **Strip**, for a terminal plan or terminal strips: all, or one.
- **Folder**: none, one of the book, or **New folder…** with its name and **Start number**. It offers the next free hundred above every page number:
  `800` when the book goes up to `700`.
- **Page number**: the one it will get, which you may change.

A new folder and its page are one step of undo.

| Kind | Shows |
| --- | --- |
| Cover | The project title, customer and site, notes, wire colours, symbol legend, revisions and structure tags ([The cover](#the-cover)) |
| Contents | Every page in book order with its Rev and Date (the newest issued revision of the book), description and folder. Each sheet of a report has its own line |
| Revision history | The issued revisions, newest first, or oldest first with **Revisions page lists first** in Settings |
| Parts list | The BOM, one block per location ([Reports](reports.md)) |
| Terminal plan, Terminal strips | [Terminal strips](terminal-strips.md#strip-pages) |
| Cable schedule | [Reports](reports.md#cable-schedule) |
| Device list, Terminal list | [Reports](reports.md#device-list-terminal-list-and-io-list) |
| Connector plan | [Reports](reports.md#connector-plan) |
| Cable types, Fuses | [Reports](reports.md#cable-types-and-fuses) |
| Wire list, Wires between cabinets, Wire types | [Reports](reports.md#wire-list-and-wire-types) |
| PLC nodes, I/O list, I/O test sheet, Network | [PLC](plc.md#plc-pages-and-lists) |

- **You cannot draw on one,** except on the cover.
- **More than one sheet:** each sheet is a page of the book, with its own number, title block, row in the Page browser and line in Contents. PgUp and
  PgDn go through the sheets. Printing prints them all; a sheet's number under **Pages** (`401`) prints that one. The page numbers and the total count
  every sheet.

### The cover

With nothing selected on the cover, its Properties show:

- **On this page**: a row for each block, with a switch and **Edit…**. In **Edit…** you type the notes, and hide, reorder or relabel the wire colours
  and the symbol legend. Revisions can only be read there.
- **Generated pages**: Revision history and Contents, on or off. Off removes the page.

**File ▸ Settings ▸ Sheets ▸ Cover** has the rest, beside a picture of the cover as it prints:

- **Cover heading**, **Customer and site**, and the **Logo** at the left or the right.
- **Order of the blocks.** Each box of the list is one line of the cover. The arrows move a block up or down. **Beside the one above** puts it on
  that block's line, and **Share of the line** says how wide it is there: 2 beside 1 is two thirds. A share is 1 to 9.
- **The symbol legend always has a line of its own,** as it gives way where the page is full. Moved, it trades places with a whole line.
- **A block that is off** leaves its place empty beside the others on its line. A line with nothing on takes no room.
- **Put back** beside the heading puts back the order and the switches, in one step.

A click on a block in the list or in the picture lights it in both. Where the project has no cover yet, the picture has the frame of your first page.

What you draw on the cover yourself, such as notes or an example, stays with its blocks. The symbol legend has only the symbols that are placed. The
dashed line round a block does not print.

### Dates

**Dates print as**, in Settings, is YYYY-MM-DD, DD/MM/YYYY or MM/DD/YYYY.

A revision also has the dates it was drawn, checked and approved, filled in when you [release](releases.md#release). A title block shows them with the
fields **Drawn date**, **Checked date** and **Approved date**; **Drawn, checked, approved dates** in the strip places all three. On the Revision
history page they are columns, which can have your own headings ([Releases](releases.md)). A signature or a date not given prints `---`.

## Drawing language

**Settings ▸ Standard ▸ Drawing language** is the language the project's pages and reports print in: English, German or French. It belongs to the
project, or to its standard, and has nothing to do with the language you work in: work in English and give a German customer German drawings.

- **It changes every word ECAD puts on a page:** headings, "No part chosen", the captions of the built-in title block, the cover, the revision table,
  the terminal strips, the PLC pages, the panel layout, and the files of a release. The page on screen shows the same.
- **What you typed stays:** a description, a potential's name, a frame or a heading of your own.
- **A page ECAD named** (**Terminal plan**, **Panel layout +CP1**) has its name in the language until you rename it.
- **A location or function** shows its description in the language, else the first there is ([Descriptions in more than one
  language](locations.md#descriptions-in-more-than-one-language)).
- PLC types (`DI`, `DQ`), colour codes and file names stay English, and so does a word with no translation.

## Limits

- The thumbnails and the preview are sketches of a page. They show no connection points or wire ends.
- The width of a title block's text is estimated, so a long value may be squeezed or cut a little early. Checks says when one is cut. A text that
  may take several lines is measured.
- The columns, rows and text styles of a title block, and its arrangement for narrow paper, can't be changed in the editor yet. A copy of a block keeps
  them. A typed command sets them ([Commands and scripts](scripts.md#pages)), in the words of the [file format](../reference/file-format.md).
- An SVG file cannot be a logo.
- What Checks says about pages is in [Checks: pages](checks/pages.md), and typed commands are in [Commands and scripts](scripts.md#pages).
