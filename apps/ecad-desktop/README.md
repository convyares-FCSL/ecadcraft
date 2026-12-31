# ecad-desktop

Layer: Programs

## Purpose
The ECAD desktop program. It reads the command line, sizes and places the window, times start-up,
and runs `ecad_app::App` in an `eframe` window on the craft-ui runtime (`ecad_app::shell::runtime` installs it once;
its input and pass hooks run each frame). What a person sees and clicks inside the window is `ecad-app`.

## What it is not
- **Not what is in the window.** Panels, lists, keys and what a button does are `ecad-app`'s.
- **Not the way an agent works without a window.** That is `ecad-mcp`. With `--control`, an agent can work in this one.
- **Not the PLC session.** It hands the app a way to a TwinCAT and, where it is built in, to an OPC UA server. What goes over it is the engine's.

## How it works together
**It starts.** `main.rs` reads the command line, hands the app what only a program has (the folder for projects, the login name, the clock, the file
manager), puts the commands in the canvas' registry and opens the window. In it `App::start` makes the app; then the last layout of the panels, the
file pickers and the ways to a PLC are handed in, and a project named on the command line is opened.

**Each frame** `eframe` calls this crate, and it calls the app: first `App::logic`, then `App::ui`, then the panel a file picker wants to show. Before
that it fits the window to its screen and reads the system's light or dark theme. The state of the panels is written about once a second when it
changed, so a crash loses little of it. Closing asks the app first.

## Contents
- `src/main.rs`: the thin `main`.
- `args`: `parse_args` and `Invocation`: the command line (`[<project.ecadproj>]`, `--snapshots <folder>`, `--control PORT`, `--help`, `--version`).
- `window`: window size and place, who draws its frame, and whether a window state was saved.
- `surface`, `samples`: how frames are presented, and the samples per pixel.
- `folder`, `host`: the folder for new projects, the login name, the file manager, the local clock and the page view's file dialog: everything the app needs from the operating system.
- The system's file pickers: `main` installs craft-dialogs' `FileService` as the app's picker and shows the panel it asks for at the end of each frame (`FilePanels::pump`), so the window never blocks.
- `opcua`: the way to the OPC UA server of a PLC, on `ecad-opcua`, only with the feature `opcua`. `opcua/keep.rs` keeps ECADCraft's certificate and the servers that are trusted on this computer.
- `twincat`: the way to a TwinCAT PLC that a session of `ecad-plc-link` works through, on `twincat-ads`. On Windows `main` hands it to the app. `twincat/here.rs` reads what a
  route has to know of this computer, and which runtimes are set up on it.
- `startup`: start-up timing.

## Must not depend on
Programs rules: no Dev crate. It uses `ecad-app`, `ecad-canvas`, `ecad-engine`, `ecad-file`,
`ecad-model`, `ecad-plc-link`, `twincat-ads` and, with the feature `opcua`, `ecad-opcua` (no other crate may), `eframe`, `ron`, `chrono`, and craft-libs: `craft-ui`, `craft-window`, `craft-platform` (the system's animation setting), and `craft-dialogs` and
`craft-host` for the file pickers. It holds nothing a person sees inside the window.

## Key types
`args::parse_args`, `args::Invocation`, `window`, `startup`, `twincat::TwinCatDriver`, and `ecad_app::App`.

## How to test
```bash
cargo test -p ecad-desktop
```
Its tests are in `tests/all/` (command line, start-up timing, default folder, the ways to a PLC), `src/window.rs`, `src/twincat.rs` and `src/twincat/here.rs`.
One needs a real TwinCAT and is ignored: `twincat::a_real_program_is_worked_by_name` says what it asks for. To run the program and try it, see
[`docs/user/quick-start.md`](../../docs/user/quick-start.md) (`cargo run --release -p ecad-desktop`).
