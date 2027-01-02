# ECAD plugin for SolidCraft

A SolidCraft plugin that brings the devices of an ECAD enclosure into the design of its cabinet as data, keeps which 3D part is which device, and
exports the panel back to ECAD as it stands there. It draws nothing but a box a person asks for. It is the SolidCraft side of
the panel link: ECAD writes a **panel exchange file** (`+CP1.panel.json`, **Export for 3D** or `panelexport`);
the plugin imports it into a finished cabinet, where the person assigns each part; it then writes how the cabinet stands as a
**panel drawing file** (`+CP1.panel-drawing.json`) beside the exchange file, from which ECAD lays the panel out (**Update from 3D** or
`panelfrom3d`). All of it goes through one [exchange folder](../../docs/reference/panel-exchange.md#the-exchange-folder-and-its-list-ecadpanel-index-version-1)
for every project. The steps a person follows are in the user guide
[Panel layout in 3D](../../docs/user/panel-3d.md); the files are described in
[Panel exchange file](../../docs/reference/panel-exchange.md) and [Panel drawing file](../../docs/reference/panel-drawing.md).

- Its own Cargo workspace, outside ECAD's. It uses no ECAD crate: the two JSON formats are the whole contract.
- A SolidCraft **command plugin** for the plugin interface `craft:plugin@0.2.0` (world `panel-plugin` with the interface `dialog-provider`),
  checked against SolidCraft 0.75.0. The interface file `wit/plugin.wit` is SolidCraft's published
  `crates/craft-plugin/wit/plugin.wit` at tag `v0.54.1` (MIT OR Apache-2.0), copied unmodified as SolidCraft's
  plugin guide says to; its copyright and licence notice is `wit/NOTICE`, which goes along in the package with the texts of both licences. Nothing else of SolidCraft is copied. `wit/ecad-panel.wit` is this
  plugin's own: its world with the interface `folders`, by which it reads a file of more than 1 MiB in pieces, and `dialog-provider`, by which the forms of `location` and `put-on-rail` open filled in.
- The only `unsafe` is the Component Model glue wit-bindgen generates from that file, alone in
  `plugin/src/bindings.rs`, which allows `unsafe_code` for itself; the workspace denies it, so the hand-written
  code (`guest.rs`, the host over SolidCraft's imports, included) cannot use it. ECAD's `cargo xtask layers`
  refuses `unsafe` or its allowance in any other Rust file of the repository.
- Licence: MIT OR Apache-2.0, as the repository.

## What it is not

- **Not a part of ECADCraft's program.** It runs inside SolidCraft, which loads it; ECADCraft runs without it, and it without ECADCraft.
- **Not a way to draw the cabinet.** The person builds it in SolidCraft. The plugin makes nothing but a plain box, when asked.
- **Not the panel's layout.** It says where the parts stand. Which rail a device is on and what the page looks like, ECADCraft works out from that.
- **Not a live link.** One program writes a file and the other reads it when a person says so.

## How it works together

**A panel goes to 3D and back.**

1. ECADCraft writes the exchange file. **Import/Refresh** runs the entry `import-refresh`: `exchange.rs` checks the file and `record.rs` keeps its
   data in the design.
2. The list shows each device. The person picks a part and assigns it, and `links.rs` writes the device's id on that component. So the link goes along
   with an undo or a copy.
3. **Export** reads where each assigned component stands and works that out from the front of the cabinet. For each part it takes a view, or the kept
   one when the part has not changed. `panel_drawing.rs` writes the file.
4. ECADCraft reads it with **Update from 3D** and lays its panel page out.

Every entry reaches SolidCraft through one trait, `Host`. In the plugin that is SolidCraft's own interface (`guest.rs`); in the tests it is a
stand-in, so nearly all of it is tested without SolidCraft. What each entry does is below.

## Versions of SolidCraft tried

SolidCraft comes out nearly every night, and not every version is tried. The plugin is tried by [the list of steps](../../docs/developer/solidcraft-check.md) before a release of
ECADCraft, and when SolidCraft changes something big or breaks the plugin's interface. Versions newer than the last one here usually work.

| SolidCraft | System | Plugin | When | Result |
| --- | --- | --- | --- | --- |
| 0.74.0 | Windows | 0.2.18 | 2026-12-31 | Not all steps: 3, 8, 9 and 15 by hand, on a real cabinet that stood straight and turned by 90°, and Make box for a gland plate; all end-to-end tests. All as it should be |
| 0.75.0 | Linux | 0.2.17 | 2026-12-28 | Checked before the list of steps was written, so not by it |
| 0.74.0 | Windows | not noted | not noted | Tried before the list of steps was written, so not by it |

The package of 0.2.19 passes the check of SolidCraft 0.80.0 (`solidcraft-cli plugin check`), which reads a package and runs nothing of it.

### A SolidCraft that does not fit

- **Too old.** SolidCraft reads the oldest version the plugin takes from its manifest (`min_host_version`, 0.72.0) and refuses to install it in an older one, naming both.
- **Its interface has changed.** When SolidCraft no longer has a command the plugin needs, or the list of components or of bodies comes without its rows, the entry fails with `this SolidCraft and the ECAD plugin … do
  not fit together`, and says what was missing and what to update.
- **What the plugin cannot know.** SolidCraft does not tell a plugin its version. When it no longer has an interface the plugin is linked to, it does not load the plugin at all, and says so in its own words.
  A command that takes other parameters than before is refused in SolidCraft's words, as is one a person gave a wrong pick.

## What it does

| Entry | Effect | What it does |
| --- | --- | --- |
| `import` | edit | Reads a panel exchange file from the approved folder: `file`, its path there, or with none the newest in `index.json`. Checks `format`, `version` and the fingerprint, and refuses in words an id not shaped as ECAD writes it, an entry of another enclosure, a device on a rail or anything on a fitted plate that the file does not hold, a size below zero, or a word that is none of ECAD's twelve faces. Keeps the data [in the design](#what-the-design-keeps) and touches nothing in 3D. One undo step, or none when ECAD has nothing new. Returns `new`, `gone_from_ecad` and `retagged`. |
| `import-refresh` | edit | The person's button **Import/Refresh**, which asks nothing. In a design that holds a panel: `import` of that panel's own file when it is there, the lists read again either way, and [the tags in 3D](#tags-in-3d) put right; without the file the message says the export was not found. In one that holds none: `import` of the panel clicked in the list, or of the only one waiting, and with several the list of them. No undo step when ECAD has nothing new and every tag is right. |
| `import-text` | edit | For agents and scripts, and in no menu: as `import`, from the file's content (`exchange`, as an object or as text). |
| `refresh` | edit | For agents, and in no menu. Fills the lists and returns them: `cabinet` (the enclosure, the door and the plate), `runs` (the components assigned as rails and as trunking), `rails` ([their names](#the-list-of-rails)) and `devices`, each with `assigned`, `drawn` and `parts` (the components that are it), and the parts that are nothing of this export. In a design with no panel it lists the panels waiting. It changes nothing but [tags in 3D](#tags-in-3d) that are not right; it is an `edit` because only such an entry may ask for the folder's path and keep what it said for **Messages**. |
| `devices`, `rails`, `messages`, `tags` | edit | The four buttons of these names in the tab View, which ask nothing: each [turns one thing on or off](#panels-and-buttons). `devices` is the list the person assigns from and `rails` the list of the rails, both filled as `refresh` does, `messages` the panel **Messages**, with all that the last run said, and `tags` [the tags in 3D](#tags-in-3d). Each returns all four as they are now. Only `tags` changes the design, in one undo step. |
| `show-or-hide` | edit | For agents, and in no menu. Shows or hides outright: `devices`, `rails`, `messages` and `tags`, each true or false, whatever it was, and one left out stays as it is. Returns the same. An entry apart, as SolidCraft opens a form for a button whose entry takes a value. |
| `goto` | edit | A click on a row, or an agent's `device` (its tag, its id, or `enclosure`, `door`, `plate`, or a rail's name, `Rail 1`). On a group's row it opens or closes the group and does nothing else. It keeps the row for the ribbon's buttons, selects the part and [shows it from the front](#going-to-a-part). |
| `show-inside-outside` | edit | The button **Show inside/outside** in the tab View: [shows one half of the cabinet](#going-to-a-part) and hides the other. Returns `shown`, `inside` or `outside`. One undo step. |
| `assign` | edit | For agents, and in no menu. Makes the component selected in 3D the part of the row clicked. Every other part that was the device loses it ([assigning](#assigning)). One undo step. |
| `unassign` | edit | For agents, and in no menu. Takes the device of the row clicked off its part. One undo step. |
| `assign-unassign` | edit | The person's button **Assign/Unassign**: does whichever of the two [fits what is selected](#the-one-button-for-both). One undo step. |
| `location` | edit | The ribbon's **Location**, a form with one field, `location`: one of [the twelve faces](#locations), by the word the files have for it. Sets by hand where the row clicked is located: a device, a fitted plate, a rail's component, or the components of rails or trunking that are selected, else all of them. The form opens with the location it has. One undo step. |
| `auto-locate` | edit | **Auto locate**: measures [where everything assigned stands](#measuring-the-locations) and keeps that as its location, but for what was set by hand. Returns `devices`, `fitted_plates`, `by_hand`, `at_no_face` and `pieces_apart`. With the enclosure, the door or the plate not assigned it changes nothing and opens the form of the next. One undo step. |
| `auto-locate-with` | edit | As `auto-locate`, with `enclosure`, `door` and `plate`, picks of SolidCraft's of a body or a face, which it assigns first. One left out is done without. |
| `auto-assign` | edit | **Auto assign**: assigns all that has no part to the one component called as it is. Returns `assigned`, `no_component` and `several`. One undo step. |
| `make-box` | edit | [A box](#make-box) for the device or the fitted plate of the row clicked, which has no part, assigned to it. One undo step. |
| `put-on-rail` | edit | The ribbon's **Put on rail**, a form: [seats a device on a rail](#put-on-rail) with a joint along it. `seat`, `top`, `bottom` and `rail` are lists of one pick of SolidCraft's (`{"type": "face", "body", "index", "point"}`), `height` and `depth` millimetres; all may be left out. `keep_open` opens the form again and is for a person only. Returns `device`, `rail`, `joint` and `moved`. One undo step. |
| `detail-outline` | edit | The ribbon's **Detail/Outline**: swaps how `export` draws what the row clicked is, a device, the door or the plate, in detail or as an outline. One undo step. A part exported as an outline because its lines were too many stays so, and the message says how to have them. |
| `draw-as` | edit | For agents, and in no menu: the same with the state given, `as`: `detailed` or `outline`. |
| `export` | edit | **Export**: writes the panel drawing file ([below](#the-panel-drawing-file)). Returns `files`, `fingerprint`, `devices_placed`, `views`, `views_drawn_now`, `outlines_drawn_now` (those from the side) and `left_out`. |
| `export-with` | edit | As `export`, with `not_sure` (`draw` or `keep`: what to do with a part that may have changed) and `folder` (the exchange folder, to read a view of more than 1 MiB). Its form opens by itself when `export` has to ask; without a window that run ends instead, naming the parts and this entry. |

### The panel drawing file

`export` writes [`<panel>.panel-drawing.json`](../../docs/reference/panel-drawing.md) beside the exchange file.

- **How a view is made.** Between a checkpoint of the design and its restore, SolidCraft draws the part alone at 1:1 in a temporary drawing and
  writes it as an SVG; `inspect.silhouette` gives what the part covers, and the outline is that edge laid on the lines drawn. So the design, the
  person's drawings and the undo list are as before, also after a run that failed or was stopped. A plain box is its rectangle and is not
  drawn.
- **The outline from the left** of a device on the plate or the door is of all of it as it stands, also of what is behind the door. One `inspect.silhouette` gives it,
  of 1024 rows at most, so a step in it is right to a thousandth of the device's height. Nothing is drawn or cut for it, so no part is too heavy for it. A part SolidCraft gives no silhouette of
  goes without, and the message names it. It is kept as the views are, with the faces and edges of the part as it stands: turned, a part has another, and moved the same. The faces read for
  the view from in front are used for it, so only bodies that view leaves out are read besides.
- **The file the views go through** is `part-view.svg` in the project's subfolder. A plugin cannot delete a file, so it is one name for all and
  is emptied at the end. After a run SolidCraft ended by itself it holds the last part until the next.
- **A view of more than 1 MiB** cannot be read by `files.read-file`, and a reply so long would end the run. The part becomes its outline, `too_heavy`.
  With the exchange folder given in `export-with`, which SolidCraft asks for at each run, it is read in pieces.
- **What stops it.** Rails, trunking or a fitted plate assigned to a component with no body are named, and nothing is written: without them in the file ECADCraft would take its own off. So is nothing written when the
  mounting plate [does not lie across the front](#front-and-top).
- **Kept views.** Each view is kept in the plugin's data in the design, with the faces and edges it was drawn from: kind, area, middle and
  radius of each face, length, middle and ends of each edge, from the part's own corner. While each has its own within 0.01 mm, the
  same bytes are exported. A body of about 2,300 faces or 3,000 edges cannot be read in one reply: with its volume, area and centre the same it is
  not sure, and the person is asked. All of it is in the design's own file; none of it counts as a change when nothing was drawn.
- **Small gaps.** SolidCraft leaves gaps of up to 2 mm where an edge lies exactly beside or behind another. One of up to 0.1 mm is closed. For a
  longer one the part is drawn twice more, from a thousandth to either side, and the gap is closed when a line runs along it there.
- **The outside of the door and of a wall.** Of a part located there a body behind the face, or less than 1 mm in front of it, is left out; one that passes through
  is cut with a box inside the checkpoint. `front` is how far the part stands out of the face, on every face.
- **An open door.** A door that stands open is turned shut for the drawing with what is on it, about the edge nearest to a front corner of the enclosure.
  One that is tilted or taken off is refused, asking to shut it. Where an open door will be when shut is known well enough for a view and not for a measure, so `room` is `null` then.
- **Fitted plates.** Each is written by its id in ECAD, with the place and the size of the box round its large bodies on the face it is [located](#locations) at. One that is there twice, or does not stand
  square, is left out by name. The file does not say what is on which plate: that is ECAD's.
- **Cut-outs.** A cut-out of ECAD is looked for among the holes in what it is cut in: the fitted plate, when that is assigned, else the plate, the door or the wall. Of a wall only the outermost 0.5 mm are drawn
  for that, as what is behind the wall would show through the hole. Those drawings are not exported. An opening in the inside of a door or a wall is found from outside, and its place is given on the side ECAD has it on.
- **Runs.** What the components assigned as rails and as trunking hold: each body in one is a run, and so is each component in one, whatever that is made of. A body inside another, as the lid of a
  trunking, is a piece of that. What the component is assigned as says which of the two it is; the section says the rail's profile, or none that is known. A run's id is worked out from the
  enclosure's id and its place in the design (the component's and placement's ids, or a body's name), so it is the same at each export and a copy's is another.
- **Cut-outs.** A hole of the cut-out's shape at its place in the export is the cut-out. Without one there, the only other hole of that shape on the face
  is; with several, none. Every other hole is in the face's own view.
- **Turn.** It is counted from how the part stood when it was assigned, which is taken for the turn ECAD has. When its box then is nearer the device's
  exported size the other way round, it is taken a quarter turn from that, so a part lying on its side is the device turned and not one of another size.
- **Limits.** 150 devices of 40 shapes, of 246 faces each, take about an eighth of the instructions and a tenth of the memory SolidCraft allows a run,
  and a real cabinet of 12 makers' models, 23,000 faces in all, a tenth of the instructions without the outlines from the left. SolidCraft ends a run past them, with nothing changed.

### What the design keeps

**The panel**, in the plugin's own data in the design (`record.rs`): the export's fingerprint, project, enclosure, location, cut-outs, fitted plates and place in the
exchange folder, and of each device its id, tag, description, location, size, part and place, and how much of it is behind its face when it goes through that. The enclosure's IP rating, a trunking type, a device's shape
and printed terminals, and what a comb busbar lies across are read and checked in the file, and not kept. The [Front and Top](#front-and-top) read last are beside it, when the design has its own. Another import replaces it, and no link is in it.

**Which part is which**, on the components, so that an undo, a deleted part and a pasted copy need no repair:

| Property | On | Holds |
| --- | --- | --- |
| `ecad.role` | every part assigned | `enclosure`, `door`, `plate`, `device`, `rails`, `trunking` or `fitted-plate` |
| `ecad.enclosure` | every part assigned | The ECAD id of the cabinet it is of (`enc-…`) |
| `ecad.device` | a device | Its ECAD id (`cmp-…`) |
| `ecad.plate` | a fitted plate | Its ECAD id (`pni-…`) |
| `ecad.turn` | a device | The turn ECAD had it at when it was assigned |
| `ecad.base` | a device, the mounting plate | How it stood in the design when it was assigned, from which a device's turn is counted. That of a part assigned after the whole cabinet was turned is as if it had not been |
| `ecad.drawn` | a device, the door, the plate | `detailed` or `outline`, as the person chose; without it a device is detailed and a face an outline |
| `ecad.location`, `ecad.located_by` | rails and trunking | [Where they are located](#locations), and `hand` when a person said so; without them they are on the mounting plate |

The location of a device or a fitted plate is in the plugin's data, under `locations` by its id, and only when it is not as ECAD has it: it belongs to what ECAD has and stays when its part is unassigned or changed for another.

A device's tag, its location code in ECAD and its part number are in the record alone: they follow ECAD at the next import, and a component keeps the name and part number it has.

**The row clicked**, in the user's settings and not in the design, so a click is no undo step. SolidCraft gives a ribbon button nothing of what is picked
in a panel, so the click keeps the row and the button reads it. An entry with a button in the ribbon has no parameters at all, but for `panels`, `put-on-rail` and `location`: with one, SolidCraft opens a form
instead of running it. Assigning takes the click once: the next part needs a click of its own, or it would be given the
device before it. Kept with it are the components that the click selected, or that were assigned, last; and for the forms of `location` and `auto-locate-with`, where that row is
located and what of the cabinet is not assigned. SolidCraft gives what fills a form a quarter of a second, too little to measure a design.

A design whose record is of another version was drawn by an earlier plugin, and every entry refuses it in words. One whose panel was imported from an earlier version of the exchange file goes on once it is
imported again: until then every other entry says to press **Export for 3D** in ECAD and then **Import/Refresh**. What is assigned is on the parts and stays.

### Importing again

The data is replaced, and nothing in 3D is moved, made, deleted or renamed. The message names devices that are new, gone or have another tag. The export of
another panel is refused. A part whose device is gone has a row of its own under the devices, in the group **Not in export**.

### The list of rails

The rails are what `export` writes as rails ([runs](#the-panel-drawing-file)). They are numbered as ECAD numbers them (`run_names` in `crates/ecad-electrical/src/panel/checks.rs`), so that `Rail 1` is
the same in both: face by face in the order of [the twelve](#locations), then by the upper edge from the top, then by the left edge, then by id. The places compared are those of the file, rounded alike.
Which face a rail is on is the [location](#locations) of its component. A rail at an angle is not in
the file and has no row; while the plate is not assigned, they are listed all the same. They are no devices: they do not count, and the entries for devices refuse them. A click selects the rail's
bodies, not the whole component, and frames it with the devices on it.

### Assigning

- What is selected stands for a component: a body, face or edge for the device's part it lies in, else for its own component; anything in a linked
  design for that design's component here, as SolidCraft lets nothing inside it change. A body in no component cannot carry
  a property and is refused, and so is one beside the parts of the panel in the component that holds them. For a device, so are what is assigned as rails or trunking, what lies in it, and a component placed more than once.
- The rows `rails` and `trunking` take any number of components, all that are selected at once, also one placed more than once. `assign` leaves those that are the row's already and assigns the others. One that is something else of the
  panel, lies in such a one, or holds parts of the panel is refused, and then none is assigned. `unassign` takes off those selected, or all with nothing selected.
- Neither `assign` nor `unassign` changes a shape, a name or a part number.
- `auto-assign` compares the whole name, without the `:1` of a placement; for the enclosure, the door and the plate capitals do not matter. It takes a name only when
  one component, placed once and assigned to nothing, has it.
- A device is `assigned` when one component, placed once, is it. One on more is counted as not assigned and named, as `export` leaves it out.

### The one button for both

`assign-unassign` goes by the row clicked and what is selected in 3D now:

| Selected in 3D | The row has a part | The row has none |
| --- | --- | --- |
| Its own part, as a click on the row leaves it | Unassigns it | |
| Nothing | Unassigns it | Does nothing and says to select its part |
| Another part | Assigns that in place of the one it had | Assigns it |

For the rows of the rails and the trunking it takes those selected off when all of them are the row's, and else assigns those that are not.
With nothing selected it does nothing there too.

A press that does nothing for want of a selection is a run that succeeds, as SolidCraft shows one that fails in a red banner. What to do is in
**Messages**, and an agent gets `"done": false` with the `reason`. It makes no step to undo. `assign`, which an agent runs, refuses instead.

A row on several parts keeps the one of them that is selected. Three things guard against a press that means something else:

- **Another part selected after a press**, with no click on a row between, is refused in words: it is the part for the next row, whose click was forgotten. With the same part still selected, or
  nothing, each further press takes that part off or puts it back.
- **A part just unassigned** is still selected and is nothing of the panel, as a part chosen for the next row is. A click on another row that has a part goes to
  that row's own part, so the next press does not put the one on the other. Selected again by hand, it can be assigned there.
- **A part of another device**, still selected from its own click or from being assigned, is not taken from that device for a row with no part.

### Make box

The box has the device's size, turned as in ECAD. It stands at the device's place on its face, on its rail when it has one. One that goes through the door or a wall has as much
behind the face as ECAD says; when ECAD does not say, its front is 10 mm before the face, as what lies wholly behind it is not exported. With no place in ECAD, or no plate, door or enclosure to measure from, it stands to the right of
everything. Only a box at its place in ECAD is exported as agreed with ECAD. A device with no size gets none.
It is a plain box also for a device with a **Shape** in ECAD.

A fitted plate gets one of its width and height in ECAD, 2 mm thick, as ECAD keeps no thickness. It lies on the outside of its wall, or for the inside in the wall's outer 2 mm, as nobody says how thick that is. It has no holes: the message
says how many cut-outs ECAD has in it, which are not exported until they are cut. A design imported by a plugin before 0.2.18 has no size of its plates until the next **Import/Refresh**.

### Put on rail

The joint is SolidCraft's slider, called `-F1 on Rail 1`. Its first side is what holds the rail (the component assigned as rails, or the rail's own component in it), which stays; its second is the
outermost component of the device. Limits keep the whole width of the device on the rail.

- **Seat** may be left out: with a part number that is known, any face of the device says which it is, and with none picked it is the row clicked last. SolidCraft puts what is selected when the form
  opens into the first field, so a rail's face in `seat` with no `rail` is the rail. `seat` takes faces only, or a rail selected by a click in the list would land in it.
- **Height.** `top` is the face that rests on the rail's top edge and looks down, `bottom` the one that rests on its bottom edge and looks up; on an upright rail they are the right edge and the left. One is
  enough, as on many devices one side of the slot slopes. With both, their middle is level with the rail's; with neither, that of the device's box. A face that slopes or looks another way is refused. Either of them
  picked takes the place of both remembered, so that no face is counted that the person does not see.
- **The offsets** are those of the joint: its x lies the way `height` counts and its y the way `depth` counts, so `offset_x` and `offset_y` are the two fields. The form's hook reads them back from the joint of the
  device in `seat`, or of the row clicked, so the form shows what a device on a rail has, and an offset of 0 is none. One left empty is as remembered, or none.
- **Preview.** The entry is no long job, as SolidCraft previews none, so it has 256 commands. What the components say comes with one command for all that are placed in one component
  (`assembly.bom`), so the number of devices does not count; nothing inside a device is asked. A design with more than 200 assemblies beside its devices is refused in words. SolidCraft runs a preview with its check of
  bodies off, and then reads the large imported models again when anything of the design changes in it: seconds on a cabinet with makers' models, for each value typed. So a preview, as `plugin.preview` tells it, makes one move that
  is not captured (`occurrence.move` with `capture: false`), which is not written in the design. It makes no joint, grounds no rail and leaves the tag, which SolidCraft does not draw in a preview. Any other command that writes makes it slow
  again. It measures the device, the rails, and the plate or the door they are on alone, as SolidCraft takes long to measure a maker's model for the first time, and nothing after the move is checked, remembered, said or put in the lists.
  The run measures the whole design before and after the move.
- **Along the rail** the middle of the device goes to the point at which the rail was picked, held within the rail's ends, also when it is on that rail already. With no rail picked it stays where it is along it. Where it overlaps
  another it is said, and nothing makes room.
- **Keep open.** SolidCraft closes a form that has run. With the tick, the run asks for the form again (`forms.open`) with the same values, its picks moved with the device, since SolidCraft takes no pick that is off its face.
  In a form opened so SolidCraft calls the button **Apply**, starts with **Preview** off, and never fills in what the hook says.
- **The device's tag** goes with it in the same undo step. The tags of others that moved with it follow at the next click in the list.
- **What is remembered** is in the user's settings, by part number: the number of the body in the device, that of the face in the body, its middle from the device's box, and where it looks. All must be
  as they were, or the faces are asked for again. The part numbers used last are kept, up to 32,000 bytes; SolidCraft gives a plugin 64 KiB for all it keeps.
- **More than 10 mm** of height or depth, from the rail the device stands at, is refused as a wrong face. A device at no rail may come from anywhere.
- **An earlier joint** of the plugin's on the device, known by its kind, its name and the rail on its first side, is replaced. Any other is the person's, and the run refuses. A grounded device is refused too.
- **`conflicts` and `errors`** of SolidCraft's reply fail the run, as it makes such a joint all the same. So does anything of the cabinet that is not where it was afterwards.
- **A rail on a wall** is refused. When the device is located elsewhere than the rail, the message says so and changes nothing: the location is the person's to set.
- **The door's rails** are not grounded. A joint holds a device on them when the door is swung open, by the person or by `export`.
- A device is moved and never turned. A rail at an angle is not known as a rail. A body of too many faces to read in one reply cannot give a seat.
- Nothing else in the plugin moves a part that stands in the design: `make-box` only makes new ones, and `export` swings an open door shut for the views and takes that back.

### Going to a part

SolidCraft lets no plugin switch to a perspective view, so a camera inside the cabinet shows nothing. The plugin therefore shows one half of the cabinet at a time (`seen.rs`):

- **Outside**: the door, the enclosure, and every device, fitted plate, rail and piece of trunking [located](#locations) on the outside of the door or of a wall.
- **Inside**: all else that is assigned: the mounting plate, and what is on it and on the inside of the door and the walls. The plate goes with the inside because seen from the front it is behind the door, and all that is on it is hidden then.

`goto` shows the half that the part is of, hides the other and looks from the [front](#front-and-top). For a row with parts in both, as **Rails** may be, it shows the inside and every part of the row. `show-inside-outside` changes over
without turning the view: with anything of the outside in view it shows the inside, else the outside. The part asked for and what holds something shown are never hidden, so an enclosure that is one component with
the plate in it stays. A part that is nothing of the panel is left as it is. What changes in that is an undo step; a click that changes nothing of it adds none.

### In 3D

The mounting plate's lower left corner, seen from the front, is the zero of every place, wherever the plate stands. Of a part on the door `export` draws only what comes through.

### Front and Top

The cabinet may stand any way round in the design, or lie. Which side is its front and which its top is the design's own say: SolidCraft's **Set as Front** and **Set as Top**, or with neither
SolidCraft's defaults, the front to negative Y with Z up. For a person whose up axis is Y in SolidCraft's preferences the default is the front to Z with Y up, as SolidCraft shows it. The plugin works out nothing from the door, which may stand open.

- **One seam.** Inside, the plugin works in the cabinet's directions: x right, the front to negative y, z up (`front.rs`). `seam.rs` turns all that SolidCraft says of places and directions into these, and all it is told back. The
  files, the messages and what the entries return, `moved` of `put-on-rail` too, are as seen from the cabinet's front. A place that an agent gives in a pick is SolidCraft's.
- **How they are read.** No command of SolidCraft's tells them alone. The plugin takes a checkpoint, saves a named view, which SolidCraft notes the design's Front and Top with, lists the views, goes back to the checkpoint and selects
  again what was selected. The person's view does not move, and the design and the undo list stay as they were. It never sets them.
- **When.** `import`, `refresh`, `export`, `auto-locate` and `make-box`, with their other forms, read them at each run. The rest go by what was read last while the design is open, and after it was opened again by what the plugin's record in
  the design has from the last run that wrote it. So after **Set as Front** press **Import/Refresh**; until then **Tags**, **Put on rail** and **Show inside/outside** go by the old one. A click on a row with a part turns the view, and SolidCraft's reply to that has them
  and the up axis, so it is always right. The up axis is known from the first such click.
- **What is noticed.** When the mounting plate does not lie flat across the front, `export` and `make-box` are refused and `auto-locate` locates nothing, and the message says to use **Set as Front** and **Set as Top**. A front that is wrong by half a turn is not noticed.
- **A cabinet that is turned** as a whole, and its Front and Top set anew, is exported as before, with the views it had. A device's turn is counted against the mounting plate (`ecad.base` of both), so the turn of the whole is none of its own. In a design whose plate
  was assigned by a plugin before 0.2.18, take the plate off and assign it again before you turn the cabinet.
- A cabinet that stands askew, along none of the design's axes, is refused: its plate lies flat across no front.

### Which bodies are a device

- Every body in the component that carries the device's `ecad.device`, and in the components nested in it at any depth. A nested component that has its own
  `ecad.role` is not part of the one it lies in. The enclosure, the door, the plate and the rails and trunking count the same way.
- Every other body is nothing of the panel and is left out by the name of the outermost component that holds nothing of the panel.

### Locations

Each device and each fitted plate is located on one of ECAD's twelve faces, and so is each component of rails or of trunking, for all in it. Left and right are as seen from the front.

| Face | In the lists | The word for `location` and in the files |
| --- | --- | --- |
| The mounting plate | **Plate** | `plate` |
| The door | **Door out**, **Door in** | `door-outside`, `door-inside` |
| The left side | **Left out**, **Left in** | `left-outside`, `left-inside` |
| The right side | **Right out**, **Right in** | `right-outside`, `right-inside` |
| The top | **Top out**, **Top in** | `top-outside`, `top-inside` |
| The bottom | **Bottom out**, **Bottom in** | `bottom-outside`, `bottom-inside` |
| The back | **Back out** | `back-outside` |

- `export` writes the location as the face and measures the place on that face. It guesses nothing. What stands well off the face it is located at is exported there all the same, and the message names it.
  What is located on a face that is not in 3D is left out, and the message says which face that is.
- A device or a fitted plate starts on the face ECAD has it on, and with no place in ECAD on the mounting plate. Until somebody or `auto-locate` says otherwise it follows ECAD at each import. Rails and trunking start on the mounting plate.
- Places on a wall are measured from the enclosure's outer box, for its inside too: how thick the wall is, is not measured, so `front` of what is fixed to the inside of a wall is more by that.
- `location` sets it by hand, which `auto-locate` then never changes. Only an undo, or `location` again, changes what was set by hand.
- [The tags](#tags-in-3d) and [going to a part](#going-to-a-part) go by it too.

### Measuring the locations

`auto-locate` measures from what is assigned as the enclosure, the door and the mounting plate, as they are now. The plate and the door are each the box round their large
bodies (at least half the size of the largest), so screws, hinges and a lock do not move them.

1. The middle of the device's box, seen from in front of the face, must lie within the face.
2. It is at **the plate** when it stands in front of it and overlaps it, or is at most **20 mm** clear of it: the deepest rail (15 mm)
   and a little play. So it is when it is near neither the plate nor the door, but at most **60 mm** off the plate and at least twice as far from the door (a rail on brackets).
3. It is at **the door** when it overlaps it or is at most 20 mm clear of it: on the outside when it stands more than **1 mm** out of the door's front, as a push button does, else on the inside.
4. It is at **the outside of a wall** when it stands more than 1 mm out of the enclosure's side and overlaps that or is at most **3 mm** clear of it, and at **the inside** when it does not, and is at most 20 mm from it.
5. At one face only: it is on that face. At several, as a device on the plate beside a side wall, it is on the one of them that ECAD has it on, else on the one it is located at now. When it is at neither
   of those: on the outside of a wall, the plate, the outside of the door, or the inside of the door or of a wall, the first of these that it is at and the nearest of two alike.
6. At no face, it keeps the location it has and is named.

A **fitted plate** lies flat on its face, so a wall that only its edge touches does not count, as the side walls for a gland plate as wide as the cabinet. In the opening of a wall, or at most 3 mm from its outer face, it is at the
outside and the inside of that wall, and rule 5 takes the one ECAD has. When ECAD has it on another wall, it is on the outside when it is level with the wall's outer face to 1 mm, else on the inside. A plate that is no
sheet, as with its connectors in it, is measured as a device is.

What stands on a door that is open is on the outside or the inside of it by the same 1 mm. The fitted plates are measured in the same way, and so are the rails and trunking, piece by piece; a component whose pieces are at different faces keeps its location and is named, as it has
one for all. The message of `export` uses the same rule, with 20 mm for a wall.

SolidCraft opens a form for each entry with a field, also when all its fields are hidden, so `auto-locate` has none and opens that of `auto-locate-with`, which shows only what is not assigned. A field for a part takes a
body or a face, as SolidCraft has no pick for a component; it stands for its component as [for assigning](#assigning).

Limits of the rule:

- It uses boxes, so in a shallow enclosure a device that comes within 20 mm of two faces, or a switch on the plate with its
  handle through the door, reaches both. With no place in ECAD it goes by rule 5: set its location by hand when that is wrong.
- With no mounting plate assigned, or one with no body, `export` is refused. Without the enclosure, nothing on its walls is found.
- Only the middle has to be in front of the face, so a device hanging past the plate's edge is on it.

## Build

Needs Rust's `wasm32-unknown-unknown` target (`rustup target add wasm32-unknown-unknown`; no WASI: SolidCraft
links none). From the repository's folder:

```sh
cargo xtask release-plugin
```

It builds the plugin and makes its package in `target/release/solidcraft-plugin`, the `<out-dir>` below: `ecad-panel.zip` is the file to give out.
First it lists every package compiled into the plugin, the Rust standard library and SolidCraft's interface file, each with its licence and the full
texts, in `licences.txt`, which goes in the package. A licence that is not in [`licenses/allowed.json`](../../licenses/allowed.json), or one without its
text, stops it there. A plain release build keeps
the full path of each library's source, and so the name of your user folder; this command gives those folders neutral names, reads
every file of the package back and fails when one still holds them. **Give nobody a package made another way.** The two steps by themselves, from this folder, for trying a change:

```sh
cargo build --release --target wasm32-unknown-unknown -p ecad-solidcraft-plugin
cargo run -p ecad-solidcraft-pack -- <target-dir>/wasm32-unknown-unknown/release/ecad_solidcraft_plugin.wasm <out-dir>
```

`ecad-solidcraft-pack` wraps the module as a WebAssembly component (the `wit-component` crate, so no separate
tool is installed) and writes the package folder `<out-dir>/ecad-panel/` (`plugin.json`, `ecad-panel.wasm`, `NOTICE`, copied from `wit/NOTICE`, `LICENSE-MIT` and `LICENSE-APACHE`, copied from the repository's root, and `icons/`, with the icons
the manifest names) and `<out-dir>/ecad-panel.zip`. It checks the zip and stops when any of these is missing. Made by hand like this the package has
no `licences.txt`, so it is for trying only, and `--check` refuses it. Check a package by SolidCraft's rules, and a zip made before by ours:

```sh
solidcraft-cli plugin check <out-dir>/ecad-panel
cargo run -p ecad-solidcraft-pack -- --check <zip>
```

## Give out a version

A version is a release of the repository `cvonayres/ecadcraft-solidcraft` on GitHub, which `updates.github` in the manifest names. SolidCraft installs from
there by **Install from URL…**, and offers a newer one on the plugin's card. For that it asks:

- **The version goes up** in `Cargo.toml` and `package/plugin.json`, which a test holds alike, and **the tag is that version** with a `v`: `v0.2.19`.
- **One `.zip` in the release, called `ecad-panel.zip`:** the one `cargo xtask release-plugin` makes. With a second `.zip`, **Install from URL…** refuses the release.
- **Not a draft and not a pre-release.** SolidCraft takes neither.

## Install and approve

The steps are in the guide, [Install the plugin](../../docs/user/panel-3d.md#install-the-plugin): **Preferences ▸ Plugins ▸ Install from URL…** with
`cvonayres/ecadcraft-solidcraft`, or **Install plugin…** with the `.zip` (an agent: `plugin.install`). **For another folder, or over a version before
0.2.19: Remove the plugin first, then Install, then restart SolidCraft.** Installed over the old one, SolidCraft keeps the folder approved before. The
install screen asks for:

- **The folder `panel`**, read and write: where the plugin reads `index.json` and `*.panel.json` and writes the panel drawing file. Approve the
  folder ECAD shows in **Panels ▸ 3D** (`ECADCraft/3D link` in the home folder), once for all projects. If that folder is deleted, every
  entry fails with "permission denied" until ECAD makes it again in the same place.
- **The `file` commands**, for `export`, where SolidCraft writes the views itself with `drawing.export` into the approved
  folder, and to name that folder when a file is not in it (`file.locks`, whose reply gives the folder's path). SolidCraft's window keeps **Run** off until all that the plugin
  asks for is approved.

No SolidCraft setting has to be changed. SolidCraft allows a plugin 256 commands a run (**Max plugin host calls** in **Preferences ›
Plugins**) and refuses one that asks for more. A run makes at least one command for each component, so each entry but `open` and [`put-on-rail`](#put-on-rail) is a *long job*, which
SolidCraft gives over a million commands and ten minutes whatever that setting is, and the plugin asks for no more than 256. A job shows its
progress and a Cancel at the bottom right of the view, has no **Preview** box, and is one undo step.

The plugin has no network access and touches no file outside the approved folder. A file refused because the
folder was not approved is reported with the approval it needs.

**A file that is not there.** SolidCraft gives a plugin no list of the files in its folder, so the plugin goes by ECAD's `index.json`. With no panel
waiting, or a file that is not there, `import` is refused with the name asked for, the full path of the folder looked in, that it must be the one ECAD's card
shows, and how to approve another. `refresh` says the same; `open` cannot, as SolidCraft gives the path to no `read` entry. Without the `file` commands SolidCraft refuses to give the path and ends the run in its own words, that
`file.locks` is not granted; the name asked for is in the line it adds below.

**Limits of one run.** The plugin itself makes at most 4000 commands a run, so a design of more than about 3,900 components is refused. What a run of `export` may take is under [the panel drawing file](#the-panel-drawing-file). A
plugin's reply is at most 1 MiB; `export` returns the names of the files it wrote and not what is in them.

## Run

In the design of the finished cabinet, in SolidCraft: press **Devices** in the tab **View**; press **Import/Refresh** in the tab **Assemble**, assign the
parts, press **Export**, and press **Update from 3D** in ECAD.
The buttons are a group in each of three tabs, named for the plugin, **ECAD**, in the order of the manifest's entries, each by a `slots` entry of the manifest:

- **Assemble**: Import/Refresh, Export, Assign/Unassign, Location, Detail/Outline, Put on rail, Auto assign and Auto locate.
- **View**: Show inside/outside, Devices, Rails, Messages and Tags.
- **Insert**: Make box.

### Panels and buttons

SolidCraft lets a plugin add a group to its tabs and no tab of its own. The Plugins menu has them too, with **Import a panel from ECAD** and
**Export to ECADCraft with options**. None is in the Model tab (`model_group`). SolidCraft writes the plugin's name before each panel's title. The manifest declares the panels, and the plugin
returns the same declaration, as SolidCraft compares the two; it is written out in `panels.rs`, so that no run has to read the manifest for it.

- **Two lists**, a panel each and each a table, as SolidCraft's trees are not drawn yet. What a row says is made in one place, `Row::cells` in `list.rs`.
  - **Devices**: all that a part is assigned to, so that everything can be assigned with this panel alone. Columns **Device**, **Part** and **Location**; a heading, a part of the cabinet itself and a part of nothing in the export have `- - -` for
    their location. A group's row, and that of the rails and of the trunking, has the location all in it have, or `various`.
    First the heading **Cabinet**, how many of the enclosure, the door and the plate are assigned, with those three under it and the rows the rails and the trunking are assigned to. They are always shown. After them comes a row for each fitted plate ECAD has, counted with the three: **Gland 1**, **Conn. 1** or **Side 1** for
    ECAD's `Gland plate 1`, `Connector plate 1` and `Side mounting plate 1`, as the column has no room for more; the messages have the full name. Then the heading **All devices**, how many devices are assigned;
    a group for each letter code, closed until it is clicked, each with its devices in the order of their tags; last **Not in export**. In a design with no panel it has the panels waiting.
  - **Rails**: each rail assigned, or one row that says none is. Columns **Rail**, **Size** and **Location**.
- **One table in Devices**, with nothing over or under it. SolidCraft gives a table that has another under it the height that one leaves, and no less than 144 points, and does not give it back what it lost while the panel was lower. So a table
  of the cabinet's rows over the devices would be cut off when the window gets lower or another panel opens in the column.
- **The columns** are equally wide, and SolidCraft cuts off what is too long: the declaration has no width, and no divider can be dragged. In a panel 350 points wide a column has
  95 points. The cabinet's rows are not set in under their heading and a group's signs stand closer to its name, so that every name fits there but **Mounting plate**: with its two signs it needs a panel of 402 points when it is assigned and
  416 when it is not, and in a narrower one its end is cut off. A device is set in under its group, and a tag of seven characters fits. A part number may be cut: a click on the row says it whole.
- **Where they open.** SolidCraft puts a panel that is new directly under the first one on the side that its `zones` name first, and at that edge of the window when there is none. **Devices** names the right, **Rails** the left and **Messages** the bottom. A
  plugin cannot name the panel to stand beside. From then on SolidCraft remembers where the person has it, by the panel's id and its zones, so changing either loses the place.
- **Heights.** SolidCraft opens a panel as high as the manifest says (`default_height`), whatever is in it, and keeps the size it was dragged to. The rails' is that of three rows, and the devices ask for 1200 points, the most SolidCraft gives.
- **The row picked** is that of the last click, in whichever list. SolidCraft keeps a blue row in each table, by the row's id, and lets no plugin clear it. So the rows of the lists that were not clicked last are given other ids
  (`Lists::id`), and only one row is blue.
- **The circles** are empty for not assigned, full for assigned and half full for what needs a look: more than one part, a part placed twice, or one with no body. A
  group's is half full when some of it is assigned. SolidCraft's fonts have all three, and the arrows.
- **The hexagons** beside the circles say how the next `export` draws the part: ⬢ in detail, ⬡ as an outline, and none for what is not drawn, as the enclosure or a device with no part.
  A cell takes no icon and no colour, so they are characters. SolidCraft's fonts lack them, and it draws them from a font of the computer: on Windows Segoe UI Symbol, in which both are equally wide.
  A computer with no such font shows an empty box.
  A part whose lines were too many at the last `export` has the empty one, whatever was chosen. That is forgotten when the device gets another part.
- **Which groups are open** is kept in the plugin's own settings with the row clicked last, for the design that is open, so a click on a group is no undo step.
- **What a run did** is said whole in SolidCraft's finish message, which shows only what a plugin logs as a warning: it is not a fault. **Messages**
  keeps the last of them. Nothing else in the panels says it. It has the message whole in one row of a list (`item-list`): SolidCraft breaks that into lines at the panel's width, in a strip along the bottom as in
  a narrow column, and lets it be scrolled where the panel is too low. A table's cell is one line and cut off, and a plugin is not told how wide a panel is. A short message stands in the middle of the panel, as SolidCraft centres a list's rows.
- **Messages is open from the start**, and the lists until asked for are not: SolidCraft docks a panel as soon as the plugin loads, unless it is closed at first (`initially_visible`). It leaves a panel closed that was closed under an earlier version, so the
  first run that says something opens Messages as well. Once it was opened or chosen, it is as the person left it.
- **A panel closed with its ×.** SolidCraft does not tell a plugin of that. So a button goes by what was chosen last, kept in the user's settings: after a × the first press hides what is hidden already, and the second shows it. Asked to show
  a panel that is open, SolidCraft leaves it as it is.
- **No button is lit.** SolidCraft draws none of a plugin's as pressed, so **Tags** says what became of them: `Tags off.`
- **A run that failed** shows its reason in SolidCraft's status bar and in a banner of SolidCraft's own in the plugin's panels.
- **After an undo** the lists are as they were until **Import/Refresh**. SolidCraft can tell a plugin that the design changed, by an undo too (`listeners` in the manifest, `design.changed`), but gives that run 1,000,000 fuel whatever
  the manifest asks for, and filling the lists for three devices takes about 2,000,000. Such a run would fail each time and show its error in the panels, so the plugin declares none. In another design they are as they were until **Import/Refresh**, **Devices** or **Rails**.
- **Width.** A panel is as wide as SolidCraft makes the column, as a plugin cannot ask for a width.
- **A click on a row** goes to the device's part, except while a component is selected that is nothing of the panel, or is one of several the device is on: then it stays
  selected, as the row is being picked for **Assign/Unassign**. A part [just unassigned](#the-one-button-for-both) does not count as selected for a device with its own. A double-click always goes.
- **Buttons.** SolidCraft runs an entry that asks nothing on the click, so each button but **Location** and **Put on rail** is such an entry. Two of them join what an agent has apart, each entry for one thing: `import` and `refresh`, `assign` and `unassign`. Where
  an agent has something to say it has `import`, `draw-as` and `show-or-hide`.
- **Icons.** In `package/icons/`, named by `x-solidcraft-icon` in an entry: one of its own for each button, and those of Import/Refresh and Export again for the two entries in the Plugins menu. They are drawn for
  this project on SolidCraft's grid of 64: small solids in the muted greys of its palette, with a dark edge and one part in blue. Its colours follow the light and dark themes. A new entry
  that a person sees needs one: without it SolidCraft shows its plug, and a test fails. The group has a name and no icon, as SolidCraft has no place for one.
- **Words.** The tip of a ribbon button is the plugin's name and the button's label, as SolidCraft 0.72.1 shows it. The install screen shows each entry's `title` and `description`, and an agent reads the
  description. So a title is the label and what the button does, and a description says what to pick first, with the words for agents last.
- **No menu on a row.** SolidCraft gives a plugin's table a click and a double-click, and no right click.

### Tags in 3D

Each assigned device has its tag at its part in the 3D view: a note of SolidCraft's own (`tags.rs`). They are on unless the person turns them off with the button **Tags**. The cabinet's own parts have none.

- **Where.** At the middle of the front of the part's box. SolidCraft draws a note as a box of text with a line to its point. The box faces the screen and is never covered, not even by a part before it. Its text size cannot be set, so
  zoomed out the boxes of narrow devices side by side cover each other in part.
- **Kept right.** SolidCraft moves no note with a part. So each run that reads the list again, changes what is assigned or moves a part (`import`, `refresh`, `assign`, `unassign`, `auto-assign`, `location`, `auto-locate`, `make-box`, `show-inside-outside`, `goto` and the buttons over them) puts text and place right,
  also of a tag the person changed or deleted. It writes only what differs, in the run's own undo step. `put-on-rail` moves the tag of its own device alone.
- **Hidden with its part, and behind the shut door.** While the door is shown, the tags of all devices [located](#locations) inside are hidden, as they would show on the door. A door that is open, not flat across the front, hides none. A drag with the mouse runs nothing of the plugin, so a click on any row but a group's puts all the tags right too, in its own step. What a person hides or shows by hand, the next of the runs above follows.
- **On or off** is kept in the design: the id of each device's note, or that they are off. An undo takes the notes and that record back together. Off deletes the notes, and only the button, or `show-or-hide`, brings them back. A design in which
  nobody chose, also one assigned by an earlier version, gets them at the first of those runs, once a device has a part.
- **The person's own notes** are never touched: a tag is known by the id kept, not by its text, and SolidCraft gives no id twice.
- **A design takes 1000 notes.** What finds no room is said in the message, and the rest of the run stands.
- They are in neither the part views nor the panel drawing, which are drawn from bodies. An end-to-end test holds the file the same to the byte.

Parts may be hidden or sorted into browser folders: `export` takes them all the same.

An agent with SolidCraft's MCP server calls `plugin.inspect` on the package folder, then `plugin.run` with the
hash, `entry: "import-text"` and `params: {"exchange": <the JSON ECAD's panelexport returned>}`, and later
`entry: "export"`; `refresh` gives the lists. To assign it does as a person does: `goto` with the `device`, `select.set` with the component, then `assign` with no
parameters; `unassign`, `make-box` and `draw-as` follow a `goto` too. A panel from `import-text` keeps no place in the exchange
folder, so `export` refuses it: import it from the file to export it back.

## Tests

- Unit tests (the exchange reader, with a real ECAD export in `plugin/tests/fixtures/` so the fingerprint stays ECAD's, which face a device stands on, where things are located, the panels waiting, the two lists and their panels, assigning by hand and by name, boxes, going to a part, the tags in 3D, the part views and whether a shape changed, the panel drawing file against the example of its page, and the entries end to end against a stand-in
  host): `cargo test -p ecad-solidcraft-plugin`. What a package has to hold: `cargo test -p ecad-solidcraft-pack`.
- **There and back**, end to end, `cargo test -p ecad-solidcraft-e2e -- --ignored`: builds the package and drives ECAD's `ecad-mcp` (as an agent) and
  `solidcraft-cli mcp --headless`. A cabinet is drawn first; the panel is imported, assigned by hand and by name, and goes to ECAD and back as often as an engineer exports it, with moves,
  new devices and new tags on either side, and both programs closed and opened between. Another has devices, a rail, trunking, fitted plates and cut-outs on its walls, and goes there and back twice.
- **Tags in 3D**, end to end, in the same set: the drawing file is the same with and without them, each button makes one undo step when a tag changes and none otherwise, and a note of the person's own stays.
- **Rails**, end to end, in the same set: the rails are named and gone to; a device is put on one by its back, that is undone in one step, and a second of its part number follows by any face; it is dragged to
  the rail's end; one on the door's rail is exported at the same place with the door shut and open; and one goes on an upright rail.
- **Locations**, end to end, in the same set: a cabinet with its rails in two components, its trunking in two, a device through the door and one on a wall. Both of a kind are assigned in one press; all are located and one is set by hand;
  the inside and the outside are shown in turn; and ECAD's own reader takes the export, with each device on its face.
- **Export**, end to end, in the same set: a panel with a recess in two contactors, a button through the door and a cut-out is exported and read
  by ECAD's own reader, exported again with the same bytes, and exported with one contactor moved. A second assigns a device to a part drawn by hand and lying on its side, exports it, moves it and exports it again. Another exports 150 devices of 40 sizes with 48 holes each
  and holds the run to half of what SolidCraft allows.
- **The depth view**, end to end, in the same set: a contactor, a pushbutton through the door and a relay on its inside come back with outlines that have steps, and are drawn from the left and mirrored from the right
  as far apart as their sizes say. A change behind the door brings a new outline alone.
- All of these skip, saying why, when SolidCraft (`SOLIDCRAFT_CLI`) or a built `ecad-mcp` (`ECAD_MCP`, or
  `cargo build -p ecad-mcp`, debug or release) is missing, and **Locations** and two of **Export** without ECAD's reader (`ECAD_PANEL_DRAWING_READER`, or
  `cargo build -p ecad-electrical --example check_panel_drawing`). **A skipped run still shows as `ok`**: run
  it with `-- --ignored --nocapture` to see the `skipped:` line. They write only in
  `C:\dev\ecad-try\plugin-e2e` on Windows and `ecad-plugin-e2e` in the temporary folder on Linux (`ECAD_PLUGIN_E2E_DIR` for another place), the one folder they grant the plugin, with SolidCraft's settings in it too.

GitHub builds, checks and tests this folder and makes the package when a pull request changes it
(`.github/workflows/solidcraft-plugin.yml`). The end-to-end tests are not run there: they need SolidCraft.
