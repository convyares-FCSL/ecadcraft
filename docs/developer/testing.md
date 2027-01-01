# Testing and benches

ECAD is Rust: what builds and passes clippy mostly works. So tests are cheap enough to run on every commit, they
run only for what changed, and the full suite runs once, at the QA gate (the pull request from `dev` into
`main`). This page covers where tests go, the fast and slow sets, how to run only what changed, what CI runs,
and the load benchmark.

## Where tests go

**One integration test executable per crate.** Each crate has `tests/all/main.rs`, and every test file is a
module of it, under `tests/all/<feature>/` (the feature folder of the code it covers), one module per file.
Shared helpers are in `tests/all/common/`: look there before writing one. In `ecad-app` they start the app in a window, open
a page, run a command, press, click, type, find a row and keep a picture (`drive.rs`, `picture.rs`); in `ecad-mcp`,
`on_the_demo` opens a copy of the demo, which is built once for all the tests of a build. Tests are named `<module path>::<test>`, so
`cargo test -p <crate> <name>` runs one module's tests. A test is named for what it checks, never for where it came from (a step, a round of checks,
a case letter); `cargo xtask layers` refuses those names and test files outside `tests/all/` (see
[guards](guards.md#tests-filed-and-named-by-what-they-check)). Never add a new `tests/*.rs` file: each one is its own
executable and links egui and wgpu again, which is where most of the build time goes.

Which crate a test belongs to:

| Test | Crate and folder |
| --- | --- |
| A rule: a `&Document` in, a result out | `ecad-electrical/tests/all/<feature>/`; of trying a circuit, `ecad-simulation/tests/all/` |
| A session, drawing or click test, or a command run through the engine | `ecad-engine/tests/all/<feature>/` |
| A screen, panel or dialog | `ecad-app/tests/all/<feature>/` |
| An agent's view of a command (MCP contract tests) | `ecad-mcp/tests/all/<feature>/`; the generic-command table and the shared helpers stay at `tests/all/` (`generic_commands_contracts.rs`, `mcp_contracts.rs`) |
| The file format | `ecad-file/tests/all/` (with the golden file in `tests/golden/`); files of released versions, `ecad-engine/tests/released/` |
| The xtask guards | unit tests in `tools/xtask/src/` |

- **Contract tests are table-driven**: a table of cases, one loop that checks them, in a module named
  `<area>_contracts`.
- **Test modules say what they test**, never which brief or role they came from.
- **Small projects** for engine tests come from `ecad_engine::dev::test_support::ProjectBuilder` (the
  `test-support` feature, on only for tests), which builds them with the same commands a person runs.
- **Files go in a folder of their own.** A test that writes files takes
  `tempfile::Builder::new().prefix("<name>-").tempdir()` (a helper returns the `TempDir` first: `let (_tmp, h) =
  demo(…)`). Keep it until the project is closed (declared before the app or harness, so it is dropped after it):
  it is then removed, also when the test fails. Never name a folder by process id: Windows reuses ids, and a
  folder an earlier run left behind (its project, its journal) breaks the next run that gets the same id.
- **Verify mode is on in tests.** Every crate turns on `ecad-model`'s `verify-invariants` through its
  dev-dependencies, so after every transaction the full invariant check runs and must agree with the scoped
  one. App builds, debug or release, take the fast path; `ECAD_VERIFY_INVARIANTS=1` turns it on at run time.
  A long test of thousands of commits calls `ecad_model::document::ledger::set_verify_every(50)` so only every
  50th commit is checked in full (the full check costs time in proportion to the project, so checking every
  commit makes such a test quadratic), and sets it back to 1 before its last checks. It holds for the test's
  own thread only; the scoped check still runs on every commit.
- **The kept Checks list can be held against one made afresh.** With `ECAD_HOLD_CHECKS=1` in the environment, the tests of
  `ecad-engine`, `ecad-mcp` and `ecad-app` compare the two after every commit, and a test fails with the rows that only one of
  them has. Run the first two so after a change to what a check reads, or to what an effect names for the list
  (`Scope::note`): `ECAD_HOLD_CHECKS=1 cargo nextest run -p ecad-engine -p ecad-mcp`. It is off by default, as it goes through
  the whole project after each commit: the two crates then take about half as long again, and
  `cables::slash::crossings_closer_than_the_tolerance_are_ordered_without_panicking` takes about nine minutes instead of seconds (give it a longer limit). It keeps views of its own
  beside the project's (`ecad-engine/src/dev/held_checks.rs`), so what a test counts of the project's stays as it is. A
  commit that `set_verify_every` leaves out is followed and not compared.
- **UI tests** run the app headless (`egui_kittest`). A test that writes screenshots writes them only when
  `$ECAD_TESTER_SHOTS` names a folder and a wgpu adapter exists.
  A check of a picture takes its colours from the sheet shown (`common::sheet_colour`, `common::drawn_colour`), never a
  value of its own.
  A test finds a control by its stable id with `crate::common::ById` (`query_by_id`, `get_by_id`,
  `query_all_by_id`; the filter is `common::by_id`), and by its words with kittest's label queries. The accessible
  name is words, never an id: `settings::no_ids_on_screen` checks the demo's screens for names that look like ids.

### A project of each released version

`crates/ecad-engine/tests/released/` has a folder for each release, named by its version: the demo project as that release wrote it and, as
text, what is in it: pages, devices, wires, cables and the BOM. `project::released` opens a copy of each, compares, changes it, closes it
and opens it again. It is in the slow set, so every full run has it.

- **When a release is tagged,** write the demo (`cargo xtask demo samples/demo.ecadproj --force`), then add it in the commit the tag goes on:
  `ECAD_ADD_RELEASED=0.6.0 cargo test -p ecad-engine --test all every_released -- --ignored`. About 350 kB for each.
- **A folder is never changed after its tag.** A difference is a fault of the program, or of the step that brings the file up to date
  (`ecad_file::update`). Only when a list is meant to say something else now, such as a BOM that counted wrong, is `demo.txt`
  corrected, by hand and with the reason in the commit.
- **Before the first change of the file** after a release, a second test takes the demo through a made-up earlier version.

## Property tests

Laws that must hold for any input are checked with `proptest` (a dev-dependency of `ecad-model` and `ecad-file`
only):

| Law | Where |
| --- | --- |
| An op then its inverse gives back the exact document; a whole run undone in reverse gives back its start | `ecad-model/tests/all/document/laws.rs` |
| The nets kept up to date by every op equal nets built fresh | the same |
| A project merged with itself is unchanged, whatever the common ancestor | the same |
| Reading never panics: arbitrary stored rows, changed records, any value put anywhere in a record, arbitrary chunk bodies | `ecad-file/tests/all/format/laws.rs` |
| The canonical form is idempotent (numbers read back as doubles) | the same |

The model's runs come from the random op generator in `document/incremental.rs` (`random_run`), which starts
from a document holding one of everything. Each law runs a few dozen cases in the fast set and repeats on many
more, longer cases as an `_at_length` test in the slow set. A failing case is saved under the crate's
`tests/proptest-regressions/` and replayed first on the next run; commit that file with the fix.

There is no `cargo fuzz` target: it needs a nightly toolchain and `cargo-fuzz`, and ECAD builds on the pinned
stable toolchain (`rust-toolchain.toml`).

## The fast set and the slow set

A test that takes more than about 2 s is marked `#[ignore = "slow: <why>"]`. Everyday runs (`cargo test`,
`cargo xtask test-changed`) skip it. The slow set runs only at the QA gate (`cargo xtask ci`, or CI's full
suite), or when the owner asks for it after large changes. Agents never run `--include-ignored`.

A test too slow at `opt-level = 0` is marked slow, not optimised: ECAD's own crates build unoptimised for dev and
test so a change recompiles quickly ([`build.md`](build.md#profiles)).

**Child-process helpers.** A test that needs a fresh process starts its own test binary as a child. The helper
it runs is named `child_*`, carries its own `#[ignore = "run as a child process"]` reason (or similar), and does
nothing unless the test that starts it set `ECAD_TEST_CHILD`. So an `--include-ignored` run is always safe: run
directly, a helper returns at once. A new helper follows the same pattern.

## Running only what changed

```sh
cargo xtask test-changed                    # fast tests of the crates changed since your last push
cargo xtask test-changed --dry-run          # only name the crates
cargo xtask test-changed -- cable_view      # arguments after -- go to the test executables (a filter)
cargo xtask test-changed --base origin/dev  # changes since another ref
cargo xtask test-changed --with-dependents  # also every crate that depends on them (what CI runs)
```

- The default base is the branch's upstream, so it tests what was not pushed yet; a branch never pushed is
  compared with `origin/dev`. Committed, staged, unstaged and untracked files all count.
- A changed file selects the innermost crate whose folder holds it. Markdown files and files in no crate (docs,
  CI) select nothing; `examples/` selects `ecad-mcp`, which embeds the demo's commands, and `docs/user/` and
  `docs/images/guides/` select `ecad-app`, which embeds the guides, and `library/iso/` selects `ecad-iso`, which makes a library file of the symbols. The workspace
  manifest and lock file, the repository root manifest, cargo configuration and the toolchain file select every
  crate.
- It runs `cargo test --all-features` for those crates, never the slow set.
- On Windows, when `ecad-xtask` is one of them, the running program is first renamed to `ecad-xtask.exe.<n>.aside`, since
  Windows replaces no program that runs. The next such run deletes it.

The everyday checks:

```sh
cargo fmt --all -- --check          # before each commit
cargo xtask test-changed            # before each commit
cargo clippy --workspace --all-targets --all-features -- -D warnings   # before each push (compiles every test)
```

The crates that depend on yours are not tested locally: CI runs their fast tests on the pull request. Never run
the whole workspace's tests by hand. Documentation-only changes need no cargo at all.

## What CI runs

**Pull requests into `dev` (the quick check, Linux):** `cargo fmt --all -- --check`, clippy with all targets and
features (so every test must still compile), then `cargo xtask test-changed --base origin/dev
--with-dependents`. A push to `dev` builds every test binary for the cache the pull requests restore, and runs
nothing.

**The QA gate** (pull requests into `main`, pushes to `main`, and by hand): the workspace on Linux and natively on Windows. CI runs what `cargo xtask ci` runs, split into parallel
jobs:

- `cargo xtask lint`: fmt, clippy with all features and with the default ones, `layers`, `licences`;
- every test with all features, the slow set included, through cargo-nextest in three shards: `ecad-bench`'s
  tests except its slow translation test, and the rest (with that test) split in two;
- the fast tests with default features, and the doctests (nextest does not run doctests);
- on Windows: clippy with both feature sets, every fast test with both, the doctests, and the slow tests except
  those that only compute in memory. Those are named in the `ci-windows` profile of `.config/nextest.toml`
  and run on Linux; a new slow test runs on Windows until it is added there;
- the large-tier load bench (`cargo xtask bench --tier large`), kept as an artifact.

The nextest profiles (`.config/nextest.toml`) report a test slower than 60 s, retry nothing (a flaky test
fails the gate), report every failure and write a JUnit file. Locally, `cargo test` and `cargo xtask
test-changed` are enough; nextest is optional.

`cargo xtask ci` runs the same locally: `lint`, then `cargo test --workspace --all-features --
--include-ignored`. The fault-injection tests run only with all features, never in normal builds.

`cargo xtask doc` builds the API docs (`cargo doc --workspace --no-deps --document-private-items`) with every
rustdoc warning an error, so a broken link or a doc naming an item that is gone fails it. Private items are
included because most items are `pub(crate)`; a public doc may link to one. It is not part of `lint`, `ci` or CI: run it by hand before a change
to docs or doc comments lands, and at the end gate, where it must report no warning.

## The load benchmark

`cargo xtask bench` builds synthetic projects, writes them as `.ecadproj` files and times opening, the first page,
an edit, saving, drawing edits, page switching, list rebuilds, a whole call of an agent, a wire drawn by hand, and
more per area. It is a release build, run on demand: never part of `cargo xtask ci`, `cargo test --workspace` or the
pull-request checks. The large tier runs at the QA gate.

```sh
cargo xtask bench                         # small, medium and the print project
cargo xtask bench --tier small            # a couple of minutes
cargo xtask bench --tier medium
cargo xtask bench --tier large --runs 1   # long; once, when a change is finished
cargo xtask bench --tier small --keep <folder>                     # keep the projects to open in the app
cargo xtask bench --tier small --compare target/bench/<earlier>.json
cargo xtask bench --tier medium --projects <folder> --compare target/bench/<earlier>.json   # the same files
```

| Tier | Pages | Devices | Wires | Cables |
| --- | ---: | ---: | ---: | ---: |
| small | 10 | 100 | 500 | 50 |
| medium | 100 | 1,000 | 5,000 | 500 |
| large | 500 | 5,000 | 25,000 | 2,500 |
| print | 25 | 250 | 1,250 | 125 |

- The same tier always gives the same project (a deterministic generator).
- Each figure is the median of 5 runs (`--runs N` to change). `--tier` takes a comma-separated list, or `all`.
- The table is printed and written as JSON under `target/bench/`, with the machine, OS, commit and build;
  an existing file is never overwritten. `--compare` prints the change per row against an earlier file.
- `--keep <folder>` keeps the generated projects so you can open them in the app; it refuses to replace a
  project open in another session.
- **Comparing two builds.** Each build's generator makes its own project, so two builds may measure different
  projects (a generator or format change). To compare like with like, write the projects once with
  `--keep <folder>`, then run each build with `--projects <folder>`: it measures copies of those files instead
  of generating (the given files are never opened). Each row records its project's workload (the SHA-256 and
  size of the file before anything opened it, and the pre-release check's rows), and `--compare` says per row
  whether both runs measured the same project file or what differs.
- It sets no pass or fail limits; it fails only if a project does not open cleanly. Results depend on the
  machine, so compare runs from the same machine.

### The speed gate

`cargo xtask bench-gate <machine>` times the medium and the large project and compares each step with the figures recorded
for that machine in [`../reference/benchmarks.md`](../reference/benchmarks.md), which says what is measured, how to run it
and what a higher figure needs. It names every step above the list and by how much. It is run on its own, never inside
another check, and needs a quiet machine: another build or test at the same time looks like a slower step.

**When to bench.** While building, bench on the **medium** project. Run the large tier once, at the end, and only
for the operations the change sets targets for. Print Book and release use the **print** project (25 pages),
never the 100- or 500-page tiers. A view that keeps an update map needs large-tier evidence that a full rebuild
costs more than about 5 ms per edit ([`architecture.md`](architecture.md#derived-views)). The report models keep none:
an edit does not touch them, and they are built afresh when somebody reads them.

**Whole calls.** The other rows time an edit. `calls` times what a command costs an agent, from the request to the answer of
the real `ecad-mcp` program (a session's first command, a wire, its undo, a move and a refused command), and `by_hand` the
longest frame of the window for a wire a person draws, with its parts: the edit, the kept views, the journal, the page, the
rest of its own frame, and the frame after it with the checks in it. `ecad-bench --part calls <file>` and `--part window
<file>` measure them alone on a project written with `ecad-bench --write large lean <file>`; `calls` runs the `ecad-mcp` beside
the program, so build that first (`cargo xtask bench` does).
`--part follow <file>` times what follows an edit apart from the edit itself: the checks and the loads, which the window waits
for after a value, a symbol or a PLC channel's text is given.

**Growth, without a clock.** `growth` in `ecad-bench`'s tests runs the same edits (a wire drawn, moved and undone,
a device moved, a command refused, a list of devices brought in) on two small generated projects, one four times the other, and counts what each edit
goes through (`ecad_electrical::views::Work`: the check rows read again, circuits rated, supplies walked, PLC slots read,
and pages drawn). It fails when an edit goes through more than the project grew, when a refused command goes through
anything, and when an edit works a report out. It counts what is read again, not every loop inside: a list searched in a
loop over itself is still for a review to find.

`cargo test -p ecad-bench` runs only the small tests of the generator's shape; `translate_differential`
(randomised edits on the small project) is in the slow set.

## Start-up timing

Set `ECAD_STARTUP_TIMING=1` before starting `ecad-desktop` to see where the time goes before the first frame:
see [`build.md`](build.md#start-up-timing).
