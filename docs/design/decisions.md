# Decisions (binding)

The owner's decisions, by topic. This is the one decision log: every change follows it, and a change that would
need to bend a decision is raised with the owner first. A new decision is added under its topic as the rule it
sets, and a decision that replaces another replaces its text here. The source tree is [`layout.md`](layout.md);
the crate table and layer rules are explained in [`../developer/architecture.md`](../developer/architecture.md).
The reasons behind each area are in the topic notes beside this file.

## 1. Names

Glossary first ([`../reference/glossary.md`](../reference/glossary.md)); code, ops, file keys, JSON keys and
command ids use the same words.

- **ConnectionPoint**: the place a conductor lands on a device, and the pins of a connector.
- **TerminalBlock**: one unit on the rail, which may have levels (IEC 60947-7-1).
- **TerminalStrip**: a tagged run of terminal blocks plus accessories (`-X1`).
- **Connector**: plug or socket; its pins are connection points.
- "Terminal" alone never appears in code.
- **Jumper bars**, not link lines. A link made of real wire is a wire.
- **References**, one word for cross-references. **Draw**, never "look". Area names are plural, from the glossary.
- **Chunk**, never "part", for a piece of a saved snapshot: "parts" reads as electrical components.
- Old words are renamed everywhere, not kept for compatibility: command JSON parameter and answer keys, fields,
  locals, file chunk keys, enum variants and command ids (terminal → connection_point or terminal_block by meaning,
  link → jumper_bar, xref/refs → references, look → draw, outputs → reports).
- Standards are defaults, never the law: IEC 81346 letter codes, IEC 60617 symbols and IEC 60757 colour codes are
  what a new project uses, and any other letters, symbols or colour words are accepted.

## 2. Crates

- No `ecad-inspect`: the event log lives in `ecad-engine` `history/`, the snapshot in `ecad-engine` `dev/`.
- `ecad-widgets` is the UI kit (generic controls and screen tokens; tokens are a module).
- Core is ordered by what a crate knows: `ecad-model` defines what things are (a project, a page, a title block
  and its fields, the text kinds), `ecad-electrical` what they mean electrically (location, function, revisions,
  what fills a field), `ecad-simulation` what a circuit does when it is tried, `ecad-plc-link` how a PLC is talked to by name, and `ecad-drawing-style` how they look (frames and their title blocks laid out on a sheet, text styles, fonts
  and text fitting). The order is model → store → file → electrical → simulation → plc-link → drawing-style.
- What a project draws and starts with (symbols, style catalogues, defaults, the types of terminals, connectors and PLC slots, the
  languages) and the words findings are said in are to be a crate of their own, `ecad-library`, between `ecad-file` and
  `ecad-electrical`: a library file has to be read, checked and shown without knowing what a wire or a report is. It is not there yet.
  Until it is, those files are the first two of the ten parts of `ecad-electrical`
  ([how it is divided](electrical-modules.md)), and `cargo xtask layers` refuses a use of a later part.
- Electrical lays out its own content but owns no look: it asks through a `Look` trait that `ecad-model`
  defines and `ecad-drawing-style` implements: a text kind's style, whether a text is shown, a text's width, and a
  page frame's text styles, lines and title block (that of the frame `sheet` when the frame defines none). The checks that
  read the look (a title block field cut, the cover legend) stay in electrical and are given it.
- The defaults registry's mechanism (keys, levels, resolution) is `ecad-model`'s; each crate contributes its own
  entries (electrical the electrical ones, drawing-style the look ones). Drawing-style assembles them into one
  `Registry`, and the engine passes it to commands and views.
- The canvas palette (`Color`, sheet colours, markers, wire colours and dashes, line weights, the sheet font) is
  `ecad_model::palette`, so the UI kit uses `ecad-model` and nothing else of ours.
- `ecad-canvas` is the drawing canvas of ours, reached by a list of names that the engine, the app and the programs use.
  No Core crate uses it, and it uses no other crate of ours.
- No Core crate except `ecad-store` touches the OS: no files, environment, processes, network, clocks or
  randomness; the caller passes them in. Threads are allowed.
- Dependencies: `anyhow` only in Programs, `ecad-bench` and `xtask` (libraries return their own error type); no
  `tokio` anywhere but in `ecad-opcua`, dev-dependencies included; `rayon` only in `ecad-model`, `ecad-file`, `ecad-electrical` and
  `ecad-engine`; Core and Engine use no UI toolkit.
- App tests that need `ecad-mcp` or `ecad-desktop` live in those programs' own suites.
- No layer depends on one above it, dev-dependencies included; `cargo xtask layers` checks all of the above.
- No `ecad-cli`: headless use goes through `ecad-mcp`.
- A plugin ECAD ships for another program lives in this repository, under `plugins/<program>/`, not in a
  repository of its own. Each is a Cargo workspace of its own outside ECAD's, built on its own,
  with no ECAD crate as a dependency: its contract with ECAD is the published file formats. ECAD's workspace and CI
  never build it. `plugins/solidcraft/` is the first.
- No ECAD crate allows `unsafe`; the workspace forbids it. There are two exceptions in the repository. One is the generated
  WebAssembly glue in `plugins/solidcraft/plugin/src/bindings.rs` (wit-bindgen's Component Model bindings,
  no hand-written code), outside the workspace: that module alone allows `unsafe_code`, the plugin's own code
  denies it. The other is `crates/twincat-ads/src/dll.rs`, which calls Beckhoff's `TcAdsDll.dll`: a TwinCAT on the same computer
  is reached through its own library only, as its router refuses loopback TCP, and calling such a library needs `unsafe`. That module
  alone allows it, its crate denies it elsewhere and wants a reason beside each use, and `cargo xtask layers` refuses `unsafe` or its
  allowance in any other Rust file, those of the same crate included.
- The **System** layer has the ways to a PLC over a library of others, `twincat-ads` and `ecad-opcua`. Only `ecad-desktop` uses them.
- `twincat-ads` is the way to a TwinCAT on the same computer. It uses no crate of
  ours and knows nothing of ECADCraft, and only `ecad-desktop` uses it, whose module `twincat` makes it a driver for `ecad-plc-link`. It loads
  the library when a person connects, by its full path in the folder TwinCAT's registry entry names, so ECADCraft builds, starts and runs
  without TwinCAT. Nothing of Beckhoff's is in the repository or shipped. It declares no call that starts, stops, resets or loads a PLC.
- `ecad-opcua` is the way to the OPC UA server of a PLC: the driver of `ecad-plc-link` over the library `async-opcua`, which is MPL-2.0 and used
  unmodified. It uses no other crate of ours. It is the one crate with an async runtime (`tokio`), which the library needs: on a thread of its own, with a
  time limit on each call, no async signature, and a panic of the library said as a lost link.
  - **It is a build feature of `ecad-desktop`, `opcua`, off by default,** until the library has released two security fixes (roadmap, SIM-14). Without it
    the program holds nothing of the library and offers nothing of OPC UA. Whether the program handed the app a way to such servers is the one fact
    that Setup, About and every message go by.
  - **The library is held to one version** (`=0.20.1`, its other crates by `Cargo.lock`). Another is taken on purpose only: its changelog read, the tests
    of the link run.
  - **No password over a connection that others can read,** no certificate trusted without a person, and no trying again of what only a person can settle.
- `ecad-text-macros` is the one crate in the **Macro** layer: it holds `tr!`, depends on no workspace crate and on
  nothing beyond `proc-macro2`, `quote`, `syn` and `serde_json`, and only crates that call `tr!` depend on it.

## 3. Layer purposes

- **ecad-widgets**: generic controls and screen tokens, no ECAD knowledge.
- **ecad-app**: the ECAD user interface: screens, panels, lists, editors and UI state. It turns user actions into
  commands and shows their results. No rules, no disk, no OS, no parsing of domain values.
- **ecad-desktop**: the process, the window, OS integration, and wiring the app to the engine.

## 4. ecad-electrical feature folders

As in [`layout.md`](layout.md), and:

- A feature has one folder in `ecad-electrical`, and may have one of the same name in `ecad-library` once that crate is there: the
  folders there carry the names of the features they come from, so `plc/` is in both.
- `terminal_strips/` (not `strips/`) holds jumper bars too.
- `reports/` (not `outputs/`) holds report models and the BOM.
- Ratings are read by the model (`ecad-model`'s `objects/devices/reading.rs`): one reader for every group over one
  grammar, a value to a field by the field's type, the marker words in `objects/devices/marks.rs`. A field set on
  its own and a whole rating text accept the same words. It is in the model because a list field's set (a fuse
  bank's outputs) is model code and has to read each value. `ecad-electrical`'s `devices/ratings/` stores what was
  read, keeps text that is no rating as the note, draws the rating line, and holds the rating tables' dataset.
  Wire and cable sizing lives in `circuits/` (`circuit` for sizing and volt drop, `trace`, `protection`, `load`);
  results are Checks rows. Future circuit maths (power budget, short circuit, selectivity) goes in `circuits/` and
  nowhere else. Trying a circuit is no such calculation and has a crate of its own, `ecad-simulation`, which asks these rules.

## 5. ecad-engine

- Commands are generic by default: one generic runner (parameters struct, rules call, the file I/O the command
  declares, commit, JSON answer, MCP schema, undo, agent gate). An engine command file exists only where the command
  needs the session (drawing, cursor, selection, drawing entities).
- Feature names mirror ecad-electrical's: a file until it has draw or interact code, then a folder.
- `reports/` draws report pages; `export/` holds formats (PDF, Print Book, later DXF); `dev/` holds the debugger,
  verify and test support.
- A command's JSON form never prompts and never opens a dialog; only the UI starts its interactive form.

## 6. The dev tree

- Developer and test tools live under `tools/` (`ecad-bench`, `ecad-inspector`, `xtask`) and are never shipped:
  no product crate depends on them (`cargo xtask layers`).
- Product code is Rust only. A developer tool under `tools/` may use HTML, CSS and JavaScript (the inspector's
  page); it ships with no product, runs no server by default, never changes a project and escapes every value it
  shows.
- The debugger is read-only: it copies what it shows and releases the project before drawing, and runs replay and
  file checks only on request, on copies.

## 7. The canvas and CADCraft

- ECAD runs on its own canvas, `ecad-canvas`, based on CADCraft's work and with its credit kept (`NOTICE`,
  `ATTRIBUTION.md`, which names the commit it was taken from). ECAD is not a fork: no CADCraft crate is in the
  repository and nothing is synced from it. A single fix is copied, with credit, when ECAD needs it.
- The canvas has no block editing, external references, LISP, layouts or 3D, on a project's page or on a plain drawing.
- ECAD IDs are allocated by ECAD, never taken from drawing handles; the engine keeps a map between them, because
  handles change on import, paste and explode.
- Shared libraries come from `craft-libs`, held to one commit. The commit moves on our own account, in a change of its own.

## 8. Platforms and versions

- ECAD is desktop-only: no web or wasm product, and no ECAD crate has to build for wasm.
- ECAD builds, tests and runs natively on Windows and Linux. Project files belong in a local folder; network,
  synced and removable folders are unverified until tested.
- Versions: the product version carries `-dev` between releases, release tags are `ecad-v…`, and file format
  versions are independent of the product version.

## 9. The document model and ops

- Typed objects change through whole-object ops (`ModifyDevice`, `ModifyWire`, `ModifyCable`, `ModifyPage`,
  `ModifyProject` and the like). `SetProperty` is only for display choices and per-object defaults; a reserved key
  in a property bag is a read error.
- A new op is added only when existing ops cannot express a change cleanly. A change to the format of existing
  records goes to the owner.
- A device's type is stored, copied from the symbol when the device is made, and never inferred again; changing
  it is one `ModifyDevice`.
- A connection point's **role** (`supply` or `output`, for a device that passes power through) is stored on the
  device's point, never read from its name afterwards. It is seeded from the terminal marking when the point is
  made from a symbol (a power supply's `L`, `L1`–`L3`, `N`, `PE` and a transformer's `1…` primary are its supply
  side, its other points its outputs), as `protective_earth` is, and changed per device by
  `ModifyConnectionPoint`, which changes only the role. How many wires a point takes, like its label, is changed by
  taking the point off and putting it back under its own id in one transaction, so its wires stay. Connector pins and points added later start with none; a
  power supply or transformer with no role on any point is a Checks row where the load tree needs one, never a
  guess.
- What a device does in a circuit is said by its symbol, its part and the device, and holds in the order device, part, symbol
  ([behaviour.md](behaviour.md)). A kind that nobody has said is never guessed. A figure the device type has a field for stands there
  alone.
- One device has any number of representations, of any embedded definitions, each with its own role; a
  representation with connection points gives each point's position in its own definition.
- A linked device cannot be deleted until its links are removed.
- Stored angles are radians; degrees appear only at the command and UI edges.
- Typed text is `Text<N>` / `LongText<N>` and refuses hidden and bidirectional control characters.
- Folders are typed (`AddFolder`, `RemoveFolder`, `ModifyFolder`): a parent exists, there is no cycle, and depth
  is at most 8.

## 10. File format and storage

- A project is one self-contained `.ecadproj` file. Git is an optional integration, never the model; there are no
  folder projects.
- The container is redb, pinned to one exact version. Steps and snapshots are in ECAD's own compact form (codec `bin/1`), which
  reads back as JSON, compressed with Zstandard (`zstd`). The hash chain over transactions is kept.
- Snapshots are split into chunks: `page:<id>`, `library:<id>`, `model:project` and `model:<kind>:<bucket>` (about
  1,024 objects each, bucketed by a fixed mix of the ID), so an edit rewrites one chunk. The tag high-water mark travels in a
  `model:meta` chunk.
- An automatic snapshot is written every 2,000 transactions (`cache.every`, 16 to 1,000,000), as a `versions` row
  of kind `auto`, never a name prefix. Every named point gets a snapshot in the save that writes it. A snapshot
  records at most 1,024 entries of each undo and redo stack.
- **One file version.** `SCHEMA_VERSION` moves once per release, at its first format change; a test pins the format to the
  golden fixture. An
  older file, from the first public release on, is brought up to date as it opens, with the old one kept beside it; one
  from before that release and a newer one are refused in one sentence and left as they are. An unknown `meta` name, field or
  word opens the project read-only, names it, and leaves the file as it is. Transactions, ops and records refuse unknown
  fields.
- A writer holds an operating-system lock on `<file>.lock`; another opener is read-only. A clean close deletes the
  lock file (while still holding the lock; a writer counts as holding it only once the file it locked is still at
  the lock path). A crash never locks a project out, and a lock file left by a crash is reported when reclaimed.
- **There is no Save.** Every change goes into the recovery journal at once and into the file by itself; closing
  and opening ask nothing, and Save As makes a copy ([saving.md](saving.md)).
- Nothing is written to a file that was replaced, moved or removed by something else; Save As is offered.
- A DXF placed by hand is an `Underlay` record (at most one per page), a plain background that names no device. Its DXF is a kept copy in `assets`, named by
  hash; the project never reads the DXF from its path again, so it opens the same anywhere. Agents
  pass it as data. A file that lacks an underlay's kept copy opens read-only, naming it. Assets are
  stored uncompressed until large assets get compression.

## 11. Tags and numbering

- A tag is an identity: the same tag anywhere means the same device. Case, a leading `-` and leading zeros do not
  matter (`-K1` and `-K01` are one tag). A new project pads numbers to 2 digits.
- A tag's state is stored with its value: `TagSlot` is `None`, `Automatic(tag)`, `Fixed(tag)` or
  `Provisional(tag)`. A provisional tag is stored bare and shown with `?` (`-K?3`); the `?` is read once at entry
  and made once for display. A provisional and a real `-K3` are different tags.
- Devices and cables share one tag namespace. The next automatic number is above the high-water mark, so a deleted
  tag is not given again; provisional tags do not raise the mark. Finalise gives a provisional tag a real number.
- One planner serves Renumber, Finalise, the next free number and merge renumbers; a plan never produces a
  duplicate, and a renumber applied after the project changed since its preview is refused.
- A duplicate is never a dead end: a tag someone else holds offers swap, make them one device, or the next free
  number, done only on the user's choice; without a choice the command refuses and names all three.

## 12. Wires and nets

- Nets are derived, never stored. Crossings never join; a route end landing on another route does.
- A line with a free end carries no wire. A symbol placed with one of its connection points on a free line end
  connects it: the end lands on that point.
- Wire numbers are stored on the wires, as user data: the numbering pass writes them inside the user's own
  transaction, on the nets the commit touched only, and never on undo, redo, replay or open.
- A typed wire number already used by another net offers swap, another number, or merging the nets when that is
  electrically sensible.
- A join that would short two potentials, or bring two different fixed wire numbers together, is refused with a
  way out.
- A potential names its wire: type, colour, smallest size and look. A wire type names no potential, and a wire stores only what
  was set by hand ([Wires](wires.md)).
- Wire colours are IEC 60757 codes by default, with a three-letter style and free text allowed.

## 13. Pages, sheets and references

- Generated pages (PLC nodes, I/O list, terminal plans, cable schedule, BOM, cover, contents, revision history)
  are never added by themselves. The person adds them from the Project tab's **Add to project** or **New page**,
  choosing the folder and seeing the number first.
- A page's number is stored when the page is made; moving a page or putting it in a folder never renumbers it.
- The model origin is the page's bottom-left corner, the paper edge. The grid's zones span the whole frame, title
  block included. A new project's sheet is A3 landscape with columns 1–8 and rows A–F.
- The sheet frame is drawn on the locked layer `ECAD-FRAME` and is never edited as drawing.
- A title block is data, in a project and in a library alike: no title block is drawn in code. One function (`TitleBlockLayout::fitted`) lays it
  out on a sheet. A block stands where its own frame has it and in that frame's line weights, whichever page borrows it.
- Every frame with no title block of its own takes that of the frame `sheet`, from the project, its standard, or the nearest layer that has one.
- Reference texts are derived, never stored; editing one is refused. A reference reads from the frame of each
  end's own page, in the project's reference style (a new project uses `105/B3`). An orphan reads `?`.
- References are by ID, never by tag or page name.
- A panel layout page is `PageKind::PanelLayout { enclosure, scale, view }`: what it shows is data on the page, never
  inferred from its type or contents. One overview page per enclosure and any number of others, at most one enclosure per location entry. The
  scale is `1:n` from a fixed list (1, 2, 2.5, 4, 5, 10, 20). Every position on the page is in millimetres on one
  face from its bottom-left corner, so a new scale moves nothing stored. Nothing is refused for
  being off a face, over a run or past a rail's end: Checks lists it.

## 14. History, branches and releases

- Versions and revisions are named points keyed by kind and name, so a version `B` and a revision `B` coexist. A
  revision follows the project's revision scheme (stages of letters or numbers, the default numbers from 1), and
  the scheme is locked once anything is issued. Revision records are typed.
- Revisions are issued only on `main`, and `main` cannot be archived. Issuing records Finalise and the issue in
  one transaction. Undoing an issue is asked about, never a plain undo.
- A branch merges into, and updates from, its parent only. A merge is one step of ordinary ops on the target;
  nothing is preselected and every conflict offers at least two choices; undoing a merge reopens the source branch.
  Version names are not merged, and revision fields never merge into `main`.
- Branch actions are written to the file at once and are not undoable steps. Restore is one ordinary step holding
  the difference between the live state and the point.
- The file keeps times in UTC; the History tab shows local time.

## 15. Devices, locations and functions

- A device's location and function are stored on the device as `Place` (`Unset`, `Manual(id)`, `Proposed(id)`),
  never inherited. Location boxes, pages and the project only propose. A conflict is never changed without asking;
  the default answer is Leave; JSON calls never prompt.
- The project's locations and functions are two trees. An entry stores its own level and its parent; the full
  designation is derived, shown everywhere and never stored, so a rename or a move changes one entry. Each change is
  an op on one entry. A tag is unique under its parent; there are no kinds of entry and no stored order.
- A symbol's tag shows its location or function only where the symbol's box, or else its page, says another; the project
  chooses the full designation, the last level or none for each. Every other text gives the full designation.
- A connector is one device; its two halves are told apart by their keys, written `-X10.S` and `-X10.P`.
- A jumper bar is a terminal strip property, never a conductor.
- A footprint is another representation of the same device (`Role::Footprint`), never a second device; a device
  has at most one. Its size comes from the device's typed datasheet values (`Datasheet`: size, mounting, door
  cut-out, a terminal strip's pitch), a no-size device takes the standard's placeholder. Placing a no-location
  device proposes the enclosure's location; a device at another location is asked about, default Leave.
- `Motor.rated_voltage` (`Option<Volts>`) has a mismatch check against its circuit. The UI shows the field and
  suggests the circuit's or the part's value, never filling it in silently, and shows a mismatch inline.

## 16. Circuits and rating tables

- **ECAD ships no IEC or BS 7671 table values.** Rating tables are entered by the user or imported from a source
  they are licensed to use; the only rows in the repository are synthetic test fixtures.
- Every rated wire and cable is checked against **Ib ≤ In ≤ Iz**, and its volt drop against its limit:
  5 % by default, settable from 0.5 to 20 %. A volt drop assumes nothing: a missing length, current,
  size, resistance or supply is named and no figure is shown. Known loads over the limit on their own read `at least`; a
  cable whose loads are not all known is worked out at its protective device's rating, and the figure says so.
- Calculations are checks, not tools: every result is a row in the Checks list. A project that does not rate wires
  makes no rows.

## 17. Agent access

- One gate serves every agent call, headless and live. An agent never runs the agent access setting or the file
  and session commands, and `save` writes only to the project's own file.
- One agent writes at a time. Every agent edit is recorded with the agent as author; over the live bridge an
  agent undoes only its own steps. Undo session is a run of ordinary undos recorded as the person's.
- The person can list the folders an agent may use, on Settings ▸ Agent and nowhere else. It is held where files are opened, for every
  command, and beside every other limit: the narrower counts ([why](agent.md#the-folders-an-agent-may-use)).
- Agents connect over MCP only: the app has no built-in chat yet.

## 18. User interface

- A feature does not add a panel, dialog or toolbar. It adds a column set, page type, wheel table, Standards
  catalogue or tool; a missing slot is fixed in the shell. The Agent panel is such a slot: a tab of the
  shell's right rail, as Checks is.
- Every manager is a column set on the one `ecad-widgets` table.
- Panels use only `ecad-widgets` components for values; anything the person can change looks editable, and a read
  value never looks like an input.
- No refresh buttons: views stay live.
- The window's own state (shell layout, each page's zoom, a cable's traditional or fan view) is kept outside the
  `.ecadproj` file and is never a transaction.
- Sheet text sizes are cap heights. Print is mono by default, with the colour code in the wire label.
- On-screen text is read by **stable message id** from JSON catalogs in `ecad-app/locales/` (`en.json` is the
  source; `fr.json` and `de.json` beside it), through `tr!`, which checks each id and its placeholders while the
  app compiles. New messages go in one `locales/pending/` file per pull request; `cargo xtask i18n fold-pending`
  folds them in by hand on `dev`. What a person has checked is kept in a sidecar file, with the
  English they read, so a changed English shows the translation as stale; a translation with no entry there is a draft. ECAD keeps its own catalogs in
  this repository.

## 19. Views and update maps

- Every derived view has one way in, the project's `Views`; no full builds outside it and the view's own module.
- A view, list or index keeps an update map only where a full rebuild costs more than about 5 ms per edit on the
  large bench project; otherwise it rebuilds after each commit. No update maps for terminal strip pages, PLC,
  connectors or the book outline. Where a view keeps one, the map says which effects change what it shows, what it
  does for each, and that every other effect does nothing.

## 20. Defaults

- Built-in defaults are data: embedded TOML, one file per area, holding values only; each key's kind, range and
  levels stay in code, so a data file cannot widen what is allowed.
- A project has its own copy of the default values of each layer of its standard (ISO, the base it stands on, and a company's), taken once, in the
  step that makes the project, and is read by it. So a new version of the program or of a library changes no old drawing.
- "Not set" is stored as not set, and the nearest layer that says a value gives it. A value that no copy says is the program's: a default that came
  later than the copy, or one whose group is off in every layer that says it.
- A standard that stands on the base and not on ISO owes ISO nothing: no value, list, symbol or tag letter of ISO is read for it, and it gives each
  value that the base does not have. One that lacks a value is named for it and can't be picked. ISO's symbols are then a library to turn on.
- The program asks the project for the symbol of a key, never ISO: its own copy, its standard's, that of the layer below, or none, which is said. It
  knows a symbol by its key and a point by its key, whatever library they came from.
- A library is one unit of a project: one op changes it, and a merge asks about it once. A copy is never written again by an edit of something else.
- A house style is changed in the project, in the company's layer, by the ops that write one value there.
- Drawn text reads its text kind's style; the drawing crates hold no literal heights or style names.
- A built-in symbol is one text file in `library/iso` ([how it is written](../../library/README.md)); no symbol is drawn in code. What a file
  says stands nowhere else: its tag letter reaches the defaults registry from there.
- What a built-in symbol holds is recorded by its content hash in a test. A symbol that changes gets a new version with its new hash.
- The program reads its symbols from a library file inside it, which `ecad-iso` has made of the folder while the program is built. It is opened by the
  code that opens any library (`ecad-library`), and there is no second way. The rules for symbols stay in `ecad-electrical`.

## 21. Fonts

- The interface font (IBM Plex Sans) and the sheet font (Barlow Semi Condensed) are in ECAD's repository, under
  `assets/fonts`, unmodified, each with its licence (OFL-1.1) and a row in `ATTRIBUTION.md`; a test checks
  their checksums. `ecad-widgets` embeds the interface font and `ecad_model::palette` the sheet font, so nothing is
  read from disk at run time.

## 22. Docs and comments

- **Docs are part of done.** A change updates, in the same commit, every README, crate and module doc and comment
  it touches so they describe the code as it now is. No "docs later".
- **No history in source.** Comments in `src/` and in the built-in data (`defaults/*.toml`) say what the
  code or value is and why, in domain words. No brief, design, lane, review-finding, question or requirement
  numbers, no section marks, no record of who ruled, no dates. History lives in git and in
  `docs/archive`; the current docs follow the same rule; only READMEs may link to documents in `docs`. `cargo xtask layers` enforces this.
- Test module docs say what they test, not which brief or role they came from.
