# ECAD roadmap

The plan, release by release, and the work that has been put off. Open work, each release's plan and each
piece of deferred work, is a brief in [briefs/](briefs/README.md).
Near releases are firm; later ones are headlines and will change as we learn. Background:
[road to v0.1](archive/plans/roadmap-v0.1.md) and the
[roadmap review](archive/discussions/roadmap-review-2026-11.md).

**How we work.** Each feature has its own long-lived `feature/<name>` branch, and its steps are commits on
that branch, not separate PRs. The whole feature reaches `dev` by one PR after one review and one fix round.
A release is a QA gate from `dev` to `main`: the full suite, the slow tests, the full bench and an owner
trial. `dev` carries the next version with `-dev`; the gate drops the suffix and the
`ecad-v…` tag follows. Every visible change is checked side by side against the UI design boards.

## In progress

What is being built now, so a contributor can see what is taken before starting. The live list is the
[open pull requests into `dev`](https://github.com/convyares-FCSL/ecadcraft/pulls?q=is%3Apr+is%3Aopen+base%3Adev):
each feature is one long-lived `feature/<name>` branch with one draft pull request. This section changes only
when a feature starts or lands.

**0.2.7, full parity** (below): built and on `dev`, not tagged. What is left is making its drawings trustworthy
([what is left before the tag](briefs/release-0.2.7.md#before-the-tag)). `dev` carries `0.2.7-dev`.

**Next:** 0.2.8, the format release (below). Work that is planned but not started is in the releases below and in
[briefs](briefs/README.md); if you want to take one on, ask in Discussions › Proposals first.

## Who it is for

A small production team, or one electrical designer, who has to design and release a panel without the resources a
mechanical department has. The promise: a small panel, drawn, checked and issued in a day, with a drawing the
workshop can trust. Draw first and choose the parts later; one file; no database and no server.

What follows from it:

- **Right before broad.** A drawing that is wired wrong and looks right is the worst fault the app can have. Circuit
  checks are a main feature.
- **Real jobs lead.** The owner draws real jobs in it, and what slows them down goes to the top of this list.
- **The first public release is most likely 0.5.0**, once the libraries hold the common manufacturers' parts and
  cables. From that release on, every version opens the files of every earlier public one. Before it there is no
  backward compatibility, so the base stays clean.

## What we aim for

A panel book an engineer would hand to a panel builder, done better than the tools it replaces:

- **Frame:** A3 pages with a lettered column grid and numbered rows; every reference names a page, a column
  and a row. Page numbers are chosen by the designer (`100`, `105`, `110`…), not counted.
- **Title block:** a revision table with status, function (`=`) and location (`+`), the project and drawing
  title, the drawing number, and this, next and total page.
- **Conductors:** each drawn as it is wired, labelled with its wire number, cross-section and colour
  (`L-01 2.5 Brown`); every conductor on one potential shares the number. Cable cores are labelled at their
  ends.
- **Devices:** IEC tags (`-K01`, `-Q03`), dashed location boxes, contact references under contacts, contact
  mirror tables under coils, PLC cards with channel labels.
- **Generated pages:** cover, revision list and contents, BOM by location, a graphical page per terminal
  strip (jumper bars, cables and cores), a cable-type list and a cable list.

## Released

### v0.2.6, December 2026

Tagged `ecad-v0.2.6` on `main`; the build reports `0.2.6`. [Brief](briefs/release-0.2.6.md).

- **Drawing:** wires that carry their data (potentials, sizes, colours, a wire panel), orthogonal wires that go
  round symbol bodies, movable tags, drawings at printed density, the isolator and motor-breaker symbols, the
  grid, snap, ortho and connection-point toggles.
- **Data:** cables made up in their cores, terminal clamps, the locations and functions editor, PLC racks and
  cards from the table, panel layout footprints.
- **Pages and files:** reports as pages of the book, system file dialogs, Home with a standard on New, a sample
  project, and the Saving guide in Help.
- **Format:** record version 11.

### v0.2.5, December 2026

Tagged `ecad-v0.2.5` on `main`; the build reports `0.2.5`. [Brief](briefs/release-0.2.5.md).

- **Features:** a recovery journal for unsaved work; typed agent reads, `connectpoints` and dry runs; the panel
  layout page (enclosure, plate, door, devices at size); DXF export; power, enclosure heat and the potentials editor;
  the SolidCraft link (export for 3D, drawing from 3D) and the SolidCraft plugin that builds the panel; French and
  German; the agent panel and its status in the app.
- **UI:** a new title bar and Home, a ribbon per workspace, nine workspaces (Ctrl+1 to Ctrl+9), Settings as a
  floating panel and built-in Help.
- **Format:** record version 6.

### v0.2.0, 14 November 2026

Tagged `ecad-v0.2.0` on `main`. That build still reports `0.1.0-dev`; versions follow the tag from 0.2.5.

- **Engine:** a live MCP bridge, so an agent can draw in the running app; multi-level terminal blocks;
  connector devices with mating halves; PLC racks, cards, channels and an I/O list; graphical terminal-strip
  pages; a complete BOM; the symbol builder; continuation references; the style model with wire types.
- **UI:** a calm shell with one bar at each edge, panels that pin or float, inspector tabs, a page well,
  and the Draw, Project, Library and Publish workspaces.
- **Measured:** recreating a real 43-page drawing pack went from 12 to 34 recognisable pages.

## Next: v0.3.0, the functional core

The ladder to 0.3.0: 0.2.4 tidy-up → 0.2.5 features → 0.2.6 drawing and UI → 0.2.7 full parity → 0.2.8 the format
release → 0.2.9 issue and share → 0.2.10 theme and first impression (more 0.2.x releases, up to 0.2.15, if
real jobs need them) → 0.3.0, the functional core done well: good structure, a good build checked against the reference drawing
pack, and the solid foundation the `.ecadlib` libraries build on. Datasheet values (ratings, dissipation,
sizes) are typed on a device's part set until the parts catalogue arrives in 0.4.0. Each release from 0.2.4
has a release brief in [briefs/](briefs/README.md).

### 0.2.1: foundations (on `dev`)

- **Device-first model.** The device is the master: location, function, part number and every other
  device-level value are stored on it. Every symbol is an equal representation, typed by its definition
  (head, contact, pole, connection point, connector half), with derived parent, child and sibling relations.
  Location and function boxes *propose* a value and ask when it conflicts. The project keeps one list of
  functions and locations, with rename and merge.
- **Performance.** The BOM column change, strip build and PLC rack drop under their targets.
- **CI.** The full suite runs in parallel (nextest and sharded slow tests).

### 0.2.2: pages, title blocks, PLC signals, ratings (on `dev`)

- **Page types and Settings ▸ Pages and sheets.** Each type brings its sheet, frame, title block and zones.
  Pages number from 1; a folder can carry a start number, with a Renumber pages button.
- **Generated front pages:** a cover with notes, wire-colour and symbol legends, revision history and
  contents, all kept up to date.
- **Title block editor** (Library ▸ Title blocks), and a built-in house-style border.
- **PLC signal list:** a card editor, and one-way import and export of tags by CSV (no live sync).
- **Wire and cable rating checks**, and volt drop. Rating tables are supplied by the user.
- **Shared UI components**, a style guide and a guard against hand-rolled controls.
- **Cable manager:** build cables in Project ▸ Cables, then assign them in the drawing.

### 0.2.3: tidy-up and improvements (on `dev`)

- **Error handling:** typed error enums per library crate (`thiserror`), `anyhow` with context at the
  program edges; no `Result<_, String>` in the libraries.
- **Types instead of strings:** property keys, catalogue words, roles, check kinds and units (mm, A, V, °C)
  as enums and newtypes; typed command parameters.
- **One update pipeline:** a single classifier of what each edit touches, and one trait for every derived
  view.
- **Structure:** feature folders in every crate, the electrical domain apart from the engine adapter,
  developer tools under `dev/`, a README for every crate, the domain words everywhere (connection point,
  terminal block, jumper bar, references, reports).
- **Docs:** user guides by feature, developer and agent guides, one decision log, the history archived.
- Every change adds a guard (a ban at zero, an exhaustive match, a contract test) so it cannot regress.

### 0.2.4: bring upstream across, tidy up (on `dev`)

Upstream CADCraft sync, typed commands end to end, the bugs and debt the 0.2.3 end gate and the engineering
reviews found, and the guard follow-ups. Brief: [release-0.2.4.md](archive/plans/release-0.2.4.md).

### 0.2.5: features

New features on the tidied framework: a recovery journal for unsaved work, an ECAD-domain agent tool set,
languages for the UI string table, the panel layout page (plate and door, rails, trunking with fill %,
cut-outs, dimensions, devices placed at real size), power (the load tree, budgets per source, enclosure heat),
a potentials editor and DXF export. Brief: [release-0.2.5.md](briefs/release-0.2.5.md).

### 0.2.6: good to draw with, good to print

Wiring that carries its data (potentials, sizes, colours, a wire panel, orthogonal routing), data entry that never
loses an edit, drawings at printed density from the reference drawings with movable tags, the missing isolator
and motor-breaker symbols, system file dialogs and a Home screen, a sample drawing and README screenshots that
show it; then cables made up in their cores, paged reports and the locations editor. Brief:
[release-0.2.6.md](briefs/release-0.2.6.md).

### 0.2.7: full parity

A person through the UI and an agent through MCP can each recreate the reference drawing pack faithfully. It
starts with a re-run of the drawing-pack test; the gaps it finds are the work. Also the panels defined before
they are rebuilt (page, device, symbol, checks), languages translated at the source, and shortcuts listed and
rebindable in Settings. Before the tag: a redraw is compared with the reference pack as circuits, not only as
pictures, and the traps that make a wrong drawing are closed. Brief: [release-0.2.7.md](briefs/release-0.2.7.md)
(approved).

### 0.2.8: the format release

Saving without Save (a short buffer and autosave into the file), the codec decision, migration, snapshots
apart from the model, versioned built-in defaults, field-level ops and the written freeze statement; locations
and functions as trees (`+SITE+ROOM+CP1`). Brief: [release-0.2.8.md](briefs/release-0.2.8.md). Added to it:

- **Autosave in a syncing folder.** Tested on OneDrive and on a network drive before saving without Save is built,
  because many small writes to one file can make conflict copies there.
- **An older file is called older**, never "damaged".

### 0.2.9: issue and share

What a small team does with a finished drawing. It follows 0.2.8 because comparing and joining need the settled
stored form.

- **Compare two revisions:** what changed between revision A and B, as a list and marked on the pages.
- **Join two copies** of a project that two people worked on, with the conflicts shown. Merge takes only a branch in
  the same file today.
- **Shared folders:** what works on OneDrive and network drives, said plainly in the app and the guide.
- **A door and plate drawing at true size:** a DXF whose holes measure what they are. Today it exports at the page's
  scale, so a 22.5 mm hole on a 1:4 page comes out at 5.6 mm.
- **Wire labels for the ferrule printer:** a label list to export.
- **Print the whole book quickly**, and Print from the app itself.

### 0.2.10: theme and first impression

- **A new theme.** The name stays ECADCraft until a better one is found, at the latest before the first public release.
- **Two or three ready-made styles** (a UK and EU panel first): pick one, add a logo and draw. The full list of
  settings moves behind Advanced.
- **No dead buttons:** what is not built is not shown.
- **A first drawing that feels quick:** a clear sheet on a laptop screen, search that finds a symbol by its everyday
  name ("emergency"), saving to Documents, and Report a problem that goes somewhere.

### In parallel: leaving CADCraft

A long-lived branch of its own, worked on beside the 0.2.x releases, that ends ECAD's life as a CADCraft fork
([brief](briefs/leaving-cadcraft.md)). It starts with one step in `dev`, before 0.2.8; the rest is merged in 0.3.0:

- **The doorway, in `dev` before 0.2.8:** one small crate becomes the only one that may touch CADCraft, holding an approved
  list, and a check keeps it so. No change in behaviour.
- **Outputs:** DXF, PDF and printing move onto the shared `craft-libs` crates.
- **An ECAD canvas crate** of our own, based on CADCraft's work with our changes: the drawing, snaps, grips, selection,
  the command prompt and the editing commands ECAD uses, and nothing else.
- **A review of CADCraft's commands** for useful ones ECAD has not connected yet.
- **Attribution and licences** of everything carried over are kept.

`dev` is merged into the branch often, so it does not drift. Nothing on it holds up a 0.2.x release.

### 0.3.0: release

- **The branch that leaves CADCraft is merged and the repository reorganised once,** when the 0.2.x releases and the
  branch are both done: no seam, ECAD at the root, without the CADCraft workspace or its documents, licence and
  copyright notices kept. Full testing follows, then the release.
- **The names inside the file are settled before the freeze:** whether `.ecad`, `.ecadlib` and the `ecad` words inside a
  project stay if the app's name changes later.
- The functional core checked as a whole, the QA gate, and a re-run of the drawing-pack test against the
  reference pack.
- **The format freezes** (below).
- **The README's screenshots** retaken from the 0.3.0 app, with diagrams.

## Format freeze at 0.3.0

From 0.3.0 the `.ecad` format is frozen: a release can open every file an earlier frozen release wrote. Until
then older files need not open. The freeze is entered only when every item of
[the format release](briefs/release-0.2.8.md) is done:

- the codec decided and settled (`json/1` with its Zstandard setting, or `bin/1`);
- migration: an upcast layer, and a golden corpus of every released version that opens and verifies;
- snapshot chunks apart from the live model types, or declared a rebuildable cache with its own number;
- the invariant check of a loaded snapshot run in release builds, always or in the background;
- [versioned built-in defaults](briefs/versioned-defaults.md), and unparsable stored values shown as Checks
  rows;
- field-level modify ops as the stored form of typed fields; branches and merge frozen deliberately or marked
  experimental;
- [forward compatibility of stored words](briefs/forward-compatibility.md) decided;
- the salvage test: a file with damaged redb pages opens read-only at what verifies, or is refused, and never
  crashes;
- one written statement of what "frozen" covers: records and ops, chunks, meta and the `.ecadlib` seams.

## Not yet placed in a release

Features planned before the tidy-up releases, waiting for their place in the feature list:

- **Tests and FAT:** tests generated from the PLC list, retest when something changes after a pass, and a
  printable FAT sheet.
- **Network:** ports, cables, VLANs and zones, with a generated topology drawing.
- **Ladder drawings, the US style:** two vertical rails with the circuits as horizontal rungs, one or two ladders on a
  page; numbered lines down the side, prefixed by the page number; device tags and wire numbers that can come from
  the line; references by line number, with a coil's contacts listed beside its rung; inch sheets. US symbols and
  tag letters come with the `ANSI` library in 0.4.0; the ladder page itself is separate work.
- **Title blocks built from elements:** frames and title blocks as two libraries; blocks made from revision,
  field, notice and logo elements.

## Later (headlines)

- **DWG import and export:** expected to be the first thing outside users ask for; to be decided before the first
  public release.
- **An in-app agent chat:** a chat section in the Agent panel that calls a model through an API. MCP stays
  the way agents connect.

### v0.4.0: libraries, parts and standards as data

- **The `.ecadlib` library format:** readable text (a folder of small TOML files, CSV for large tables),
  easy for anyone to write and review, validated by a checker, versioned by content. Projects keep
  embedding what they use.
- **Layered libraries:** `ecadstd` (ECAD's own neutral base), then `IEC` and `ANSI`, each carrying its
  letter codes, colours, grid pitch and calculation method. A company library can sit on top. A project
  picks its standard.
- **Symbols reviewed group by group** against real drawings, keeping what engineers use. All symbols are
  independently authored; no standards database is reproduced.
- **Symbols on an abstract grid**, so inch and mm standards both get correctly proportioned symbols and text.
- **The parts catalogue**, which gives ratings, power, heat and panel layout real data: the common manufacturers'
  parts, cables included. Parts live in separate `.ecadlib` files (EU, US, a company's own), never built in; where
  each manufacturer's data comes from, and whether it may be shipped, is settled first.
- **Everyday symbols still missing:** emergency stop, safety relay, drive and plain earth.
- **Calculations from first principles** (volt drop, current rating) where possible, validated against
  licensed tables rather than shipping them.
- **Image logos** in title blocks.
- **A standards review:** what may be built in, what stays user-supplied, how to describe it.
- **House style and example projects.** A generic border in the house style, and public example projects
  in an `examples/` folder, from a small motor circuit to a full machine:
  - power distribution with drives;
  - a 24 V supply with UPS and electronic circuit protection;
  - a small PLC with fieldbuses;
  - a safety circuit;
  - a motor circuit with its terminal strip.

### v0.5.0: manufacturer data and the first public release

- PLC exchange formats beyond CSV (for example TIA Portal and TwinCAT tag tables).
- Wider manufacturer part data and device templates.
- **The first public release**, marked as a preview, most likely here, under the app's final name:
  - an installer built on GitHub, tried on a PC with no developer tools, with nothing of the builder's machine in it
    and the licences of everything inside listed;
  - a one-page website: a good drawing, a one-minute video, who it is for and what it does not do;
  - three short videos: a first circuit, a cable and a terminal strip, issuing the PDF;
  - three people outside the project draw a page first, and what stops them is fixed.

Out of scope on purpose: hazardous areas, functional-safety calculations, 3D and automatic wire routing. 3D panel
layout is done in SolidCraft, through the panel exchange file.

## Deferred

Work that has been put off, one line each; each has a draft brief in [briefs/](briefs/README.md) with what is
needed to pick it up again. Nothing listed here is built. Add a line and a draft brief when work is deferred;
remove the line when the work is approved and started. The list as it stood before 0.2.3's docs restructure
is in the [archive](archive/plans/deferred-work.md).

- **Paged reports**, 0.2.6, with the open question of report sheets as pages of their own: the paged-reports
  brief and design in [briefs/](briefs/README.md).
- **Versioned built-in defaults**, 0.2.8, before the format freeze:
  [versioned-defaults.md](briefs/versioned-defaults.md).
- **Forward compatibility of stored words**, 0.2.8, before the format freeze:
  [forward-compatibility.md](briefs/forward-compatibility.md).
- **Panel layout's remaining parts** (Devices list Size and Mounting columns, the trunking Wires Show link, the
  on-canvas fill pill, the delete-enclosure prompt), not placed: [panel-layout-remaining.md](briefs/panel-layout-remaining.md).
- **A compact binary encoding**, the seed of 0.2.8's codec decision:
  [eep-0003-binary-encoding.md](briefs/eep-0003-binary-encoding.md).
- **Upstream sync policy**, with the 0.2.4 sync: [upstream-sync-policy.md](briefs/upstream-sync-policy.md).
- **Ratings from parts**, with the parts catalogue: [ratings-from-parts.md](briefs/ratings-from-parts.md).
- **Company standard file and more defaults as data**, with libraries:
  [company-standard-file.md](briefs/company-standard-file.md).
- **Libraries** are planned for v0.4.0 (above). **Checkpoints and "Save a Copy As"** are on hold until
  libraries and the core domain features are settled: [checkpoints.md](briefs/checkpoints.md).
- **Small code follow-ups**, not placed: [code-follow-ups.md](briefs/code-follow-ups.md).
