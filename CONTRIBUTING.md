# Contributing to ECADCraft

Thank you for helping. ECADCraft is a pre-alpha electrical CAD built on the CADCraft drawing engine, and contributions of every
size are welcome: a bug report with a small project file, a translation fix, a test, a feature. People who draw electrical
schematics for a living are especially welcome. Real-world pain points shape what gets built next.

This page covers how to find work, build and test, the house rules in plain words, and how review works. The detail lives in
the ECAD docs ([`ecad/docs/README.md`](ecad/docs/README.md) lists them all).

## Before you start

1. **Check what is already happening.** Look at the [open pull requests](https://github.com/convyares-FCSL/ecadcraft/pulls),
   the [issues](https://github.com/convyares-FCSL/ecadcraft/issues) and the "In progress" section of the
   [roadmap](ecad/docs/roadmap.md#in-progress). Several features are built in parallel on long-lived `feature/<name>`
   branches; a change in the same area may already be under way.
2. **Pick the right place to talk.**
   - **Questions** ("how do I…", "is this expected?"): [Discussions › Q&A](https://github.com/convyares-FCSL/ecadcraft/discussions/categories/q-a).
   - **Proposals** (a new feature, a change in how something works, a larger refactor): start a thread in
     [Discussions › Proposals](https://github.com/convyares-FCSL/ecadcraft/discussions/categories/proposals) first, so we can
     agree the shape before you write code. Designs that bend a recorded decision
     ([`ecad/docs/design/decisions.md`](ecad/docs/design/decisions.md)) need the maintainer's yes.
   - **Bugs**: open an [issue](https://github.com/convyares-FCSL/ecadcraft/issues/new/choose) with the bug template.
   - **Security problems**: never in public. Use [private vulnerability reporting](https://github.com/convyares-FCSL/ecadcraft/security/advisories/new);
     [`SECURITY.md`](SECURITY.md) says what counts and what to expect.
3. **Say you are on it.** Comment on the issue before you start, so two people don't build the same fix. If you stop, say so.

Good first contributions carry the `good first issue` label. Tests, docs, translations and small fixes are always useful.

## Build and try it

You need Rust through [rustup](https://rustup.rs) (the ECAD workspace pins its toolchain in `ecad/rust-toolchain.toml`, so
rustup installs the right one), a C compiler and linker, and git. ECAD is desktop-only and runs natively on **Windows and
Linux**.

```sh
git clone https://github.com/convyares-FCSL/ecadcraft.git
cd ecadcraft/ecad
cargo run --release -p ecad-desktop
```

`cargo xtask demo` writes a small demo project you can open. Machine setup, build folders and per-platform notes:
[Building ECAD](ecad/docs/developer/build.md). Using the app: the [quick start](ecad/docs/user/quick-start.md).

The repository holds two Cargo workspaces: ECAD in `ecad/` (build and test from there) and the upstream CADCraft engine at
the root, which ECAD uses by path.

## Test your change

Run these from `ecad/`. Debug info makes build folders very large, so turn it off:

```sh
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0   # PowerShell: $env:CARGO_PROFILE_DEV_DEBUG=0; $env:CARGO_PROFILE_TEST_DEBUG=0
cargo fmt --all -- --check
cargo xtask test-changed          # fast tests of the crates your branch changed
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo xtask layers                # the structure and house-rule guards
```

You don't need to run the whole workspace's tests: CI runs the fast tests of every crate your change touches and of every
crate that depends on them. Tests that take more than a couple of seconds are marked `#[ignore = "slow: …"]` and run only
before a release. The test layout (one integration test executable per crate, under `tests/all/`) is in
[Testing and benches](ecad/docs/developer/testing.md).

If your change touches files outside `ecad/` (the CADCraft engine), also build and clippy the root workspace, and list the file
in [`ecad/UPSTREAM-PATCHES.md`](ecad/UPSTREAM-PATCHES.md).

## House rules, in plain words

The full rules are in [`AGENTS.md`](AGENTS.md) (shared by every Craft repository) and [`ecad/CLAUDE.md`](ecad/CLAUDE.md)
(ECAD's own). They apply to people and AI agents alike. The ones that matter most:

- **Rust only** for anything a user runs. Developer tools under `ecad/dev/` are the one exception.
- **Never crash.** No `unwrap`, `expect`, `panic!` or `unsafe` outside tests; errors go through the crate's error type.
- **Respect the layers.** A crate uses only the layers above it, and only `ecad-engine` talks to the CADCraft engine
  ([Architecture](ecad/docs/developer/architecture.md)). `cargo xtask layers` checks this.
- **Use the glossary's words** ([`ecad/docs/reference/glossary.md`](ecad/docs/reference/glossary.md)) in code, commands and
  everything a person sees: a device's landing point is a *connection point*, one unit on a DIN rail is a *terminal block*.
- **Panels use the shared components** from `ecad_widgets` for values ([UI components](ecad/docs/developer/ui-components.md));
  no hand-rolled inputs.
- **Everything a panel can do, an agent can do.** Changes go through registered commands. A new or changed command comes with
  an MCP contract test.
- **Docs are part of done.** Update the user guide, README and code comments your change affects in the same pull request.
  Code comments say what the code does and why, never its history (no issue numbers, dates or "as decided by").
- **Tests guard behaviour.** A bug fix adds a test that fails without it. Never delete, weaken or skip a test to make a check
  pass.
- **One change per pull request.** Keep it focused; open an issue for other problems you notice.
- **No CI changes in a feature pull request.** Changes to `.github/workflows/` go in a pull request of their own.
- **Keep secrets and personal details out** of code, test files, logs and sample projects. Use made-up tags and names.

## Clean room and licences

- **Write it yourself.** Don't copy code, symbols, icons, templates, wording or data from another product, and don't read GPL,
  LGPL or AGPL source while working on ECAD. Learning how a commercial tool *behaves* is fine; copying how it is *made* is not.
  Name features in our own words, not with another company's product or feature names.
- **No customer or confidential material.** Never add real project drawings, client names, part lists or anything you don't
  have the right to publish, not even as a test fixture or in a screenshot.
- **Every asset has a provenance.** An image, font or fixture you add is your own work or openly licensed, and gets a row in
  [`ATTRIBUTION.md`](ATTRIBUTION.md) in the same pull request.
- **Dependencies** must be MIT, Apache-2.0, BSD or similarly permissive (the full list is the Craft licence standard). No GPL.
- **Your contribution's licence.** ECADCraft is dual-licensed under MIT and Apache-2.0. Unless you say otherwise, anything you
  submit is licensed the same way, as the Apache-2.0 licence's section 5 describes.

AI-assisted contributions are welcome under the same rules. You are responsible for what you submit: read it, test it, and
make sure it follows the clean-room rules above.

## Branches and pull requests

- `dev` is where work lands and where releases are tagged; `main` is updated from it now and then.
  **Open your pull request against `dev`.**
- Fork the repository, branch from `dev`, and keep your branch focused. Don't merge `dev` into it unless a reviewer asks or
  it no longer builds.
- Fill in the pull request template: what it does, what you ran (and what you didn't), and the issue or discussion it comes
  from.
- Don't commit build output, editor or agent tool folders (`.claude/`, `.cursor/`, `.vscode/`) or scratch files.

## How review works

1. **CI.** For contributors from outside, a maintainer approves each CI run first; that's a GitHub safety setting, not a
   judgement on your change. Pull requests into `dev` run the quick check: format, clippy with every target, and the fast
   tests of the crates you changed and of the crates that depend on them.
2. **Review.** The maintainer reads the change for correctness, the house rules, and fit with the design. Expect questions;
   a review comment is a conversation, not an order. We aim to answer within a few days. ECADCraft is a spare-time project,
   so it may take longer.
3. **Merge.** Only the maintainer merges. Green CI is required but isn't approval on its own. A release is
   tagged on `dev` after the maintainer's hands-on trial. `main` is updated only when the maintainer decides, with the full test
   suite and benchmarks.

