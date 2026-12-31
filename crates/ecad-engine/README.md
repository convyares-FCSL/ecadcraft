# ecad-engine

Layer: Engine

## Purpose
The link between the ECAD project and the canvas. It draws each page from the model,
turns edits of the drawing into ECAD transactions, owns undo, redo and save, and runs the ECAD commands.
It uses `ecad-canvas` without its view, and it has no UI.

## What it is not
- **Not the electrical rules.** What a wire is called, or whether it is too thin, it asks `ecad-electrical`. A rule found here is in the wrong place.
- **Not the canvas.** Shapes, snaps and picking are `ecad-canvas`'. The engine says which shapes are on the page and what they stand for.
- **Not the window.** Buttons, lists and dialogs are `ecad-app`'s. Everything here also works without one, as `ecad-mcp` uses it.
- **Not the file.** What the bytes are is `ecad-file`'s; when they are written is decided here.

## How it works together
**One project, one way in.** `Project` holds the ledger (the document and its history), the pages that are drawn, the lists worked out from them and
the file. The window, an agent and the threads beside them all reach it through `ProjectHandle`, which locks it. One that finds it locked is told
"busy" and does not wait.

**A command**, such as `wiretype` from the list of wires or from an agent:

1. The canvas' registry knows every command by name; `commands::specs` puts ours in it. `generic.rs` runs the ones declared in Core: it reads the
   parameters and refuses what does not read.
2. The command gets the project to read and gives back a plan: the ops and what it will answer. It changes nothing.
3. `Project::apply_edit` commits the plan. First it is refused if it may not be done now: an earlier state is shown, a trial runs, or an agent has
   control. Then the ledger takes it as one step, with the numbers of new wires in it where the project numbers wires as they are drawn.
4. What was worked out from the project is told what changed. The page in front is drawn again only if the change touches it. The step goes to the
   journal beside the file.
5. The answer goes back. If anything was refused, the project is as it was, ids included.

**A drawing by hand** comes the other way round. A person moves a symbol on the canvas, and the canvas asks its owner, the `Project`, whether that
stands (`project/owner.rs`). `translate/` compares the page with how it was last drawn, finds what each changed shape stands for, and makes ops of it:
"this device's symbol is now here". They go through the same commit, and the page is drawn from the document again. If it is refused, the drawing goes
back. So **the document is always the truth, and the drawing is made from it**.

**Drawing a wire** is a form (`properties/forms/wire.rs`): it gathers the clicks and then runs the command `wire`, the same an agent runs.

**Saving** needs nobody. About 2 s after the last change, and at most 30 s after the first, `project/autosave.rs` makes what has to be written and
hands it to a thread. Until then the changes are in the journal beside the file, which a thread of its own writes and flushes. If the file can't be
written they stay there and it is tried again. The reasons are in [saving](../../docs/design/saving.md).

**Opening** has two halves: `Project::read_file` reads and checks the file on any thread, and `Opening::attach` shows its first page. The rest starts
beside the open project: the check of the history, the copy of the day, and the first build of the lists and checks (`warm.rs`).

**A trial** (`simulation/`) holds a circuit made from the project and passes it a little time in each frame. While there is one, edits are refused,
except to the names of PLC variables while no PLC is joined to it. When it ends nothing of it is in the project.

## Contents
- `project/`, `access.rs`: `Project` owns the document and the open page drawings, with its session state in groups (`project/parts.rs`: storage, display, counts, frame, indexes, defaults, asks, caller); `ProjectHandle` is the only way to reach it from outside, under a lock. `project/journal.rs` writes the recovery journal on its own thread and puts back what one holds on open; `project/autosave.rs` writes the file by itself. `project/save_as.rs`, `project/daily_copy.rs` and `project/history_check.rs` work beside the open project.
- `translate/`, `history/`, `file.rs`: turning drawing commands' changes into transactions, undo and redo, versions, branches and merging, and the `.ecadproj` file bound to a project.
- `commands/`, `generic.rs`: the command registry and shared helpers, and the one runner of the generic commands declared in `ecad-electrical` and `ecad-simulation`.
- `pointer/`: what is under the cursor and the running tool's intent, marks drawn over pages, hover text, and what the click-based forms share (picking, capture, previews). Each form is in its feature area's `interact` module; the forms no feature owns (connect, convert, wire, add connection point) are in `properties/forms/`.
- `convert.rs`: building the canvas's shapes from what the rules decide (with each feature area's `draw` module).
- Feature areas, each the engine half of the same area in `ecad-electrical` (its session commands, drawing and click forms): `cables/`, `checks.rs`, `connectors/`, `continuations/`, `devices/`, `images/`, `locations/`, `pages/`, `panel/`, `plc/`, `properties/`, `references/`, `releases/`, `reports/`, `styles/`, `symbols/`, `terminal_strips/`, `title_blocks/`, `wires/`.
- `simulation/`: a circuit tried in the open project, its tests and their report. `simulation/plc/` joins it to a PLC through `ecad-plc-link`: the channels and how each stands with the names of the PLC (`simulation/plc/channels.rs`), suggested names (`simulation/plc/suggest.rs`), analogue values (`simulation/plc/scale.rs`), and the link while the trial runs (`simulation/plc/mod.rs`).
- `from_3d/`, `underlay/`, `import/`: Update from 3D, the exchange folder and a DXF as a background, and reading files of other programs.
- `template.rs`: a project made from another one.
- `sketch.rs`: the page's drawing tools on a symbol or a title block being drawn.
- `recents/`, `samples.rs`, `copies.rs`: what Home shows of a project without opening it, the sample projects, and the daily copies of a file.
- `problem_report.rs`: the pictures and the project file that go along with a report of a problem, in a folder of their own.
- `agent/`: the write gate and bridge for agents (shared by the window and `ecad-mcp`).
- `background.rs`, `warm.rs`: work off the UI thread and the kept views' first builds.
- `export/`: Print Book (PDF), printing, and pages as DXF, through `craft-pdf` and `craft-dxf`.
- `dev/`: the debugger's copies and checks, verify, the snapshot, and `test_support` (`ProjectBuilder`, for tests of this and later crates).

## Must not depend on
Engine rules: no UI crate (no `ecad-widgets`, no `ecad_canvas::view`), nothing in App,
Programs or Dev. It may use Core and `ecad-canvas` without its view. It has no file encoding of
its own (that is `ecad-file`) and puts no ECAD meaning into upstream crates.

## Key types
`Project`, `ProjectHandle`, `commands::specs` (the command registry), `ProjectError` (why a project could not be read or changed:
busy, not attached, no such page, a refusal, or a file, store or model error, each as its own variant), `ProjectFileError` (why opening, saving or switching a branch
failed, as the choice it leaves the person: damaged, other version, locked, not found, access refused,
read-only, replaced, other I/O).

## How to test
```bash
cargo test -p ecad-engine
```
Tests are in `tests/all/` (one executable), one folder per feature area (`tests/all/<area>/`).
Slow tests are marked `#[ignore = "slow: …"]` and run only at the QA gate. Every command also has
an MCP contract test in `ecad-mcp`.
