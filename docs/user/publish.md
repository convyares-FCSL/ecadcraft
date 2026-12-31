# Publish: print, PDF and DXF

Publish prints the project's pages as one PDF, sends them to a printer, or writes them as DXF for another CAD program. It changes nothing in the
project. To issue a revision with its PDF and lists, use a [release](releases.md).

| To | Do this |
| --- | --- |
| Make a PDF | [Release ▸ Publish](#release--publish) |
| Print | [Print on paper](#print-on-paper) |
| Give the customer or the workshop only some pages | [Output sets](#output-sets) |
| Send the drawing to another CAD program | [DXF](#dxf) |
| Print DRAFT across the pages, or the date | [Watermark and print date](#watermark-and-print-date) |

## Release ▸ Publish

1. Choose **Release** in the workspace switcher (Ctrl+0), or **File ▸ Print…**. It opens on **Publish**, with every page ticked.
2. Untick the pages to leave out. Click a page to see it at the right, **As it will print**.
3. At the right choose **PDF** or **DXF**, the colour and the **Folder** and **Name**. The name starts as `export\<project>.pdf` in the project's
   folder; **Choose…** picks another.
4. Press **Export PDF…** or **Export DXF…**. The line under it says how many sheets were written, where and how large.

**Which pages**

- **Pages** in the header (`400-449`, **Tick only these**) ticks just those of a range; a report's first page has **All n pages**.
- **Tick all** and **Changed only** are on the ribbon. **Changed only** ticks the pages that are not as they were in the last revision issued: those
  changed, those added, and each report whose content differs.
- **Group** puts the pages under their **Folder**, their **Type** or no heading. A click on a heading folds it; its pages are printed as they are
  ticked, always in book order.

**How they print**

- **Colour** or **Black.** Black prints everything in ink; a wire label still names the colour, and a PE's green stripes are an ink hatch.
- **Line weights** and **Text weight**: **SemiBold**, as on the screen, or **Regular**. Bold text stays bold.
- **Only this revision's clouds** and the [watermark and print date](#watermark-and-print-date) are under **On every page**.
- **A missing value** in a table prints as a black `?`. What is only for the screen never prints: check highlights, the marks of connection points,
  outlines of a selection, hidden texts shown dimmed.
- **Paper:** each sheet has its own size, so one PDF may mix them. A custom size is printed fitted on the smallest ISO A paper that holds it, and the
  result says so.
- **A large book** is one PDF. **Settings ▸ Lists and release ▸ Printing ▸ Sheets in one PDF** splits it into volumes: `name.pdf`, `name-2.pdf`.

## Output sets

An output set is what one reader gets: the workshop, the customer, the site. It keeps which pages are ticked, PDF or DXF, and how they print. The sets
are in the project, so everyone who opens it has them.

1. Press **New set** on the ribbon, or **+** above the list at the left, and type its name in the header. **Duplicate** makes one from what is shown.
2. Tick its pages and choose how it prints. Each choice is kept at once.
3. Under **This set** tick **Written by a release** to have its files in the release folder ([Releases](releases.md#release)). **Wire labels**,
   **Location boxes**, **Link lines** and **Panel labels** can be left off its pages there.

- A page you add later is in every set until you untick it there.
- **Watermark** and **Print date** are the set's own; the watermark's words are the project's, the same in every set.
- Its files have its name: `demo Customer.pdf`.
- **Delete** removes the set, not its files. A set is no change to the drawing: it brings no pending marker and no watermark after an issue.
- **Full booklet** is not a set: it is the whole book as the project prints, and its ticks are forgotten when you close the project. Publish starts
  with the set you had last in that project.

## Print on paper

**Print** in Publish, **Ctrl+P**, and **Print…** on the wheel of an empty place on a page open one window:

- **Pages**: the page in front (a report's sheet by itself), the pages ticked in Publish, the whole book, or an output set.
- **Printer**: those this computer has.
- **Paper**: **Each page's own size**, or one paper for all (A4 to A0, Letter, Legal, Tabloid, ANSI C to E).
- **Scale**: **True size**, **Fit to the paper**, or a **Percentage** (1 to 400). One paper for all starts fitted. True size is exact: 100 mm on the
  sheet is 100 mm on the paper.
- **Colour** or **Greyscale**: in greyscale, lines and texts are black, and fills and pictures keep how light or dark they are.
- **Copies** (1 to 99) and **Print on both sides**.

Under the choices it says what the print will be, such as `24 sheets A3 on A4: 71 %`, and names pages larger than the paper: what lies outside is not
printed. **Cancel** stops it; sheets the printer already has are its own system's to stop. What you printed with last is kept on this computer, but
for the copies.

A printer cannot print to the very edge of its paper: at true size what lies in that margin is missing. A book with several paper sizes goes to the
printer in parts and comes out in its order.

| System | How it prints |
| --- | --- |
| Linux, macOS | On any printer the system lists, with its own `lp`. With no printer, or without `lp`, the PDF is made and opened instead |
| Windows | The program Windows opens PDFs with prints it, on the default printer: there is no list of printers here, and the paper, both sides and **Actual size** are set in that program. When no program prints PDFs, the PDF is opened instead |

A PDF opened that way, or handed to a program, stays in the system's temporary folder until a later print, a day or more after, removes it.

## Watermark and print date

Both are off in a new project. They are in Publish, under **On every page**: with **Full booklet** shown they are the project's, with an output set
that set's.

- **Watermark**: a page that is not released has `DRAFT` across it, light and under the drawing, on screen, in print and in a DXF. Any change after
  the newest issue brings it on every page, until the next issue; so does a project with nothing issued. Type other words under the switch; empty the
  field to have `DRAFT` again.
- **Print date**: `Printed 2026-12-26` in the bottom margin of each page. **Printed dates** sets how dates are written.

A release prints the date, and has no watermark: its pages are released.

## Bookmarks and links

Every PDF has these:

- **Bookmarks** for the folders, then each page by its number and description. The page numbers a PDF reader shows are the project's own.
- **Click a reference to go to the place it names**: an arrow, a contact's or a coil's place (`2/B1`), a row of a contact table, a cable's or a
  connector's reference.
- **In the reports**: a page in Contents opens it; a place on a terminal plan or strip, in the I/O list and on the PLC nodes page opens at the symbol.
- **A device's tag in a parts list opens its Datasheet**, where its part has one, in the browser. Only `http://` and `https://` addresses are written.

A reference to a page that is not in the same file, left out or in another volume, is plain text.

## DXF

**Export DXF…** writes one file for each ticked sheet, at 1:1, with the sheet's lower-left corner at the origin, in the project's unit. The **Folder**
starts as `export\DXF` in the project's folder. Choose the **Version** (DXF 2018 unless you pick 2000 to 2013) and:

- **Explode symbols** off: each symbol is a block named by its symbol (`Coil`), with its device's tag as the attribute `TAG`, so a CAD program can
  list or edit it. On: every symbol is plain lines and text, for a laser or a program that reads blocks badly.
- **Colour** keeps wire colours, a PE's green and yellow and the colours of text styles; everything else is ink. **Black** writes every layer in ink.

The rest:

- **File names:** the project, the page's number and its description, `demo 01 Supply.dxf`, with zeros in front so that they sort in book order.
  Characters other than letters, digits, spaces, `-`, `_` and `.` become `_`; brackets are left out.
- **A file of the same name is replaced.** If one is open in another program, or may not be written, nothing is written and the message names it:
  close it and export again.
- **The font is not in the file.** Install Barlow Semi Condensed (from the Google Fonts site, free under the SIL Open Font Licence) where the DXF is
  opened, or the program shows another font.
- **Before version 2007** a character outside the file's code page (`Ω`) is written as a code, `\U+03A9`, which CAD programs show as the character; a
  very old reader may show the code.
- **Layers** are ECAD's own, all on and unlocked. Wires, the frame, the title block and tables are lines and text. A PLC slot's tag is text in its
  frame, and the slot body under it a block of its own, `… (in slot)`.

## Limits

- The Print window has no preview: the pages are on the screen as they print. On Windows the printer is not chosen in ECAD.
- A DXF is a drawing, not a project: it holds no devices or connections, and ECAD does not read it back as pages.
- In a DXF only a symbol's tag is an attribute; everything is in model space (no layouts). There is no DWG or binary DXF.
- The page a title block or a panel detail names is not a link.
- Pages print in book order only.
- Typed commands are in [Commands and scripts](scripts.md#print-pdf-and-dxf).
