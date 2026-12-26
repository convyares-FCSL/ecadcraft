# ECAD panel plugin for SolidCraft

A SolidCraft plugin that builds an ECAD enclosure in 3D and draws it back for ECAD. It is the SolidCraft side of
the panel link: ECAD writes a **panel exchange file** (`+CP1.panel.json`, **Export for 3D** or `panelexport`);
this plugin lists the panels waiting and builds the one picked; after the person has laid it out in 3D, the plugin writes how it stands as a
**panel drawing file** (`+CP1.panel-drawing.json`), which nothing in ECAD takes yet. Until it does, the plugin also makes a sheet and
writes its DXF and its **drawing map** (`+CP1.dxf`, `+CP1.map.json`) beside the exchange file, which ECAD places as an underlay page
(**Place drawing** or `underlay`). All of it goes through one [exchange folder](../../docs/reference/panel-exchange.md#the-exchange-folder-and-its-list-ecadpanel-index-version-1)
for every project. The steps a person follows are in the user guide
[Panel layout in 3D](../../docs/user/panel-3d.md); the files are described in
[Panel exchange file](../../docs/reference/panel-exchange.md) and [Panel drawing file](../../docs/reference/panel-drawing.md).

- Its own Cargo workspace, outside ECAD's. It uses no ECAD crate: the two JSON formats are the whole contract.
- A SolidCraft **command plugin** for the plugin interface `craft:plugin@0.2.0` (world `panel-plugin`),
  checked against SolidCraft 0.54.1. The interface file `wit/plugin.wit` is SolidCraft's published
  `crates/craft-plugin/wit/plugin.wit` at tag `v0.54.1` (MIT OR Apache-2.0), copied unmodified as SolidCraft's
  plugin guide says to; its copyright and licence notice is `wit/NOTICE`. Nothing else of SolidCraft is copied. `wit/ecad-panel.wit` is this
  plugin's own: its world with the interface `folders`, by which it reads a file of more than 1 MiB in pieces.
- The only `unsafe` is the Component Model glue wit-bindgen generates from that file, alone in
  `plugin/src/bindings.rs`, which allows `unsafe_code` for itself; the workspace denies it, so the hand-written
  code (`guest.rs`, the host over SolidCraft's imports, included) cannot use it. ECAD's `cargo xtask layers`
  refuses `unsafe` or its allowance in any other Rust file of the repository.
- Licence: MIT OR Apache-2.0, as the repository.

## What it does

| Entry | Effect | What it does |
| --- | --- | --- |
| `refresh` | read | Lists the panels waiting, from the folder's `index.json`, in the plugin's panel, and returns them with the `file` each is imported by. The panel's **Refresh** button; SolidCraft also runs it when the workspace **ECAD** opens ([its budget](#run)). |
| `import-selected` | edit | The panel's **Import selected** button, and a double-click on a row: `import` with the picked row's file. |
| `import` | edit | Reads a panel exchange file from the approved folder: `file`, its path there, or with none the newest in `index.json`. Its `message` names the project and the panel. Checks `format`, `version` and the fingerprint, and refuses in words an id not shaped as ECAD writes it, an entry of another enclosure, a device on a rail the file does not hold, a size below zero, or anything on a face other than the plate and the door. Makes the enclosure's walls, the mounting plate and the door with ECAD's cut-outs as holes in them, one component for each rail and trunking run, and one per device: a box of its size at its placement, named by tag, with its part number and the property `ecad.device` = its ECAD id ([its properties](#what-each-component-carries)). A device with no size is a 50 mm placeholder (property `ecad.placeholder`); a device not in panel yet stands in a row on the enclosure's floor line, 20 mm right of it. It ends by fitting the view (`view.fit`, which does nothing without a window). One run is one undo step. |
| `devices` | read | Lists every device of the imported panel, in the panel **ECAD Devices** and in the reply: `id`, `tag`, `description`, `part_number`, `location`, `linked` and `parts` (the components that are it), and in `not_in_export` the components that carry a device this export does not hold. That panel's **Refresh** button. |
| `assign` | edit | Makes a component the part of a `device` (its tag or id): `component` (its name or id), or with none the one selected in 3D. Every other part that was the device loses the link ([linking by hand](#linking-a-device-by-hand)). One undo step. |
| `unassign` | edit | Takes the link off a `device`'s part. One undo step. |
| `goto` | edit | Selects a `device`'s part, closes a drawing that is open over the design and fits the view. It is an `edit` because SolidCraft lets no other entry select; it leaves no undo step. |
| `import-text` | edit | For agents and scripts, and in no menu: as `import`, from the file's content (`exchange`, as an object or as text). |
| `open-import`, `open-drawing` | read | The two buttons of the workspace **ECAD**, and in no menu: each opens the form of the entry it is named for ([why](#run)). They need SolidCraft's window. |
| `send` | edit | **Send to ECADCraft**: writes the panel drawing file ([below](#the-panel-drawing-file)). Returns `files`, `fingerprint`, `devices_placed`, `views`, `views_drawn_now` and `left_out`. |
| `send-with` | edit | As `send`, with `not_sure` (`draw` or `keep`: what to do with a part that may have changed) and `folder` (the exchange folder, to read a view of more than 1 MiB). Its form opens by itself when `send` has to ask; without a window that run ends instead, naming the parts and this entry. |
| `detailed`, `outline` | edit | How `send` draws a `device`, or the plate or the door (`component:<id>`). The buttons take every row picked. One undo step. |
| `drawing` | edit | Reads the components as they are now and brings the panel's drawing up to date, making it the first time, then writes that sheet as a DXF with its map beside the exchange file the panel was imported from, under the same name, and returns the map. The design keeps that place, so nobody gives it. A design without one (imported as text, for example) is refused with files, in words. `detail` is `outline` (the default) or `full`; `paper` counts only when the drawing is first made. For agents: `files: false` writes nothing and `include_dxf: true` returns the DXF as text. Its `message` says how many devices it drew and names every other device of the panel with the reason (`not_drawn` lists their names). |

A device's own cut-out is not made in 3D, as the hole would stay behind when the device is moved; `import` says how many it left out.

### The panel drawing file

`send` writes [`<panel>.panel-drawing.json`](../../docs/reference/panel-drawing.md) beside the exchange file.

- **How a view is made.** Between a checkpoint of the design and its restore, SolidCraft draws the part alone at 1:1 in a temporary drawing and
  writes it as an SVG; `inspect.silhouette` gives what the part covers, and the outline is that edge laid on the lines drawn. So the design, the
  person's drawings and the undo list are as before, also after a run that failed or was stopped. A plain box is its rectangle and is not
  drawn.
- **The file the views go through** is `part-view.svg` in the project's subfolder. A plugin cannot delete a file, so it is one name for all and
  is emptied at the end. After a run SolidCraft ended by itself it holds the last part until the next.
- **A view of more than 1 MiB** cannot be read by `files.read-file`, and a reply so long would end the run. The part becomes its outline, `too_heavy`.
  With the exchange folder given in `send-with`, which SolidCraft asks for at each run, it is read in pieces.
- **Kept views.** Each view is kept in the plugin's data in the design, with the faces and edges it was drawn from: kind, area, middle and
  radius of each face, length, middle and ends of each edge, from the part's own corner. While each has its own within 0.01 mm, the
  same bytes are sent. A body of about 2,300 faces or 3,000 edges cannot be read in one reply: with its volume, area and centre the same it is
  not sure, and the person is asked. All of it is in the design's own file; none of it counts as a change when nothing was drawn.
- **Small gaps.** SolidCraft leaves gaps of up to 2 mm where an edge lies exactly beside or behind another. One of up to 0.1 mm is closed. For a
  longer one the part is drawn twice more, from a thousandth to either side, and the gap is closed when a line runs along it there.
- **The door.** A body behind the door's face, or less than 1 mm in front of it, is left out; one that passes through is cut with a box inside the
  checkpoint. A door that stands open is turned shut for the drawing with what is on it, about the edge nearest to a front corner of the enclosure.
  One that is tilted or taken off is refused, asking to shut it.
- **Runs.** One the import made keeps its ECAD id. Any other body or component in `Rails and trunking` gets one worked out from the enclosure's id and its place
  in the design (the component's and placement's ids, or a loose body's name), so it is the same at each send and a copy's is another.
- **Cut-outs.** A hole of the cut-out's shape at its place is the cut-out. Without one there, the only other hole of that shape on the face
  is; with several, none. Every other hole is in the face's own view.
- **Turn.** An imported device's is counted from how its box was made. For a part linked by hand it is counted from how it stood when it was linked, which
  is taken for the turn ECAD has.
- **Limits.** 150 devices of 40 shapes, of 246 faces each, take about a sixth of the instructions and a fifth of the memory SolidCraft allows a run,
  and a real cabinet of 12 makers' models, 23,000 faces in all, a tenth of the instructions. SolidCraft ends a run past them, with nothing changed.

### The drawing

- **Views.** The plate from the front and the door as the operator sees it, each in its half of the sheet, at the largest ISO
  scale at which each whole view fits (A3 unless `paper` says otherwise). Each device is in the view of the face it stands on
  now ([below](#which-face-a-device-is-on)), whatever face it had at import.
- **Hidden lines are off** in every view the plugin makes, in the outline and in full detail. The person turns them on for a view in
  SolidCraft, and later runs keep that.
- **Kept.** The design's plugin data holds the ids of the drawing, its views and its notes, one set for each `detail`. A later run
  opens that drawing and changes only its own: what a view draws, when the parts on that face changed, and its own notes. A view keeps its style, tangent edges and what the person hid in it. The
  map is worked out from where each view stands then, at its scale and turn. A drawing that is gone is made again and the message
  says so; the plugin deletes neither drawings nor views. A kept view of a plate or door that has no body any more is refused, as it would
  be sent as it was: put the model back or delete the view.
- **Tags and titles** are notes tied to their view. In the outline's DXF they are text, on the layers `ECAD-TAGS` (hidden by
  ECAD, which draws the tags from the map) and `ECAD-TITLES` (shown). In full detail SolidCraft writes the file: the titles are in it as
  SolidCraft draws them, and the tags are put on the sheet after it, so they are not twice in ECAD.
- **The map** has `built_from` = the export's fingerprint; each view's `scale` (0.2 for 1:5); the box round each device's
  bodies as its outline; each device's cabinet and own location, on every entry; and `devices` = each device's place, size and part as exported and as they are in 3D now, so ECAD can
  name one changed on either side. `drawing_area` is the views and their titles with 2 mm round them, or all of the space inside
  the sheet's border once anything on the sheet is not the plugin's.
- **Two files, together.** SolidCraft puts each file a plugin writes in place whole, by renaming, once the run has succeeded, but one
  after the other; what its own export writes is there at once. So no order makes the two one step, and the map, written last, names its
  DXF by length and SHA-256: ECAD refuses a pair that does not agree. A plugin may read back at most 1 MiB, so for a larger DXF in full
  detail the map gives the length only, and ECAD also wants the map to be no older than the DXF. The DXF is always the first of the two to be replaced: one that cannot be replaced leaves the earlier pair. Two
  cases leave the new DXF beside the old map, and in both the run fails: a map that cannot be replaced after its DXF was; and, in
  full detail, a run stopped after the export, by Cancel or a limit, while it puts the tags on the sheet. Draw again to have a pair.

### The outline

One box per part, in a component `ECAD outline`, which SolidCraft's own views draw: the face, each rail and trunking body that does
not lie within another, and each device round everything in it, one in front of the other so that no line crosses a device. A
simplified picture of the models is not something SolidCraft offers, and lines drawn on the sheet would neither follow a view the
person moves nor appear in a detail view of it.

- The component is suppressed in every row of the design's configuration table but its own, `ECAD outline`, which the views draw.
  Hiding it or leaving it out of the bill of materials is not enough: a volume, an interference check, a STEP export and a new view would
  still have it.
- A view can be given a component only while it is not suppressed, so a run that makes or repoints a view switches it on and off
  again by activating the design's own row. A design with changes that row does not hold is refused, as that would undo them; so is one
  where the person switched the component on by hand. A run that
  fails or is stopped is undone by SolidCraft as a whole.
- A row holds the parameters and suppressions the table has a column for, as they were when it was made; where parts stand is the same in
  all rows. So with the row `ECAD outline` left active, the panel may be drawn with a part switched off or sized as it no longer is. When
  another row differs from it the message says so, in either detail: activate your own row and draw again.
- Each part, and each placement of a rail placed more than once, keeps its box, known by its feature, so a dimension on it survives a move or a new size. Only the boxes of parts that
  changed are touched; one the person deleted is made again, and one they reshaped is put right when its part next changes.
- The component carries a role of its own, so it is never read as a part of the panel. It may be deleted: the next outline makes it
  again.

### In 3D

World X is the plate's x and world Z its y, from the plate's bottom-left corner; devices stand out from the plate
towards the door, at negative world Y, so SolidCraft's front view shows the plate as ECAD's panel layout page
does. A door device's body is on the door's inside. In full detail
only what comes through the door is drawn of it, with its tag, unless the view's hidden lines are on.

### What each component carries

ECAD makes the locations; the plugin keeps them on the components and writes them to the map, so nobody types one here.

| Property | On | Holds |
| --- | --- | --- |
| `ecad.role` | every component of the panel | What it is: `enclosure`, `plate`, `door`, `plate runs`, `door runs` (what holds the runs of a face), `plate run`, `door run`, `device` |
| `ecad.enclosure` | every component of the panel | The ECAD id of the cabinet it is of (`enc-…`) |
| `ecad.device` | a device | Its ECAD id (`cmp-…`) |
| `ecad.location`, `ecad.location_id` | a device | Its own location: the full designation (`+CP1+DOOR`) and its ECAD id (`loc-…`) |
| `ecad.face` | a device | Where the import put it: `plate`, `door` or `not in panel` |
| `ecad.placeholder` | a device with no size | Why it is a 50 mm cube. While it is one and holds no model, `send` gives its place and no size |
| `ecad.turn` | a device | The turn its box was made at, or, linked by hand, the one ECAD had it at then |
| `ecad.box` | a device or a run the import made | The feature that makes its box, and the sides it was given, by which a box nobody changed is known |
| `ecad.base` | a device linked by hand | How it stood when it was linked, from which its turn is counted |
| `ecad.run`, `ecad.run_of` | a rail or trunking run | Its ECAD id (`pni-…`), and the component it was made for, so a copy is known by being another |
| `ecad.run_type` | a rail or trunking run | The rail's profile or the trunking's style |
| `ecad.drawn` | a device, the plate, the door | `detailed` or `outline`, as the person chose; without it a device is detailed and a face an outline |

- Every device in the map, in a view and in `devices`, has its cabinet and location as the export gave them. Editing the properties
  of a device of the export changes nothing in the map: rename the location in ECAD and export again.
- A device the export does not hold, copied in from another design, belongs where its component says. One with no cabinet and
  location on it, or with another cabinet's, is not drawn, and is named with that reason.
- A location is not read for its parts: a cabinet may be at `+CP1` or at `+CP1+A`, and cabinets are never taken to belong together
  because their names start alike.
- A design imported from an older export has none of this: its drawing is refused, asking for a new export and a new design.

### Importing again

In the design that holds the panel already, the three imports bring it up to date with the newer export, as one undo step (`again.rs`):

- **What stands in 3D stays where it stands.** Only a box still in the row beside the enclosure, exactly where the import put it, goes to the
  place ECAD has given its device since.
- New devices, runs, cut-outs and a new door are made as in a first import, measured from the plate and the door as they stand now.
- A device's new tag becomes the name of its component, unless you gave that a name of your own. Its location follows. So does its part number,
  unless the component has another one than was exported before.
- Rails and trunking are called what ECAD calls them (`Rail 2`), in a first import too. A run whose number in ECAD is another now takes it,
  unless you gave it a name of your own.
- A box you gave no size and put no model beside takes ECAD's new size about its own middle, with its back where it is. A run does so from its beginning.
- What you deleted in 3D is not made again. What ECAD no longer has is not deleted. Both are named, as are the places, sizes and cut-outs
  in which the two differ, and an enclosure, plate or door of another size, which stays.
- An export of another panel is refused.

### Linking a device by hand

The properties above are the only record of which component is which device: nothing is kept beside them, so an undo, a deleted
part and a pasted copy need no repair, and the import, a person and an agent all link the same way.

- `assign` writes `ecad.role`, `ecad.enclosure`, `ecad.device`, `ecad.location` and `ecad.location_id` from what the import kept of the export, and
  takes them, with `ecad.face` and `ecad.placeholder`, off every other component that was the device. `unassign` takes them all off. Neither changes
  a shape, a name or a part number.
- What is selected stands for a component: a body, face or edge for the device's part it lies in, else for its own component; anything in a linked
  design for that design's component here, as SolidCraft lets nothing inside it change. A body in no component cannot carry
  a property and is refused, and so are the cabinet's own components and a component placed more than once.
- A device is `linked` when one component, placed once, is it. One on more is counted as not linked and named, as `drawing` does not draw it.
- `drawing` gives a device's size in 3D the way round that is nearer the exported size, so a part assigned lying on its side is not
  taken for another size.

### Which bodies are a device

- Every body in the component that carries the device's `ecad.device`, and in the components nested in it at any depth,
  placed any number of times. So a maker's model inserted into `-G1` is `-G1`. A nested component that has its own
  `ecad.role` is not part of the one it lies in. The plate, the door, the rails and trunking count the same way.
- The import's box is a stand-in. While the device holds any other body, the box is left out of its outline and of the
  full-detail view, and the message says so. The box is known by its name and by still being a plain box, of any size. A box with
  a model joined to it is the model.
- A small part added beside the box (a label, a handle) therefore replaces it too: join it to the box to keep both.

### Which face a device is on

`drawing` measures from the `Mounting plate` and `Door` components as they are now, so the walls can be replaced or
deleted, and a maker's plate or door put in those components counts wherever it stands. Each face is the box round its large
bodies (at least half the size of the largest), so screws, hinges and a lock do not move it.

1. The middle of the device's box, seen from the front, must lie within the face.
2. The device is **at** the face when its box overlaps it, or is at most **20 mm** clear of it: the deepest rail (15 mm)
   and a little play. A push button through the door overlaps it. A device wholly behind the plate's front is not at the
   plate.
3. At one face only: it is on that face. At both: it is drawn in both views, and the message names it.
4. At neither, but at most **60 mm** off the plate and at least twice as far from the door (a rail on brackets): it is on the
   plate.
5. Anything else is not drawn, but named with the distances, or as outside the panel.

It is also named when it is no longer in 3D, has no body, or is there more than once.

Limits of the rule:

- It uses boxes, so in a shallow enclosure a device that comes within 20 mm of both faces, or a switch on the plate with its
  handle through the door, is drawn in both views. There is no way to tell the plugin the face by hand.
- A door left open is not a face to measure from: close it before drawing. A device at the plate is still drawn.
- A maker's plate or door left outside those two components is not found. With neither of them in 3D the drawing is refused.
- A device on a side wall is drawn only if it also meets the rule for the plate or the door.
- Only the middle has to be in front of the face, so a device hanging past the plate's edge is drawn.

## Build

Needs Rust's `wasm32-unknown-unknown` target (`rustup target add wasm32-unknown-unknown`; no WASI: SolidCraft
links none). From this folder:

```sh
cargo build --release --target wasm32-unknown-unknown -p ecad-solidcraft-plugin
cargo run -p ecad-solidcraft-pack -- <target-dir>/wasm32-unknown-unknown/release/ecad_solidcraft_plugin.wasm <out-dir>
```

`ecad-solidcraft-pack` wraps the module as a WebAssembly component (the `wit-component` crate, so no separate
tool is installed) and writes the package folder `<out-dir>/ecad-panel/` (`plugin.json`, `ecad-panel.wasm`) and
`<out-dir>/ecad-panel.zip`. Check it:

```sh
solidcraft-cli plugin check <out-dir>/ecad-panel
```

## Install and approve

Install the `.zip` in SolidCraft (**Preferences › Plugins › Install plugin…**, or `plugin.install`). The install
screen asks for:

- **The folder `panel`**, read and write: where the plugin reads `index.json` and `*.panel.json` and writes the drawings. Approve the
  folder ECAD shows in **Panels ▸ 3D** (`ECADCraft/3D link` in the home folder), once for all projects. If that folder is deleted, every
  entry fails with "permission denied" until ECAD makes it again in the same place.
- **The `file` commands**, for `send` and for full detail, where SolidCraft writes the views and that DXF itself with `drawing.export` into the approved
  folder, and to name that folder when a file is not in it (`file.locks`, whose reply gives the folder's path). Without them the outline works from an agent or headless; SolidCraft's window keeps **Run** off until all that the plugin
  asks for is approved.

No SolidCraft setting has to be changed. SolidCraft allows a plugin 256 commands a run (**Max plugin host calls** in **Preferences ›
Plugins**) and refuses one that asks for more. A run makes about three commands per device, so each entry is a *long job*, which
SolidCraft gives over a million commands and ten minutes whatever that setting is, and the plugin asks for no more than 256. A job shows its
progress and a Cancel at the bottom right of the view, has no **Preview** box, and is one undo step.

The plugin has no network access and touches no file outside the approved folder. A file refused because the
folder was not approved is reported with the approval it needs.

**A file that is not there.** SolidCraft gives a plugin no list of the files in its folder, so the plugin goes by ECAD's `index.json`. With no panel
waiting, or a file that is not there, `import` is refused with the name asked for, the full path of the folder looked in (the one approved at the
last install) and what to do. Without the `file` commands SolidCraft refuses to give the path and ends the run in its own words, that
`file.locks` is not granted; the name asked for is in the line it adds below.

**Limits of one run.** The plugin itself makes at most 4000 commands a run: `import` handles a panel of up to about 1,300 devices and
refuses a larger one before building anything. Two limits of SolidCraft end `drawing` before that: the outline comes back as text of at most 1 MiB, which over 600 plain devices fit in, and a
view in full detail takes at most 1000 parts.

A plugin's reply is at most 1 MiB. Full detail written to a file does not pass through a reply, so it can be of any size (ECAD
reads up to 16 MB, and the message warns of more). A reply that would pass the limit, with `include_dxf: true` or a very large map,
is refused in words before any file is written: use the files, or the outline. When the panel has too many tags for what is left of
the run's commands, SolidCraft's own sheet shows none and the message says so; ECAD shows them all from the map.

## Run

In a new design: open the workspace **ECAD**, pick a panel in the list, **Import selected**, lay the panel out, then **Send the
drawing to ECAD** (or **Send to ECADCraft**, for **Update from 3D**). **Import a panel from ECAD** does without the list. Both are in the Plugins menu, in the Model tab's Plugins group (**Import panel** and **Send drawing**) and in the workspace
**ECAD**, beside Design and Render in the workspace switcher. A plugin cannot add a tab of its own to Design. The workspace holds the two
commands, SolidCraft's browser, the panel **ECAD Panel** with the list of panels waiting and the last result, and along the bottom the panel **ECAD Devices**. The manifest declares
them, and the plugin returns the same declaration, as SolidCraft compares the two; it is written out in `panels.rs`, as reading it from the manifest on every run
would take most of the budget of the run on opening the workspace.

- **The list.** SolidCraft's tables have no buttons in their rows, so a row is picked and imported with the button above the table, or
  double-clicked. SolidCraft gives the run on opening the workspace one second and 1,000,000 fuel, so
  it reads a list of up to 4.5 KiB, about 14 panels; a longer one waits for **Refresh**. Every import and drawing fills the list again.
- **The devices.** An import, a click on a row, **Assign**, **Unassign** and **Refresh** each read the design and fill the table. SolidCraft could also run the
  plugin when the workspace opens and after each change, an undo included, but with 1,000,000 fuel, and reading a cabinet of 48 components takes
  more than twice that. So the table does not follow an undo or a design just opened by itself: the panel says to press **Refresh**. An import
  of more than 800 components leaves its table to **Refresh** as well, to stay within the commands of one run.
- **A click on a row** goes to the device's part, except while a component that could be assigned is selected: then it stays
  selected, as the row is being picked for **Assign**. A double-click always goes.
- **Button names.** SolidCraft writes a button in a plugin's own workspace with its entry's title, which is also the heading of the entry's form, and cuts
  a long one off. So the workspace's buttons are entries of their own, titled **Import panel** and **Send drawing**, that open the forms with their full
  titles. SolidCraft labels the run button of a form opened this way **Apply**, and **Run** when it is opened from a menu or the Model tab.
- **What a run did** is its `message`. SolidCraft's finish message shows only what a plugin logs as a warning, so the message is logged as one: it is not a
  fault. It is also in the panel under **Last result**, in short rows as SolidCraft does not wrap them there, until the design is closed. A run that failed
  shows its reason in a banner in that panel, which is SolidCraft's own.
- **Properties.** SolidCraft's Properties card of a component shows its mass, size and counts, and nothing a plugin can set. The part number the import
  sets is in SolidCraft's Bill of Materials.

Parts may be hidden or sorted into browser folders: `drawing` draws them all the same.

An agent with SolidCraft's MCP server calls `plugin.inspect` on the package folder, then `plugin.run` with the
hash, `entry: "import-text"` and `params: {"exchange": <the JSON ECAD's panelexport returned>}`, and later
`entry: "drawing"` with `params: {"files": false, "include_dxf": true}`; `devices`, `assign` and `unassign` take a device by its tag or id. It passes the reply's `dxf` and `map` to
ECAD's `underlay`.

Without the SolidCraft window, `ecad-solidcraft-draw <folder> <exchange file> <plugin .zip>` (in the
`e2e` crate) runs the SolidCraft step headless: it installs the plugin into `<folder>/plugins` with only
`<folder>` granted (it copies the `.zip` there first, as SolidCraft reads only inside the folders it is allowed),
imports the file (a path in the folder), writes the DXF and map beside it and prints the import's and the drawing's messages. It leaves the
person's own SolidCraft, its plugins and approvals alone. It waits at most 120 s for each SolidCraft reply and
then stops, naming the step and SolidCraft's log (`solidcraft.log` in the folder).

## Tests

- Unit tests (the exchange reader, with a real ECAD export in `plugin/tests/fixtures/` so the fingerprint stays ECAD's, the 3D layout, which face a device stands on, the projection, the map, the tags and view titles added to the DXF, the kept drawing and the outline's component, the list of panels waiting, the table of devices and linking by hand, the part views and whether a shape changed, the panel drawing file against the example of its page, and the entries end to end against a stand-in
  host): `cargo test -p ecad-solidcraft-plugin`.
- The round trip, end to end, `cargo test -p ecad-solidcraft-e2e -- --ignored`: builds the package, drives
  ECAD's `ecad-mcp` (as an agent) and `solidcraft-cli mcp --headless`, exports a small panel, imports and draws
  it with the plugin, places the drawing in ECAD and checks it by relations (outlines inside the plate view,
  order and spacing at one scale, the DXF's plate edges where the map puts them, a door device placed off the
  door's centre inside the door's edges on the side and at the distance it was placed, every placed device's tag as
  DXF text inside its outline, each view's title as DXF text under it, a drawing area holding every outline inside the sheet's border, every placed device on the
  underlay page, the status `from data` (the best a drawing placed from data reaches: nothing out of date or
  unknown) and then `out of date` after a change). It is in the slow set (about a minute with the build, a few
  seconds after). A second test there assigns a device to a part drawn by hand and lying on its side, sends the drawing, moves the part, sends it again and has
  ECAD name the change.
- **Send to ECADCraft**, end to end, in the same set: a panel with a recess in two contactors, a button through the door and a cut-out is sent and read
  by ECAD's own reader, sent again with the same bytes, and sent with one contactor moved. Another sends 150 devices of 40 sizes with 48 holes each
  and holds the run to half of what SolidCraft allows.
- All of these skip, saying why, when SolidCraft (`SOLIDCRAFT_CLI`) or a built `ecad-mcp` (`ECAD_MCP`, or
  `cargo build -p ecad-mcp`, debug or release) is missing, and the last two without ECAD's reader (`ECAD_PANEL_DRAWING_READER`, or
  `cargo build -p ecad-electrical --example check_panel_drawing`). **A skipped run still shows as `ok`**: run
  it with `-- --ignored --nocapture` to see the `skipped:` line. They write only in
  `C:\dev\ecad-try\plugin-e2e` (`ECAD_PLUGIN_E2E_DIR` elsewhere), the one folder they grant the plugin.

ECAD's CI does not build this folder.
