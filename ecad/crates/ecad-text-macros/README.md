# ecad-text-macros

Layer: Macro

## Purpose
The `tr!` macro: an on-screen message read by its stable id, checked while the calling crate compiles.
The id must be in that crate's English catalog (`locales/en.json`, or the `"en"` part of a file in
`locales/pending/`), and the `name = value` pairs given must be exactly the message's `{placeholders}`
(a plural message also takes `n`). A wrong id or name stops the build at the call, naming the nearest id.
How catalogs, pending files and translations work is in
[`docs/developer/localization.md`](../../docs/developer/localization.md).

## Contents
- `tr`: parses the id and its values, checks them against the English catalog and expands to the calling
  crate's `text` module (`by_id`, `format_id`, `plural_id`, `count_of`).

## Must not depend on
Macro rule: no ECAD crate, no `cadcraft-*` crate, no UI toolkit; only `serde_json`, to read the catalog, and `thiserror`.
It reads the calling crate's own files at build time and nothing else.

## Key types
`tr!`.

## How to test
```bash
cargo test -p ecad-app --test all settings::languages
```
The calling crate's build is the test: a `tr!` with a wrong id or placeholder does not compile.
