# Revisions and release

A **revision** (Rev A, Rev B…) marks the project as issued: the title blocks show it, the revision table records it, and the project as it was then
can be opened at any time. A **release** does it in one go: it checks the project, issues the pending revision and writes a folder you can send, with
the PDF book and every list.

| To | Do this |
| --- | --- |
| Check, issue and write the folder to send | [Release](#release) |
| Issue a revision with no folder | [Issue without a folder](#issue-without-a-folder) |
| Correct a small mistake after an issue | [Re-issue the latest revision](#re-issue-the-latest-revision) |
| See what changed since a revision | [Compare](#compare), [Clouds round what changed](#clouds-round-what-changed) |
| Open an old revision, or write its folder again | [Open or write an issued revision](#open-or-write-an-issued-revision) |
| Choose A, B, C or P01, P02, and the columns | [The revision scheme](#the-revision-scheme), [Columns of your own](#columns-of-your-own) |

Revisions are issued on main only ([History](history.md#work-on-a-branch)), and the project must have a file: **Save As** first.

## Release

1. Press **Release** in **Release ▸ Revisions**, or **Release B…** in the History panel.
2. Fill in **Rev** and **Description**. **Drawn**, **Checked** and **Approved** have a name and a date each, and may stay blank. A button beside a
   blank name offers the last release's (`CV, as in Rev A`); beside a name with no date, **Today**.
3. Under **Reports** tick the reports to write. The **Purchase list**, **Cable types**, **Fuses**, **Wires between cabinets** and the reports you made
   are written once you tick them; the others are on. The ticks are kept in the project.
4. Look at **CHECK** ([The pre-release check](#the-pre-release-check)). Click a row to show its place; the dialog stays open while you fix things.
5. Press **Release Rev B**. The folder is `release\Rev B` beside the project file, unless you type another **Folder**.

**Writes** says what will be written and why a list is left out. The names and dates belong to the revision: a title block with these fields prints
the newest issued revision's, and Rev A opened or written again prints its own.

### The pre-release check

It is the project's Checks, in groups: **Errors**, **Open ends**, **Orphans** (such as a cable reference with no other end), **Provisional**
(provisional tags and wire numbers), **? parts** (devices, connector halves, enclosures, rails and cable glands with no part chosen) and **Other**.

- **Errors stop a release.** Tick `Release with n (… listed in the folder's checks.csv)` to go on anyway; `checks.csv` records that they were
  accepted.
- **Provisional tags or wire numbers**: **Finalise numbering now** numbers them first; or release them as they are.
- **Warnings and notes** never stop a release; they are listed in `checks.csv`.
- **A row [ignored](checks.md#ignoring-a-row)** or of a check [turned off](checks.md#turning-a-check-off) stops nothing. The dialog says how many rows
  are ignored, which checks are off and which potentials are left out, and the folder keeps it.

### What the folder holds

Each file's name starts with the project and the revision, `<project> Rev B`:

- **The PDF:** the whole book, with `B` in the title blocks; and each [output set](publish.md#output-sets) with **Written by a release** on, as a PDF
  or one DXF a sheet.
- **The ticked reports** with the columns, rows and order their pages show: `BOM.csv`, `wires.csv`, `cables.csv`, `wire types.csv`,
  `connector plan.csv`, `devices.csv`, `terminals.csv`, `IO list.csv`, and each other by its name. The BOM is in its [CSV form](reports.md): a plain
  `Qty` with `Unit` and `Pack size`, each part's `Function`, and `Consumable`, `Stock length` and `Cut lengths`.
- **Always written,** when the project has them: `terminal plan.csv` (a line for each terminal and conductor, with the cable and core on each clamp,
  and one for each accessory), `cable schedule.csv` with each cable's cores, `PLC nodes.csv` and `IO test sheet.csv`.
- **`lists.xlsx`:** those lists again as one Excel workbook, a sheet for each ([Export as CSV or Excel](reports.md#export-as-csv-or-excel)).
- **`checks.csv`:** every row of the check and whether it was accepted; then the rows ignored, each with its reason, and the checks that are off.
- **`release.json`:** the revision, its point in the history, the app, and a checksum (SHA-256) of each file, to prove that none was changed.

## Issue without a folder

1. Press **Issue** in Release ▸ Revisions. The Revisions window opens.
2. Fill in **Rev** and **Description** in the pending row, and the names if you like.
3. Press **Issue Rev B…**, then **Issue**.

The title block's revision box shows `B` and the revision table has a row more.

**To undo it,** press Ctrl+Z: it stops and asks, and **Undo the issue** takes it back. After a release the folder stays on disk.

### Re-issue the latest revision

A small fix after an issue (a text error) need not be a new revision. **Re-issue Rev 1**, in the Release dialog, is there when something changed since
the newest issue. That revision then names the drawing as it is now, keeps its number and is dated today; the first issue stays in the history. Write
its folder again with Release. Undo across a re-issue asks first, and puts back the first issue.

## Open or write an issued revision

- **Reopen**, on the ribbon or on its row in the Revisions window, opens it to look at only. The bottom bar names it, with **Back to current**.
- **Open folder** opens its folder. **Write…**, in its **Folder** cell in the Revisions window, writes the folder again from the revision as issued.
  That records nothing, and also works on a branch and on a project you may only read.

A folder that is there is never written over silently. It asks:

- **Add missing files** (only when the rest is the same);
- **Replace**: the old folder is moved to `release\replaced\Rev A <date time>`, never deleted;
- **Keep both**: writes `Rev A (2)`;
- **Cancel**.

## Compare

**Compare** in Release ▸ Revisions lists what changed between the picked issued revision (the last one, when none is picked) and the drawing as it
stands. History has it too. The two choices over the drawing pick another pair: two issued revisions, or one and **Now**. **Close compare** ends it.

- **The list** has for each change its page, what changed (`-K03`, `Wire 24V-05`), whether it was added, removed, moved or changed, and what a field
  **was** and is **now**. A wire put on another terminal reads `Goes to`, `-K02:A1`, `-K03:A1`. A symbol moved is one row; the lines that follow it
  are not listed.
- **Sort, filter, group and export** it with its buttons. Double-click a row to go to its place.
- **On the page** the same changes are marked, on the screen only:

| Change | Line | Colour |
| --- | --- | --- |
| Added | Solid | Green |
| Removed | Dashed, with a cross | Red |
| Moved or changed | Dash and dot | Amber |

A page of an issued revision, or one that is gone, opens to look at only. Against **Now**, the list follows your edits.

### Clouds round what changed

**Cloud what changed**, beside Compare and over its drawing, draws a revision cloud round everything Compare lists since the last issued revision (or
the one Compare starts from), on every page. Changes near each other share a cloud.

- They are ordinary [clouds](drawing.md#revision-clouds) of the next revision: move them, delete them, or undo the lot in one step. Used again, it
  adds clouds only for what has none.
- A thing removed has its cloud where it was. A wire drawn, removed or run elsewhere has one at each of its ends; a wire whose number, type, size or
  colours changed has one round its label.
- A change with no place on a page, such as a part number of a device not drawn, has no cloud; generated pages have none.

## Release ▸ Revisions

The table of the project's revisions: the pending one first, typed in place, then every issued one, newest first. **Properties** shows the picked one
and where it was released to. The ribbon also has **History**, **Add to project** (the revisions page of the book, [Reports](reports.md)) and
**Columns** (which columns the table shows you).

### Columns of your own

**+ Column** over the table adds one, such as `Customer order`. It stands after Approved, in the title block's revision table and on the revisions
page too; type in it in the pending row. Right-click its title for **Rename column** and **Take it out**. What was typed in a column taken out is
kept, and shows again when you add one of the name it was first given. A table has at most 10 columns; Rev and Description always stay.

A column belongs to the project's standard, so a project that starts on that standard has it too. In a project with no standard of its own (it uses
the built-in IEC) the column is this project's alone; the box that asks its name says which.

### Revisions page

**Settings ▸ Lists and release ▸ Revisions** has the columns as a list to type: **Columns** for the title block's table, **Revisions page columns** for a set of
the revisions page's own, so that it can list more. Each is a field, then a heading and a width if wanted: `rev, date, ecr:ECR, description, drawn`.
Left empty (new projects), it has the title block's; typed, that is `same`. A list that does not read says why and is not written.

### Changes not yet released

Once the drawing changes after the newest issue, the title block's revision box shows a marker. **Settings ▸ Lists and release ▸ Revisions ▸ Mark changes not yet
released** chooses it: **D*** (the last rev with a star; new projects), **E (draft)** (the next rev) or **Off**. Undoing back to the issued state
removes it. Filling in the next revision's fields or changing an output set does not count as a change.

## The revision scheme

A new project's revisions run `1`, `2`, `3` …. Choose another scheme before the first issue, in **Settings ▸ Lists and release ▸ Revisions ▸ Revision letters or
numbers**: one to four **stages**, each a row. **+ Stage** adds one, × removes it, and **Revisions run** shows how they will run.

- **Numbers:** a **Prefix** such as `P`, the **Digits**, and the **First** (0 or 1): `P01`, `P02` …, or `0`, `1`, `2` ….
- **Letters:** a prefix, `A` or a dash first, and the letters to **Skip**: `I` and `O` in a new project, as they read as `1` and `0` on a print. After
  `Z` come `AA`, `AB` ….
- **The next stage** starts at an issue: the Release dialog has a switch for it ("Start the next stage at this issue: Rev A instead of 4"). So `P01`,
  `P02` while prototyping can go on as `A`, `B`.

Two stages that could spell the same rev are refused: give them different prefixes. Revs never go back: one that does not come after the newest issue
is refused, naming the next one. Once a revision is issued the scheme stays.

## Limits

- No transmittal, zip or upload; one folder layout; no DWG.
- No approval or signatures: Checked and Approved are text fields. The people and approval card in Settings ▸ Project does nothing yet.
- No folder per branch.
- Typed commands are in [Commands and scripts](scripts.md#revisions-and-release).
