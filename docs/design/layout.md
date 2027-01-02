# Source layout

This layout is **binding**: a change follows it, and a change that would bend it goes to the owner first. The
names and crate decisions behind it are in [`decisions.md`](decisions.md); how the generic command runner works
is in [`../developer/commands.md`](../developer/commands.md).

## Rules

1. **Names come from the [glossary](../reference/glossary.md)**:
   - **ConnectionPoint**: a place a conductor lands on a device, and the pins of a connector.
   - **TerminalBlock**: one unit on the rail, may have levels (IEC 60947-7-1).
   - **TerminalStrip**: `-X1`, a run of terminal blocks plus accessories.
   - **Connector**: plug or socket; its pins are connection points.
   - **"Terminal" alone never appears in code.**
   - **Jumper bar**, never "link" or "link line": a bar that joins terminal blocks. A link made of
     real wire is a wire.
   - **references**: the one word for cross-references (never xref, refs or xrefs).
   - **draw**, never "look".
   - Folders are plural area names from the glossary.
2. **One folder per feature in ecad-electrical.** It holds everything of that feature: its rules, its
   command declarations (params + rules, run by the engine's generic runner), its kept view if one
   survives, and its words. `plc/` shows the shape. The one exception is to come with the crate `ecad-library`
   ([Crates](decisions.md#2-crates)): what a feature draws and starts with goes there, in a folder of the same name, so a feature may
   have a folder in both crates. Inside `ecad-electrical` each file belongs to one of ten parts too
   ([how it is divided](electrical-modules.md)).
3. **The engine mirrors the same feature names, for the session only**: drawing (`draw`),
   interaction (`interact`) and the commands that need the session (drawing, cursor, selection,
   drawing entities). A feature is **a file until it has both draw or interact code and session
   commands, then a folder**. No rules in the engine (`cargo xtask layers` checks it).
4. **Commands are generic by default**: one runner in the engine does params, the rules call, the file
   I/O a command declares (the engine reads and writes through `ecad_store::disk`; no other crate touches disk), commit, the JSON answer,
   the MCP schema, undo and the agent gate. An engine command file exists only for a session command.
5. **Shared plumbing stays flat** and small.
6. **lib.rs lists the areas**, one line each.
7. **Tests follow the folders**: `tests/all/<feature>/…` in each crate; no `lanes/` folders, no files
   named after a brief or an agent role, no brief numbers. Rule tests (a `&Document` in, a result out) live in
   `ecad-electrical/tests/all/<feature>/`; the engine keeps session, drawing and click tests.
8. **Narrow `pub`**: `pub(crate)` unless another crate uses it, modules included: a `pub mod` is one
   another crate (its integration tests and doc examples count) names. The compiler enforces it:
   `unreachable_pub`, `private_interfaces` and `private_bounds` are denied for the workspace. No
   `pub use` between crates.
9. **Size**: a file over ~1,500 lines is split by job inside its feature folder.

## Crates

| Crate | Layer | Purpose |
| --- | --- | --- |
| ecad-model | Core | the typed document and how it changes; definitions (title blocks, text kinds, the registry mechanism), the `Look` trait and the canvas palette |
| ecad-store | Core | the only crate that touches disk: projects (redb), and the file steps the engine takes |
| ecad-library | Core | the reader and checker of a library's source folder, and the library file |
| ecad-iso | Core | the ISO library in the program: a library file made of `library/iso` at build time |
| ecad-file | Core | the `.ecadproj` format: records, chunks, history, verify |
| ecad-electrical | Core | the electrical rules, one folder per feature |
| ecad-simulation | Core | trying a circuit before it is built, on the electrical rules |
| ecad-plc-link | Core | talking to a PLC by the names of its variables: what a way to a PLC must offer, and a session that works one; it holds no way to a real PLC |
| twincat-ads | System | reading and writing the variables of a TwinCAT PLC by name, through the library TwinCAT installs on Windows; no ECAD knowledge, and the one crate with `unsafe` code, in one module |
| ecad-opcua | System | the OPC UA server of a PLC as a driver for ecad-plc-link; the one crate with an async runtime, and in a program only with its feature `opcua` |
| ecad-drawing-style | Core | the look of a page: built-in title blocks and frames, text styles, fonts and text widths; last in Core |
| ecad-engine | Engine | the adapter over the canvas: session, drawing, interaction, the generic command runner, export |
| ecad-widgets | UI kit | generic controls and screen tokens (tokens are a module), no ECAD knowledge |
| ecad-app | App | the ECAD user interface: screens, panels, lists, editors, UI state; turns user actions into commands and shows results. **No rules, no disk, no OS, no parsing of domain values** |
| ecad-desktop | Program | process, window, OS integration, wiring the app to the engine |
| ecad-mcp | Program | the MCP server; headless use goes through it |
| ecad-text-macros | Macro | `tr!`, the build-time macro that reads an on-screen message by its stable id and checks the id against the calling crate's English catalog; depends on no workspace crate, and only crates that call `tr!` depend on it |
| ecad-merge-derive | Macro | `#[derive(Merge3)]`, the build-time derive that makes a stored struct's three-way merge field by field from its definition; depends on no workspace crate, and only ecad-model uses it |
| tools/ecad-bench, tools/ecad-inspector, tools/xtask | Dev | never shipped; ecad-inspector reads and shows snapshots, it does not make them |

The event log lives in ecad-engine `history/`, the snapshot in ecad-engine `dev/snapshot.rs` (the engine's
developer module: it reads the live project, which only the engine holds).

The layers guard also checks dev-dependencies: no crate depends on a layer above it, not even in tests (the
App tests that use ecad-mcp or ecad-desktop live in those programs' own suites).

## Plugins for other programs

`plugins/<program>/` holds a plugin ECAD ships for another program, in this repository but **outside ECAD's
workspace**: each is a Cargo workspace of its own, built on its own (its README says how), never a member of
ECAD's, with no ECAD crate as a dependency. Its contract with ECAD is the published file formats alone, and ECAD's
CI does not build it. `plugins/solidcraft/` is the SolidCraft plugin: `plugin/` (the plugin, built for
WebAssembly), `pack/` (makes the installable package), `e2e/` (the round-trip test and its headless program),
`package/` (the manifest) and `wit/` (SolidCraft's interface file, with its notice).

## ecad-model

```
ecad-model/src/
  lib.rs, error.rs, dev.rs (verify mode and test hooks)
  look.rs          the Look trait: text kinds, a kind's style, shown or hidden, frame text and title block
  document/        doc/ (drawing, device, cable, settings, definition, document; the Document's maps are read
                   through accessors, built with `from_parts`), project, page, sheet, book, rev, op, effect,
                   diff, invariant, index, view (DerivedView protocol), strict, ledger/ (types, stacks,
                   journal, open, read, edit)
  merge/           three-way merge of branches: state, conflicts, rules, apply
  objects/         devices/ (device.rs + devices/: device types and their fields, TerminalStrip),
                   plc, power, wire, route, aid, loose_part, panel, underlay, image, title_block, user, role, styles/
  connectivity/    connectivity, jumper_bars, wire_order, wire_run, wire_shape, wire_walk, source, wiring, supply, derive
  naming/          id, tag, prefix, numbering, keys, words, text (Text<N>), builtins
  geometry/        geom, point (connection point names), units, colour
  palette/         the canvas palette: line weights, markers, sheet colours, wire colours, the sheet font
  registry/        the defaults registry: entries, resolution, built-in data sets, style field resolution
```

## ecad-file and ecad-store

ecad-file stays flat, with one folder: `project/` (branches, lineage, open, save, report). ecad-store stays
flat (backend, db, disk, power, temporary).

## ecad-electrical: feature folders

```
ecad-electrical/src/
  lib.rs, error.rs
  commands/        a command's definition (request.rs), the Generic trait, Cx, Outcome, CmdError, shared argument readers (run.rs, input.rs)
  views/           the view pipeline: Views, Changes, Lazy, what every view reads (inputs)
  fields.rs        typed input: the grammars of what a person types into a field, with named refusals
  phrases.rs       small pieces of a sentence: a text cut to a length, a list of names
  defaults/        the entries of the default values, one file per feature, the line weights of computed pages (lines.rs), the cover's blocks and their
                   order (cover.rs), and their data set (data.rs)

  devices/         devices, their connection points, which of them make a pole or a contact (poles), kinds, traits, place rules,
                   device links, the device list and its view,
                   ratings/ (each device type's rating reader, the rating tables' dataset)
  symbols/         the rules for symbols (the built-in ones are in `library/iso`, and reach the program as the library file of `ecad-iso`), the symbol builder, reps, proposals, the copy of a library's symbol (taken)
  wires/           wires, nets, wire numbers, connect, joining, labels
  cables/          cables, cores (offer, notation, used/spare/over; cablecores), slash, layout, cable words
  continuations/   continuation arrows (aids), and what each is called (names)
  references/      device references (parse, classify, places, index, table), cable references, the view
  connectors/      connectors, halves, pins
  terminal_strips/ terminal strips, strip pages, terminal blocks and levels, accessories, jumper bars, the
                   strip checks and their fixes
  plc/             nodes, slots, channels, signals, the I/O list, a slot's runs on a page (runs), draw
  circuits/        wire and cable sizing and circuit maths: subject (what is rated), circuit (sizing and volt drop), trace, load_points, protection,
                   load, kept (results and update map), rows (Checks rows), commands. Results are Checks
                   rows. Future power budget, short circuit and selectivity go here, nothing else
  locations/       locations, functions, location boxes, designations
  single_line/     single-line pages: what is on them (mod), their texts and marks (draw), what an edit takes along (edit), commands
  lists/           device and I/O lists from a spreadsheet: file (.csv, .xlsx), columns, devices, io, commands
  numbering/       renumber, fixed and provisional tags
  pages/           page types, page numbers, folders, frames, generated pages, the cover (front), their views
  title_blocks/    what a block's fields show (bind), what a change reaches through the frames (reach), the checks
  releases/        revisions, issue, release, the pre-release check, Compare, revision clouds
  reports/         report models and the BOM and their view: mod (rows and tables' types), owner, quantity, widths, kept/, bom, view,
                   commands/
  checks/          checks split by family: mod (scope), key (what a check belongs to), nets, places, grid, devices, cables; kept,
                   words_check, the checks view; choice (what the project turned off or ignored), its commands
  styles/          the wire, page, cable and rating table catalogues, what spans every catalogue, project
                   defaults (setdefault); where texts go is devices/text_place.rs
  properties/      the Properties palette's ECAD section, a row of it (row) and setprop, one file per object kind
  merge.rs         the merge dialog's rules
```
Every command declaration sits in its feature folder, as a `commands.rs` or `commands/` beside the rules it
calls.

## ecad-drawing-style: the look

```
ecad-drawing-style/src/
  lib.rs           REGISTRY: every crate's data set
  defaults/        the look's registry entries (text.rs, styles.rs) and its data set (data.rs)
  text/            text styles (mod.rs), fonts and FontLook (fonts.rs), textstyle and showtext rules (commands.rs)
  catalogues/      the text, location box and frame catalogues
  title_blocks/    the block a frame draws, laid out on its sheet (block_of), and the title block commands
```
The rules ask the look through `ecad_model::look::Look`, which `FontLook` implements; the cover layout and text
fitting (`fit`) are still in `ecad-electrical/src/pages/`.

## ecad-engine: session only

```
ecad-engine/src/
  lib.rs
  cad.rs           the canvas boundary
  convert.rs       ECAD items <-> drawing entities
  access.rs        ProjectHandle and the session lock
  background.rs    background jobs
  warm.rs          the kept views' first builds off the UI thread (report models, the Checks list)
  file.rs          a project's file on disk: the home folder, path normalising
  checks.rs        the engine side of the Checks list: text measured in the canvas's fonts, go-to handles
  generic.rs       the generic command runner: lock, declared file I/O, commit, echo, answer, schema, gate
  commands/        the command table (generic declarations + session commands), typed input, replies
  pointer/         what is under the cursor, the running tool's intent, picking and capture, previews, page marks, hover
  project/         open, persistence, owner, changes, handle map, page tree, parts (the session state groups)
  history/         history, branches, versions, points, merging, the event log
  translate/       translate, oops
  agent/           agent access, the bridge, the write gate, policy, tools
  export/          formats: PDF, Print Book (printbook.rs), DXF (dxf.rs); session command: exportdxf
  dev/             debugger, verify, snapshot, objects, checks, test_support (feature-gated)

  devices/         draw, interact, session commands: place, convertcomponent, addconnectionpoint
  symbols/         draw (proposals), session command: makesymbol
  wires/           draw, interact (wiring forms), session commands: wire, joinwires
  cables/          draw, views (traditional or fan), interact (the cable forms: slash, view, core, fan),
                   session commands: cableslash, cableadd, cablecore, cablefan, cableview
  continuations/   draw and interact
  references/      draw, interact, session commands (cables, devices): cablegoto, refgoto
  connectors/      interact, session commands: connector, pinlabel
  terminal_strips/ draw (strip pages), interact (terminal blocks, accessories), session command: bridge
  plc/             draw, interact (a new slot's Node and Slot in Place Symbol), session commands:
                   plcchannels, plcpage, plcflip
  locations/       draw, interact (location form)
  single_line/     what goes down next (next), the click tools (tool), session command: singlelinesymbol
  pages/           draw (frame, cover, generated pages), preview, session commands: newpage, openpage,
                   ecadinspect, deletepage, openrevision, closerevision, undoissue
  title_blocks/    draw (layout, dxf), session command: titleblockimport
  libraries/       the library files of this computer: the shelf (mod), what one offers (read), the standard picked from them (standard), their parts
                   (parts); session commands: libraryfiles, libraryopen, libraryoffer, libraryremove, librarystandard, librarygroup, partfind,
                   partshow, partpick
  underlay/        background drawings (commands, cache, draw) and the exchange folder (exchange_folder); session commands: underlay,
                   modifyunderlay, deleteunderlay, underlayinfo, panelexport
  from_3d/         session commands: panelfrom3dinfo, panelfrom3d
  images/          a picture made ready to keep (shrink), read when shown, draw, interact (click form); session commands: addimage,
                   replaceimage, cleanupimages
  import/          reading files from other programs: DXF (title blocks, logos, drawings from 3D)
  releases/        session commands: prerelease, release (renders through export/)
  reports/         draws report pages (device list, tables); session commands: printbook, reports
  styles/          draw (text styles), interact (text tools), session commands: showtext, hiddentext
  properties/      the Properties selection half (props.rs), forms (the forms no feature owns, one file
                   per form, and the helpers every form uses)
```
No `cmd/` folder: every generic command lives in electrical; each session command lives in its feature.

## ecad-widgets

```
ecad-widgets/src/
  lib.rs
  tokens/          screen tokens: type, size, space, radius, line, shadow, icon, shell, wheel
  prim/            primitives: button, field, label, row, segmented, kit
  control.rs       value controls (text entry, select, toggle, value box, read text, link)
  panel.rs, dialog.rs, splitter.rs, style.rs, wheel.rs
  table/           the one table component: source, view model, cells, edit, selection, strip, tint, export
  icons/           icons drawn in code
  fonts.rs         the embedded interface and sheet fonts, registered for egui
  showcase.rs      the component gallery
```

## ecad-app: by screen area

Only `lib.rs` at the root. Lines are `wc -l` of each folder.

| Area | What lives there | Lines |
| --- | --- | --- |
| `shell/` | window frame, bars, keys, wheel, layout, status, placing, dialogs, the project file dialog and close flow, the `App` struct | 8,076 |
| `commands/` | the action table, what the app runs, the tools | 2,652 |
| `inspector/` | the right panel: device, page, fields, details, layout tab, checks tab | 3,266 |
| `canvas/` | sheet, selection, markers, leaders | 574 |
| `pages/` | the Project panel's page list, preview | 1,935 |
| `workspace/` | the list workspace frame and shared detail | 1,151 |
| `devices/` | Devices tab and list, Renumber dialog | 1,421 |
| `lists/` | the Import a list dialog | 408 |
| `cables/` | cable list, editor, manager, cable view | 1,655 |
| `wires/` | wire list, rating section | 945 |
| `terminal_strips/` | terminal strip plan | 453 |
| `plc/` | PLC list, strip, card editor | 1,714 |
| `references/` | reference style and rows | 93 |
| `checks/` | Checks tab and list | 575 |
| `reports/` | report lists and windows | 1,524 |
| `publish/` | Release ▸ Publish | 644 |
| `title_blocks/` | the title-block editor | 2,987 |
| `library/` | Library ▸ Libraries, the symbol library and search | 4,705 |
| `history/` | History tab, merge dialog, release dialog | 1,951 |
| `settings/` | project settings windows and popouts | 5,228 |
| `agent/` | agent status, access controls, Agent panel, last write, undo session | 2,049 |
| `developer/` | Developer section and the debugger | 1,331 |

Beside `src/`, `locales/` holds the on-screen messages, read by stable id (`../developer/localization.md`):

```
ecad-app/locales/
  en.json                       id → English: the source every tr! call is checked against
  fr.json, de.json              id → translation
  fr.status.json, de.status.json  the translations a person has checked or commented on, with the
                                English they read; one with no entry is a draft
  rekey-map.json                English → id, so the re-key tool keeps ids stable
  pending/                      one file of new messages per pull request, folded into the catalogs by hand
```

`build.rs` folds the pending files into the build, so their messages work at once.

## Programs

`apps/ecad-desktop/src`: `main.rs`, `lib.rs`, `args.rs`, `startup.rs`, `window.rs`, `host.rs`, `folder.rs` (the
folder for new projects). `apps/ecad-mcp/src`: `main.rs`, `lib.rs`, `args.rs`, `bridge.rs`, `launch.rs`, `demo.rs`,
`bin/`.
