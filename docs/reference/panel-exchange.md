# Panel exchange file

The file ECAD writes for a 3D program: one enclosure, its faces, rails, trunking, cut-outs and fitted plates, and every device
of its location with its stable id. A 3D program builds the panel from it and names the devices back by id in
its [panel drawing file](panel-drawing.md). ECAD writes it with **Export for 3D** or the `panelexport` command; the steps are in the user
guide [Panel layout in 3D](../user/panel-3d.md).

## The file (`ecad.panel-exchange`, version 5)

- JSON, UTF-8, written in canonical form: keys sorted, no space outside text, one newline at the end. Exporting
  the same enclosure twice with nothing changed gives the same bytes.
- Lengths are millimetres, as numbers, finite and within ±100,000.
- Ids are a prefix and all 32 hex digits: `prj-…` (the project), `enc-…` (the enclosure), `pni-…` (a rail, trunking run, cut-out or fitted plate),
  `cmp-…` (a device), `loc-…` (a location). They never change; a device's `tag` and a location's designation can.
- A face is one word of a closed list, ECAD's own: `plate`; `door-outside` and `door-inside`; `left-outside`, `left-inside`,
  `right-outside`, `right-inside`, `top-outside`, `top-inside`, `bottom-outside`, `bottom-inside`, left and right as seen from the
  front; and `back-outside`. The inside of the back is the plate's.
- Other words are ECAD's own: axes `horizontal` and `vertical`; rail profiles `ts35x7.5`,
  `ts35x15`, `ts15`; trunking types `slotted`, `closed`, `tray`, and `{"custom": name}` for one with a name of your own; mountings `rail`, `plate`, `door`, `wall`; uses of a fitted plate `gland`, `connector`, `mounting`.
- Every key is always written; a value that is not set is `null`.

| Key | Holds |
| --- | --- |
| `format`, `version` | `ecad.panel-exchange` and `5`. |
| `fingerprint` | The SHA-256, as 64 lower-case hex digits, of the file's canonical JSON with `fingerprint`, `drawing_taken`, `project`, the enclosure's `description` and `ip_rating`, and each device's `description` and `terminals` left out: it covers only what a drawing from 3D depends on, so renaming the project or describing a device does not make a drawing out of date. ECAD writes it, and a 3D program copies it into its drawing map as it is; a reader may compute it by this rule to refuse a file changed by hand (the SolidCraft plugin does). |
| `project` | `id` (`prj-…`), which stays when the project is renamed or saved under another name, and `name`, the project's title. |
| `enclosure` | `id`; `location` and `description` (the location's description 1); `size` (width, height, depth); `plate` and `door` (width, height; `door` is `null` for an enclosure without one); `room`, from the front of the plate to the shut door, `null` while nobody typed it; `ip_rating` (`IP65`) or `null`; `part`. |
| `frame` | The plate frame in words (below). |
| `drawing_taken` | The `fingerprint` of the [panel drawing file](panel-drawing.md) this enclosure last took, or `null` when it has taken none. A 3D program copies it into the next one it writes, which tells ECAD that the drawing was made after that update. It is not in this file's fingerprint: taking a drawing does not make one out of date. |
| `runs` | Rails (`kind: "rail"`, `profile`) and trunking runs (`kind: "trunking"`, `width`, `depth`, `type`), in the order of their numbers: face by face, the plate's first, then top to bottom, then left to right. The nth rail is ECAD's `Rail n` and the nth trunking run its `Trunking n`. Of each: `id`, `enclosure`, `face`, `plate`, `from` (the run's left or bottom end, on its centre line), `length`, `axis`, `part`. |
| `cut_outs` | Holes drawn on a face: `id`, `enclosure`, `face`, `plate`, `at` (the centre), `shape`, `note`. |
| `fitted_plates` | Gland plates, connector plates and side mounting plates, in the order of their numbers: the nth of one `use` is ECAD's `Gland plate n`, `Connector plate n` or `Side mounting plate n`. Of each: `id`, `enclosure`, `face`, `use`, `at` (the centre), `size` (width, height), `part`. |
| `plate`, on an entry | The `pni-…` id of the fitted plate the thing is on, or `null`. A device on a rail names the rail alone. |
| `devices` | `id`, `enclosure`, `location`, `tag`, `description`, `part`, `size` (width, height, depth, a terminal strip as wide as its positions times its pitch, as on the panel layout page; `null` when the device has no size or its size has no depth), `behind`, `mounting`, `cut_out`, `pitch` (a terminal strip's width per position), `shape`, `terminals`, `across`, `placement`. |
| `shape`, of a device | `null` for a box of its size, else `"round"` (a circle as wide as the size), `{"stepped": {"nose", "shoulder"}}` (a raised middle `nose` high and as deep as the size, `shoulder` deep above and below it) or `{"custom": {"blocks": [{"at", "size", "depth"}]}}`, each block by its bottom-left corner from the front's. Before the device is turned; a length nobody typed is `null`. The depths are what stands in front of the face. |
| `terminals` | The labels as printed on the device's front, typed or given a place by its symbols, and no others: `label`, `edge` (`top`, `bottom`, `left`, `right`), `row` (inwards from the edge) and `place` (from the left or the top), each counted from 1. Empty for a terminal strip, whose positions have their own order. |
| `across` | `null`, but of a comb busbar on the panel: `rail`, `ends` (`"auto"`, or `{"between": {"from", "to"}}` with two devices' ids) and `edge` of those devices (`top` or `bottom`; on an upright rail their right and left). |
| `enclosure`, on an entry | The `enc-…` id of the enclosure the run, cut-out or device is in: the file's `enclosure.id`, as a file holds one. |
| `location` | `id` (`loc-…`) and `designation`, the full one (`+CP1+DOOR`). A device's is its own: the enclosure's or one under it. |
| `part` | `manufacturer_part_no`, `manufacturer`, `supplier_part_no`. |
| `shape`, of a cut-out, and `cut_out` | `{"round": diameter}` or `{"rect": [width, height]}`. |
| `placement` | `face`, `at` (the footprint's centre, which a device on a rail may have above or below the rail), `turn` (0, 90, 180 or 270 degrees anticlockwise), `rail` (the rail's `pni-…` id, or `null`), `plate`. |

**Which devices.** Every device whose location is the enclosure's, or one under it with no enclosure of its own between,
except those mounted `elsewhere`, in natural
tag order (`-K2` before `-K10`), untagged devices last by id. `placement: null` is a device not in panel yet; a
3D program says so. `size: null` is a device with no datasheet size, of which a 3D program can make no box.

**A comb busbar** is one of the devices. Its `size` is as long as the devices it lies across span, and its `placement`, with no rail, is where they put
it. A 3D program shows it and does not move it: ECAD takes nothing back of one.

**The depth of a device that goes through its face.** One on the door or a wall that is neither on a rail nor made to be mounted on a rail or a
plate goes through it. Its `size` has the whole depth, and `behind` says how much of that lies behind the face; the rest is in front. `behind` is
`null` while nobody typed it, and for a device that goes through nothing, whose depth is all in front.

**Locations.** An enclosure's location may be at the top level (`+CP1`) or under another (`+CP1+A`). A designation is for
people to read: a reader takes nothing from its parts. That `+CP1+A` and `+CP1+B` start alike does not say that the two
cabinets stand together. Locations are made and renamed in ECAD only.

**The faces' frames.** Positions are face millimetres from the face's bottom-left corner, as on ECAD's panel
layout page. On the plate: x right, y up, z out of the plate towards the door, origin the plate's bottom-left
corner. The door is given as seen from outside, as the operator sees it: x right and y up seen from in front of
the enclosure, so its directions are the plate's. With the plate and door centred on the enclosure's front, a
door point (x, y) is at plate x = x − (door width − plate width) / 2 and plate y = y − (door height − plate height) / 2,
at the door. Seen from inside the door (its back, where a door device's body is), x mirrors: x from the
back's bottom-left = door width − x.

A wall's face is as large as the enclosure is there: depth by height for the left and the right, width by depth for the top and the bottom, width by
height for the back. Each is given as whoever looks at that face sees it, so the inside of a wall is its outside mirrored: of the left, the right and the
door x becomes the face's width − x, of the top and the bottom y becomes the face's height − y.

| Face | x runs | y runs |
| --- | --- | --- |
| `door-outside`, `plate` | left to right | up |
| `door-inside` | right to left | up |
| `left-outside`, `right-inside` | back to front | up |
| `left-inside`, `right-outside` | front to back | up |
| `back-outside` | right to left | up |
| `top-outside`, `bottom-inside` | left to right | front to back |
| `top-inside`, `bottom-outside` | left to right | back to front |

Left and right are the cabinet's, as seen from its front.

**Limits.** At most 10,000 devices, 10,000 runs, 10,000 cut-outs and 10,000 fitted plates; an enclosure with more is refused in words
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
      "across": null,
      "behind": null,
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
      "shape": null,
      "size": null,
      "tag": "-F01",
      "terminals": []
    },
    {
      "across": null,
      "behind": null,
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
        "plate": null,
        "rail": "pni-00000000000000000000000000000040",
        "turn": 0
      },
      "shape": null,
      "size": [
        45.0,
        90.0,
        75.0
      ],
      "tag": "-K01",
      "terminals": []
    },
    {
      "across": null,
      "behind": null,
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
        "face": "door-outside",
        "plate": null,
        "rail": null,
        "turn": 0
      },
      "shape": null,
      "size": null,
      "tag": "-S01",
      "terminals": []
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
    "ip_rating": null,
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
    "room": null,
    "size": [
      600.0,
      800.0,
      250.0
    ]
  },
  "fingerprint": "61461da545f862dbb9c6bafbb9000bf2fdaecbfac24d5718ce7a8aa4313db09b",
  "fitted_plates": [],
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
      "plate": null,
      "type": "slotted",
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
      "plate": null,
      "profile": "ts35x7.5"
    }
  ],
  "version": 5
}
```

## The exchange folder and its list (`ecad.panel-index`, version 1)

In the window, ECAD and the 3D program exchange these files in one folder per person on a computer, `ECADCraft/3D link` in the
home folder unless the person chose another in Settings, so that a 3D program that asks which folders it may use is told once:

```text
ECADCraft/3D link/
  index.json                          the panels waiting, written by ECAD
  Pump station 0a1b2c3d4e5f/          one subfolder per project
    +CP1.panel.json                   written by ECAD
    +CP1.panel-drawing.json           written by the 3D program
```

- A subfolder's name is the project's title, as far as Windows takes it as a name and at most 60 characters, a space and the
  first 12 digits of the project's id. ECAD finds it by those digits, so a renamed project keeps its subfolder under the old title.
- A file's name is the enclosure's location. A location that cannot be a file name on Windows is changed so that it can, and
  part of the enclosure's id is added.
- A 3D program writes its [panel drawing file](panel-drawing.md) beside the exchange file it read, with the same name before the ending.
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
