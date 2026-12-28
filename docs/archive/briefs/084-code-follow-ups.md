Historical record (2026-12-25). Not current; see [developer/architecture.md](../../developer/architecture.md).

# Small code follow-ups

Status: Built; the row TOOL-5 of the [roadmap](../../roadmap.md)

- **Typed errors.** The library crates have no `Result<_, String>` (`cargo xtask layers` holds that at zero). The few functions that
  give a fixed sentence or no reason (`&'static str`, `()`) stay: each has one kind of failure or a caller that only shows the
  words, and none reads them to decide what to do. Programs and tools may return text.
- **The definition's content hash stays in ecad-file** (`definition_hash`, in `record.rs`). Moving it gives ecad-model two more
  dependencies, and ecad-electrical would still use ecad-file for its errors, its records and the hash of an asset.
- **The branch seed is passed in:** `create_branch` (ecad-file's `project/branches.rs`) takes it, and ecad-engine draws it.
- **A closed window's context goes with it:** the thread that listens for agents no longer holds it.
- **Pictures of a test run are taken one at a time** (`common::graphics` in ecad-app's tests): the system's graphics loader crashes
  when two tests open and close a device together.
- **A cable's second end in the tests** (`reference_end` in the engine's and the app's test helpers) is drawn with `addreference`.
  A second end on the same page, which the command refuses, is still made from ops (`apply_ops`, the `test-ops` feature), as
  are the other hostile and stale edits that tests commit on purpose.
