# Architecture

How ECAD is put together: the crates and the layers they sit in, what each layer may use, the document model
every crate shares, and how a change reaches the document as a transaction. The words are the glossary's
([`../reference/glossary.md`](../reference/glossary.md)), and their names in code are in [`names.md`](names.md). The binding decisions on names, crates and layers are in
[`../design/decisions.md`](../design/decisions.md); the source tree of each crate is in
[`../design/layout.md`](../design/layout.md).

## The principles

These hold for every crate. A change that would bend one goes to the owner first.

- **The ECAD document is the truth.** A project's state is what its transaction history gives when it is
  applied. The drawing is a view of that state, for display and interaction. It is never saved as the
  project and never holds history.
- **Identity is stable and independent of names.** Every object has a typed ID that is never reused.
  References use IDs, never tags, labels or layer names, so a rename breaks nothing.
- **Edits are project-wide transactions.** A transaction is atomic, records resolved intent (outcomes, not
  gestures), names its author and carries what it replaced, so it can be inverted. One transaction may touch
  several pages and objects.
- **Undo and redo append.** They add transactions. History is never rewritten.
- **Stored, derived and temporary state are separate.** Only the user's intent and the drawing content are
  recorded. Derived results (checks, references, reports, generated pages) are worked out again, never read back
  as fact. UI state is not stored.
- **Meaning and drawing are separate.** A device, wire or cable may have any number of representations.
  Removing a representation never deletes its subject; deleting a subject is an explicit edit. Rerouting a wire
  keeps its identity and connections; reconnecting an end is a change of intent, and the recorded change says
  which it was. Switching a cable's view changes nothing in the project.
- **Incomplete designs are valid.** A property may be unset, and unset differs from any confirmed value and can
  be queried. Geometry may exist without electrical meaning: lines and shapes are valid drawing content, and
  Convert to Device gives existing geometry a device identity without redrawing it.
- **The project is self-contained.** It never needs a library, network or other file to open. A library change
  reaches a project only through an explicit edit.
- **History is preserved.** Nothing drops a transaction needed to rebuild the current state or a named version.
- **The document knows no drawing.** The document, its history and the electrical rules do not depend on the canvas.
  Only `ecad-engine` joins the document to a drawing.

## The layers

ECAD is one Cargo workspace (`crates/`, `apps/`, `tools/`). Every crate belongs to one of the layers
below. The table, and the rules below it, are what `cargo xtask layers` enforces (`TABLE`, `CORE_ORDER`,
`UIKIT_ALLOWED` and the checks in `tools/xtask/src/layers.rs`). A crate that is not in the table fails the
guard.

| Layer | What it is | Crates |
| --- | --- | --- |
| **Core** | What a project is and means, with no screen and no drawing engine | `ecad-model`, `ecad-store`, `ecad-file`, `ecad-library`, `ecad-iso`, `ecad-electrical`, `ecad-simulation`, `ecad-plc-link`, `ecad-drawing-style` |
| **Canvas** | The drawing: its shapes, text, commands, snaps and pictures, with the page view behind its `view` feature | `ecad-canvas` |
| **Engine** | The link between the project and its drawing: draws pages from the model, turns edits into transactions, runs commands | `ecad-engine` |
| **UI kit** | ECAD's widgets and screen tokens; knows nothing about projects | `ecad-widgets` |
| **App** | The ECAD user interface: shell, panels, lists, editors and UI state | `ecad-app` |
| **Programs** | Things a person or agent starts, one `main` each | `ecad-desktop`, `ecad-mcp` |
| **Macro** | A build-time macro: used only by the crates that call it; reads only the calling crate's files | `ecad-text-macros`, `ecad-merge-derive` |
| **System** | The way to a PLC over a library of others; knows nothing about projects | `twincat-ads`, `ecad-opcua` |
| **Dev** | Developer and test tools under `tools/`, never shipped | `ecad-bench`, `ecad-inspector`, `ecad-xtask` (`tools/xtask`) |

```text
Programs   ecad-desktop   ecad-mcp                  (may also use each other)
               |
App         ecad-app
             /      \
Engine  ecad-engine   UI kit: ecad-widgets          Engine and UI kit are siblings: neither uses the other
             \      /
        ecad-canvas                                 (for Engine, App, Programs and Dev; uses no ECAD crate)
Core    model -> store -> file -> electrical -> simulation -> plc-link -> drawing-style
Macro   ecad-text-macros                            (used by the crates that call tr!; uses no workspace crate)
        ecad-merge-derive                           (used by ecad-model, whose stored structs derive Merge3)
System  twincat-ads                                 (used by ecad-desktop alone; uses no workspace crate)
        ecad-opcua                                  (used by ecad-desktop alone, with its feature `opcua`; uses plc-link)
Dev     ecad-bench, ecad-inspector, xtask           (may use anything; no product crate uses them)
```

### The order inside Core

Core crates are ordered by what they know: `ecad-model`, `ecad-store`, `ecad-file`, `ecad-library`, `ecad-iso`, `ecad-electrical`,
`ecad-simulation`, `ecad-plc-link`, `ecad-drawing-style`. A Core crate depends only on Core crates before it in that list, so a cycle (such as
`ecad-file` → `ecad-electrical`) cannot be written.

- `ecad-model` defines what things are: the project, pages, devices, wires, cables, title blocks and their
  fields, the kinds of text, the defaults registry's mechanism and the canvas palette.
- `ecad-store` is the storage under the project file: the redb database handle, the writer lock, atomic
  replacement, the clock and randomness.
- `ecad-library` is the library file, and the reader and checker of a library's source folder.
- `ecad-iso` is the ISO library the program comes with: one library file, made of the text in [`library/iso`](../../library/README.md) while the program
  is built, and read as any other.
- `ecad-file` is the `.ecadproj` format: records, the history chain, opening, saving, recovery and Verify.
- `ecad-electrical` decides what things mean electrically: devices, wires, cables, terminal strips, references,
  checks, reports, locations, revisions. It reads a `Document` and returns plain data or ops.
- `ecad-simulation` tries a circuit before anyone builds it: it reads the drawing into a circuit with the rules of
  `ecad-electrical`, works its devices step by step and runs tests on it. `ecad-electrical` knows nothing of it.
- `ecad-plc-link` talks to a PLC by the names of its variables: it says what a way to a PLC must offer and works one on a thread of its
  own. It uses no other crate of ours and reaches no network: the way to a real PLC, and the time, are handed in. Which channel of the
  drawing is which variable, and what goes over while a circuit is tried, is `ecad-engine`'s `simulation/plc/`.
  Its screens are `ecad-app`'s `plc_link/`, which gets the ways to a PLC from the program: a `PlcWay` to a TwinCAT, and an `OpcUaWay` where the program was built with it. Whoever only looks at a PLC gets a
  `PlcReader`, which can't write; a person's yes to an address is needed for more, and only the tick in Setup gives it.
- `ecad-drawing-style` decides how things look: built-in title blocks and frames, text styles, fonts and text
  fitting. It is last in Core.

The electrical rules lay out their own content but own no look. They ask through the `Look` trait, which
`ecad-model` defines (`ecad_model::look`) and `ecad-drawing-style` implements: a text kind's style, whether a
text is shown, how wide a text is, and a page frame's text styles, lines and title block. The checks that read
the look stay in electrical and are given it.

The defaults registry works the same way. Its mechanism (keys, levels, resolution) is `ecad_model::registry`;
each crate contributes its own entries; `ecad-drawing-style` assembles them into one `REGISTRY`, and the engine
passes it to commands and views.

### What each layer may depend on

These rules apply to normal dependencies in `Cargo.toml`:

| Layer | May use | Must not use |
| --- | --- | --- |
| Core | Core crates before it in the order; crates.io crates | any UI toolkit or `ecad-widgets`, Canvas, Engine, App, Programs |
| Canvas | a UI toolkit only through its `view` feature | every other ECAD crate |
| Engine | Core; Canvas without its view | any UI toolkit or `ecad-widgets`, App, Programs |
| UI kit | `egui`, `epaint` and `ecad-model` (the canvas palette), nothing else | every other ECAD crate |
| App | Core, Canvas and its view, Engine, UI kit | Programs |
| Programs | anything in the product, other Programs included | the Canvas's view, except in `ecad-desktop` |
| Macro | `proc-macro2`, `quote`, `syn`, `serde_json` | every other crate, ECAD's or crates.io's |
| System | crates.io crates | any UI toolkit and every ECAD crate; only `ecad-desktop` uses it (`SYSTEM_USERS`) |
| Dev | anything but a System crate | — |

The UI toolkits the guard knows are `craft-ui`, `egui`, `epaint`, `egui_extras`, `eframe`,
`egui-wgpu`, `wgpu`, `winit`, `rfd` and `ecad-widgets` itself (`UI_CRATES`). Core and Engine use none of them,
so the document and the engine never draw a screen, and the UI kit stays swappable and tests without wgpu.

**Why a Macro layer.** Checking a message id while the code compiles, or making a struct's merge from its fields,
needs a procedural macro, and Rust puts a procedural macro in a crate of its own. Such a macro works on the crate it
expands in (`tr!` reads its files), so it fits none of the other layers: it must not pull in anything from them,
and nothing but its callers needs it. So it gets a layer of its own: it depends on no workspace crate and only on
the macro toolkit and the JSON reader, and a crate may depend on it only when its sources use its macro, `tr!` or
`derive(Merge3)` (`cargo xtask layers` checks both).

**Why a System layer.** A TwinCAT on the same computer is reached only through the library it installs, and calling that needs `unsafe`. That
code is kept in a crate of its own with lints of its own, so every other crate goes on forbidding it. It has no reason to know a project,
and no crate but the program a person connects from has a reason to use it (`cargo xtask layers` checks both, tests included).

More rules, in the same guard:

- **Dev-dependencies keep the layer order.** A test may use extra crates, but no crate depends on a layer above
  it, not even in its tests (Core, then Engine and UI kit, then App, then Programs). An App test that needs
  `ecad-mcp` or `ecad-desktop` lives in that program's own suite.
- **Developer tools stay apart.** A crate is under `tools/` exactly when it is Dev. A product crate may
  depend on a Dev crate only as an optional dependency that its own `dev` feature enables, and `dev` is not on
  by default (`ecad-app` is the one crate allowed to have it on by default, for the desktop app's debugger).
  The details are in [`debugger.md`](debugger.md#the-developer-tool-tree).
- **Source checks.** The Engine's sources and `ecad-mcp`'s never name the Canvas's view: Cargo alone is not enough, because building the whole workspace turns the view on for every crate.
  `ecad-electrical`'s and `ecad-simulation`'s sources name no drawing crate at all.
- **Core reaches no OS, except `ecad-store`.** Outside their test modules, the other Core crates do not use the
  file system, the environment, processes, the network, the clock or OS randomness (`std::fs`, `std::env`,
  `std::process`, `std::net`, `SystemTime`, `Instant::now`, `RandomState`, `chrono::Local`, `Utc::now`,
  `home_dir`, `canonicalize`, `File::`, `OpenOptions`), and depend on no crate that finds the user's folders
  (`dirs`, `directories` and their variants). Threads and rayon are allowed. The caller passes the time, seeds
  and switches in. This keeps Core pure data and rules: testable and portable.
- **Crate rules.** `anyhow` only in Programs, `xtask` and `ecad-bench` (a library returns its own error type, so
  a caller can tell failures apart). `tokio` nowhere but in `ecad-opcua` (`TOKIO_OK`), dev-dependencies included: commands run synchronously on
  the project's lock, and a second runtime beside the window's event loop would split where work happens. The OPC UA library needs one, so that
  crate has it on a thread of its own behind plain calls. The library itself is held to one version, and comes into `ecad-desktop` only through the
  feature `opcua`, off by default (`BY_FEATURE`). `rayon`
  only in `ecad-model`, `ecad-file`, `ecad-electrical` and `ecad-engine`, as a plain dependency.
- **Docs and errors.** Every crate has a README with the standard sections; library crates return typed errors.
  These and the other source guards are in [`guards.md`](guards.md).

ECAD is desktop-only: no crate has to build for the web or wasm, and there is no wasm check.

To change a layer rule, change `TABLE` (or the list concerned) in `tools/xtask/src/layers.rs` and this page
together. Layers are a recorded decision, so the owner agrees first.

## Every crate

| Crate | Layer | Purpose |
| --- | --- | --- |
| `ecad-model` | Core | The typed document and how it changes: objects, ops, transactions, history, merge, numbering, nets; definitions (title blocks, text kinds, the registry mechanism) and the canvas palette (`ecad_model::palette`) |
| `ecad-store` | Core | The only crate that touches the disk: the redb handle, the writer lock, atomic replacement, the small file and folder steps the engine needs, clock and randomness |
| `ecad-library` | Core | The reader and checker of a library's source folder, and the `.ecadlib` file |
| `ecad-iso` | Core | The ISO library in the program: a library file made of `library/iso` while the program is built |
| `ecad-file` | Core | The `.ecadproj` format: records, canonical JSON, the history chain, snapshots, branches, Verify, Save and Save As |
| `ecad-electrical` | Core | The electrical rules, one folder per feature, in [ten parts](../design/electrical-modules.md#what-was-decided-since-ten-parts-not-six), and the generic command declarations |
| `ecad-simulation` | Core | Trying a circuit: the drawing read into a circuit, what moves and what is live, tests of it, and the `simulate` command |
| `ecad-plc-link` | Core | Talking to a PLC by name: what a way to a PLC must offer, approved addresses, typed values, and the session that writes and reads |
| `ecad-drawing-style` | Core | The look of a page: built-in title blocks and frames, text styles, fonts and text widths (`FontLook`), `REGISTRY` |
| `ecad-canvas` | Canvas | The drawing: shapes, text, commands, snaps, pictures and the page view; no ECAD knowledge |
| `ecad-engine` | Engine | The session over the drawing: drawing, interaction, the generic command runner, session commands, undo, save, export |
| `ecad-widgets` | UI kit | Generic controls and screen tokens (the `tokens` module); no ECAD knowledge |
| `ecad-app` | App | Screens, panels, lists, editors and UI state; turns user actions into commands and shows their results |
| `ecad-desktop` | Programs | The process, the window, OS integration, wiring the app to the engine |
| `ecad-mcp` | Programs | ECAD for agents over MCP, with the write gate; headless use goes through it |
| `twincat-ads` | System | A TwinCAT PLC by the names of its variables: its state, its list of names, reading and writing, through TwinCAT's own library on Windows |
| `ecad-opcua` | System | The OPC UA server of a PLC as a driver for `ecad-plc-link`, over the library async-opcua; only in a program built with the feature `opcua` |
| `ecad-text-macros` | Macro | `tr!`: an on-screen message by its stable id, checked against the calling crate's English catalog while it compiles |
| `ecad-merge-derive` | Macro | `#[derive(Merge3)]`: a stored struct's three-way merge, field by field, made from its definition |
| `ecad-bench` | Dev | The load benchmark (`cargo xtask bench`) |
| `ecad-inspector` | Dev | `ecadinspect`: look inside a `.ecadproj` file, as text or a local web page |
| `ecad-xtask` | Dev | The workspace's own commands (`cargo xtask …`) |

`ecad-app` holds no rules, no disk access, no OS access and no parsing of domain values: those belong to Core
and the engine. The OS check holds it to Core's list, except the monotonic clock for UI timing; the host
program supplies the wall clock, folders and file manager. Each crate's README is there to understand the crate without its code: what it is, what it is
not, how it works together, and where things stand. Its `//!` doc is the detailed reference.

**Plugins for other programs** sit outside this table and outside the workspace: `plugins/<program>/` is a
Cargo workspace of its own, built on its own (its README), with no ECAD crate as a dependency and no layer. Its
only contract with ECAD is the published file formats, and it has a check of its own on GitHub. `plugins/solidcraft/`
is the SolidCraft plugin, built to [the panel exchange file](../reference/panel-exchange.md).

## The canvas

`ecad-canvas` is ECAD's drawing canvas, based on CADCraft's work: the shapes of a page, picking, snaps, grips, prompts,
the drawing commands, the picture and the page view. It holds no electrical rule and no file format.

- **It is reached by a list of names.** `lib.rs` hands on what the rest of ECAD may use, name by name, never by a glob.
- **The view is a feature.** The page view is `ecad_canvas::view`, behind the `view` feature. Only `ecad-app` and
  `ecad-desktop` turn it on (and tests), so the engine and `ecad-mcp` build without a window.
- **The engine is the adapter.** It draws each page from the model (each feature's `draw` module and
  `convert.rs`), turns what a drawing command changed into ECAD ops (`translate/`), runs the commands and owns undo, redo and
  save. It holds no electrical rules: a function that needs nothing the engine has belongs in a Core crate, and a
  guard checks it ([`guards.md`](guards.md#engine-rule-functions)).
- **Its results are recorded.** What its commands, picking, snaps and text make of a set of drawings is kept in
  `tests/recorded/`, as it was agreed with CADCraft's own canvas; a test fails when a result changes.

## The document model

### Four kinds of state

| Kind | What it is | Examples | Stored? |
| --- | --- | --- | --- |
| **Stored intent** | Electrical meaning and the user's explicit decisions | devices and their connection points, wires and the connection points they land on, cables and their cores, property values, embedded definitions, styles | yes, as transactions |
| **Drawing content** | What is drawn and where, with or without meaning | primitives, symbol instances and their placement, connection point positions, layers, representations, deliberately placed texts, pages and folders | yes, as transactions |
| **Derived results** | Worked out from the two above | checks, references, reports, generated pages, the drawing of a page and its handle map | no; may be kept as a view |
| **Temporary UI state** | This session's view of the work | selection, hover, zoom and pan, the page in front, the running tool, previews, panel layout, the cable view switch | no |

### Objects

The ops in `ecad_model::document::op` name what the document holds: pages and folders, layers, items (one
drawn primitive or one symbol instance), devices and their connection points, embedded definitions,
representations, wires and their routes, drawing aids (continuation arrows, location boxes), loose parts,
cables, device links, project settings, styles and the project's standard, and named versions.

- **Representations.** A representation depicts one subject (a device, wire, cable, route or aid) on one page.
  It has one of two forms. The **drawn** form is page items in page coordinates, with each connection point's
  position stored. The **symbol** form is one symbol instance of an embedded definition, with a placement; its
  connection point positions are worked out from the placement.
- **Placement.** `origin`, `rotation`, `mirror` and a uniform `scale`. Rotation is stored in radians, the same
  unit as the drawing's placed block, so the round trip through the drawing is exact. People work in degrees: commands
  that take an angle convert once, when the edit is made, and the converted value is what the op records, so
  replay never converts again. Displays show degrees.
- **Wires and nets.** A wire runs between two connection points. Connectivity is stored intent: an end lands on
  a connection point by reference. Coincident geometry is not a connection; checks report where the drawing and
  the connections disagree. Nets are kept up to date by every op, and a net carries the wire number.
- **Not shown is valid.** A subject with no representation is valid and is reported, not deleted. An object can
  be deleted only when nothing references it, and the deleting transaction removes those references explicitly.

### Identity and values

- One typed ID per object kind, so the compiler keeps them apart. IDs are 128-bit values allocated **when the
  edit is made** and recorded in the op; replay never allocates. As text an ID is exactly 32 hex digits. Users
  see tags and labels, never IDs.
- Every copy or paste allocates new IDs for everything it creates.
- Properties are optional: a missing key is unset, which differs from an empty value. An inferred value is
  derived and shown beside the stored one; accepting it records an explicit edit.

## The project file

The `.ecadproj` file is one format, a redb database written through `ecad-file` and `ecad-store`. The full
description is [`../reference/file-format.md`](../reference/file-format.md). What every crate relies on:

- **Self-contained.** The file holds the whole history and every definition the project uses.
- **Opening leaves the file as it is.** A project is held for reading until its first write, so a file that is opened and closed with no
  edit keeps its bytes and its modified time. The bottom bar says "Opened hh:mm" until ECAD writes.
- **Deterministic replay.** Replay applies the recorded values and IDs. It never snaps, searches, infers a
  connection or allocates an ID.
- **History is kept.** Nothing rewrites the file to drop transactions needed for the current state or a named
  version. Save As writes the full history. Snapshots let a project open without replaying from the start;
  Verify checks every snapshot against the replayed history.
- **Authorship.** Every transaction records its author and, when known, a wall-clock time. The time never
  affects replay.
- **Not in the file:** derived results as fact, UI state, drawing handles, a DXF or DWG copy.
- **Versions.** The file's schema version (`ecad_file::SCHEMA_VERSION`) moves once per release, at its first format change, and a file of any other
  version is refused in one sentence. An op of any version but the current one is refused.
- **Damage.** A file whose history does not replay opens read-only at its last good transaction, and the error
  names the first bad one.
- **Only `ecad-store` touches the disk.** `ecad-file` works on the handles and bytes that `ecad-store`
  supplies; the engine reads the files a command declares, writes releases and settings files, and does
  each step through `ecad_store::disk`. The engine reads no folder from the environment for the app: the
  program finds the settings folder (`Settings::for_user`) and the app gets it from its host. Where the OS
  cannot promise durability, the code says so instead of reporting success. `cargo xtask layers` checks
  Core, the engine and the app.

## Saving

- **Saving never depends on the person.** Every committed transaction is kept without anyone pressing a button.
  Data integrity comes before speed.
- **A buffer, then the ledger.** Each commit goes into a short-lived buffer, the recovery journal. An autosave writes
  the buffer into the `.ecadproj` ledger on an interval or when the project is idle; the ledger is not written on every
  commit. The buffer, the interval and the idle rule are where write speed and responsiveness are tuned.
- **Undo stays atomic and lasting.** Undo and redo are whole transactions. Snapshots store the undo and redo stacks
  (at most 1,024 entries each, `ecad_file::STACK_CAP`), so undo survives closing and reopening.
- **Closing never throws work away, and is never the way back.** An unwanted change is taken back by undo (across
  sessions); by Restore in History, one new step that Undo takes back; by reverting a whole session from its History
  row, a Restore to the point before it; on a branch, for experiments; or by opening read-only to look.
- **Save As** writes a copy with the full history.

How it is built, with the times and what a crash can lose, is in [`../design/saving.md`](../design/saving.md): the
journal is `ecad-engine/src/project/journal.rs`, the autosave `project/autosave.rs`, a write of the file
`ecad-file/src/disk.rs`.

## Panels

The user's guide is [`../user/panels.md`](../user/panels.md); the code is `ecad-app/src/inspector/` (the page's, the
device's and the symbol's properties, and Check), `ecad-app/src/shell/cards.rs` (the one table of the panels, their docks, pins and Auto-collapse)
and Release ▸ Checks (`checks/`).

- **Left finds, right describes, by default.** Page browser, Device browser, Symbol library and History find things and take you there; they
  start in the left dock. Page properties, Device properties, Symbol properties and Check describe what is selected and only that,
  never the project; they start in the right dock, in that order, with Agent under them. `PANELS` in `shell/cards.rs` has their
  names, their order and where each starts. That is the default layout, not a rule: any panel
  drags to either dock or floats over the page, and the code never decides behaviour by which side a panel
  belongs to.
- **Four cards about the selection, top to bottom.** The right side is **Page properties**, then **Device properties**, then
  **Symbol properties**, then **Check**, each a card of its own with its own header, pin and fold. Each describes one thing and holds only what belongs
  to that thing. Anything true of every symbol of a device is Device; anything true of this one drawing is
  Symbol; anything true of the sheet is Page; the checks about all three are Checks.
- **Say it once, where it belongs.** A value, a control or a check appears in one card only. A card may link
  to another (Device lists its symbols; a click goes there), never copy it.
- **Every card that is on is always there.** View ▸ Panels turns a card off; only something that asks for it by
  name turns it on again, never a selection. A card with nothing selected for it shows one line: `No device selected`,
  `No symbol selected`. The cards never move up or down when the selection changes, so the eye knows where
  to look.
- **Checks in one place.** The Check panel shows the checks about what is selected, grouped Page, Device and
  Symbol; Page, Device and Symbol show none of their own. The project's checks are a screen of their own
  (below).
- **Open one, fold its neighbours.** With **Auto-collapse** on (the default, a setting), opening a panel folds
  the other unpinned panels in the dock it sits in now, whichever panels those are; a panel moved to the other
  dock folds with its new neighbours. A floating panel has no neighbours. Inside a panel, opening a section
  folds the other unpinned sections of that panel. Every panel and section has a **pin**: a pinned one never
  folds by itself. With Auto-collapse off, everything stays as the person left it. The setting is in Settings ▸
  Appearance and `ui.autocollapse on|off`; a panel's pin is in its header and its "…" menu, and `ui.pin
  <page_browser|device_browser|…> on|off`. Which dock a panel is in, its pin and the setting are the
  person's (with the window's layout), never in the `.ecadproj` file; a section's pin lasts the session.
- **The panel is never stale.** It rebuilds after any change that touches what it shows, and after a
  language change (below).

### Page

The open page: the page on screen, whatever is selected on it.

- **In it:** on every page its number, description, location, function, sheet, type and folder, with `(project)` where
  the project's value applies; with nothing selected, the defaults that apply to the page, in groups that fold.
  A generated page adds its blocks with **Edit…** and its generated pages' toggles; a panel layout page its enclosure, rails, trunking and cut-outs; a page drawn from 3D its source.
- **Not in it:** anything about a device or a symbol on the page; the project's values (Settings ▸ Project
  info); checks on other pages.
- **Folds itself** while a device is selected (its header still reads `03 · Motor starters`), so Device and
  Symbol get the room; pinned, it stays open.

### Device

The device the selected symbol belongs to: true of every symbol of it.

- **In it**, the same for one selected in Draw and one picked in Devices (`App::listed_device`): tag with its **Fixed** tick,
  description, location with its overrides and function, always in view; **Parts** (manufacturer, manufacturer part number, the
  part lines, no quantity: that is the Parts list's); **Rating** (what it is rated for and takes); **On the panel** (size,
  mounting, cut-out, pitch, heat); **Symbols**: one line per symbol of the device with its page and place (`2-A-5`) and the
  contacts it offers, the selected one marked, a click goes there; **Texts shown** (the device-wide Show, folded);
  **User fields** (those with a name, only then); **Notes and attributes** (the rest); **Network connections**, **Images** and **Linked
  devices**, each only for a device that has it or once it is picked under **Add**.
- **Not in it:** where this symbol's texts sit, their size, the symbol's rotation or mirror (Symbol); the list of
  connections (Symbol); checks about other devices.
- **Other objects.** A wire, cable, location box, continuation, reference or jumper bar fills this level with
  its own fields, in the same sections where they apply (a cable: Identity, Parts, Cores, Ends). Several
  objects: a summary of the selection.
- **Empty:** `No device selected`.

### Symbol

The selected symbol: this one drawing of the device.

- **In it:** **Placement** (position, rotation, mirror, read from the drawing); **Texts**: one row per text
  (tag, each label, the point labels): shown or hidden here, its position as **one control** that shows the
  current anchor (`Above right`, `Auto`, `Moved by hand`) and opens a pop-up of the eight anchors and Auto,
  its size as a text style, and Reset when it is set here; the **contact table** under a coil (Below, Right,
  Hidden); **Connections**: each connection point of this symbol, its wire and what else is on that wire, since
  a technician reads them off one drawing; **Line and colour** (from the symbol, folded); the symbol's library update.
- **Not in it:** tag, part, rating or anything else that is the device's (Device); the device-wide Show.
- **The position reads the text, never a default.** The control shows where this text is now, read from the
  stored anchor of this text on this symbol. One reading, used by the control and the drawing alike, so a
  drag and the control can never disagree.
- **Empty:** `No symbol selected` (a wire or a cable has no Symbol level; the line says so).

### Checks

- **Project checks are a screen, not a panel.** Release ▸ **Checks**, beside Output and Revisions (it follows
  their names if they are renamed): every check in the project as a table, grouped by severity, message, object
  or page, filtered by severity (Errors, Warnings, Notes), by kind (Show) and by text, each row with its fix and
  a go-to that opens the page with the place ringed. The bottom bar's counter opens it from anywhere. The Release
  dialog keeps its own grouped view of the same checks.
- **The Check panel shows only checks about the selection,** grouped: the page's (a duplicate page number, a
  sheet that does not fit, a block left empty), the device's (it and its connection points not on the selected
  symbol) and the symbol's (its connection points: an open end, a point not wired). A finding appears once:
  never in Page, Device or Symbol as well, never as a pill and again as a card.
- A check card is the same everywhere: its mark, what was found and where, its fix buttons, a go-to.

### Where today's content goes

| Today | New home |
| --- | --- |
| Rail buttons Device, Layout, Checks | Removed: four cards, Page, Device and Symbol properties and Check; Agent is a panel of its own. |
| The Page, Layout and Checks cards | Page, Device, Symbol and Checks cards; Layout's content goes to them, the project's checks to the Checks screen |
| One card open at a time, left cards and right cards apart | Auto-collapse by the dock a card is in, with pins |
| Header (tag, description, which symbol) | Device (which symbol and where: Symbol) |
| Device ▸ own-checks pill | Removed: repeat of the checks cards; the level's heading carries the count. |
| Device ▸ Identity | Device, its top rows |
| Device ▸ Identity ▸ Symbol, its update | Symbol |
| Device ▸ Parts (BOM) | Device ▸ Parts |
| Device ▸ Datasheet values | Device ▸ Rating, and On the panel |
| Device ▸ Where it is drawn | Device ▸ Symbols |
| Device ▸ Where it is drawn ▸ Contacts offered | Device ▸ Symbols, on each symbol's line |
| Device ▸ Texts (a compass and a Show switch per text) | Symbol ▸ Texts: one position control and one Show per text |
| Device ▸ Connections | Symbol ▸ Connections |
| Device ▸ Notes and attributes | Device ▸ Notes and attributes |
| Device ▸ Checks on -K1 (cards) | The Check panel, its Device group |
| Device with nothing selected: the page's properties | Page |
| Generic "Texts shown" section (wire, cable…) | The object's own level, once |
| Layout ▸ How it is drawn (defaults, nothing selected) | Page |
| Layout ▸ Placement | Symbol ▸ Placement |
| Layout ▸ Text on the sheet (Show, Where read only, Size) | Symbol ▸ Texts; Where becomes the position control |
| Layout ▸ Every symbol of -K1 | Device ▸ Texts shown |
| Layout ▸ Reset texts to the standard | Symbol ▸ Texts |
| Layout ▸ Contact table | Symbol ▸ Contact table |
| Layout ▸ Line and colour | Symbol ▸ Line and colour |
| Checks tab ▸ This page / Project | The Checks screen; This page becomes its page filter |
| Checks tab ▸ Elsewhere in the project | Removed: repeat of the Checks screen |
| Checks tab ▸ Show (kinds) | The Checks screen's kind filter |
| Project ▸ Check list | The Checks screen |
| A Project list's row detail and its own checks | Unchanged: Device properties beside the table, for the row's thing |
| Place Symbol's preview | Device properties describes the device about to be placed |
| Cable slash's picker | In the tool card |

### The refresh rule

A panel rebuilds after any committed change that touches what it shows, and after a language change. What it
shows is everything it reads: the page, the device and its symbols, this symbol's drawing and its text places,
the nets and the checks about them. A drag on the sheet is a change like any other. The inspector keeps its rows
while the project, page, selection, language and change count match and no changed object is one it recorded
reading; the Checks screen's table is copied again when the checks or the language move. The rebuild keeps the
folded sections and the scroll.

## Transactions

### What a transaction is

```text
Transaction { id, seq, author, label, kind, time_ms, ops }
  author: User | Agent(<client name>)
  kind:   Edit | Undo { of } | Redo { of } | Merge { source branch, source head, ancestor }
```

- **Resolved intent.** Ops record outcomes (this connection point, these coordinates), not gestures, so a newer
  snapping rule never reinterprets an old edit.
- **Self-inverting.** Each op carries the values it replaces, so its inverse comes from the op alone.
- **Atomic and checked.** The document's invariants are checked for what the transaction touched; apply is all
  or nothing, with rollback.
- **Replay checks preconditions.** A `before` that does not match means the history is damaged (see above).
- **An edit checks them too.** Within one session nothing changes the document between a command's plan and its
  commit, so a stale `before` there is a planner bug: two changes to one object built from the document before the
  call. The ledger refuses it; the planner shares its changes instead (as a fence's route edits do). The app test
  `commands::stale_changes_on_the_demo` runs every command's JSON form on the demo, and the forms that change several
  objects in one call, and names any command refused so.

### Undo, redo and merge

- Undo appends `Undo { of }` holding the inverse ops; redo appends `Redo { of }`. Undo is linear: a new edit
  after an undo makes the undone edits no longer redoable, though they stay in the history.
- Undo is project-wide, so it may change pages that are not on screen.
- A merge of another branch records ordinary ops and where they came from. Branches, versions and revisions are
  described in [`../user/history.md`](../user/history.md).

### How an edit reaches the document

- **Commands.** Every edit a person or an agent makes is a command. A command's JSON form builds one
  transaction from resolved inputs and commits it through `Project::apply_edit`, which records it, updates the
  undo history and the derived views, and redraws. Generic commands are declared in `ecad-electrical` and run
  by the engine's one runner; commands that need the session live in the engine. See
  [`commands.md`](commands.md).
- **Edits in the drawing.** When a person moves or edits drawn objects, the canvas commits a drawing change and
  the engine's `translate/` turns it into ECAD ops in one transaction, so wires follow the devices they land on.
- **Programmatic calls never prompt.** The JSON form always runs with its parameters. Only a menu, tool button
  or bare command name starts a command's click-based form, and that form commits through the JSON form.

### What the file does not have yet

- The project has a **head** (the last applied transaction) and a **saved position** (the last transaction
  known to be durably in the file). The file lacks something exactly when they differ.
- Every transaction moves the head: geometry, properties, cables, other pages, undo and redo. Undoing back to
  the saved content still leaves something to write, because the history has grown.
- UI state (zoom, selection, panels) never moves the head.
- The saved position moves only after the file confirms the write. A failed write leaves the transactions
  pending and in the journal, and it is tried again.
- A page counts as unsaved to CADCraft (its close asks) only when closing would lose work.

### Derived views

A view, list or index (checks, references, reports, strip plans, the device list) is reached through the
project's `Views`, its one way in.

- **A command is the edit and its record.** It writes the transaction, sends it to the journal and draws the page.
  It works out no check and no report.
- **Checks follow, for what changed.** Each check belongs to the object it is about, and is read again only when that
  object changes, straight from the document. A check across the project (one part number with two article numbers) is
  kept in an index by the value it compares. The rating results and the load tree follow the same way. In the window
  they are taken in by a frame after the edit's own; an agent's reply is worked out from the changed rows only. The first
  build runs beside the work and never holds up a command.
- **Reports are a step of their own.** The BOM, the wire, cable, strip and PLC lists and the pages drawn from them are worked
  out whole, when somebody reads them: a list or its page on screen, print, PDF, DXF, a release, an agent's command
  that reads one. Reading them through `Views::reports` is what brings them up to date, so nothing old is ever shown
  as current, printed or answered. Between those moments only the page numbers after a report go by its last sheet
  count (`Views::last_reports`).
- **Cost grows with the project at most.** Work in an edit may take a time in step with the size of the project; it never
  takes a pass over the project for each thing changed, or a list searched for each row of another. A view keeps an
  **update map** (which effects change what it shows) only when a full rebuild costs more than about 5 ms per edit on
  the large bench project.

Views stay live: there are no refresh buttons. Only the page on screen redraws; other open pages are marked stale and
redraw when brought to the front. A project opens on demand, and opening does not grow with history.

## Never crash

A crash loses a person's work, so this outranks feature work.

- **No panics in non-test code:** no `unwrap()`, `expect()`, `panic!`, `unreachable!`, `todo!` or
  `unimplemented!`. Every production crate root carries
  `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo,
  clippy::unreachable)]`; `clippy.toml` allows them in tests.
- **No `unsafe`:** `unsafe_code = "forbid"` in `[workspace.lints.rust]`. Every crate manifest carries
  `[lints] workspace = true`, but `twincat-ads`: its own lints are the same with `unsafe_code = "deny"`, which its module
  `src/dll.rs` alone lifts, to call TwinCAT's library. Outside the workspace, the one exception in the repository is the generated
  WebAssembly glue of the SolidCraft plugin (`plugins/solidcraft/plugin/src/bindings.rs`). `cargo xtask layers`
  refuses `unsafe` and its allowance anywhere else.
- **Errors are `Result`** through each crate's own error type (a `thiserror` enum) and `?`. An unfinished
  feature returns an error or says it is not available yet.
- **Input is hostile.** Files, command parameters and MCP or control-channel requests are checked: `get()`
  rather than indexing, checked arithmetic, no casts of NaN, and caps on sizes and counts (for example
  `MAX_COORD` for coordinates and bounded lists in command parameters, refused in words). Where every
  byte is hostile, the lint enforces it: `ecad-file`, the model's rating reader
  (`objects/devices/reading.rs`) and `ecad-electrical`'s `devices/ratings/` deny `clippy::indexing_slicing`.
- **Containment is tested.** The engine's `fault-injection` feature puts deliberate panics inside ECAD commands
  and project callbacks, so tests prove they are contained; it is never on in a normal build.

## Where to read more

- [`commands.md`](commands.md): generic and session commands, and how to add one.
- [`features.md`](features.md): the folders a new feature gets in each crate.
- [`guards.md`](guards.md): what each `cargo xtask` guard prevents.
- [`testing.md`](testing.md) and [`build.md`](build.md): tests, benches and build setup.
- [`../design/decisions.md`](../design/decisions.md) and [`../design/layout.md`](../design/layout.md): the binding
  decisions and the source layout.
