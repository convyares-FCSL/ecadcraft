# How we work

The working rules for the overseer, workers and every other agent session on ECAD. Each rule here was learned by
breaking it more than once. Every overseer prompt and lane brief links this page instead of restating it, and `AGENTS.md` and `CLAUDE.md` point here.
Where two rules here differ, the one nearer the top wins. When a
rule changes, change it here, in the same commit as the change of practice.

## Release shape

- **The [roadmap](docs/roadmap.md) is the one list of work.** A lane's brief names its items by number. The change that builds
  an item marks its row `W` (in the wave), the wave's pull request into `dev` turns each `W` into `✓`, and what a lane puts off or finds missing is added there in the same pull request, not left in a note. The
  overseer checks this before accepting a lane.
- **Lanes start in steps: at most three at once on the PC, five on the Thor and then up to ten** while memory
  and build times hold. Each lane has its own worktree and one fixed build folder. On the PC
  a lane is a linked session (desktop app); on the Thor it is a `worker` subagent that the overseer starts.
- **The lane stays, its context is cleared.** A lane keeps one worktree, one branch and one build folder from its first item to its
  last, so nothing is downloaded or built from scratch again. Its worker gets one roadmap item at a time: it builds it, tests it,
  commits it, reports and stops. Its context is then cleared (on the PC the same session, on the Thor a new subagent in the same
  worktree), and it starts the next item from the lane rules and a few lines on what the last one learned. An item too big for one
  go is cut into parts that each work on their own.
- **A rolling wave, not a PR per lane.** Each lane has its own local branch. The overseer checks each finished item and merges it at
  once into one local branch, `release/<wave>`, so clashes show early, and brings the lane up to it. When several items are in,
  that branch gets the full checks once and goes up as **one PR** into `dev`, listing its items by lane and number. A PR per lane
  runs the same tests again for each one, which is what slowed us down.
- **The record version moves once per release.** A file of an older released version is brought up to date, step by
  step, after a copy of it is kept; one of a newer version is refused ([how](crates/ecad-file/src/update.rs)). A later format
  change in the same release regenerates the golden project and the pin at that number.
- **The owner merges.** Agents never merge, auto-merge, delete branches or force-push. A PR goes to the owner only
  when its CI is green and it merges cleanly.
- **Releases are tagged on `dev`,** with the owner's yes, once the full suite has passed and a stamped build of that commit has been
  checked in its windows. The owner's full trial follows the tag, and what it finds is reviewed for the next release. There is no pull request into
  `main` for a release. `main` is updated only when the owner says, with the full tests.
- **Before each release, the full run's warnings on GitHub are read,** and an action that is out of date moves to its current version, pinned
  to its commit.
- **Only wrong wiring, a wrong BOM or lost work holds a tag.** Anything else goes on the roadmap. The last fixes get the quick
  check and the tests for the code they touch; agent and page tests that use the API run alongside or after.
- **Always name a brief item together with its PR**, for example "B3 (PR #157)". The two numbers differ.

## Builds, disk and memory

- **Every cargo command** sets `CARGO_TARGET_DIR=<the lane's build folder>`. The rest depends on the machine:
  - **Windows PC,** short of disk: also `CARGO_BUILD_JOBS=4 CARGO_INCREMENTAL=0 RUSTC_WRAPPER=sccache
    CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0`.
  - **Thor,** with disk to spare: nothing more. `~/dev/.cargo/config.toml` holds four jobs, no debug data and the faster
    linker (`lld`). Incremental stays on and there is no `sccache`; don't set either. Start a lane with
    `~/dev/ecad-tools/start-lane <lane>`, which copies a built folder, and run `~/dev/ecad-tools/refresh-base` after a
    merge into `dev`.
  - **Why they differ:** measured on the Thor (2026-12-23), rebuilding all tests after a small change takes 34 s this way
    and 158 s with the PC's settings; a new lane is built in 2 minutes from a copy, and in nearly 5 with `sccache`,
    both at 12 jobs. So add `-j 12` to a lane's first build while nothing else is building; at four jobs it takes 5
    minutes. A lane's folder starts at about 12 GB instead of 6, and grows.
- **One build folder per lane.** Delete it when the lane's PR merges. Never make a second one.
- **Disk:** a folder can reach 10–77 GB. While lanes run, check free space at each overseer turn. Before deleting a
  build folder, check that no cargo, rustc or ECAD process is using it and nothing was written there in the last 15
  minutes.
- **RAM (the PC, 32 GB):** four or five cargo runs at four jobs each is the ceiling, and three while the owner is working in
  other apps. The Thor has 122 GB and 14 cores: three lanes at four jobs each, or up to seven at two; beyond that, lanes take
  turns to build.

## Lean working

- **Build exactly the item,** at the simplest level that works for an engineer. Ideas beyond it go on the PR's Later
  list.
- **No subagents or helper agents** inside a lane. Run one build at a time.
- **Long output** (tests, benches, clippy) goes to a log file ending in a marker line such as `TEST EXIT n`. Read only
  the summary and the failures.
- **Wait for a run in the foreground,** with a timeout. A turn that ends mid-run stalls.
- **Messages:** a worker messages the overseer only at a STOP, when blocked, or when the item is done, in one short
  message.
- **The same worker fixes what is found in its own item;** then its context is cleared for the next. A worker near its context limit
  writes a short state note (done, commits, which tests passed at which commit, what's left), and carries on from that
  note, context cleared, without re-testing.
- **Read only what the item needs:** search for it, don't read whole guides or files. A full context is slow and costly on every turn.
- **Don't build workarounds** for code that is about to change. Fold the fix into the change.

## Tests and checks

- **Demo first:** every fault starts with a headless test that opens the project `ecad-demo` writes, follows the
  reported steps, and fails before the fix. Tests on a worker's own fixtures have passed while hand checks failed.
- **Checks for each item:** `cargo fmt --all -- --check`, `cargo xtask layers`, its own tests, and clippy for the crates it changed. `cargo xtask licences` too when
  `Cargo.lock` or `ATTRIBUTION.md` changed.
- **Checks once for the wave,** on the combined branch before it is pushed: `cargo fmt --all -- --check`, `cargo xtask layers`, `cargo xtask licences`,
  `cargo xtask test-changed`
  (including `-p ecad-mcp` when commands change), and clippy with `-D warnings`. CI runs the dependents. The slow set
  and the full suite run when the owner calls for them, as long as the roadmap is built in waves; the pull request says they were not run.
  Once that is done, they run for each release (every x.y.z).
- **`cargo xtask layers` refuses dates, brief numbers and history** in current docs and source comments. Run it before
  pushing a docs change.
- **Tests assert relations** (inside, one device, the same as the wire list), not coordinates or counts the demo
  happens to have.
- **A failure that also happens on `dev`** is not the lane's to fix. Link the `dev` run.
- **Benches:** the medium tier while building; the large tier once at the end, for the targeted operations only; print
  benches at 25 pages or fewer.

## Hand tests for the owner

- **Builds the owner tries** come only from the clean, detached release checkout at the exact commit, never from a lane
  worktree. Write the `BUILD.txt` stamp (commit and time) only when the build succeeds. The launcher refuses to start
  without it.
- **Before a hand check,** run the demo-based headless tests from that same checkout.
- **Hand checks are for what needs eyes:** layout, cut-off text, focus, look. Logic, data, files and drawn text are
  reachable headless.
- **Window checks:** computer use works only in Claude chat. Prepare the build, a project copy and a launcher, and give
  the owner one paste-ready chat prompt with steps, a screenshot per step and a pass/fail table.
- **"Does X work?"** about something the owner hasn't tried: give the run steps, not a full check.

## The overseer

- **Judge as an electrical engineer first, a software architect second.** Look at how the printed book is used:
  page numbers, cross-references, revisions, contents, legibility on paper.
- **Answer a lane's proposal yes or no.** Add a requirement only when the item can't work without it.
- **Format changes and new ops are the overseer's call,** with one line to the owner. The inspector's Raw and Readable
  views keep working, with a test.
- **Questions to the owner:** one continuous numbering; background, what exists, and options with their costs before
  the recommendation. One review at a time. UI questions five at a time, each with a crop.
- **A lane's report is a claim.** Check the code and git before saying it's done, and report only what ran.

## Domain rules that keep coming back

- **Terminals have clamps, not sides.** A terminal level's connection points are named clamps in its symbol. A plan
  lists each conductor under the clamp it lands on. No inside/outside, panel/field, location or cable-based guess.
- **Sizes are judged on printed A3/A4**, measured on reference drawings, not on screen.
- **Data, not inference:** say what things are in types. Never infer a kind from text or punctuation.
- **No old names before v1:** no aliases or legacy names in code, tests or docs.
- **Confidential material** (reference drawings, the pack bench, `private/`) never goes in the repo. Use plain
  numbers and generic names only, and ask the owner when unsure.

## Windows and Git Bash

- **Stage by path.** Never use `git commit -a` or `git add -A`: other sessions share worktrees.
- **`MSYS_NO_PATHCONV=1`** for `git show rev:path` and for `wsl.exe`. Put scripts for `wsl.exe` in a file rather than
  quoting through it.
- **Python and jq aren't installed.** Use Node for JSON, and sed or awk for text.
- **The product version** lives only in `Cargo.toml`. On a bump, rewrite only the `ecad-*` entries in
  `Cargo.lock`, then check with `cargo tree --locked -p ecad-desktop --depth 0`.

## What to read

- **Reading.** `docs/developer/architecture.md` holds the fixed principles, the crates and layers and the
  document model; read it once. In `docs/design/decisions.md` (the binding decisions, by topic) read the
  topics for your area rather than the whole log. Libraries, checkpoints and migration rewriting must not be
  implemented before they are approved. Postponed work is the "Deferred" section of `docs/roadmap.md`; do not
  start it without the owner's approval. `docs/README.md` lists every current doc.
- **Words (owner decision, 2026-11-08):** `docs/reference/glossary.md` defines the words used in everything a
  person sees. A device's landing point for a conductor is a **connection point** (`-K01:A1`);
  one unit on the DIN rail is a **terminal block** (`-X01:1`), a tagged run of them a **terminal
  strip**. Code, ops, file keys and command names use the same words (`ConnectionPoint`,
  `AddConnectionPoint`, `addconnectionpoint`, `TerminalBlock`, `JumperBar`); "terminal" alone never
  appears in code.
- **Structure decisions (binding):** read `docs/design/decisions.md` before changing names, crates, layers or the
  source layout; the target tree is `docs/design/layout.md`. A change that would bend a decision goes to the owner
  first.

## Documents and guides

- **Docs are part of done (owner, 2026-11-22):** every commit updates the README, crate and module docs and
  comments it touches so they describe the code as it now is, in domain words. Same commit, no "docs later".
  Comments in `src/` and in built-in data (`library/`, `defaults/*.toml`) carry no history (brief, design, lane, finding or
  question numbers, section marks, rulings, dates); history lives in git and `docs/archive/`, and only READMEs link to
  `docs/`. `cargo xtask layers` enforces it.
- **The user guides** (`docs/user/`, one per feature, starting with `docs/user/quick-start.md`) describe
  the app as it is now. Update a feature's guide in the same commit as any change that affects its
  steps, examples, expected results or limitations. Other READMEs link to the guides rather than repeat
  them. A test that follows a guide cites its file and heading, never a section number: the headless
  tests `the_quick_start_runs_headless` and `the_quick_start_debugger_example_runs_headless` follow
  `docs/user/quick-start.md` and "Make a device from a drawing, typed" in `docs/user/scripts.md`.

## Branches and releases

- **Branches and testing (owner decision, 2026-11-08).** ECAD is still being shaped, not at a
  production baseline, so development is fast and tests are deliberate; the full suite runs only at
  the QA gate.
  - `dev` is integration: features land there when they work, and releases are tagged on it. `main` is
    updated only when the owner says.
    `feature/<name>` is long-lived and holds one whole feature (cables, components, project
    manager…).
  - A brief is a step inside a feature: it lands as commits on that feature's branch, not as a PR
    of its own. A feature reaches `dev` by **one PR** when it works; the owner may take it in more
    than one PR if it grows large.
  - **Roadmap items run as a rolling wave** ("Release shape" above): a lane keeps its
    worktree and build, and its context is cleared after each item. Items are merged locally into one
    branch, checked once, and go up as one PR.
  - **Release:** the text is read once more, the full suite runs, a stamped build of `dev` is checked in its windows, and that
    commit is tagged with the owner's yes. No PR into `main`. The owner's full trial follows. Only
    wrong wiring, a wrong BOM or lost work holds a tag; anything else goes on the roadmap.
  - **QA gate:** the PR from `dev` into `main`, occasional and only when the owner says. It runs the full
    suite (CI's full jobs, screenshots, `cargo xtask bench`). Only the owner merges it. Before it, the
    overseer opens one **tidy-up** PR into `dev`: finished briefs and their design specs move to
    `docs/archive/` (see "Where docs go"), and `docs/README.md` is checked against the docs.
    Behaviour stays the same.
  - Never merge your own PR: green CI is not approval.
  - **Where parallel work adds things.** Briefs built at the same time on their feature branches
    keep out of each other's way:
    - **User guides:** each feature has its own guide in `docs/user/`; a new feature adds its own
      guide and one line in `docs/README.md`.
    - **Tests:** tests live in `tests/all/` of each crate they test, one module per file. In a
      crate built by feature they go in `tests/all/<feature>/` (the feature folder of the code they
      cover); `ecad-mcp`'s contract tests are by area, `tests/all/<area>_contracts.rs`. Still one
      test executable per crate.
    - **Commands:** a generic command is one `Entry` line in the `GENERIC` list of
      `ecad-engine/src/commands/mod.rs`; a module of session commands adds its `specs` to
      `commands::specs` and its `TYPED` to `typed_commands`. Its `mod` line in `lib.rs` stays where
      rustfmt sorts it. A command's parameters text (MCP's `list_commands`, the control channel's
      `engine.commands`) is made from its
      params struct (`commands::help_of`): the struct's doc comment is the summary and its notes
      (alternative forms, units, refusals), each field's doc comment that field's help, and a closed
      set of words is an enum, so its words are listed. Never write the text by hand.
    - **Tokens:** new `ecad.*` canvas tokens go in their section of `docs/reference/tokens.md`.
      The checked shell tables at its top (and their constants) are edited together: the doc-sync
      tests read that file.
    - Merge `dev` into the feature branch locally.

## Checks, step by step

- **Checks are scoped to the change (owner decisions, 2026-11-02 and 2026-11-08).** This is Rust:
  what builds and passes clippy mostly works, so time goes on targeted tests, not repeated full runs.
  - **Worker (owner, 2026-11-12).** Before each commit: `cargo fmt --all -- --check` and the
    tests of the crates it touched since its last push, `cargo xtask test-changed` (its default
    base is the branch's upstream, so it tests what was not pushed yet; `--dry-run` names the
    crates; arguments after `--` go to the test executables, e.g. `-- cable_view` to filter). The
    crates that depend on them are not tested locally: CI runs their fast tests on the pull
    request into `dev` (`--with-dependents`). Before each
    **push** (not each commit): `cargo clippy --workspace --all-targets --all-features -- -D
    warnings`, which compiles every target, tests included. Never the whole workspace's tests.
    Documentation-only commits need no cargo at all.
  - **Test layout.** Each crate has one integration test executable,
    `tests/all/main.rs`, whose modules are the former `tests/<name>.rs` files (shared helpers in
    `tests/all/common`), so tests are named `<name>::<test>` and `cargo test -p <crate> <name>`
    runs one file. A new test file is a new module there (under `tests/all/<feature>/`), never a
    new `tests/*.rs`, which would
    link egui and wgpu once more. ECAD's own crates build at `opt-level = 0` for dev and test, dependencies at 2.
  - **Slow set.** A test that takes more than about 2 s is marked `#[ignore = "slow: <why>"]`.
    Everyday runs (`cargo test`, `cargo xtask test-changed`) skip it. **Workers and testers never
    run `--include-ignored`** (owner, 2026-11-12): the slow set runs when the owner calls for
    it, and at the dev→main QA gate (`cargo xtask ci`). Child-process
    helpers are named `child_*`, keep their own `#[ignore = "run by … in a child process"]`
    reasons, and do nothing unless the test that starts them set `ECAD_TEST_CHILD`, so an
    `--include-ignored` run is always safe. A new one follows the same pattern.
  - **Tester:** only where a mistake is expensive: a `.ecadproj` format or op change, movement and
    `translate/`, the store and locking, or anything the owner asks for. It runs its own
    acceptance tests and the fast tests of the crates the change touched: no slow set, and no
    whole-workspace run, also when shared crates changed. A re-test runs only what failed.
  - **Reviewer:** once per feature, on the PR into `dev`, and on any brief the tester would cover.
    Reads; runs cargo only to confirm a specific finding.
  - **CI:** pull requests into `dev` run the quick check on Linux: fmt, clippy with all targets
    (so every test must still compile), and the fast tests of the crates the pull request changed
    and of every crate that depends on them (`cargo xtask test-changed --base origin/dev
    --with-dependents`; owner, 2026-11-12). The full suite (what `cargo xtask ci` runs, with the
    slow set, on Linux and Windows) runs on pull requests into `main`, on
    pushes to `main` and by hand (`workflow_dispatch`), with the large bench; CI splits it into
    `cargo xtask lint` and sharded cargo-nextest jobs (`.config/nextest.toml`), and Windows leaves
    out the in-memory slow tests named there.

## Build folders and commands

- **Builds (owner decisions, 2026-12-12 and 2026-12-23; "Builds, disk and memory" above):** each lane builds into
  **one fixed folder of its own**, `CARGO_TARGET_DIR=<features folder>/_tmp/target-<lane>`, so builds running at the
  same time never mix, and deletes it when its PR merges. Never make a second build folder.
  The other settings differ by machine. On the PC every cargo command also sets `CARGO_BUILD_JOBS=4 CARGO_INCREMENTAL=0
  RUSTC_WRAPPER=sccache CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0`: the incremental cache and debug info are
  what filled its disk. On the Thor `~/dev/.cargo/config.toml` holds them, with incremental on and no `sccache`, and a
  lane starts from a copy of a built folder. Release builds for the owner's hand tests come only from the clean release checkout.
  **Cleaning (owner, 2026-11-12):** `cargo xtask clean-builds --root <features folder>` deletes
  `target` in every feature folder and in `_tmp`, skipping any folder a cargo or
  rustc is using, removes worktrees whose branch is merged into `origin/dev` (never one with
  uncommitted changes), and prints the space freed; `--dry-run` only says what it would do. Task
  Scheduler runs it daily at 03:00 on the owner's machine, so a build folder may be gone in the
  morning: the next build makes it again.
- **Folders (owner decision, 2026-11-08).** Nothing new goes directly in the parent folder of the checkouts:
  - `ecadcraft` is the main checkout, on `dev`. The overseer works here.
  - `ecad-features/<feature>` (the features folder) is the one worktree of a feature branch
    (`feature/<feature>`). It is removed when the feature is merged into `dev`.
  - `ecad-features/_tmp/<agent>-<what>` is for anything temporary: a tester's worktree, a
    kept benchmark project, a private build folder, logs. Whoever makes it deletes it when done;
    anything left in `_tmp` may be deleted at any time.
  - The owner's projects folder (`ecad-projects`) stays.

```sh
# worker (from its feature folder)
export CARGO_TARGET_DIR=<features folder>/_tmp/target-<lane>
# on the PC only; the Thor's own configuration sets the rest
export CARGO_BUILD_JOBS=4 CARGO_INCREMENTAL=0 RUSTC_WRAPPER=sccache
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
cargo fmt --all -- --check        # before each commit
cargo xtask test-changed          # before each commit: fast tests of the crates not pushed yet
cargo clippy --workspace --all-targets --all-features -- -D warnings   # before each push
```

## Rules for the code

- The debugger is read-only: it reaches a project only through `ProjectHandle` reads under
  `try_lock`, copies what it shows and releases the lock before drawing, and runs replay, projection
  and file checks only on request, on copies. Keep it that way.
- **Layers (`docs/developer/architecture.md`; the table is `tools/xtask/src/layers.rs`).** **Core** (what a project is and
  means), in this order: `ecad-model` (definitions), `ecad-store`, `ecad-file`, `ecad-electrical`
  (what things mean electrically), `ecad-simulation` (what a circuit does when it is tried), `ecad-plc-link` (how a PLC is talked to by name), `ecad-drawing-style` (how they look). **Canvas** (the drawing canvas, with no knowledge of projects): `ecad-canvas`. **Engine** (the link between project and drawing): `ecad-engine`. **UI kit**: `ecad-widgets`
  (with its `tokens` module). **App**: `ecad-app`. **Programs** (one `main` each): `ecad-desktop` and
  `ecad-mcp` (headless use goes through `ecad-mcp`). **System** (the way to a program of another maker, used by `ecad-desktop` alone): `twincat-ads`. **Dev** (never shipped): `ecad-bench`, `ecad-inspector` and `xtask` under `tools/`.
  A crate uses only layers above it; `cargo xtask layers` enforces the table.
- `ecad-canvas` uses no other crate of ours, and Core does not use it. A new name goes on the list in its `lib.rs` on
  purpose, in review. Its window part
  (`ecad_canvas::view`) is for `ecad-app` and `ecad-desktop` only.
- **ECAD is desktop-only (owner ruling, 2026-11-15):** no web or wasm product, so no ECAD crate
  has to build for wasm and there is no `cargo xtask wasm`.
- **Derived views scale with what changed (owner decision, 2026-11-08; revised 2026-11-21).** Until
  release, a view, list or index gets an **update map** only where the large-tier bench shows a full
  rebuild is noticeable: over about **5 ms per edit on the large project** (the Devices list at
  24–42 ms on 8 Nov is the example that justifies one). Otherwise it rebuilds from scratch after a
  commit, and no incremental code is kept for it. Incremental code comes back where it earns its
  keep; a solid foundation comes first. Only the page on screen redraws; other open pages are marked
  stale and redraw when brought to the front. The loading rule is unchanged: a project opens on
  demand, and opening does not grow with history. `cargo xtask bench` (large tier) is the evidence
  for each kept update map.
- **Benches (owner, 2026-11-12).** While building, bench on the **medium** project. Run the large
  tier once, at the end of the brief, and only for the operations the brief sets targets for. The
  full `cargo xtask bench` runs at the QA gate. Print and PDF benches (Print Book, release builds)
  use a project of **at most 25 pages**, never the 100- or 500-page tiers.
  **Update maps (owner, 2026-11-21).** Where a view keeps one (rule above), the map says which
  effects change what it shows, what it does for each, and that every other effect does nothing.
  No refresh buttons: views stay live.
- Before writing or copying anything reusable, look in `craft-libs` first. Its crates are held to one commit; moving it is a
  change of its own. Code copied from another project keeps its notice, and gets a row in `ATTRIBUTION.md`.
- **Licences of dependencies.** `cargo xtask licences` checks every package against `licenses/allowed.json`. A licence not on it is an
  exception for one package, with its reason, and says `waiting` until the owner says yes. GPL, LGPL and AGPL are never accepted.
  **One thing that is no package (owner decision):** every AppImage starts with the AppImage project's loader, type2-runtime, which holds
  libfuse (LGPL-2.1). It is a separate program in front of ours, so it may be given out, unmodified, with the texts in
  `licenses/appimage-runtime-20251108/`. This covers that loader alone: nothing of ours may hold or link libfuse.
- Rust only for product code. **Exception (owner decisions, 2026-10-12 and 2026-11-12):** developer
  tools under `tools/` may be written in HTML, CSS and JavaScript (for example the read-only
  inspector page, `tools/ecad-inspector/page/index.html`). They ship with no product, run no server by default, never
  mutate a project, and escape every value they display. Anything an end user runs stays Rust.
- Never-crash rules apply: no `unwrap`/`expect`/`panic!` in non-test code, no `unsafe`, errors
  through each crate's error type. **One exception for `unsafe`:** `crates/twincat-ads/src/dll.rs`, which calls the library TwinCAT installs,
  as a TwinCAT on the same PC can't be reached by safe TCP. Its crate has lints of its own that deny `unsafe` in every other module, and
  `cargo xtask layers` refuses it in every other file.
- **Visibility:** `pub(crate)` is the default for items and modules; `pub` only where another crate (its
  integration tests and doc examples included) uses it. `unreachable_pub`, `private_interfaces` and
  `private_bounds` are denied in `[workspace.lints.rust]`.
- Style: `rustfmt` at 150 columns (`rustfmt.toml`); crate `//!` docs say what the crate excludes; public items
  document `# Semantics`, `# Errors`, `# Example` where useful; contract tests are table-driven in
  `tests/all/<area>_contracts.rs`.
- **Components (owner, 2026-11-15).** Panels and dialogs use only `ecad_widgets` components for values
  (`docs/developer/ui-components.md`): `control::TextEntry` (text, or a number with its unit),
  `control::Select`, `prim::Segmented`, `control::Toggle`, `control::ValueBox` (a value with its
  hint), `control::read_text` / `prim::read_value` (read from the drawing), `control::link`,
  `panel::status_pill`, `panel::section_header`, `prim::Button`. No hand-rolled `egui` labels or
  inputs for values. Anything the person can change looks editable at a glance; a read value never
  looks like an input. `cargo xtask layers` fails on any raw `egui::TextEdit` or `ComboBox` in an
  ECAD UI crate, in every file (no list, no counts). A
  missing component is added to `ecad_widgets` and its gallery (`showcase::components`), not drawn in the
  panel.
- Versions: product version in `Cargo.toml` (`dev` carries the next release with `-dev`; the last PR before
  the tag drops the suffix), release tags `ecad-v…`, format
  versions independent of the product version.

## Where docs go

`docs/README.md` lists every current doc. Current docs describe the product as it is now, in the glossary's
words, with no brief, design, lane, finding or section numbers and no history (`cargo xtask layers` checks
`docs/` outside `archive/` and `briefs/`).

| What | Where |
| --- | --- |
| How a person uses a feature | `docs/user/<feature>.md`; the first steps in `docs/user/quick-start.md` |
| How the code is built, tested and extended | `docs/developer/` (architecture, commands, features, components, testing, build, guards, debugger) |
| What an agent or script needs | `docs/agents/` (MCP, the control channel, the command reference) |
| Look-up tables: words, tokens, the file format | `docs/reference/` |
| What a crate is, what it is not and how it works together, for a person or an agent who has not read its code | The crate's `README.md`; the way in is `crates/README.md` |
| Why it is so: binding decisions and the reasoning still true | `docs/design/decisions.md` (by topic), `docs/design/layout.md`, `docs/design/<topic>.md` |
| What is planned or put off | `docs/roadmap.md` (its "Deferred" section) |
| An open brief and its design spec | `docs/briefs/<NNN>-<name>.md` and `<NNN>-<name>-design.md`, until the work is done; it gets the next free number when it is first written ([list](docs/briefs/README.md)) |
| History: finished briefs, design specs, quick starts, discussions, reviews, plans | `docs/archive/<sub-folder>/`, as written |

When a brief is done, its still-true facts go into the current docs above in the same commit as the code; then
the brief and its design spec move to `docs/archive/briefs/` and `docs/archive/designs/`, a release brief to `docs/archive/plans/` (keeping their number,
with a clear name), each with a first line "Historical record (date). Not current; see <current doc>.", and get a
row in `docs/archive/README.md` saying where their facts went ("facts now in …") or "history only". Archived
files are otherwise never edited. A brief still in `docs/briefs/` whose `Status:` line says
it is finished (done, delivered, finished, merged) fails `cargo xtask layers`.

## Where we work

- ECAD is worked on from two machines, the Windows PC and the Thor (Linux, Arm), each with its own clone. One machine
  works on a branch at a time, and pushes it before the other picks it up. GitHub is the only way code moves between
  them.
- Claude Code runs from the machine's main checkout (`ecadcraft`), branch `dev`. `AGENTS.md` holds the few rules for
  every agent and points here.
- ECAD must build, test and run natively on **Windows and Linux**. Linux is checked by CI (x86-64)
  and on the Thor (Arm), Windows by CI and on the PC. `core.autocrlf` is `false`; files are LF.
- `private/` holds the owner's local chat history and handover notes. It is git-ignored. Read it for
  context; never copy its contents into committed files, and never commit anything from it.

## The overseer and the sub-agents

The main Claude Code session is the **overseer**. It plans and coordinates; it does not write
production code itself. Sub-agents are defined in `.claude/agents/`:

| Agent | Does | Never |
| --- | --- | --- |
| `designer` | UI and interaction spec for briefs with a user-facing part, in `docs/briefs/` | Write Rust |
| `worker` | Implements one brief on the feature's branch | Merge, push to `dev`/`main`, judge its own work done |
| `tester` | Tests the branch against the brief in its own worktree; headless UI tests and screenshots | Change production code |
| `reviewer` | Read-only review of the diff | Edit anything |

Loop for each brief in `docs/briefs/` (owner decisions, 2026-11-08 and 2026-11-12):
1. **Designer**, if the brief has UI.
2. **Worker**, with the brief (and design spec), on the feature's branch. It commits, runs its own
   scoped checks (above) and pushes; pushing a feature branch needs no further approval.
3. **Tester**, only for a brief in the tester's list above (with only the brief, the design spec
   and the branch name, in a separate worktree; never the worker's report).
4. **Draft PR:** the overseer opens a draft PR from `feature/<name>` into `dev` and runs
   `reviewer` on it.
5. **Owner:** tries it (click-only steps in the quick start), marks the PR ready and merges.
   Agents **never merge**.

**Fix rounds (one rule for tester and reviewer findings):** the worker gets one round per set of
findings, and the re-test or re-review covers only what failed. After three failed rounds, stop and
report to the owner.

A release is a stamped build of `dev`, checked, then the tag, then the owner's trial. The QA gate is separate and
runs only when the owner asks: the tidy-up PR into `dev` (see "Branches and testing"), then a PR from
`dev` into `main` with the full suite, screenshots and the full bench.

**Agent access is built in.** Generic
commands (the engine's `GENERIC` list, each with its `Access`) are covered by one table,
`apps/ecad-mcp/tests/all/generic_commands_contracts.rs`: each command that may edit has a row
of parameters that change a small project; with writes off they are refused in the gate's words
and record nothing, with writes on they record exactly one transaction by
`Author::Agent(<client name>)`. A new generic command fails `every_generic_edit_command_has_a_row`
until its row is added. Every brief that adds or changes a session command, or a generic command's
own edge (a form that only reads, a refusal in its own words), includes in its acceptance criteria
an MCP contract test: it drives the command through `ecad-mcp`'s `execute` tool (as
`apps/ecad-mcp/tests/all/mcp_contracts.rs` does) and checks the transaction it records, its
author, and that the command is refused with writes off. The worker writes it with the command; the
tester covers it like any other criterion. A brief without one is not ready for approval.

Gates where the overseer stops and asks the owner: starting any brief not marked `Approved`; any
change to the root documents or `.github/` that the brief does not approve; any change to a fixed principle
(`docs/developer/architecture.md`) or a recorded decision; pushing to `dev` or `main`; anything the tester lists as "needs
owner check" on native Windows. Marking a PR ready is the owner's own step.

The architect (the owner) writes and approves briefs. The overseer
may draft briefs, marked `Status: Draft`, but does not start them.
