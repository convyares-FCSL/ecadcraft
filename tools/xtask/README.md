# ecad-xtask

Layer: Dev

## Purpose
The workspace's own commands, run as `cargo xtask <command>`: the layer and README checks, the
source guards, the full CI run, the benchmark and the scoped test run. It is a developer tool and is
never shipped.

A command works on the checkout cargo runs it from, else on the one around the current folder, and names that folder first.

## Contents
- `layers`: the crate-map rules, one module per family: `src/layers.rs` (layers, no OS in Core or the app, `anyhow`,
  `tokio` and `rayon`, dev tools apart), `src/electrical_layers.rs` (the layers of files inside `ecad-electrical`), `src/ui_style.rs` (UI components and tokens), `src/ui_text.rs` (on-screen
  text through the lookup), `src/drawn_text.rs`,
  `src/errors.rs` (typed errors), `src/test_paths.rs` (tests filed by feature), `src/readme.rs` (a README per crate whose Contents names real files), and
  the `src/*_guards.rs` modules (typed model, views, engine rules, starters, no `unsafe` in the repository but in the
  SolidCraft plugin's generated glue and the one module of `twincat-ads` that calls TwinCAT's library, no history in the comments of
  `src/` or `defaults/*.toml`, one file ending, git libraries held to one commit).
- `licences` (`src/licences.rs`): the licence of every package against `licenses/allowed.json`, and the notices `ATTRIBUTION.md` names.
- `lint`, `ci`: fmt, clippy, tests (slow set included), layers, licences (the QA gate's run).
- `doc`: the API docs, private items included, with every rustdoc warning an error (not in `lint` or `ci`).
- `test-changed`: fast tests of the crates not pushed yet (`--with-dependents` adds their dependents).
- `bench`, `bench-gate`: the load benchmark, and its times held against the recorded figures.
- `demo`: writes the demo project.
- `readme-shots`, `guide-pictures`: retake the pictures of the main README and of the user guides.
- `i18n`: what the message catalogs lack, and the review sheet out and in ([localization](../../docs/developer/localization.md)).
- `release` (`src/release.rs`): the programs to give to other people, without the builder's user folder in them; `release-plugin`
  makes the SolidCraft plugin's package likewise.
- `clean-builds` (`src/clean.rs`): deletes build folders and merged worktrees.

## Must not depend on
Dev may use any crate, but nothing may use it. It holds no product logic: it reads `cargo
metadata` and runs `cargo`. `anyhow` is allowed here.

## Key types
There are none to start from; the entry point is `main` in `src/main.rs`. Each rule family's tables
(lists with reasons, no counts) sit at the top of its module. To change a layer rule, edit `TABLE` in
`src/layers.rs` and the layer table in `docs/developer/architecture.md`.

## How to test
```bash
cargo test -p ecad-xtask
```
The tests are unit tests in `src/`; `tests/all/` runs the built program from other folders. Run a command with `cargo xtask layers` and so on.
