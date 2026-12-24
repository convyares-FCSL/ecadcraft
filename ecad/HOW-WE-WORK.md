# How we work

The working rules for the overseer, workers and every other agent session on ECAD. Each rule here was learned by
breaking it more than once. Every overseer prompt and lane brief links this page instead of restating it. When a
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
- **The record version moves once per release.** Pre-v1 there is no migration. A later format change in the same
  release regenerates the golden project and the pin row at that number, with no new table row.
- **The owner merges.** Agents never merge, auto-merge, delete branches or force-push. A PR goes to the owner only
  when its CI is green and it merges cleanly.
- **Releases are tagged on `dev`,** after the owner's trial of a stamped build of that commit. There is no pull request into
  `main` for a release. `main` is updated only when the owner says, with the full tests.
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
- **Checks for each item:** `cargo fmt --all -- --check`, `cargo xtask layers`, its own tests, and clippy for the crates it changed.
- **Checks once for the wave,** on the combined branch before it is pushed: `cargo fmt --all -- --check`, `cargo xtask layers`, `cargo xtask test-changed`
  (including `-p ecad-mcp` when commands change), and clippy with `-D warnings`. CI runs the dependents; the slow set
  and the full suite run only when the owner has `main` updated.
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
- **Confidential material** (reference drawings, the pack bench, `ecad/private/`) never goes in the repo. Use plain
  numbers and generic names only, and ask the owner when unsure.

## Windows and Git Bash

- **Stage by path.** Never use `git commit -a` or `git add -A`: other sessions share worktrees.
- **`MSYS_NO_PATHCONV=1`** for `git show rev:path` and for `wsl.exe`. Put scripts for `wsl.exe` in a file rather than
  quoting through it.
- **Python and jq aren't installed.** Use Node for JSON, and sed or awk for text.
- **The product version** lives only in `ecad/Cargo.toml`. On a bump, rewrite only the `ecad-*` entries in
  `Cargo.lock`, then check with `cargo tree --locked -p ecad-desktop --depth 0`.
