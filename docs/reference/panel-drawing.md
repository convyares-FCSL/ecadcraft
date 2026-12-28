# Panel drawing file

The file a 3D program writes to say how one enclosure stands in 3D: where each device is, the rails, trunking, plate, door,
cut-outs and fitted plates as what they are, and one view for each different part. It answers the [panel exchange file](panel-exchange.md).

**The SolidCraft plugin writes this file, and Update from 3D, or the command `panelfrom3d`, takes it**
([what an update does](../design/panel-from-3d.md#what-an-update-compares)).

The reader is `ecad_electrical::panel::drawing_file`, and `part_view` beside it reads a view. A 3D program's plugin has no ECAD crate to
build on, so it writes the canonical form, the names and the fingerprint with code of its own and holds it to the
[example](#example), as it does for the panel exchange file.

## Its name, and parts

It is `<code>.panel-drawing.json`, in the folder the panel's export lies in. A program that can write at most 1 MiB to a file cuts the bytes
after every 1,048,576 and goes on in `<code>.panel-drawing.2.json`, `.3.json` and so on. A part of exactly that length has a next one, empty
if need be; the first of any other length is the last. The fingerprint is of the whole.

## The file (`ecad.panel-drawing`, version 5)

- One file for each enclosure, `<code>.panel-drawing.json`, beside its panel exchange file in the exchange folder. It must appear whole:
  written under another name, then renamed, where the 3D program can.
- **In parts**, for a program that cannot write a file of more than 1 MiB: the file is cut after every 1,048,576 bytes. The first part has the
  file's own name and the next are `<code>.panel-drawing.2.json`, `.3.json` and so on. The parts one after the other are the file. The first
  part of fewer bytes is the last, and may be empty; a later one there is from an earlier drawing and does not count. A cut may fall inside a
  character. `read` takes the whole file, so whoever finds it puts the parts together first.
- JSON, UTF-8. Every key is always written, except that a run has only the one of `profile` and `type` that is its own; a value not known is
  `null`. An unknown key is refused.
- Lengths are millimetres, finite and within ±100,000, except inside a view.
- Ids, faces, axes, rail profiles, trunking types and shapes are written as in the panel exchange file, and so are positions: from the
  face's bottom-left corner, each face as whoever looks at it sees it.
- **Canonical form:** keys sorted, no space outside text, one newline at the end, lengths with a decimal point (`45.0`) and as few digits as
  give the number back, whole numbers without a point.
- A writer rounds every length to 0.001 mm and writes no `-0.0`. A 3D program's own numbers carry noise in their last digits
  (`594.5000000000042`), and with it an unchanged design would get a new fingerprint. ECAD does not refuse a length for its digits.
- A text is 1 to 256 characters on one line, with no space at either end and no hidden character. An empty one is `null`; the `name` of a
  component with no name is a word the writer chooses.
- Everything in the cabinet is in the file: placed, or in `left_out`.

| Key | Type | Holds |
| --- | --- | --- |
| `format`, `version` | text, number | `ecad.panel-drawing` and `5`. |
| `fingerprint` | 64 hex digits | The SHA-256 of the file's canonical form without `fingerprint` and `made_by`. Unlike that of the panel exchange file, it is worked out with the newline at the end. |
| `made_by` | text or `null` | The program and its version, for messages. |
| `project` | `prj-…` | The project's id, copied from the export. |
| `built_from` | 64 hex digits | The `fingerprint` of the export last imported. |
| `drawing_taken` | 64 hex digits or `null` | Copied from that export: the `fingerprint` of the drawing ECAD had last taken; `null` when it had taken none. |
| `enclosure` | object | Below. |
| `runs`, `cut_outs`, `fitted_plates`, `devices` | lists | Below. |
| `left_out` | list | Below. |
| `views` | object | Each view under its name. |

**`enclosure`**

| Key | Type | Holds |
| --- | --- | --- |
| `id`, `location` | as exported | The enclosure and its location (`id`, `designation`). |
| `size` | [width, height, depth] | Outer size. |
| `size_from` | word | `measured` or `worked_out` (below). |
| `room` | mm or `null` | From the front of the plate to the outer front face of the shut door, measured in the 3D design. `null` when the design has no plate or no flat door, when the door stands open, or when it cannot be measured; ECAD then keeps what it has. |
| `plate`, `door` | object; `door` may be `null` | `size` [width, height] and `view`, the name of its outline. The view's corner is the face's origin. Its holes are all those not in `cut_outs`: fixings, hinges, corners cut away. |

**`runs`**: rails and trunking

| Key | Type | Holds |
| --- | --- | --- |
| `id` | `pni-…` | The export's, or a new one for a run made in 3D: 32 hex digits, unique and kept for good, such as the start of a SHA-256 over the design's id and the component's. A copied run gets its own. |
| `enclosure` | `enc-…` | The file's enclosure. |
| `kind` | word | `rail` or `trunking`. |
| `profile` | word or `null` | Rails only, and not written for trunking: `ts35x7.5`, `ts35x15`, `ts15`; `null` for another. ECAD then names the rail and does not place it. |
| `type` | word, `{"custom": name}` or `null` | Trunking only, and not written for a rail: `slotted`, `closed`, `tray` or a name of your own. `null` is a type 3D does not know: a run ECAD has keeps its own, a new one is taken as `slotted`, and said. |
| `face`, `from`, `axis` | word, [x, y], word | `from` is the left or bottom end, on the centre line. |
| `length`, `width`, `depth` | mm | More than 0. The length is what the BOM cuts. |
| `length_from` | word | `measured` or `worked_out`. |
| `part` | object | `manufacturer`, `manufacturer_part_no`, each may be `null`. |
| `agreed` | object or `null` | `face`, `from`, `axis`: see **Agreed** below. |

**`cut_outs`**: `id`, `enclosure`, `face`, `at` (the centre), `shape` (`{"round": diameter}` or `{"rect": [width, height]}`) and `agreed`
(`face`, `at`). Only round and upright rectangular holes that are something by themselves, such as one drawn in ECAD.
A hole is written once: here, or in the plate's or door's view.

**`fitted_plates`**: gland plates, connector plates and side mounting plates: `id`, `enclosure`, `use` (`gland`, `connector`, `mounting`), `face`, `at`
(the centre), `size` ([width, height]), `part` (as a run's) and `agreed` (`face`, `at`). Which plate a thing stands on is not written: ECAD keeps a
thing on its plate while its middle is over it.

**`devices`**: every device of the export last imported, once

| Key | Type | Holds |
| --- | --- | --- |
| `id` | `cmp-…` | The device. |
| `enclosure`, `location`, `tag` | as exported | For matching and messages only. ECAD changes no location or tag from them. |
| `placement` | object or `null` | `face`, `at` (the centre of `size`'s front), `turn` (0, 90, 180, 270, anticlockwise), `rail` (`pni-…` or `null`). `null`: not in the 3D design, or not on a face. |
| `front` | mm or `null` | `null` for a stand-in, as are the four that go with it (below). How far its foremost point stands from its face, towards whoever looks at the face. |
| `size` | [width, height, depth] or `null` | Its box before the turn, the whole of it. Of a device that goes through its face ([which](panel-exchange.md)) ECAD takes `front` as its depth and what is left of the depth as its depth behind. |
| `size_from` | word or `null` | `measured` or `worked_out`. |
| `exported_size` | [w, h, d] or `null` | The size in the export the 3D part was made from. |
| `part` | object | As a run's. |
| `from_left` | name or `null` | The view of its outline from the cabinet's left ([below](#from-the-left)). `null` on a wall, for a stand-in, without a `placement`, and when none could be made. |
| `drawn` | word or `null` | `detailed`; `outline`, as the person chose; or `too_heavy`: an outline because its lines could not be made. |
| `view` | name or `null` | Its view. |
| `agreed` | object or `null` | `face`, `at`, `turn`. |

`front`, `size`, `size_from`, `drawn` and `view` are written together, and only with a `placement`; otherwise all five are `null`. `from_left` may be there only beside them, for a device
on the plate or the door.

**A stand-in.** A 3D program may stand a box of a made-up size for a device with no size, to be replaced by its model later. It is written as a
`placement` with the other five and `from_left` `null`: the box says where the device stands and nothing about the device. ECAD asks nothing about its
size and draws its footprint as it does for any device without one. A part that has the device's real shape is written with all six.

**`left_out`**: `name` (the component's), `why` and `device` (`cmp-…` or `null`). `why` is `no_device` (no ECAD device is
assigned, so `device` is `null`), `off_face` (it stands on none of the twelve faces), `used_twice` (one device on two parts: neither
is placed) or `behind_door` (a part on the outside of the door or a wall with nothing in front of it, so there is nothing to draw). The last two name their
device. A device named here has no `placement`.

**Agreed.** The place in the export last imported, when the 3D design took it from there: a part made at that place. `null` for a part a person
put where it is, and for a rail, trunking, cut-out or fitted plate drawn in 3D. When an import left the part where it was, the place agreed on
before, as long as `drawing_taken` is the same as in the export imported before, and `null` once it is
another: ECAD then holds a later one itself. ECAD needs it to tell which side moved something. It must never be ECAD's new place for a part that
the import did not move there.

**Measured or worked out.** `measured` is read from the model's own geometry. `worked_out` comes from other numbers: a strip from
its positions and pitch, or a box round a part at an angle. ECAD says which when it asks about a size.

## Views

A view is what is seen of one part from in front of its face, with lines hidden by the part itself left out. Of a part on the
outside of the door or a wall one sees what stands in front of that face, as with the door shut: a body that does not reach more than 1 mm in front of it is
left out, and one that passes through is cut there, so a back wider than the front does not show. Where the 3D program cannot cut a body it is
drawn whole, and the program says so. The door may stand open in the 3D design: the view and every place are as with it shut. Which way is
up on each face is in the [exchange file's frames](panel-exchange.md#the-file-ecadpanel-exchange-version-5); a position is from the bottom-left corner of
what is seen. A part at any angle other than a quarter turn is seen as it stands, with
`turn` 0.

- **Origin and unit:** the bottom-left corner of the part's own box, x right, y up, before the turn. Every number is a **whole number of
  hundredths of a millimetre**: `4500` is 45 mm. Round to the nearest, halves away from zero. Whole numbers are written alike by every
  program, so the name comes out the same.
- **`size`** is [width, height] of the box, of the whole part even where some of its bodies are left out. It is the `size` of the
  device, plate or door, to within 0.1 mm. Every point lies within it. A circle may reach 0.01 mm past it, since its centre and
  radius are each rounded.
- **`outline`** is a list of pieces, each with an `outer` boundary and its `holes`. The inside is filled white, so it covers what is behind;
  through a hole one sees what is behind. At least one piece.
  Where the outline itself would be over a limit, it is the box.
- **`lines`** are the lines seen on the part; empty for an outline only. A 3D program that cannot tell a line on the outline's edge from one
  inside may give both: the outline is drawn over them.

| Shape | Written | In |
| --- | --- | --- |
| Boundary | `{"path": [point, …]}`, closed by itself, at least 2 points; or `{"circle": [x, y, radius]}` | `outer`, `holes` |
| Straight line | `{"line": [x1, y1, x2, y2]}` | `lines` |
| Arc | `{"arc": [x1, y1, xm, ym, x2, y2]}`: start, a point about halfway, end | `lines` |
| Circle | `{"circle": [x, y, radius]}` | `lines` |
| Polyline | `{"path": [point, …]}`, open unless the last point repeats the first | `lines` |

A point is `[x, y]`, or `[x, y, xm, ym]` when the way to the next point is an arc through `xm, ym`. After rounding, an arc whose
three points lie in one line is written as a line, a point that repeats the one before it is left out, and so is a shape with no
length. An edge the 3D program knows to be round is written as an arc or a circle. A curve of another kind, or an outline traced
from a picture of the part, is written as straight steps, as few as follow it to within 1 mm. No text, hatching, colour or line
weight: ECAD draws the outline at 0.35 mm and the lines at 0.13 mm.

**One order.** The same picture gives the same bytes:

- A line, arc or open polyline starts at the end with the smaller x, then the smaller y.
- An outer boundary, or a closed polyline, runs anticlockwise and a hole clockwise. The direction is the sign of the exact area of
  the polygon through all its points, the arcs' middle points included. It starts at its point with the smallest x, then y.
- Where that leaves a choice (a point passed twice, a closed polyline with no area), it is the one whose numbers come first.
- A path turned round keeps each arc: its middle point moves to the point at the arc's other end.
- An open polyline of one step is written as the line or arc it is.
- No shape is given twice. Shapes are sorted by their kind's word, then by their numbers, one after the other; a list that ends
  first comes first. A path is compared point by point. Pieces are sorted by their outer boundary, then their holes.

ECAD puts a view in this order before it works out its name, so a view in another order is refused for its name.

**Name.** A view's name is the SHA-256, as 64 lower-case hex digits, of its canonical form with no newline. ECAD keeps exactly
those bytes, under that name, as an asset of type `application/vnd.ecad.part-view+json`. ECAD works the name out again and refuses
a file where it differs.

**Same part, same bytes.** Drawing an unchanged part twice can give a few different lines, and so another name. The 3D design must
therefore keep each part's view beside the faces and edges it was drawn from, and send that same view until the shape has changed.
Two components of the same model may have two views; both are kept.

### From the left

`from_left` is a view of its own of each device on the plate and the door: its outline as it stands, with its turn, seen from the cabinet's left with the
door shut. From the right it is the same, mirrored, so `lines` is empty.

- **`size`** is [depth, height as it stands]: the third number of the device's `size`, and its height, or its width when `turn` is 90 or 270.
- **x runs towards the door** on every face. So the foremost point of a device on the inside of the door is at x = 0, of any other at the right.
- It is of the whole device, also of what is behind the door. Nothing is cut off.
- A hole is one that is seen through from side to side.
- Like any view it is named by its content, and kept until the part's shape, its turn or the way it faces changes.

## What is refused, and the limits

The whole file is refused in one sentence, and nothing changes, for:

- text that is not JSON in UTF-8, or that ends too soon, as a file still being written does;
- an unknown `format`, key or word, a key missing or given twice, or any other `version` (for an older one: draw the panel again in 3D);
- a `fingerprint` or a view's name that does not match the content;
- another project's or enclosure's id, here or on an entry;
- the same id twice, or a run's, cut-out's or fitted plate's id that ECAD already uses for something else or in another enclosure;
- a `rail` that is not a rail of this file on the same face;
- a view that is named and not there, or there and not named; one that is not of its part's size; a point outside a view's box; a
  boundary with no area; no outline;
- a `from_left` on a wall, without a `size`, or not as large as the device is deep and stands high;
- a device with some of `front`, `size`, `size_from`, `drawn` and `view` but not all, or with those and no `placement`; a component left out whose
  device is placed;
- a length that is not finite or in range, or a size that is not more than 0;
- anything over a limit.

| Limit | Most |
| --- | --- |
| The file | 64 MiB |
| Devices; runs; cut-outs; fitted plates; left out | 10,000 each |
| Views | 2,000 |
| One view | 2 MiB, 20,000 shapes, 200,000 points |
| A text | 256 characters |

A device ECAD no longer has, one in another enclosure now, one on the door of an enclosure without one, and a rail of an unknown profile are
**not** reasons to refuse, and neither is a drawing made from an older export: the rest is taken, and each is named.

## Example

A contactor moved in 3D and set 3.5 mm below its rail's centre line, a strip too heavy to draw in detail, a stand-in for a
transformer with no size, a new trunking run and an earth bar with no device. Shown with line breaks; the names and the fingerprint are those of the canonical form.

<!-- panel drawing example -->
```json
{
  "built_from": "c9a2b8b0654713b949ce97d532f0e512640b89b83ebc5f2be3ef3ed270f14db5",
  "cut_outs": [],
  "devices": [
    {
      "agreed": { "at": [62.5, 600.0], "face": "plate", "turn": 0 },
      "drawn": "detailed",
      "enclosure": "enc-00000000000000000000000000000020",
      "exported_size": [45.0, 90.0, 75.0],
      "from_left": "46f020ef1a8827b8d926f9874f0be38f197ed4794652daf40eadc6fceecc1926",
      "front": 82.5,
      "id": "cmp-00000000000000000000000000000051",
      "location": { "designation": "+CP1", "id": "loc-00000000000000000000000000000010" },
      "part": { "manufacturer": "Maker", "manufacturer_part_no": "CON-45-A" },
      "placement": { "at": [102.5, 596.5], "face": "plate", "rail": "pni-00000000000000000000000000000040", "turn": 0 },
      "size": [45.0, 90.0, 75.0],
      "size_from": "measured",
      "tag": "-K01",
      "view": "ca937815259eb0d6216be4a87e855333d92e2b979f60a3a61fa10e5324d551ac"
    },
    {
      "agreed": null,
      "drawn": "too_heavy",
      "enclosure": "enc-00000000000000000000000000000020",
      "exported_size": [52.0, 45.0, 45.0],
      "from_left": "ccfdf7dd94c1d72da3dbca44f3066618a0c2dc7052d65274e257ee38258ecccb",
      "front": 52.5,
      "id": "cmp-00000000000000000000000000000054",
      "location": { "designation": "+CP1", "id": "loc-00000000000000000000000000000010" },
      "part": { "manufacturer": "Maker", "manufacturer_part_no": "TB-5" },
      "placement": { "at": [200.0, 600.0], "face": "plate", "rail": "pni-00000000000000000000000000000040", "turn": 0 },
      "size": [57.0, 45.0, 45.0],
      "size_from": "worked_out",
      "tag": "-X1",
      "view": "6a0e98785ecc5a7deb10640836d84168fc582daf8ab2896af3060dbd6bcfbff7"
    },
    {
      "agreed": { "at": [300.0, 600.0], "face": "plate", "turn": 0 },
      "drawn": null,
      "enclosure": "enc-00000000000000000000000000000020",
      "exported_size": null,
      "from_left": null,
      "front": null,
      "id": "cmp-00000000000000000000000000000057",
      "location": { "designation": "+CP1", "id": "loc-00000000000000000000000000000010" },
      "part": { "manufacturer": null, "manufacturer_part_no": null },
      "placement": { "at": [300.0, 600.0], "face": "plate", "rail": null, "turn": 0 },
      "size": null,
      "size_from": null,
      "tag": "-T01",
      "view": null
    }
  ],
  "drawing_taken": null,
  "enclosure": {
    "door": null,
    "id": "enc-00000000000000000000000000000020",
    "location": { "designation": "+CP1", "id": "loc-00000000000000000000000000000010" },
    "plate": { "size": [530.0, 730.0], "view": "e4230d34afb1043b8fa73373de4042a4a433432ae7d6e947bf0844d608691a37" },
    "room": 180.0,
    "size": [600.0, 800.0, 250.0],
    "size_from": "measured"
  },
  "fingerprint": "2820fb63af42a3fe8707926204337c2edcbe97fb2fbc0920d88d0d45dbfb4e32",
  "fitted_plates": [],
  "format": "ecad.panel-drawing",
  "left_out": [{ "device": null, "name": "Earth bar", "why": "no_device" }],
  "made_by": "A 3D program 1.0",
  "project": "prj-00000000000000000000000000000001",
  "runs": [
    {
      "agreed": { "axis": "horizontal", "face": "plate", "from": [40.0, 600.0] },
      "axis": "horizontal",
      "depth": 7.5,
      "enclosure": "enc-00000000000000000000000000000020",
      "face": "plate",
      "from": [40.0, 600.0],
      "id": "pni-00000000000000000000000000000040",
      "kind": "rail",
      "length": 450.0,
      "length_from": "measured",
      "part": { "manufacturer": null, "manufacturer_part_no": null },
      "profile": "ts35x7.5",
      "width": 35.0
    },
    {
      "agreed": null,
      "axis": "horizontal",
      "depth": 80.0,
      "enclosure": "enc-00000000000000000000000000000020",
      "face": "plate",
      "from": [40.0, 660.0],
      "id": "pni-7d1f0c52b6a94e0f8f2f3a61c0de9b14",
      "kind": "trunking",
      "length": 450.0,
      "length_from": "measured",
      "part": { "manufacturer": "Maker", "manufacturer_part_no": "TR-60-80" },
      "type": "slotted",
      "width": 60.0
    }
  ],
  "version": 5,
  "views": {
    "46f020ef1a8827b8d926f9874f0be38f197ed4794652daf40eadc6fceecc1926": {
      "lines": [],
      "outline": [{ "holes": [], "outer": { "path": [[0, 0], [5500, 0], [5500, 2500], [7500, 2500], [7500, 6500], [5500, 6500], [5500, 9000], [0, 9000]] } }],
      "size": [7500, 9000]
    },
    "6a0e98785ecc5a7deb10640836d84168fc582daf8ab2896af3060dbd6bcfbff7": {
      "lines": [],
      "outline": [{ "holes": [], "outer": { "path": [[0, 0], [5700, 0], [5700, 4500], [0, 4500]] } }],
      "size": [5700, 4500]
    },
    "ca937815259eb0d6216be4a87e855333d92e2b979f60a3a61fa10e5324d551ac": {
      "lines": [
        { "arc": [1500, 4500, 2250, 5250, 3000, 4500] },
        { "circle": [750, 1000, 300] },
        { "circle": [2250, 1000, 300] },
        { "circle": [3750, 1000, 300] },
        { "line": [0, 2000, 4500, 2000] },
        { "line": [0, 7000, 4500, 7000] },
        { "path": [[1000, 3000], [3500, 3000], [3500, 6000], [1000, 6000], [1000, 3000]] }
      ],
      "outline": [
        {
          "holes": [],
          "outer": { "path": [[0, 200, 59, 59], [200, 0], [4300, 0, 4441, 59], [4500, 200], [4500, 9000], [0, 9000]] }
        }
      ],
      "size": [4500, 9000]
    },
    "ccfdf7dd94c1d72da3dbca44f3066618a0c2dc7052d65274e257ee38258ecccb": {
      "lines": [],
      "outline": [{ "holes": [], "outer": { "path": [[0, 0], [4500, 0], [4500, 4500], [0, 4500]] } }],
      "size": [4500, 4500]
    },
    "e4230d34afb1043b8fa73373de4042a4a433432ae7d6e947bf0844d608691a37": {
      "lines": [],
      "outline": [
        {
          "holes": [
            { "circle": [1500, 1500, 450] },
            { "circle": [1500, 71500, 450] },
            { "circle": [51500, 1500, 450] },
            { "circle": [51500, 71500, 450] }
          ],
          "outer": { "path": [[0, 0], [53000, 0], [53000, 73000], [0, 73000]] }
        }
      ],
      "size": [53000, 73000]
    }
  }
}
```
