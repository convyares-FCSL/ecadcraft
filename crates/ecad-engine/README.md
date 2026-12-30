# ecad-engine

Layer: Engine

## Purpose
The link between the ECAD project and the canvas. It draws each page from the model,
turns edits of the drawing into ECAD transactions, owns undo, redo and save, and runs the ECAD commands.
It uses `ecad-canvas` without its view, and it has no UI.

## Contents
- `project/`, `access.rs`: `Project` owns the document and the open page drawings, with its session state in groups (`project/parts.rs`: storage, display, counts, frame, indexes, defaults, asks, caller); `ProjectHandle` is the only way to reach it from outside, under a lock. `project/journal.rs` writes the recovery journal on its own thread and puts back what one holds on open; `project/autosave.rs` writes the file by itself ([saving](../../docs/design/saving.md)).
- `translate/`, `history/`, `file.rs`: turning drawing commands' changes into transactions, undo and redo, versions, branches and merging, and the `.ecadproj` file bound to a project.
- `commands/`, `generic.rs`: the command registry and shared helpers, and the one runner of the generic commands declared in `ecad-electrical` and `ecad-simulation`.
- `pointer/`: what is under the cursor and the running tool's intent, marks drawn over pages, hover text, and what the click-based forms share (picking, capture, previews). Each form is in its feature area's `interact` module; the forms no feature owns (connect, convert, wire, add connection point) are in `properties/forms/`.
- `convert.rs`: building the canvas's shapes from what the rules decide (with each feature area's `draw` module).
- Feature areas, each the engine half of the same area in `ecad-electrical` (its session commands, drawing and click forms): `cables/`, `checks.rs`, `connectors/`, `continuations/`, `devices/`, `images/`, `locations/`, `pages/`, `panel/`, `plc/`, `properties/`, `references/`, `releases/`, `reports/`, `styles/`, `symbols/`, `terminal_strips/`, `title_blocks/`, `wires/`.
- `simulation/`: a circuit tried in the open project, its tests and their report. `simulation/plc/` joins it to a PLC through `ecad-plc-link`: the channels and how each stands with the names of the PLC (`simulation/plc/channels.rs`), suggested names (`simulation/plc/suggest.rs`), analogue values (`simulation/plc/scale.rs`), and the link while the trial runs (`simulation/plc/mod.rs`).
- `from_3d/`, `underlay/`, `import/`: Update from 3D, the exchange folder and a DXF as a background, and reading files of other programs.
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
