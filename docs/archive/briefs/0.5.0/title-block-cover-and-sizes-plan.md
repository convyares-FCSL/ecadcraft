Historical record (2027-01-01). Not current; see [design/defaults.md](../../../design/defaults.md), [design/library-file.md](../../../design/library-file.md), [user/styles.md](../../../user/styles.md).

# Plan: what a standard could not set yet

Roadmap rows: SET-20.

No code changed, nothing built or timed. Figures come from the code, and from `titleblock` on the demo.

**In short.** A title block gets columns and rows, one of which takes what is left. The cover gets two values. The 34 sizes become 25 values, and symbols get one line weight. No print style table.

## 1. The title block

A block stays what it is: boxes and lines in millimetres, drawn at one size. It can say four things more, each left out when not used, so today's own blocks stay as they are.

| New | What is stored | `house` uses it for |
| --- | --- | --- |
| **Columns and rows** | The edges, in the block's own millimetres, and for each where its size comes from: as drawn, one of the six title block lengths in Settings, or **what is left** (one column, one row), with a least width | Revisions (rest, least 55), project, drawing, Rev, page; bottom row (rest), middle, top |
| **Text style** in place of a height | One of five: value, caption, title, page number, revision. Gives height and bold | All its texts |
| **Caption: the field's own** | A mark in place of typed words; it prints in the drawing language | Its 14 captions. *Not in library-file.md: only the built-in's captions are translated today* |
| **Revision rows from Settings** | A mark in place of a number | 7 |

**One rule draws it.** A point keeps its share of its column and row. On a sheet too narrow for the least width, that column goes with all that lies wholly in it, and the others share the width.
Left out: formulas, nested boxes, a second column that stretches.

**Where it stands.** `library/base/title_blocks/house.toml`, as the block of the frame `sheet`. A frame with no block of its own takes that of `sheet`, nearest layer first. So a company replaces one block, and A4, A3, A2 and its own frames follow. The layer's copy of [the stores plan](what-a-project-stores-plan.md) already holds frame styles with a block: no new kind of record.

**Two things move:**

- **Drawing number column** will mean the column without Rev: 65 mm, not 90 with Rev in it. The drawing is the same.
- On portrait A4 the logo's box gets 0.2 mm wider (38.75 to 38.95), as its 2 mm edge shrinks with its column. Letter and Legal portrait less.

**The editor shows:** a ruler over the block and one beside it, with each column and row and its size. A click on one offers **As drawn**, **From Settings** (with the name of the value) or **Takes what is left**, with **Left out below**. A text has **Size**: a text style or a height. A field has **Caption**: its own, typed or none. **Show on** draws the block on another paper. **Copy to edit** keeps all of it, where today it freezes the block for one sheet.

## 2. The cover

| Value | Default | On screen (Settings ▸ Sheets ▸ Cover) |
| --- | --- | --- |
| `front.cover.blocks` | `notes 1, wire_colours 1; symbol_legend; revisions 2, structure_tags 1` | **Order of the blocks:** a list to move up and down, each with its share of the line and **Beside the one above** |
| `front.cover.logo_side` | `left` | **Logo:** left or right |

- Both are ordinary values of a standard or a project. The switches and the nine cover sizes stay.
- The symbol legend always has a line to itself, as it is what gives way when the page is full. The heading stays at the top, in the middle.
- The last block of a line takes what is left. That gives today's widths exactly.
- A block that is off keeps its place empty beside its neighbour. Today **Wire colours** moves left when **Notes** is off; that one case changes.
- Left out: free places, and blocks of one's own. A person can still draw on the cover.

## 3. The 34 sizes: 25 values

| Group | Values, as a person reads them (mm) | From |
| --- | --- | --- |
| **Line weights** (new) | Fine 0.13 · Thin 0.25 · Medium 0.35 · Thick 0.5 · Heavy 0.7 | 10 sizes of the strip, layout, clouds, test results and thin line |
| Terminal strip pages | Room for the text below a lead 26 · above a lead 45 · Height of an end device's box 8 | 3 |
| Panel | Room between views 20 · Room round a rail shown by itself 15 (of the panel, not the page) · Distance between hatch lines 10 | 3 |
| Print | Watermark height 0.22 (share of the page) | 1 |
| Network page (new) | Box width 50 · Box height 22 · Room between boxes 34 · between rows 8 | 4 |
| PLC | Tile width 40 · Tile height 46 · Room between tiles 2 · between rows of tiles 6 | 4 |
| Contact tables | Row height 4 · Room between power and auxiliary contacts 2 | 2 |
| Revisions | Size of a cloud's arcs 5 (new clouds only) | 1 |
| PLC test sheet | Line to sign on 2 · Least row 1.4 (in rows of one line) | 2 |

- **Joined, 10 into 5.** Fine: thin lines of a layout, rules of the test results. Thin: faces of a layout, a cloud's triangle, frames in the test results, the thin line of computed drawings. Medium: footprints. Thick: the graph. Heavy: the bridge in a terminal, a failed result.
- **Four stay in code,** as they hold a drawing together: PE stripes (their thickness is also their spacing), the 0.05 mark in a graph's ground (under the least weight allowed), the short strip target (16, never more than the 26), and the watermark's run (keeps its words on the page).
- Each has a range in which the page still holds, and stands under **Sizes** or **More**.
- The background drawing has 0.35 and 0.13 of its own, missing from the list: they take Medium and Fine.

## 4. Line weights and print styles

| | There | Lacking |
| --- | --- | --- |
| Weights | Frame (border, inner), wire type, location box, cable, busbar, report table | The five above, and **the lines of symbols**: 0.25 from code. Proposal: one value, **Symbol lines**, set on their layer |
| Print | Colour or Black, for a standard or a project; line weights on or off and text weight, for each output set | A company's start for those last two. Proposal: later, with output sets |

**No table from colour to pen:** each thing says its own weight, and a table would say it a second time. The row's "print styles" then means the weights with Colour or Black.

## 5. What is seen

**By default nothing:** the demo's PDF byte for byte, which each part proves. Two exceptions, both above: the logo on portrait sheets, and the cover with Notes off.

**A company can now:** have one title block for every paper, which follows its text styles and the drawing language; order its cover and put its logo on the right; set the weights and sizes of every computed page.

## 6. Size, cost and parts

- **File.** `house` is 2.8 kB as JSON today and about 3.2 kB with the additions, 0.7 kB compressed. It stands in a step and a snapshot, so about 1.4 kB on top of the 13 kB of the stores plan.
- **Drawing a page.** One pass over the block's items (29 in `house`), where today's code makes the same 29 afresh. I expect no difference; not timed.

| Part, one worker each | Waits for |
| --- | --- |
| **1. Weights and sizes** (chapters 3 and 4) | Nothing. Remake the demo once stores 1 is in |
| **2. The cover** | The picture (chapter 7). Shares two files with part 1, so after it or with care |
| **3. Title block:** record, drawing, `house` as a file, reader of `title_blocks/`, commands, inspector, file format | **Stores 1:** the layer's copy and version 21. Must be in before the 0.5.0 tag |
| **4. Title block editor** | Part 3, and the picture |

## 7. Not settled

| # | Question | Proposal |
| --- | --- | --- |
| 1 | **The company's logo.** A standard has no place for one; an empty logo box shows the project's | One logo in the layer's copy; the project's own wins. Stored, so with part 3, before the tag |
| 2 | Keep the title block's seven values in Settings? Without them a column is changed only in a copy | Keep: the owner asked for them (SET-7), and it costs one word in a column |
| 3 | The height of the block, 40, is a value of its own too | The block says it; the value goes |
| 4 | Is the 0.2 mm on portrait sheets acceptable? | Yes. Else a box needs fixed edges as well, one more thing to store and show |

**The owner sees first:** (a) the editor with its rulers, on A3 and portrait A4; (b) the cover's list, and a cover in another order with the logo on the right. Part 1 needs no picture.
