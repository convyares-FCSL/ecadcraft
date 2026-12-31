# Pages

A project is a book of pages. Each page has a number, a description, a type and a place in the book (in a
folder or not). Exactly one page is open in the drawing at a time. Some pages are **generated**: ECAD
draws their content from the project, and nothing on them is stored.

Words used here are in the [glossary](../reference/glossary.md).

## Find and open pages

- **The Page browser** (the first panel at the left of the page) lists the pages, by thumbnail or as a list (the
  two buttons beside the search). **Find a page** filters by number or description. A folder shows its name, its
  **Start number** (`–` while it has none) and a **+** for a new page in it; click a folder to fold it. Each page has the icon of
  its type, and the open page has a blue bar and a blue number. The panel can be pinned beside the drawing or float over it.
- **The page well** in the bottom bar shows the open page between `« ‹` and `› »`, the pages before
  it on the left and the pages after it on the right (its own folder's pages, the other folders
  folded), and **+** (**Add a page after this one**). Hovering a page button shows a preview with
  its number, description and folder.
- **Pick pages** as in any list: a click opens a page and picks it, Ctrl+click adds or takes off one, Shift+click picks the range.
  The pages picked are lit, and the Page browser's foot says how many they are. A drag, and **Move to folder** and **Delete…** in the
  right-click menu, take them all; **Duplicate** takes one page. A right-click on a page that is not picked picks it alone. Esc, or a click on the
  empty space under the pages, picks none.
- Keys in the Page browser: Up and Down move (with Shift, pick the range), Enter opens, F2 renames, Space previews. Alt+Up and Alt+Down move a
  page; dragging a row moves it too.
- A page's menu (right-click) has **Open**, **Rename**, **Page properties**, **Preview**, **New page here**, **New folder…**,
  **Move to folder**, **Duplicate** and **Delete…**. The wheel of a page's button in the bottom bar opens, renames and duplicates it too. **Preview** shows another page read-only, without leaving the one you are on.

Undo and redo bring the page they change to the front.

## Add, rename, number and move pages

**New page** is one small box, the same from every way in: **New page** in the Page browser's footer, a folder's **+**, **New page here** in the
menu of a page or a folder, **New page…** in the menu of the empty space, **Pages ▸ Page** in the ribbon (the key `S` while that tab shows) and the
**+** of the page well. It is filled in when it opens, so Enter alone makes the page. Esc leaves without one.

- **Number**: the next one of the folder chosen. It follows when you change the folder, until you type one. The first page of a folder
  takes its **Start number**; in a folder with `–` it goes on from the page before. A number in use is said under the field, and
  **Create** waits for another.
- **Description**: what the page is about. It has the keyboard, so type it straight away. Until you do, it is the type's name.
- **Type**: the page types to draw on, **Panel layout**, then the pages ECAD draws, each after its type (`Cover sheet: Contents`,
  `Report: Wire list`). A terminal plan or terminal strips also ask the **Strip**: all of them, or one. A panel layout asks the **Location**, with
  **New location…** to add one; a location that has its page shows it, and **Open page** goes there
  ([Panel layout](panel-layout.md#add-the-page)).
- **Folder**: that of the page you are on, or the folder whose **+** or menu you used. The page goes last in it. From the page well's **+** it goes right after
  the open page, unless you choose another folder.

A page that belongs to the other workspace waits there, and the next one you add with the page well's **+** goes after it, so pages stand in
the order you added them.

- **Rename**: F2 or double-click. A description is 1 to 200 characters.
- **Number**: double-click a page's number, or set **Number** in its page properties. A number is 1 to
  12 letters, digits or `_` (`105`, `105a`). A number another page has is refused. A page keeps its
  number when it moves, so references do not change.
- **Folders**: **New folder** in the Page browser's footer, a page's menu or the menu of the empty space under the pages. Drag
  pages onto a folder, or between two others: all that are picked go together, in one step. Folders nest up to 8 deep; inside a folder, pages come before sub-folders. Deleting a folder moves its pages up
  a level.
- **Start number and Renumber pages**: a folder row's menu has **Start number…** (`100`; empty clears)
  and **Renumber pages**, for that folder. A folder shows `Start number: 200`, or `Start number: –` while it has none, as a new folder
  does. **Pages ▸ Renumber** in the ribbon numbers the whole book in one step: from 1, each folder with a start number from it, and
  the pages of a folder with `–` on from the page before them, by the page number step in **Settings ▸ Text and tags**. After
  `200` and `201` in one folder, the next folder with `–` has `202` and `203`. Numbers are never rewritten until you press it
  and answer **Yes** to **Are you sure?**
- **Duplicate** a page: the ribbon's **Pages ▸ Duplicate**, a page's wheel or its menu in the Page browser. The copy goes
  right after the page, with the next free number and the same description, and opens. What is drawn on it is copied as
  [Paste](drawing.md#move-turn-copy-delete) does: each device takes the next free tag and keeps its parts, and the wires,
  texts and images come along. Cables, reference arrows, location boxes, device outlines and the background drawing are not
  copied, and the message says so. A copy of a report page or a terminal plan is one more view of it. A panel layout page is not duplicated.
- **Delete** the pages picked with **Delete…** in the menu. It names the pages and
  asks **Are you sure?**; **Yes** takes them with everything drawn on them. It is greyed while a panel layout page is picked with others (that page goes with its enclosure).

**Are you sure?** says what will change: **Yes** or Enter does it, **No** or Esc changes nothing. Typed commands and an agent's do not ask.

Each of these is one step of undo.

## Page kind and page type

Two things say what a page is:

- **Page kind** is where its content comes from. **Drawn**: you draw it. **Panel layout**: one enclosure, to scale. Any other
  page is generated, and its kind is what it shows: **Cover**, **Parts list**, **Terminal plan** and the rest. A page keeps
  the kind it was made with.
- **Page type** is how it looks and which rules it follows. It is **Type** in the page's properties, where you can change it. A
  generated page's names what it shows too: `Report: Wire list`.

## Page types

Every page has a type: **Cover sheet**, **Schematic**, **Network**, **Single-line**, **Panel layout**,
**Report**, **Plain**, or one the project adds. A type brings the page's sheet, frame, title block and
zones, and the scale a new panel layout page takes (built-in 1:4; `setstyle {catalogue: "page", id: "panel",
fields: {scale: "1:5"}}`). A page's own sheet still wins.

A page's type is its own, else its page kind's (a cover, revision history or contents is a Cover
sheet page; a BOM, terminal plan, cable schedule, PLC nodes, I/O list, I/O test sheet or network page is a Report page), else
Schematic. Change it under **Type** in the [page's properties](properties.md#a-page).

**File ▸ Settings ▸ Sheets ▸ Page types** lists the types with their frame, zones and page count
([which pages use which](#which-pages-use-which)). The right panel edits the selected type, with its sheet and title block. **+ Page type** copies it. **Checks and
references** off means the type's pages get no electrical checks, no cross-references and no device or
wire numbering; the built-in **Plain** type, for imported drawings and notes, has it off. The project's
own sheet is on **Frames**.

## Sheets, frames and zones

Each page sits on a sheet: the paper's bottom-left corner is the drawing's origin. The built-in sheet is
A3 landscape, with a frame whose columns are numbered `1`–`8` and rows lettered `A`–`F`, labelled on all
four sides. The zones run over the whole frame, title block included. References name these zones (see
[References](references.md)).

Sheets: A4 to A0, and the US sizes Letter (ANSI A), Legal, Tabloid (ANSI B) and ANSI C to E, each landscape or portrait
with its own grid (A2 is 12 × 8, A2 portrait 8 × 12), or a custom size of 210 to 2400 mm a side, each
with columns and rows numbered or lettered. Set the project's sheet in **Settings ▸ Sheets**, a type's in **Settings ▸ Sheets ▸
Page types**, or one page's in its page properties. Changing the grid changes
reference texts on every page.

A project may mix sizes: each page of a PDF is the size of its sheet, and a printer gets each on its own paper.
Generated pages lay out to the sheet they are on. On a sheet narrower than A3 a table's columns are as wide as
their texts need, a long text goes on in the next line, and the table takes more sheets. As commands:

```
pageprops {"sheet": "A4 portrait"}
projectprops {"sheet": "Letter"}
```

The frame and title block are derived: a click on a frame line selects nothing and says how to change it.

### Settings of the sheets

**File ▸ Settings ▸ Sheets** has a tab for each subject: **Frames**, **Page types**, **References**, **Contact tables** and **Cover**. It opens at the
tab you left it at, and what the search in Settings finds opens on its own tab. **Restore this page's defaults** is for all the tabs.

### Frames

**Frames** starts with a small picture of each frame, drawn as a page has it, with its size and its columns × rows;
**This project** is on the one your pages have. Click one to see its settings, beside a larger picture that follows what you type.
A click changes nothing in the project. Three are ready-made: **A4, 6 × 4**, **A3, 8 × 6** and **A2, 12 × 8**; a project whose sheet is of
another size has that one too. Frames of your own follow, by paper and name.

- **Use for this project** gives the frame to every page that has none of its own. The line under the heading says first how many pages
  change, and how many stay because they, or their page type, have a frame of their own. One undo takes it back.
- **New from this** makes a frame of your own, with a copy of the title block. No page has it until you use it.
- **Sheet** is **The project's**, which every page without a sheet of its own follows, or the frame's **Its own**. Below it are the paper,
  a size of the list or a width and height, and the columns and rows, each as numbers or **Letters**.
- **Margins**, the weights of the **Border line** and the **Inner lines** (always in mm), their **Colour** (left empty, they print black), **Labels on all sides** and **Centre marks** follow; for the
  built-in frame also **Block position**. **Reset** puts a value back.
- **Title block ▸ Edit in Library** opens the frame's own block in [Library ▸ Title blocks](#title-blocks).
- With a standard, **Change at** picks whether a change is the project's or the standard's.
- A line under the frame's name says which page types and pages use it: a change is drawn on them as soon as you leave the box, one step
  to undo, and Esc puts the old value back.
- A frame of your own can be renamed, promoted to the standard and deleted. **Delete** says where it is used and asks which frame
  those pages get instead.

A page takes a frame of its own in its [properties](properties.md#a-page).

### Which pages use which

**Settings ▸ Sheets ▸ Page types** has a row for each type of page (Cover sheet, Schematic, Report and the others, and your own): its **Frame**, which is
**The project's** or another you pick, its **Zones** and how many pages it has. The type picked is at the right with the rest of it: a sheet size or a
title block of its own is an exception to its frame, and its row says so under the frame.

## Texts of a page

**Page properties ▸ Texts shown** has a tick for each text beside the symbols of the page: the tag, the description, the manufacturer, the
location and the others, and the choice between **Tag** and **Full tag**. A tick holds for this page only, whatever the project says; a symbol can
still say otherwise ([show and hide text](styles.md#show-and-hide-text)). **Reset** gives the page the project's value again.

Typed: `showtext {"kind":"manufacturer","show":"no","page":"<id>"}`.

## Title blocks

The built-in frame's title block shows the project's and the page's facts: a revision table (newest at
the top), a logo box with the Company under it, Site, Project number, Project title, Customer, Status, Title, Drawing no.,
Rev, Function, Location, Size, and the Page, Next and Of counters. The values come from **Settings ▸ Project** and the
page's properties; nothing is drawn by hand, and a value left blank prints blank. Its rows, columns and number of revisions
are set in **Settings ▸ Sheets** ([styles](styles.md#what-a-printed-page-looks-like)).

**Settings ▸ Project** shows a picture of the title block of the page shown, with what it prints now, also while you
type. Each of the project's own fields is lit where it prints: click one to go to its box. A field that no title block of
the project has says so under its box; **Edit title block** opens the block in the editor below, to add it. On A4, Letter and Legal portrait there is no room for the revision table: the
block has the rest, **Rev** included, and a Revision history page lists the revisions.

**Library ▸ Title blocks** is the editor:

- The list at the left shows every title block with its picture: the project's own first, then the standard's when the project
  has one, then the built-in ones. The box at the top searches them by name. A click opens one; a dot after a name says it has
  changes that are not saved.
- Over the block are **Rename**, **Copy** and **Delete**; a right click on a title block in the list has them too, with **Use for this
  project** and **Promote to standard**. A copy is for the same paper and opens at once. A new name counts at once; other changes wait
  for **Save**.
- **Delete** asks when a page type or a page uses the block, or the project gives it to its pages: it names them, and says that they get the
  built-in one instead. One Undo brings the block back, and them with it.
- The mouse wheel zooms at the pointer and the middle button moves the view, as on a page. F, the middle button pressed twice or
  **Fit** above the block shows the whole of it; Shift+F shows what is selected; the zoom % beside **Fit** is typed over. Clicks,
  drags and the snap are the same at any zoom.
- **+ New** over the list, or **Title block** in the ribbon, asks for a name, what the new one starts from, picked by its picture (any
  title block of the list, or an empty one), and its paper: the project's, or another size. Without a name it is named by its paper.
- A built-in block stays as it is: in place of the tools is **Copy to edit**, which makes a copy of your own and opens it.
- **Import DXF** imports a block from a DXF at 1:1; its form opens over the list.
- Drag fields from the strip under the block onto it, or double-click one (project, page and revision fields, **Project
  field…** for a project property of your own, **Notice** for a text that says the same on every page, **Logo**). A field's **Filled from** (Properties) also offers
  the page's **User field 1** to **5** ([user fields](properties.md#user-fields)): a field with no name prints
  nothing. The tools are in the ribbon: **Draw** (Select, Line, Polyline, Rectangle, Circle, Arc, Text, Field, Logo) and
  **Modify**, with **Sample values** and **Snap** (to whole millimetres) switches. **Frame** sets the sheet the frame is
  drawn for. **Properties** at the right shows what is selected on the block.
- Edits go to a draft; **Save** writes one step and says how many pages it changes.
- The Draw and Modify tools, the keys and the grips are those of a page and of the
  [symbol builder](library.md#draw-a-new-symbol). **Line** and **Polyline** go straight across or up; Shift lets them slope. A line or a shape is
  **Thin** or **Thick** in Properties, and **Match properties** gives that, or a text's size and colour, to another.
- **Field** and **Logo** place by a box: drag it where the item goes (a plain click says so). A logo is a
  PNG or JPEG picture, kept with the project's [images](images.md#as-a-logo), or a drawing from a DXF; it is fitted to its box and keeps its shape.
  An empty logo box shows the project's logo.

A drawing-pack frame is made with these alone: a low block with a **revision table** whose columns are the project's
([Releases](releases.md): drawn, checked and approved, with their dates), the **Status** field in
red (a text's colour in Properties), **Page number**, **Next page** and **Total pages** for this/next/total, the
company and project fields, and a **Logo**. Its **Frame** sheet sets the grid too (`A3 letters numbers` for
lettered columns: see [References](references.md#how-a-reference-reads)).

Checks: **A value is cut in the title block**, **Title block fields this build cannot fill**, **Page
sheet differs from its frame's; the frame wins** (with **Clear the page's sheet**).

## Generated pages

ECAD never adds a generated page by itself: placing a PLC node, a terminal strip or a device adds none.
Add one with **New page** ([above](#add-rename-number-and-move-pages)), or with **Add to
project** on a list's ribbon, which adds that list ([From a list to its page](reports.md#from-a-list-to-its-page)). On **PLC ▸
PLC** it opens a box on PLC nodes, and asks:

- **Page**: the kind; any kind can be picked.
- **Strip**, for a terminal plan or terminal strips: all strips, or the one the page shows.
- **Folder**: no folder, a folder of the book, or **New folder…** with its name and **Start number**,
  filled in with the next free hundred above every page number in use (`01`, `100`–`155`, `600`, `700`
  offer `800`).
- **Page number**: the number the page will get there, which you may change. A new folder's first
  page takes its start number.

**Add page** runs one `newpage`, so an agent adds a page the same way:
`newpage {"generated": "plcrack", "folder": "<id>", "number": "800"}`, or with a new folder
`newpage {"generated": "plcrack", "new_folder": {"name": "PLC", "start": "800"}}`. A new folder and its page
are one step: one undo removes both.

The kinds:

| Kind | Shows |
| --- | --- |
| Cover | The project title, customer and site, Notes, Wire colours, Symbol legend, Revisions, Structure tags |
| Contents | Every page in book order with its Rev and Date (the book's newest issued revision), description and folder; a report's every sheet on a line of its own (its own number) |
| Revision history | The issued revisions, newest first, or oldest first with **Revisions page lists first** (`revisions.page.order`) |
| Parts list | The BOM, one block per location (see [Reports](reports.md)) |
| Terminal plan, Terminal strips | See [Terminal strips](terminal-strips.md#strip-pages) |
| Cable schedule | See [Cables](cables.md) and [Reports](reports.md#cable-schedule) |
| Device list, Terminal list | See [Reports](reports.md#device-list-terminal-list-and-io-list) |
| Connector plan | See [Reports](reports.md#connector-plan) |
| Cable types, Fuses | See [Reports](reports.md#cable-types-and-fuses) |
| Wire list, Wires between cabinets, Wire types | See [Reports](reports.md#wire-list-and-wire-types) |
| PLC nodes, I/O list, I/O test sheet, Network | See [PLC](plc.md#plc-pages-and-lists) |

Drawing on a generated page is refused, except on the cover: what you draw there (your own notes, an example built
from library symbols) is kept with the cover's blocks. A generated page that does not fit on one sheet continues on
more sheets of the same page. Each sheet is a page of the book: its own row in the Page browser (`401  Terminal plan`), its own
number and title block (the report's title, with no sheet count) and its own line in Contents; the page bar counts
it (`402 · 8 of 14`). One sheet shows at a time; PgUp and PgDn step through the sheets before moving to the page
before or after. Go-to from a list or Checks opens the right sheet.
Printing prints every sheet; a sheet's number in its Pages field (`401`) prints just that sheet, as any page.
Page numbers and the book's total count every sheet.

**The cover**: with nothing selected on it, Page properties shows **On this page** (a row per
cover block with its summary, **Edit…** and an on/off switch), **Generated pages** (Revision history and
Contents on or off: off removes the page, undo brings it back), under the page's own fields.
**Edit…** opens the table editor: Notes are typed (add, remove, reorder); Wire colours and Symbol legend
are generated rows you can hide, reorder or relabel; Revisions are read only here. The symbol legend lists
only the symbols placed. On screen each derived block has a dashed outline that does not print.

**Dates** print as **Dates print as** says (`print.date_format`: `iso` YYYY-MM-DD, `dmy` DD/MM/YYYY, `mdy`
MM/DD/YYYY). A revision also has the dates it was drawn, checked and approved, filled in when you
[release](releases.md#release). A title block shows them with the **Drawn date**, **Checked date** and **Approved date**
fields (the palette's **Drawn, checked, approved dates** drops all three). Name them in the revisions page's columns with your own headings,
`checked:Validated by, checked_date:Validation date, approved:Verified by, approved_date:Verified on`; a signature
or its date not given prints `---`.

### Drawing language

**Settings ▸ Standard ▸ Drawing language** (`print.language`: `english`, `german` or `french`) is the language the
project's pages and reports print in. It belongs to the project, or to its standard, and has nothing to do with the
language the app is shown in: work in English and give a German customer German drawings.

- It decides every word ECAD puts on a page: a report's headings and words ("No part chosen", "1 pack of 5"), the built-in
  title block's captions, the cover, the revision table, the terminal strips, the PLC pages and the panel layout. The page
  on screen shows the same words, as it is what prints. So does a report's CSV, and each file of a release.
- What a person typed stays as typed: a device's description, a potential's name, a frame or a heading of your own.
- A page ECAD named (**Terminal plan**, **Panel layout +CP1**) takes its name in the language, and follows it until you
  rename the page.
- A location or function shows its description in the drawing language, else the first there is
  ([Descriptions in more than one language](locations.md#descriptions-in-more-than-one-language)).
- PLC types (`DI`, `DQ`), colour codes, file names and what a command answers stay English. A word with no translation
  prints in English.

In the Command window: `setdefault {"key": "print.language", "level": "project", "value": "german"}`; `"level":
"standard"` sets it for the company standard.

Checks: **The cover's symbol legend does not show every symbol**, **The cover's notes are past 40 notes of
400 characters**, **Report pages run into another page's number**, **Page type not found**, **Folder start
number not read**, **A folder's page numbers run into another folder's**.

## Command window

```
newpage {"title": "Motor control"}
newpage {"type": "network", "after": "<page id>"}
newpage {"generated": "contents"}
newpage {"location": "+CP1"}            (a panel layout page: see panel-layout.md)
openpage {"page": "<page id>", "sheet": 2}
renamepage {"page": "<page id>", "title": "Supply"}
pageprops {"number": "105", "title": "Supply", "sheet": "A2"}
projectprops {"title": "Pump station", "drawing_number": "D-100", "sheet": "A3", "page_number_step": 1}
projectprops {"props": {"cover.notes": "..."}}
setdefault {"key": "front.cover.structure_tags", "level": "project", "value": "yes"}
newfolder {"name": "Schematic"}
folderprops {"folder": "<folder id>", "start": "100"}
renumberpages {}
movepage {"pages": ["<page id>", ...], "folder": "<folder id>"}
deletepage {"pages": ["<page id>", ...]}
duplicatepage {"page": "<page id>"}
titleblocks {}
```

`openpage` records nothing and works with writes off. `deletepage` takes any page with everything drawn on it, as
erasing all of it would: a device whose only symbols
were there goes, a device drawn on other pages too keeps them, and wires that ran on into the page end free there.
One step: Undo brings the page and all of it back. A panel layout page goes with its enclosure instead:
**Delete** in the Page browser [asks about the enclosure](panel-layout.md#delete-an-enclosure) (`deleteenclosure {"location": "+CP1"}`).

## Limits

- The thumbnails and the page well's preview are sketches of a page, not renders of it.
- The preview shows no connection point or wire-end marks and cannot be edited.
- Title-block texts are fitted by an estimate of their width, so a long value may be squeezed or cut a
  little early.
- An SVG file cannot be used as a logo.
- The editor's DXF prompts take the file from the system's Open dialog (**Choose…**).
