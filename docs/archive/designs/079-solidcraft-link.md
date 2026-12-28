Historical record (2026-12-03). Not current; see [design/panel-from-3d.md](../../design/panel-from-3d.md).

# Panel link to SolidCraft: design

Status: Approved 2026-12-03. The overseer approved FP-U1 and FP-U2 (section 12) and answered every question in
section 14 (see "Owner and overseer answers" at its end).
Brief: [release-0.2.5.md](../plans/release-0.2.5.md), item 9. Feature branch
`feature/0.2.5-solidlink`, from the panel layout lane at b6bc95c86.

**The user's goal:** I send an enclosure's devices, with their tags, part numbers and sizes, to SolidCraft, lay
the panel out in 3D there, and get its 2D drawing back onto an ECAD page, where each device in the drawing is
still the ECAD device, and where I can see when the drawing is out of date.

Sources this design follows: [panel-layout-design.md](078-panel-layout.md) (the enclosure, faces, footprints
and datasheet values, as built on this branch: `ecad-model/src/objects/panel.rs`), the agent fence
(`ecad-engine/src/agent/policy.rs`: no file parameters for agents, xrefs never offered), the title-block DXF
import (`ecad-engine/src/title_blocks/dxf.rs`: CADCraft's DXF reader with size caps), the `.ecad` file's
`assets` table ([file-format.md](../../reference/file-format.md)), and SolidCraft's own command descriptions, read
through its MCP server's `find_commands` (section 2.2). No SolidCraft code or source was read.

Scope: the first, file-based link. A live two-way link, SolidCraft moving ECAD's footprints, 3D wiring and a
chat between the apps are later steps (section 13). ECAD itself still draws no 3D (section 1.2).

---

## 1. What this is, in short

### 1.1 The round trip

1. **Export.** ECAD writes one enclosure as a **panel exchange file** (`+CP1.panel.json`): the enclosure, its
   plate and door, rails and trunking, and every device of its location with its stable id, tag, part, datasheet
   values and footprint placement, if it has one. Exporting records nothing.
2. **SolidCraft** (ECAD's plugin in `plugins/solidcraft/`, section 10) reads the file, places a box per device (or the
   maker's model, matched by part number), lets the person lay it out in 3D, builds drawing sheets, and writes per
   sheet a **DXF** (SolidCraft's own `drawing.export`, `format: dxf`) and a **drawing map** (`.map.json`): which
   device's outline lies where on that sheet.
3. **Place.** ECAD places the DXF on a page of its own as an **underlay**: linked to its file, with a copy kept
   in the project, drawn on a locked layer under ECAD's own content. The map makes each device in the drawing
   pickable as that device.
4. **Reload.** When the DXF or the map changes on disk, ECAD shows it, and **Reload** reads them again in one
   transaction. When the project changed since the export the drawing was built from, ECAD says which devices
   differ and offers **Export again**.

### 1.2 How this stays within "no 3D"

The roadmap leaves 3D out of scope, and this item keeps it so. ECAD stores no solid, mesh or 3D position, has no
3D view and computes nothing in 3D. It writes a list of what it already knows (sizes, parts, positions on a face
in millimetres) and shows 2D lines that another program drew. The 3D work is SolidCraft's. The roadmap line
stays and gains a clause: "3D panel layout is done in SolidCraft, through the panel exchange file."

### 1.3 What "connection" means in 0.2.5

Two files and two format versions, nothing running between the apps:

- ECAD → SolidCraft: the panel exchange file (`ecad.panel-exchange`, version 1).
- SolidCraft → ECAD: a DXF of one sheet and its drawing map (`ecad.panel-drawing`, version 1).
- The **fingerprint** ties them: the SHA-256 of the exchange file's canonical content, which the plugin copies
  into each map. ECAD compares it with the enclosure as it is now.

Neither program starts, calls or watches the other. A person moves between them; an agent with both MCP servers
can drive the whole trip with no file paths at all (section 9.3).

---

## 2. What exists

### 2.1 ECAD (this branch)

- `Enclosure { location, size: Size3, plate: Size2, door: Option<Size2>, part }`; `PanelItem { enclosure, face,
  kind }` with `Rail`, `Trunking`, `CutOut`, `Dimension`; `Face` (plate, door); `FacePt` in face millimetres from
  the face's bottom-left corner; `Role::Footprint` with `PanelPlacement { face, at, turn, rail }`.
- `Device.datasheet: Datasheet { size, mounting, cut_out, pitch }`; the device's `part_number`, `manufacturer`,
  `article_number`, `type_text`, location.
- Stable ids: `DeviceId::hex()` (32 hex digits) never changes for a device; its tag can.
- `ecad-electrical`'s `panel` queries: `enclosures`, `placed`, `unplaced`.
- DXF reading: CADCraft's `cadcraft_io::read_dxf`, used today by `titleblockimport` with a 16 MB cap, block
  nesting to depth 8 and 50,000 shapes, refusing in words.
- The `.ecad` file has an `assets` table (bytes keyed by SHA-256, with a media type); no product path writes
  one yet.
- Agents: `path`, `file` and the other file keys are refused in every mode; a command that reads may return
  its file as data (`printbook` returns the PDF as base64). The control channel and MCP share the allowlist.

### 2.2 SolidCraft (checked through its MCP server's command descriptions, 2026-12-03)

The owner's research holds where this design relies on it:

- `drawing.export {sheet, format: "dxf", path?}` writes one whole sheet as DXF, in millimetres, layers `VISIBLE`,
  `THIN`, `HIDDEN`, `DASHED`, `TEXT`, `FILL`; without `path` the reply holds the DXF text (at most 64 MiB). It
  carries no component identity: the drawing map has to.
- `drawing.view.inspect {view}` gives a view's sheet, direction, scale and place, so a plugin can project a
  component's box onto the sheet.
- `component.metadata.set {component, part_number?, properties?}` stores custom properties on a component; the
  plugin keeps the ECAD device id there.
- `component.insert_design {path, format?}` reads "a file an installed importer plugin reads"; `plugin.tools`
  lists command, exporter and importer entries; `plugin.run` runs a sandboxed WebAssembly component with an
  approval hash and per-plugin grants (command groups, folders). The plugin interface is experimental.
- `document.revision` gives the design's id and a revision that moves on every change.
- A parts list command is listed as planned, not built; balloons exist.

---

## 3. Words

These go into the glossary in the same commit as the code that uses them.

| Word | In code | Means |
| --- | --- | --- |
| **panel exchange file** | `PanelExchange` | One enclosure written for a 3D program: the enclosure, its faces and runs, and its devices with their ids, tags, parts, sizes and placements. |
| **drawing map** | `DrawingMap` | A file that comes with one sheet's DXF and says where each device's outline lies on that sheet. |
| **underlay** | `Underlay` | A 2D drawing from another program, shown on a page under ECAD's own content, linked to its file and kept in the project. |
| **fingerprint** | `Fingerprint` | The SHA-256 of a panel exchange file's canonical content; a drawing map names the one it was built from. |
| **out of date** | — | An underlay whose fingerprint is not the enclosure's as it is now. |

---

## 4. The panel exchange file (`ecad.panel-exchange`, version 1)

JSON, UTF-8, written in canonical form (keys sorted, no insignificant space beyond one newline at the end).
All lengths in millimetres as numbers, finite, within ±100,000 (`panel::MAX_MM`).

```json
{
  "format": "ecad.panel-exchange",
  "version": 1,
  "fingerprint": "9f2c…(64 hex)",
  "project": { "name": "Line 3 controls" },
  "enclosure": {
    "id": "enc 32-hex", "location": "+CP1", "description": "Control panel",
    "size": [600, 800, 250], "plate": [530, 730], "door": [600, 800],
    "part": { "part_number": "AE 1060.500", "manufacturer": "…", "article_number": null }
  },
  "frame": "x right, y up, z out of the plate towards the door; origin: the plate's bottom-left corner",
  "runs": [
    { "id": "pni 32-hex", "kind": "rail", "face": "plate", "from": [40, 600], "length": 450,
      "axis": "horizontal", "profile": "ts35x7.5", "part": { … } },
    { "id": "pni …", "kind": "trunking", "face": "plate", "from": [40, 660], "length": 450,
      "axis": "horizontal", "width": 60, "depth": 80, "style": "slotted", "part": { … } }
  ],
  "cut_outs": [ { "id": "pni …", "face": "door", "at": [300, 500], "shape": { "round": 22.5 } } ],
  "devices": [
    { "id": "cmp 32-hex", "tag": "-K01", "description": "Motor contactor",
      "part": { "part_number": "3RT2016-1BB41", "manufacturer": "…", "article_number": null },
      "type_text": "Contactor",
      "size": [45, 90, 75], "mounting": "rail", "cut_out": null, "pitch": null,
      "placement": { "face": "plate", "at": [62.5, 600], "turn": 0, "rail": "pni …" } },
    { "id": "cmp …", "tag": "-S01", "size": null, "mounting": "door", "cut_out": { "round": 22.5 },
      "placement": null }
  ]
}
```

- **Which devices:** every device whose location is the enclosure's location and whose mounting is not
  `elsewhere`, in tag order (untagged devices last, by id). `placement` is the footprint, or `null` for a device
  not in panel yet (the plugin sets those aside). `size: null` means no datasheet size: the plugin draws a
  placeholder and says so.
- **Ids** are the full 32-hex-digit ids with their prefix (`cmp`, `enc`, `pni`), never the short form. They are
  what comes back (section 5); tags are for people and may change.
- **Door positions** are as on ECAD's page: face millimetres from the door's bottom-left corner seen from outside.
  `frame` states the plate frame in words; the reference doc gives the door's mirror rule.
- **Words** are ECAD's model words (`ts35x7.5`, `slotted`, `rail`, `door`), the same as the typed commands take.
- **Fingerprint:** the SHA-256 of the canonical JSON with `fingerprint`, the project's name, the enclosure's
  description and each device's description and type text left out: it covers only what a drawing from 3D
  depends on. Exporting the same enclosure twice with nothing changed gives the same bytes.
- **Strict:** a reader refuses an unknown `format`, any other `version`, or an unknown field. Any change of shape
  is a new version. Pre-v1 there is no reading of older versions.
- **Size:** at most 10,000 devices and 10,000 runs and cut-outs (a larger enclosure is refused in words: no
  partial file).

The schema, with this example and the door rule, is a new reference doc `docs/reference/panel-exchange.md`; a
doc-sync test parses its examples with the model's reader. It is the contract the plugin repository builds to.

---

## 5. The drawing map (`ecad.panel-drawing`, version 1)

Written by the plugin next to each sheet's DXF (`<sheet>.dxf` and `<sheet>.map.json`):

```json
{
  "format": "ecad.panel-drawing",
  "version": 1,
  "built_from": "9f2c…(the exchange file's fingerprint)",
  "enclosure": "enc 32-hex",
  "sheet": { "name": "Panel +CP1", "size": [420, 297], "drawing_area": [[10, 10], [410, 240]] },
  "views": [
    { "name": "Front", "looks_at": "plate",
      "devices": [ { "id": "cmp 32-hex", "tag": "-K01", "outline": [[112, 140], [123, 140], [123, 162], [112, 162]] } ] },
    { "name": "Door", "looks_at": "door", "devices": [ … ] },
    { "name": "Section A-A", "looks_at": "other", "devices": [ … ] }
  ]
}
```

- Coordinates are sheet millimetres, the DXF's own, from the sheet's bottom-left corner.
- `outline` is a closed polygon (3 to 64 points) around the device as drawn in that view; a device may appear in
  several views. `drawing_area` is the sheet's space inside its border and outside its title block; ECAD can
  crop to it (6.3).
- `looks_at` is `plate`, `door` or `other`: what the view shows, for the right panel's words only.
- **Limits:** the file at most 4 MiB; at most 64 views, 10,000 device entries per view and 100,000 in all; text
  values at most 256 characters; every number finite and within ±10,000 mm. Anything else is refused in words
  (`The drawing map is not one ECAD can read: view 3 has a point outside the sheet.`), never a panic.
- A map is optional. Without one the underlay is lines only: no picks, and its status says `no device map`.

---

## 6. The underlay in ECAD

### 6.1 The record (format proposal FP-U1)

`Document.underlays: BTreeMap<UnderlayId, Underlay>`, made, changed and removed by `CreateUnderlay`,
`ModifyUnderlay` and `DeleteUnderlay` (the whole record before and after, as enclosures and panel items).

| Field | Type | Meaning |
| --- | --- | --- |
| `page` | `PageId` | The page it is drawn on. At most one underlay per page. |
| `enclosure` | `Option<EnclosureId>` | The enclosure the map names; `None` for a DXF with no map. |
| `source` | `Text<1024>` | The DXF's path as the person typed it, relative to the project's folder when it lies under it. Empty for an underlay placed from data (an agent's). |
| `map_source` | `Option<Text<1024>>` | The map's path, the same way. |
| `dxf` | `AssetHash` | The kept copy of the DXF bytes, in the `assets` table (FP-U2). |
| `map` | `Option<DrawingMap>` | The map as read, typed (section 5); small, so stored in the record. |
| `at` | `Pt` | Where the kept drawing area's bottom-left corner sits on the page, in paper mm. |
| `scale` | `f64` | Paper mm per sheet mm (1.0 = as drawn); from a fixed list 1, 0.8, 0.7071 (A3 on A4)… or fitted. |
| `crop` | `bool` | Draw only the map's `drawing_area` (leaves SolidCraft's border and title block out). |

Invariants: the page is a drawn page; `enclosure`, when set, exists; `map.enclosure` equals `enclosure`.
Deleting an enclosure leaves its underlays (they are drawings), with `enclosure: None` in the same transaction.

### 6.2 The kept copy (format proposal FP-U2)

The DXF bytes go into the file's `assets` table, keyed by their SHA-256, media type `image/vnd.dxf`; the record
names the hash. This is the first product path that writes an asset.

- The project never depends on the file: a missing DXF still draws, from the copy.
- Reload with unchanged bytes records nothing (`The drawing has not changed.`). Changed bytes add an asset and one
  `ModifyUnderlay`; undo goes back to the old hash, so history stays exact.
- Cost: each changed reload keeps one DXF (a typical panel sheet is a few hundred kB to a few MB). Assets are
  stored as they are; whether to compress them is question 3.
- Save and open: an asset written in the session goes into the file at save; a project whose record names a hash
  the file lacks opens read-only with Verify naming the underlay (the same rule as other damage at rest).

### 6.3 How it is drawn

Computed from the kept copy on a locked layer `ECAD-UNDERLAY` (CADCraft's Move and grips never touch it),
under the page's own content, at `at` and `scale`, cropped when `crop` is on. The DXF is read once per hash and
kept in a session cache; drawing the page does not reread it.

What is kept from the DXF: lines, polylines, arcs, circles, ellipses (as polylines), solids, texts and mtexts,
exploded through blocks to depth 8, as the title-block reader does; everything else is skipped and counted
(`412 shapes skipped: hatches`). Layers map to tokens:

| DXF layer | Token | Value | Prints |
| --- | --- | --- | --- |
| `VISIBLE` | `ecad.underlay.visible` | `sheet.ink`, medium | yes |
| `THIN`, `DASHED`, other | `ecad.underlay.thin` | `sheet.ink_2`, thin (`DASHED` keeps its linetype) | yes |
| `HIDDEN` | `ecad.underlay.hidden` | `sheet.ink_2`, thin, `HIDDEN` linetype | yes |
| `TEXT` | `ecad.underlay.text` | `sheet.ink`, the DXF's height × `scale` | yes |
| `FILL` | `ecad.underlay.fill` | `sheet.ink_2` solid | yes |
| (map outlines, hovered or selected) | `ecad.underlay.device` | overlay `sheet.selection` outline | no |

The tokens go into a new **Underlay** section of [tokens.md](../../reference/tokens.md). A quiet underlay is drawn in
ink only, like a printed sheet; nothing is coloured until the person hovers or selects.

### 6.4 Status

Each underlay has one status, shown on its page and in Checks. It is worked out when the page opens, after
Reload, and when Checks runs: a file stat, and a hash only when the size or time changed.

| Status | When | Shown as | Checks |
| --- | --- | --- | --- |
| `current` | file bytes = kept copy, map fingerprint = enclosure's now | pill `Current` (ok) | — |
| `changed` | the DXF or map on disk differs from what was read | `panel::status_pill` `Changed in SolidCraft` (info) | `underlay-changed` · **Reload** |
| `missing` | the DXF's file is not there | pill `File missing; showing the kept copy` (warning) | `underlay-missing` · Go to |
| `map missing` | the map's file is not there | pill `Map file missing; showing the kept map` (warning) | — |
| `out of date` | the map's `built_from` ≠ the enclosure's fingerprint now | pill `Out of date: 3 devices changed` (warning) | `underlay-out-of-date` · **Export again**, **Show changes** |
| `out of date` | the map's enclosure was deleted | pill `Out of date: its enclosure is gone` (warning) | `underlay-out-of-date` |
| `cannot be checked` | the enclosure is over the exchange's caps | pill `Cannot be checked: the enclosure is too large to export` | — |
| `unknown devices` | the map names ids the project lacks | pill `2 devices not in the project` | `underlay-unknown-device` (one row each, with the tag the map gives) |
| `no device map` | no map | pill `Lines only` (neutral) | — |
| `from data` | placed by an agent with no path | pill `Placed from data` (neutral) | — |

In this slice `underlay-changed` and `underlay-missing` are the page's status (pill and `underlayinfo`), not
Checks rows: Checks are built in Core, which does not read the disk.

**Show changes** lists, by tag, what differs between the export the map was built from and the enclosure now.
ECAD keeps no copy of old exports, and the map carries only device ids, tags and outlines, so the list names
**tags, additions and removals only** (`-K07: added`, `-K03: removed`, `-K01: tag (was -K1)`), and says
`something else changed (sizes, parts, places, rails, trunking or the enclosure)` when only the fingerprint
differs. A resized, re-parted or moved device is not named. A per-device digest in the exchange file and the
map, which would let it say `-K01: changed`, is a later item for the [0.2.8 format release](../plans/release-0.2.8.md).

### 6.5 Device picks

With a map, each device's tag, as the map gives it, is drawn horizontally in the middle of its outline in every
view (`ecad.underlay.text`; the map gives no turn, and a tag never shrinks below 1.5 mm),
so the DXF need not carry the tags; a DXF's own tag text on layer `ECAD-TAGS` is left out when there is a map. A device's outline on the underlay is that device under the cursor: right-click inside it gives its
wheel, whose **Go to ▸ Other view** goes to its footprint on the panel layout page, or its head symbol when it
has no footprint.

**Not in this slice** (moved to [release-0.2.6.md](../plans/release-0.2.6.md), the UI release): hovering inside an
outline ringing it in `ecad.underlay.device` with the tag beside the cursor (`-K01 · 3RT2016-1BB41`); a click
inside an outline selecting the device; and **Go to ▸ Drawing from 3D** from a symbol or footprint. Selecting a device elsewhere does not ring it on
the underlay page in 0.2.5 (no cross-probing yet).

The underlay's lines themselves select nothing and cannot be moved, edited or exploded; the whole underlay is
moved, scaled or cropped through its right panel section or `modifyunderlay`.

---

## 7. What the person sees

### 7.1 Export, from the panel layout page

The Page tab's enclosure section (nothing selected on a panel layout page) gains a group **3D layout**
(`ecad.panel.export3d`):

| Row | Component | Element |
| --- | --- | --- |
| File | `control::TextEntry`, default `<project folder>/<project name> +CP1.panel.json` | `ecad.panel.export3d.path` |
| | `prim::Button` **Export for 3D** | `ecad.panel.export3d.go` |
| Result | `prim::read_value` `Exported 38 devices (2 without a size, 5 not in panel yet) · 14:02` | `ecad.panel.export3d.result` |

The app has no file dialogs, so the path is typed (as Print Book's). Exporting records nothing. The echo:
`Wrote +CP1 for 3D: 38 devices, 4 rails, 6 trunking runs, C:/…/Line 3 +CP1.panel.json.` A device with no size
or not in panel yet is exported all the same; the result counts them. Refusals: `+CP1 has no enclosure; add its
panel layout page first.`; `Cannot write C:/…: <reason>.`

### 7.2 Place the drawing

Same group, below: **Drawing from 3D** with a `TextEntry` for the DXF's path (`ecad.underlay.path`, default the
export's folder) and **Place** (`ecad.underlay.place`). Place:

1. Reads the DXF (and `<same name>.map.json` beside it, when there is one) and checks both (section 8).
2. Adds a drawn page after the enclosure's panel layout page, of the page type `plain`, titled from the map's sheet
   name (`Panel +CP1 (3D)`), and the underlay on it: cropped to the drawing area when the map gives one, and
   fitted inside the page's frame and above its title block at the largest scale in the list that fits. A map
   without a drawing area cannot be cropped: its whole sheet, the 3D program's own frame included, sits inside
   ECAD's frame. One transaction
   (`AddPage` + `CreateUnderlay`): `Placed Panel +CP1 (3D) on page 302 (1:1.41, 36 devices).`
3. Opens the page.

Each action's message shows whole (wrapped) under the section of the page it belongs to: the export's on the
panel layout page, placing's on the new page, a reload's on the drawing's page (`ecad.panel.export3d.result`,
`ecad.underlay.result`). Refusals in the intent line or result, in words: `This file is not a DXF we can read: <reason>.`, `The DXF is
larger than 16 MB.`, `The drawing has more than 200,000 shapes.`, `The drawing map is for another enclosure
(+CP2).`

### 7.3 On the underlay page

Right panel, Page tab, section **Drawing from 3D** (`ecad.underlay`):

| Row | Component | Element |
| --- | --- | --- |
| Status | `panel::status_pill` (6.4), with **Reload** (`prim::Button`) when changed | `ecad.underlay.status`, `ecad.underlay.reload` |
| DXF | `TextEntry` path | `ecad.underlay.source` |
| Map | `TextEntry` path, hint `next to the DXF` | `ecad.underlay.map` |
| Built from | `prim::read_value` `export of 3 Dec, +CP1` (**Export again** when out of date: not in this slice) | `ecad.underlay.built_from` |
| Devices | `prim::read_value` `36 of 38 shown` (`control::link` **Show**, the Devices panel filtered to those in no view: not in this slice) | `ecad.underlay.devices` |
| Drawing scale | `prim::read_value` `1:5`: the map's view scale (the first plate view's, else the first view's) times the placement scale; only when the map gives one, and also the section's summary | `ecad.underlay.drawing_scale` |
| Scale | `control::Select` (1:1, fit, the list) | `ecad.underlay.scale` |
| Crop | `control::Toggle` **Crop to the drawing area** | `ecad.underlay.crop` |
| Skipped | `prim::read_value` `412 shapes skipped (hatches)`, only when any were | `ecad.underlay.skipped` |

Changing the path, scale or crop is one `ModifyUnderlay`. **Reload** rereads both files: unchanged bytes record
nothing; otherwise one transaction `Reload Panel +CP1 (3D)`. A reload whose map now names another enclosure is
refused. Deleting the page deletes its underlay in the same transaction (its asset stays in history).

Ctrl+K: `export 3d`, `place drawing from 3d`, `reload drawing`.

### 7.4 Empty and read-only states

- No enclosure on the page's location: the **3D layout** group is absent.
- A read-only project: Export runs (it records nothing); Place, Reload and the underlay rows are read values.
- A revision opened read-only draws its underlays from its own kept copies.

---

## 8. Hostile input

The DXF and both JSON files are untrusted. Rules:

- **No panic, no `unwrap`:** every failure is a refusal in words, through the crate's error type; nothing is
  recorded on a refusal.
- **Caps before work:** DXF at most 16 MB (as title blocks); at most 200,000 kept shapes, blocks exploded to depth
  8 (a cyclic or deeper block stops there and is counted as skipped); texts cut to 1,000 characters; coordinates
  finite and within ±10,000 sheet mm, others skipped and counted. JSON files capped before parsing (4 MiB map;
  the exchange file is only written by ECAD, but its reader for tests and the doc check has the same caps).
- **Strict JSON:** `deny_unknown_fields`, the exact `format` and `version`, bounded strings and arrays, and the
  model's checked number types; duplicate device ids in one view refused.
- **Paths:** a path is read as given and never followed for anything inside the file (no xrefs, images or fonts
  the DXF names are opened). The DXF's own xref and image entities are skipped.
- **Time:** reading the largest allowed DXF stays under 2 s on the bench machine; a test with a 16 MB file of
  short lines checks the cap path (marked slow if it passes 2 s).

---

## 9. Commands and automation

### 9.1 Session commands (`ecad-engine`, new `underlay/` folder; the exchange in `ecad-electrical`'s `panel`)

| Command | Parameters | Records | Agent |
| --- | --- | --- | --- |
| `panelexport` | `location` or `enclosure`; `path?` | nothing | read; without `path` the reply holds the exchange JSON (`{"exchange": {...}, "devices": 38, …}`) |
| `underlay` | `location` or `enclosure`; `path?` **or** `dxf` (text) and `map?` (JSON text); `map_path?`; `page?` (an existing empty drawn page); `scale?`; `crop?` | `AddPage` + `CreateUnderlay` | write; data form only |
| `reloadunderlay` | `underlay` or `page`; for data: `dxf`, `map?` | `ModifyUnderlay`, or nothing when unchanged | write; data form only |
| `modifyunderlay` | `underlay` or `page`; `source?`, `map_source?`, `at?`, `scale?`, `crop?` | `ModifyUnderlay` | write (`source`/`map_source` are file keys: refused for agents) |
| `deleteunderlay` | `underlay` or `page` | `DeleteUnderlay` | write |
| `underlayinfo` | `underlay` or `page` | nothing | read: status (6.4), the map's devices with their current tags, skipped counts, `changes` (Show changes) |

Each command's parameters text comes from its params struct (`commands::help_of`), as every command's does.
`panelexport` and `underlayinfo` join `READ_COMMANDS`. The path forms run for a person (desktop, control channel
with its token); the agent fence refuses `path`, `map_path`, `source` and `map_source` in every mode, unchanged.

### 9.2 Why agents pass data, not paths

The fence says agents read and write no other files. So an agent exports by taking the JSON from the reply, and
places or reloads by passing the DXF text and map JSON. An underlay placed from data has an empty `source` and
status `from data`; a person can give it a path later. Whether an agent may **reload from the path a person
already stored** (naming no file itself) is question 4; this design assumes not.

### 9.3 The whole trip by an agent

With both MCP servers attached, and the plugin installed in SolidCraft:

1. ECAD `execute panelexport {"location":"+CP1"}` → the exchange JSON.
2. SolidCraft `plugin.inspect` of the plugin's package, then `plugin.run {"entry": "import", "params":
   {"exchange": <exchange JSON>}}`; then the person or agent lays it out.
3. SolidCraft `plugin.run {"entry": "drawing", "params": {"files": false, "include_dxf": true}}` → the sheet's
   map (`map`) and DXF text (`dxf`).
4. ECAD `execute underlay {"location":"+CP1","dxf": "…","map": "…"}` → one transaction by `Author::Agent`.

Steps 2 and 3 are the plugin's (section 10); ECAD's side is steps 1 and 4.

---

## 10. The SolidCraft plugin (`plugins/solidcraft/`)

Built on 2026-12-05 by the owner's decision, in this repository, as its own Cargo workspace outside ECAD's (the
ECAD workspace never builds or depends on it); licence MIT OR Apache-2.0. A Rust command plugin for SolidCraft's
published plugin interface `craft:plugin@0.2.0` (world `command-plugin`, checked against SolidCraft 0.54.1),
built for `wasm32-unknown-unknown` and wrapped as a component by its own packer (`wit-component`). It is built to
`docs/reference/panel-exchange.md` and nothing else of ECAD: no ECAD crate is a dependency. How to build,
install and run it is the plugin's [README](../../../plugins/solidcraft/README.md).

- **A command entry, not an importer.** SolidCraft's importer world writes SolidCraft's own design file and runs
  no commands, so it could not set component properties through a supported interface. The `import` entry is a
  command entry instead: it takes the exchange as text (`exchange`, the agent form) or as a file in the one
  approved folder (`file`); File › Open does not offer `.panel.json`.
- **Import entry**: checks `format`, `version` and the fingerprint, and refuses in words an id that is not its
  prefix and 32 hex digits, a device on a rail the file does not hold, and a size or run length below zero (the
  map hands these ids back to ECAD, which would refuse them far from the cause); makes the enclosure (five walls from `size`),
  the plate and door as thin boxes, rails and trunking as boxes along their runs, and one component per device: a
  box of its `size` (or a flagged 50 mm placeholder) at its placement (plate: standing on its rail, if any; door:
  on the door's inside, at the reference doc's door rule), named by tag, with `part_number` and the properties
  `ecad.device = <id>`, `ecad.face`, `ecad.role`. Devices with `placement: null` stand in a row on the
  enclosure's floor line, 20 mm right of it and 20 mm apart.
  The export's fingerprint, enclosure id and device tags are kept in the design's plugin data. A design that
  already holds a panel is refused.
- **Drawing entry**: reads the components as they are now (after the person's moves), adds the drawing
  `Panel <location>` with the plate front view and the door view (seen from outside; door device bodies dashed
  behind it) at the largest ISO scale at which each whole view fits its share of the sheet (the box round
  everything in the view, so a run longer than the plate or a device moved past its edge shrinks the scale
  rather than running into the next view); reads each view's axes, extents and boundary with
  `drawing.view.inspect` and says so in the reply if a view still runs past its place; projects each device's box
  to a rectangle outline; writes `<name>.dxf` (`drawing.export`) and `<name>.map.json` with `built_from` = the
  export's fingerprint. A device with no tag has no `tag` in the map (never its id). The reply's `message` says
  how many devices it drew and names any placed device it could not draw. The section view the person picks is
  not made yet.
- **Budgets.** A run makes about three SolidCraft commands per device; the manifest asks for 4000 (a unit test
  keeps the manifest's `host_calls` and the code's count equal), above SolidCraft's default ceiling of 256,
  which the person raises once. So one import handles about 1,300 devices and refuses more before building
  anything. One sheet's DXF passes through a command reply, at most 1 MiB, so the sheet has no title block
  (ECAD's page has its own frame); the plugin's own reply is held to 1 MiB too and refused in words, before any
  file is written, when the map (and the DXF with `include_dxf`) would pass it.
- **Interface file.** `wit/plugin.wit` is SolidCraft's published file at v0.54.1, unmodified, with its copyright
  and licence notice beside it in `wit/NOTICE`. The only `unsafe` is the glue wit-bindgen generates from it,
  alone in `plugin/src/bindings.rs` (approved by the owner, 2026-12-05); the plugin's own code denies it and
  `cargo xtask layers` refuses it anywhere else in the repository.
- **Risks:** the plugin interface is experimental (0.x minors may break each other), so the plugin may need
  rework as SolidCraft changes; file access needs the person's folder grant. Neither affects ECAD's side, whose
  contract is the two formats.

## 11. Update maps and performance

- **Underlay page:** drawn from the session's cache of the read DXF, keyed by asset hash. Only underlay ops
  redraw it (`CreateUnderlay`, `ModifyUnderlay`, `DeleteUnderlay`) and the page's own frame changes; every
  other effect leaves it alone. A redraw of 200,000 shapes is likely over 5 ms, but it never runs on an edit
  elsewhere, so no finer map is kept.
- **Status:** a stat per underlay on page open and Checks; the fingerprint for one enclosure is one export in
  memory (a few hundred devices), well under 5 ms; the worker confirms on the medium tier.
- **Export:** one enclosure; target under 50 ms on the large tier.
- **Bench (end of the brief, large tier):** export, place and reload of a 5 MB DXF, and opening the underlay page.

---

## 12. For the overseer: format and op proposals

| # | Proposal | Ops | Raw view | Readable view | Loading when the file is missing or changed |
| --- | --- | --- | --- | --- | --- |
| FP-U1 | `Document.underlays: UnderlayId ("ulay") → Underlay { page, enclosure, source, map_source, dxf: AssetHash, map: Option<DrawingMap>, at, scale, crop }` | **new** `CreateUnderlay`, `ModifyUnderlay`, `DeleteUnderlay` (whole record before and after) | the record's canonical JSON, the map in full, `dxf` as its 64-hex hash | `Underlay on page 302 · +CP1 · C:/…/Panel +CP1.dxf · 1:1.41, cropped · map: 3 views, 36 devices · built from 9f2c…` | Opening never reads the DXF's file: the page draws from the kept copy. Missing or changed files are a status (6.4), not a load error. |
| FP-U2 | First product use of `assets`: the DXF bytes, media type `image/vnd.dxf` | none (an asset is named by a record) | the inspector lists the asset by hash, size and media type, and shows its first 4 kB as text | `DXF, 1.8 MB, used by the underlay on page 302` | A record naming a hash the file lacks: the project opens read-only, Verify names the underlay and page, the page draws a `?` box where it would be. |
| — | `UnderlayId` prefix `ulay`; `DrawingMap` as a typed model value (views, outlines, bounded) | — | — | — | — |

All additive; no compatibility code (pre-v1). The inspector and debugger Raw and Readable views show both, with a
test (the `.ecad` never-a-black-box rule).

---

## 13. Later steps (named, not designed)

1. **Positions back.** SolidCraft's layout moves ECAD's footprints: the map (or a third file) carries each
   device's face position, and ECAD offers one transaction "Take positions from 3D" with a list of moves.
2. **Live link** (dropped on 27 December 2026: files both ways are enough). Each app watches the other's control channel (SolidCraft's `document.revision`, ECAD's head):
   ECAD offers Reload as soon as the drawing is exported, SolidCraft offers to re-import when ECAD's export
   changes. Needs a decision on discovery and trust between two local control channels.
3. **Cross-probing.** Selecting a device in either app selects it in the other.
4. **3D wiring from routes** in SolidCraft, wire lengths back to ECAD's wire list.
5. **A chat**, where an agent works both apps in one conversation (section 9.3 is its first form).
6. **Maker models** matched by part number once ECAD's parts catalogue (0.4.0) carries a model reference.

---

## 14. Questions for the overseer (with recommendations)

**1. FP-U1, the underlay record and its three ops.** Background: the drawing has to stay on its page between
sessions and reload as one undoable step. Options: **A. its own collection and ops** (as enclosures and panel
items); B. a page field `underlay: Option<…>` changed by `ModifyPage` (cost: every page record grows a rarely
used field and page edits carry the map). Recommendation: **A**.

**2. FP-U2, keeping a copy of the DXF in `assets`.** Background: a link alone breaks the page when the file moves
or a colleague opens the project. Options: **A. link plus kept copy** (cost: one asset per changed reload);
B. link only, nothing drawn when missing (cost: a broken page, and history cannot show old drawings); C. convert
to stored primitives in the record (cost: tens of thousands of primitives in an op on every reload, far larger
than the asset). Recommendation: **A**.

**3. Compress assets?** Background: assets are stored as they are; DXF text compresses roughly tenfold.
Options: **A. store DXF assets Zstandard-compressed** with the flag byte the bodies use (cost: a small format
note for assets); B. as they are (cost: a few MB per reload). Recommendation: **A**, if the format allows it in
0.2.5; otherwise B and compress in the 0.2.8 format release.

**4. May an agent reload from a path a person stored?** Background: the fence says agents read no other files;
an agent reloading a stored path names no file but does read one. Options: **A. no: agents pass data** (as
designed); B. yes, `reloadunderlay {underlay}` with no data reads the stored `source` (cost: a first exception
to the fence, needing its own test). Recommendation: **A** for 0.2.5; B with the live link (13.2).

**5. Where the code lives.** Recommendation: the exchange and map types, writer, reader and fingerprint in
`ecad-electrical/src/panel/exchange.rs` (Core, no CADCraft); DXF reading shared by title blocks and underlays
moved to `ecad-engine/src/import/dxf.rs` with the caps as parameters; the underlay's draw, cache, status and
commands in `ecad-engine/src/underlay/`. `docs/design/layout.md` gains `import/` and `underlay/`.

**6. The underlay's page.** Options: **A. a drawn page of type `plain` of its own**, after the panel layout page,
one underlay per page; B. on the panel layout page itself (cost: two drawings of one face on top of each other,
and the computed page's layout fights the DXF's). Recommendation: **A**.

**7. Caps.** 16 MB DXF, 200,000 kept shapes, depth 8, 4 MiB map, 10,000 devices. Recommendation: accept; the
worker measures the 200,000-shape page on the large tier and lowers the cap if drawing it is slow.

**8. Product names in what the person sees.** Options: **A. the UI says "3D" (`Export for 3D`, `Drawing from
3D`), the pill says `Changed in SolidCraft` only where the map says it came from SolidCraft** (the map gains
`made_by: "SolidCraft 0.x"`), the user guide names SolidCraft; code and file formats never name it, so another 3D
program can follow the same two formats. B. SolidCraft named throughout. Recommendation: **A**.

**9. Release placement.** This item is not in [release-0.2.5.md](../plans/release-0.2.5.md). Recommendation: the owner
adds it as item 8, "First link with SolidCraft (panel exchange and underlay)", and the roadmap's out-of-scope
line gains the clause in 1.2. Needs the owner.

**10. The plugin repository.** Decided by the owner (2026-12-05): in this repository, `plugins/solidcraft/`,
as its own workspace outside ECAD's (section 10; `docs/design/decisions.md`). ECAD's own tests use hand-made DXF
and map fixtures, never SolidCraft output; only the plugin's end-to-end test drives SolidCraft.

### Owner and overseer answers (2026-12-03)

- **FP-U1 approved:** the `underlays` collection, `UnderlayId` (prefix `ulay`) and `CreateUnderlay`,
  `ModifyUnderlay`, `DeleteUnderlay`. It joins format version 5.
- **FP-U2 approved:** the kept DXF copy in `assets`, the first product writer of an asset.
- **1.** A. **2.** A.
- **3.** Compress (A) only if the `assets` table already has the bodies' compression flag; otherwise store as
  they are (B) in 0.2.5, with a note for the 0.2.8 format release. The worker checks which and records it in
  [file-format.md](../../reference/file-format.md).
- **4.** A: agents pass data; no reload from a stored path.
- **5.** Accepted as recommended. **6.** A. **7.** Accepted, with the large-tier measurement of a 200,000-shape page.
- **8.** A: the UI says "3D"; only the map's `made_by` names the product (so `Changed in SolidCraft` reads
  `Changed in <made_by>`, and `Changed in the 3D program` when the map has none).
- **9.** The owner asked for this in 0.2.5: it is item 9 of [release-0.2.5.md](../plans/release-0.2.5.md), "First link
  with SolidCraft: panel exchange file out, drawing underlay back", and the roadmap carries the clause of 1.2.
- **10.** The plugin repository is the owner's call later; this lane does not need it.
- **Testing:** no separate tester for slice 2. The worker gives the format change its round-trip,
  missing-asset and hostile-input tests (section 15).

---

## 15. Tests

All in `tests/all/` of the crate they test, in a `panel/` or `underlay/` feature folder.

- **Exchange (ecad-electrical):** a golden file for a small enclosure (3 devices: one placed on a rail, one on the
  door with a cut-out, one not in panel yet and with no size; one rail, one trunking run); same project twice →
  same bytes and fingerprint; a size change → another fingerprint; `elsewhere` devices left out; the doc's
  examples parse.
- **Map reader (ecad-electrical):** a hostile table: wrong format, version 2, unknown field, 65 views, a 65-point
  outline, a NaN, a point at 20,000 mm, a 5 MiB file, duplicate ids in a view, a 300-character tag; each refused
  in its words, none panics.
- **DXF reader (ecad-engine):** fixtures written by CADCraft's DXF writer in the test (lines on each of the six
  layers, a block nested 10 deep, a cyclic block, an xref and an image entity, a hatch): kept and skipped counts;
  a 17 MB input refused before reading; 200,001 shapes refused.
- **Underlay (ecad-engine):** place → one transaction with `AddPage` and `CreateUnderlay` and an asset; reload
  unchanged → nothing recorded; reload changed → one `ModifyUnderlay`, undo restores the old hash; DXF file
  deleted → status `missing`, still drawn; a device retagged after the export → `out of date` with `-K01: tag (was …)`;
  a map naming an unknown id → `underlay-unknown-device`; a point inside an outline is that device under the cursor; deleting
  the enclosure clears `enclosure`; save, reopen and draw from the kept copy with the DXF file gone.
- **File (ecad-file):** an underlay and its asset round-trip through save and open; a missing asset opens
  read-only with Verify naming it.
- **Views:** the inspector's Raw and Readable views show an underlay and its asset (test).
- **MCP contracts (`ecad-mcp/tests/all/panel_contracts.rs`):** `panelexport` with writes off returns the exchange
  and records nothing; `underlay` with `dxf` and `map` is refused with writes off in the gate's words and records
  nothing, and with writes on records one transaction by `Author::Agent(<client>)`; the same for
  `reloadunderlay`, `modifyunderlay`, `deleteunderlay`; `underlay {"path": …}` is refused in every mode;
  `underlayinfo` reads with writes off.

### Acceptance checks from outside

1. On `+CP1`'s panel layout page, **Export for 3D** writes the file; exporting again unchanged gives identical bytes.
2. **Place** with a fixture DXF and map adds page 302 with the drawing cropped and fitted; one undo removes page
   and underlay.
3. Right-click inside `-K01`'s outline: `-K01`'s wheel; **Go to ▸ Other view**: its footprint. (Hover ring and
   tag, and click to select, are not in this slice.)
4. Replace the fixture DXF on disk: the pill says changed; **Reload** redraws; reload again records nothing.
5. Delete the DXF file: the page still draws, the pill says missing; save, reopen: still drawn.
6. Change `-K01`'s tag: the pill says out of date; **Show changes** lists `-K01: tag (was …)`. Change its size:
   the pill says out of date, and the list says something else changed (sizes are not named; see 6.4).
7. A 17 MB DXF and a map with a NaN are refused in words; the project is unchanged.
8. The PDF of page 302 has the drawing in ink and no overlay.
9. Through MCP, the four steps of 9.3 that are ECAD's (1 and 4) record what the contracts say.

---

## 16. Docs, in the same commits as the code

- New user guide `docs/user/panel-3d.md` ("Panel layout in 3D"): export, the plugin step in SolidCraft (pointing to
  the plugin's own readme), place, reload, statuses, limits; one line in `docs/README.md`; a link from
  `panel-layout.md`.
- New reference `docs/reference/panel-exchange.md`: both formats, the door rule, caps, examples (doc-sync tested).
- Glossary words (section 3); the Underlay tokens section; [file-format.md](../../reference/file-format.md): the
  underlay record, and assets now in use; `docs/agents/commands.md` via the generated command help; the agent
  guide's line on data forms.
- `docs/design/decisions.md`: the underlay and kept-copy decision; `layout.md`: `import/`, `underlay/`; roadmap
  clause (1.2).

---

## 17. Slices for one worker, and the effort

Each lands as commits on `feature/0.2.5-solidlink`. Slices 2 and 3 wait for the overseer's yes on section 12.

| # | Slice | Days |
| --- | --- | --- |
| 1 | Exchange: types, writer, fingerprint, `panelexport` (path and data forms), golden and fingerprint tests, MCP contract, reference doc | 1 |
| 2 | Model: `Underlay`, `UnderlayId`, `DrawingMap` (typed, bounded), three ops and inverses, asset writing on save and reading on open, Raw and Readable views, file round-trip and missing-asset tests | 1.5 |
| 3 | DXF and map reading: shared `import/dxf.rs` (title blocks moved onto it), caps, hostile tables; the map reader | 1 |
| 4 | Underlay: draw on `ECAD-UNDERLAY`, the cache, crop and fit, status (6.4), Checks rows, picks and Go to; `underlay`, `reloadunderlay`, `modifyunderlay`, `deleteunderlay`, `underlayinfo`; MCP contracts | 2 |
| 5 | App: the 3D layout group, the underlay section, pills and buttons, Ctrl+K words | 1 |
| 6 | Docs not already landed with their slice; medium-tier checks while building, large-tier bench once at the end | 0.5 |

About **7 worker days** for ECAD's side. The plugin (section 10) is 3 to 5 days more, in `plugins/solidcraft/`. No
separate tester: the worker writes slice 2's round-trip, missing-asset and hostile-input tests.

## 18. Out of scope

3D in ECAD of any kind; positions, wiring or lengths coming back from SolidCraft; a live link, cross-probing and a
chat (section 13); importing DXFs that do not come with a map beyond lines-only; editing the underlay's lines;
DXF export of ECAD's own pages (release item 7, separate); the plugin's code.
