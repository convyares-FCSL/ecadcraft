# Panel exchange file

The file ECAD writes for a 3D program: one enclosure, its faces, rails, trunking and cut-outs, and every device
of its location with its stable id. A 3D program builds the panel from it and names the devices back by id in
its drawing map. ECAD writes it with **Export for 3D** or the `panelexport` command; the steps are in the user
guide [Panel layout in 3D](../user/panel-3d.md).

## The file (`ecad.panel-exchange`, version 1)

- JSON, UTF-8, written in canonical form: keys sorted, no space outside text, one newline at the end. Exporting
  the same enclosure twice with nothing changed gives the same bytes.
- Lengths are millimetres, as numbers, finite and within ±100,000.
- Ids are a prefix and all 32 hex digits: `enc-…` (the enclosure), `pni-…` (a rail, trunking run or cut-out),
  `cmp-…` (a device). They never change; a device's `tag` can.
- Words are ECAD's own: faces `plate` and `door`; axes `horizontal` and `vertical`; rail profiles `ts35x7.5`,
  `ts35x15`, `ts15`; trunking styles `slotted`, `closed`, `tray`; mountings `rail`, `plate`, `door`.
- Every key is always written; a value that is not set is `null`.

| Key | Holds |
| --- | --- |
| `format`, `version` | `ecad.panel-exchange` and `1`. |
| `fingerprint` | The SHA-256, as 64 lower-case hex digits, of the file's canonical JSON with `fingerprint`, `project`, the enclosure's `description` and each device's `description` left out: it covers only what a drawing from 3D depends on, so renaming the project or describing a device does not make a drawing out of date. ECAD writes it, and a 3D program copies it into its drawing map as it is; a reader may compute it by this rule to refuse a file changed by hand (the SolidCraft plugin does). |
| `project.name` | The project's title. |
| `enclosure` | `id`; `location` (its code, `+CP1`) and `description` (the location's description 1); `size` (width, height, depth); `plate` and `door` (width, height; `door` is `null` for an enclosure without one); `part`. |
| `frame` | The plate frame in words (below). |
| `runs` | Rails (`kind: "rail"`, `profile`) and trunking runs (`kind: "trunking"`, `width`, `depth`, `style`): `id`, `face`, `from` (the run's left or bottom end, on its centre line), `length`, `axis`, `part`. |
| `cut_outs` | Holes drawn on a face: `id`, `face`, `at` (the centre), `shape`, `note`. |
| `devices` | `id`, `tag`, `description`, `part`, `size` (width, height, depth; `null` when the device has no size or its size has no depth), `mounting`, `cut_out`, `pitch` (a terminal strip's width per position), `placement`. |
| `part` | `manufacturer_part_no`, `manufacturer`, `supplier_part_no`. |
| `shape`, `cut_out` | `{"round": diameter}` or `{"rect": [width, height]}`. |
| `placement` | `face`, `at` (the footprint's centre), `turn` (0, 90, 180 or 270 degrees anticlockwise), `rail` (the rail's `pni-…` id, or `null`). |

**Which devices.** Every device whose location is the enclosure's, except those mounted `elsewhere`, in natural
tag order (`-K2` before `-K10`), untagged devices last by id. `placement: null` is a device not in panel yet; a
3D program sets it aside. `size: null` is a device with no datasheet size; a 3D program draws a placeholder and
says so.

**The frame and the door.** Positions are face millimetres from the face's bottom-left corner, as on ECAD's panel
layout page. On the plate: x right, y up, z out of the plate towards the door, origin the plate's bottom-left
corner. The door is given as seen from outside, as the operator sees it: x right and y up seen from in front of
the enclosure, so its directions are the plate's. With the plate and door centred on the enclosure's front, a
door point (x, y) is at plate x = x − (door width − plate width) / 2 and plate y = y − (door height − plate height) / 2,
at the door. Seen from inside the door (its back, where a door device's body is), x mirrors: x from the
back's bottom-left = door width − x.

**Limits.** At most 10,000 devices, 10,000 runs and 10,000 cut-outs; an enclosure with more is refused in words
and no partial file is written. A reader of the file refuses an unknown `format`, any other `version`, an unknown
key, a length that is not a finite number within ±100,000 mm, and a fingerprint that does not match the content.
Any change of shape is a new version.

### Example

The enclosure of ECAD's own test (`ecad-electrical`, `panel::exchange`): `-K01` on the rail, `-S01` in the door
with a 22.5 mm hole, `-F01` with no size and not in panel yet. A test reads this example with ECAD's reader, so it
stays exact.

<!-- exchange example -->
```json
{
  "cut_outs": [],
  "devices": [
    {
      "cut_out": null,
      "description": null,
      "id": "cmp-00000000000000000000000000000053",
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
      "id": "cmp-00000000000000000000000000000051",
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
      "id": "cmp-00000000000000000000000000000052",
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
  "enclosure": {
    "description": null,
    "door": [
      600.0,
      800.0
    ],
    "id": "enc-00000000000000000000000000000020",
    "location": "+CP1",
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
  "fingerprint": "ee6fbecee3be2b81c3abe0ac0f1cebe553f6eadb14f9e560b2680284b2688fa3",
  "format": "ecad.panel-exchange",
  "frame": "x right, y up, z out of the plate towards the door; origin: the plate's bottom-left corner",
  "project": {
    "name": null
  },
  "runs": [
    {
      "axis": "horizontal",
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
    },
    {
      "axis": "horizontal",
      "depth": 80.0,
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
    }
  ],
  "version": 1
}
```

## The drawing map (`ecad.panel-drawing`, version 1)

A 3D program writes one beside each sheet's DXF (`<sheet>.dxf` and `<sheet>.map.json`): where each device's
outline lies on the sheet, view by view. ECAD reads it with the DXF when it places or reloads a drawing from 3D,
and uses it to pick devices on the drawing and to tell whether the drawing is out of date. A drawing with no map
is shown as lines only.

| Key | Holds |
| --- | --- |
| `format`, `version` | `ecad.panel-drawing` and `1`. |
| `made_by` | The program that made it (`SolidCraft 0.4`); optional. ECAD names it when the drawing changed. |
| `built_from` | The `fingerprint` of the panel exchange file the drawing was built from. |
| `enclosure` | The enclosure's `enc-…` id. |
| `sheet` | `name`; `size` (width, height); `drawing_area`, optional: the bottom-left and top-right corners of the space inside the border and outside the title block, or the part of it the views take up, which ECAD can crop to; both within the sheet, the first below and left of the second. |
| `views` | Each with `name`, `looks_at` (`plate`, `door` or `other`), `scale` (optional: the scale the view is drawn at, sheet mm per real mm, so `0.2` is 1:5; more than 0 and at most 1; a 3D program should always give it) and `devices`: `id` (`cmp-…`), `tag` (optional, as it was), `outline` (a closed polygon of 3 to 64 points, each within the sheet). A device may be in several views. |
| `devices` | Optional: every device of the exchange file the 3D was built from, once each. `id` (`cmp-…`); `exported`, as the exchange file gave it; `in_3d`, as it stands in 3D now, left out when it is no longer there (its `placement` is left out when it stands on neither face). Each side holds `placement` (`face`, `at`, and `rail` when known), `size` (width, height, depth, before any turn on the face), `manufacturer` and `manufacturer_part_no`; what is not known is left out or `null`. |

Coordinates are sheet millimetres, the DXF's own, from the sheet's bottom-left corner.

**Tags.** ECAD draws each device's tag from the map, horizontally in the middle of its outline, in every view
(plate, door and others). The DXF is drawn as the 3D program wrote it, so a door view in the DXF shows; a
program that draws a door view lists it in the map, with its devices, so they are tagged too. A 3D program that also writes
tag text into the DXF (for other viewers) puts it on the DXF layer `ECAD-TAGS`. ECAD leaves that layer out of a
drawing that has a map, so each tag shows once; a drawing without a map draws it like any other layer.

**What changed.** From `devices` ECAD names each device that was moved, resized or given another part, in ECAD since the
export (`exported` against the project now) or in 3D (`exported` against `in_3d`). Lengths within 0.5 mm are the same, and
a value one side lacks is not compared. A map without `devices` names only tags, additions and removals.

**Scale.** A view's `scale` is kept with the map. ECAD shows the drawing's scale on paper, which is the first plate view's
scale (else the first view's that has one) times the scale it is placed at: a 1:5 view placed 1:1 shows `1:5`,
placed at 1:1.41 it shows `1:7.07`. Without any view scale, ECAD shows only the placement scale. A scale that is
not more than 0 and at most 1 is refused, naming the view (`view 2's scale is not a number more than 0 and at
most 1`).

**Limits.** The file at most 4 MiB; at most 64 views, 10,000 devices in a view and 100,000 in all; texts at most
256 characters; every number finite and within ±10,000 mm; a device at most once in a view and once in
`devices`; lengths in `devices` within ±100,000 mm, no size below 0. Anything else is
refused in words (`The drawing map is not one ECAD can read: view 3 has a point outside the sheet.`). An unknown
key or another version is refused.

### Example

```json
{
  "format": "ecad.panel-drawing",
  "version": 1,
  "made_by": "A 3D program 1.0",
  "built_from": "9f2c9f2c9f2c9f2c9f2c9f2c9f2c9f2c9f2c9f2c9f2c9f2c9f2c9f2c9f2c9f2c",
  "enclosure": "enc-00000000000000000000000000000020",
  "sheet": { "name": "Panel +CP1", "size": [420, 297], "drawing_area": [[10, 10], [410, 240]] },
  "views": [
    { "name": "Front", "looks_at": "plate", "scale": 0.2,
      "devices": [ { "id": "cmp-00000000000000000000000000000051", "tag": "-K01",
                     "outline": [[112, 140], [123, 140], [123, 162], [112, 162]] } ] },
    { "name": "Door", "looks_at": "door", "devices": [] }
  ],
  "devices": [
    { "id": "cmp-00000000000000000000000000000051",
      "exported": { "placement": { "face": "plate", "at": [62.5, 600], "rail": "pni-00000000000000000000000000000040" },
                    "size": [45, 90, 75], "manufacturer": "Maker", "manufacturer_part_no": "3RT2016-1BB41" },
      "in_3d": { "placement": { "face": "plate", "at": [102.5, 600] }, "size": [45, 90, 75], "manufacturer_part_no": "3RT2016-1BB41" } }
  ]
}
```
