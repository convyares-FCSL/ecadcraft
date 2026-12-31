# ecad-app

Layer: App

> **How to build, run and try it:** [`docs/user/quick-start.md`](../../docs/user/quick-start.md), the single
> maintained guide. The program that runs this crate is `ecad-desktop`.

## Purpose
The ECAD application: the shell, workspaces, panels, dialogs, lists and tabs, around the page.
Everything about a project goes through `ecad-engine`; this crate is what a person sees and
clicks.

## What it is not
- **Not where anything is decided about a circuit.** It shows what the engine and Core say and asks for changes by command. A rule found here is in
  the wrong place.
- **Not the program.** The window, the command line, the clock, the file pickers and the ways to a PLC are `ecad-desktop`'s, which hands them in.
- **Not the page.** What is on it comes from `ecad-engine`, and `ecad-canvas` shows it.
- **Not the look of a control.** Fields, buttons and tables are `ecad-widgets`'.

## How it works together
One struct, `App`, holds the state of the window. The window is drawn from nothing in every frame; no panel remembers what it drew.

**A frame** has two halves (`shell/app.rs`):

1. `App::logic` takes what came in: an agent's call, a file picked, a project read on another thread. It sees to saving and to closing.
2. `App::ui` draws: title bar, ribbon and status bar, the panels left and right, then the page or the list in the middle. While a trial runs, a little
   of its time passes here.

**A button is pressed.** The ribbon is data: `commands/ribbon/` has a file for each workspace, naming an `Action`. `commands/actions/` says of each
action what it is called, when it can be used and what it runs. It either starts a tool that waits for clicks on the page, or runs a command at once.
Keys and the wheel go through the same actions, so there is one list of what the program can do.

**A cell of a list is changed.** The table gives a `Commit`; the area it belongs to (for wires `wires/list.rs`) makes the command of it and runs it
through the engine, as an agent would. If it is refused, the reason is shown.

**After an edit** the frame it happened in draws its page and no more. The lists and checks that changed follow a frame later, so drawing never waits
for a list.

**The ten workspaces** (Draw, Panels, Devices, Terminals, PLC, Wiring, Calculations, Release, Library, Simulation) are the same window with another
ribbon and another middle. The middle is either the pages or a list.

## Contents
`lib.rs` lists the areas, one line each. The desktop program uses `shell`, `canvas`, `library` and `title_blocks::draft`;
the other areas are `pub` only for this crate's tests and the agent-bridge tests in ecad-mcp.
- `shell/`: the frame and the `App` struct (`shell/app.rs`, its state in groups: files, command, hover, branch, seen, dialogs): title bar, ribbon, panels, bottom bar, tool strip, wheel, Home, Help, keys (`shell/keymap.rs`: every binding and the person's own chords),
  layout, file dialogs and the close flow. `shell/host.rs` is what the program supplies (default folder,
  login name, file manager, clock); `shell/pick.rs` asks the system's file pickers the program installs
  (`craft_host::Files`) and carries out their answers.
- `commands/`: the action table, what the app runs, the tools.
- `inspector/`: the right panel. `canvas/`: the page canvas. `pages/`: the Project panel's page list and previews.
- `workspace/`: the column sets of the list workspaces, on the one table of `ecad-widgets`.
- `devices/`, `cables/`, `wires/`, `power/`, `terminal_strips/`, `plc/`, `panels/`, `references/`, `checks/`, `reports/`,
  `publish/`: one screen area each.
- `simulation/`: the Simulation workspace, the circuit working on the pages.
- `plc_link/`: a person's own PLC, whose way the program hands in: connected for the names in `plc/`, and joined to the trial of `simulation/`.
- `lists/`: importing a list from a spreadsheet, and saving one as Excel.
- `title_blocks/`, `library/`: the title-block editor, and the symbol library with its builder. `sketch.rs`: the drawing tools both editors share.
- `history/`, `settings/`, `agent/`, `developer/`: History, Settings, live agent access (off by default),
  the Developer section and the read-only debugger.
- `text.rs`, `locales/`, `languages.rs`: on-screen messages by id (`tr!`) in the language shown, their
  catalogs (`en.json`, `fr.json`, `de.json`, pending files) and the interface languages; see
  [`docs/developer/localization.md`](../../docs/developer/localization.md).

## Must not depend on
App rules: Core, Engine and UI kit crates, `ecad-canvas` with its view, `ecad-text-macros`, `eframe`, `egui`, `craft-ui`, `craft-window`, and `craft-host` (the picker service only; the native dialogs are the program's). No Programs or Dev crate (except
through a `dev` feature). Panels and dialogs use only `ecad-widgets` components for values.

## Key types
`shell::app::App`, `commands::actions::Action`, `commands::actions::Context`, `AppError` (why something
the app was asked to do could not be done: the engine's or a command's error, a value that does not read,
or a Save As that did not save).

## How to test
```bash
cargo test -p ecad-app
```
Tests are in `tests/all/` and drive the UI headlessly. Two of them follow the quick-start's steps
(`the_quick_start_runs_headless`, `the_quick_start_debugger_example_runs_headless`); keep
them in step with the guide. Slow tests are marked `#[ignore = "slow: …"]` and run only at the QA
gate.
