# Projects

A project is one `.ecad` file: every page, device, wire and cable, its settings and its whole
history. ECAD has one project open at a time.

## Home

**Home** is the start page: one floating panel over most of the window. It shows while no project is open (ECAD started without a
file starts here). With a project open, the house button in the title bar shows it over the workspace, and
its cross, Esc or the house button again goes back.

- **Search projects** (top right) narrows the recent projects by name or folder.
- **Side list**: **New project**, **Open project…** and **Import…** (greyed, not built yet); then the views
  **Recent**, **Templates** (greyed, not built yet), **Samples**, each with how many it holds, and **What's new** (this
  release's changes, area by area; Recent shows the first three under the table, with a link to all). At the
  foot, **Recover** (greyed: unsaved work is offered by itself, see [Recovery](recovery.md)) and the
  standard a new project starts on.
- **Recent**: **Pick up where you left** shows one project: the one picked in the table below, else the open
  one, else the newest. It has the page last shown (for a project that is not open, a sheet in outline),
  the page count, the file and the checks. **Carry on drawing** goes back to that page, or opens the file;
  **Fix checks** opens Checks of the open project. **Lay out the panel** opens Panels, and **Release a revision** opens Release ▸ Revisions; both are
  greyed while no project is open.
- **Recent projects**: the project files opened or saved on this computer, newest first, at most 12, with
  the date (`30-Nov-2026`), the pages and the checks at the last save here (`—` until it is saved here).
  A click picks a row, a double click opens it. The list is kept with ECAD's own settings, never in a
  project file.
- **Samples**: the demo project, when `demo.ecad` is in the default projects folder.
- At the bottom of the side list: **Settings**; **Help** (the user guides, read here: the list of guides in
  groups at the left, the picked guide at the right; Home's search box then finds guides by title or text; the
  guides are in English and are those of this build); **About ECAD** (the version, the language shown, the standard and the projects
  folder); **Report a bug** (greyed, not built yet).

Opening or creating a project always leaves Home; the house button brings it back.

**Keys:** **F12** shows Home over the project and goes back; **F10** opens and closes the Agent panel;
**F1** is Help, opened at the guide of the workspace you are in (Cables in Wiring ▸ Cables, Panel layout
in Panels, Quick start with no project open). **Ctrl+1** to **Ctrl+9** go to the workspaces in the
selector's order; **Ctrl+K** searches commands. In ECAD these three function keys no longer do what the
drawing engine uses them for (command list, polar tracking, dynamic input).

## New, open, save, close

All of these are in **File** in the title bar; New and Open are on Home too. **File** also has **Release**
and **Settings**.

| Item | Does |
| --- | --- |
| **New project** | Asks a **Name** and a **Folder**, then makes the project and saves it there as *name*`.ecad`; with the folder left empty it stays unsaved. **Standard**: the built-in IEC, or a copy of another project's standard (pick its `.ecad` file; the copy is the new project's first change, and brings the company's incoming supply with it: [Wires](wires.md), "The potentials table"). An open project is closed first, as **Close project** does. **Language** and templates cannot be chosen here yet |
| **Open project…** | Shows the system's Open dialog; the open project stays open until you choose a file, and is then closed first (asking about unsaved changes). **Cancel** keeps it. The file is read in the background: Home says **Opening** and its name until it is open, and the window stays responsive |
| **Save** (Ctrl+S) | Saves; asks for a file name the first time, or when the project is read-only |
| **Save As…** | Shows the system's Save dialog (it can make a new folder and asks before replacing a file) and saves under the new name; the old file keeps its last saved state. The command line says **Saved to** and the file |
| **Close project** | Closes; with unsaved changes it asks first. Home shows again |

The window title names the open project: `Panel A – ECAD` (a new project is `Untitled`
until it is saved).

From the command line: `ecad-desktop <project.ecad>` opens a file at start;
`ecad-desktop` alone starts on Home.

**The file dialogs** are the system's own, as in any desktop program: Open, Save As, and **Choose…** beside
every path you give (Publish, the Release dialog, Panels ▸ 3D, New project, Export CSV, PLC tag tables, rating
tables, title-block DXF files, a standard copied from another project). A path is shown as a value beside its
**Choose…**; you choose it, you do not type it. Each dialog starts in the folder of the path it replaces (or the
default projects folder) and fills that path in. Where the system cannot show its dialog (some Linux desktops
without a file-chooser portal), the message says so, and from then on paths are typed: ECAD's own path dialog
asks for Open and Save As (type a path and press Enter), and the path fields take typing. `.ecad` is added when
missing. In its **Open project…** the `.ecad` files of the folder in the path are listed below it: click one to
open it, or type another folder (ending in `\` or `/`) to list that one.
`~/` and `~\` mean your home folder (on Windows your user profile). The dialog suggests
`C:\dev\ecad-projects` on Windows and `~/ecad-projects` elsewhere, and the first save into that
folder creates it. No other missing folder is created: saving into one fails with a message and
writes nothing. On Windows, names Windows reserves (`CON`, `NUL`, `COM1`…) and drive-relative
paths such as `C:demo` are refused.

**The save state** is at the left of the bottom bar: **Opened hh:mm** (nothing changed since the
project was opened), **Saved hh:mm** (the time of the last save in this session), **Unsaved
changes (n)**, **Not saved yet** or **Read-only**.

**The file's time changes on open and close**, even with no edit. The project's database marks the
file as in use while it is open and clears the mark when it closes; that touches the file, but
nothing of the project changes and nothing is saved. Only Save (or Save As) writes your work.

**Closing with unsaved changes** asks `Save changes to project "<name>"?`: **Save** writes them
then closes, **Discard** closes and the file keeps its last saved state, **Cancel** keeps
everything open. Closing the window asks the same.

**Undo history is saved.** After reopening, Ctrl+Z steps back through edits made before the save.
Each undo and redo is itself a change to save.

## Locks and a second window

Opening a project takes a writer lock, a file `<name>.ecad.lock` beside it. It is normal; leave it.
Closing the project (or the program) cleanly deletes it. A lock file still there when nothing has
the project open was left by a crash.

- A second window (or a second program) opening the same file gets it **read-only** and says that
  another session is editing it. Save is refused there; Save As saves a copy under another name.
  On Windows it cannot name the other session.
- If the program is killed or crashes, the next open reclaims the leftover lock and says so; the
  file opens at its last save and offers the unsaved edits back from the recovery journal
  ([Recovering unsaved work](recovery.md)).
- Right after the other session ends (notably on Windows), the lock can take a moment to be
  released: open again shortly.
- A file replaced or deleted behind an open project is detected, and Save is refused.

## Read-only projects

A project opens read-only, with the reason, when:

- another session is editing it (above);
- no writer lock can be taken at all (for example the folder cannot be written); this is not
  reported as another session;
- the file itself cannot be written (a read-only file, or one you may not change);
- the file is damaged: it is kept exactly as it is;
- it is of **another format version** than this build's (older or newer), and this build can read all of it;
- it holds words this build does not know (for example a kind of object that no longer exists);
  the message names the word, the setting and where it is.

On a read-only project edits still work in memory. Save asks for another file name, so Save As
keeps your work in a new file and leaves the original untouched.

A project does not open at all, and the file is kept as it is, when:

- it is of another format version and this build cannot read all of it. When it can read part of the history, the
  message says how much, for example "older format version (file 4, this build 6): only 4 of its 18 transactions
  could be read by this build"; when it cannot read the file's records at all, it says "older format version
  (file 5, this build 6); this build cannot read it", never "damaged". A failed open leaves the file exactly as it
  was. Open it with a build that reads its format;
- the file is damaged below the project's records (for example a lost disk sector), so that it "cannot be read".
  If this happens after a project opened (going back to an earlier state, undo past what was loaded, switching
  branch, Verify), ECAD says so and keeps running with what is on screen, but that file can no longer be read or
  saved: keep a backup copy of your projects.

## Older and newer files

The `.ecad` format is a development format: before version 1.0 ECAD does not convert files from
other format versions. Such a file opens read-only, or does not open when this build cannot read all of it
(see above). Locations and functions from projects made
before they became a project list show `?`; see [Locations](locations.md).
Details of the format: [File format](../reference/file-format.md).

## Where to keep projects

Keep projects in a local folder: `C:\dev\ecad-projects` (NTFS) on Windows, your Linux home folder
on Linux and under WSL. Other places are unverified, and file locking and the save guarantees are
not known to hold there: FAT and exFAT drives (USB sticks), network shares, ReFS (including Dev
Drives), OneDrive folders, Windows drives under `/mnt` in WSL, and macOS.

## Project info and project settings

The **File** menu has one entry for each place: **Settings** holds the project's facts and settings, and
the revisions are in **Release ▸ Revisions** and in History.

- **Settings ▸ Project info**: title, drawing number,
  customer, status, the default function and location, and other properties, with a preview of
  the title block. It also holds the project's list of functions and locations
  ([Locations](locations.md)). **Save** and **Cancel** at the foot.
- **Topic pages**: each holds what an engineer looks for under its word, the project's own rows first (**OK** writes
  what changed as one step, **Cancel** writes nothing; both stay at the foot) and then the topic's **Defaults**, each
  with its value, where it comes from (built-in, standard, project) and **Reset**. A default applies on its own, as in
  Standards; a choice is picked and a switch flipped, any other value is typed and set with **Apply** or Enter (a long
  list of fields is typed in Standards). **Where it comes from** opens Standards at that default's chain: Standards
  keeps every default in one place.
  - **Sheet and frame:** the sheet size and grid (see [Pages](pages.md)), the cover and how pages print;
  - **Page types** and **Text styles** ([Styles](styles.md));
  - **Tags and numbering:** digits, upper case or as typed, the leading `-`, each symbol's prefix
    ([Devices](devices.md#tag-settings)), **Provisional tags until Finalise** ([Devices](devices.md#provisional-tags))
    and the page number step;
  - **References and contacts:** the reference style, where contact tables go, and continuations;
  - **Wires and cables:** colour spelling, label height, which wires get a label, and wire numbers per net or per wire
    ([Wires](wires.md#wire-settings));
  - **Terminals and connectors:** the project's strip defaults: what each accessory and terminal type is bought as
    (Manufacturer, Manufacturer Part No, Supplier, Supplier Part No, Description; a strip's own field wins), the jumper bar length and
    markers per card for a strip without its own ([Terminal strips](terminal-strips.md#accessories)); each box
    writes when you leave it, Esc puts it back; then its defaults;
  - **Parts list**, **PLC** and **Panel, power and ratings:** their defaults;
  - **Revisions:** the revision scheme, the pending-change marker, the revision columns and how printed dates read
    ([Releases](releases.md)).
- **Project menu ▸ Settings** and **Standards** open Settings itself. Settings is a floating panel
  over the workspace, the same size and frame as Home, with the workspace dimmed behind it; Esc (in a text box, the
  first Esc leaves the box) or **Back to Draw** leaves it, with the workspace, page and selection as they were. Its list has five folding groups,
  each heading with its count of pages: **Project** (Project info, Standards, Agent access), **Drawing** (Sheet and
  frame, Page types, Text styles, Tags and numbering, References and contacts), **Content** (Wires and cables,
  Terminals and connectors, Parts list, PLC, Panel, power and ratings), **Release** (Revisions, Checks:
  [required fields](checks.md#required-fields)) and **This computer** (Appearance, Shortcuts). Only the open page's
  group is unfolded; a heading clicked unfolds it, or folds it. By keyboard: Up and Down move between the rows shown,
  Right or Enter unfolds a heading and Right again goes to its first page, Enter opens a page, Left goes back to the
  heading and folds it.
  The symbol sources are in Library ▸ Symbols and the potentials in Wiring ▸ Potentials. In Project
  info, **People and approval** is folded until it is clicked: nothing in it works yet.
- Settings opens at **Project info** with a project open, or at the section used last if you choose that in
  **Settings ▸ Appearance ▸ Settings opens** (`ui.settingsopens project|last` in the Text panel's Commands tab does
  the same; kept for this computer). From Home, with no project, it opens at Appearance.
- **Settings ▸ Shortcuts** lists every key, grouped: name, its key caps, and **Change**, **Add** (a second key) and
  **Reset**; a key that cannot change says **Fixed**. The changes are kept for this computer in `keys.json` in the settings
  folder, which you can edit too.
- **Settings ▸ Appearance ▸ Lists ▸ Long lists** (`ui.longlists pages|scroll`, kept for this computer): **Pages** (the
  default) shows as many rows as fit with a page bar under them (`‹ 1 2 3 ›`, "Page 2 of 5"); PgUp and PgDn turn a
  page while the pointer is over the list, the arrows still move the selection a row at a time, and a selection or search
  that lands on another page turns to it. **Scroll** shows one scrolling column. It applies to every list; printed pages
  are not affected.
- **Settings ▸ Standards**: pick a default and the right side shows it as Properties does: its name, what it
  is, and where its value comes from, level by level.
- **Settings ▸ Appearance ▸ Interface language** picks the language of the whole interface: Auto (this
  computer's language when ECAD has it, else English), English, Français or Deutsch. It changes at once, with
  no restart, and the project is not touched. `ui.language auto|en|fr|de` in the Text panel's Commands tab does
  the same. The French and German are first drafts that no one has checked yet; any text without a
  translation shows in English. The Checks list's kinds and counts and the History steps follow the language; a check
  that says a sentence of its own (a connector's halves, a rating's values) and the names a person typed stay as
  written.

## What is kept outside the project

Kept per person on this computer, never in the `.ecad` file: the window's size and place, the
panels and each page's zoom, the interface theme, language, scale and sheet colour, symbol drafts, and which
cables are shown as fans ([Cables](cables.md#remembered-views)).

## Limits

- One project at a time. Only `.ecad` projects are saved.
- Files dropped on the window are not opened (the command line says so); open a project from the Project menu.
- `saveas {"path": …}` in the command window saves only into a folder that already exists; only
  the dialog creates the default folder.
- No conversion between format versions, and no checkpoints.
