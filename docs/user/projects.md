# Projects

A project is one file, ending in `.ecadproj`. It holds every page, device, wire and cable, the settings and the whole history. One project is open at
a time.

| To | Do this |
| --- | --- |
| Open a project you had before | [Recent](#recent) |
| Start a new one | [New, open, close](#new-open-close) |
| Start from a job like it | [Use as template](#use-as-template) |
| Look round in an example | [Samples](#samples) |
| Find a setting | [The pages of Settings](#the-pages-of-settings) |
| Take your settings to another computer | [Your settings in a file](#your-settings-in-a-file) |
| Know why a project is read-only | [Read-only projects](#read-only-projects) |

**There is no Save.** Your work goes into the file by itself ([Saving](saving.md)).

## Home

**Home** is the start page. It shows while no project is open. With one open, the house button in the title bar or **F12** shows it, and its cross,
Esc or the house button goes back.

- **At the left:** **New project** and **Open project…**, then **Recent**, **Samples**, **What's new** and **Help**. At the foot are **Settings**,
  **Report a problem…** ([Quick start](quick-start.md#reporting-a-problem)) and **About ECAD**.
- **Search projects**, top right, takes a name, folder, project number or customer.
- **After an update** a banner says which version you have now. **What's new** or its cross takes it away for good.

| Key | Does |
| --- | --- |
| **F1** | Help, at the guide of the workspace you are in |
| **F12** | Home, and back to the project |
| **F10** | Opens and closes the Agent panel |
| **F6** | Takes back control from an agent, or lets it go on |
| **Ctrl+1** to **Ctrl+9**, **Ctrl+0** | The workspaces, in the order of their list |
| **Ctrl+N**, **Ctrl+O**, **Ctrl+,** | New project, Open project, Settings |
| **Ctrl+Space** | Searches the commands |

### Recent

The projects you made, opened or saved on this computer, the one last worked on first. A row has a small picture, the name, the folder, the project
number and customer, the latest revision issued, and when you last changed something in it. Opening a project only to look does not change that time.

- **Click** a project for its card: the page it was left on, how many pages it has, and its checks as they were then. **Double-click** to open it at
  that page.
- **Carry on drawing** opens it. **Open at its checks** opens it at Release ▸ Checks, and **Project properties** at **Settings ▸ Project**.
- **Rename…** renames the project and its file, in the same folder. An open project closes for it and opens again. It is refused for a name that is
  taken, a project open in another window, and one with work not in its file yet: open that one first. [Daily copies](recovery.md#daily-copies) under
  the old name are not offered for the new one.
- **Use as template** starts a new project from it ([below](#use-as-template)).
- **The star** keeps it at the top. The list has fifty projects; the oldest without a star goes.
- **Show in its folder** opens the folder. **Take off this list** takes it off Home only; the project is not touched.

A right-click on a row has these too.

**When something is wrong**

- **File not found:** the file was moved or renamed, or its drive is away. **Find the file…** shows ECAD where it is now. A file that holds another
  project is refused. **Open a daily copy…** shows the copies there are.
- **Work to recover:** when ECAD stopped before all your work was in a file, for example in a power cut, a banner says of how many projects.
  **Go to Recover** shows them, and **Recover** is in the list at the left between **Recent** and **Samples** while there are any. Pick one: the card at
  the right has **Recover**, which opens it with the work put back ([Recovery](recovery.md)). A project that was never saved to a file gets one then, or
  is let go of with **Discard…**.
- **Tidy the list…**, under the list, takes off the projects whose file is not there. It names them and asks first. A drive that is not connected
  counts too, so connect it to keep them. No project file is touched.

The pictures and facts on Home are as they were when the project was last open on this computer.

### Samples

Example projects that come with ECAD: for now a small control panel.

- **Open** shows it to look round in. Nothing in it can be changed.
- **Use** makes a project of your own from it, and asks its name and folder. **Use this sample**, in the bottom bar while one is open, does the same.
  The new project has of the sample what it would have of a [template](#use-as-template).

### Reading Help

Help starts with nine topics. A topic opens at its first guide, and its other guides stand at the left.

- **On this page** lists the headings of the guide. Click one to go there.
- **Back** and **Forward** go between the pages you had open. **All topics** goes to the start.
- **Search:** type in Home's search box while Help is shown. Click a guide or a check in the list: it opens at the first place that has the words, and
  all of them are marked. The arrows at the top right go to the next place and the one before.
- **Checks** is one page: open a group for its checks, and click one for what it means.
- A link that is not to a guide opens in your browser.

The guides are in English.

### What's new

What changed, release by release, yours at the top. Open an area, such as Wires, to read its changes. The releases before it are under **Earlier
releases**. **What comes next** opens the roadmap in your browser.

### About ECAD

The version, the day it was built, your system and screen, the language, the standard and the projects folder.

- **Copy details** copies the first five for a report. Nothing of your project and no folder is in it.
- **GitHub**, **Discord** and **Roadmap** open in your browser. Discord is where to ask, show your work and suggest things; it is also in the **Help** menu.
- **Licences** has the notices and ECADCraft's own licence. Under them is everything the program holds from others: libraries, fonts and code. Pick one
  to read its licence and see where it is from. The same list is the file `licences.txt` beside the program. A program you built yourself has no list
  until `cargo xtask licences --write` makes it.

## New, open, close

These are in **File** in the title bar.

### Make a new project

1. Press **New project** (Ctrl+N).
2. Give a **Name** and a **Folder**. A name that is taken gets a number.
3. Choose what it **Starts from**: an empty project, a sample, or [a project of yours](#use-as-template).
4. Fill in what you know: **Project number**, and under **More** the customer, site, company, drawing number and **Drawn by**. All can wait: they are
   in **Settings ▸ Project**, and **Drawn by** is in Release ▸ Revisions.
5. Press **Create**. The project that was open is closed first.

- **Standard**, for an empty project: the built-in ISO, or a copy of the standard of another project, whose file you pick. The company's incoming
  supply comes with it ([The potentials table](wires.md#the-potentials-table)).
- **Drawings in** is the language printed on the pages: English, German or French ([Drawing language](pages.md#drawing-language)). It is not the
  language you work in.
- **If you change nothing in the box,** the project gets its file at the first change ([Saving](saving.md#a-new-project)).

### Open, copy and close

| Item | Does |
| --- | --- |
| **Open project…** | Asks for the file. The open project is closed only once you have chosen |
| **Save As…** | Makes a new file with the whole history, and you go on in that one. You can draw meanwhile ([Saving](saving.md#a-copy)) |
| **Use as template** | Starts a new project from the open one |
| **Close project** | Writes what is left into the file and closes. Nothing is asked |

- **Drop a project file on the window** to open it in place of the open one. Of several, the first opens.
- **Undo goes on** after you close and reopen: Ctrl+Z steps back through the changes of earlier days.
- **The file's date changes** when you open and close a project, even with no change in it. Nothing of the project is different.

### Where new projects go

In **ECADCraft** in your Documents folder, until you give another folder in **Settings ▸ Folders and copies ▸ New projects**. When that one is not
there, for example with its drive away, New project asks. ECAD makes no other folder that is missing: writing into one fails and says so.

Files are chosen in the Open and Save boxes of your system. Some Linux desktops have none: ECAD says so, and you type the path. `~/` is then your home
folder.

## Use as template

For a job like one you have drawn before. What was drawn and set comes along; what was true of that job only starts empty.

1. On Home, right-click the project and choose **Use as template**. For the open project it is in **File**. In **New project** it is under **Starts
   from**.
2. Give the new project a **Name**, and what you know of the new job.
3. Press **Create**.

| Kept | Starts empty |
| --- | --- |
| The pages with their titles, folders and backgrounds, the title blocks and images | The title, project number, drawing number, customer, site and status |
| The devices with their tags, parts and links, the wires with their numbers, the cables, terminal strips and connectors | The history, with its branches and checkpoints |
| The PLC and its channels | The revisions, and the revision clouds on the pages |
| The panel layout, with its enclosures and loose parts | Each **Order qty** you typed |
| The locations and functions, the company and its notice | The checks you ignored |
| The settings, the standard, the project's own styles and symbols, and the logo | The values of your own fields, on every kind of object and in the title block. Their names stay |
| The company, unless you type another, and the cover's notes | The link to a 3D model |
| The output sets, the reports and the tests of the simulation | The results of the tests |

- **Look for the old customer's name** in texts drawn on a page or in a title block's own layout. They are part of the drawing, so they are kept.
- **The other project is only read,** also when it is open. Work of it that is not in its file yet comes along. When some of that cannot be read, no
  project is made: open the other one first.
- **Tags** go on from the highest that is drawn, not the highest ever used.
- **A large project takes a while.** **Cancel** ends it, and **New project** is open again with all you typed.
- **One with no file yet** cannot be used: change something in it first.

## Read-only projects

ECAD says why a project is read-only:

- another window or program has it open;
- its folder cannot be written, or the file is protected;
- it is from an [older version](#a-project-from-an-older-version) and could not be brought up to date in its folder;
- the file is [damaged](#a-damaged-file);
- it is a [sample](#samples): there nothing can be changed at all;
- it holds something this version of ECAD does not know. The message names it and says where it is.

You can still draw in the others, and **Save As…** keeps your work in a new file. The first file stays as it was.

### Two people, one project

The second to open it gets it read-only. While a project is open, a file `<name>.ecadproj.lock` stands beside it: leave it there. It goes when the
project closes.

- **After a crash** the lock is left behind. The next to open the project takes it over, and gets back the work that was not in the file
  ([Recovery](recovery.md)).
- **Just after the other closes,** Windows can take a moment to let go: open it again shortly.
- **A file replaced or deleted** while it is open is noticed, and ECAD does not write to it ([Saving](saving.md#when-the-file-cannot-be-written)).

### A project from an older version

ECAD brings it up to date as it opens, and a message says so. Nothing in it is lost: pages, history, branches and releases are all there.

- **The file as it was is kept beside it,** with the version that saved it in its name: `Pump (as saved by ECADCraft 0.6.0).ecadproj`. Delete it when
  you no longer need it.
- **The older ECADCraft no longer opens the new file.** Somebody who still has that version can go on with the copy, but the two are not joined again.
- **When nothing can be written,** because the disk is full, the folder is protected or somebody else has the project open, you see the project
  read-only and its file stays as it was. **Save As…** makes a new file of it, or open it again when there is room.
- **What opens later** is in [what a project file holds, and what we keep](../reference/what-the-file-keeps.md).
- **When an older file is damaged,** ECAD does not change it and does not open it. Open it with the version that saved it, use **Save As…** there, and open
  the new file here.

### A project that does not open

The file is kept as it is, when:

- **it is from before the first public release.** The message says which ECADCraft saved it. Only that one opens it;
- **a newer ECADCraft saved it.** It can hold things yours does not know, and a drawing shown without them could be wrong, so nothing of it is shown.
  Open it with that version or a later one;
- **nothing of it can be read.** Open a [daily copy](recovery.md#daily-copies), your backup, or an earlier version from OneDrive.

### A damaged file

A bad spot on a disk can lose a part of a file. ECAD opens the project read-only at the newest state it can prove, and says which:

> Opened read-only: the file is damaged and is kept as it is; this is the project as it was on (date and time), without the 3 changes after it. Save
> As makes a sound new file from it.

1. Read the message. Often nothing is missing, and it says **with every change that was saved**. It also says when it cannot tell how many changes are
   missing, or shows another branch than the one you had open.
2. Use **Save As…** to make a sound file. The damaged one is never changed.
3. Compare the new file with your last print or backup. ECAD also offers its [daily copies](recovery.md#daily-copies), if there are any.

- **A lost [background drawing](background-drawing.md)** is named with its page, and is not in the new file.
- **A lost picture** is named. Its place on the page is kept: **Replace** in Library ▸ Images puts it back.
- **The history,** branches and named versions are in the new file when all of them can be read. Otherwise it has the drawing alone, and ECAD says so.
- On a large project, damage to the history is said some seconds after the project is shown.

## Where to keep projects

- **On a drive of your own computer:** an NTFS drive on Windows, your home folder on Linux.
- **A network drive** (a Windows share) can be used, but is not proved yet with two computers on a real server: keep a copy elsewhere.
  [Saving](saving.md#when-the-file-cannot-be-written) says what happens when the drive goes away.
- **Not tried:** USB sticks (FAT, exFAT), ReFS and Dev Drives, OneDrive folders, Windows drives under `/mnt` in WSL, and macOS. The lock and the safe
  writing may not hold there. When OneDrive backs up your Documents folder, set another folder in Settings.

ECAD keeps [daily copies](recovery.md#daily-copies) on the same computer. They are not a backup: keep a copy of your projects somewhere else too.

## The pages of Settings

Open Settings with **File ▸ Settings**, the gear in the title bar, or the standard's name in the bottom bar. Esc or **Back to Draw** leaves it, with
your page and selection as they were. It opens at the page you left.

Its list has two halves, and each setting is on one page:

| This project, saved in its file | What it holds |
| --- | --- |
| **Project** | Project title, project number, drawing number, customer, site, company, the company's notice and status, the default function and location, other properties and the way to the functions and locations ([Locations](locations.md)); below them the title block of the page shown, as it prints, with what you type ([Title blocks](pages.md#title-blocks)) and the logo |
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

### Change a setting

1. Type its name in **Search settings**, at the top of the list. It also finds what a setting changes, each check, each field that can be required,
   and each key by what it does or what you press.
2. Press Enter, or click the line you want. Its page opens at that line.
3. Pick, flip or type. A typed value counts when you leave its box or press Enter; Esc puts the old one back.

- **Each line** has the setting's name, its value, and where the value comes from: **Built-in**, **Standard** or **This project**. A click on that
  opens Standard at the setting. **Put back** takes the project's own value away.
- **No Save, no Cancel.** Each change in the project's half is one step of undo. A value that cannot be written stays as you typed it, with the reason
  under it.
- A page with several subjects has a tab for each ([the sheets](pages.md#settings-of-the-sheets)).
- **Sizes and rare settings** are at the foot of a page, folded under **More** and **Sizes**. A table of styles has a tab, or opens from its line
  ([Styles](styles.md#style-catalogues)).
- **Restore this page's defaults**, at the top right, takes off what the project sets on that page. It asks first, with each value as it is and as it
  will be, and is one step of undo. It leaves what you typed or made yourself: the project's details, what a letter stands for, parts, load groups,
  page types, styles and types, and a revision scheme that is fixed.

Some things are set where they are used: the watermark, the print date and which clouds print in **Publish**, potentials and wire types in **Wiring**,
and the symbol sources in **Library ▸ Symbols**.

### Settings of this computer

- **Settings ▸ Keys** lists every key: **Change**, **Add** a second one, or **Reset**. One that cannot change says **Fixed**. **Restore this page's
  defaults** gives every key its default again, and **Undo** beside it takes that back until you change a key or close ECAD.
- **Settings ▸ Folders and copies** has the number of days [daily copies](recovery.md#daily-copies) are kept and their folder, the folder for new
  projects, and [the folder for the 3D link](panel-3d.md#the-folder-for-the-3d-link).
- **Settings ▸ Look ▸ Lists ▸ Long lists:** **Pages** (the default) shows as many rows as fit, with a page bar under them; PgUp and PgDn turn the page
  while the pointer is over the list. **Scroll** shows one long column. Printed pages are not affected.
- **Settings ▸ Look ▸ Interface language** is Auto (your computer's language when ECAD has it, else English), English, Français or Deutsch. It changes
  at once. The French and German are first drafts that no one has checked yet; a text without a translation shows in English. The project prints in
  its own [drawing language](pages.md#drawing-language).
- **Settings ▸ Drawing** has **Join in line** and **Up to**: how far a symbol you place looks for connection points to be wired to
  ([Wires](wires.md)). **Ask after a cable is drawn** turns the question on a new cable on and off ([Cables](cables.md#make-a-cable-with-a-slash)). **Calculation step** makes a
  simulation lighter on a slow computer ([Simulation](simulation.md#when-the-computer-cant-keep-up)).

## Your settings in a file

**Settings ▸ Folders and copies ▸ Your settings in a file** takes your own settings, the pages under **This computer**, to another computer.

1. Tick what goes in the file: **Look**, **Drawing**, **Folders and copies**, **Agent**, **Keys**. Press **Save to a file…**.
2. On the other computer press **Take in from a file…**, choose the file and tick what to take in.
3. Press **Take in**. It replaces what is set there. **Cancel** changes nothing.

- **Folders and copies** and **Agent** are not ticked until you tick them: they name folders of one computer, and say what an agent may do. When a
  folder in them is not on this computer they can't be ticked, and the folder is named.
- **Agent** never turns agent access on.
- A file that is damaged, comes from a newer ECAD or has a value ECAD can't use is refused, and nothing is taken in.
- The file never holds your recent projects, the window's place, the views of a project, or an agent's access code.

## What is kept outside the project

Kept for you on this computer, never in the project file: the list and pictures of Home, where the window and panels stand, each page's zoom, the
theme, language and scale, unfinished symbols, and which cables are shown as fans ([Cables](cables.md#remembered-views)).

## Limits

- One project at a time.
- A project from before the first public release can only be opened with the ECADCraft that saved it.
- What can be typed is in [Commands and scripts](scripts.md#projects-and-settings).
