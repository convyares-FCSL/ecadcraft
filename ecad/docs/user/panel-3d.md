# Panel layout in 3D

An enclosure's panel can be laid out in a 3D program: ECAD writes the enclosure and its devices to a **panel
exchange file**, the 3D program builds the panel from it, and its 2D drawing comes back to an ECAD page. ECAD
itself draws nothing in 3D.

Words used here are in the [glossary](../reference/glossary.md). The file's contents are in the
[panel exchange file](../reference/panel-exchange.md) reference.

## Export for 3D

On `+CP1`'s panel layout page, with nothing selected, the right panel's **3D layout** section holds the file to
write (`<project folder>/+CP1.panel.json` until changed) and **Export for 3D**; the message below shows whole
under the section. The command does the same:

`panelexport {"location":"+CP1","path":"C:/Panels/Line 3 +CP1.panel.json"}` writes enclosure `+CP1` to the file
and records nothing:

`Wrote +CP1 for 3D: 3 devices, 1 rail, 1 trunking run (2 without a size, 1 not in panel yet), C:/Panels/Line 3 +CP1.panel.json.`

The file holds the enclosure, its plate and door, its rails, trunking and cut-outs, and every device of `+CP1`
except those mounted elsewhere, each with its id, tag, part, datasheet values and footprint. A device not in
panel yet, or with no size, is exported all the same; the message counts them. Exporting again with nothing
changed writes the same bytes, with the same **fingerprint** (the reply's `fingerprint`).

A relative `path` is read from the project's folder. Without `path`, the reply holds the file's content (`exchange`): the form an agent uses, since agents name no
files.

Ctrl+K finds these as `export 3d`, `place drawing from 3d` and `reload drawing`: each opens the command line
with the command and its fields to fill in (the page shown is filled in for Reload).

Refusals: `+CP1 has no enclosure; add its panel layout page first.`, `+CP9 is not in the project's location
list.`, `Cannot write C:/…: <reason>.`

## Place the drawing from 3D

The 3D program writes its 2D drawing of the panel as a DXF and, beside it, a **drawing map**
(`<same name>.map.json`) that says where each device lies on the sheet.

In the same section, type the DXF's path under **Drawing** and click **Place drawing from 3D**; or run
`underlay {"location":"+CP1","path":"C:/Panels/Line 3 +CP1.dxf"}`. It reads both, keeps a copy of the DXF in the
project, and adds a drawn page after `+CP1`'s panel layout page with the drawing on it, fitted inside the page's
frame and above its title block. The new page opens, with this message under its **Drawing from 3D** section:

`Placed Panel +CP1 (3D) on page 7 (1:1.41, 12 devices).`

- `map_path` names the map when it is not beside the DXF; without a map the drawing is lines only.
- A file under the project's folder is kept by its path relative to that folder, so the project folder can be
  moved or shared with its 3D files beside it; a file elsewhere is kept by its full path.
- `page` puts it on an empty drawn page instead of a new one; a page takes one drawing.
- `scale` (paper mm per sheet mm) sets the scale instead of fitting; `crop: false` draws the whole sheet rather
  than the map's drawing area. A map without a drawing area cannot be cropped: the whole sheet, the 3D
  program's own frame and title block included, is drawn inside the page's frame.

The drawing sits on its own locked layer, under anything drawn on the page, and prints with it. It cannot be
moved or edited by picking it; `modifyunderlay {"page":…,"at":[x,y],"scale":0.5,"crop":false}` changes where it
sits, its scale or crop, and `dxf_path` / `map_path` the files it reads. `deleteunderlay {"page":…}` takes it
off the page; the page stays. Deleting the page (Book's **Delete**, or `deletepage`) takes its drawing with it, in one step.

With a map, each device's tag, as the map gives it, is drawn horizontally in the middle of its outline, in every
view the map has (the door's too), so the DXF need not
carry the tags; tag text the 3D program writes on the DXF layer `ECAD-TAGS` is left out, so each tag shows once.
The drawing knows its devices: right-click inside a device's outline and the wheel is that device's,
as for its symbol, with **Go to** its other views.

## Keep it up to date

On the drawing's page, with nothing selected, the right panel's **Drawing from 3D** section shows its status,
its DXF and map files, the export it was built from, its devices, its scale and **Crop**, what the DXF held that
is not drawn, and what changed since the map was built. The status is a pill: a tick when current, a dot
otherwise. When the map gives its views' scale, the section's head and its **Drawing scale** row show the scale the
drawing shows the panel at on paper (`1:5`; the view's scale times the placement scale), and `underlayinfo` gives
it as `drawing_scale`; **Scale** is the scale the sheet is placed at. Changing a file, the scale or the crop there is one step; **Reload** reads the files again, and its
message shows under the section. `underlayinfo {"page":…}` says the same and records nothing:

| Status | Shown as | Means |
| --- | --- | --- |
| `current` | `Current` | The files and the panel are as when it was read. |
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
  There is no **Go to ▸ Drawing from 3D** from a symbol, no **Export again** in the section, and no link from
  its devices to the Devices panel yet.
- `changes` names tags, additions and removals only. A device resized, re-parted or moved since the export is
  not named: the list says `something else changed (sizes, parts, places, rails, trunking or the enclosure)`.
- Cropping keeps only the shapes wholly inside the drawing area: a line that crosses its edge is left out, and
  an arc is judged by its whole circle.
- A DXF over 16 MB, 200,000 shapes or 4,000,000 points, or one whose blocks explode to more than 2,000,000
  entities, and a map over 4 MiB, are refused. Hatches, images and 3D shapes in the
  DXF are not drawn; `underlayinfo` counts them (`skipped`).
- An enclosure with more than 10,000 devices, runs or cut-outs is refused, with no partial file.
