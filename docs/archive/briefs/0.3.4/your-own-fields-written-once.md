Historical record (2026-12-31). Not current; see [reference/fields.md](../../../reference/fields.md), [developer/guards.md](../../../developer/guards.md).

# Your own fields written once

Roadmap rows: TOOL-66.

Why, in the owner's words: hand-written lists in place of common functions have cost us before, as one update has to be made in dozens of places.
Today `User1..User5` are written out for each of ten kinds in `FieldId` (ecad-model objects/fields.rs), in each report's column list (objects/report.rs, 108 lines), look.rs, title_block.rs, and again in lists and reports (about 270 lines in 20 files).

1. **Hold what is there first:** a test over all ten kinds and five fields: the stored words (`wire.user_1`), names, order, headings, each report's columns, CSV, and what an agent is offered (JSON schema). It passes before and after. The canonical bytes, the golden project and the record version do not change.
2. **One value:** `FieldId` has one variant for an own field, of a kind and a number. Each column list has one variant holding the number. Parsing, writing and listing are done once, by the types that exist (`UserFieldNo`, `Object`).
3. **One column:** one shared function gives a list its own-field columns, headings, cells, editing and search; every list, report, property panel, title block and drawn text uses it. No `match` names a number, and none names the kinds but the one table of them.
4. **A guard:** a check in the lint fails when a numbered own field is written out in code outside that table (tests may).
5. **Proof:** how many files a sixth field and an eleventh kind would touch, tried in a scratch change that you take out again. Aim: one line for a field; for a kind, its row in the table and where its values are stored and shown.
Speed: listing and drawing are no slower on the large sample. Lines of code go down.
Left by the own-fields job, to go in with this one: (a) a value that does not fit its kind is a row in Checks, a Note, which can be turned off and ignored, with its topic in Help; (b) in a table cell a list's value is picked, not typed; (c) a connector's or PLC slot's value shows in Devices and the parts list by its own column, not only under a device field of the same name.
(e) Settings ▸ Your own fields is a wall of 50 boxes, nearly all empty. Make it one table: a row for each field that has a name (what it is on, name, kind, its list, prints), and **+ Field** that asks which kind of thing. Five for each stays the most.
