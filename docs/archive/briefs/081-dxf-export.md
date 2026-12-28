Historical record (2026-12-04). Not current; see [user/publish.md](../../user/publish.md).

# DXF export

Status: Approved 2026-12-04 (design and owner answers below); being built on `feature/0.2.5-dxf`
Brief: [release-0.2.5.md](../plans/release-0.2.5.md), item 7.

Export pages as DXF beside PDF and Print Book. It goes in the engine's `export/` folder with the other
formats ([design/layout.md](../../design/layout.md)).

## In one paragraph

A page is exported as the Print Book prints it: the same projection (frame, title block, derived texts, cable
views, generated content), the same colour rule, on a scratch drawing no session owns. The scratch drawing is
then tidied for a CAD reader (what only the screen shows left out, readable block and font names, units) and
written by CADCraft's DXF writer, which `ecad-engine` already depends on for the Print Book. ECAD writes no DXF
itself and nothing outside ECAD changes. One file per page (one per sheet of a generated page that runs onto
several), into a folder. A typed command `exportdxf`, reachable from MCP and the Publish workspace, where the
greyed **DXF** button becomes real. It reads the project and records nothing.

## What a page exports to

| Part of the page | In the DXF |
| --- | --- |
| Symbols | One block per symbol definition used on the page, inserted where the symbol is (`INSERT`, with its rotation and mirror). Block names are the symbol's name made DXF-safe and unique (`Coil`, `NO contact`, `NO contact (2)`), not ECAD's internal `ECAD-<id>` names. The block's geometry is on layer `0` with colour by block, so an insert takes its layer and colour. |
| Connection points | Left out: their marks are screen-only (the Print Book leaves them out too). The points inside each block are removed as well. |
| Wires and cores | Lines and polylines in their wire type's linetype and lineweight. Colour: as the print (below). A two-colour wire's dashes are a second line on the dash layer, in colour only. |
| Cable views | As on screen and in the Print Book (fans or member routes, per the project's views). |
| Text | `TEXT` entities: device tags, connection point labels, wire labels, references, free text, title block fields, generated tables. Their styles are ECAD's (`Standard`, `ECAD-BOLD`, one pair per kind with its own font). Device tags are plain text, not block attributes. |
| Drafting font | The sheet font's styles name its font files: `BarlowSemiCondensed-Regular.ttf`, and `-SemiBold.ttf` or `-Bold.ttf` for bold (whichever face the exporting machine draws bold with). A style in any other family names the family, not a file: CADCraft's font table gives no file name for a family. The font is not embedded (DXF cannot); a reader without it substitutes one. |
| Frame and title block | Lines and text, as projected (not a block), with the title block's logo as its shapes. |
| Generated pages | As the page window shows each sheet: one file per sheet. |
| Hidden texts | Left out, as in print. |
| Layers | ECAD's layers as projected (the frame layer, the tag and wire-label layers, the cable layer, the generated-page layer, the project's own layers…), all on, unlocked and plotting. Layers that hold only screen-only content (connection point marks, hidden text) are not written. |
| Colours | As the Print Book: **colour** writes wire colours and text-style colours as true colours and everything else as ink (colour 7, which a CAD program shows black on white and white on black); **black** writes everything as ink: every entity and every layer is colour 7, and a block's own colours too (a DXF has no plot style to make a print black, as the Print Book's PDF has). The default is the project's print setting, as for `printbook`. |
| Lineweights | Written on each entity; the `$LWDISPLAY` header is set so a reader shows them. |
| Units | The project's length unit, 1:1: millimetres (`$INSUNITS` 4, `$MEASUREMENT` 1) or inches (`$INSUNITS` 1, `$MEASUREMENT` 0). The sheet's lower-left corner is at the origin and `$LIMMAX` is the sheet's far corner. |
| Model or paper space | Everything in model space, at 1:1. |

## DXF version

The writer's versions are 2000, 2004, 2007, 2010, 2013 and 2018. The default is **2018** (CADCraft's own
default and its most-tested path); a `version` parameter picks another. From 2007 the text is UTF-8; before it,
text is in the code page the header declares; CADCraft's writer keeps a character outside it as a `\U+XXXX`
escape, which CAD readers show as the character. ASCII DXF only; binary DXF is not offered.

## Reuse and the seam

- **Writer:** `cadcraft_io::write_with(drawing, "x.dxf", &SaveOptions { version, binary: false })`, public
  and already a dependency of `ecad-engine` (the Print Book installs `cadcraft_io::plotter`). No upstream patch,
  no `ECAD-SEAM`, no `UPSTREAM-PATCHES.md` entry, nothing in craft-libs.
- **Projection:** the Print Book's per-page loop (`printbook::build_in`) is split so both exports share it: one
  function projects a page (or one sheet of a generated page) to a drawing with the print's colour rule; the
  Print Book places those side by side, the DXF export writes each on its own. The Print Book's output does not
  change (its tests in `tests/all/export/printing.rs` stay as they are).
- **Tidy:** the DXF-only steps (leave out screen-only entities and layers, rename blocks, font file names,
  header units and extents) are a function on the scratch drawing in `ecad-engine/src/export/dxf.rs`. It only
  edits ECAD's own scratch copy before writing.
- **The SolidCraft link's DXF reader** (`ecad-engine/src/import/dxf.rs`, on `feature/0.2.5-solidlink`) reads
  DXF into ECAD primitives. Export shares no code with it: it needs no DXF primitives of its own, only CADCraft's
  writer. The export's round-trip test reads with CADCraft's reader (`cadcraft_io::read`); once the link lands
  on `dev`, one more test reads an exported page with that reader too (below). If CADCraft's writer turns out
  wrong for a case, that is reported to the overseer, not patched here.

## How it fits beside PDF and Print Book

**Command** `exportdxf`, a session command beside `printbook` (`export/commands.rs`, its `specs` and `TYPED`
added to `commands::specs` and `typed_commands`), no undo, in `READ_COMMANDS` (it records nothing). Its
parameters text comes from its params struct, as every command's does:

| Parameter | Meaning |
| --- | --- |
| `scope` | As `printbook`: `"all"` (default), `{folder: id}` or `{pages: "100, 105-110"}`. |
| `folder` | The folder to write into, made if missing. Without it the files are returned as data. |
| `colour` | `colour` or `mono` (also `color`, `screen`); default the project's print setting. |
| `version` | `2000`, `2004`, `2007`, `2010`, `2013` or `2018` (an enum, so its words are listed); default `2018`. |

The reply: the files (name, sheets' page number, bytes, and base64 data when not written), the page numbers that
match no page, notes (a page left out), and a message
(`Exported 12 pages to C:/out (12 files, 840 KB).`). Writing is all or nothing as far as the file system allows: every file is
built first and every file it replaces is checked (a folder in its place, a file another program holds open, a
read-only file), so a failure writes none and says which; only a file opened between the check and the move can
leave the files before it replaced.

**File names:** `<page number> <page title>.dxf`; a continuation sheet has its own number (`401 Parts list.dxf`),
made safe for Windows and Linux (no `\ / : * ? " < > |` or control characters, no trailing dot or space, no
reserved name such as `CON`, cut to 120 characters). Two pages that would give the same name get `(2)`. A file
already in the folder is replaced, as `printbook` replaces its PDF.

**MCP and agents:** through `execute` like every command. An agent cannot name a folder (`folder` is already a
file key of the agent fence), so an agent gets the files as data, as it gets the Print Book's PDF. It runs with
writes off and records nothing; its MCP contract test checks both.

**Publish workspace:** the greyed **DXF** button beside **PDF** becomes real. With DXF chosen, the right column
shows **Colour**, **DXF version** (`control::Select`), **Folder** (`control::TextEntry`) and **Export DXF…**,
which runs `exportdxf` with the ticked pages through the command path. Paper and line-weight settings are hidden
(a DXF has no paper). The result line is the reply's message. No new components; a small enough change that no
separate designer pass is planned unless the overseer wants one. **Menu:** the action table names where
`exportdxf` is reached, `Publish ▸ DXF`, beside `Publish ▸ Print Book`.

## Multi-page output

One file per page, and one per sheet of a generated page that runs onto several, in one folder. A CAD user opens
the page they need, and each file's coordinates are that sheet's paper coordinates. The alternative, one file
with a paper-space layout per page, is owner question 1.

## Limits (for the user guide, as they will be)

- A DXF is a drawing, not a project: it holds no devices, connections or ids, and ECAD does not read it back as
  pages.
- Fonts are named, not embedded: a machine without Barlow Semi Condensed shows the text in another font, so text
  widths can differ.
- Device tags and labels are plain text, not block attributes.
- Everything is in model space; no paper-space layouts or viewports.
- Text before DXF 2007 is in one code page; characters outside it are `\U+` escapes, which a very old
  reader may show as the code.
- No DWG and no binary DXF.
- Hatches, images and the agent's on-screen marks are never part of a page, so they are never exported.

## Input read

Export reads no file. The inputs are the scope text (the Print Book's parser, already tested), the folder and
the page names that become file names. The hostile cases are file names, covered by a table (below). The folder
comes from the person only (agents are fenced).

## Tests that earn their place

In `ecad-engine/tests/all/export/dxf.rs`, on the small projects the test builder makes:

1. **Round trip.** Export a schematic page; read it back with `cadcraft_io::read`. Check: `$INSUNITS` 4; one
   block per symbol definition on the page, named by the symbol; one insert per symbol at its place and angle;
   the device tags, a wire label and a title-block field are texts with their strings; no point on the
   connection-point layer, in model space or any block; every style's font is a font file name; the extents
   are the sheet's. Run for every version (each reads back; `$ACADVER` matches).
2. **Colour rule.** Black export of a page with a cable view and a frame: every entity and layer is colour 7,
   and a block's parts are 7, ByBlock or ByLayer; colour export has the wire's colour on the wire.
3. **Generated page.** A parts list that runs onto two sheets gives two files, each within its sheet.
4. **File names.** A table: reserved characters, `CON`, `CON.1`, a trailing dot, a very long name, two pages with the
   same number and name.
5. **All or nothing.** A folder in a file's place, or (on Windows) a file another program holds open, writes
   nothing and names the file.
5a. **Before 2007.** A text with `Ω` and `€` exported as DXF 2000 reads back with both, as DXF 2018 does. (Inch
    projects are not tested: no command sets the length unit yet.)
6. **Print unchanged.** The existing printing tests, untouched, after the shared projection is split out.
7. **MCP contract** (`ecad-mcp tests/all/export_contracts.rs`): `exportdxf` through `execute` with writes off
   returns the files as data, records no transaction; `folder` from an agent is refused in the fence's words.
8. **After the SolidCraft link lands on `dev`:** an exported page read with ECAD's own DXF reader gives back
   the page's lines and texts (counts by kind). Added in the same branch if the link merges first, otherwise as
   a follow-up.

No byte golden: handles and table order make it brittle without catching more than test 1.

## Slices and estimate

1. **Engine** (about a day): split the Print Book's page projection; `export/dxf.rs` (tidy, names, write);
   `exportdxf` command, `READ_COMMANDS`; tests 1–7; docs: `docs/user/publish.md` (a DXF section and limits),
   `docs/agents/` command reference, `docs/reference/glossary.md` if a word is new, crate docs.
2. **Publish and menu** (half a day): the DXF button, its settings, Export DXF…, the menu line, the action's
   test, the Publish guide's steps and a screenshot if the guide shows one.

Then one draft PR into `dev`, one review, one fix round, and Carl tries it.

## Owner answers (2026-12-04)

Carl took every recommendation: one file per page into a folder; DXF 2018 by default with `version`; the
font named only; blocks only; no DWG; device tags as plain text.

## Owner questions (as asked)

1. **One file per page, or one file with a layout per page?** One file per page is simple, each file opens on
   its own sheet, and model space is what most DXF users (laser, panel shops, other CAD tools) read. Layouts give
   one file but need paper-space viewports, which some readers draw badly. *Recommendation: one file per page
   (per sheet), into a folder.*
2. **Default DXF version: 2018 or 2000?** 2018 keeps text as UTF-8 and is the writer's tested default; 2000 is
   read by the oldest tools but loses characters outside its code page. *Recommendation: 2018 by default, with
   `version` to pick an older one.*
3. **The font: name it, or also copy the font files beside the DXFs?** Barlow is under the SIL Open Font
   Licence, so the two `.ttf` files could be written into the folder for the receiver to install. *Recommendation:
   name it only, and say in the guide where to get it; copying files nobody asked for into a customer folder
   surprises people.*
4. **Symbols as blocks only, or also an "exploded" choice?** Blocks keep a symbol as one piece and make the file
   smaller; exploded geometry suits a laser or a reader that handles blocks badly. *Recommendation: blocks only
   for 0.2.5; an exploded choice later if someone asks.*
5. **DWG too?** CADCraft can write DWG through its DWG bridge, so it is close to free in code, but it is a second
   format to test and support. *Recommendation: not in 0.2.5.*
6. **Device tags as block attributes?** Attributes let a CAD user edit a tag with the symbol, but ECAD's tags are
   derived texts with their own styles and places, and mapping them is its own piece of work. *Recommendation:
   plain text for 0.2.5.*
