# Revisions and release

A **revision** (Rev A, Rev B…) marks the project as issued: the title blocks show it, the revision
list records it, and the project as it was then can be opened read-only at any time. A **release**
does it all in one go: it checks the project, issues the pending revision and writes a folder you
can send, with the PDF book and every list stamped with that revision.

Revisions are issued on main only (see [history.md](history.md)), and the project must have a
file: `The project has no file yet: use Save As first, so the revision is kept with it and the folder has a place.`

## Release ▸ Revisions

**Release ▸ Revisions** is the table of the project's revisions: the pending one first, marked `pending`,
then every issued one, newest first (Rev, Date, Description, Drawn, Checked, Approved, [your own columns](#columns-of-your-own), State, Released
to). The pending row's cells are typed in place, one undo step each; issued rows are read. **Properties**
shows the picked revision: Identity, People, the project's own revision columns, and where it was
released to. The scheme they follow is in Settings ▸ Lists and release.

The ribbon: **Release** (below), **Issue** (it opens the Revisions window, which asks first), **Reopen**
and **Open folder** for the picked issued revision, **History**, and **Compare** (below). **Add to project**
opens Add to project on the revision page, which lists the revisions in the book ([Reports](reports.md)), and **Columns** chooses which
columns the table shows you.

## Columns of your own

**+ Column** over the table adds a column, such as `Customer order`: type its name. It stands after Approved, in the
revision table of the title block and on the revision page too, and you type in it in the pending row. Right-click its title for
**Rename column** and **Take it out**. A column taken out leaves the table; what the revisions say in it is kept, and shows again
when you add a column of the name it was first given. A table has at most 10 columns; Rev and Description always stay.

A column belongs to the project's standard, so a project that starts on that standard has it too. In a project with no standard
of its own (it uses the built-in IEC) the column is this project's alone; the box that asks its name says which.
A revision page with a column list of its own ([below](#pending-changes)) keeps to that list.

## The Revisions window

**Issue** in Release ▸ Revisions opens it. The table lists every issued
revision (Rev, Date, Description, Drawn, Checked, Approved, **Folder**) and the pending one, whose
fields you fill in place. Rev and Description are needed: until they are filled, the issue
buttons say `Fill in Rev and Description first.`

- **Issue Rev B…** asks `Issue Rev B? The project as it is now is kept as "Rev B" and can be opened
  read-only.` **Issue** issues it as one step; the title block's revision box shows `B` and the
  revision list gains a row.
- **Release Rev B…** checks, issues and writes the release folder (below).
- **Reopen** on an issued row opens that revision read-only and shows its pages in Draw: the bottom bar
  names it, in every workspace, with **Back to current**, and the Page browser shows its pages as previews.
- An issued row's **Folder** cell has **Open** (the folder in the file manager) or **Write…** (write
  its folder again, below).

Typed: `revision {"description":"First issue","drawn":"CV"}` (the pending revision's
fields; the dates `drawn_date`, `checked_date` and `approved_date`, and custom fields, go in `"fields"`), `issuerevision {…}` (the same fields, then issue),
`openrevision {"rev":"A"}`, `closerevision {}`.

## Compare

**Compare** in Release ▸ Revisions lists what changed between the picked issued revision (the last one issued, when none
is picked) and the drawing as it stands. History has it too: **Compare** on an issued revision, and in the panel's "…" menu.
The two choices over the drawing pick another pair: any two issued revisions, or one and **Now**.

The list under the drawing says for each change the **page**, **what** changed (`-K03`, `Wire 24V-05`), whether it was added,
removed, moved or changed, and for a field what it **was** and is **now**. A wire put on another terminal reads
`Goes to`, `-K02:A1`, `-K03:A1`. Each rating of a device is a row of its own: `Current setting range`, `2.5–4 A`,
`4–6.3 A`. A symbol moved is one row; the lines that follow it are not listed. Sort by a heading,
filter, group by page or by change, and export with the list's buttons. Double-click a row, or click its page, to go to its place.

The page marks the same changes, told apart by line as well as colour:

| Change | Line | Colour |
| --- | --- | --- |
| Added | Solid | Green |
| Removed | Dashed, with a cross | Red |
| Moved or changed | Dash and dot | Amber |

A page of an issued revision, or a page that is gone, opens in the preview with its marks. The marks are on the screen only:
they are not printed and nothing is stored for them. Against **Now**, the list follows your edits. **Close compare** ends it.

Typed: `comparerevisions {"from":"A","to":"B"}` (leave `to` out for the drawing as it stands), `closecompare {}`.

## Clouds round what changed

**Cloud what changed**, beside Compare and over its drawing, draws a revision cloud round everything Compare lists between
the last issued revision (or the one Compare starts from) and the drawing as it stands, on every page. Changes near each
other share a cloud. A thing removed has its cloud where it was. A wire drawn, removed or run elsewhere has a cloud at each
of its ends, not along its line; a wire whose number, type, size or colours changed has one round its label.

They are ordinary [clouds](drawing.md#revision-clouds) of the next revision: move them, delete them, or undo the lot in one
step. Used again after more changes, it adds clouds only for what has none. A change with no place on a page, such as a
part number of a device not drawn, has no cloud; generated pages have none.

Typed: `cloudchanges {}`, or `cloudchanges {"from":"A"}`.

## Pending changes

Once the drawing changes after the newest issue, the title block's revision box shows a marker.
**Settings ▸ Lists and release ▸ Mark changes not yet released** chooses it: **D*** (the last rev with a
star, the default), **E (draft)** (the next rev, marked draft) or **Off**. Undoing back to the
issued state removes the marker; filling in the next revision's fields or changing an output set does not count as a change.

**Columns** there sets the revision table's columns, with your own fields such as an ECR number:
`rev, date, ecr:ECR, description, drawn` (each `field[:Header][@width]`). A list that does not read
says why under the field and is not written. A custom field then has an input in the pending row.

**Revisions page columns** gives the revisions page a column set of its own, written the same way, so the page can
list more than the title block's band (`rev, date, description, validated:Validated, verified:Verified`). Left
empty (the default), it has the title block's columns; typed, that is `same`.

Typed: `projectprops {"revision_pending":"draft"}`,
`projectprops {"revision_columns":"rev, date, ecr:ECR, description, drawn"}`,
`projectprops {"revision_page_columns":"rev, date, description, verified:Verified"}`,
`revision {"fields":{"ecr":"ECR-114"}}`.

## Release

Open the Release dialog from **Release ▸ Revisions ▸ Release** in the ribbon, the History
panel's **Release B…**, or the Revisions window's **Release Rev B…**. The dialog `RELEASE REV B`
shows:

- the pending revision's Rev, Date and Description;
- **Drawn**, **Checked** and **Approved**: a name and a date each. Any of them may stay blank, and nothing is stopped.
  Beside a blank name, a button offers the last release's (`CV, as in Rev A`); beside a name with no date, **Today**.
  They belong to the revision: a title block with these fields prints the newest issued revision's, and Rev A opened
  or written again prints its own;
- the **Folder**: `release\Rev B` beside the project file, unless you type another;
- **Writes**: what will be written, and why a list is left out (`No terminal strips in this
  project.`);
- **Reports**: a tick for each report of the project, on while a release writes it. The lists below are ticked until you take
  their tick off; the **Purchase list**, **Cable types**, **Fuses**, **Wires between cabinets** and the reports you made are
  written once you tick them. A tick is kept in the project, and Undo takes it back. The terminal plan, the cable schedule
  with each cable's cores, the PLC nodes and the I/O test sheet are not reports: they are always written. An issued
  revision keeps the ticks it was issued with;
- **CHECK**: the pre-release check (below). Click a row to show its place, ringed; the dialog stays
  open while you fix things, and the check follows.

**Release Rev B** is enabled once Rev and Description are filled. Releasing closes the
dialog, saves the project and says `Rev B released to …: n sheets, n lists, … listed.`

The folder holds:

- `<project> Rev B.pdf`: the whole book, with the title blocks' revision box reading `B`;
- `<project> Rev B Customer.pdf`, or one DXF a sheet: each [output set](publish.md#output-sets) with **Written by a release** on;
- `… BOM.csv`, `… wires.csv`, `… cables.csv`, and, when the project has them, `… wire types.csv`, `… terminal plan.csv`,
  `… cable schedule.csv`, `… connector plan.csv`, `… devices.csv`, `… terminals.csv`, `… PLC nodes.csv`, `… IO list.csv` and `… IO test sheet.csv`. The BOM is in its
  [CSV form](reports.md): a plain `Qty` with `Unit` and `Pack size`, each part's `Function`, and `Consumable`, `Stock length` and `Cut lengths`. The terminal plan has a line per terminal
  and conductor, with the cable and core on each clamp (`Clamp 1 cable`, `Clamp 1 core`, `Clamp 2 cable`, `Clamp 2 core`), and one
  per accessory, with its `Manufacturer` and `Manufacturer Part No` (its **Row** says which).
  `… wires.csv`, `… cables.csv`, `… wire types.csv`, `… connector plan.csv`, `… devices.csv`, `… terminals.csv` and `… IO list.csv` are the [Wire
  list, Cable schedule, Wire types, Connector plan, Device list, Terminal list and I/O list reports](reports.md#change-what-a-report-lists) with their columns, rows and order, as their pages show them; `… cable
  schedule.csv` has each cable's cores;
- `… <report>.csv`: each other report that is ticked, by its name, as its page shows it;
- `… lists.xlsx`: those lists again as one Excel workbook, a sheet for each
  ([Export as CSV or Excel](reports.md#export-as-csv-or-excel));
- `… checks.csv`: every row of the check with its severity, group, kind, place and whether it was
  accepted; then the rows ignored, each with its reason, and a line for each check that is off;
- `release.json`: the revision, its point in the history, the app, and each file's SHA-256.

## The pre-release check

The check is the project's Checks, grouped for a release: **Errors**, **Open ends**, **Orphans**
(such as a cable reference with no other end), **Provisional** (provisional tags and wire numbers),
**? parts** (devices, connector halves, enclosures, rails and cable glands with no part chosen) and **Other**. Each group shows its first rows, with
**Show all n in Checks**. A clean project says `Nothing open. Ready to release.`

- **Errors stop a release.** Tick `Release with n (… listed in the folder's checks.csv)` to go on
  anyway; the folder's `checks.csv` records that they were accepted.
- **Provisional tags or wire numbers**: **Finalise numbering now** numbers them first; or release
  them as they are.
- Warnings and notes never stop a release; they are listed in `checks.csv`.
- A row [ignored](checks.md#ignoring-a-row) or of a check [turned off](checks.md#turning-a-check-off) stops nothing. The
  dialog says how many rows are ignored, which checks are off and which potentials are left out; the revision, the manifest and `checks.csv` keep it.

What each check means is in [checks.md](checks.md).

Typed: `prerelease {}` (the check's groups with their rows as `checks` gives them, the counts,
the files `release` would write and what it would refuse; read only), `release {}`,
`release {"accept":"errors"}`, `release {"provisional":"finalise"}` (or `"issue"`),
`release {"folder":"C:/tmp/out/Rev B"}`, `release {"reports":["bom","wires"]}` (those lists, whatever is ticked), `release {"colour":"mono"}`. `release` answers the folder,
each file written with its size and SHA-256, the lists left out and the transaction it recorded.
`report {"report": "Purchase list", "release": true}` ticks a report, and `false` takes its tick off. What each takes and answers is in `describe_command`.

## Write an issued revision's folder again

Click **Write…** in an issued revision's Folder cell (or **Open** after its folder was moved away):
`WRITE REV A'S FOLDER` writes the folder from Rev A as issued and records nothing. It also works on
a read-only project and on a branch.

A folder that already exists is never overwritten silently. The dialog asks:

- **Add missing files** (only when the rest is the same);
- **Replace**: the old folder is moved to `release\replaced\Rev A <date time>`, never deleted;
- **Keep both**: writes `Rev A (2)`;
- **Cancel**.

Typed: `release {"rev":"A"}`, `release {"rev":"A","existing":"keep-both"}` (`add-missing`,
`replace`).

## Undo an issue

A plain `u` (or Ctrl+Z) that would take back an issue stops and asks
`Rev A was issued on <date>. Undo the issue? This removes the release mark.` **Undo the issue**
takes it back; **Cancel** keeps it. After a release the folder stays on disk.

Typed: `undoissue {}` (undoes the last step when it issued a revision).

## Re-issue the latest revision

A small fix after an issue (a text error) need not be a new revision. Re-issue the newest issued revision: it then
names the drawing as it is now, keeps its number and is dated today. History shows the re-issue as a step of its own
(`Re-issue Rev 1`), and the first issue stays in the log. Only the newest issued revision can be re-issued, and only
after something has changed. A plain undo across a re-issue asks first, as across an issue; **Undo the issue** puts
back the first issue.

In the Release dialog: **Re-issue Rev 1**, shown when something changed since the newest issue. Typed:
`issuerevision {"reissue": true}` (it takes no other field). Write its release folder again with Release.

## The revision scheme

A new project's revisions run `1`, `2`, `3` …. Before the first issue the project chooses its own scheme: one to
four **stages** in order, each **numbers** (a prefix such as `P`, the digits, the first number: `P01`, `P02` …, or
`0`, `1`, `2` …) or **letters** (a prefix, `A` or a dash first, and the letters never used: `I` and `O` by default, as
they read as `1` and `0` on a print). Letters run on past `Z` as `AA`, `AB` …. Two stages that could spell the same
rev are refused: give them different prefixes.

In **Settings ▸ Lists and release ▸ Revision letters or numbers**, each stage is a row: Numbers or Letters, its Prefix, then Digits and First
(0 or 1) for numbers, or "– first" and Skip for letters; × removes a stage and **+ Stage** adds one. **Revisions run**
shows how the revisions will run as you type (`1, 2, 3, …, A, B, C, …`), or what is wrong. It is saved when you leave it. Once a
revision is issued the card shows the scheme and "Fixed: Rev 1 is issued."

The Release dialog starts the next stage at this issue with its switch ("Start the next stage at this issue: Rev A
instead of 4"), shown when the scheme has a stage after.

Typed, the scheme is JSON:

- `projectprops {"rev_scheme": {"stages": [{"kind": "letters"}]}}`: `A`, `B`, `C` … (no `I` or `O`).
- `projectprops {"rev_scheme": {"stages": [{"kind": "letters", "dash_first": true, "skip": ""}]}}`: `–`, `A`, `B` ….
- `projectprops {"rev_scheme": {"stages": [{"kind": "numbers", "width": 1, "start": 0}]}}`: `0`, `1`, `2` ….
- `projectprops {"rev_scheme": {"stages": [{"kind": "numbers", "prefix": "P", "width": 2, "start": 1}, {"kind":
  "letters"}]}}`: `P01`, `P02` … while prototyping, then `A`, `B` ….

Revs stay in a stage until an issue starts the next: `revision {"next_stage": true}` makes the pending revision the
next stage's first (`A` after `P03`). Revs never go back: a rev that does not come after the newest issue is
refused, naming the next one. Once a revision is issued the scheme stays.

## Limits

- No transmittal, zip or upload; one folder layout; no DWG, DXF or XLSX in the folder.
- No approval or signatures: Checked and Approved are text fields. Settings ▸ Project's
  people and approval card is a placeholder.
- No folder per branch.
