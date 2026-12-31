# Publish: print, PDF and DXF

Publish prints the project's pages, generated pages included, as one PDF: each page on its own
sheet with its frame and title block, in book order. The same pages can be exported as DXF, one
file per page, for another CAD program. Printing and exporting read the project and record
nothing. To issue a revision with its PDF and lists, use a release ([releases.md](releases.md)).

## Release ▸ Publish

Choose **Release** in the workspace switcher (Ctrl+0), or **File ▸ Print…**. Release opens on its **Publish** tab each time, whichever tab it was left on. The workspace's other tabs are **Revisions** ([Releases](releases.md)), **Labels** ([Labels](labels.md)) and **Checks** ([Checks](checks.md)).

- **The ribbon**: **Tick all** ticks every page again; **Changed only** ticks the pages that are not as they were in the last
  revision issued: those with a change on them, those added since, and each report whose content now differs (every
  sheet of it). With nothing changed the ticks stay, and the bottom bar says so. **PDF** and **DXF** export the ticked pages, as
  **Export PDF…** and **Export DXF…** at the right do, and show that format and its result there; they are
  greyed with the reason while no page is ticked or nowhere to write is typed. **New set**, **Duplicate**,
  **Rename** and **Delete** are for [output sets](#output-sets). **Print** opens the [Print window](#print-on-paper) on the ticked pages.
- **Left: output sets.** **Full booklet** is the whole book as the project prints; under it are the project's own sets,
  each with how many pages it has. Click one to show it.
- **Centre: every page** of the book, drawn from the project, with its number and name
  under it. **Group** in the header puts the pages under their **Folder**, under their page **Type** or under no heading
  (**None**), and is remembered on this computer. A heading says how many of its pages are ticked; click it to fold its pages away and again to bring them
  back. A folded page is printed as it is ticked, and pages print in book order whatever they are grouped by; each sheet of a report is a page of its own. **Untick a page to leave it out**; a report's first page has
  **All n pages** to tick or untick the whole report, and **Pages** in the header (`400-449`, **Tick only these**)
  ticks exactly the pages a range names. Click a page to preview it on the right.
- **Right: PDF or DXF** as tabs, and **Print…** beside the export button ([below](#print-on-paper)). For PDF: **Paper** (**Colour**, colour
  or black, **Line weights** and **Text weight**; the paper is each sheet's own size), **On every page** (the pending
  revision, the project's **Only this revision's clouds**, and the **Watermark** with its words and the **Print date**,
  [below](#watermark-and-print-date)) and **File** (the
  **Folder** and the **Name** to write; **Choose…** picks them in the system's Save dialog). **Export PDF…** prints the
  ticked pages. For DXF: **Colour**, **Text weight**, the DXF **Version**, **Explode symbols** and the **Folder** to write into (**Choose…** picks it); **Export DXF…**
  exports the ticked pages (below). **As it will print** shows the chosen page.

## Output sets

An output set is what one reader gets: the workshop, the customer, the site. It keeps which pages are ticked, PDF or DXF,
the DXF version and whether symbols are exploded, the colour, the line and text weights, its watermark and print date, what is drawn on its pages and whether a release
writes it. The sets are in the project, so everyone who opens it has them.

- **New set** (or **+** above the list) makes one with every page, printed as the project prints. Type its name in the
  header. **Duplicate** makes one from the set shown, or from what you ticked and chose in **Full booklet**.
- While a set is shown, each tick and each switch is written to it, one undo step each. There is nothing to save.
- **Watermark** and **Print date** are the set's own then: a customer's set can carry them while the project's pages do
  not. The watermark's words are the project's, the same in every set.
- **This set**: **Written by a release** puts its files in the release folder beside the whole book ([releases.md](releases.md#release)).
  **Wire labels**, **Location boxes**, **Link lines** and **Panel labels** can be switched off for its pages.
- A page you add later is in every set until you untick it there.
- Its PDF starts as the book's name with the set's behind it (`demo Customer.pdf`), and its DXF files have the set's name too.
- **Delete** removes the set, not its files; one undo brings it back.
- A set is no change to the drawing: it brings no pending marker and no watermark after an issue.

Publish starts with the set you had last in that project, on that computer. **Full booklet** is not a set: its ticks are
forgotten when you close the project. Each sheet prints on its own paper size, in a set as in the book.

The PDF is written to the file shown, chosen with **Choose…**. The file starts as
`export\<project>.pdf` in the project's folder, where `<project>` is the drawing number, else the
project file's name; the DXF folder starts as `export\DXF` there (in the folder for new projects
while the project has no file). The folder is made if it is missing. After an export the name and
folder stay as you left them. The result says how many sheets were printed (and how many were
generated pages), where, and the file's size.

## What prints

- Every sheet of every page in scope, in book order, with its frame and title block. A report page
  that runs onto several sheets prints all of them.
- **Black** prints everything in ink (a wire label still names the colour code), and the page previews show it so;
  **Colour** prints wire colours, a PE level's green and yellow and the colours of text styles. In black a PE level's
  green stripes print as an ink hatch and its yellow ones are left out. The default is the project's print setting.
- A missing value in a generated table prints as a black `?`, without the box that flags it on screen: no check
  highlight is ever printed or exported.
- **Text weight**: **SemiBold** prints sheet text as the screen draws it; **Regular** prints it in the font's
  regular face. It changes the PDF and DXF output only, and the app remembers the choice.
- What is drawn only on screen never prints: the marks of connection points, the agent's last-write
  outline, a selected change's outline, and hidden texts shown dimmed.
- Each PDF page holds only what lies on that page, so a book's file size grows with its sheets.

## Bookmarks and links

Every PDF has these; there is nothing to switch on.

- **Bookmarks** follow the page tree: the folders, then each page by its number and description. A report's further sheets are
  under its first. The page numbers a PDF reader shows are the project's own.
- **Click a reference to go to the place it names**: a reference arrow or a place written beside it, a contact's or a
  coil's reference (`2/B1`), a row of a contact table, a cable's or a connector's reference. The page opens at the symbol
  or arrow.
- **In the reports**: a page number or description in Contents opens that sheet; a place on a terminal plan or strip, in the
  I/O list and on the PLC nodes page opens at the symbol.
- **A device's tag in a parts list opens its Datasheet**, where its part has one, in the browser. Only `http://` and
  `https://` addresses are written.
- A reference to a page that is not in the same file (left out of the print, or in another volume) is plain text.

## DXF

**Export DXF…** writes one DXF file per ticked page into the folder you type (made if it is
missing), and one per sheet of a report page that runs onto several sheets. A file is named by the
project, then its page's number and description: `demo 01 Supply.dxf`; a continuation sheet by its own
number, `demo 401 Terminal plan.dxf`. Numbers are zero-padded to the same width (`01` … `10`), so
the files sort in book order. Names keep only letters, digits, spaces, `-`, `_` and `.`: brackets
are left out and any other character becomes `_` (`demo 05 Panel _CP1 3D.dxf`). A file of
the same name in the folder is replaced. Before anything is written, every file to be replaced is
checked: if one is open in another program that keeps others from changing it (a CAD program
showing the drawing, on Windows) or is read-only, nothing is written and the error names the file.
Close it and export again. The result line says how many pages and files were written, where, in
which version and how large.

Each file holds the page as it prints, at 1:1 in model space, with the sheet's
lower-left corner at the origin, in the project's unit (millimetres or inches):

- **Symbols** are blocks named by their symbol (`Coil`, `NO contact`), inserted where they are. Each has its device's tag
  as the attribute `TAG`, so a CAD program can list or edit it with the symbol. With **Explode symbols** on there are no
  blocks: every symbol is plain lines and text, its tag a text too, for a laser or a program that reads blocks badly.
- **PLC slots**: the tag of a slot drawn with its frame is text in the frame. Each edge of a slot is written once; a slot body
  under a frame is a block of its own, named `… (in slot)`.
- **Wires**, cable views, the frame, the title block and generated tables are lines and text.
- **Text** (connection point labels, wire labels, references, title block fields) is
  plain text in ECAD's text styles. The sheet font's styles name its font files:
  `BarlowSemiCondensed-Regular.ttf`, and `BarlowSemiCondensed-SemiBold.ttf` or
  `BarlowSemiCondensed-Bold.ttf` for bold (Bold when the whole family is installed where you
  export). The font is not in the file; install Barlow Semi Condensed (from the Google Fonts site,
  free under the SIL Open Font Licence) where the DXF is opened, or the program shows another font.
  A style in another font (a project or text kind set to another family) names the family, not a
  file.
- **Colour** works as in print: **Colour** keeps wire colours, PE green and yellow and text-style
  colours, everything else is ink (colour 7, black on white and white on black); **Black** writes everything, and every
  layer, in ink, cable views and frame labels too.
- **Layers** are ECAD's own, all on and unlocked. Line weights are on each line.
- What never prints is not written: the marks of connection points and hidden texts.

The version is DXF 2018 unless you choose another (2000 to 2013). Before 2007 a DXF holds text in
one code page: a character outside it (`Ω`, for example) is written as a `\U+03A9` code, which
CAD programs show as the character; a very old reader may show the code instead.

## Watermark and print date

Both are set in Publish, under **On every page**, and nowhere else.

- **Watermark**: off by default. With the switch on, a page that is not released has `DRAFT` across it, on screen, in
  print and in a DXF. It is light and lies under the drawing, so it never hides a line, and in the PDF it is text. The
  pages are released when the project is as its newest issued revision holds it: any change after that brings the
  watermark back on every page, until the next issue. A project with nothing issued has it on every page. Type other words
  in the field under the switch; empty it to have `DRAFT` again.
- **Print date**: off by default. On, each page's bottom margin says `Printed 2026-12-26` at its right, as **Printed
  dates** writes dates; on screen it is today. The same project then prints a different file on another day.
  `printbook {"date":"2026-12-26"}` prints with the day you give.

With **Full booklet** shown the switches are the project's: they show on the pages you draw on, and a release prints the
date (its pages are released, so they have no watermark). With an output set shown they are that set's. Typed, the project's
are `setdefault` with `print.draft`, `print.draft_text` and `print.date`, and a set's are `watermark` and `print_date` of
`outputset`.

## Print on paper

**Print** in Publish, **Ctrl+P** and **Print…** on the wheel of an empty place on a page open one window:

- **Pages**: the page in front (a report's sheet by itself), the pages ticked in Publish, the whole book, or an output set.
  From a page it starts with that page, from Publish with the ticked ones.
- **Printer**: those this computer has, its default first.
- **Paper**: **Each page's own size**, or one paper for all (A4 to A0, Letter, Legal, Tabloid, ANSI C to E).
- **Scale**: **True size**, **Fit to the paper**, or a **Percentage** (1 to 400). Choosing one paper for all starts fitted. True
  size is exact: 100 mm on the sheet is 100 mm on the paper.
- **Colour** or **Greyscale**: in greyscale, lines and texts are black, and fills and pictures keep how light or dark they are.
- **Copies** (1 to 99) and **Print on both sides**.

Under the choices the window says what the print will be, such as `24 sheets A3 on A4: 71 %`. When pages are larger than the
paper it names them: what lies outside the paper is not printed. **Print** says which sheet it is at, and **Cancel** stops it;
sheets the printer already has are its own system's to stop. Then the bottom bar says what went where: `24 sheets sent to
Office-A3`. An error of the printer's system is shown as that system says it.

The printer, paper, scale, colour and both sides you printed with last are kept on this computer; copies start at 1 each time.
The pages have their watermark and print date as in the PDF; line and text weights are Publish's, or the set's.

A book with several paper sizes goes to the printer in parts, one each time the paper changes, so it comes out in its order.
What a system does:

| System | How it prints |
| --- | --- |
| Linux, macOS | With the system's own `lp`, on any printer it lists. With no printer, or without `lp`, the PDF is made and opened instead |
| Windows | The program Windows opens PDFs with prints it, on the default printer: there is no list of printers here, and the paper, both sides and **Actual size** are set in that program. When no program prints PDFs, the PDF is opened instead |

A PDF opened that way, or handed to a program, stays in the system's temporary folder and is removed by a later print, a day or
more after. Every other print leaves nothing behind. A printer cannot print to the very edge of its paper: at true size what
lies in that margin is missing.

## Paper and large books

Each sheet is printed on the paper of its size, landscape or portrait, so one PDF may mix sizes. A custom size is
printed fitted on the smallest ISO A paper that holds it, and the result says so.

A book of any size is one PDF. To split it, set **Sheets in one PDF** in **Settings ▸ Lists and release**
(`print.sheets_per_file`): a longer book is then written as volumes, `name.pdf`, `name-2.pdf`, …, breaking between pages
where possible. A reference to a page in another volume is plain text; the page number it prints still tells you where
to look.

## Typed

`printbook {"path":"C:/tmp/demo.pdf"}` prints every page; `"scope":{"pages":"1, 3"}` a page list
(`100, 105-110`: a range runs in book order; a report's sheet is named by its own number, `401`), `"scope":{"folder":"<id>"}` a folder with its
sub-folders; `"colour":"mono"` (or `"colour"`), `"lineweights":false`, `"text_weight":"regular"` (default `"semibold"`). A page number that does not
exist is left out and named in the reply's notes. It records nothing.

`outputset {"name":"Customer","watermark":true,"left_out":[{"page":"<id>"}]}` makes an output set, and with `"set":"Customer"`
changes one; `"copy":"Customer"` starts from another's. `left_out` is the whole list (`sheets` for some sheets of a report,
from 0); `format`, `dxf_version`, `explode`, `colour`, `lineweights`, `regular_text`, `print_date`, `without` (`wire_labels`, `location_boxes`,
`link_lines`, `panel_labels`) and `release` are its settings. `outputsetremove {"set":"Customer"}` removes it.
`printbook {"set":"Customer"}` and `exportdxf {"set":"Customer"}` write its pages with its settings; what you give beside `set`
wins.

A file that is there is written over; `"replace": false` refuses instead. Without a `path`, `printbook` returns the PDF as data. An agent's or a
script's `path` lies in the folder it may write to, and is not written over without `"replace": true` ([The gate](../agents/mcp.md#the-gate)).

`print {}` says what printing would send and where (sheets, papers, scale, the printers, which pages are too large), and prints
nothing; `"send":true` sends it. `scope` (also `{"page":"<id>","sheet":0}` for one page or sheet), `set`, `colour`, `lineweights` and
`text_weight` are as for `printbook`; `printer`, `"paper":"A4"`, `"scale":"true"`, `"fit"` or a percentage, `copies` and `"both_sides":true`
are the window's. It records nothing. An agent sends only while it may change the project.

`exportdxf {"folder":"C:/tmp/dxf"}` exports every page as DXF; `scope`, `colour` and `text_weight` as for
`printbook`, `"version":"2013"` (`2000`, `2004`, `2007`, `2010`, `2013` or `2018`), `"explode":true` for symbols without blocks. It records nothing.
An agent cannot give a `folder`: without one, `exportdxf` returns each file as data.

## Limits

- The Print window has no preview: the pages are on the screen as they print.
- On Windows the printer is not chosen in ECAD.
- A DXF is a drawing, not a project: it holds no devices, connections or ids, and ECAD does not
  read it back as pages.
- In a DXF only a symbol's tag is an attribute, its other texts are plain; everything is in model space (no
  layouts); there is no DWG or binary DXF.
- The page a title block or a panel detail names is not a link.
- Pages print in book order only.
