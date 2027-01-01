Historical record (2026-12-31). Not current; see [developer/architecture.md](../../../developer/architecture.md).

# Every crate's README says what the crate is and how it works

The owner wants each crate's README to say not only its structure but how the crate works together, so that a person or an agent can read it and understand what the crate is and what it is not.
**The pattern is `crates/ecad-electrical/README.md`:** read it first. Then do the same for every other member: crates (model, store, file, drawing-style, simulation, plc-link, opcua, twincat-ads, engine, canvas, widgets, app, merge-derive, text-macros), apps (desktop, mcp), tools (bench, inspector, xtask); and the plugin's README, if it is one of ours for readers of the code.
Sections, in this order: `## Purpose` (what it is, in words an engineer who doesn't program can follow), `## What it is not` (each line names who does that instead), `## How it works together` (the path of one or two real things through the crate, step by step: opening a file, drawing a wire, a click, a frame, a simulation step), `## Contents`, `## Must not depend on`, `## Key types`, `## How to test`. More sections where one is needed (twincat-ads has its unsafe one).

- **Read the code before you write.** Every claim is true of the code as it is: follow the path you describe, name real files and types, and check numbers. What is half done is said to be. If the code does not do what its docs say, tell me; don't mend code here.
- Say it once: the documents under `docs/developer` hold the long story, so link there. As long as it needs to be and no longer: a macro crate needs half a page, the app and the engine more. A table where things repeat.
- `crates/README.md` is the way in: how the crates stand on each other, one line each, true again.
- The check: `README_SECTIONS` in `tools/xtask/src/readme.rs` gets the two new sections, with its tests; `docs/developer/architecture.md` and HOW-WE-WORK say what a crate's README is for, in one line where they name it.
