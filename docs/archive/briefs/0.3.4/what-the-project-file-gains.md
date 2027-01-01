Historical record (2026-12-30). Not current; see [reference/file-format.md](../../../reference/file-format.md), [reference/fields.md](../../../reference/fields.md).

# All that 0.3.4 adds to the project file

1. **SET-17, own fields.** Today: five for a device, a cable, an enclosure, a loose item and a page, a name only. Now: five each for ten kinds of thing, the five more being a wire, a terminal, a connector, PLC and a location. Each field has a name, a kind (text, number, list with its values) and whether it prints. For a device "prints" is the existing `text.user_1.show` to `text.user_5.show`: never stored twice. Which PLC thing has them (node, slot or channel) is settled by `docs/design/plc.md` and the row. A value that does not fit its kind is kept and pointed out, never refused. A blank costs nothing in the file.
2. **`Report.join`** (REP-42: rows that say the same joined into one, off as built) and **`OutputSettings.numbering`** (REP-41: as in the project, or counted from the first page printed). Only the field, its command and its record.
3. **The commands and the lists:** the values can be set and read by command for all ten kinds, are in the properties of the thing where the five kinds of today have them, as columns in its list, and in what is searched.
4. Merge, compare, copy and paste, undo, the inspector's Raw and Readable views, **Use as template** (the table in `ecad-engine/tests/all/project/template_fields.rs`: names kept, values emptied) and the exports know the new fields, each with a test.
5. The marker-text test of the template takes about 20 s: make it quicker with the same proof, or say why it can't be.
The guides, `docs/reference/fields.md`, words in three languages and the rows (`W`) in the same commits. Run: fmt, layers, clippy of the workspace, all tests of `ecad-model`, `ecad-file`, `ecad-store`, `ecad-electrical` and `ecad-engine`, and the app's tests you touch.
