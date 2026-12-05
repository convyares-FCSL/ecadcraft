# Panel layout in 3D

An enclosure's panel can be laid out in a 3D program: ECAD writes the enclosure and its devices to a **panel
exchange file**, the 3D program builds the panel from it, and its 2D drawing comes back to an ECAD page. ECAD
itself draws nothing in 3D.

Words used here are in the [glossary](../reference/glossary.md). The file's contents are in the
[panel exchange file](../reference/panel-exchange.md) reference.

## Export for 3D

On `+CP1`'s panel layout page, with nothing selected, the right panel's **3D layout** section holds the file to
write (`<project folder>/+CP1.panel.json` until changed) and **Export for 3D**; its result row shows the message
below. The command does the same:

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

## Place the drawing from 3D

The 3D program writes its 2D drawing of the panel as a DXF and, beside it, a **drawing map**
(`<same name>.map.json`) that says where each device lies on the sheet.

In the same section, type the DXF's path under **Drawing** and click **Place drawing from 3D**; or run
`underlay {"location":"+CP1","path":"C:/Panels/Line 3 +CP1.dxf"}`. It reads both, keeps a copy of the DXF in the
project, and adds a drawn page after `+CP1`'s panel layout page with the drawing on it, fitted to the sheet:

`Placed Panel +CP1 (3D) on page 7 (1:1.41, 12 devices).`

- `map_path` names the map when it is not beside the DXF; without a map the drawing is lines only.
- `page` puts it on an empty drawn page instead of a new one; a page takes one drawing.
- `scale` (paper mm per sheet mm) sets the scale instead of fitting; `crop: false` draws the whole sheet rather
  than the map's drawing area.

The drawing sits on its own locked layer, under anything drawn on the page, and prints with it. It cannot be
moved or edited by picking it; `modifyunderlay {"page":…,"at":[x,y],"scale":0.5,"crop":false}` changes where it
sits, its scale or crop, and `dxf_path` / `map_path` the files it reads. `deleteunderlay {"page":…}` takes it
off the page; the page stays. Deleting the page (Book's **Delete**, or `deletepage`) takes its drawing with it, in one step.

With a map, the drawing knows its devices: right-click inside a device's outline and the wheel is that device's,
as for its symbol, with **Go to** its other views.

## Keep it up to date

On the drawing's page, with nothing selected, the right panel's **Drawing from 3D** section shows its status,
its DXF and map files, the export it was built from, its devices, its scale and **Crop**, what the DXF held that
is not drawn, and what changed since the map was built. Changing a file, the scale or the crop there is one step;
**Reload** reads the files again. `underlayinfo {"page":…}` says the same and records nothing:

| Status | Shown as | Means |
| --- | --- | --- |
| `current` | (nothing) | The files and the panel are as when it was read. |
| `changed` | `Changed in <program>` | The DXF or map on disk differs from the kept copy: reload it. |
| `missing` | `File missing; showing the kept copy` | The DXF is gone; the kept copy is drawn. |
| `map missing` | `Map file missing; showing the kept map` | The map file is gone; the kept map is used, and **Reload** keeps it. |
| `out of date` | `Out of date: 2 devices changed` | The panel changed since the 3D program read it; `changes` lists what, by tag (`-K07: tag (was -K01)`, `-K03: removed`). Export again. |
| `out of date` | `Out of date: its enclosure is gone` | The map's enclosure was deleted. |
| `cannot be checked` | `Cannot be checked: the enclosure is too large to export` | The enclosure is over the export's limits, so the map cannot be compared with it. |
| `unknown devices` | `1 device not in the project` | The map names devices the project lacks. |
| `no device map` | `Lines only` | Placed without a map. |

`reloadunderlay {"page":…}` reads the files again (a map whose file is gone is kept): unchanged files record nothing
(`The drawing has not changed.`); otherwise the new drawing replaces the old in one step, which `u` undoes.

Refusals: `The drawing has more than 200,000 shapes.`, `The drawing map is for another enclosure (+CP2).`,
`That page already has a drawing from 3D.`, `A drawing from 3D goes on a drawn page of its own, not a generated
or panel layout page.`, and a DXF or map that cannot be read, in words.

## Limits

- The section reads the files' status when the project changes or the page is shown again: a DXF written while
  the page is open shows as changed after the next edit, or on **Reload**.
- Hovering an outline shows nothing yet, and a click inside one does not select the device; the wheel does.
- A DXF over 16 MB, 200,000 shapes or 4,000,000 points, or one whose blocks explode to more than 2,000,000
  entities, and a map over 4 MiB, are refused. Hatches, images and 3D shapes in the
  DXF are not drawn; `underlayinfo` counts them (`skipped`).
- An enclosure with more than 10,000 devices, runs or cut-outs is refused, with no partial file.
