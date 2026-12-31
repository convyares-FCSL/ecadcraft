# Projects

A project is one `.ecadproj` file: every page, device, wire and cable, its settings and its whole
history. ECAD has one project open at a time.

## Home

**Home** is the start page: one floating panel over most of the window. It shows while no project is open (ECAD started without a
file starts here). With a project open, the house button in the title bar shows it over the workspace, and
its cross, Esc or the house button again goes back.

- **Search projects** (top right) narrows the list by name, folder, project number or customer.
- **Side list**: **New project** and **Open project…**; then **Recent**, **Samples**, **What's new** ([below](#whats-new)) and **Help**; at the foot **Settings**, **Report a problem…**
  ([Quick start](quick-start.md#reporting-a-problem)) and **About ECAD** ([below](#about-ecad)).
- **After an update**, the first start of another release than the one last started on this computer, a banner at the top of
  Home says which release ECADCraft is now, with a button **What's new** and a cross. Either takes it away for good.
- **Help** has the user guides ([Reading Help](#reading-help)).

Opening or creating a project always leaves Home; the house button brings it back.

**Keys:** **F12** shows Home over the project and goes back; **F10** opens and closes the Agent panel; **F6** takes back control from an agent, or lets it go on;
**F1** is Help, opened at the guide of the workspace you are in (Cables in Wiring ▸ Cables, Panel layout
in Panels, the page of the checks at Release ▸ Checks, Quick start with no project open). **Ctrl+1** to **Ctrl+9** and **Ctrl+0** go to the workspaces
in the selector's order; **Ctrl+N**, **Ctrl+O** and **Ctrl+,** are New project, Open project and
**Settings**; **Ctrl+Space** searches commands. In ECAD the three function keys no longer do what the
drawing engine uses them for (command list, polar tracking, dynamic input).

### Reading Help

Help starts with nine topics. A topic opens at its first guide, and its other guides stand at the left.

- **On this page**, under the guides, lists the headings of the guide you read. Click one to go there; the one you are at is marked.
- **Back** and **Forward** go between the pages you had open, each at the place you left it. **All topics** goes to the start.
- **Search**: type in Home's search box while Help is shown. The column at the left lists the guides with the words in their title, then
  those with them in their text, then the checks. Click one: it opens at the first place that has the words, and all of them are marked. The
  arrows at the top right go to the next place and the one before.
- **Checks** is one page. Open a group for the table of its checks, what each means in one sentence and how serious it is. Click a row for the
  check's own page; **Back** returns to the table.
- A link to another guide opens it in Help. A link to anything else opens in your browser.

The guides are in English and are those of this build.

### What's new

What changed, release by release. The version you have is at the top with its areas, such as Wires or Panels: open an area to read its changes. The
releases before it are folded under **Earlier releases**. A link in a change opens its guide in Help, and **What comes next** at the top right opens
the roadmap in your browser.

### About ECAD

The version and the build, the day it was built, your system and screen, the language shown, the standard and the projects folder.

- **Copy details** copies the first five, to paste into a report. Nothing of your project and no folder is in it.
- **GitHub** and **Roadmap** open in your browser.
- **Licences**: the notices, and the licence of ECADCraft, of each font and of what it is built with. Click one to read it.

### Recent

The projects you made, opened or saved on this computer, the one last worked on first. Each row has a small picture, the name,
the folder, the project number and customer, the latest revision issued (**no revision** when none was), and when you last worked on it, in your own time (`Today 08:10`, `30-Nov-2026 14:20`). Opening a project to look at
it does not change that time; changing something in it does.

- **A click** picks a project, and its card at the right shows a large picture of **the page it was left on**, how many pages it
  has, and its checks as they were then. **A double click** opens it. It opens at that page.
- **Carry on drawing** opens the project, or goes back to it when it is open. **Open at its checks** opens it at
  Release ▸ Checks.
- **Rename…** gives the project another name. A project is called what its file is, so the file gets the name too, in the folder it
  is in. The star and the picture stay. An open project is closed for it and opens again. ECAD refuses a name that is taken, a project
  that is open in another window, and one with work that is not in its file yet: open that one first. The
  [daily copies](recovery.md#daily-copies) made under the old name are not offered for the new one.
- **Project properties** opens the project at **Settings ▸ Project**: its title, number, customer and the rest.
- **Use as template** starts a new project from it ([Use as template](#use-as-template)).
- **A right-click** on a row has these too.
- **The star** keeps a project at the top. Fifty projects are listed; when there are more, the oldest without a star goes.
- **Show in its folder** opens the folder of the file. **Take off this list** takes the project and its picture off Home. The
  project itself is not touched.
- **File not found:** the file was moved or renamed, or its drive is away. **Find the file…** lets you show ECAD where it is now;
  ECAD looks whether it holds the same project, and the star and the picture stay with it. A file that holds another project is
  refused. When ECAD has [daily copies](recovery.md#daily-copies) of it, **Open a daily copy…** shows them.
- **Tidy the list…**, under the list, looks for the file of every project on it. It names those whose file is not there and, after
  **Are you sure?**, takes them off the list with their pictures. A project on a drive that is not connected counts too, so connect
  the drive first to keep it. A project whose drive does not answer stays, and no project file is touched.
- **Work to put back:** ECAD stopped, for example in a power cut, before all your work on a project was in its file. A line above
  the list names it, and **Open it** puts back what was kept ([Recovery](recovery.md)). When some of it cannot be read, the line
  says so, and opening the project says what was put back.

- **Projects with no file yet:** a line above the list names each project ECAD stopped with before it had a file, by its title
  and when you last worked on it. A click on the name opens it and gives it a file. The cross beside it lets go of it, after
  **Are you sure?**: it is not offered again. The cross at the end closes the line until ECAD next starts.

The list and the pictures are kept with ECAD's own settings on this computer, never in a project file: the pictures are in
`pictures` in the settings folder, which only you can read. Home opens no project to draw them, so a picture, a project number, a
customer and a revision are as they were the last time the project was open here. A project not opened since ECAD notes them shows none.

### Samples

Example projects that come with ECAD: for now the demo, a small control panel. When there are none on this computer, the view says so.

- **Open** shows the sample to look round in. It is read-only: nothing in it changes, and the window says it is a sample.
- **Use** makes a project of your own from it. It asks a name and a folder, as New project does, and opens the new project. That
  project's history starts there; the sample stays as it was. What it has of the sample is what a project has of its
  [template](#use-as-template). While a sample is open, **Use this sample** in the bottom bar and in the Project panel does the same.

A sample you look at is not put on the Recent list. A project you make from one is.

### Use as template

For a job like one you have drawn before: a new project that starts from that one. It is not the same project again. What was
drawn and set comes along, and what was true of that job only starts empty.

1. On Home, right-click the project and choose **Use as template**, or use the button of that name on its card. With the project
   open, it is in the **File** menu. In **New project** you can also choose it at **Starts from**, beside an empty project and the
   samples.
2. Give the new project a **Name**, and what you know of the new job: its project number, customer, site and the rest.
3. **Create**.

| Kept | Starts empty |
| --- | --- |
| The pages with their titles, folders and backgrounds, the title blocks and images | The title, project number, drawing number, customer, site and status |
| The devices with their tags, parts and links, the wires with their numbers, the cables, terminal strips and connectors | The history, with its branches and checkpoints |
| The PLC and its channels | The revisions, and the revision clouds on the pages |
| The panel layout, with its enclosures and loose parts | Each **Order qty** you typed |
| The locations and functions | The checks you ignored |
| The settings, the standard, the project's own styles and symbols, and the logo | The values of your own fields, on every kind of object and in the title block. Their names stay |
| The company, unless you type another, and the cover's notes | The link to a 3D model |
| The output sets, the reports and the tests of the simulation | The results of the tests |

- **The other project is only read.** It stays as it is, also when it is open, here or in another window. Work of its that is not in
  its file yet comes along. When some of that work cannot be read, ECAD says so and makes no project: open the other one first.
- **A large project takes a while.** A window says what is being done meanwhile, and **Cancel** ends it: no project is made. Then,
  or when the project cannot be made, **New project** is open again with everything you typed.
- **The next number** of a tag follows the highest that is drawn, not the highest that was ever used.
- **A text you drew on a page or in a title block's own layout** is part of the drawing, so it is kept. Look there for the old
  customer's name.
- A project with no file yet cannot be used as template: change something in it first, so that it gets one.

## New, open, close

All of these are in **File** in the title bar; New and Open are on Home too. **File** also has **Release**
and **Settings**.

| Item | Does |
| --- | --- |
| **New project** | Asks a **Name** and a **Folder**, then makes the project and its file there, *name*`.ecadproj`, on **Create** or Enter in the name. Left as the dialog offers it, the project gets its file at the first change ([Saving](saving.md#a-new-project)). A name that is taken gets a number (`Panel 2.ecadproj`); the folder offered is the one in **Settings ▸ Folders and copies**. **Starts from**: an empty project, a sample, or a project of yours used [as template](#use-as-template). **Standard**, for an empty one: the built-in IEC, or a copy of another project's standard (pick its `.ecadproj` file; the copy is the new project's first change, and brings the company's incoming supply with it: [Wires](wires.md), "The potentials table"). **Drawings in** is the language printed on the pages ([Drawing language](pages.md#drawing-language)): English, German or French, or the one that comes with the other project's standard, the sample or the template. It has nothing to do with the language ECAD is shown in. **Project number**, and under **More** the customer, site, company, drawing number and **Drawn by**, go into the title block; each can be left blank and typed later in **Settings ▸ Project**, and **Drawn by** is of the first revision, in Release ▸ Revisions. An open project is closed first, as **Close project** does |
| **Open project…** | Shows the system's Open dialog; the open project stays open until you choose a file, and is then closed first. **Cancel** keeps it. The file is read in the background: Home says **Opening** and its name until it is open, and the window stays responsive |
| **Save As…** | Shows the system's Save dialog (it can make a new folder and asks before replacing a file) and makes the new file while you go on drawing. The bottom bar says **Copying to** and the name, then **Saved as** and the name; from then on you are in the new file. What you draw while it copies goes into the new file; the old one stays as it was when you chose Save As. See [Saving](saving.md), "A copy" |
| **Use as template** | Asks for a new project that starts from the open one ([Use as template](#use-as-template)) |
| **Close project** | Writes what is left into the file and closes, with nothing to answer. Home shows again |

A project file (`.ecadproj`) dropped on the window opens in place of the open project, which is closed as **Close** does: its
changes are in its own file already, so nothing is asked. Of several files the first project opens. Any other file changes
nothing, and the command line says so.

The window title names the open project: `Panel A – ECAD` (`Untitled` until
you name it).

From the command line: `ecad-desktop <project.ecadproj>` opens a file at start;
`ecad-desktop` alone starts on Home.

**The file dialogs** are the system's own, as in any desktop program: Open, Save As, and **Choose…** beside
every path you give (Publish, the Release dialog, Panels ▸ 3D, New project, Export CSV, PLC tag tables, rating
tables, title-block DXF files, a standard copied from another project). A path is shown as a value beside its
**Choose…**; you choose it, you do not type it. Each dialog starts in the folder of the path it replaces (or the
folder for new projects) and fills that path in. Where the system cannot show its dialog (some Linux desktops
without a file-chooser portal), the message says so, and from then on paths are typed: ECAD's own path dialog
asks for Open and Save As (type a path and press Enter), and the path fields take typing. `.ecadproj` is added when
missing, and a name with another ending is refused in words. In its **Open project…** the `.ecadproj` files of the folder in the path are listed below it: click one to
open it, or type another folder (ending in `\` or `/`) to list that one.
`~/` and `~\` mean your home folder (on Windows your user profile). New projects go in
**ECADCraft in your Documents folder** on every system, and the first project made there creates it.
**Settings ▸ Folders and copies ▸ New projects** sets another folder, for this computer. While that one is not there, for
example with its drive away, New project asks for a folder. No other missing folder is created: saving into one fails with a message and
writes nothing. On Windows, names Windows reserves (`CON`, `NUL`, `COM1`…) and drive-relative
paths such as `C:demo` are refused.

**There is no Save.** Your work goes into the file by itself, and the left of the bottom bar shows how it is kept
([Saving](saving.md)).

**The file's time changes on open and close**, even with no edit. The project's database marks the
file as in use while it is open and clears the mark when it closes; that touches the file, but
nothing of the project changes.

**Undo history is kept.** After reopening, Ctrl+Z steps back through the edits of earlier sessions.

## Locks and a second window

Opening a project takes a writer lock, a file `<name>.ecadproj.lock` beside it. It is normal; leave it.
Closing the project (or the program) cleanly deletes it. A lock file still there when nothing has
the project open was left by a crash.

- A second window (or a second program) opening the same file gets it **read-only** and says that
  another window has it open. Nothing it changes goes into that file; Save As makes a copy under another name.
- If the program is killed or crashes, the next open takes the leftover lock over. The
  edits that were not in the file yet are put back from the recovery journal, and ECAD says how many ([Recovery](recovery.md)).
- Right after the other session ends (notably on Windows), the lock can take a moment to be
  released: open again shortly.
- A file replaced or deleted behind an open project is detected, and ECAD does not write to it
  ([Saving](saving.md), "When the file cannot be written").

## Read-only projects

A project opens read-only, with the reason, when:

- another window has it open (above);
- no writer lock can be taken at all (for example the folder cannot be written); this is not
  reported as another window;
- the file itself cannot be written (a read-only file, or one you may not change);
- the file is damaged: it is kept exactly as it is ([A damaged file](#a-damaged-file));
- it is a sample opened to look at ([Samples](#samples)): here nothing can be changed, and **Use this sample** takes the place
  of Save As;
- it holds words this build does not know;
  the message names the word, the setting and where it is.

On any other read-only project edits still work in memory. Save asks for another file name, so Save As
keeps your work in a new file and leaves the original untouched.

A project does not open at all, and the file is kept as it is, when:

- it was saved by an older or a newer ECAD in another file version: each ECAD opens only files of its own version, and
  the message says which it is ("it was saved by an older ECAD in file version 12, and this ECAD opens only file
  version 13"). Open it with the ECAD that saved it
  ([File format](../reference/file-format.md));
- it is so damaged that nothing of the project in it can be read. Open a copy of it: from a backup, or from OneDrive's
  version history if its folder is in OneDrive. ECAD makes no backups of its own, so keep a copy of your projects.

### A damaged file

When nothing in the file can be read, or a part of it is lost, ECAD offers its [daily copies](recovery.md#daily-copies) of the
project, if it has any.

A file can lose a part, for example to a bad disk sector. ECAD then opens it read-only at the newest state it can prove, and
says which one that is:

> Opened read-only: the file is damaged and is kept as it is; this is the project as it was on (date and time), without
> the 3 changes after it. Save As makes a sound new file from it.

- Often nothing is missing, and the sentence says **with every change that was saved**.
- When the file no longer says how many changes there were, the sentence says that this is not known.
- When the branch you had open cannot be read, another one is shown, and the sentence names it.
- When the kept DXF of a [background](background-drawing.md) is lost, the sentence names its page. The new file is made without that background.
- When a picture is lost, the sentence names it. In the new file its place on the page is kept, and **Replace** in
  Library ▸ Images puts the picture back.
- **Save As** first, then compare the new file with your last print or backup. The damaged file is never changed.
- The new file has the history, branches and named versions when all of them can be read. Otherwise it holds the drawing
  alone, and the command line says so.

ECAD checks the drawing as it opens the file, and the whole history in the background after that, so on a large project damage
to the history is said some seconds after the project is shown.

## Where to keep projects

Keep projects in a local folder: on an NTFS drive on Windows, in your home folder on Linux and under WSL. Other places are unverified, and file locking and the save guarantees are
not known to hold there: FAT and exFAT drives (USB sticks), ReFS (including Dev
Drives), OneDrive folders (Documents is one when OneDrive backs it up: set another folder in Settings), Windows drives under `/mnt` in WSL, and macOS.

A **network drive** (a Windows share) can be used, but is not proved yet with two computers on a real server: keep a copy
elsewhere. What ECAD does when the drive goes away and comes back is in [Saving](saving.md), "When the file cannot be
written".

## The pages of Settings

The **File** menu has one entry for each place: **Settings** holds the project's facts and settings, and
the revisions are in **Release ▸ Revisions** and in History.

**File ▸ Settings**, the gear in the title bar and the standard's name in the bottom bar open Settings: a floating panel over the
workspace, the same size and frame as Home, with the workspace dimmed behind it. Esc (in a text box, the first Esc leaves the box) or
**Back to Draw** leaves it, with the workspace, page and selection as they were. It opens at the page you left, also after ECAD is
started again: at **Project** the first time, and at **Look** when no project is open and that page is one of the project.

Its list has two halves, and each setting is on one page:

| This project, saved in its file | What it holds |
| --- | --- |
| **Project** | Project title, project number, drawing number, customer, site, company and status, the default function and location, other properties and the way to the functions and locations ([Locations](locations.md)); below them a picture of the title block of the page shown ([Title blocks](pages.md#title-blocks)) and the logo |
| **Standard** | The standard the project starts from, the [drawing language](pages.md#drawing-language) and the full list of defaults, read only: each opens the place where it is set ([Styles](styles.md)) |
| **Sheets** | The [frames](pages.md#frames) as pictures with their paper, columns and rows, borders and title blocks; then references and contact tables, page types and the cover ([Pages](pages.md)) |
| **Text and tags** | How texts look, how tags are written and the letter of each kind of device ([Devices](devices.md#tag-settings)) |
| **Wires and cables** | Tabs for wires, their numbers, their labels, cables, cable types and gland types ([Wires](wires.md#wire-settings)) |
| **Terminals and connectors** | What strips, their parts, their pages and connectors take unless one sets its own, and the connector types, a tab each ([Terminal strips](terminal-strips.md#accessories)) |
| **PLC** | Tabs for slots, channels, addresses and PLC part types ([PLC](plc.md)) |
| **Panel and power** | Tabs for the panel layout, power and heat, the current a wire may carry and volt drop, rating tables and the heat an enclosure loses ([Power](power.md)) |
| **Lists and release** | Tabs for revisions, the parts list, part types, report tables, and dates and what a print starts with ([Releases](releases.md)) |
| **Checks** | Which checks run, and the [required fields](checks.md#required-fields) |
| **Your own fields** | The names of the [user fields](properties.md#user-fields) |

| This computer, yours in every project | What it holds |
| --- | --- |
| **Look** | Language, themes, long lists and auto-collapse |
| **Drawing** | Join in line, the question after a cable, connection points, tool cards and the grid |
| **Folders and copies** | Where projects, their daily copies and the 3D link are kept, and [your settings in a file](#your-settings-in-a-file) |
| **Agent** | Whether an agent may connect, what it may do and in which folders, and what agents did lately ([Agent access](agent-access.md)) |
| **Keys** | Every key, and how to change it |

By keyboard: Up and Down move through the list, Enter opens a page.

- **A line** has a setting's name and what it changes at the left, its value beside that, and where the value comes from: **Built-in**,
  **Standard** or **This project**. A default is written as you change it: a choice when it is picked, a switch when it is flipped, a
  typed value when you leave its box or press Enter (Esc puts it back). Each is one step to undo. **Put back** takes the project's
  own value away; a click on where it comes from opens Standard at that default.
- **The project's own values** (the paper, columns and rows, the look of references, tags and texts, wire colours, the revision scheme and the details on
  **Project**) are saved in the same way: there is no Save or Cancel. A value that cannot be written stays as you typed it, with the reason
  under its line, and the others are written.
- **Restore this page's defaults**, at the top right of a page, takes off what the project sets on that page, so that the standard's values show. It
  asks first, with each value that changes as it is and as it will be, and is one step to undo. What you typed yourself stays: the project's details,
  what a letter stands for, parts, load groups, and the page types, styles and types you made. A revision scheme that is fixed stays too.
- A page with several subjects has a tab for each ([the sheets](pages.md#settings-of-the-sheets)).
- **Fine measures** are at the foot of a page, folded under **More** and **Sizes**. A table of styles opens from its line
  ([Styles](styles.md#style-catalogues)).
- **Search settings**, at the top of the list, finds a setting by its name, what it changes or its key; also each check, each field that can be
  required, and each key by what it does or what you press. A click, or Enter for the first, opens its page at that line, ready to type in
  or to switch.
- What is set where it is used is not in the list: the watermark, the print date and which clouds print are in **Publish**, and the potentials and
  wire types in **Wiring**. The symbol sources are in **Library ▸ Symbols**.
- On **Project**, **People and approval** is folded until it is clicked: nothing in it works yet.
- **Settings ▸ Keys** lists every key, grouped, in pages; a key found by the search turns to its page: name, its key caps, and **Change**, **Add** (a second key) and
  **Reset**; a key that cannot change says **Fixed**. **Restore this page's defaults**, in the title row, gives every key its default again, and
  **Undo** beside it takes that back until you change a key or close ECAD. The changes are kept for this computer in `keys.json` in the settings
  folder, which you can edit too.
- **Settings ▸ Folders and copies** has the number of days a project's [daily copies](recovery.md#daily-copies) are kept
  and their folder, the folder for new projects and [the folder for the 3D link](panel-3d.md#the-folder-for-the-3d-link), for this computer.
- **Settings ▸ Look ▸ Lists ▸ Long lists** (`ui.longlists pages|scroll`, kept for this computer): **Pages** (the
  default) shows as many rows as fit with a page bar under them (`‹ 1 2 3 ›`, "Page 2 of 5"); PgUp and PgDn turn a
  page while the pointer is over the list, the arrows still move the selection a row at a time, and a selection or search
  that lands on another page turns to it, as does a row you go to from elsewhere. **Scroll** shows one scrolling column. It applies to every list; printed pages
  are not affected.
- **Settings ▸ Standard**: pick a default in the list and the right side shows it as Properties does: its name, what it
  is, and where its value comes from, level by level.
- **Settings ▸ Drawing** has **Join in line** and **Up to**: how far a symbol you place looks
  for free connection points to be wired to ([Wires](wires.md)). **Ask after a cable is drawn** there turns the questions of
  the tool card on a new cable on and off ([Cables](cables.md#make-a-cable-with-a-slash)).
- **Settings ▸ Look ▸ Interface language** picks the language of the whole interface: Auto (this
  computer's language when ECAD has it, else English), English, Français or Deutsch. It changes at once, with
  no restart, and the project is not touched: what it prints follows its own
  [drawing language](pages.md#drawing-language). `ui.language auto|en|fr|de` in the Text panel's Commands tab does
  the same. The French and German are first drafts that no one has checked yet; any text without a
  translation shows in English. The Checks list's kinds and counts and the History steps follow the language; a check
  that says a sentence of its own (a connector's halves, a rating's values) and the names a person typed stay as
  written.

## Your settings in a file

**Settings ▸ Folders and copies ▸ Your settings in a file** takes your own settings, the pages under **This computer**, to another
computer.

1. Tick what goes in the file: **Look**, **Drawing**, **Folders and copies**, **Agent**, **Keys**. **Save to a file…** asks
   where, and writes them to one text file (`ecad-settings.json` unless you give another name).
2. On the other computer, **Take in from a file…** asks for the file, reads it and lists what it holds. Tick what to take in, then **Take in**. It replaces what
   is set there. **Cancel** changes nothing.

- **Folders and copies** and **Agent** are not ticked until you tick them, for saving and for taking in: they name folders of one
  computer, and say what an agent may do. When a folder in them is not on this computer they can't be ticked, and the folder is named.
- **Agent** takes in what an agent may do, its folders and the port. It never turns agent access on.
- A file that is damaged, comes from a newer ECAD or has a value ECAD can't use is refused, and nothing is taken in.
- The file never holds your recent projects, the window's place, the views of a project, or an agent's access code.

## What is kept outside the project

Kept per person on this computer, never in the `.ecadproj` file: the window's size and place, the
panels and each page's zoom, the theme with your default light and dark ones, language and scale, symbol drafts, and which
cables are shown as fans ([Cables](cables.md#remembered-views)).

## Limits

- One project at a time. Only `.ecadproj` projects are saved.
- `saveas {"path": …}` in the command window saves only into a folder that already exists; only
  the dialog creates the default folder.
- No conversion between file versions, and no checkpoints.
