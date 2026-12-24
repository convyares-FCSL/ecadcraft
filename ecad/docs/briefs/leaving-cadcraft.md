# Leaving CADCraft: one canvas of our own

Status: Approved (owner, 2026-12-23), under way: CADCraft is out of the repository and its results are kept as records; the reorganisation of section 6 is what is left
Release: the doorway (step 0) in `dev` before 0.2.8; the rest on its own branch beside the 0.2.x releases, merged last, as
part of 0.3.0 ([roadmap](../roadmap.md))

## Goal

ECAD stops being a fork. Everything `craft-libs` or another library does well comes from there, and what is left of
CADCraft becomes one crate of ours, `ecad-canvas`: the drawing, its tools and its view, based on CADCraft's work, with
our own changes in it. CADCraft is becoming a full AutoCAD-style program, with 3D planned after its 1.0; ECAD is not,
and should not carry that.

## Decided (owner, 2026-12-23)

- Not only switch and remove: move to `craft-libs` and others wherever they fit, and keep only the canvas.
- The canvas is named after the product: `ecad-canvas` until there is a new name.
- It is a separate branch beside the other work. The merge and the repository restructure come last, in 0.3.0.
- Nothing of the rewrite goes into `dev` before that. The one exception is the doorway (step 0), which changes no behaviour.
- When both the 0.2.x releases and the rewrite are done: one reorganisation, full testing, then the release.
- CADCraft's commands are reviewed for ones ECAD needs and has not connected (below).
- Needed, mostly for making symbols: filled shapes, chamfer, multi-line text.
- **Fill is solid and hatched, both.** Hatching is used a lot, panel layouts above all. The hatches are the few ECAD
  needs, defined by us, not CADCraft's pattern library.
- Revision clouds and revision marks are useful and belong here.
- **Drawing tools are common, not one set per editor.** Drawing is drawing, wherever it happens. Plain drawing with no
  electrical meaning (a note on the page, a rectangle round something) is a normal use, not a side case.

## Today

Measured at `7cd5b8b34`, source lines without test folders.

- The model, store, file, electrical, drawing-style and widget crates name no CADCraft crate.
- CADCraft is named in 103 files of `ecad-engine`, 41 of `ecad-app`, 4 of `ecad-desktop` and 3 of `ecad-mcp`.
- Underneath are ten CADCraft crates, about 257,000 lines, 119,000 of them in its engine. 683 commands are registered,
  ECAD's own included.
- **The boundary is one crate, but not a thin one.** `cargo xtask layers` makes sure that only `ecad-engine` uses CADCraft's
  engine in the product, and the app reaches it through a short list, `ecad_engine::cad`. Inside `ecad-engine` nothing
  limits it: 104 of 155 source files name CADCraft, mostly the same few types (`Handle`, `Entity`, `EntityKind`,
  `Drawing`). The app names CADCraft's window crate directly, and `ecad-bench` its engine.
- **ECAD has three drawing surfaces.** Pages use CADCraft's canvas. The symbol builder (`library/builder.rs`) and the
  title block editor (`title_blocks/canvas.rs`) are each written by hand, with their own picking, snapping and tools. A
  tool added to one is not in the others: chamfer works on a page and does not exist in the symbol builder.

## 1. What replaces what

| ECAD uses from CADCraft | Goes to |
| --- | --- |
| DXF export and import (`cadcraft-io`) | `craft-dxf`: its `model` has layers, blocks, layouts, entities and a writer (R12 to 2018), already in the revision we pin |
| PDF of a page and the Print Book (`cadcraft-io` plotter) | `craft-pdf` (`write`), fed from the canvas's own display list |
| Print to a printer (not in ECAD yet) | `craft-print` (Windows, and CUPS on Linux) |
| Window frame, file dialogs, shortcuts, theme, fonts, translation lookup | `craft-window`, `craft-dialogs`, `craft-keymap`, `craft-theme`, `craft-font-catalog`, `craft-i18n` directly, instead of through `cadcraft-ui-egui` |
| MCP server and control channel (`cadcraft-mcp`) | `craft-mcp`, `craft-control`, `craft-automation` directly |
| Drawing, snaps, grips, selection, prompts, drawing commands, page view | `ecad-canvas` |
| LISP, dynamic blocks, dimension styles, layouts, constraints, tables, DWG, 3D stubs | nothing: left behind |

- `craft-libs` has no numbered releases, so it stays at one exact commit of its `main`, checked by `cargo xtask layers`.
  It moves when a newer commit has something ECAD wants, in a change of its own, and does not wait for CADCraft. While
  CADCraft's crates are in the tree they move to the same commit together.
- `craft-ui-canvas` is a container with pan, zoom, rulers and a navigator. CADCraft does not use it. Try it for the
  view; do not bend the canvas to fit it.
- Leaving `cadcraft-io` should also drop `craft-dwg` and with it the one MPL dependency. Check with `cargo tree`.
- This table comes from reading the source. The first step of each row is a small build that proves it.

## 2. `ecad-canvas`

One canvas for pages, the symbol builder and the title block editor, so a tool is written once and works in all three.

| Tools | Where |
| --- | --- |
| **Common:** select, move, copy, rotate, mirror, delete, undo; line, polyline, rectangle, circle, arc, polygon, text, note, fill (solid, 45° lines, dots); trim, extend, chamfer, fillet, offset, break, join, array; measure; snap, grid, ortho | all three, with the same names, keys and behaviour |
| **Page only:** device, terminal, wire, cable, location, PLC, revision cloud, revision mark | pages |
| **Symbol only:** connection point, text slot, origin | symbol builder |
| **Title block only:** field, logo | title block editor |

What a common tool draws is plain: it never becomes a wire, a device or a connection by itself, and it prints as drawn.

- **Holds:** the drawn objects, geometry, selection, object snaps, grips, the prompt machine, the drawing and editing
  commands, the display list and the view.
- **Holds no electrical rule and no file format.** It knows shapes and handles. `ecad-engine` stays the link: it draws
  pages from the model and turns edits into operations.
- **Only the kinds ECAD stores.** An object the project can't keep is not offered, instead of being drawn and refused.
- **Works without a window,** as the MCP server needs: the view is a separate part that headless builds leave out.
- **Takes in our patches.** The owner hooks CADCraft carries for us (`ext.rs`, the `ECAD-SEAM` marks) become ordinary
  parts of the canvas, and `UPSTREAM-PATCHES.md` goes.
- **Copied piece by piece,** not all ten crates and then trimmed. Each copied file keeps its copyright notice and gets
  a row in `ATTRIBUTION.md`; `NOTICE` keeps the CADCraft block. The ArtCraft logos in `docs/brand/` do not come along.

## 3. Command review

Each candidate was run once, in its JSON form, on a plain line, rectangle or text of a project page. Wires, symbols and
the interactive prompts were not tested.

**Work on a page today, but only typed: give them a tool and offer them to agents**

| Command | Why |
| --- | --- |
| Chamfer, Fillet | Symbol outlines, panel cut-outs |
| Offset | Parallel lines, borders |
| Polygon | Symbols |
| Break, Break at point, Lengthen | Tidying lines; cutting a gap for text |
| Polar and rectangular array (not associative) | Repeated symbol parts, panel holes |
| Align | Moves and turns in one step |
| Match properties | Same colour and line type as another object |
| Find and replace | Free text only; tags and names have their own commands |
| Distance, Area | Measuring a panel or a page; change nothing |
| Copy with base point | Exact placing |
| Edit polyline (open, close, join), Divide, Select similar | Smaller helps |

**Needed, but the project can't store them**

| What | Today | Proposal |
| --- | --- | --- |
| Fill, solid and hatched | Solid hatch, donut and wide polyline all refused; panel trunking has one fixed 45° hatch, drawn in code | A fill on a closed polyline and a circle: none, solid, 45° lines or dots, with its colour, and a spacing for lines and dots. It belongs to the shape, so it moves and copies with it |
| Fill on panel items | Only trunking, and it can't be changed | Trunking and cut-outs take a fill from their style. Defaults (owner): trunking solid light grey, cut-outs 45° lines, so a cut-out in trunking shows |
| Multi-line text | Refused; **Note** is greyed with the reason | One text with line breaks, one height and style. No mixed formatting |
| Revision mark | None. A cloud can be drawn, but it is kept as a plain outline: nothing says which revision it is for, and Publish's **Revision clouds** choice is greyed | A triangle with the revision's letter, placed alone or with a cloud. Cloud and mark name their revision, so the letter comes from the revision table and Publish can show this revision's, all or none |
| Plain shapes in a title block | A title block has its own list (`BlockItem`): lines and texts, no rectangle, circle, arc or polyline | The same shapes as a page and a symbol, beside its fields, logo and revision table |

A symbol's drawing is already the same list of shapes as a page's (`Primitive`), so one change covers both. These
rows change the file format, so they belong to the format work of [0.2.8](release-0.2.8.md), before the freeze; this
branch only draws and edits them, and storing them is joined on at the [bring-together](#bringing-the-halves-together).

Three fills are the whole list: solid, 45° lines, dots. Another is added when a real drawing needs it. No pattern
library, pattern files, gradients or free angles. Spacing is in paper millimetres, so a hatch looks the same on a 1:1
page and a 1:10 panel. A black print keeps a grey fill grey, so text over it stays readable. In DXF a fill is a real
hatch, which `craft-dxf` writes with our own spacing (R12 has none, so it gets lines).

**On the ribbon**

Every tool this brief adds has a place on the ribbon. Today **Annotate** has one **Text** button that starts the last-used
text tool, so the cloud and the note are only in the caption's menu, and the symbol builder has no drawing tools there.

| Group | Buttons | In the caption's menu too | Tabs |
| --- | --- | --- | --- |
| Draw | Line, Rectangle, Circle, Fill | Polyline, Arc, Polygon | Schematic, Single-line, Panel layout, Symbols, Title blocks |
| Modify | Move, Rotate, Mirror, Edit, as today | Copy, Align, Array, Offset, Chamfer, Fillet, Trim, Extend, Break, Join, Lengthen, Match properties | The same as Draw |
| Annotate | Text, Note; on pages also Cloud, Rev mark, and Location or Dimension as today | | The same as Draw |
| Measure | Distance, Area | | The same as Draw |

- The order is Draw, Modify, Annotate, Measure (owner), the same on every tab. A tab's own groups, such as Place and
  Connect on Schematic, come before them.
- **Fill** opens its three choices with the colour and spacing. It fills the selected shapes, or the next one drawn.
- **Rev mark** and **Cloud** start on the pending revision; the revision is changed in the object's properties.
- Draw and Modify are defined once and used by every tab that shows them, like the tools themselves.
- Each tool is one row of the action table, so Ctrl+K finds it and it can have a key. Chamfer, fillet, fill and match
  properties are also on the wheel of a plain shape, since they act on something already drawn.
- A narrow window folds a group into its caption, as today: nothing is cut.

**Not needed**

- Dimensions: panel layouts have their own, tied to the panel. Leaders: a line and a text until someone asks.
- Ellipse, spline, wipeout, tables (`drawtable` covers them), groups, layers, dimension and text styles, layouts and
  viewports, constraints, block editing, external references, LISP, DWG, 3D.

## 4. Order of work

0. **The doorway.** One small crate, `ecad-canvas`, becomes the only one that may depend on a `cadcraft-*` crate. For now
   it holds the approved list: plain re-exports of the types and functions ECAD uses. Later its inside is replaced by our
   own code, so the rest of ECAD keeps the names it uses. One PR into `dev`, after the 0.2.7 fixes and before 0.2.8:
   - every other crate takes these names from the doorway, `ecad-engine`, `ecad-app`, the programs and `ecad-bench`
     included; `ecad_engine::cad` goes;
   - the window and view part is separate, so headless programs still build without a window;
   - `cargo xtask layers` refuses a `cadcraft-*` dependency or path anywhere else, and the list can shrink but only grows
     on purpose, in review;
   - only moves and renames: no change in behaviour, no test weakened. `architecture.md` and `ecad/CLAUDE.md` say the new
     rule in the same PR.
1. **Prove the outputs.** One page to DXF and to PDF through `craft-dxf` and `craft-pdf`, compared with today's files.
2. **Outputs moved:** DXF in and out, PDF, the Print Book. `cadcraft-io` gone from the doorway.
3. **The shell off `cadcraft-ui-egui`,** except the canvas: window, dialogs, keys, theme, fonts, control channel.
4. **The canvas, headless:** objects, geometry, selection, snaps, prompts and the kept commands, built beside CADCraft's
   and tested against it ([the plan](#step-4-in-pieces)). Nothing in ECAD runs on it yet.
5. **The canvas view, and the switch:** the page view, then `ecad-engine`, `ecad-mcp` and the app go over to the new canvas
   together. Then the symbol builder, then the title block editor. Their own canvases go.
6. **The common tools** (sections 2 and 3) on all three, with their ribbon buttons.
7. **In 0.3.0, once the 0.2.x releases and this branch are both done:** merge, then one reorganisation. The seam and the
   CADCraft tree go, with its documents, workflows and brand files; `ecad/` moves to the repository root; the fork ends
   ([the layout](#6-the-repository-afterwards)).
   Copyright notices, `ATTRIBUTION.md` and `NOTICE` stay. Then full testing, then the release.

Since nothing reaches `dev` until the end, steps 2 to 6 each finish with the demo project's outputs and screenshots and a
reference-pack run on the branch, compared with `dev`.

Agree the look of any new tool on screen before writing its tests.

### Step 4 in pieces

The engine and the page view hold the same live drawing (`Session`), so they can't change canvas one at a time. The new
canvas is therefore built complete beside the old one, inside `ecad-canvas`, and ECAD switches to it once.

| Piece | What | State |
| --- | --- | --- |
| A | **Shapes and geometry:** line, polyline, arc, circle, text, point and placed symbol, with their styles, blocks and layers. | done |
| B1 | **Finding points:** object snaps, ortho, polar and the grid, grips. | done |
| B2 | **Picking:** a click, a window, a fence, a polygon. A placed symbol and a text are picked by what is drawn. | done |
| C | **Working:** the session, prompts, typed distances and points, one-step undo, the owner hooks as ordinary parts. | done |
| D | **Commands in use today** (list below). | done |
| E | **The picture:** text, the display list and the image made from it, for the window, PDF and agents. | done |
| F | **Commands to add,** agreed in section 3. | done; their ribbon buttons come in step 6 |
| G | **Fill and multi-line text** | done on this side: drawn, printed, exported and edited by command. Multi-line text is kept by a page already; a fill waits for a place in the file |
| H | **The translator** (`convert.rs`, `translate/`) and the switch, with the page view of step 5: done | ECAD's programs run on our canvas and link none of CADCraft's code |

- **How each piece is proved.** The same input goes to CADCraft's canvas and to ours, and the results are compared:
  the shapes after a command, what a click picks, which snap wins, the picture. The input is the demo project and awkward
  cases. A difference is a fault, or is agreed and written down. These tests stay until CADCraft goes; each piece
  keeps ordinary tests of its own.
- **Text, in piece E.** CADCraft lays text out with a crate of its own (`crates/fonts`, about 9,000 lines). Most of that is
  in craft-libs already, so it is used from there and not copied: `craft-font-catalog` finds the installed fonts and a
  stand-in for a missing letter, and gives a letter's outline and the shaping of a run; `craft-text` orders right-to-left
  text. FontCraft, the font manager, is an application built on the same crates and has no code for us to use; fonts
  installed with it are found through the catalog. What becomes ours is small: the line font, and placing a text by its
  height, alignment and width. Every text of the demo must keep its width and outline.
- **craft-libs is looked at first, for every piece.** What it covers at the commit we pin:

  | Piece | Used from craft-libs | Ours, and why |
  | --- | --- | --- |
  | A shapes, B1 snaps and grips | Nothing: its geometry is for photos and has no arc, circle or crossing | The CAD shapes, exact to the drawing's units |
  | C session, prompts | Nothing found | Prompts and typed distances are CAD's own |
  | E text | `craft-font-catalog`; `craft-shx` reads SHX fonts and draws their characters | The line font, finding an SHX file, and placing a text |
  | E picture | `craft-image-codecs` writes the PNG; `craft-pdf` writes the PDF already (step 2) | The display list. Areas are filled with `lyon_tessellation` and the image is drawn with `tiny-skia`, as now |
  | Step 5, the page view | `craft-automation` (screenshots), `craft-ui` (focus, the embedded area, fonts fetched when needed), `craft-host`, `craft-theme` (light and dark), `craft-keymap` (changed keys) | The page, tools, snap marks and rubber bands. `craft-ui-canvas` is not used: it zooms and pans a container, and the page's zoom also decides line widths, snaps and picking. `craft-i18n` is not used directly: ECAD has its own catalogs |

  Piece F's offset, fillet and chamfer are ours: craft-libs has nothing for them at the commit we pin. A newer one has
  `craft-geom`, rewritten for drawn paths, and `craft-pathops`, but both work on Bézier curves and an offset arc must stay
  an arc.
- **Where our snaps differ from CADCraft's, agreed:** a circle in a symbol placed with a different scale each way is
  followed as short lines, so it has no centre or quadrants (ECAD places every symbol evenly); and a point or a text does
  not use up one of the 200 pieces searched for crossings.
- **Where our picking differs from CADCraft's, agreed:** a text is picked in the box it is drawn in, turned with it, not in
  one guessed from its number of letters; a turned symbol is inside a window when what it draws is, not when an upright
  box round it is; and a polyline of one corner, which draws nothing, can't be selected.
  To show Carl: a window polygon does not take a small circle that reaches just outside it, as curves are followed more closely.
- **Where our session differs from CADCraft's, agreed:** while a window or a polygon is picked, the prompt text asks for its
  next point; `line` with one point says it needs two different ones; and a line from a tangent or perpendicular start
  takes a typed `@distance<angle` the same way as any other point.
- **Object tracking and typed point helpers are kept,** Carl's decision: they help most when drawing symbols. Resting the
  cursor on a point sends dotted lines from it to line up with, and a typed distance goes along the line the cursor is on
  (`otrack`, F11, on at the start). Where a point is asked for, `mid` and other snaps by name, `from`, `m2p`, `.x` and `.y`
  help to give it.
  Where they differ from CADCraft's, to show Carl: a temporary tracking point (`tt`, `tk`), a locked angle (`<45`) and
  `.xy` are not there; after `non` the dotted lines still hold the cursor. The page view draws the lines and marks: piece H.
- **SHX fonts are read,** Carl's decision: they are what drawings from other offices use. ECAD brings none; the file is
  looked for in the folders it is told, and the built-in line font draws the text when it isn't there. At the switch the
  folders are the drawing's own and one the user chooses. Left out: big fonts, the second font of East Asian characters,
  and text that runs down the page. Our text style has no place for either.
- **Where our commands differ from CADCraft's, to show Carl:**
  - ROTATE and SCALE with Reference and Points show the shapes following the cursor, where CADCraft shows only a line.
  - STRETCH selects like every other command: groups go together, and the window is the page view's own.
  - What is copied can be pasted in every drawing open in the program. Pasting into another program's window passes the
    shapes as DXF text, so it comes with the DXF writer in piece H.
  - RECTANG has no Elevation and Thickness, which a flat page has no place for. A value it can't use is asked for again.
  - REVCLOUD asks for one arc length. CADCraft asks for a longest one too, and does nothing with it.
  - TEXT does not offer Align and Fit, which need two points and are asked for one, nor Style, which does nothing.
  - TRIM and EXTEND have no Project option, which means something in 3D only.
  - EXPLODE makes a curve in a block that is scaled unevenly into short lines: our drawing has no ellipses.
  - ARRAY copies the shapes, as CADCraft's `-array` does. Its array that stays one object is not on the list. One array makes
    at most 100,000 shapes.
  - ZOOM has no Dynamic, All, Real time or paper scale (nXP), and PAN asks for two points: the wheel and the middle button do
    the rest. Typed, it is PAN, where CADCraft's PAN waits for a drag and `-pan` asks.
  - The reads agents use give the same figures, and leave out what a flat page has not: layouts, dimension and leader styles,
    attributes. GETVAR knows the canvas's own settings and what the drawing keeps, not CADCraft's 90 others.
  - FILLET and CHAMFER leave a line running the way it was drawn, where CADCraft may turn it round. A corner too large for its
    lines is refused, where CADCraft turns them inside out. Shift for a sharp corner is not there: a radius of 0 makes one.
  - OFFSET always meets corners sharply. A gap can't be rounded or cut off.
  - ALIGN takes one or two pairs of points; the third is for 3D.
  - POLYGON always offers "inscribed" first, and LENGTHEN no last value: CADCraft offers the last one used.
  - DIVIDE places points, not blocks. PEDIT closes, opens, joins and undoes; it has no curve fitting, widths or editing of one
    corner. MATCHPROP gives every property when it asks, and the ones named when an agent runs it.
  - SELECTSIMILAR looks at the kind, layer and block, with no settings. FIND searches texts only.
  - DIST and AREA say nothing of height, and have no Arc or Length option.
- **Where our picture differs from CADCraft's, agreed:** a character a font lacks is taken from an everyday font (Segoe UI,
  Arial) before an East Asian one, and a Chinese character may come from another installed font than CADCraft's. A small letter on the screen may keep another point of a curve, less than a quarter
  of a pixel away; drawn in full, on paper or large, not one pixel of the demo differs. Of the plot styles only black is
  kept. The agent's `render` offers grey and named ones too: they go at the switch, unless one is wanted.
- **Two shapes more than the list, in piece A.** ECAD draws them already: the filled four-corner shape (a wire colour on
  the panel's front) and the wipeout (the box behind a wire number).
- **What our drawing has no place for:** layouts, 3D, splines and ellipses, dimensions, leaders, tables, attributes,
  clipped or gridded placed blocks, annotation scales, text inside a line type. No page of the demo uses any of them; the
  comparison names one that does. Reading a DXF passes through some of them on the way in: piece H.
- **Commands in use today, all kept:** line, polyline, rectangle, circle, arc, text, edit text, revision cloud; move, copy,
  rotate, mirror, scale, stretch, erase, oops, explode, join, trim, extend, array; undo, redo; cut, copy, paste, select,
  select all; zoom and pan; snap, grid, ortho, polar; and the reads agents use (`entities`, `texts`, `shapes`, `usage`,
  `loops`, `drawing.inspect`, `getvar`).
- **Added in F:** the first table of section 3, nothing else.
- **Everything else is not copied.** It stops being available when ECAD switches, CADCraft's own interface (`--cad-ui`)
  included.
- **Size.** CADCraft's drawing engine is about 108,000 lines without its tests, 79,000 of them commands. The pieces above
  come from about 40,000 to 45,000 lines of it and of the crates beside it, before trimming (an estimate).
- **Not in our page view, to show Carl:** layouts and viewports, tiled views, a turned view, the axes icon, the view cube,
  the isometric grid, block editing, comparing drawings, constraint marks, the hatch dialog, stepping through objects that
  lie over each other, real-time zoom and pan commands, the 3D mouse, the web build, LISP, and CADCraft's menus, command
  line, tool tabs and grip menu. Its interface switch (`--cad-ui`) is gone.
- **What works differently in the window, to show Carl:** letters typed over the page while no command runs start nothing:
  a command starts from the ribbon, a key, Ctrl+K or the command field. A drawing without a project is not saved on its
  own while it is open. A text is clicked in the box of its letters, which goes below the line only where a letter does.
- **Commands that are no commands now:** `table`, `hatch`, `mtext`, `layer.new`, `setvar`, `audit`, the draw order
  commands, block editing and LISP. An agent that asks for one is told it is not a command.

- **Fills and text of several lines, what is not there yet:** buttons for them; a fill on a page (the file has no place for
  one); picking a fill by clicking inside it (its outline picks it); copying a fill with Match Properties; and bringing a
  DXF file's hatches in, or its paragraphs as one text.
- **What a project puts out, old against new.** The demo's DXF files, PDF books and page pictures from `dev` at
  `d982ae987` against this branch's: the same objects, texts and pictures. In a DXF file, a colour's nearest number
  may be a different one, as craft-dxf picks it (the exact colour is beside it from version 2004), and the empty second paper
  space is no longer written.
  Speed, release builds on a project of 32 pages: PDF books three times as fast, DXF files, pictures and opening the
  window the same. Without a window the first page waits about half a second for the list of installed fonts.

## 5. Beside the other work

| Other work | Where it meets this | Rule |
| --- | --- | --- |
| 0.2.8: field-level operations, the format changes of section 3 | `translate/`, `convert.rs` | Side by side: this branch works against `dev` at `d982ae987` and takes in nothing later until the bring-together |
| 0.2.8: saving without Save | CADCraft's save and close prompts | Built in ECAD's own code, not as another CADCraft patch |
| 0.2.12 and 0.2.13: door drawing at true size, printing | `export/` | Goes ahead in `dev`: the scale is ECAD's own code, above the DXF writer. The branch takes it in |
| 0.2.14: theme | `cadcraft-ui-egui` theme | On ECAD's own tokens, in `dev`; the branch takes it in |

- `dev` is not merged into the branch before the [bring-together](#bringing-the-halves-together).
- No more full CADCraft syncs. A single fix is copied when ECAD needs it.
- No new `ECAD-SEAM` patches from now on.

### Bringing the halves together

Done (2026-12-24): joined in `dev`, compared once more, and CADCraft removed. The canvas's tests compare with
`ecad-canvas/tests/recorded/`, written in the last run in which both canvases did the same steps. The points below are kept as they were
agreed; of what was needed from the other half, only the fill's place in the file and its ribbon buttons are open.

Two halves are built side by side: the file, saving, devices, terminals, wires, PLC and BOM in `dev`, and the canvas, the
translator, the page view and the switch on this branch.

- Neither half changes the names or the meaning of the `ecad_canvas` doorway without telling the other.
- This branch changes nothing in the other half's area. What the switch needs there is listed here.
- The comparisons of CADCraft's canvas with ours stay, to be run again on the joined code. CADCraft stays in the tree
  until they pass.
- Then: merge, compare, several full runs, remove CADCraft and the stitching, and sort out the repository's folders.
- No PR into `dev` before that.

**Needed from the other half:**

- A place in the file for a fill: `fill` on a closed polyline and a circle (`Fill`: solid, lines or dots, a colour, and a
  spacing in millimetres on the page). Then `convert.rs` hands it on, the refusal in `item_from` goes, and `fill` and
  `note` get their ribbon buttons and are offered to agents. Trunking and cut-outs take theirs from the panel's style.
- A page's text keeps line breaks already, so multi-line text needs nothing from the file. Whether a symbol's and a title
  block's text may have them is for the file to say.
- `project/mod.rs` stops putting back `space`, `mspace` and `block_edit`, and `project/parts.rs` keeps a page's view
  without a `Space`: our drawing has one space. Then those names, and `layout_space` in `project/owner.rs`, can go.
- `project/owner.rs` stops refusing commands that no longer exist (LISP, block editing, draw order) and answering
  `Start::Lisp`.
- New names in the doorway: `fill` on `doc::Circle` and `doc::LwPolyline`, `doc::Fill`, `doc::FillPattern`,
  `doc::LINE_STEP`, and the commands `fill` and `note`. Code that makes a circle or a polyline gives `fill: None`.
- Opening a project tells the fonts its folder (`Fonts::shared().look_in`), so a text style that names an SHX font finds
  the file beside the project, in the window and for agents. A folder the user chooses is a setting still to be made.
- The comments in `ecad-engine` that say CADCraft where our canvas is meant are reworded when the halves are joined, so
  that both sides don't change the same lines now.
- `UPSTREAM_COMMIT`, kept with each release and history record, goes with CADCraft or gets another meaning.

## 6. The repository afterwards

Decided (owner, 2026-12-24):

- **A new repository, with ECAD's history.** GitHub shows this one as a fork; the new one is not. This one stays, for
  reading only, so that what an old commit, issue or pull request says can still be looked up.
- **The archive comes along,** as `docs/archive/`: it gives the reasons behind what is there.
- **The layout:**

```text
README.md            what ECADCraft is, a picture, how to install it, links
CONTRIBUTING.md      build, test and send a change
HOW-WE-WORK.md       our own rules; AGENTS.md and CLAUDE.md point here
SECURITY.md, NOTICE, ATTRIBUTION.md, LICENSE-MIT, LICENSE-APACHE
Cargo.toml           one workspace, one lock file
apps/                programs people run: the desktop app, the agent server
crates/              the library crates, one job each, with the names they have
plugins/             add-ons for other programs (SolidCraft)
assets/              fonts, app icons, brand, with each one's licence beside it
examples/            the demo project
tests/               test files several crates share
tools/               for developers, never shipped: xtask, the bench, the inspector (`dev/` until then)
packaging/           installers for Windows, Linux and macOS
vendor/              another project's code that we patch, with why and until when (`wgpu-hal`)
docs/roadmap.md      the one list of open work
docs/user/           how to use it, also the help in the app
docs/agents/         commands, the control protocol, MCP
docs/developer/      architecture, build, testing, guards
docs/design/         what each thing is, and why
docs/reference/      the file format, fields, the glossary
docs/briefs/         work in progress only
docs/archive/        finished briefs, designs, reviews and plans, as they were written
docs/images/         the pictures the README shows
.github/             our own checks, release and templates
```

- **What goes:** CADCraft's `crates/`, `apps/`, `docs/`, `lint/`, `xtask/` and other folders, `UPSTREAM.md`,
  `UPSTREAM-PATCHES.md` with the check that reads it, and the `compare` feature. The commit our canvas was taken from is
  kept in `ATTRIBUTION.md`.
- **What is written new, not moved:** the README, the contributing guide, the packaging and the workflows at the root, all
  CADCraft's today.
- **No `scripts/` folder.** A script is a command of `tools/xtask`, in Rust: the same on Windows and Linux, and tested.
  Installer scripts stay in `packaging/`.
- **A README in every folder at the root, every crate and every section of `docs/`,** under the same headings: what it is,
  what it is not, what is in it, what it may depend on, how to test or change it. A folder inside a crate is described in
  the crate's README. `cargo xtask layers`, which checks the crates' READMEs, checks all of them: one that is missing, or
  that names a file that is not there, fails.

In this order, each step a commit or more of its own:

1. The halves are joined, the comparisons pass, and CADCraft and the stitching are gone. Done.
2. The moves, and nothing else, so that a file's history can be followed.
3. Paths and names: the workspace, the files read from other folders, links in the docs, the guards.
4. The READMEs and their check; then the root documents, packaging and workflows.
5. The new repository, made from ECAD's part of the history. A commit named in the archive may have another number
   there; the old repository has the one it names.
6. Every test, a release build and an install on a clean machine. Then the old repository is set to read only.

Making the new repository, and closing the old one to changes, are the owner's to do or to approve at the time.

## Done when

- `cargo tree` for `ecad-desktop` and `ecad-mcp` shows no `cadcraft-*` crate.
- The demo project's PDF, DXF and screenshots match those from before the branch, or each difference is agreed.
- The reference-pack run scores no lower than the last one.
- Pages, the symbol builder and the title block editor use the same canvas, picking and snaps, and offer the same common
  tools with the same keys. No editor has its own copy of one.
- Every tool added is on the ribbon where section 3 says, and Ctrl+K finds it.
- Every command added for agents has its MCP contract test: the transaction, its author, refused with writes off.
- Opening, drawing and editing the large project is no slower on the bench.
- Copyright notices, `ATTRIBUTION.md` and `NOTICE` are checked against every copied file.
- `docs/design/decisions.md` (Upstream CADCraft), `architecture.md` and the layer table describe the new shape.
- The repository has the layout of section 6, is not a fork, and every README check passes.
