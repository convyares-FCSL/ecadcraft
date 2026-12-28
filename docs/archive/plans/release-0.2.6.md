Historical record (2026-12-10). Not current; see [roadmap.md](../../roadmap.md).

# Release 0.2.6: good to draw with, good to print

Status: Approved 2026-12-10, not started
Release ladder: [0.2.4 tidy-up](release-0.2.4.md) → [0.2.5 features](release-0.2.5.md) → 0.2.6
drawing and UI → [0.2.7 full parity](release-0.2.7.md) → [0.2.8 format release](release-0.2.8.md) → 0.3.0 ([roadmap](../../roadmap.md)).

## Goal

0.2.5 gave ECAD its new shell. 0.2.6 makes it good to draw with and good to print:
- wiring that carries its data;
- data entry that never loses an edit;
- drawings at the density of real printed schematics, with movable tags;
- the missing everyday symbols;
- the system's own file dialogs and a Home screen.

The sample drawing and the README screenshots are redone to show it. The release ends with a UI pass over what
changed and a hand test.

Sources:
- the earlier draft of this brief;
- an engineering review of 0.2.5 (2026-12-06), whose item ids are kept below (B, M, m);
- the reference drawing pack bench (2026-12-07);
- the stage 2 UI design's build order (steps 1–10 shipped in 0.2.5);
- the 0.2.5 UI hand tests.

Sizes: **S** is up to 1 day, **M** 2–4 days, **L** 5 days or more, for one worker.

## Decided

- **Sizes come from the reference drawings.** Every default text height, symbol size, grid and line weight is
  measured on the printed reference drawings and matched. The bench's first measurements are the starting
  point:
  - grid 5;
  - starter symbols at half their 0.2.5 size;
  - tag text 1.9 mm;
  - wire labels and cross-references 1.5 mm;
  - terminal text 1.2 mm;
  - title-block captions 1.5 mm and values 2.5 mm;
  - heavy line 0.35 mm.

  ECAD's style height is the cap height, not the printed font size. Projects on the built-in styles redraw at
  the new sizes; a project's own styles stay as they are.
- **Terminal wire numbering:** pass-through is the default, as in 0.2.5. A new number on the far side is a
  choice per terminal, with a default per strip.
- **One sample project, done well.** The demo becomes a tidy, real job. The five sample projects of the stage 2
  design come after 0.2.6.
- **The review was re-checked on 0.2.5 (2026-12-10, by reading code):** 7 findings are fixed (B2 the panel page
  from the UI, m1, m2, m10, m15, m19, P2), 25 are open and 8 are unclear. The items below carry only what is open.
  Each unclear one (M1, M4, M9, M12, m5, m16, P3, P6) gets a headless test on the demo project first, in the lane
  that owns it; it is worked on only if that test fails.
- **Format additions** (terminal numbering, tag anchors, cores as data): pre-v1, so no migration. The demo is
  regenerated each time the format number moves.

## Must

### A. Fixes and groundwork

| # | Item | Size |
|---|---|---|
| A1 | **History:** the revision pill and History summary show the wrong latest revision ("Rev A C*"); a branch shows "0 ahead" after a change; the engine still labels a checkpoint "New Version" | S |
| A2 | **Calculations and Panels:** Heat with no enclosure reads "-0 W"; Feeds lists loads as a dash; a function's page count misses pages showing its devices; Panels ▸ 3D's Layout card is empty | S |
| A3 | **Pack bench bugs:** the plate drawn past the sheet's top border at 1:5; a PLC card frame slanted over a symbol; rail numbering in Checks not in plate order; a size that needs a depth from a front view; short typed tags padded; no revision scheme that starts at 0 | M |
| A4 | **Placing and selecting:** Dismiss leaves placement armed (M8); a single click selects several objects (M12); tag numbers skip after undo and lamps default to H, not P (m7); undo rows in History read as new actions (m18) | M |
| A5 | **Terminal strips** take the page's function and location, and keep the PE type (M13) | S |
| A6 | **Open and delete:** a file from an older ECAD is refused as older, not "damaged", and a failed open leaves the file untouched; `deletepage` with ECAD content (#139); `cableedit` swap without an empty `set` | S |
| A7 | **Accessibility in the widget kit:** fields named by their visible words, with the id as a description; tables follow a language change; a keyboard way to move the bottom bar; a test that no accessible name looks like an id | M |
| A8 | **Code health:** merge field lists derived from the struct definitions rather than listed by hand (a refactor PR of its own, behaviour unchanged); `zip` 2 → 9.0.5 in the SolidCraft plugin's pack tool | M |
| A9 | **French and German** for the ids 0.2.5's UI update left in English, and the engine's messages (check sentences, History labels, counts built from English words) through the catalog (P5) | M |
| A10 | **Words and leftovers:** checks stop crying wolf (a supply's open end, a spare core as an error, the double full stop; m9); no internal ids in the UI (symbol keys, "Symbol type", prefix table keys; m17); one product name, ECAD (P1); setting a page type to Panel layout says how in words and the Book's ▾ menu offers it (B2 leftovers) | S |
| A11 | **Wheel labels** shown on the wheel, not only on hover (P4) | S |

### B. Wiring and data entry

| # | Item | Size |
|---|---|---|
| B1 | **Wire tool:** stays on until Esc; a free end finishes by double-click and is never dropped silently; W always starts Wire; wires route **orthogonally**, the elbow picked by the mouse, when drawing, joining and in the preview (M6) | M |
| B2 | **Wires carry their data:** the chosen potential sticks to the wire and its wire type (size, colour) applies; the wire list, the Wires table and Power follow potentials, so Power finds the loads on 24 V; potentials are picked from clickable choices while drawing (M1, M2) | L |
| B3 | **One label rule:** number, potential, size and colour combine the same way everywhere, and the number is never dropped. The wire panel in Properties shows for every wire, one with no net included, and the wheel's Wire settings opens it, not project numbering (M7) | M |
| B4 | **Terminal numbering:** pass-through or a new number, per terminal and per strip (format addition) | M |
| B5 | **No lost edits:** the right panel keeps its fields in place while typing; select-all then type replaces; tags are validated and kept as typed, or the digit rule is said (M3–M5) | M |
| B6 | **Device ratings:** one datasheet block for every device kind ("Rated current (A)", "Size W×H×D (mm)"); the BOM rating columns list only fields in use and say where to set a missing one (m8) | M |

### C. Better-looking drawings

| # | Item | Size |
|---|---|---|
| C1 | **Print sizes** from the reference drawings (Decided, above), on every default style and starter symbol | L |
| C2 | **Movable tags and labels:** each tag, terminal and connection label gets an anchor (N, NE … NW), kept per item, with a default per symbol kind; it follows the item when moved and is quick to change (format addition) | L |
| C3 | **Missing symbols:** switch-disconnector (main isolator), motor circuit breaker with aux, 3-pole MCB, overload relay; search finds them by everyday words (B1) | M |
| C4 | **Overlaps:** wire labels over tags, references over the revision block; checked again after C1 | S |
| C5 | **The sample drawing and the README screenshots.** The demo is redrawn as a real, tidy job: a starter with isolator, motor breaker and contactor; a control page; terminals; a cable; a panel layout; and report pages. It is judged on printed A3 against the reference drawings. The main README's screenshots are retaken from it, the drawing first, by a script that regenerates them, so they stay current. Last in C | M |

### D. Home and files

| # | Item | Size |
|---|---|---|
| D1 | **The system's own file dialogs** for Open, Save As (can make folders), export folders, Place drawing and 3D export, behind registered commands so agents still pass a path. Plain results and errors ("Saved to …") (M10, m11–m13) | M |
| D2 | **Home:** the New project dialog also picks the standard; What's new in this release; Close back to Home; opening keeps the current project until confirmed (m12). Recent projects and the name-and-folder dialog shipped in 0.2.5 | S |
| D3 | **Opening on the background pool** with a progress state | M |
| D4 | **Output names:** DXF and PDF files zero-padded, prefixed with the project, safe characters, with a default folder (m11) | S |

## Should (as lanes free up)

| # | Item | Size |
|---|---|---|
| E1 | **Cables made up in their cores table:** cores held as data (a count or a list of names, not told apart by a trailing comma); each core has its size, colour and group; the Cable type cell can create a type; one cable panel everywhere; the cable tag drawn on the sheet; one word for spare (M11; format change) | L |
| E2 | **Reports as pages in the book:** each report sheet a page with its own title block and "last generated" ([058-paged-reports.md](../briefs/058-paged-reports.md); re-check its paths first) | L |
| E3 | **Locations and functions editor:** slices S1–S4 of [structure-tree-design.md](../designs/082-structure-tree.md), the groundwork for 0.2.8's trees (m4) | L |
| E4 | **Panel layout:** placed footprints can be selected and dragged along the rail (M9); terminals placed at their own widths; a legend for boxes with no size; the Devices panel says placed or not (m16) | M |
| E5 | **PLC racks and cards from Project ▸ PLC** without drawing them; "new folder" from Add to project as one undo step | M |

## Later (not this release)

- **Power UI, the rest** ([design](../designs/power-and-potentials.md)): after B2's potentials and B6's ratings.
- **Drawing from 3D, the rest** ([solidcraft-link-design.md](../designs/079-solidcraft-link.md)), and the live SolidCraft
  link.
- **Pack gaps beyond the top ones:**
  - the PLC card drawing;
  - cables across pages;
  - shield and twisted-pair glyphs;
  - one device with two main symbols;
  - contact tables;
  - contents and revision columns;
  - cable-type and fuse lists;
  - busbars.

  These come before 0.3.0's check against the pack.
- **Agent:**
  - typed `structuredContent` with `outputSchema`;
  - a writer lease;
  - the agent working on its own branch.
- **History graph:** showing a fork and its merge.
- **Still greyed in the UI:**
  - Import DWG;
  - templates;
  - the part catalogue (0.4.0);
  - Snippets;
  - Makers;
  - `.ecadlib`;
  - Publish's watermark, bookmarks and revision clouds;
  - Compare;
  - automatic backups;
  - People and approval;
  - Network and Tests.

## How the work runs

- **Lanes:** four from the start, A to D, each a `feature/0.2.6-<name>` branch into `dev`.
  - A lane that frees up takes the next Should item.
  - E1 follows B, since it touches the same wiring and cable code.
  - E2 follows D.
- **Tests:** every fix starts with a headless test, on the demo project, that fails without it. Hand checks are
  for look only.
- **Release:** a UI pass over what changed, a hand test on a clean, stamped release build, then the QA gate into
  `main`.
- **Rough size:**
  - Must: about 6–7 weeks of worker time.
  - Should: about 4 more.
