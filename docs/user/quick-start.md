# Quick start

Make a project, place a coil and a push button, and wire them. ECAD keeps the
devices, wires, cables, terminal strips and reports in step with what you draw. The other guides go into each part;
[Where next](#where-next) lists them. ECAD is not there yet? See [Install and run](#install-and-run).

## Open a project

- ECAD starts on Home. **New project** asks a name and a
  folder, and makes the project's file there.
- **Project menu ▸ Open project…** (click the project name at the far left of the top bar) shows the
  system's Open dialog; once you choose a file, the open project closes
  and the chosen one opens.

To look round a filled project first, open the demo, a small motor control panel, under **Samples** on Home
([how to write it](#install-and-run)).

## The window

- **Top bar:** the project name (its menu: New, Open, Save As, Close, Settings,
  Standards), the workspaces **Draw / Project / Library /
  Release** (Ctrl+1 to Ctrl+9), and search (Ctrl+Space) for pages, tags, symbols and actions.
- **Tool strip** (left, in Draw): the **Book**, **Devices** and **History** panels, then the
  tool groups, then **Snap**, **Grid** and **Ortho**.
- **Inspector** (right): **Device**, **Layout** and **Checks**. `]` folds the panels on the right, `[` those on the left.
- **Bottom bar:** the save state, the page well (page buttons, ‹ ›, **+**), and the sheet view
  (sheet size, sheet colour, Fit and zoom).

[Workspace](workspace.md) describes each part; [Drawing](drawing.md) the tools, keys and the wheel.

## First drawing

![The symbol picker with coil typed in it](../images/guides/quick-start-picker.png)

1. **Place a coil.** Hover **Device** on the tool strip and choose **Symbol**. The picker opens at
   the top left of the page. Type `coil` and click **Contactor / relay coil**, then **New device
   (-K01)**. Click on the page to place it; press Esc when done. Press **R** with the coil
   selected to turn it 90°.
2. **Place a contact of the same device.** Start **Symbol** again, type `no` and click **NO
   contact**. The picker offers a new device first, then the devices it can join: click `-K01`.
   Click beside the coil. Both symbols show `-K01`.
3. **Place a second device**, for example a push button (`push`) as a new device `-S01`.
4. **Wire them.** Press **W**. Move onto a connection point of the push button: a ring and its
   name show before you click. Click, click where the wire should bend, then click a connection
   point of the coil. The wire is finished and shows its wire number, and the next wire starts at that
   point; Esc ends the tool.
5. **Look.** With no tool running, rest the pointer on the wire or a connection point: a tooltip
   names it and what it is connected to. Hovering changes nothing.
6. **Move and undo.** Move the coil (see [Drawing](drawing.md#move-turn-copy-delete)): the wire
   end follows. Ctrl+Z undoes, Ctrl+Y redoes.
7. **Add a page.** Click **+** in the bottom bar's page well. Click a page button to switch back.

![The drawing now: the push button -S01 wired to the coil -K01, and the contact of -K01 beside it](../images/guides/quick-start-circuit.png)

The same steps in typed form, and drawing a device from plain lines instead of a library symbol,
are in [Devices](devices.md#make-a-device-from-a-drawing).

## Close and reopen

1. There is nothing to save. A moment after each change the bottom bar says **Saved** and the time: the project's
   file has everything ([Saving](saving.md)).
2. **Project menu ▸ Close project.** It closes at once, with nothing to answer.
3. Start the program again with the file. The pages, devices, wires and undo history are as you left them.

Locks, read-only files and project settings are in [Projects](projects.md).

## Where next

- [Drawing](drawing.md): tools, the wheel, the canvas, keys, the command window.
- [Projects](projects.md) and [Workspace](workspace.md).
- [Devices](devices.md), [Library](library.md), [Wires](wires.md), [Cables](cables.md).
- [References](references.md), [Connectors](connectors.md), [Terminal strips](terminal-strips.md),
  [PLC](plc.md), [Circuits](circuits.md), [Locations](locations.md).
- [Pages](pages.md), [Styles](styles.md), [Properties](properties.md), [Checks](checks.md),
  [Reports](reports.md), [History](history.md), [Releases](releases.md), [Publish](publish.md),
  [Agent access](agent-access.md).

## Reporting a problem

**?** in the title bar ▸ **Report a problem…** (also at the bottom of Home's side list) opens a window with a box for what
happened: what you did, what you expected and what you saw. Under it is the whole text of the report, as it goes: what you typed,
the version and build, the system, the screen and the last error the app showed.

- **Open on GitHub** opens a new issue of ECAD's public repository in your browser, filled in with that text. Nothing is sent before
  you submit it there, which needs a GitHub account. A text too long for a web address is copied instead, to paste in.
- **Copy** puts the text on the clipboard.
- The app itself sends nothing, and nothing of the project is in the text but what you type: names, tags and paths in the last
  error are left out, with `…` in their place. A command's own name stays (`setprop: …`).
- A security weakness goes to **Report a vulnerability**, which is private, as [SECURITY.md](../../SECURITY.md) says.

A picture of the whole window helps. Add it on GitHub yourself, and look first that it shows nothing private.

## Install and run

ECAD runs on Windows 11 and on Linux (including WSL with WSLg). You build it from source.

1. Install Git, Rust 1.95 or later from <https://rustup.rs>, and a C toolchain. On Windows that
   is the Visual Studio Build Tools with the "Desktop development with C++" workload; open a new
   PowerShell window afterwards so that `cargo` is found. On Linux it is `build-essential`,
   `pkg-config` and `curl`.
2. Clone the repository and build and start the desktop program from its `ecad` folder:

   ```sh
   git clone https://github.com/convyares-FCSL/ecadcraft.git
   cd ecadcraft/ecad
   cargo run --release -p ecad-desktop
   ```

   The first build takes several minutes and several GB of disk. A Windows release build opens
   no console window and prints nothing; use a debug build (`cargo run -p ecad-desktop -- --help`)
   to see `--help`.

- `cargo run --release -p ecad-desktop -- <path to a .ecad file>` opens a project at once.
- `cargo xtask demo` writes the demo project to `demo.ecad` in **ECADCraft in your Documents folder**. An existing file is
  replaced only with `cargo xtask demo --force`.

Build options, environments and graphics fall-backs are in [the build guide](../developer/build.md).
