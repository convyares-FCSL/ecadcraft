Historical record (2027-01-01). Not current; see [design/library-file.md](../../../design/library-file.md), [reference/file-format.md](../../../reference/file-format.md), [user/library.md](../../../user/library.md).

# Plan: what a project stores of its libraries

No code was changed for this plan.

**The rule.** What acts without being picked (default values, and the lists a drawing is read by) is copied whole from each layer when the project is made.
What is picked (symbol, terminal type, cable type, title block, report) is copied when first used, with an origin. What is only offered (supplies, wire sizes, connector families) is not stored.

## 1. What is stored

| # | Thing | Fields | Written by |
| --- | --- | --- | --- |
| A | **A library the project uses:** `Document.libraries`, by library ID | `name`, `short`, `version` when last taken, `stands_on`, `off` (groups turned off, words of chapter 1), `copy` (B; only for a layer) | New op `SetLibrary {id, before, after}`, recorded as the fields that changed |
| B | **A layer's copy,** inside A | `values` by registry key, tag letters included; `field_values`; `styles` (text styles, glands…); `fields` and `checks` (as `Standard` has today); `lists`: conductor colours, core schemes, channel points, potentials | With A |
| C | **The standard picked:** `Document.standard` becomes a library ID | Layers follow from `stands_on`, nearest first | `SetStandard`, now holding that ID |
| D | **Origin on a picked thing:** a style record and a report get `origin` | `library`, `key`, `hash` as taken. Edited in the project = its hash is no longer that one; worked out, not stored | `SetStyle`, `CreateReport`, `ModifyReport` |
| E | **Terminal type:** a 13th style catalogue, `terminal_type` | The row of `terminal_types.csv`, its `symbol` as library and number, and D | `SetStyle` |
| F | **A terminal names its type** by E, not by the number of an ISO symbol | `TerminalBlock`, `TypePart`, `TypeCount` | `ModifyDevice`, as now |

Symbols do not change: they have a copy, library, number, version and hash already. Parts on devices are 0.5.1 (SYM-10, SYM-35).

- **A to C replace today's `Standard`,** whose values, styles, field rules and checks are what a layer holds. Else a house style is kept in two places.
- **The ID of a type in E is made from its library and key,** so two branches, or a paste, that bring the same type give one record and not two.
- **TER-42.** The cause: `items::follow` writes the type back from the built-in symbol drawn (`type_of_connection_point`), and a symbol of one's own counts as feedthrough. With F the strip's own word counts, and the level is read from the point's key. Failing test first, on the demo.
- **FIL-8.** `resolve` ends at the layer copies, then at the program's value only for a key no copy has. While a copy's hash is that of the program's library, the program's ready-made values are used, so the normal case costs what it does now. About 70 places read a built-in with no project at hand (the eight values of `ecad-model` among them) and have to be given it: the largest part of the work.

## 2. Commands

| Command | In this step | Later |
| --- | --- | --- |
| New project, also from a template or script | Its first step takes ISO and the base (A to C) | |
| `libraries` (new, read only, for agents too) | What the project uses, versions, layers, groups off, what came from where | Library ▸ Libraries, step 6 |
| Placing or changing a terminal | Copies its type in the same step (E) | |
| Turning a group off, picking a standard, Update, Save to library | Stored shape and op only, with tests. No command | Steps 7, 7, 8 and 9 |

## 3. Undo, merge, restore, template

| | Libraries, layers, standard (A to C) | Types and origins (D to F) |
| --- | --- | --- |
| Undo | One op; an Update is one step with its symbols and types | As a style today |
| Merge | Each library is one unit, never value by value. Changed on one side: taken. On both: one question for each library, both versions named, nothing preselected | As today: a style record is one unit, a terminal field by field |
| Restore, template | The copy comes back with the drawing, in the one step; a new project keeps its template's | The same |
| Inspector | A chunk kind `library`, not written again when settings change; Raw and Readable, with a test | In the styles and devices it shows now |

## 4. Size

Estimated from today's ISO and base, as plain JSON through `zstd -1` (the real form is more compact):

| | Plain | Compressed | In a new project |
| --- | --- | --- | --- |
| **Proposed:** values, letters and four lists | 21 kB | 6.4 kB | **about 13 kB** |
| All eight lists as well | 31 kB | 8.8 kB | about 18 kB, over what the owner was told |

It counts twice because every stored thing stands in its step and in a snapshot. A new project is 110 kB today, of which 106 kB is free room, so the file should not grow at first. An origin adds roughly 50 bytes a type.
An Update will add what changed in its step, and one new copy (about 6 kB) at the next snapshot. Measured when built.

## 5. Later rows of 0.5.0

The rule (decisions.md, chapter 10) is that the number moves at the **first** change of a release, and later changes of that release keep it. 0.4.0 wrote 20, so all of 0.5.0 is 21 until its tag. **No later row has to be in this commit; those that store have to be in before the tag.** A field left out while blank keeps earlier 21 files readable.

| Row | What it will store | Now |
| --- | --- | --- |
| SYM-31, SYM-5 | Nothing more: A to D and the symbols' origins are what they need | Covered |
| SYM-67 smart symbols | A number of ways on the placed symbol; in the symbol, which part repeats | Not now: its design is not agreed. The number belongs on the placed symbol, so that the copy stays the library's and its hash holds |
| SYM-27 panel symbols | A front in the symbol | Not now: one more field of a symbol, left out while blank |
| SYM-60 variants, SYM-68 builder | What a symbol is a variant of; the builder by its design | Not now, the same |
| SYM-13 saved circuits | Nothing in a project: they stand in a library, and placed they are ordinary devices and wires | Nothing |

## 6. Not settled, with my proposal

1. **TER-14 against chapter 14.** The row says a list in the project of the types it *offers*; the owner settled that offering is each computer's. Proposal: the project's list is the types it *uses* (E), and the row is reworded.
2. **Editing a house style in the project.** The owner settled that it is not edited there, but **Save to library** is step 9. Taking the commands away now leaves no way to make a house style until then. Proposal: they stay and write to the company's layer, and go in step 9.
3. **A symbol taken from 1.3 while the project has 1.2 of that library.** Proposal: it is taken, the project's version stays 1.2, and the hashes say what differs.
4. **A default added to the program later,** which a project's copy lacks. Proposal: the program's value is used, and its first value is what the code did before, so nothing moves.
5. **A decision is reversed:** decisions.md, chapter 20, says a project follows a changed built-in. It and defaults.md change in the same commit, and brief 091 (numbered sets) is no longer needed.

**To know:** projects of version 20 are refused by name and left as they are, as at each version. From here on, a default changed during 0.5.0 no longer reaches existing projects or the demo until Update (step 8), so the demo is made anew when one changes.

## 7. Order of building

(1) A to C, with file, merge, template and inspector, and number 21; (2) values read from the copy, FIL-8; (3) D to F, TER-14, TER-42, `libraries`. A worker for each; guides, file-format.md, golden file and demo go with each.
