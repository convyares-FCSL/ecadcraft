# ecad-model

Layer: Core

## Purpose
The ECAD project itself: objects with stable ids, the ops that change them, transactions, and the
history that undo and redo extend. It is the first crate in Core, so everything else builds on it.
It has no drawing engine, no UI, no file encoding and no I/O.

## Contents
One folder per area (the crate docs say the same):
- `document`: the typed document and how it changes: `Document`, pages and sheets, ops (each one self-inverting)
  and their effects, the invariants (checked in full or only for what a transaction touched), the reverse indexes,
  revisions, comparing two states (`diff`), and the `Ledger` (`Transaction`s applied with rollback, linear undo and
  redo, unsaved state), which reads a stored transaction (`RecordedTx`) back whole from the state it applies to.
- `objects`: the objects on pages: devices and their types and ratings, PLC, networks, wires, routes, panels, parts and loose parts,
  images, drawing aids, title blocks, reports, styles and user fields.
- `connectivity`: nets (kept up to date by every op), wire order and wire numbers, jumper bars, a potential's typed
  supply (voltage, AC or DC, phases, frequency), and results worked out from the document.
- `naming`: typed ids, tags, prefixes, renumbering by rule, property keys, words and checked text.
- `geometry`: points, units, colours and connection point names.
- `look`: the kinds of text (`TextKind`), a kind's resolved style (`TextStyle`), whether a text is shown (`Shown`), a
  page frame's text styles, lines and title block (`FrameText`, `FrameDraw`, `FrameBlock`), and `Look`, through which
  the electrical rules ask for them and how wide a text is.
- `merge`: the three-way merge of two branches' states.
- `registry`: the defaults registry's mechanism: entries, kinds, levels, resolution, the built-in data sets each
  crate declares and the `Registry` that lists them together (`registry::data`), and style catalogues: their fields,
  built-ins and the hooks a declaring crate gives them (`registry::styles`).
- `palette`: the canvas palette: the paper and dark sheet colours, markers, wire colours and dashes, line weights in
  mm, the sheet font's bytes.
- `dev` (private): the verify-mode switch (a developer and test hook).

## Must not depend on
No other ECAD crate (principle P10), so a change of the canvas cannot
change the document or replay. No UI. No OS access: it reads no environment, clock or file, and the
program passes in anything it needs (for example `dev::set_verify_invariants`).

## Key types
`Document`, `Op`, `Transaction`, `Ledger`, `Author`, `Connectivity`, `ModelError` (all re-exported
from the crate root).

## How to test
```bash
cargo test -p ecad-model
```
Tests are in `tests/all/` (one executable). Test runs turn on the `verify-invariants` feature,
which checks the full invariants after every transaction. Slow tests are marked
`#[ignore = "slow: …"]` and run only at the QA gate.
