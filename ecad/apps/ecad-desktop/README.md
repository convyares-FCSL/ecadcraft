# ecad-desktop

Layer: Programs

## Purpose
The ECAD desktop program. It reads the command line, sizes and places the window, times start-up,
and runs `ecad_app::App` in an `eframe` window, hosting the craft-ui runtime CADCraft's interface runs on
(`cadcraft_ui_egui::framework`: installed once, then its input and pass hooks each frame; ECAD's own close
handling replaces the runtime's close path). What a person sees and clicks inside the window is `ecad-app`.

## Contents
- `src/main.rs`: the thin `main`.
- `args`: `parse_args` and `Invocation`: the command line (`[<project.ecad>]`, `--snapshots <folder>`, `--control PORT`, `--cad-ui`).
- `window`: window size and place, and whether a window state was saved.
- `folder`, `host`: the default projects folder, the login name, the file manager, the local clock and CADCraft's file-pick hooks: everything the app needs from the operating system.
- The system's file pickers: `main` installs craft-dialogs' `FileService` as the app's picker and shows the panel it asks for at the end of each frame (`FilePanels::pump`), so the window never blocks.
- `startup`: start-up timing.

## Must not depend on
Programs rules: no `cadcraft-engine` directly and no Dev crate. It uses `ecad-app`, `ecad-engine`, `ecad-file`,
`ecad-model`, `cadcraft-ui-egui`, `eframe`, `ron`, `chrono`, and `craft-dialogs` and `craft-host` for the file pickers. It holds nothing a person sees inside the window.

## Key types
`args::parse_args`, `args::Invocation`, `window`, `startup`, and `ecad_app::App`.

## How to test
```bash
cargo test -p ecad-desktop
```
Its tests are in `tests/all/` (command line, start-up timing, default folder) and `src/window.rs`. To run the program and try it, see
[`docs/user/quick-start.md`](../../docs/user/quick-start.md) (`cargo run --release -p ecad-desktop`).
