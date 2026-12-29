# History, checkpoints, branches and merge

Every change to a project is a step in its history, and the history is kept in the project file.
You can look at any earlier state, mark a named **checkpoint**, try an idea on a **branch**, and
**merge** it back. Nothing in the history is ever deleted: going back is a new step that Undo takes
back. ECAD uses the words checkpoint, revision, branch and merge (see the
[glossary](../reference/glossary.md)); issuing a **revision** is in [releases.md](releases.md).

Branches and checkpoints live in the project file: a project with no file yet says
`Branches live in the project's file, and it has none yet: use Save As.` and offers **Save As…**.

## Open the History panel

Click the header of **History**, the last panel at the left of the page. Its pin keeps it docked; unpinned it floats over the drawing and closes when you
start drawing. The bottom bar's revision pill opens it too.

From the top down the panel shows:

- **The pending revision**: `Rev B* pending`, which revision it follows, what the checks found, a
  **Release B…** button (see [releases.md](releases.md)) and **Compare** (see [releases.md](releases.md)).
- **Branches**: the branch shown first ("you are here"), the other open branches with how many
  steps ahead they are and **Merge**, and **New branch**. Tick **Show merged and archived** to list
  those too, greyed.
- **Changes**: the steps of every branch under the day they were made, newest first, each with its author, time and branch,
  and the branches drawn as lines beside them (both below). A long list has pages.
- **Revisions and checkpoints**: issued revisions and named checkpoints, newest first. **Show older checkpoints**
  reads more.

## The days

**Changes** has a heading for each day with how many steps it has: **Today**, **Yesterday**, then the date. The months before
this one have one heading each. Click a heading, or press Enter on it, to open it, and again to fold it.

- **Today** is open when you open the project, or the last day with steps. The days before it are folded, a row each. A month
  opened shows its days, folded.
- A step under its day says the time alone. One made on another day than its heading keeps its date.
- **A day opens by itself** when you go to a step in it, when you switch to a branch whose newest step is in it, and
  after **Back to the start of this session** or another **Restore**. What is open stays so while the window is open; the
  project does not keep it.
- **A branch that is not merged** has its steps under their own days. **A merged branch** stands in the day it was merged, and
  its steps are not in that day's count: its own row says how many there are.
- A day with more than 50 steps shows the newest 50, then **Show earlier changes** with how many are left.

The day is that of your computer's clock and time zone. The steps never leave their order: one made on a computer whose clock
was behind stands under the day of the step before it, and none is after today. In either case it shows its own date.

## The branches as lines

Beside **Changes** each branch has a line in a colour and a column of its own, from the place it left to the place it came
back. Main has the first column. The branch you are on comes first, has the thicker line, and its newest step says
**you are here**.

- **Where a branch left** is a row of its own with the branch's name: `Option B starts here`. Double-click it to switch
  to the branch, or right-click it for the branch's menu, as in **Branches**.
- **A merged branch is one row**, `Option B merged`, with how many steps came in, who merged it and when. Click it, or press
  Enter on it, to open it: its steps stand under it in their own column. Click it again to fold it. What was merged into that
  branch is folded inside it.
- **A branch that is not merged** has its steps over the place it left.
- **Update from main** draws a line from main to the step that brought main's changes in.
- **A folded day or month** has the lines through it on its row, with a dot for each branch that has a step in it. A line that
  bends there is a branch that left or came back; a small loop is one that did both. Opening the day moves no line
  to another column.

Within a day the steps of one branch stand together, so a row can be older than the row under it: read its time. With more than
six lines side by side, the rows past the sixth have a **»** in place of a line.

## What a step says

A step says what was done and what to: the tag of the device or cable (`Set tag: -K1`), or the page (`Wire on page 101`). A
change over several of them says what was done alone. An edit of the pending revision says its number and its description
(`Rev B: For approval`) or the field typed (`Rev B, checked: JS`), and an issue reads `Issue Rev B: For approval`. An undo reads
`Undo: <the change>` and a redo `Redo: <the change>`.

## Who made each change

Every step has its author: **You** for the person at the computer, or the agent's name in green. No
name is stored for a person. An agent's consecutive steps fold into one row
(`claude-code · 14 changes · 20:31–20:44`); click it to see its steps. While that agent is still
connected the row offers **Undo session**; once the session has ended its steps undo one by one like
any others. Selecting a change outlines what it changed on the page, in blue, with its author.

## Mark a checkpoint

**Mark a checkpoint** (in the History card's **…** menu) opens **New checkpoint**: type a **Name** (`Checkpoint 1`
is offered) and, if you like, a **Description**, then **Create**. The checkpoint appears in the list; Undo takes
it away and Redo brings it back. Checkpoints are marked at the current state only.

Typed: `checkpoint {"name":"Before change"}`,
`checkpoint {"name":"Before change","description":"before the cable rework"}`.

## Look at an earlier state

Select a change or a checkpoint. Its details show what it is, on which branch, when and by whom, and
(for a checkpoint) the devices it changed. Then:

- **Show** opens that state read-only. A bar names it with **Back to current**; the Page browser lists that
  state's pages, and clicking one opens a read-only preview. While it is shown nothing can be changed, by you
  or by an agent: an edit, a drawing, an undo or redo is refused in words (`… is open read-only, so nothing
  was changed`) until **Back to current**. **Restore…** is the one change it takes: it closes the view and
  makes the project as it was there. A revision reopened from Release ▸ Revisions is read-only the same way.
- **Branch from here…** starts a branch at that point (below).
- **Restore…** makes the project on the branch shown as it was at that point. The question says how
  many objects change and on which pages, and that nothing is deleted from the history: it is one
  new step, and Undo takes it back. The row `Project created` is before the first page, so neither a Restore nor
  a branch goes there: for the project as created, select its first change, `New project` (`restore {"seq":1}`).

**Back to the start of this session** (under **Changes**, once something has changed) restores the project as it was
when you opened it, in the same way: one new step that Undo takes back.

Typed: `history {}` (more rows: `history {"limit":400}`), `steps {"limit":10}`,
`pointinfo {"checkpoint":"Before change"}`, `showpoint {"checkpoint":"Before change"}`, `closepoint {}`,
`restore {"checkpoint":"Before change","preview":true}` (the question only, nothing recorded),
`restore {"checkpoint":"Before change"}`, `restore {"opened":true}` (the start of this session).

## Work on a branch

- **New branch** (in Branches) or **Branch from here…** (on a selected point): type a **Name**,
  keep **Switch to the new branch** ticked, **Create**. Once a project has more than one branch, the
  window title (after the project's name) and the panel's branch bar name the branch you are on.
- **Switch**: double-click a branch, or right-click it ▸ **Switch to "…"**. What you changed on
  the branch shown is written first. Undo works on each branch's own steps.
- **Rename**: right-click ▸ **Rename branch…**, or press **F2** with the History panel shown.
- **Archive**: right-click ▸ **Archive branch…**. An archived branch is hidden until **Show merged
  and archived**; select it and **Reopen branch** to bring it back.
- A project reopens on the branch you last used.

On a branch other than main, a **branch bar** at the top of the left panel names it and offers
**Merge into main…** and **Update from main…**.

Revisions are issued on main only: on a branch, the Revisions window's **Issue Rev …** is disabled
with `Revisions are issued on main. Merge "<branch>" into main first.` and the window offers
**Merge into main…** and **Switch to main**.

Typed: `branch {"name":"Option B","from":{"checkpoint":"Before change"}}`,
`switchbranch {"branch":"main"}`, `renamebranch {"branch":"Option B","name":"Option C"}`,
`archivebranch {"branch":"Option C"}`, `reopenbranch {"branch":"Option C"}` (when another open
branch took the name, add `"name":"Option C (2)"`), `branches {}`.

## Merge a branch into main

1. On the branch, click **Merge into main…** in the branch bar (or **Merge** on the branch's row,
   or right-click it ▸ **Merge into main…**).
2. The dialog `MERGE "<branch>" INTO main` says that it switches to main, saving the branch first,
   and merges into it. It shows where the branch started (and any revision main issued since), a
   count such as `2 changes from the branch · page 3 · 0 conflicts`, and each change
   (`~ -K01 · Description "…" → "Pump 1"`, `+ Wire … added`). **Close branch** is ticked.
3. Nothing is written yet: **Cancel** leaves everything as it was.
4. **Merge**. The project shows main, and the command line says
   `"<branch>" was saved; now on main. Merged "<branch>" into main (2 changes).`
   When the file had every change of the branch already, it starts with `Now on main.` instead.
   **Changes** has a row `<branch> merged`.

The merge is one step on main. A revision issued after it includes the merged changes.

## Choose for each conflict

When main and the branch changed the same value, the dialog lists each conflict under
`CONFLICTS (n)`: what it is, the value on main and on the branch, and the choices **Keep main**,
**Keep branch** or **Edit** (type another value). Some conflicts offer other choices, such as
**Bring it back**, **Leave unconnected**, or renumbering one side's device. Nothing is preselected:
**Merge** stays disabled until every conflict has a choice. **Keep main for all** and **Keep branch
for all** answer every open conflict at once. A wire's length shows with its unit and its protection as
the device's tag, so two people who each changed one see both values.

A device's ratings are one question, which names those that differ and shows them on each side: `-Q11 · Current setting range`, `6.3–10 A`
on main and `4–6.3 A` on the branch. Where more than one differs, each side lists them all. The side you keep gives all the ratings of that
device; to have one from each, set it in Properties after the merge.

A part merges field by field, and accessories one by one: a supplier set on main and a quantity set on the branch are both
kept. Where one side chose another part and the other changed the supplier, the pack or the description of the old one, the
dialog asks for the whole part, so an order number never ends up on the wrong part.

### One tag on both branches

A project never has two locations, or two functions, with one tag under the same parent.

- **Both branches added `+CP1`**, or one added it and the other renamed an entry to it: they are the same place, so the merge
  makes them one entry with the devices, pages and boxes of both. Under **After the merge** the dialog says
  `+CP1 is on both branches: the merge makes one of the two.` What is under them is made one the same way. A description typed on
  both sides in one language, and not alike, is a conflict; in two languages both are kept.
- **Each branch renamed or moved another entry to `+CP1`:** these are two places, so it is a conflict. The side you keep has the
  tag; the other entry gets its old one back. To make them one after all, use **Merge into…** in Devices ▸ Structure.

### One panel on both branches

- **Each branch gave `+CP1` its own enclosure:** a location has one, so the conflict asks whose stays. Each side says its size,
  its rails and how many devices are on it. The other goes with its layout, and its devices stay in the project, to be placed.
  Where each branch added the panel layout page of an enclosure that was there, the conflict asks in the same way.
- **Each branch placed or moved one device:** `-K05 placed differently on both`. The side you keep has the place.
- **Each branch put a device of its own in the same place:** the conflict names both, the panel and the face, as in
  `-K05 and -K07 are in the same place on +CP1, plate`. The one you keep stays. The other goes back to where it was before the
  branches parted. If it was not on the panel then, or its old place is taken, it comes off the panel, to be placed.

Two devices that one branch alone put in one place are not asked about: Checks lists them, as it does without a merge.

## Update a branch from main

On a branch, after main has changed, click **Update from main…** in the branch bar. The dialog
`UPDATE "<branch>" FROM main` says it brings main's changes since the branch started (or since the
last update) into this branch, and that issued revisions are not changed. The sides are named `main`
and `this branch`; there is no Close box. **Update** records one step on the branch:
`Updated "<branch>" from main (…).` A later merge into main compares against that
update, so main's changes are not conflicts again.

## Undo a merge

Press `u` (or Ctrl+Z) right after a merge: it asks `Undo the merge?`, naming the branch and the
number of changes; if the merge closed the branch, the branch is reopened. **Undo merge** takes it
back; Redo merges again.

Typed: `merge {"from":"Option B","preview":true}` (the dialog's preview as JSON; records nothing and
works with an agent's writes off), `merge {"from":"Option B"}` (into its parent: switches there
first, saving; refused with each conflict's ID while one has no choice),
`merge {"from":"Option C","choices":{"<id>":"branch"}}` (each choice is `main`, `branch`, `loose`,
`bringback`, `renumber_branch`, `renumber_main`, `one` or `{"value":"text"}`; `"close":false`
keeps the branch open), `merge {"from":"main"}` on a branch (update from main), `undomerge {}`.

## Limits

- A branch merges into, and updates from, its parent only.
- The merge dialog has no preview of an object's page as on main or on the branch, and it does not
  count the new Checks rows: look at the Checks tab after the merge.
- A redo of a merge whose undo was saved in an earlier session merges again but leaves the branch
  open; close it from History.
- **Compare** takes issued revisions, not checkpoints.
- **Changes** cannot be filtered.
- Times are shown in local time; the file keeps UTC.
