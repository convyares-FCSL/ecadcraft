# A panel laid out in 3D

A panel laid out in a 3D program becomes the ordinary panel layout page: each device is an ordinary footprint, and each
rail, trunking run and cut-out an ordinary panel item. There is no second page for the 3D drawing. Tags, dimensions,
notes, BOM refs and detail pages belong to ECAD.

**Built:** the records below, and saving, opening, merging and rescuing them. **Not built:** nothing fills them, compares
them with the panel, draws them or changes them yet. **Update from 3D**, **Detach**, the pictures on the page, the **Device
detail** control and the checks named here do not exist. Until they do, a drawing from 3D comes in as an underlay with its
drawing map ([Panel layout in 3D](../user/panel-3d.md)). The open work is FIL-41 and PAN-31 to PAN-34 on the
[roadmap](../roadmap.md).

## What is stored

Every field is left out while empty:

```text
PanelPlacement  + in_3d: DeviceIn3d
DeviceIn3d      { face, at, turn, size, part_no, front, picture: Picture }
Picture         { view, fits }

PanelItem       + in_3d: ItemIn3d
ItemIn3d        = Rail     { face, from, axis, length, profile, part_no }
                | Trunking { face, from, axis, length, width, depth, style, part_no }
                | CutOut   { face, at, shape }

Enclosure       + in_3d: EnclosureIn3d
EnclosureIn3d   { link: Follows | Detached, taken, size, plate: SheetIn3d, door: SheetIn3d, left_out: list of LeftOut }
SheetIn3d       { size, view }
LeftOut         { name, why }

PanelView       + device_detail: Automatic | On | Off
```

- **`in_3d` is what 3D last said; the fields beside it are what ECAD says now.** They are two facts even when equal.
  Without the first, a device moved in ECAD could not be told from one moved in 3D. So an edit in ECAD leaves `in_3d` as
  it is.
- **`in_3d` holds everything a person can be asked about**: place, size, part, and a run's profile, depth or type. A
  difference that was answered is not asked again.
- **A panel item's `in_3d` is of its own kind.** A rail that is a cut-out in 3D is refused, and so is any on a dimension or a
  busbar, which 3D does not give.
- **`front`** is how far the part's foremost point stands from its face: it decides what covers what.
- **`fits`** is ECAD's size of the device that the picture belongs to. When ECAD's size is no longer that, the picture is
  out of date. A picture is never stretched.
- **`taken`** is the fingerprint of the drawing last taken, so the same one is not taken twice.
- **`left_out`** names what is in 3D and not on the panel, and why: no device assigned, on a side, the top or the bottom, on no
  face, behind the door, one device on two parts, not in the project, in another enclosure, too heavy to draw in detail, or an unknown rail
  profile.
- **Device detail** is the page's, not the device's: at a small scale a terminal strip's lines close up to a dark block, and
  the same strip is clear on a detail page. Automatic goes by the scale.

## Part views

A part view is what is seen of one part from in front of its face. The plate and the door have one each: their outline with
its holes. A view is an asset of the media type `application/vnd.ecad.part-view+json`, named by the SHA-256 of its bytes.

- **Stored once.** The same view is one asset, whatever device, step, page or branch names it. A record holds only its hash:
  written into the enclosure, an outline would be copied into every step.
- **Not read on opening.** The file layer never looks inside one.
- **An old step or an issued revision keeps its views**, because Clean up removes only what no step names. It looks for hashes
  in records and never inside an asset, so a view may not name another asset.
- **A lost view costs only the picture**, as with an image: the project opens for writing, takes changes and is copied by
  Save As. The panel's own values are all in the records. A rescued file says how many views it lost.

## Merging

What 3D last said is a value of its own in a merge, beside ECAD's:

- A device moved by hand on one branch and updated from 3D on the other keeps both, without a question. The next comparison
  still works, because each thing carries its own `in_3d`.
- The same drawing taken on both branches asks nothing.
- Two different drawings are asked about: the enclosure's as "the last update from 3D", apart from its own size and parts, and
  a footprint or a panel item as a whole, with where it stands in each and what 3D said, in words.

## What the debugger and the inspector show

The Readable record names each field, and the Raw one is the stored bytes. The debugger's line for an enclosure, a panel item
or a footprint ends with what 3D last said, in words. The inspector shows a part view's media type and the start of its text.
