# ecad-model

Layer: Core

## Purpose
The ECAD project itself: objects with stable ids, the ops that change them, transactions, and the
history that undo and redo extend. If a project were a set of paper drawings, this crate would be the paper, what may be put on it, and the
record of every change. All that knows a project builds on it.

## What it is not
- **Not the electrical rules.** It knows that a wire joins two points and that they are one net. Whether the wire is thick enough or what feeds it is
  `ecad-electrical`'s.
- **Not the file.** How the project is written to disk, and proved sound when it is read, is `ecad-file`'s.
- **Not the drawing.** It holds where a symbol stands on its page; its lines and texts are made by `ecad-engine` and shown by `ecad-canvas`.
- **Not the commands.** What a person or an agent can ask for is declared in the crates above, which hand this one ops.

## How it works together
**An edit.** A wire is drawn, and the engine hands the `Ledger` the ops that make it (`Ledger::commit_extended`):

1. Each **op** is one small change ("add this wire", "set this property"). It is applied to the `Document` in place, and gives the op that takes it
   back. The nets follow op by op.
2. More ops may join the same step: those of the caller's first pass, the wires put in order again where a net changed, and those of the caller's last
   pass (wire numbers, where the project numbers wires as they are drawn).
3. The result is checked: only what the step touched, so a step costs the same in a small project and a large one. If anything is wrong, every op is
   taken back and the caller gets a `ModelError`. The document is never left half changed.
4. What passed is added to the end of the log as one `Transaction`: who, when, a label and the ops.

**Undo** adds a new transaction that takes the last one back. Nothing is ever cut out of the log, so the history is complete, undos included. **A
project is unsaved** while the last transaction is later than the last one `ecad-file` has said is in the file.

**Trying without doing.** `Ledger::trial` and `Ledger::preview` go the same way, read the result and take it back. The preview of a command is made
so.

**A merge of two branches** compares three states: where they parted, and each side now. Only the objects either side changed are looked at. What one
side changed is taken; what both changed differently is a conflict with a choice. The result is ordinary ops, committed as any other edit.

## Contents
One folder per area (the crate docs say the same):
- `document`: the typed document and how it changes: `Document`, pages, sheets and papers, ops (each one self-inverting)
  and their effects, the invariants (checked in full or only for what a transaction touched), the reverse indexes,
  revisions, comparing two states (`diff`), and the `Ledger` (`Transaction`s applied with rollback, linear undo and
  redo, unsaved state), which reads a stored transaction (`RecordedTx`) back whole from the state it applies to.
- `objects`: the objects on pages: devices and their types and ratings, PLC, networks, wires, routes, panels, parts and loose parts,
  images, drawing aids, title blocks, reports with the ready-made ones of the base library, styles, user fields, and the
  libraries a project uses with its copies of the layers of its standard (`library`).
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
