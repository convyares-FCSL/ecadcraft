# History, checkpoints, branches and merge

Every change to a project is a step in its history, kept in the project file. Look at any earlier state, go back to it, mark it, or try an idea on a
branch and merge it back. Nothing in the history is ever deleted: going back is a new step that Undo takes back.

| To | Do this |
| --- | --- |
| See what changed, when and by whom | [Open the History panel](#open-the-history-panel) |
| See or bring back the project as it was | [Look at an earlier state](#look-at-an-earlier-state) |
| Name a state to come back to | [Mark a checkpoint](#mark-a-checkpoint) |
| Try something without touching the project | [Work on a branch](#work-on-a-branch) |
| Bring the branch into the project | [Merge a branch into main](#merge-a-branch-into-main) |

Issuing a **revision** is in [Releases](releases.md). A project with no file yet has no branches or checkpoints: **Save As…** first.

## Open the History panel

Click the header of **History**, the last panel at the left of the page, or the revision in the bottom bar. It has, from the top:

- **The pending revision**, with **Release B…** and **Compare** ([Releases](releases.md)).
- **Branches**: the one you are on first ("you are here"), then the others with how many steps ahead they are, **Merge** and **New branch**. **Show
  merged and archived** lists those too.
- **Changes**: the steps of every branch, newest first, by [day](#the-days).
- **Revisions and checkpoints**, newest first. **Show older checkpoints** reads more.

Select a change and what it changed on the page is outlined in blue, with its author.

## Look at an earlier state

1. Select a change or a checkpoint.
2. Press **Show**. The Page browser lists the pages as they were, to look at only. **Back to current** ends it.

- **Restore…** makes the project as it was there. It asks first, with how many objects change and on which pages. It is one new step, and Undo takes
  it back.
- **Branch from here…** starts a [branch](#work-on-a-branch) at that point.
- **Back to the start of this session** (under **Changes**) restores the project as it was when you opened it.

While an earlier state is shown nothing can be changed, by you or by an agent; only **Restore…** works, and closes the view. A revision reopened from
Release ▸ Revisions is the same. `Project created` is before the first page, so nothing goes back to it: for the project as created pick its first
change, `New project`.

## Mark a checkpoint

1. Choose **Mark a checkpoint** in the History panel's **…** menu.
2. Type a **Name** and, if you like, a **Description**, and press **Create**.

It marks the project as it is now, and is in the list from then on. Undo takes it away.

## Work on a branch

1. Press **New branch**, or **Branch from here…** on a selected change.
2. Type a **Name**, leave **Switch to the new branch** ticked and press **Create**.

The window title and a **branch bar** at the top of the left panel name the branch you are on.

- **Switch:** double-click a branch. What you changed is saved first. Undo works on each branch's own steps, and a project reopens on the branch you
  last used.
- **Rename** and **Archive** are on its right-click (**F2** renames). An archived branch is hidden until **Show merged and archived**; **Reopen
  branch** brings it back.
- **Revisions are issued on main only.** On a branch the Revisions window offers **Merge into main…** and **Switch to main**.

## Merge a branch into main

1. Click **Merge into main…** in the branch bar, or **Merge** on the branch's row.
2. Read the dialog: where the branch started, any revision issued since, and each change. Leave **Close branch** ticked to close it.
3. Choose for each [conflict](#choose-for-each-conflict), if there are any.
4. Press **Merge**. The project shows main, with the branch's changes. Nothing is written before that: **Cancel** leaves everything as it was.

The merge is one step on main. A revision issued after it includes the merged changes.

**To undo it,** press Ctrl+Z right after: it asks first, and reopens the branch if the merge closed it. Redo merges again.

### Update a branch from main

On a branch, after main has changed, click **Update from main…** in the branch bar, then **Update**. It brings main's changes since the branch
started, or since the last update, in one step on the branch. Issued revisions are not changed. A later merge into main does not ask about them again.

## Choose for each conflict

When main and the branch changed the same value, the dialog lists it with both values: **Keep main**, **Keep branch** or **Edit** (type another). Some
offer other choices, such as **Bring it back**, **Leave unconnected**, or a new number for one side's device. Nothing is chosen for you: **Merge**
waits until every conflict has a choice. **Keep main for all** and **Keep branch for all** answer those still open.

- **A device's ratings** are one question, which names those that differ and shows them on each side: `-Q11 · Current setting range`, `6.3–10 A` on
  main and `4–6.3 A` on the branch. The side you keep gives all the ratings of that device; to have one from each, set it in Properties after the
  merge.
- **A part** merges field by field, and accessories one by one: a supplier set on main and a quantity set on the branch are both kept. Where one side
  chose another part and the other changed the supplier, the pack or the description of the old one, the dialog asks for the whole part, so an order
  number never ends up on the wrong part.

### One tag on both branches

A project never has two locations, or two functions, with one tag under the same parent.

- **Both branches added `+CP1`**, or one added it and the other renamed an entry to it: they are the same place, so the merge makes them one entry
  with the devices, pages and boxes of both, and says so under **After the merge**. What is under them is made one the same way. A description typed
  on both sides in one language, and not alike, is a conflict; in two languages both are kept.
- **Each branch renamed or moved another entry to `+CP1`:** these are two places, so it is a conflict. The side you keep has the tag; the other entry
  gets its old one back. To make them one after all, use **Merge into…** in Devices ▸ Structure.

### One panel on both branches

- **Each branch gave `+CP1` its own enclosure:** a location has one, so the conflict asks whose stays, with the size, the rails and the devices of
  each. The other goes with its layout, and its devices stay in the project, to be placed. Where each branch added the panel layout page of an
  enclosure that was there, it asks in the same way.
- **Each branch placed or moved one device:** the side you keep has the place.
- **Each branch put a device of its own in the same place:** the conflict names both. The one you keep stays. The other goes back to where it was
  before the branches parted; if it was not on the panel then, or its old place is taken, it comes off the panel, to be placed.

Two devices that one branch alone put in one place are not asked about: Checks lists them, as it does without a merge.

## How the list reads

### The days

**Changes** has a heading for each day with how many steps it has; the months before this one have one each. Click a heading to open or fold it.

- **Today** is open when you open the project, or the last day with steps. A day opens by itself when you go to a step in it, when you switch to a
  branch whose newest step is in it, and after a **Restore**.
- A day with more than 50 steps shows the newest 50, then **Show earlier changes**.
- **A merged branch** stands in the day it was merged, and its steps are not in that day's count. One that is not merged has its steps under their own
  days.
- The day is that of your computer's clock and time zone. The steps never leave their order: one made on a computer whose clock was behind stands
  under the day of the step before it, with its own date.

### The branches as lines

Beside **Changes** each branch has a line in a colour of its own, from the place it left to the place it came back. Main is the first; the one you are
on is thicker.

- **Where a branch left** has a row, `Option B starts here`. Double-click it to switch to the branch.
- **A merged branch is one row**, `Option B merged`, with how many steps came in, who merged it and when. Click it for its steps.
- **Update from main** draws a line from main to the step that brought main's changes in.
- **A folded day** has the lines through it, with a dot for each branch that has a step in it. A line that bends there is a branch that left or came
  back; a small loop is one that did both.

Within a day the steps of one branch stand together, so a row can be older than the row under it: read its time. With more than six lines side by
side, the rows past the sixth have a **»**.

### What a step says

What was done and what to: the tag of the device or cable (`Set tag: -K1`), or the page (`Wire on page 101`). A change over several of them says what
was done alone. An edit of the pending revision reads `Rev B: For approval`, an issue `Issue Rev B: For approval`, and an undo `Undo: <the change>`.

### Who made each change

**You**, for the person at the computer, or the agent's name in green. No name is stored for a person. An agent's steps in a row fold into one
(`claude-code · 14 changes · 20:31–20:44`); click it to see them. While that agent is connected the row offers **Undo session**; afterwards its steps
undo one by one like any others.

## Limits

- A branch merges into, and updates from, its parent only.
- The merge dialog has no picture of a page as on main or on the branch, and does not count the new Checks rows: look at Checks after the merge.
- A redo of a merge whose undo was saved in an earlier session merges again but leaves the branch open; close it from History.
- **Compare** takes issued revisions, not checkpoints. **Changes** cannot be filtered.
- Typed commands are in [Commands and scripts](scripts.md#history-and-branches).
