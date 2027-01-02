# Quick start

Make a project, place a coil and a push button, and wire them. ECAD keeps the devices, wires, cables, terminal strips and reports in step
with what you draw. No ECAD yet? See [Install from a file](#install-from-a-file) or [Install and run](#install-and-run).

## Open a project

- **A new one:** on Home, press **New project**. Give a name and a folder (the project number can wait) and press **Create**. Its first page
  opens.
- **One you have:** press **Open project…**, on Home or under **File** in the title bar. The open project closes first.
- **One to look round in:** pick one under **Samples** on Home ([Samples](projects.md#samples)).

## First drawing

1. **Place a coil.** Press **Device** on the ribbon (Draw ▸ Home), or **A**. The **Symbol library** opens at the left. Type `coil` and click
   the **Contactor / relay coil** tile. **Device properties** at the right says what it will be: `-K01`. Click on the page. Each further
   click places another; press Esc when done.

![The Symbol library with coil typed in its search](../images/guides/quick-start-symbol-library.png)

2. **Place a contact of the same device.** Press **Device** again, type `no` and click the **NO contact** tile. Under **Place as** in Device
   properties click `-K01`, then click beside the coil. Both symbols show `-K01`, and a small table under the coil says where the contact is.
3. **Place a second device.** Press **Device**, type `push`, click **Push button, NO** and click above the coil. It is `-S01`.
4. **Wire them.** Press **W**. Move onto the lower connection point of the push button: a ring and its name show. Click it, click where the
   wire should bend, and click the upper connection point of the coil. Press Esc twice to stop. The wire has no number until you press
   **Number wires** ([Wire numbers](wires.md#wire-numbers)).
5. **Look.** Rest the pointer on the wire or a connection point: a tooltip says what it is connected to.
6. **Turn.** While a symbol is on the pointer, press **Rotate** in Device properties. One that is placed: click it, press **R**, click the
   point to turn it about, type `90` and press Enter.
7. **Move and undo.** Press on the coil, drag it and let go: its wires follow. Ctrl+Z undoes, Ctrl+Y redoes. The other ways are in
   [Move, turn, copy, delete](drawing.md#move-turn-copy-delete).
8. **Add a page.** Click **+** in the bottom bar and choose **Schematic**. **‹** and **›** go from page to page.

![The drawing now: the push button -S01 wired to the coil -K01, and the contact of -K01 beside it](../images/guides/quick-start-circuit.png)

## Close and reopen

1. There is nothing to save. A moment after each change the bottom bar says **Saved** and the time ([Saving](saving.md)).
2. **File ▸ Close project** closes it at once, and Home shows.
3. Double-click the project under **Recent projects**, or press **Carry on drawing**. Everything is as you left it, undo too.

## The window

| Where | What |
| --- | --- |
| **Title bar** | Home, **File**, Undo and Redo, **Search commands** (Ctrl+Space) for pages, tags, symbols and actions; at the right agent access, light or dark, **Settings** and **?** (help) |
| **Ribbon** | At its left the **Workspace** tile: **Draw**, **Devices**, **Terminals**, **PLC**, **Wiring**, **Panels**, **Calculations**, **Simulation**, **Library** and **Release**. Beside it the tabs of the workspace and their buttons. A group name with a small arrow has more |
| **Left of the page** | **Page browser**, **Device browser**, **Symbol library** and **History** |
| **Right of the page** | **Page**, **Device** and **Symbol properties** and **Check**, about what is selected, and **Agent** |
| **Bottom bar** | The save state, the revision and the checks, the pages, the switches for **Filters**, **Grid**, **Snap**, **Ortho** and **Points**, and the zoom |

A click on a panel's header opens or closes it. `]` folds the panels on the right, `[` those on the left. More in
[Workspace](workspace.md).

## Where next

- **Draw:** [Drawing](drawing.md), [Pages](pages.md), [Devices](devices.md), [References](references.md), [Locations](locations.md),
  [Properties](properties.md), [Styles](styles.md), [Library](library.md).
- **Connect:** [Wires](wires.md), [Cables](cables.md), [Terminal strips](terminal-strips.md), [Connectors](connectors.md), [PLC](plc.md),
  [Single-line drawings](single-line.md).
- **Check and hand over:** [Checks](checks.md), [Circuits](circuits.md), [Reports](reports.md), [Releases](releases.md),
  [Publish](publish.md).
- **The project:** [Projects](projects.md), [History](history.md), [Agent access](agent-access.md).

## Reporting a problem

**?** in the title bar ▸ **Report a problem…** (also at the bottom of Home's side list).

1. Pick **Bug**, **Idea** or **Question**.
2. Fill in **Title** and the box under it: for a bug, what you did, what you expected and what you saw.
3. Tick what is to go along; it is all off until you do:
   - **Picture of the window**, taken without the report in front of it. **Take it again** gives you 5 seconds to open the menu or the page
     to be seen.
   - **Add a picture…**, a PNG or JPEG of your own. It goes without the camera's data (place, time, device).
   - **The project file.** Anyone can read it on GitHub, with its history and every name in it: leave out a customer's project.
4. Read the text at the bottom: it is the whole report, as it goes.
5. Press **Open on GitHub**. The form opens in your browser, filled in. Nothing is sent before you submit it there, with a GitHub account.
6. Drag the pictures and the project from the folder ECAD opens beside the browser into a text box of the form.

- What goes in the text: what you typed, and for a bug or a question also the version, the system, the screen and the last error, with names, tags and paths
  left out (`…`). A command's own name stays.
- A text too long for a web address is copied, to paste in. **Copy** puts any text on the clipboard.
- The folder keeps the files of the last report only. The project is there as `project.zip`.
- A security weakness goes to **Report a vulnerability**, which is private ([SECURITY.md](../../SECURITY.md)).

## Install from a file

Somebody gave you a file of ECAD. No file? [Build it from source](#install-and-run).

| File | What to do |
| --- | --- |
| `.msi`, Windows | Double-click it, tick the [libraries](library.md#libraries-installed-with-ecadcraft) you want beside ISO, and press **Install**. **ECADCraft** is then in the Start menu. It installs for you alone and asks for no administrator. A newer file goes over an older one. To take it away: Windows' **Settings ▸ Apps ▸ Installed apps** |
| `-portable.zip`, Windows | Unpack it where you like and start `ecad-desktop.exe` |
| `.deb`, Debian and Ubuntu | `sudo apt install ./<file>.deb`; to take it away, `sudo apt remove ecadcraft` |
| `.AppImage`, any Linux, one file | `chmod +x <file>.AppImage`, then start it. `./<file>.AppImage --install` adds it to your launcher, and `--uninstall` takes that away |
| `.tar.gz`, other Linux | Unpack it and start `ecadcraft` in it. `./ecadcraft --install` adds it to your launcher and opens projects with it, and `./ecadcraft --uninstall` takes that away |

With the `.msi` and the `.deb`, and after `--install`, a double-click on a project opens it. Your projects and settings stay when ECAD is taken away.
The files are not signed yet, so Windows may say **Windows protected your PC**: press **More info**, then **Run anyway**.

## Install and run

ECAD runs on Windows 11 and on Linux (including WSL with WSLg). You build it from source, or [install it from a file](#install-from-a-file).

1. Install Git, Rust 1.95 or later from <https://rustup.rs>, and a C toolchain. On Windows that is the Visual Studio Build Tools with the
   "Desktop development with C++" workload; open a new PowerShell window afterwards. On Linux it is `build-essential`, `pkg-config` and
   `curl`.
2. Clone the repository, build and start:

   ```sh
   git clone https://github.com/convyares-FCSL/ecadcraft.git
   cd ecadcraft
   cargo run --release -p ecad-desktop
   ```

   The first build takes several minutes and several GB of disk.

- To open a project at once: `cargo run --release -p ecad-desktop -- <path to a .ecadproj file>`.
- To write the demo, a small motor control panel, into **ECADCraft in your Documents folder**: `cargo xtask demo`. An existing file is
  replaced only with `--force`.

Build options and graphics fall-backs are in [the build guide](../developer/build.md).
