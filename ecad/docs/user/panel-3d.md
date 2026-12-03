# Panel layout in 3D

An enclosure's panel can be laid out in a 3D program: ECAD writes the enclosure and its devices to a **panel
exchange file**, the 3D program builds the panel from it, and its 2D drawing comes back to an ECAD page. ECAD
itself draws nothing in 3D.

Words used here are in the [glossary](../reference/glossary.md). The file's contents are in the
[panel exchange file](../reference/panel-exchange.md) reference.

## Export for 3D

`panelexport {"location":"+CP1","path":"C:/Panels/Line 3 +CP1.panel.json"}` writes enclosure `+CP1` to the file
and records nothing:

`Wrote +CP1 for 3D: 3 devices, 1 rail, 1 trunking run (2 without a size, 1 not in panel yet), C:/Panels/Line 3 +CP1.panel.json.`

The file holds the enclosure, its plate and door, its rails, trunking and cut-outs, and every device of `+CP1`
except those mounted elsewhere, each with its id, tag, part, datasheet values and footprint. A device not in
panel yet, or with no size, is exported all the same; the message counts them. Exporting again with nothing
changed writes the same bytes, with the same **fingerprint** (the reply's `fingerprint`).

Without `path`, the reply holds the file's content (`exchange`): the form an agent uses, since agents name no
files.

Refusals: `+CP1 has no enclosure; add its panel layout page first.`, `+CP9 is not in the project's location
list.`, `Cannot write C:/…: <reason>.`

## Limits

- Export is a command only; the panel layout page has no button for it yet.
- An enclosure with more than 10,000 devices, runs or cut-outs is refused, with no partial file.
