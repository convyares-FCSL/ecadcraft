Historical record (2026-12-13). Not current; see [roadmap.md](../../roadmap.md).

# Release 0.2.7: full parity

Status: Approved 2026-12-13; released as 0.2.7; the items in "Before the tag" were finished in 0.3.0
Release ladder: [0.2.4 tidy-up](release-0.2.4.md) → [0.2.5 features](release-0.2.5.md) →
[0.2.6 drawing and UI](release-0.2.6.md) → 0.2.7 full parity → [0.2.8 format release](release-0.2.8.md) →
(more 0.2.x releases, up to 0.2.15, if parity needs them) → 0.3.0 ([roadmap](../../roadmap.md)).

## Goal

A person through the UI and an agent through MCP can each recreate the reference drawing pack **faithfully**:
the same content in the same form, so a technician can build the panel and fault-find from the book.

0.2.6 brought sizes, density and wiring data up to the pack. On the 0.2.6 bench run every text kind but two and
every starter symbol but two print within about 5% of the pack, and 37 of 43 pages are recognisable, but none is
faithful yet. What stops them now is **form**: the frame and title block, the grid and reference format, the report
page forms, the wire label, and a few things the model cannot yet say.

Sources:
- the reference drawing pack bench on the 0.2.6 build (2026-12-13; private, numbers only here);
- the owner's 0.2.6 hand test, re-checks and review;
- the owner's decisions of 2026-12-12 and 2026-12-13 (ladder, panels, checks, shortcuts, languages, measure).

Sizes: **S** is up to 1 day, **M** 2–4 days, **L** 5 days or more, for one worker.

## Before the tag

An independent review found that the latest redraw of the reference pack looks right and is wired wrong in places,
and that the app's checks said nothing above a note. In this order:

1. **Compare circuits, not only pictures (M).** The machine in the reference pack is written down once as data (which
   connection points join, the strip links, the BOM quantities; private), with the pack's own mistakes put right, and a
   redraw that differs fails.
2. **Close the traps (S each).** Enter in the symbol search takes the match shown, not the last symbol; the wire tool
   does not carry on across a contact of the device it has just reached; an 8-channel thermocouple card numbers its
   connection points as such whichever cell comes first; the same part listed twice on one device is reported.
3. **Circuit checks (M).** A contact, coil or load with both sides on one net; a supply that goes nowhere; terminal
   blocks that share a potential with no link between them; a power supply's two outputs joined. They are listed above
   the notes.
4. **The full suite is green.** The slow tests and the large bench had fallen behind the product code; they run once in
   full on `dev`; later fixes get the quick check and the tests for the code they touch.
5. **Memory of the app's own tests.** A run with six threads is thought to have filled 32 GB; measure it, and fix it if
   the app keeps memory it should release.
6. **Redraw the pack again**, without its mistakes and compared by circuit: the script's own wiring faults are fixed
   first, then one full run. The owner also redraws it by hand in the app, in the owner's own time, compared by circuit as
   pages are finished. Then the owner's trial.

**The pack is not the standard.** It shows what the app has to be able to do. Where the app's own way is clearer or safer
than the pack's, the app's way stays; nothing is changed only to match the pack.

The owner's hand redraw and first real job start once 1 to 3 are in the build, and are kept with the exact build that drew them.

## Decided

- **The measure is the technician.** A drawing is worth what a technician can build and fault-find from. The bench
  scores each page first on technician tasks, then on sizes, legibility, layout, content and form against the pack
  (below). "Faithful" means the same machine, complete and without the pack's mistakes, not the
  same look; the task scores show the steps towards it.
- **Parity is both ways.** Anything a person can do in the UI an agent can do through MCP, and the reverse. A gap
  either way is a defect in this release.
- **Define before filling.** Where the same thing appears in several places, the release first writes down what
  each thing is and what belongs in it (in the architecture docs, as was done for Saving), gets the owner's yes,
  then builds. The panels review (E1) is the first case.
- **Stored data before 0.2.8.** The gaps that need new stored data (D below) are settled in this release, so
  the 0.2.8 format work freezes the right shape.
- **One finish branch, one record-version bump** for the whole release, as in 0.2.6.
- **The release branch is cut at the end; `dev` never freezes.**

## The bench and its measure

**B1. Technician tasks per page (S–M).** Each page is scored on the tasks it serves, each as done, done with
effort, or not possible from the drawings:
- trace a circuit from supply to load;
- find where a wire lands, with its number, size and colour;
- follow a cross-reference to another page and back;
- find the part to order for a device;
- find a device in the panel;
- fault-find from a symptom (which contacts, fuses and terminals to check, on which pages).

Then sizes, legibility, layout, content and form, each on a short scale. Every run keeps its own dated folder in
the private bench; none is deleted.

**B2. Re-lay the bench (S–M).** The bench pages still use their old 10/20 mm column spacing; the pack uses 5 mm.
The bench is re-laid on the pack's positions, its own project symbols scaled to the pack, and the commands it has
not tried yet are tried first (the title-block editor and logo import, custom revision columns, the IO-Link
point setting, accessory and metre BOM lines). Some gaps may close with no code change.

## Must

### D. Stored data (settled before 0.2.8)

| ID | Item | Size |
|---|---|---|
| D1 | **Sub-device tags.** A connector, a rack slot or card, a connector half or a terminal level belongs to its device and prints with it (`device` + `sub-part`). The relation is data, not a spaced tag (spaced tags are refused since 0.2.6). BOM and terminal pages read it. | M |
| D2 | **One device, several main symbols.** A device drawn more than once as a main symbol (a heater with its sensor, a CPU drawn apart from its rack, an earth bar drawn at several points). | M |
| D3 | **A cable across pages:** the same cable on different wires per page, two marks of one cable on one page, and a cable continued to another page. | M |
| D4 | **Per-contact description** in contact tables. | S |
| D5 | **Fuse → circuit served,** for the fuse list. | S |
| D6 | **A busbar as an object** with a BOM line. | S |
| D7 | **Front-view footprint size (width × height)** without an invented depth. | S |
| D8 | **PLC cell points as the hardware has them** (voltage and current inputs, temperature cells across their own wires). | S–M |

### P. Drawing and page forms

| ID | Item | Size |
|---|---|---|
| P1 | **Frame and title block as the pack:** logo, company block, status, this/next/total page, a revision band with drawn, checked and approved and their dates. Try the frame editor first (B2). | S–M |
| P2 | **Grid and references:** columns lettered, rows numbered, references as `page-column-row`, all as a project setting with the current form as one choice. | S |
| P3 | **Wire label box:** number, size and colour stacked in a small box across the wire, as a style choice beside today's single run. | M |
| P4 | **Tag display:** the bare tag on the drawing, the location shown by its box (a project setting). | S |
| P5 | **Terminal text and ratings on symbols** up to the pack (both about 17% small). | S |
| P6 | **PLC card drawing:** a card built in several steps stays one frame, outputs drawn the right way round, labels clear of each other, a spare card inside its rack. | M |
| P7 | **Cable marks:** shield, twisted pair, drain, length text (the shield is already data). | S–M |
| P8 | **Terminal strip page form:** targets with wire numbers, page references, PE colours, internal link dots, the cable box with type and part, core colours, destinations, end plates. | M |
| P9 | **BOM page form:** one row per part with all its marks, the pack's columns, ruled cells, location headings. | S–M |
| P10 | **Cable-type list** report page. | S |
| P11 | **Fuse list** report page (with D5). | S |
| P12 | **Cable list form:** from and to as locations, maker and reference columns. | S |
| P13 | **Revisions page:** validated and verified with their dates, oldest first, the date format as a setting. | S |
| P14 | **Contents form:** revision, date and folder columns, over more than one sheet. | S |
| P15 | **Cover template:** notes, a colour legend and the link-symbol example as page content. | S |
| P16 | **Panel layout views:** crop and several views per page, so a panel can print as an overview page and a detailed page per DIN rail; device pictures, rail notes with leaders, a cable-entry heading. | M–L |
| P17 | **Symbol details:** the transformer as a box with taps and link bar, the motor size, solid-state relay points, ratings drawn on symbols. | S |
| P18 | **Wires on dense pages:** the router avoids existing wires and symbols (no stacked or wandering runs, no new wire drawn over an existing one); judged on the bench's densest pages. | M–L |

### A. Agent reach

| ID | Item | Size |
|---|---|---|
| A1 | **Tables on a page for agents.** A person can draw a table; an agent cannot. Agents get the table command (or a typed equivalent). | S |
| A2 | **A reach check:** a guard that lists every UI action and its MCP command, so a new UI action without one fails CI. | S–M |

### E. The UI the parity work needs

| ID | Item | Size |
|---|---|---|
| E1 | **Panels defined, then rebuilt.** Write what each right-hand panel is and holds, for the owner's yes, then rebuild: **Page** (the open page), **Device** (device-level: part, rating, datasheet, links to its symbols), **Symbol** (this drawing of it: which texts show, the position as one control with a pop-up, text placement and size), each with its own checks inline and an empty line when nothing is selected. Project-wide Checks become a full screen beside Revision and Publish, opened from the bottom counter, with filters and go-to. Includes the tag position reading in Properties and Properties refreshing after a drag or a language change. | L |
| E2 | **Languages at the source:** library categories and symbol names through the catalog, checks that give their values as data with sentence templates, compass letters and contact words, longer German and French words fitting, and a guard over every screen (not only the demo's). | M |
| E3 | **Shortcuts:** every shortcut listed in Settings and rebindable as a program setting (a bindings file the user can edit); search on Ctrl+Space with Ctrl+K kept. | S–M |
| E4 | **The rest of the UI rethink as parity needs it:** Settings restructure, top bar, ? and Home, the selection dock, the Symbols panel, Publish renamed Release and Output renamed Publish. Each screen is agreed by look first. | L |

## Later (not this release)

- **0.2.8, the format release:** saving without Save (a short buffer and autosave into the file, history rows with
  Revert this session) first, then the codec decision, migration, snapshots, versioned defaults, field-level ops
  and the freeze statement ([release-0.2.8.md](release-0.2.8.md)).
- Anything the bench shows is not needed for a faithful pack or a technician's tasks.

## How the work runs

- B1 and B2 first, so every later item is measured against the same bench.
- D items, then the P and A items that need them; E1 starts with its written definition while the bench work
  runs.
- Lanes as in 0.2.6, with the lean rules in `HOW-WE-WORK.md`; everything lands on one finish branch and one PR.
- The release ends with a bench run scored on B1, the owner's hand test on a stamped build, and the tag on
  `dev`.
