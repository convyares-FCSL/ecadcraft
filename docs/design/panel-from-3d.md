# A panel laid out in 3D

A panel laid out in a 3D program becomes the ordinary panel layout page: each device is an ordinary footprint, and each
rail, trunking run and cut-out an ordinary panel item. There is no second page for the 3D drawing. Tags, dimensions,
notes, BOM refs and detail pages belong to ECAD.

**Built:** the records below, with saving, opening, merging and rescuing them; comparing a drawing with the panel; the commands that update,
detach and follow; the checks; drawing the page with what an update brings; and the window's **Update from 3D**, **Detach** and **Device
detail** ([Panel layout in 3D](../user/panel-3d.md#update-from-3d)). It is the only way a panel comes back from 3D; a DXF
placed by hand is a [background](../user/background-drawing.md) and says nothing of the panel. The open work is PAN-32 to PAN-34 on the
[roadmap](../roadmap.md).

## What is stored

Every field is left out while empty:

```text
PanelPlacement  + in_3d: DeviceIn3d
DeviceIn3d      { face, at, turn, part_no, shape: ShapeIn3d }
ShapeIn3d       { size, front, picture: Picture, from_left: Picture }
Picture         { view, fits }

PanelItem       + in_3d: ItemIn3d
ItemIn3d        = Rail     { face, from, axis, length, profile, part_no }
                | Trunking { face, from, axis, length, width, depth, style, part_no }
                | CutOut   { face, at, shape }
                | FittedPlate { face, at, size, part_no }

Enclosure       + in_3d: EnclosureIn3d
EnclosureIn3d   { link: Follows | Detached, taken, size, room, plate: SheetIn3d, door: SheetIn3d, left_out: list of LeftOut }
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
  comb busbar, which 3D does not give.
- **`shape`** is what the model of the device is like. A device with no size is a box of a made-up size in 3D, a stand-in, and has none:
  the box says where the device stands, never how big it is, how far it reaches or what it looks like.
- **`front`** is how far the part's foremost point stands from its face: it decides what covers what.
- **`fits`** is ECAD's size of the device that the picture belongs to, a strip's from the export its part was made from. When ECAD's size is no longer that, the picture is
  out of date. A picture is never stretched.
- **`from_left`** is the device's outline from the cabinet's left, of a device on the plate or the door, for the
  [depth views](panel-side-views.md#the-picture-from-the-side). Its `fits` is ECAD's whole depth by the height as it stands, by itself, so a changed depth
  leaves the picture from the front as it was.
- **`taken`** is the fingerprint of the drawing last taken, so the same one is not taken twice.
- **`left_out`** names what is in 3D and not on the panel, and why: no device assigned, on no
  face, behind the door, one device on two parts, not in the project, not in this enclosure, too heavy to draw in detail, or an unknown rail
  profile.
- **Device detail** is the page's, not the device's: at a small scale a terminal strip's lines close up to a dark block, and
  the same strip is clear on a detail page. Automatic goes by the scale.

## Part views

A part view is what is seen of one part from in front of its face. The plate and the door have one each: their outline with
its holes, and a device on the plate or the door one more, its outline from the left. A view is an asset of the media type `application/vnd.ecad.part-view+json`, named by the SHA-256 of its bytes.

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

## What an update compares

The file ([its format](../reference/panel-drawing.md)) is refused whole when it is damaged or for another project or enclosure, and so
is one for a detached panel. Comparing records nothing. It gives one plan, the same for the window, an agent and the checks: what
is taken without asking, the questions with their presets, what stays as ECAD has it, notes, and what is left out.

**A place is compared three ways**: ECAD now, 3D now, and where the two last agreed.

| Case | The point of agreement |
| --- | --- |
| 3D imported an export made after ECAD's last update, and took this place from it or from an earlier export made after the same update | That place: the file's `agreed` |
| Anything else: no such export, 3D kept its own place, or the update was undone | `in_3d` in the project |

"After the last update" is when the file's `drawing_taken`, which 3D hands back from the export, is the enclosure's `taken`. That
ECAD exported a place is not enough: an import does not move what is laid out in 3D, so 3D's old place would look like a new
one and undo ECAD's move.

| Changed since | What happens |
| --- | --- |
| Neither, or both to the same | Nothing |
| 3D only | 3D's place is taken |
| ECAD only | ECAD's place stays, and the closing line says so |
| Both | Asked, as moved on both sides; preset ECAD's |
| No point of agreement, as at the first update for a part that took no place from ECAD | Asked, as in another place in 3D, since nobody can say which side moved it; preset ECAD's |

Lengths within 0.5 mm are the same, and ECAD's own number stays.

**Sizes, parts, and a run's length, profile, section and type** are asked about when 3D's value differs from ECAD's and is not the one
`in_3d` holds, which was answered. The same change on the same part number is one question.

| Value | Preset |
| --- | --- |
| A device's size or part, the enclosure's, the plate's and the door's size | ECAD's: it is typed from a datasheet. 3D's when ECAD has none, or still has what 3D last said, so that only 3D changed it |
| A run's length, profile, section, type and part, and a cut-out's shape | 3D's, where a run is laid out. ECAD's when it was changed in ECAD since. A part typed in ECAD that 3D never had is ECAD's |

An accepted size goes into the device's datasheet values and an accepted length into the run, so both reach the BOM. An accepted part
number clears the order number, datasheet, link and pack size of the old one. A strip's width is its positions times its pitch, so 3D
cannot change it; a difference of a pitch or more is a note. End brackets and covers stand beside the positions, so while the strip's positions
are those its picture is of, the room it takes on the page and in the checks is as wide as its model.

| Particular case | What happens |
| --- | --- |
| A stand-in box, for a device with no size | Its place is taken and nothing is asked. The footprint is drawn as for any device without a size, with no picture |
| No layout page yet | The step also adds it, as **New page** does |
| A layout made in ECAD first | Only what 3D changed is taken. What 3D never held stays; a device the file names as not placed is asked about, with the first drawing only |
| A rail drawn in both programs | A new run covering at least half of ECAD's of the same kind and direction is offered as its replacement. Devices, comb busbars, dimensions and detail pages go over to it, and it keeps ECAD's note |
| A device or run gone from 3D | Asked; preset: take it off if 3D held it, else keep it. The device itself is never deleted |
| Taken off the panel in ECAD, still in 3D | It comes back and is named in the closing line, since its `in_3d` went with it |
| A door taken off in ECAD | It stays off. A door 3D has and ECAD never had is added |
| A device added in ECAD since the export | Untouched |
| A device deleted in ECAD, or in another enclosure now | Not placed; named |
| Retagged in ECAD | Nothing: devices are matched by id, and the tag is ECAD's |
| Location renamed or changed | ECAD's stays; noted |
| On a wall | Taken as on the plate. No page gets a view for it by itself; Checks names a side with something on it that no page shows |
| A fitted plate moved, resized, gone or of another part | As a rail: what stands on it goes along with a move |
| Used twice in 3D, or behind the door | Its footprint stays as it is; named |
| A rail moved in 3D with a device on it that 3D does not have | The device goes with it; only across when the rail's length changed too |
| Only an outline from the side is new | Taken without a question; the closing line says so (`2 devices: new outline from the side`) |
| The same drawing again | `Nothing new from 3D`; the places ECAD kept are offered again, as in another place in 3D, preset ECAD's |

**Rails and off-centre devices.** A real device's centre is often far from its rail's centre line. The file names the rail and the
place is taken as it is. A move along the rail keeps both the rail and the distance from its line.

## One step

The step holds one op for each thing that changed and one for the enclosure: a dozen updates that each move one device record that device
and the enclosure, a dozen times. It is made again from the document as it is, so answers given to a plan that no longer holds are refused.
It names every view the panel then shows, so a lost one is put back; the views are kept in the file before the step is committed.

- **Undo** takes back the whole step, `taken` included. Updating again offers the same changes.
- **Two branches** that take the same drawing merge without a question: the ids of a footprint and a page made by an update are worked
  out from the device and the enclosure they are for.

## Finding the drawing

Nobody names the file. It is `<code>.panel-drawing.json` in the project's subfolder of this machine's exchange folder, beside the export it
answers. The program that opens the project gives it that folder: the window its own, and `ecad-mcp` its `--automation-read-root`. The newest
file that names the enclosure is taken, so one sent before the location was renamed is found too. One that cannot be read counts by its name,
and is refused instead of passed over for an older one.

A 3D program may be unable to write a file longer than 1 MiB. A part of exactly 1,048,576 bytes goes on in the next (`.panel-drawing.2.json`,
`.3.json`); any other is the last, so a part left by a longer drawing before it is not read. The parts are joined before anything is read. A
part missing is refused by its number, and parts whose fingerprint does not come out right as being of two sendings.

## Commands

| Command | Does |
| --- | --- |
| `panelfrom3dinfo` | The plan, with the drawing's fingerprint: changes, new `pictures` of what no change names, questions, what stays and what is left out. Records nothing |
| `panelfrom3d` | The step. With something to ask and no answers it records nothing and returns the questions |
| `paneldetach`, `panelfollow` | The link, below |

- **Answers belong to one drawing.** They come with its fingerprint, and are refused when another was sent since. Every question needs one: a
  preset is what the window shows chosen before a person says Update, and is never taken for an answer nobody gave.
- **An agent may do what a person may, with writes on.** Its update is one step that undo takes back. The help tells it that the person decides
  what is asked. `panelfrom3dinfo` works with writes off.
- **A lost view** is put back by the same drawing too, when there is nothing else to take.

## In the window

- **One press.** With nothing to ask, the step is recorded at once. With something to ask, one dialog has every question with its preset chosen;
  **Update** sends the answers with the drawing's fingerprint.
- **Never on the window's thread.** Finding, reading and comparing run on a copy of the project (`Source`). The drawing read there is handed to
  the command (`Handover`), so recording the step reads no file. While the state is shown, the folder is looked into every 2 s for the names,
  times and lengths of the files; one is read only when these changed.
- **Never an old list.** When the project changes or 3D sends again while the dialog is open, the list is made again and says why. An answer stays
  where the question is the same. **Update** looks once more before it records.
- **One way for each enclosure.** With a mapped drawing on a page of its own, the buttons are that page's and an update is refused. Without one,
  nothing offers to place a drawing but the card's part for another program's, and that part goes when the panel follows 3D.

## Detach

**Detach** ends the link: everything stays as it is, pictures included, and an update is refused with the reason. **Follow 3D again** changes
nothing by itself: the next update compares with what 3D last said and so shows every difference. Each is one undo step. A panel that took no
drawing has no link, and both are refused.

## Checks

| Check | Says |
| --- | --- |
| `differs-from-3d` | The devices, runs and cut-outs, and the enclosure, that ECAD has otherwise than 3D last said. Not when detached |
| `left-out-of-3d-update` | What the last update left out, and why |
| `picture-out-of-date` | A device whose front is no longer the size its picture is of (`fits`), so that a rectangle stands in for it |
| `view-lost` | The things whose view the file does not hold, or holds damaged |

The rows for a whole enclosure have the button **Update from 3D** while the panel follows 3D. They follow from the records, not from the file in
the folder: a drawing sent and not taken yet has no row. The first, second and last are one row
for each enclosure ([the rules](../user/checks.md#panel-layout)). `footprint-overlap` leaves out two devices that both came from 3D and do not
meet in depth: `front` and the depth say how far from the face each one reaches. Devices butted in 3D are as wide as their models there and as
their datasheets say here, so an overlap of up to 1 mm is none; a deeper one is a row.

## On the page

A panel laid out by hand and one from 3D are drawn by the same code (`ecad_engine::panel::draw`), so a page may hold both. On
screen, in a print, in an issued revision and in a DXF it is the same drawing.

**What covers what.** Each device is a blank area in its outline, without the outline's holes, and its lines on it. From the back:

1. the plate and the door, with their holes;
2. rails, then trunking runs, the shallowest first: each run is a blank area with its hatch on it, so the plate's holes and edges do
   not show through it;
3. the devices, the one furthest back first. How far out a device stands is `front` when it is still on the face 3D said it of, else its
   datasheet depth. One with neither is behind the others: nothing says that it hides anything;
4. cut-outs, whose dashes show on the device before them, as a technician has to find the hole;
5. comb busbars, dimensions, labels and notes, which nothing covers;
6. what a person drew on the page.

**Where a tag stands.** On a blank patch of its device, the one nearest the middle: inside the outline, not over a hole, and clear of the
picture's lines, a door device's centre marks, what lies on the device and the devices before it. A patch with half a text height of room
all round comes before one with a fifth, and a level tag before an upright one. With no patch the tag is beside the device, its leader
ending on the outline and not on the box round it; beside the centre marks of a device in the door, so as not to lengthen them. A BOM ref
stands by the same rule, but is never turned. It is one rule (`panel::patch` in ecad-electrical), whether the device has a picture or is a rectangle.

- **Fills and images are behind every blank area**, whatever their place on the page, because the canvas draws them first. So
  no part of a panel is a filled shape, and a hatch, a fill or an image that a person puts under a device does not show through it.
- **True size.** A picture's middle is where the device's is, in quarter turns, and it is never stretched. A rectangle of
  ECAD's size stands in when the view is lost, or when ECAD's size differs from `fits` by more than the 0.5 mm an update takes for the
  same. `panel::views::stand_ins` gives which and why, as a value.
- **Device detail.** Automatic draws a picture's inner lines down to 1:5, and outlines at a smaller scale. On a detail page
  a device without a picture shows made-up screws with their labels. One with a picture shows neither, as labels spread evenly along
  an edge would stand at the wrong screws; only a terminal strip has its position numbers written on it.
- **Read once.** The page's drawing holds the bytes of its views, as it does those of images. A view read from them is kept by its
  hash for every project of the process, up to 64 MiB of those no page asked for last. Moving a device reads and parses nothing.
- **In a DXF** each device is one group, holding its blank areas, their outlines and its lines, and so is each trunking run, so that
  moving the group leaves nothing behind. On the page itself a click picks no part of either.

## What the debugger and the inspector show

The Readable record names each field, and the Raw one is the stored bytes. The debugger's line for an enclosure, a panel item
or a footprint ends with what 3D last said, in words. The inspector shows a part view's media type and the start of its text.
