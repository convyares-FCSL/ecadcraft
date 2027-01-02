# Checks: pages, styles and title blocks

What each check on pages, styles, title blocks and images means, in the order of the [list](../checks.md#pages-styles-and-title-blocks).
How they work is in [Pages](../pages.md) and [Styles](../styles.md). Every name and number in the examples is made up.

## Built-in symbols older than the library

**What it means.** The project keeps its own copy of each built-in symbol, and ECAD draws some of them another way now. The drawing is not
wrong, only older.

**The rule.** The built-in symbols the project uses whose copy differs from the library's are counted. One row with the number.

**What it leaves out.** Symbols of your own, and built-in ones you changed into your own. A copy nothing uses.

**Fine.** Every copy is as the library's. **Not fine.** Two of them were drawn again in a newer ECAD: `2 built-in symbols are older than the
library's`.

**To put it right.** **Update from library** moves every copy to the library's drawing in one step, and Undo puts the older ones back
([Library](../library.md#updating-built-in-symbols)). To keep the drawing as it was issued, leave it or ignore the row.

**Settings.** None of its own.

## Report pages run into another page's number

**What it means.** A report has grown to more sheets than there are free numbers after it. Two sheets print with one number.

**The rule.** A generated page of several sheets numbers them on from its own: 400, 401, 402. When one of those numbers is another page's, it is
a row on that page.

**What it leaves out.** Pages of one sheet. Typing a number another page has is refused.

**Fine.** A BOM of 3 sheets at 400, with the next page at 410. **Not fine.** The next page is 402: `Bill of materials (400) runs to 402 and meets page
402 (Terminal plan). Renumber pages to make room.`

**To put it right.** **Renumber…** gives the page another number. Leave room after a report, or put the reports in a folder with a start number of
its own.

**Settings.** None of its own.

## Page type not found; drawn as its usual type

**What it means.** The page was given a type the project does not have. Its sheet, frame and title block are those of another type.

**The rule.** The page type stored on the page is in neither the project, its company standard nor ECAD's own.

**What it leaves out.** A page with no type of its own: it takes that of its kind.

**Fine.** A page of the page type Schematic. **Not fine.** Its type was deleted on another branch: `Page 105: page type "loop" not found; drawn as
Schematic`.

**To put it right.** **Use its usual type** clears it. Or pick another **Type** in the page's Properties, or make the type again in
**Settings ▸ Sheets ▸ Page types**.

**Settings.** None of its own.

## Folder start number not read

**What it means.** The folder's start number cannot be counted from, so its pages are numbered on from the page before, as if it had none.

**The rule.** A folder's start number is not 1 to 6 digits.

**What it leaves out.** A folder with none: its pages are numbered on from the page before. ECAD refuses anything else when you type it, so
this comes from a merge or another program.

**Fine.** `100`, `0400`. **Not fine.** `A10`: `Folder Terminals's start number is not 1 to 6 digits`.

**To put it right.** **Remove** clears it. Then type another with **Start number…** in the folder's menu.

**Settings.** None of its own.

## A folder's page numbers run into another folder's

**What it means.** The folder has more pages than there are numbers before the next folder starts. When you renumber, the two mix.

**The rule.** ECAD counts the numbers each folder with a start number needs: from its start, by the page number step, one for each sheet.
When two folders need the same number it is a row. A folder with no start number is counted with the one before it, whose numbers it goes on
from. The pages before any folder with a start number are counted from 1 as one more folder.

**What it leaves out.** The numbers the pages have now: this is about the ones **Renumber pages** would give.

**Fine.** Schematics from 100 with 40 pages, and Terminals from 200. **Not fine.** Schematics from 100 with 120 pages, by steps of 1, need 100 to
219: `Folder Schematics's numbers run into Terminals's (200).`

**To put it right.** Give the later folder a higher **Start number…**, or move pages to a folder with a start number of its own.

**Settings.** The page number step, in **Settings ▸ Text and tags**.

## The cover's symbol legend does not show every symbol

**What it means.** The cover explains the symbols the project uses, and there is no room for all of them. A reader meets one that is not
explained.

**The rule.** The symbols that fit in the cover's legend are fewer than those it has to show.

**What it leaves out.** A project with no cover, and symbols you took off the legend yourself.

**Fine.** 18 symbols used and shown. **Not fine.** `The cover's symbol legend shows 30 of 42 symbols.`

**To put it right.** Take the ones everybody knows off the legend (**Edit…** beside it, with the cover open and nothing selected), switch off
another block of the cover, or use a larger sheet for it.

**Settings.** None of its own.

## The cover's notes are past 40 notes of 400 characters; the rest are not shown

**What it means.** Some of what was written as a note is not on the cover.

**The rule.** The cover's notes are more than 40 lines, blank ones aside, or one of them is longer than 400 characters.

**What it leaves out.** Whether the notes shown fit well on the sheet.

**Fine.** Ten notes of a line or two. **Not fine.** 45 notes: the last 5 are not shown.

**To put it right.** Join or shorten them, or put long text on a page of its own.

**Settings.** None of its own.

## A value is cut in the title block

**What it means.** A title or a name is too long for its field, and prints with … at its end.

**The rule.** Each field of the title block is measured on each page, at the size it is drawn in. One that has to be cut is a row for the
field, with the number of pages.

**What it leaves out.** A value that ends in … because you typed it so.

**Fine.** `Pump control` in the Title field. **Not fine.** A title of 90 characters on two pages: `Title is cut in the title block on 2 pages.`

**To put it right.** Shorten the text, or press **Edit block** and make the field wider or its text smaller.

**Settings.** None of its own.

## Text prints over something else, or past the frame

**What it means.** Two texts are printed on top of each other, a text is printed on a wire, on a reference arrow or on another
device's symbol, or it runs past the frame. The person at the cabinet cannot read one of them, or reads it wrong. The texts beside a symbol
and a contact table keep their places whatever is drawn near them, so this is where you see that one needs more room.

**The rule.** Every text of a drawn page is measured as it prints and as it is in the PDF: tags, connection point labels, values,
references, contact tables, cable marks, wire numbers, the labels of location boxes, and the text you typed on the page. One that reaches
more than 0.3 mm into another or into another device's symbol, over the line of a wire or an arrow, or past the frame, is a row for the
text that has to move. The
row names up to three things it is over and counts the rest, and takes you to the place.

**What it leaves out.** Letters that only touch. A number on its own wire, as **Inline** puts it. The lines of one contact table, of one
cable's marks or of one text, which are laid out together. A text on its own device's symbols. Text you typed
over a symbol or past the frame. Text over a location box's outline or a line you drew. Report pages and
panel layouts. A cable is read as it is drawn with slashes, whichever way you show it on your screen.

**Fine.** The note `Spare` 2.5 mm under a wire. **Not fine.** The same note typed across it: `Spare prints over the wire 24V-12`.

**To put it right.** Go to the row and drag the text to a free place; a tag you moved by hand goes back to a free place
of its own with **Reset** in **Move text**, a wire number with **Reset** on its wheel. Where the page is full, move the symbols apart.

**Settings.** None of its own. The sizes the texts are measured at are in Settings ▸ Text and tags.

## Title block fields this build cannot fill

**What it means.** Part of the title block is not drawn on its pages.

**The rule.** A row for a block with items ECAD skips: past the 512th, outside the block's bounds, or a logo with too many
lines. And one for a block whose own size is not from 1 to 2400 mm wide and 1 to 400 mm high: its pages keep 40 mm free, as for
the built-in one.

**What it leaves out.** A field that is only empty. The editor does not let you make such a block, so it comes from another program.

**Fine.** A block with 40 fields and a logo. **Not fine.** One with 514 items: `Company A3 has 2 items this build cannot draw.`

**To put it right.** Open the block in **Library ▸ Title blocks** and save it again with fewer items, or a lighter logo.

**Settings.** None of its own.

## Page sheet differs from its frame's; the frame wins

**What it means.** The page asks for one sheet, and its frame is drawn for another. It prints on the frame's.

**The rule.** The page has a sheet of its own, its frame has one too, and the two differ in size or in their grid.

**What it leaves out.** A page with no sheet of its own, and a frame that takes any sheet.

**Fine.** A page of A3 with a frame for A3. **Not fine.** A page set to A2 with that frame: `Page 105 is A2 …, but its frame … is A3 …; the frame
wins.`

**To put it right.** **Clear the page's sheet**, or choose a frame made for the sheet you want.

**Settings.** None of its own.

## Style not found; drawn without it

**What it means.** Something asks for a style that is gone, so it is drawn with the next one that applies. It may not look as it did.

**The rule.** The style that a device, a wire, a page, a cable, a location box, the project or the company standard names is in no list
of styles. A title block that is gone is one too.

**What it leaves out.** Wire types and page types: each has a row of its own ([wire
types](nets.md#wire-type-not-found-drawn-without-one)).

**Fine.** A location box in the style Assembly, which is in the list. **Not fine.** That style was deleted on another branch: the row names the box and the
style.

**To put it right.** Pick another style where the row says, or make the style again. For one the project or the standard names, press **Go to
Standards**.

**Settings.** The tables of styles, each on the page of **Settings** its subject has ([styles](../styles.md#style-catalogues)).

## Style records past the limits are ignored

**What it means.** The project or its standard holds more styles than ECAD reads, or one with a name it cannot use.

**The rule.** A catalogue has more than 1000 styles, or a style's name is blank, longer than 64 characters or holds a control character. One row
counts them all and names the catalogues.

**What it leaves out.** Styles nobody uses, as long as they are within the limits.

**Fine.** 30 wire types. **Not fine.** 1002 of them, from a list another program wrote: `2 style records past the limits ignored
(wire): at most 1000 styles per catalogue, names of 1 to 64 characters`.

**To put it right.** Delete the styles nobody uses in their table in **Settings** ([styles](../styles.md#style-catalogues)), or give the one that is named wrongly a shorter name.

**Settings.** None of its own.

## Stored value ECAD cannot use

**What it means.** A value in the project does not read, so ECAD uses another. The row says which value it is, whose it is and what
is used in its place.

**The rule.** The values kept for the project, its standard, its pages, devices, wires and cables are read as their field reads them. One it cannot
take is a row: a separator that is too long, a list of revision columns that does not read, a sheet past its limits. So is a wire or a line
whose potential is no longer in the list, and a wire of a busbar that is no longer in the project. So is a potential whose supply or **Protected at** is no
voltage or current there can be, such as 0 V: circuits are worked out from it.

**What it leaves out.** A blank field is never a row. ECAD refuses such a value when it is typed, so these come from a merge of
branches or from another program.

**Fine.** A volt-drop limit of 5. **Not fine.** 500, written by another program: `Project: Volt-drop limit (%) "500" is not a value ECAD
reads; 5 is used.`

**To put it right.** Type the value again where the row says.

**Settings.** None of its own.

## Built-in defaults damaged: safe values used

**What it means.** The values ECAD brings with it did not load, so it works with plain ones. This is a fault of the installation, not of
your project.

**The rule.** One of the built-in defaults could not be read when ECAD started. The row names the first.

**What it leaves out.** The project's and the company's own values.

**Fine.** No row: that is how every tested version is. **Not fine.** A row that names a default.

**To put it right.** Install ECAD again. If the row stays, report it.

**Settings.** None of its own.

## Picture missing or damaged

**What it means.** The project names an [image](../images.md) and its file does not hold the picture, or holds other bytes. The page shows an empty
frame with the image's name.

**The rule.** The picture of each image in the project is looked for when the project is opened, and compared with what was kept when it is first
shown. One row for each image, at the first page it is on.

**What it leaves out.** A damaged picture that nothing has shown yet.

**Fine.** Every picture is in the file. **Not fine.** `The picture of image Nameplate is missing from the file; use Replace in Library ▸ Images`.

**To put it right.** **Replace** in **Library ▸ Images** gives the image its picture again, wherever it is used.

**Settings.** None of its own.
