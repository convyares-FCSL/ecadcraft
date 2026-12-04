# Design: locations and functions as trees

Status: Approved 2026-12-04. The owner answered all eleven questions as recommended (section 9); the overseer
approved FP1–FP3 and took FP4's recommendation (section 3).
Releases: UI groundwork in [0.2.6](release-0.2.6.md), the tree itself in [0.2.7](release-0.2.7.md) (section 6).
Asked for: the owner, trying the panel layout page: the project's locations and functions are a flat list, which
is clunky, will not scale, and cannot say "this location is inside that one".

## 1. Where things stand

- `ecad_model::Project` holds two flat lists, `locations: Vec<Location>` and `functions: Vec<Function>`, each a
  `ListEntry<I> { id, code, tag, descriptions }`. A code (`+CP1`, `=F1`) is at most 16 characters, starts with
  its sign and is unique in its list ignoring case. Nothing stops a code holding a second sign (`+R1+CP1` is
  one flat entry today).
- Devices store `Place<LocationId>` / `Place<FunctionId>` (`Unset`, `Manual`, `Proposed`); pages, the project
  default, location boxes and a device's `location.<type>` overrides store the id. Everything shows the code
  through `designations::code_of`, so a rename is one edit.
- The whole project, lists included, changes through one op, `Op::ModifyProject { before, after }`: every
  rename writes the whole project twice, and two branches that each touch the list conflict as a whole.
- Commands: `designations`, `designationadd`, `designationedit`, `designationmerge`, `designationremove`
  (with `unused: true` for **Remove unused**), `setlocation`, `setfunction`; a typed unknown code adds an entry
  in the same transaction (`Pending::store`). The use index (`Uses`) counts users per key from the ledger.
- Settings ▸ Project info ▸ **Functions and locations** (`ecad-app/src/settings/designations.rs`) is a
  hand-laid list of rows, one per entry, with count, menu, merge picker and Remove unused.
- The Devices panel groups by location using the shown text (`r.location.split(" (")`), not the entry's id.
- The panel layout lane (`feature/0.2.5-panel`) keys an `Enclosure` by `LocationId`, one per entry; a
  location with an enclosure cannot be removed or merged away; "devices of an enclosure" is "devices whose
  location is the enclosure's location".
- The Pages tree (folders with `parent: Option<FolderId>`, `Op::ModifyFolder` to rename or re-parent) is the
  existing pattern this design follows.

## 2. The model

### 2.1 A node and its parent

Each list becomes a tree. An entry gains one field, its parent in the same list:

```rust
pub struct ListEntry<I> {
    pub id: I,
    /// The entry it sits under; `None` at the top level.
    pub parent: Option<I>,
    /// Its own level's code, with its sign: `+CP1`. Not the full designation.
    pub code: ListCode,
    pub tag: Option<ListCode>,
    pub descriptions: Vec<ListDescription>,
}
```

- `code` stays the stored name of **one level** (the **segment**), with its sign, so an entry of an old project
  is read as a top-level node with the same code and shows exactly as before.
- The **full designation** is the codes of the node's ancestors and its own, joined: `+SITE` › `+ROOM` ›
  `+CP1` reads `+SITE+ROOM+CP1`. It is derived, never stored: renaming or moving a node changes the full
  designation of it and every node under it, and of every device, box, page and enclosure that stores any of
  their ids, with nothing on them rewritten.
- Function and location trees are separate and never mix: a location's parent is a `LocationId`, a function's a
  `FunctionId`; the type says it.
- There is no node kind (site, room, cabinet). What a node is used for is said by what points at it: an
  enclosure record says "this location is a cabinet"; nothing reads a name to guess.

New typed helpers in `ecad-model` (the meaning) and `ecad-electrical::locations::designations` (the reading):

```rust
/// One path through a tree, top level first: what a typed full designation reads as.
pub struct DesignationPath<I> { pub levels: Vec<I> }       // ids, root first

/// A full designation as typed, before it is looked up: its segments, each with its sign.
pub struct TypedDesignation { pub aspect: Aspect, pub segments: Vec<ListCode> }

/// How a typed designation resolved.
pub enum Resolved<I> {
    /// Every segment names an existing node.
    Found(I),
    /// The first `known` segments exist; the rest would be made (by a command that may make them).
    Partly { known: Option<I>, missing: Vec<ListCode> },
    /// A short form (one segment) that more than one node has; the candidates' ids.
    Ambiguous(Vec<I>),
}
```

### 2.2 Reading and writing a full designation

- **Writing** is always the full designation: ancestors' segments, root first, no spaces (`+SITE+ROOM+CP1`,
  `=PLANT=PUMPS=P1`). A function and a location before a tag stay in today's order, function first:
  `=PLANT=PUMPS+SITE+ROOM+CP1-K01`.
- **Reading** splits typed text at each sign of the aspect (`+` for a location, `=` for a function); each piece
  is one segment and must read as a code. Spaces round a sign are dropped. A sign with nothing after it
  (`+R1+`) is refused: `"+R1+" has an empty level.`
- A typed full designation resolves from the top. A typed **single segment** that is not a top-level node may
  name a deeper node when exactly one node anywhere has that segment (the short form, owner question 3):
  `+CP1` finds `+SITE+ROOM+CP1` when no other `+CP1` exists, and is refused listing the candidates otherwise:
  `+CP1 is at +R1+CP1 and +R2+CP1. Type the full designation.`
- Where a command may make nodes (`designationadd`, a typed value in the inspector, `setlocation`, a box's
  code, `pageprops`), the missing levels are made under the deepest found one, in the same transaction, and
  said: `New location +SITE+ROOM+CP1 added (2 new levels).` One undo removes the value and the levels.

### 2.3 Rules (checked by `Project::problem`)

| Rule | Refused when |
| --- | --- |
| Parent exists | `parent` names no node of the same list |
| No cycle | a node is its own ancestor |
| Depth | more than 8 levels (owner question 11) |
| Sibling-unique | two children of one parent (or two top-level nodes) share a segment, ignoring case |
| Segment shape | a segment does not start with its sign, or is the sign alone (as today) |
| Size | more than 10,000 nodes in one list (a bound on hostile files) |

Uniqueness moves from the whole list to the siblings (owner question 2): `+R1+CP1` and `+R2+CP1` may both
exist. Full designations are therefore unique, since a path of sibling-unique segments is.

A segment holding a second sign (`+R1+CP1` as one entry) is **not** a read error: projects made before the tree
can hold one. Commands refuse to make one (`Type +R1+CP1 as two levels: it is read as +R1 › +CP1.`), and Checks
lists each with a fix, **Split into levels** (section 5.7, owner question 8).

### 2.4 What changes do to devices

Devices, boxes, pages, enclosures, cable ends and the project default store ids. So:

| Change | Stored on users | What they show |
| --- | --- | --- |
| Rename a node (`+CP1` → `+CP10`) | nothing | the new segment in every full designation at and under it |
| Move a node to another parent | nothing | the new path for it and everything under it |
| Merge node A into B | each user of A, and of each of A's children merged into B's, takes the kept id | B's designation |
| Remove a node | refused while it or anything under it is used | — |
| Split a flat code into levels | the entry keeps its id and becomes the deepest level | the same text |

A move or rename never proposes anything and never touches a device's `Place` state: a `Manual` value stays
manual. A device at `+R1+CP1` whose `+CP1` moves under `+R2` is now at `+R2+CP1`, because its location is that
cabinet, wherever the cabinet sits. Nothing may move a node under its own descendant (`+R1 cannot go under
+R1+CP1, which is inside it.`), or under a parent that already has a child with its segment (`+R2 already has
+CP1. Merge them instead?`, with the merge offered).

### 2.5 Merge with children

`designationmerge {from: A, into: B}`: every user of A takes B; A's children move under B; a child of A whose
segment a child of B already has is merged into that child the same way, down the tree; then A is removed. One
transaction; the reply lists every pair merged (`+R1+CP1 into +R2+CP1, 14 devices`). Refused, writing
nothing, when B is under A, or when any merged pair both have an enclosure (`Both +R1+CP1 and +R2+CP1 have an
enclosure; delete one first.`). Owner question 6.

### 2.6 Remove and Remove unused

- `designationremove {key|code}` removes a node nothing uses with no children. `children: true` also removes its
  subtree when nothing in it is used.
- **Remove unused** removes, bottom up, every node that is unused and whose children are all removed: a parent
  kept only because a child is used stays. A node with an enclosure is used (as today).
- The project default and a page's value count as uses, as today.

## 3. Format and ops (for the overseer)

These are the format additions; the overseer decides each. The file format reference and the record-version
table are updated in the same commit as each.

| # | Change | Old projects | Record version |
| --- | --- | --- | --- |
| **FP1** | `ListEntry` gains `parent: Option<I>`, left out of records while `None` | every entry reads as a top-level node; nothing else changes | joins **5** (unreleased until 0.2.7) |
| **FP2** | `Project::problem`: sibling-unique replaces list-unique; parent exists, no cycle, depth ≤ 8, ≤ 10,000 nodes | an old list is sibling-unique already (its codes were list-unique) | joins 5 |
| **FP3** | New ops per entry, `AddDesignation(DesignationEntry)`, `RemoveDesignation(DesignationEntry)`, `ModifyDesignation { before, after }`, with `enum DesignationEntry { Location(Location), Function(Function) }`; precondition: `before` and `after` the same variant and id. A rename, a re-describe and a re-parent are one `ModifyDesignation`. | old transactions still hold `ModifyProject` with lists and replay as before | joins 5 |
| **FP4** | `ModifyProject` stops carrying the two lists: `Project.locations` and `.functions` move into `Document.designations: Designations { locations: BTreeMap<LocationId, Location>, functions: BTreeMap<FunctionId, Function> }`, changed only by FP3's ops | **this one strands old transactions**: a `ModifyProject` with lists no longer reads. With no upcasts before 0.2.7's migration (B3), either FP4 waits for B3 or the lists stay in `Project` (recommended, below) | joins 5, or with B3 |

**Overseer's calls (2026-12-04):** FP1, FP2 and FP3 are approved. FP4: the lists stay in `Project`, as
recommended below, with per-entry ops and an invariant test that no command writes a list change through
`ModifyProject`.

Recommendation for FP4 (taken): **keep the lists in `Project`** and let FP3's ops edit one entry of them, while
`ModifyProject` keeps carrying them for old transactions and for the defaults. A command never writes a list
change through `ModifyProject` again; an invariant test says so. That gives per-entry history, small
transactions (one entry, not the whole project, so a rename on a 500-node project is ~200 bytes, not ~100 kB)
and clean branch merges (two edits of different entries never conflict), without stranding a file. Moving the
lists out of `Project` is then a tidy-up for B3/B4, if wanted.

Why per-entry ops at all: Carl's projects will have hundreds of nodes; the whole-project op makes every rename
cost the whole project twice, and makes branch merge conflict on any two list edits. 0.2.7's A1 (field-level
ops) is the place for it, which is why the tree lands in 0.2.7.

Other things that follow, none of them a format change:

- `Uses` applies FP3's ops; `rows_changed_since` names them; branch merge offers per-entry conflicts (the
  segment, the parent, the descriptions) instead of one whole-project conflict.
- The `.ecad` inspector's **Raw** and **Readable** views show FP1's `parent` and FP3's ops; Readable shows a
  node's full designation beside its id. A test opens a project with a three-level tree and a re-parent in its
  history and checks both views (must keep).
- The golden file gains a two-level location tree, so FP1 and FP3 are pinned.

## 4. The editor

### 4.1 Where it is

Settings ▸ Project info ▸ **Functions and locations** keeps its place and becomes one tree on the shared
`ecad_widgets` table (decision 18: every manager is a column set on the one table), with a `prim::Segmented`
**Locations | Functions** above it. No new panel or dialog. Its edits stay immediate commands (undo with `u`),
as today.

### 4.2 What a row shows

| Column | Component | Notes |
| --- | --- | --- |
| Code | `control::TextEntry` in a tree cell (indent, disclosure ▸/▾) | the segment, `+CP1`; editing it renames |
| Full designation | read text | `+SITE+ROOM+CP1` |
| Description | `control::TextEntry` | description 1 |
| Devices | read number | devices at this node itself |
| Under it | read number | devices at this node and below |
| Uses | read text | boxes, pages, overrides, cable ends, in words (today's `Counts::words`) |
| Enclosure | `control::link` | `Panel layout` when the location has an enclosure, opening its page; locations only |
| Default | read `●` | the project's default |

A row's menu (the table's wheel or the ⋯ button): **Add child**, **Add level above**, **Make default**,
**Move to…** (a tree picker), **Merge into…**, **Split into levels** (only on a flat code), **Show devices**
(the Devices panel filtered to this node and below), **Remove** (only when nothing uses it).

The card's foot keeps **Remove unused (n)** and gains **Add top level**.

### 4.3 Doing things

- **Add a child:** the row's **Add child**, or `Insert` on the selected row: a new row under it in edit, with
  the sign filled in (`+`). Enter commits (`designationadd {parent}`), Esc drops it and records nothing.
  `Shift+Insert` adds a sibling.
- **Rename:** click the code, or `F2`. A segment a sibling already has shows red with **Merge into …**, as
  today.
- **Re-parent by drag:** drag a row onto another row to put it under that row; onto the band above the first
  row to make it top level. While dragging, the target row is ringed and a refused drop shows why on the drag
  label in the warning colour (`Inside itself`, `+R2 already has +CP1`); dropping there does nothing. One drop
  is one transaction (`designationmove`).
- **Re-parent by keyboard:** `Alt+←` moves the node up one level (it becomes a sibling of its parent);
  `Alt+→` puts it under the sibling just above it; `Ctrl+X` then `Ctrl+V` on another row moves it under that
  row. **Move to…** does the same through a picker.
- **Merge:** **Merge into…** opens the same tree picker; the reply's pairs show in the status line.
- **Search:** a search field at the top of the card (`Ctrl+F` focuses it). It matches segment, full designation
  and descriptions; matches show with their ancestors, expanded, and the match marked. Esc clears it.
- **Walk:** `↑`/`↓` move, `→` opens or goes to the first child, `←` closes or goes to the parent,
  `Home`/`End`, type-ahead on the code. `Delete` removes the selected node when nothing uses it, else says what
  uses it. `*` opens the whole subtree.
- **Many selected:** `Shift`/`Ctrl` select several; drag, **Move to…** and **Remove** act on all, one
  transaction.

### 4.4 Picking a node elsewhere

Every place that takes a location or function (the inspector's Location and Function rows, a box's row, page
properties, **+ ▸ Panel layout**'s location list, a cable's planned ends) keeps typing: a full designation, or
the short form when unique, and a new path makes its levels (2.2). Its drop-down becomes the same searchable
tree picker. A picker with search is added to `ecad_widgets` (`control::TreePick`) and its gallery, not drawn
in a panel.

### 4.5 Hundreds of nodes

- The table draws only the rows on screen; a closed subtree costs nothing.
- The rows (full designation, own and subtree counts) are built from the list and `Uses` in one pass, O(n),
  after a commit that `rows_changed_since` names. At 1,000 nodes this is well under the 5 ms line, so the card
  keeps no update map (the derived-views rule). The medium bench gains a 500-node project row to show it.
- Open and closed state is per session, kept by key, and not stored in the project.

### 4.6 Commands and MCP

Every editor action is a command, so MCP's `execute` and the command window reach all of it:

```
designations {"aspect":"location"}                                   # the whole tree, rows in tree order
designations {"aspect":"location","under":"+SITE","search":"CP"}
designationadd {"aspect":"location","code":"+SITE+ROOM+CP1"}         # makes missing levels
designationadd {"aspect":"location","code":"+CP2","parent":"+SITE+ROOM"}
designationedit {"aspect":"location","code":"+SITE+ROOM+CP1","to":"+CP10"}
designationmove {"aspect":"location","from":"+ROOM+CP1","parent":"+SITE+HALL"}   # parent null: top level
designationmerge {"aspect":"location","from":"+R1","into":"+R2"}
designationremove {"aspect":"location","code":"+R1","children":true}
designationremove {"unused":true}
designationsplit {"aspect":"location","code":"+R1+CP1"}              # or {"all":true}
```

`designations` rows gain `parent`, `depth`, `designation` (full), `devices`, `under` (subtree devices) and
`enclosure`. Every key or code parameter also takes a full designation or a unique short form. Each edit
command is one transaction and has its row in the MCP contract table (writes off refused in the gate's words
and nothing recorded; writes on, one transaction by `Author::Agent`). `designationmove` and `designationsplit`
are new session commands; their parameters text comes from their params structs (`commands::help_of`).

## 5. How it reaches other things

### 5.1 Location and function boxes

- A box stores one node id per aspect, as today; its label shows the full designation (owner question 4).
- Containment and "innermost wins" are unchanged. Nesting boxes is how a drawing shows levels: a box `+R1`
  round boxes `+R1+CP1` and `+R1+CP2`.
- A new Checks row, **Box inside a box of another branch** (Info): a box whose location is not under the
  location of the box round it (`+R2+CP1` drawn inside `+R1`). It offers **Move +CP1 under +R1** when the inner
  node is a top-level or sibling move away. Nothing is refused.
- A box style per level is not added: styles stay per box and per project, as today.

### 5.2 Panel layout (an enclosure at any level)

- An enclosure is still keyed by one `LocationId`, now any node at any level (`+SITE+ROOM+CP1`). No change to
  the enclosure record or its ops; #127 is not blocked.
- **The devices of an enclosure** are the devices at its node or under it, down to (not into) a node that has
  its own enclosure (owner question 5). So `+CP1+DOOR` devices belong to `+CP1`'s enclosure, and a small box
  `+CP1+JB1` with its own enclosure keeps its own devices. This is one function, `panel::devices_of(doc,
  enclosure)`, that **Not in panel yet**, heat (Power) and the `not-in-panel` check all read. The panel lane
  should keep that question in one function now, so the subtree rule lands in one place later; no code change
  in 0.2.5.
- Placing a footprint proposes the enclosure's node, as today. A device already at a node under that node
  (`+CP1+DOOR`) is not a conflict: it is inside that enclosure, so nothing is asked.
- **+ ▸ Panel layout** lists locations as the tree picker; `newpage {"location":"+SITE+ROOM+CP1"}` and the short
  form both work.

### 5.3 Devices panel

- **Group by location** and **by function** group by the stored id, not the shown text (fixes the text split in
  `devices/panel.rs`), and nest: one group per node in tree order, each with its own and subtree counts, closed
  groups costing nothing. Unset is **No location**, as today.
- **Show devices** from the editor filters to a node and below.

### 5.4 Reports and the BOM roll-up

- Every report column that shows a location or function shows the full designation.
- **BOM by location** groups by node; sections are in tree order (sorted by full designation). A report setting,
  **Roll up to level** (`all`, the default, or `1`…`8`), groups each device under its ancestor at that level, so
  level 1 gives one BOM per site and level 3 one per cabinet. A device at a node above the level stays at its
  own node. Owner question 7.
- A trunking or rail BOM line (`… in +CP1`) shows the full designation.

### 5.5 Title block and cross-references

- A title block's `location` and `function` fields show the page's full designation. No new fields. A value too
  long for its field is fitted by the title block's existing rule, and listed by its existing overflow check.
- A tag's prefix shows the device's full designation where its value differs from the symbol's context, as
  today: `=PLANT=PUMPS+SITE+ROOM+CP1-K01`. The full value, never a part, so a tag reads the same on any page
  (owner question 4).
- Contact and continuation references show what they show today, with full designations.
- A cable's planned ends store node ids; they show full designations.

### 5.6 Proposals

Unchanged: a box, page or the project proposes a node id; a device with another id is a conflict. A device at
an ancestor of its symbol's box (`+R1`, inside box `+R1+CP1`) is a conflict like any other, with today's
**Move**/**Leave** (owner question 10). The only exception is the enclosure one in 5.2.

### 5.7 Checks

| Check | Change |
| --- | --- |
| Location / function used by none of its symbols | unchanged (id equality) |
| Symbol tied to multiple locations / functions | unchanged |
| Function or location no longer in the list | unchanged |
| Two entries share a code | now: two siblings share a segment, or a flat code and a path have one full designation |
| **Code holds a level sign** (new, Warning) | `+R1+CP1 is one entry; read as levels it is +R1 › +CP1`, fix **Split into levels** |
| **Box inside a box of another branch** (new, Info) | 5.1 |
| `not-in-panel`, `footprint-location` (panel) | read `panel::devices_of`, so a device under the enclosure's node counts as in it |

## 6. Release split

**Decided (owner, question 1): groundwork in 0.2.6, the tree in 0.2.7, nothing in 0.2.5.**

| Release | What | Why there |
| --- | --- | --- |
| 0.2.5 | Nothing. The panel lane keeps "devices of an enclosure" in one function (5.2), which it nearly has (`panel::unplaced`). | #127 is not blocked: an enclosure keyed by `LocationId` works for a node at any level later, with no format change. |
| 0.2.6 (UI) | The editor on the shared table with tree rows, search, keyboard walk, counts (own and subtree), **Show devices**; the searchable tree picker; Devices panel grouping by id. On today's flat list every node is top level, so the tree is one level deep until 0.2.7. | All UI, no format change; it fixes most of the clunkiness Carl saw and is reused unchanged by 0.2.7. |
| 0.2.7 (format) | FP1–FP3 (and FP4 if wanted), the full-designation reading and writing, the new and changed commands, drag and keyboard re-parent, merge with children, Split into levels, and section 5's reach (boxes, panel subtree rule, BOM roll-up, title block, tags, Checks). | Format and ops, alongside A1's field-level ops and the golden corpus. |

The alternative (owner question 1) is the whole tree in 0.2.6 with FP1 and FP3 joining version 5 early: sooner
for Carl, but a format change in the UI release and before migration exists.

## 7. Slices and estimates

Days are one worker's working days, docs and tests included (docs are part of done).

| # | Release | Slice | Est. | Tester |
| --- | --- | --- | --- | --- |
| S1 | 0.2.6 | `ecad_widgets` table: tree rows (indent, disclosure, keyboard walk, closed state by key), gallery entry | 2 | — |
| S2 | 0.2.6 | `control::TreePick` (searchable picker) and its gallery entry; the inspector, box, page and **+ ▸ Panel layout** rows use it | 1.5 | — |
| S3 | 0.2.6 | Settings card on the table: columns, search, row menu, **Show devices**, counts from `Uses` | 2 | — |
| S4 | 0.2.6 | Devices panel grouping by id (and nested, ready for depth) | 1 | — |
| S5 | 0.2.7 | Model: FP1, FP2, `DesignationPath`, `TypedDesignation`, `Resolved`, full-designation read and write; golden file | 2 | yes (format) |
| S6 | 0.2.7 | Ops: FP3 (and FP4), `Uses`, `rows_changed_since`, branch merge per entry, inspector Raw and Readable | 3 | yes (ops) |
| S7 | 0.2.7 | Commands: path making in `Pending::store`, `designationadd {parent}`, `designationmove`, merge with children, remove `children` and bottom-up unused, `designationsplit`; MCP contract rows | 2.5 | yes |
| S8 | 0.2.7 | Editor: add child and sibling, drag and keyboard re-parent, cut and paste, Split into levels | 2 | — |
| S9 | 0.2.7 | Reach: box labels and the new box check, tag prefix, title block, BOM roll-up, `panel::devices_of`, Devices panel depth, Checks | 3 | — |

0.2.6: about 6.5 days. 0.2.7: about 12.5 days. S5 → S6 → S7 in order; S8 and S9 after S7, side by side
(different files).

## 8. Tests that earn their place

- **Model rules** (table-driven, `ecad-model`): one row per rule in 2.3, plus a flat old list reading as roots
  and a flat code with a second sign reading without error.
- **Full designation round trip**: for every node of a generated tree, reading its written designation finds it;
  the short form finds a unique node and is `Ambiguous` for a repeated one; `+R1+` and `++R1` are refused.
- **Ops**: each FP3 op applies and undoes; a re-parent leaves every device's stored id and `Uses` count
  unchanged; preconditions refuse a mismatched `before`; two branches renaming different nodes merge with no
  conflict.
- **Golden file and inspector**: the golden project with a two-level tree; the inspector's Raw and Readable views
  of a re-parent (must keep).
- **Commands** (`ecad-electrical`): move into a descendant and onto a sibling clash are refused and record
  nothing; merge with a clashing child merges both levels and is refused when both have an enclosure; Remove
  unused keeps a parent with a used child; split keeps the id on the deepest level.
- **MCP contract rows** for `designationadd {parent}`, `designationmove`, `designationmerge` (with children),
  `designationremove {children}` and `designationsplit` (writes off refused; one transaction by the agent).
- **Panel**: `devices_of` with a nested enclosure (`+CP1` and `+CP1+JB1` each own their devices; `+CP1+DOOR`
  belongs to `+CP1`).
- **BOM roll-up**: one table test, levels `all`, 1 and 2 on a three-level project.
- **Editor (headless)**: one keyboard walk (Insert a child, type, Enter, `F2` rename, `Alt+←`, `Delete`) checking
  the transactions; one drag onto a row and one refused drop recording nothing.
- Not added: a screenshot per editor state (one screenshot at the QA gate), a test per Checks wording beyond
  the two new rows.

The user guide `docs/user/locations.md` gains "Levels" and "The editor" headings; `docs/design/devices.md`, the
glossary (**full designation**, **level**) and decision 15 are updated with S5 and S7.

## 9. Owner questions

Answered 2026-12-04: the owner took every recommendation. Each answer is recorded after its question.

1. **Release split.** Groundwork (editor, picker, grouping) in 0.2.6 and the tree in 0.2.7 with the format work,
   or the whole tree in 0.2.6 with its format additions joining version 5 early? *Recommend: the split, 0.2.6
   then 0.2.7; nothing in 0.2.5.*
   **Answer (2026-12-04):** Groundwork in 0.2.6, the tree in 0.2.7, nothing in 0.2.5.
2. **Where a code must be unique.** Among siblings only (`+R1+CP1` and `+R2+CP1` both allowed), or across the
   whole list (forcing `+CP11`, `+CP21`)? *Recommend: siblings only; the full designation is then unique.*
   **Answer (2026-12-04):** Unique among siblings only.
3. **Short form.** May a person type `+CP1` for `+SITE+ROOM+CP1` when only one node is `+CP1` (refused, naming
   the candidates, when there are several)? *Recommend: yes, on input only; what is shown is always full.*
   **Answer (2026-12-04):** Yes, on input only; what is shown is always full.
4. **What tags, box labels and title blocks show.** Always the full designation, or only the part below the
   context (a box `+R1+CP1` inside a box `+R1` labelled `+CP1`)? *Recommend: always full; shorter labels make a
   reader find the box round it to know where a thing is.*
   **Answer (2026-12-04):** Always the full designation.
5. **Which devices an enclosure holds.** Those at its node and under it, down to the next node with its own
   enclosure, or only those at its own node? *Recommend: its subtree, down to the next enclosure.*
   **Answer (2026-12-04):** Its subtree, down to the next node with its own enclosure.
6. **Merging nodes whose children clash.** Merge the clashing children too, down the tree, or refuse? *Recommend:
   merge them, listing every pair; refuse only when both of a pair have an enclosure.*
   **Answer (2026-12-04):** Merge clashing children too, listing every pair; refused only when both of a pair have an enclosure.
7. **BOM by location.** One section per node in tree order with a **Roll up to level** setting (default all), or
   always rolled up to the top level? *Recommend: per node, with the setting.*
   **Answer (2026-12-04):** One section per node in tree order, with a **Roll up to level** setting (default all).
8. **Old flat codes holding a second sign** (`+R1+CP1` as one entry). Keep them readable with a Checks row and
   **Split into levels**, or refuse such a file? *Recommend: keep readable, with the fix.*
   **Answer (2026-12-04):** Kept readable, with a Checks row and **Split into levels**.
9. **Order of siblings.** Natural sort by code (`+CP2` before `+CP10`), or an order the person sets by dragging?
   *Recommend: natural sort; no stored order.*
   **Answer (2026-12-04):** Natural sort by code; no stored order.
10. **A device at a parent of its symbol's box** (`+R1`, inside box `+R1+CP1`). A conflict like today, or
    counted as agreeing? *Recommend: a conflict like today; only an enclosure's subtree is treated as inside it.*
    **Answer (2026-12-04):** A conflict like today; only an enclosure's subtree counts as inside it.
11. **Depth limit.** At most 8 levels? *Recommend: 8; it can be raised without a format change.*
    **Answer (2026-12-04):** At most 8 levels.
