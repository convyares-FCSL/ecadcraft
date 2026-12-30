# Quick start

Make a project, place a coil and a push button, and wire them. ECAD keeps the
devices, wires, cables, terminal strips and reports in step with what you draw. The other guides go into each part;
[Where next](#where-next) lists them. ECAD is not there yet? See [Install and run](#install-and-run).

## Open a project

- ECAD starts on Home. **New project** asks a name, a project number (it can wait) and a folder; **Create** opens its first page. The project's
  file is made there, at the first change if you kept the name and folder offered.
- **Open project…**, on Home and under **File** in the title bar, shows the system's Open dialog. Once you choose a file, the
  open project closes and the chosen one opens.

To look round a filled project first, open one under **Samples** on Home ([Samples](projects.md#samples)), or the demo, a small
motor control panel ([how to write it](#install-and-run)), with **Open project…**.

## The window

- **Title bar:** Home, **File** (New project, Open project…, Save As…, Use as template, Close project, Print…, Release,
  Settings), Undo and Redo, the project and page shown, **Search commands** (Ctrl+Space) for pages, tags, symbols and
  actions, and at the right agent access, the light and dark switch, **Settings** and **?** (help).
- **Ribbon:** at its left the **Workspace** tile: click it to change between **Draw**, **Devices**, **Terminals**, **PLC**,
  **Wiring**, **Panels**, **Calculations**, **Simulation**, **Library** and **Release** (Ctrl+1 to Ctrl+9, then Ctrl+0). Beside it are the workspace's
  tabs, and the buttons of the open tab in named groups. In Draw **Home** has what you use all day, and **Place**, **Wire**,
  **Cable**, **Number**, **Modify** and **Annotate** have everything of their kind; then **Pages**, **Check** and **View**.
  A group name with a small arrow opens a panel with the rest of the group.
- **Left of the page:** the **Page browser**, **Device browser**, **Symbol library** and **History** panels.
- **Right of the page:** **Page properties**, **Device properties**, **Symbol properties** and **Check**, about what is selected, and **Agent**. A click on a
  panel's header opens or closes it. `]` folds the panels on the right, `[` those on the left.
- **Bottom bar:** the save state, the revision and the checks, the pages (‹ ›, **+**), the **Filters**, **Grid**, **Snap**,
  **Ortho** and **Points** switches, and the sheet view (standard, sheet size, theme, Fit and zoom).

[Workspace](workspace.md) describes each part; [Drawing](drawing.md) the tools, keys and the wheel.

## First drawing

![The Symbol library with coil typed in its search](../images/guides/quick-start-symbol-library.png)

1. **Place a coil.** Press **Device** on the ribbon (Draw ▸ Home), or **A**. The **Symbol library** opens at the left.
   Type `coil` and click the **Contactor / relay coil** tile. **Device properties** at the right says what it will be: `-K01`. Click on
   the page to place it; press Esc when done, or each further click places another.
2. **Place a contact of the same device.** Press **Device** again, type `no` and click the **NO contact** tile: it would be
   a new device, `-K02`. Under **Place as**, Device properties lists the devices the contact can join: click
   `-K01`, then click beside the coil. Both symbols show `-K01`, and a small table under the coil says where the contact is.
3. **Place a second device**: press **Device**, type `push`, click **Push button, NO** and click above the coil. It is `-S01`.
4. **Wire them.** Press **W**. Move onto the lower connection point of the push button: a ring and its
   name show before you click. Click, click where the wire should bend, then click the upper connection
   point of the coil. The wire is finished, and the next wire starts at that point; Esc drops that start, and
   Esc again ends the tool. The wire has no
   number yet: **Number wires** gives it one ([Wire numbers](wires.md#wire-numbers)).
5. **Look.** With no tool running, rest the pointer on the wire or a connection point: a tooltip
   names it and what it is connected to. Hovering changes nothing.
6. **Turn.** While a symbol is on the pointer, **Rotate** in Device properties turns it by 90°. One that is placed: click
   it, press **R**, click the point to turn it about, type `90` and press Enter.
7. **Move and undo.** Click the coil, press **M**, click a point on it and then where that point goes: the wire
   end follows. [Move, turn, copy, delete](drawing.md#move-turn-copy-delete) has the other ways. Ctrl+Z undoes, Ctrl+Y redoes.
8. **Add a page.** Click **+** in the bottom bar and choose **Schematic**. **‹** and **›** beside the page's number go
   from page to page.

![The drawing now: the push button -S01 wired to the coil -K01, and the contact of -K01 beside it](../images/guides/quick-start-circuit.png)

The same steps in typed form, and drawing a device from plain lines instead of a library symbol,
are in [Devices](devices.md#make-a-device-from-a-drawing).

## Close and reopen

1. There is nothing to save. A moment after each change the bottom bar says **Saved** and the time: the project's
   file has everything ([Saving](saving.md)).
2. **File ▸ Close project.** It closes at once, with nothing to answer, and Home shows.
3. Double-click the project under **Recent projects**, or press **Carry on drawing**. The pages, devices, wires and undo history are as you left them.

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

**?** in the title bar ▸ **Report a problem…** (also at the bottom of Home's side list) opens a window for a report.

1. Pick what it is: **Bug**, **Idea** or **Question**.
2. Fill in **Title** and the box under it: for a bug, what you did, what you expected and what you saw. Only these two are needed.
3. Tick what is to go along. All of it is off until you do:
   - **Picture of the window** is taken at once, without the report in front of it, and shown small. If it is wrong, **Take it again**: the
     report goes away for 5 seconds, so that you can open the menu or the page to be seen, and comes back with the new picture.
   - **Add a picture…** takes a PNG or JPEG of your own. It goes without the camera's data (place, time, device).
   - **The project file**, with its size. Anyone can read it on GitHub, with its history and every name in it, so leave out a
     customer's project. The line is there when the open project has a file.
4. Read the text at the bottom. It is the whole text of the report, as it goes: for a bug or a question the title, what you typed, the version and
   build, the system, the screen and the last error the app showed; for an idea only the title and what you typed.
5. Press **Open on GitHub**.

- **Open on GitHub** opens a new report on ECAD's public pages in your browser, filled in with that text: an issue for a bug or an
  idea, a discussion for a question. Nothing is sent before you submit it there, which needs a GitHub account. A text too long for a web
  address is copied instead, to paste in.
- **Pictures and the project file cannot go in a web address.** ECAD puts them in a folder of its own and opens it beside the browser: drag
  them into a text box of the form. The project is there as `project.zip`, as GitHub takes no `.ecadproj`. The folder keeps the files of the last
  report only; the next **Open on GitHub** deletes them.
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
2. Clone the repository and build and start the desktop program:

   ```sh
   git clone https://github.com/convyares-FCSL/ecadcraft.git
   cd ecadcraft
   cargo run --release -p ecad-desktop
   ```

   The first build takes several minutes and several GB of disk. A Windows release build opens
   no console window and prints nothing; use a debug build (`cargo run -p ecad-desktop -- --help`)
   to see `--help`.

- `cargo run --release -p ecad-desktop -- <path to a .ecadproj file>` opens a project at once.
- `cargo xtask demo` writes the demo project to `demo.ecadproj` in **ECADCraft in your Documents folder**. An existing file is
  replaced only with `cargo xtask demo --force`.

Build options, environments and graphics fall-backs are in [the build guide](../developer/build.md).
