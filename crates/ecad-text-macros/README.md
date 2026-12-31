# ecad-text-macros

Layer: Macro

## Purpose
The `tr!` macro: an on-screen message read by its stable id, checked while the calling crate compiles.
The id must be in that crate's English catalog (`locales/en.json`, or the `"en"` part of a file in
`locales/pending/`), and the `name = value` pairs given must be exactly the message's `{placeholders}`
(a plural message also takes `n`). A wrong id or name stops the build at the call, naming the nearest id.
The `en!` macro gives a message's English as a string literal, its id checked the same way, for English
kept as data and translated where it is shown (a table's column title, read in the language shown each
time the table is drawn).
How catalogs, pending files and translations work is in
[`docs/developer/localization.md`](../../docs/developer/localization.md).

## What it is not
- **Not the translations.** The catalogs are `ecad-app`'s, and which language is shown is found while the program runs, in its `text` module.
- **Not a check of the other languages.** `cargo xtask i18n report` lists what they lack.

## How it works together
`tr!("some.id", name = tag)` is met while `ecad-app` is built. The macro reads the English catalog, finds the message and compares its placeholders
with the names given. If all fits, it writes a call of the app's `text` module with the id, which looks the message up in the language shown. If not,
the build stops at that line. The app's `build.rs` has it built again when a catalog changes.

## Contents
- `tr`: parses the id and its values, checks them against the English catalog and expands to the calling
  crate's `text` module (`by_id`, `format_id`, `plural_id`, `count_of`).
- `en`: checks a message id without placeholders and expands to its English text.
- `locales/en.json`: a small example catalog, read only by the doctests.

## Must not depend on
Macro rule: no workspace crate and nothing beyond `proc-macro2`, `quote`, `syn` and
`serde_json`; only crates that call `tr!` depend on it (`cargo xtask layers` checks both). It reads the calling
crate's own files at build time and nothing else; the calling crate tracks those files for rebuilds.

## Key types
`tr!`, `en!`.

## How to test
```bash
cargo test -p ecad-text-macros --doc
```
The doctests use the example catalog in `locales/en.json`: a good call compiles, and a wrong id or placeholder
does not (`compile_fail`). In the app, the build itself is the check.
