# Panel exchange file

The file ECAD writes for a 3D program: one enclosure, its faces, rails, trunking and cut-outs, and every device
of its location with its stable id. A 3D program builds the panel from it and names the devices back by id in
its drawing map. ECAD writes it with **Export for 3D** or the `panelexport` command; the steps are in the user
guide [Panel layout in 3D](../user/panel-3d.md).

## The file (`ecad.panel-exchange`, version 4)

- JSON, UTF-8, written in canonical form: keys sorted, no space outside text, one newline at the end. Exporting
  the same enclosure twice with nothing changed gives the same bytes.
- Lengths are millimetres, as numbers, finite and within ±100,000.
- Ids are a prefix and all 32 hex digits: `prj-…` (the project), `enc-…` (the enclosure), `pni-…` (a rail, trunking run or cut-out),
  `cmp-…` (a device), `loc-…` (a location). They never change; a device's `tag` and a location's designation can.
- A face is one word of a closed list: `plate`, `door`, `left`, `right`, `top`, `bottom`, left and right as seen from the
  front. ECAD places on the plate and the door only, so it writes only those two.
- Other words are ECAD's own: axes `horizontal` and `vertical`; rail profiles `ts35x7.5`,
  `ts35x15`, `ts15`; trunking styles `slotted`, `closed`, `tray`; mountings `rail`, `plate`, `door`.
- Every key is always written; a value that is not set is `null`.

| Key | Holds |
| --- | --- |
| `format`, `version` | `ecad.panel-exchange` and `4`. |
| `fingerprint` | The SHA-256, as 64 lower-case hex digits, of the file's canonical JSON with `fingerprint`, `drawing_taken`, `project`, the enclosure's `description` and each device's `description` left out: it covers only what a drawing from 3D depends on, so renaming the project or describing a device does not make a drawing out of date. ECAD writes it, and a 3D program copies it into its drawing map as it is; a reader may compute it by this rule to refuse a file changed by hand (the SolidCraft plugin does). |
| `project` | `id` (`prj-…`), which stays when the project is renamed or saved under another name, and `name`, the project's title. |
| `enclosure` | `id`; `location` and `description` (the location's description 1); `size` (width, height, depth); `plate` and `door` (width, height; `door` is `null` for an enclosure without one); `part`. |
| `frame` | The plate frame in words (below). |
| `drawing_taken` | The `fingerprint` of the [panel drawing file](panel-drawing.md) this enclosure last took, or `null` when it has taken none. A 3D program copies it into the next one it writes, which tells ECAD that the drawing was made after that update. It is not in this file's fingerprint: taking a drawing does not make one out of date. |
| `runs` | Rails (`kind: "rail"`, `profile`) and trunking runs (`kind: "trunking"`, `width`, `depth`, `style`), in the order of their numbers: the plate's before the door's, then top to bottom, then left to right. The nth rail is ECAD's `Rail n` and the nth trunking run its `Trunking n`. Of each: `id`, `enclosure`, `face`, `from` (the run's left or bottom end, on its centre line), `length`, `axis`, `part`. |
| `cut_outs` | Holes drawn on a face: `id`, `enclosure`, `face`, `at` (the centre), `shape`, `note`. |
| `devices` | `id`, `enclosure`, `location`, `tag`, `description`, `part`, `size` (width, height, depth, a terminal strip as wide as its positions times its pitch, as on the panel layout page; `null` when the device has no size or its size has no depth), `mounting`, `cut_out`, `pitch` (a terminal strip's width per position), `placement`. |
| `enclosure`, on an entry | The `enc-…` id of the enclosure the run, cut-out or device is in: the file's `enclosure.id`, as a file holds one. |
| `location` | `id` (`loc-…`) and `designation`, the full one (`+CP1+DOOR`). A device's is its own: the enclosure's or one under it. |
| `part` | `manufacturer_part_no`, `manufacturer`, `supplier_part_no`. |
| `shape`, `cut_out` | `{"round": diameter}` or `{"rect": [width, height]}`. |
| `placement` | `face`, `at` (the footprint's centre), `turn` (0, 90, 180 or 270 degrees anticlockwise), `rail` (the rail's `pni-…` id, or `null`). |

**Which devices.** Every device whose location is the enclosure's, or one under it with no enclosure of its own between,
except those mounted `elsewhere`, in natural
tag order (`-K2` before `-K10`), untagged devices last by id. `placement: null` is a device not in panel yet; a
3D program sets it aside. `size: null` is a device with no datasheet size; a 3D program draws a placeholder and
says so.

**Locations.** An enclosure's location may be at the top level (`+CP1`) or under another (`+CP1+A`). A designation is for
people to read: a reader takes nothing from its parts. That `+CP1+A` and `+CP1+B` start alike does not say that the two
cabinets stand together. Locations are made and renamed in ECAD only.

**The frame and the door.** Positions are face millimetres from the face's bottom-left corner, as on ECAD's panel
layout page. On the plate: x right, y up, z out of the plate towards the door, origin the plate's bottom-left
corner. The door is given as seen from outside, as the operator sees it: x right and y up seen from in front of
the enclosure, so its directions are the plate's. With the plate and door centred on the enclosure's front, a
door point (x, y) is at plate x = x − (door width − plate width) / 2 and plate y = y − (door height − plate height) / 2,
at the door. Seen from inside the door (its back, where a door device's body is), x mirrors: x from the
back's bottom-left = door width − x.

**Limits.** At most 10,000 devices, 10,000 runs and 10,000 cut-outs; an enclosure with more is refused in words
and no partial file is written. A reader of the file refuses an unknown `format`, any other `version`, an unknown
key or face word, an entry of another enclosure, a location that is not an id and a designation, a length that is not a
finite number within ±100,000 mm, a `drawing_taken` that is not 64 hex digits, and a fingerprint that does not match the content. Any change of shape is a new version;
an older file is refused, and the refusal says to export the panel again.

### Example

The enclosure of ECAD's own test (`ecad-electrical`, `panel::exchange`): `-K01` on the rail, `-S01` in the door,
at `+CP1+DOOR`, with a 22.5 mm hole, `-F01` with no size and not in panel yet. A test reads this example with ECAD's
reader, so it
stays exact.

<!-- exchange example -->
```json
{
  "cut_outs": [],
  "devices": [
    {
      "cut_out": null,
      "description": null,
      "enclosure": "enc-00000000000000000000000000000020",
      "id": "cmp-00000000000000000000000000000053",
      "location": {
        "designation": "+CP1",
        "id": "loc-00000000000000000000000000000010"
      },
      "mounting": null,
      "part": {
        "manufacturer": null,
        "manufacturer_part_no": null,
        "supplier_part_no": null
      },
      "pitch": null,
      "placement": null,
      "size": null,
      "tag": "-F01"
    },
    {
      "cut_out": null,
      "description": null,
      "enclosure": "enc-00000000000000000000000000000020",
      "id": "cmp-00000000000000000000000000000051",
      "location": {
        "designation": "+CP1",
        "id": "loc-00000000000000000000000000000010"
      },
      "mounting": "rail",
      "part": {
        "manufacturer": "Maker",
        "manufacturer_part_no": "3RT2016-1BB41",
        "supplier_part_no": null
      },
      "pitch": null,
      "placement": {
        "at": [
          62.5,
          600.0
        ],
        "face": "plate",
        "rail": "pni-00000000000000000000000000000040",
        "turn": 0
      },
      "size": [
        45.0,
        90.0,
        75.0
      ],
      "tag": "-K01"
    },
    {
      "cut_out": {
        "round": 22.5
      },
      "description": null,
      "enclosure": "enc-00000000000000000000000000000020",
      "id": "cmp-00000000000000000000000000000052",
      "location": {
        "designation": "+CP1+DOOR",
        "id": "loc-00000000000000000000000000000011"
      },
      "mounting": "door",
      "part": {
        "manufacturer": null,
        "manufacturer_part_no": null,
        "supplier_part_no": null
      },
      "pitch": null,
      "placement": {
        "at": [
          300.0,
          500.0
        ],
        "face": "door",
        "rail": null,
        "turn": 0
      },
      "size": null,
      "tag": "-S01"
    }
  ],
  "drawing_taken": null,
  "enclosure": {
    "description": null,
    "door": [
      600.0,
      800.0
    ],
    "id": "enc-00000000000000000000000000000020",
    "location": {
      "designation": "+CP1",
      "id": "loc-00000000000000000000000000000010"
    },
    "part": {
      "manufacturer": null,
      "manufacturer_part_no": null,
      "supplier_part_no": null
    },
    "plate": [
      530.0,
      730.0
    ],
    "size": [
      600.0,
      800.0,
      250.0
    ]
  },
  "fingerprint": "14f4049ed710f2d06ff0aed19b18191ecf502f6e8fb080cf6e7755754c391829",
  "format": "ecad.panel-exchange",
  "frame": "x right, y up, z out of the plate towards the door; origin: the plate's bottom-left corner",
  "project": {
    "id": "prj-00000000000000000000000000000001",
    "name": null
  },
  "runs": [
    {
      "axis": "horizontal",
      "depth": 80.0,
      "enclosure": "enc-00000000000000000000000000000020",
      "face": "plate",
      "from": [
        40.0,
        660.0
      ],
      "id": "pni-00000000000000000000000000000041",
      "kind": "trunking",
      "length": 450.0,
      "part": {
        "manufacturer": null,
        "manufacturer_part_no": null,
        "supplier_part_no": null
      },
      "style": "slotted",
      "width": 60.0
    },
    {
      "axis": "horizontal",
      "enclosure": "enc-00000000000000000000000000000020",
      "face": "plate",
      "from": [
        40.0,
        600.0
      ],
      "id": "pni-00000000000000000000000000000040",
      "kind": "rail",
      "length": 450.0,
      "part": {
        "manufacturer": null,
        "manufacturer_part_no": null,
        "supplier_part_no": null
      },
      "profile": "ts35x7.5"
    }
  ],
  "version": 4
}
```

## The exchange folder and its list (`ecad.panel-index`, version 1)

In the window, ECAD and the 3D program exchange these files in one folder per person on a computer, `ECADCraft/3D link` in the
home folder, so that a 3D program that asks which folders it may use is told once:

```text
ECADCraft/3D link/
  index.json                          the panels waiting, written by ECAD
  Pump station 0a1b2c3d4e5f/          one subfolder per project
    +CP1.panel.json                   written by ECAD
    +CP1.dxf                          written by the 3D program
    +CP1.map.json                     written by the 3D program, last
```

- A subfolder's name is the project's title, as far as Windows takes it as a name and at most 60 characters, a space and the
  first 12 digits of the project's id. ECAD finds it by those digits, so a renamed project keeps its subfolder under the old title.
- A file's name is the enclosure's location. A location that cannot be a file name on Windows is changed so that it can, and
  part of the enclosure's id is added.
- A 3D program writes the drawing beside the exchange file it read, with the same name before the ending. ECAD takes the
  drawing whose map names the enclosure, the newest if there are two.
- Each file is written whole beside its place and then renamed into it, so nobody reads half of one.

`index.json` lists the panels waiting, for a program that cannot list a folder. ECAD writes it anew from the files that are
there, on each export and when Panels ▸ 3D is opened: a file that is damaged or lies in another project's subfolder is not in it.

| Key | Holds |
| --- | --- |
| `format`, `version` | `ecad.panel-index` and `1`. |
| `panels` | The panels, newest first, at most 200, one per enclosure of a project. |
| `project` | `id` (`prj-…`) and `title` (`null` when it has none), as exported. |
| `designation` | The enclosure's location, `+CP1`. |
| `file` | The panel exchange file from the folder's root, with `/`. |
| `exported` | When, in the computer's time with its offset. |
| `devices` | How many devices it holds. |

```json
{
  "format": "ecad.panel-index",
  "version": 1,
  "panels": [
    { "project": { "id": "prj-0a1b2c3d4e5f00000000000000000001", "title": "Pump station" }, "designation": "+CP1",
      "file": "Pump station 0a1b2c3d4e5f/+CP1.panel.json", "exported": "2026-03-04T15:06:07+01:00", "devices": 12 }
  ]
}
```

## The drawing map (`ecad.panel-drawing`, version 3)

A 3D program writes one beside each sheet's DXF (`<sheet>.dxf` and `<sheet>.map.json`): where each device's
outline lies on the sheet, view by view. ECAD reads it with the DXF when it places or reloads a drawing from 3D,
and uses it to pick devices on the drawing and to tell whether the drawing is out of date. A drawing with no map
is shown as lines only.

| Key | Holds |
| --- | --- |
| `format`, `version` | `ecad.panel-drawing` and `3`. |
| `made_by` | The program that made it (`SolidCraft 0.4`); optional. ECAD names it when the drawing changed. |
| `built_from` | The `fingerprint` of the panel exchange file the drawing was built from. |
| `dxf` | The DXF this map belongs to: `bytes`, its length, and `sha256`, optional: the SHA-256 of its bytes as 64 lower-case hex digits. A 3D program should always give it; one that cannot read back a large DXF it wrote gives the length only. |
| `enclosure` | The enclosure's `enc-…` id. |
| `sheet` | `name`; `size` (width, height); `drawing_area`, optional: the bottom-left and top-right corners of the space inside the border and outside the title block, or the part of it the views take up, which ECAD can crop to; both within the sheet, the first below and left of the second. |
| `views` | Each with `name`, `looks_at` (a face's word, or `other` for a view of no one face, such as a section), `scale` (optional: the scale the view is drawn at, sheet mm per real mm, so `0.2` is 1:5; more than 0 and at most 1; a 3D program should always give it) and `devices`: `id` (`cmp-…`), `enclosure`, `location`, `tag` (optional, as it was), `outline` (a closed polygon of 3 to 64 points, each within the sheet). A device may be in several views. |
| `devices` | Optional: every device of the exchange file the 3D was built from, once each. `id` (`cmp-…`); `enclosure`; `location`; `exported`, as the exchange file gave it; `in_3d`, as it stands in 3D now, left out when it is no longer there (its `placement` is left out when it stands on neither face). Each side holds `placement` (`face`, `at`, and `rail` when known), `size` (width, height, depth, before any turn on the face), `manufacturer` and `manufacturer_part_no`; what is not known is left out or `null`. |

`enclosure` and `location` are on every entry, in a view and in `devices`, as the exchange file gave them: the device's
enclosure, which is the map's, and its own location's `id` and `designation`. A face is a word of the exchange file's list.
ECAD places on the plate and the door only, so it treats a place on another face as not known.

Coordinates are sheet millimetres, the DXF's own, from the sheet's bottom-left corner.

**Two files, one drawing.** A 3D program puts the DXF in place first and the map last. ECAD reads both and refuses a pair whose
DXF is not the one `dxf` names (`The drawing C:/… and its map do not belong together`), so a drawing half sent is never placed: by
length and SHA-256, or, with no SHA-256, by length and by the map being no older than the DXF. In the exchange folder a DXF
with no map beside it is refused too. Elsewhere it is a drawing of lines only. Files an agent passes as text are not checked
this way.

**Tags.** ECAD draws each device's tag from the map, horizontally in the middle of its outline, in every view
(plate, door and others). The DXF is drawn as the 3D program wrote it, so a door view in the DXF shows; a
program that draws a door view lists it in the map, with its devices, so they are tagged too. A 3D program that also writes
tag text into the DXF (for other viewers) puts it on the DXF layer `ECAD-TAGS`. ECAD leaves that layer out of a
drawing that has a map, so each tag shows once; a drawing without a map draws it like any other layer.

**What changed.** From `devices` ECAD names each device that was moved, resized or given another part, in ECAD since the
export (`exported` against the project now) or in 3D (`exported` against `in_3d`). Lengths within 0.5 mm are the same, and
a value one side lacks is not compared. A map without `devices` names only tags, locations, additions and removals.

**Locations renamed or changed.** ECAD compares each device's `location` with its location now: the same `id` with another
designation was renamed; another `id` is another location. The project keeps the map but not these locations, so ECAD names
the devices only while the map's file is where it was read from and unchanged. For a drawing placed from data, as an agent
does, it says that something else changed, not whose location.

**Scale.** A view's `scale` is kept with the map. ECAD shows the drawing's scale on paper, which is the first plate view's
scale (else the first view's that has one) times the scale it is placed at: a 1:5 view placed 1:1 shows `1:5`,
placed at 1:1.41 it shows `1:7.07`. Without any view scale, ECAD shows only the placement scale. A scale that is
not more than 0 and at most 1 is refused, naming the view (`view 2's scale is not a number more than 0 and at
most 1`).

**Limits.** The file at most 4 MiB; at most 64 views, 10,000 devices in a view and 100,000 in all; texts at most
256 characters; every number finite and within ±10,000 mm; a device at most once in a view and once in
`devices`, and in one location; no entry of another enclosure; lengths in `devices` within ±100,000 mm, no size below 0.
Anything else is
refused in words (`The drawing map is not one ECAD can read: view 3 has a point outside the sheet.`). An unknown
key or another version is refused; for an older one the refusal says to export the panel again.

### Example

```json
{
  "format": "ecad.panel-drawing",
  "version": 3,
  "made_by": "A 3D program 1.0",
  "built_from": "9f2c9f2c9f2c9f2c9f2c9f2c9f2c9f2c9f2c9f2c9f2c9f2c9f2c9f2c9f2c9f2c",
  "dxf": { "bytes": 48213, "sha256": "4b1d4b1d4b1d4b1d4b1d4b1d4b1d4b1d4b1d4b1d4b1d4b1d4b1d4b1d4b1d4b1d" },
  "enclosure": "enc-00000000000000000000000000000020",
  "sheet": { "name": "Panel +CP1", "size": [420, 297], "drawing_area": [[10, 10], [410, 240]] },
  "views": [
    { "name": "Front", "looks_at": "plate", "scale": 0.2,
      "devices": [ { "id": "cmp-00000000000000000000000000000051", "enclosure": "enc-00000000000000000000000000000020",
                     "location": { "id": "loc-00000000000000000000000000000011", "designation": "+CP1+RAIL1" }, "tag": "-K01",
                     "outline": [[112, 140], [123, 140], [123, 162], [112, 162]] } ] },
    { "name": "Door", "looks_at": "door", "devices": [] }
  ],
  "devices": [
    { "id": "cmp-00000000000000000000000000000051", "enclosure": "enc-00000000000000000000000000000020",
      "location": { "id": "loc-00000000000000000000000000000011", "designation": "+CP1+RAIL1" },
      "exported": { "placement": { "face": "plate", "at": [62.5, 600], "rail": "pni-00000000000000000000000000000040" },
                    "size": [45, 90, 75], "manufacturer": "Maker", "manufacturer_part_no": "3RT2016-1BB41" },
      "in_3d": { "placement": { "face": "plate", "at": [102.5, 600] }, "size": [45, 90, 75], "manufacturer_part_no": "3RT2016-1BB41" } }
  ]
}
```
