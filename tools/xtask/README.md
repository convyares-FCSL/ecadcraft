# ecad-xtask

Layer: Dev

## Purpose
The workspace's own commands, run as `cargo xtask <command>`: the layer and README checks, the
source guards, the full CI run, the benchmark and the scoped test run. It is a developer tool and is
never shipped.

A command works on the checkout cargo runs it from, else on the one around the current folder, and names that folder first.

## What it is not
- **Not part of the program.** Nothing here runs on a user's computer.
- **Not a judge of the code.** `layers` finds what can be read off the source: who uses whom, a colour written by hand, a README without its sections.
  Whether a rule is in the right place a person has to see.
- **Not a build system.** It calls `cargo`, and keeps no state of its own.

## How it works together
**`cargo xtask layers`** asks `cargo metadata` for the crates and who uses whom, then hands it to one guard after the other. Each reads the sources it
is about and gives back sentences: the file and line, and what to do instead. All of them are printed, not just the first, and the command fails if
there is one. What each guard prevents is in [Guards](../../docs/developer/guards.md).

**`cargo xtask test-changed`** asks git which files changed since the last push, finds the crates they are in and runs the fast tests of those.

## Contents
- `layers`: the crate-map rules, one module per family: `src/layers.rs` (layers, no OS in Core or the app, `anyhow`,
  `tokio` and `rayon`, dev tools apart), `src/electrical_layers.rs` (the layers of files inside `ecad-electrical`), `src/ui_style.rs` (UI components and tokens), `src/ui_text.rs` (on-screen
  text through the lookup), `src/drawn_text.rs`,
  `src/errors.rs` (typed errors), `src/test_paths.rs` (tests filed by feature), `src/readme.rs` (a README per crate whose Contents names real files), and
  the `src/*_guards.rs` modules (typed model, views, engine rules, starters, no `unsafe` in the repository but in the
  SolidCraft plugin's generated glue and the one module of `twincat-ads` that calls TwinCAT's library, no history in the comments of
  `src/`, `defaults/*.toml` or the libraries' `defaults.toml`, one file ending, git libraries held to one commit).
- `licences` (`src/licences.rs`): the licence of every package against `licenses/allowed.json`, and the notices `ATTRIBUTION.md` names;
  `licence_texts.rs` has every licence text of what is in the programs, and writes them to one file.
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
metadata` and runs `cargo`. It may use `anyhow`; nothing does at present.

## Key types
There are none to start from; the entry point is `main` in `src/main.rs`. Each rule family's tables
(lists with reasons, no counts) sit at the top of its module. To change a layer rule, edit `TABLE` in
`src/layers.rs` and the layer table in `docs/developer/architecture.md`.

## How to test
```bash
cargo test -p ecad-xtask
```
The tests are unit tests in `src/`; `tests/all/` runs the built program from other folders. Run a command with `cargo xtask layers` and so on.
