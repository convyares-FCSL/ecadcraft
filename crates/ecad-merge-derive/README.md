# ecad-merge-derive

Layer: Macro

## Purpose
`#[derive(Merge3)]`: a stored struct's three-way merge (ancestor, target, source), field by field, made from the
struct's definition. The derive writes one struct literal that names every field, so a field the merge does not
handle stops the build, and a new field needs only its declaration. Each field is merged as one value with a
conflict of its own (its id the object's, the key prefix and the field's name; its words the field's name), and
its value reads in the conflict through `ecad_model`'s `Shown` trait. How merging works is in
[`docs/design/history.md`](../../docs/design/history.md).

## Contents
- `Merge3`: the derive, and its `#[merge(..)]` field attributes: `key`, `label`, `show` (a field that reads
  differently from its type), `with` (a field merged by hand: a property map, a list), `nested` (a struct merged
  field by field, optionally under a key prefix: `datasheet.`) and `target` (the target's value). No
  attribute leaves a field out: a merge that gives a field no value loses it.

## Must not depend on
Macro rule: no workspace crate and nothing beyond `proc-macro2`, `quote` and `syn`; only
`ecad-model`, whose stored structs derive `Merge3`, depends on it (`cargo xtask layers` checks both). The code it
writes names `crate::merge::fields`, so it serves `ecad-model` alone.

## Key types
`Merge3` (the derive); the runtime is `ecad_model::merge::fields` (`Fields`, `Merge3`, `Shown`).

## How to test
```bash
cargo test -p ecad-model merge
```
The derive has no tests of its own: every derived merge runs in `ecad-model`'s merge tests, which keep the
conflicts' ids and words.
