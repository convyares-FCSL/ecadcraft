# ecad-electrical

Layer: Core

## Purpose
The electrical rules of an ECAD project, decided from the document alone: what a device, wire,
cable or terminal strip is, how a panel is laid out, what the checks say, what a report lists and how a generated page is
laid out. It reads a `Document` and returns plain data (positions in mm, texts, styles, ids) or ops.
The engine crate turns that into drawing entities.

## Contents
One folder per feature area under `src/` (the crate doc in `src/lib.rs` gives one line each):
- `devices/`, `symbols/`, `locations/`, `numbering/`: devices and tags, device kinds and ratings, the rules for symbols (the built-in ones are in `ecad-library`), locations and designations, renumbering.
- `wires/`, `cables/`, `terminal_strips/`, `connectors/`, `plc/`: the electrical objects and their rules: wires and routes, cables and cable slash, terminal strips with terminal blocks and jumper bars, connectors, PLC nodes, slots and channels.
- `panel/`: the panel layout: enclosures, faces, what stands on them, heat, and the files to and from 3D.
- `references/`, `continuations/`: device and cable references, continuation arrows.
- `checks/`, `circuits/`: the Checks list, wire and cable sizing (each result a Checks row), and the power budget.
- `reports/`, `releases/`: the BOM and the other lists; revisions, issue and release.
- `pages/`, `title_blocks/`, `styles/`, `defaults/`, `properties/`: page types, frames and generated pages, what a title block's fields show and its checks, the electrical style catalogues (wire, page, cable, rating table) and what spans every catalogue, the electrical registry entries and their built-in data set (the mechanism is `ecad_model::registry`), the Properties palette rows.
- `images/`, `lists/`, `language/`: the images a project keeps, lists read from and written to spreadsheets, and the language pages print in.
- `required_fields/`, `user_fields.rs`: which fields a complete object needs, and the five fields a company names itself.
- `devices/text_place.rs`: where a symbol's texts go (tag runs, gaps, free places, moved texts).
- `dev.rs`: test counters, built only with the `test-counts` feature (the engine's tests turn it on).
- `commands/`, `fields.rs`, `hover.rs`, `error.rs`, `merge.rs`, `views/`: the generic command runner and its JSON input, the grammars of text typed into a field, a line of a hover, the crate's errors, merge value rules, and the update pipeline for derived views.
- `defaults/`, beside `src/`: the built-in data as TOML. `examples/check_panel_drawing.rs`: reads a panel drawing file, for the SolidCraft plugin's tests.

The look (text styles, fonts, the text, location and frame catalogues, the built-in title block)
is `ecad-drawing-style`; the rules reach it only through `ecad_model::look::Look` and the
`Registry` the engine passes in.

## Must not depend on
Core rules: no canvas, no UI, no OS access (no files, clock, environment or process:
callers pass the time in) and no font lookup. It uses only `ecad-model`, `ecad-store` and
`ecad-file` (for `definition_hash`), the Core crates before it. The Core crates after it use it,
and it knows nothing of them.

## Key types
`checks::Check` and `checks::Fix` (a Checks row and its fix), `commands::run::Generic` (a
generic command), `views::Views` (the derived views of a project), and
`checks::nets::page_checks`, which starts from a `Document`.

## How to test
```bash
cargo test -p ecad-electrical
```
Unit tests sit inside the modules; the integration tests are one executable, `tests/all/main.rs`,
with one folder per feature area (`tests/all/<area>/`), so `cargo test -p ecad-electrical <area>`
runs one area. Behaviour that needs the engine is covered by `ecad-engine`'s tests. Slow tests are
marked `#[ignore = "slow: …"]` and run only at the QA gate.
