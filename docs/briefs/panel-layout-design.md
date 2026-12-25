# Panel layout page: design

Status: Approved 2026-12-01. The owner accepted every recommendation in section 14, with question 4 changed
as below; the overseer approved FP1–FP5 (section 12).
Brief: [release-0.2.5.md](release-0.2.5.md), item 4. Feature branch `feature/0.2.5-panel`.

**The user's goal:** I draw the enclosure's mounting plate and door at scale, place every device of that
location on it at its real size from a list of what is still to place, and see at a glance whether rails are
full, trunking is too full or anything is off the plate.

Sources this design follows: the UI rev 4 build spec ("Draw: panel layout page", board 1.15, the panel tool
strip), the roadmap review (3.1: the footprint is another representation of the same device, I14), design 052
(a location is stored and only proposed), design 054 (page types; Panel layout is the built-in type `panel`,
scale 1:4, zones off, disabled in + Page until now), [ui.md](../design/ui.md),
[ui-components.md](../developer/ui-components.md), [object-model.md](../design/object-model.md) and
[decisions.md](../design/decisions.md) sections 9, 13, 15, 18 and 19.

Scope: no wire routing, no 3D, no side walls or roof, no parts catalogue (sizes are typed until 0.4.0).

---

## 1. Words

These go into the glossary in the same commit as the code that uses them.

| Word | In code | Means |
| --- | --- | --- |
| **enclosure** | `Enclosure` | The cabinet or box at one location (`+CP1`): its outer size, its mounting plate and its door. One enclosure per location entry. Power reads it. |
| **mounting plate** (plate) | `Face::Plate` | The plate inside the enclosure that rails, trunking and devices are fixed to. Drawn seen from the front. |
| **door** | `Face::Door` | The enclosure's door, drawn seen from outside (as the operator sees it): pilot lights, push buttons, meters, the handle. |
| **face** | `Face` | The plate or the door. Every position on a panel layout page is in millimetres on one face, from its bottom-left corner. |
| **footprint** | `Role::Footprint` | A device's outline on a panel layout page, at its real size: another representation of the same device, never a second device. |
| **panel item** | `PanelItem` | Something drawn on a face that is not a device: a rail, a trunking run, a cut-out or a dimension. |
| **rail** | `PanelItemKind::Rail` | A DIN rail run (TS35 × 7.5, TS35 × 15, TS15). Devices that mount on a rail sit on it. |
| **trunking** | `PanelItemKind::Trunking` | A wiring duct run with a width, a depth and a type (slotted, closed, tray). |
| **fill** | — | How much of a trunking run's cross-section the wires through it take, as a percentage, against its limit. |
| **cut-out** | `PanelItemKind::CutOut`, `Datasheet::cut_out` | A hole in the plate or door: drawn by hand (fan, gland plate, handle) or from a door device's datasheet (a 22.5 mm push-button hole). |
| **datasheet values** | `Datasheet` | The typed values from a device's datasheet that the drawing needs: size, how it mounts, its door cut-out (and, from Power, its dissipation). Typed on the device until the parts catalogue. |
| **not in panel yet** | — | A device of this location with no footprint, still to place. |

---

## 2. What the code has today

- `PageKind` is `Schematic`, `Generated(GenKind)` or `TerminalStrip`; a Panel layout page is today a
  schematic-kind page whose page type is `panel` (`ecad-model/src/document/page.rs`). The built-in type exists
  (`sheet.rs`: `BUILTIN_PAGE_TYPES`, `ZONELESS_TYPES`), and + Page shows it disabled.
- A device has `part_number`, `manufacturer`, `article_number`, `type_text` and its location as
  `Place<LocationId>` (`Unset`, `Manual`, `Proposed`). Part lines are still `part.<n>.*` properties (047). No size
  is stored anywhere.
- Representations: `Subject`, `page`, `Form::{Drawn, Symbol}`, `Role` (`Part(PartRole)`, `Route`, `LocationBox`…),
  items, connection points. Ops `LinkRepresentation`, `ModifyRepresentation`, `UnlinkRepresentation` exist.
- Loose parts (`LoosePart`, in pieces or metres) put trunking and DIN rail on the BOM by hand today.
- A location box carries `panel_temperature`, which wire ratings read.
- Generated pages draw computed content on the locked layer `ECAD-GENERATED`; picks map a CADCraft handle back to
  the object (`ecad-engine/src/pointer/pick.rs`).
- There is no page scale: every page is 1:1 paper millimetres.

---

## 3. The page

### 3.1 Page kind and scale (format proposal FP2)

A Panel layout page is `PageKind::PanelLayout { enclosure: EnclosureId, scale: Scale }`. What the page shows is
data on the page, never inferred from its type or its contents. Its page type resolves to `panel` by rule 2 of
054 (from the kind), so the type's sheet, frame, title block and zones-off apply as today.

- **Scale** is `1:n` with `n` from a fixed list: 1, 2, 2.5, 4, 5, 10, 20. New pages take the page type's scale
  (built-in `panel`: 1:4, a new page type field `scale`, shown in Settings ▸ Pages and sheets). Changing it is
  one `ModifyPage`; nothing stored moves, because every position on the page is in face millimetres.
- **One page per enclosure** (owner question 2). `newpage {type: "panel", enclosure}` refuses a second one:
  `+CP1 already has its panel layout on page 301.`
- **Layout on the sheet.** The drawing area of the frame holds the plate at the left and the door at the right,
  20 mm of paper apart, both at the page's scale, centred vertically, the door's hinge side drawn next to the
  plate. Each face has a caption under it in the page's text style: `Mounting plate 760 × 560` and
  `Door (outside) 800 × 600`. When a face is absent (an enclosure with no door), the plate is centred.
- **Too big for the sheet:** nothing is refused. The faces draw past the frame and Checks lists
  `panel-too-big` with the fix `Use 1:5` (the largest scale in the list that fits).
- References: a footprint has no reference text and is in no device's reference group in 0.2.5 (its zone is
  not shown anywhere). Go-to between schematic and footprint is the wheel's **Go to ▸ Other view** (3.6 below).

### 3.2 The enclosure (format proposal FP1)

`Document.enclosures: BTreeMap<EnclosureId, Enclosure>`, made, changed and removed by `CreateEnclosure`,
`ModifyEnclosure` and `DeleteEnclosure` (the whole record before and after, as loose parts and aids).

| Field | Type | Meaning |
| --- | --- | --- |
| `location` | `LocationId` | The location entry it is. At most one enclosure per entry (an invariant). |
| `size` | `Size3 { width, height, depth: Mm }` | Outer size. |
| `plate` | `Size2 { width, height: Mm }` | Mounting plate. Default: outer size less the standard's plate margin. |
| `door` | `Option<Size2>` | The door; `None` for an enclosure without one. Default: the outer width and height. |
| `part` | `part_number`, `manufacturer`, `article_number`: `Option<PartText>` | The enclosure's own part, for the BOM. |
| (Power) | reserved | Power (item 5) adds its heat fields here (installation, cooling, internal limit). This design does not name them. |

- Removing a location entry that has an enclosure is refused while the enclosure exists:
  `+CP1 has an enclosure and a panel layout page; remove them first.`
- Deleting an enclosure deletes its page, its panel items and its footprints in the same transaction, after a
  prompt (`Delete +CP1's enclosure, its panel layout page, 4 rails, 6 trunking runs and 38 footprints? The devices
  stay. [Delete/Cancel] <Cancel>`). JSON: `deleteenclosure {enclosure}` with no prompt.
- New-enclosure defaults come from Standards registry entries (`panel.enclosure.size`, `panel.plate.margin`), so
  a company standard sets its usual box. Built-in values are owner question 1.

### 3.3 Adding the page

+ Page's **Panel layout** row is enabled and has a › like Report. Its second list holds the project's location
entries, by code: `+CP1 · Control panel`. An entry that already has its page shows `on 301` in `shell.text_3` and
choosing it opens that page. An entry without an enclosure makes one with the standard's sizes and its page, in
one transaction (`CreateEnclosure` + `AddPage`). The echo: `Added page 301 (Panel layout +CP1, 1:4).` The last row,
**New location…**, opens Settings ▸ Project info ▸ Functions and locations (no dialog of its own).

Element names: `ecad.newpage.type.panel`, `ecad.newpage.location.<code>`.

### 3.4 Plate and door

The enclosure section of the right panel's **Page** tab (nothing selected on a panel layout page):

| Row | Component | Element |
| --- | --- | --- |
| Location | `control::read_text` `+CP1` (link to the location list) | `ecad.panel.enclosure.location` |
| Enclosure W × H × D | three `control::TextEntry` with unit `mm` | `ecad.panel.enclosure.size` |
| Plate W × H | two `TextEntry`, hint `from the enclosure` while default | `ecad.panel.plate.size` |
| Door | `control::Toggle` **Door**, then W × H `TextEntry` | `ecad.panel.door` |
| Scale | `control::Select` 1:1 … 1:20 | `ecad.panel.scale` |
| Part | part number, maker, article number `TextEntry` | `ecad.panel.enclosure.part` |

Each committed edit is one `ModifyEnclosure` (or `ModifyPage` for the scale). Shrinking the plate never moves
anything: what is now off it is listed by Checks.

### 3.5 Tool strip on a panel layout page

As the build spec says, the middle of the strip swaps: **Select**, **Draw**, **Text** | **Device**, **Rail**,
**Trunking** | **Cut-out**, **Dimension**; the panels at the top and Snap / Grid / Ortho at the foot are as on a
schematic page. Buttons are the strip's usual 54 × 44 px with an 18 px icon over a 10 px label.

| Group | Flyout | Key | Element |
| --- | --- | --- | --- |
| Select | as schematic | V | `ecad.tool.select` |
| Draw | as schematic (lines, text on the sheet; plain ink, not panel items) | — | `ecad.tool.draw` |
| Text | as schematic | T | `ecad.tool.text` |
| Device | **Place from list**, **Place by tag…** | D | `ecad.tool.panel.device` |
| Rail | **TS35 × 7.5**, **TS35 × 15**, **TS15** | — | `ecad.tool.panel.rail` |
| Trunking | **Slotted**, **Closed**, **Tray** | — | `ecad.tool.panel.trunking` |
| Cut-out | **Rectangle**, **Round** | — | `ecad.tool.panel.cutout` |
| Dimension | **Horizontal**, **Vertical** | — | `ecad.tool.panel.dimension` |

No new keys: R is Rotate already, so Rail is reached from the strip and Ctrl+K (`rail`, `din`, `trunking`,
`duct`, `cut-out`, `hole`, `dimension`). Symbol-only groups (Terminal, PLC, Wire, Cable, Location) are not on this
strip. The strip set follows the open page's kind; switching pages switches it.

### 3.6 Wheels on a panel layout page

A footprint's wheel is the device wheel with these slots changed (fixed positions, greyed where they cannot run):
**Move** and **Rotate** (left side), **Go to ▸ Other view** (right: the device's head symbol on its schematic
page; from a schematic symbol, the same slot goes to its footprint, greyed while it has none), **Remove from
panel** (bottom: unlinks the footprint, the device stays). A panel item's wheel: Move, Rotate (rails, trunking
and cut-outs), Delete (bottom), and for trunking **Use the suggested size** (right) when there is one.

---

## 4. Rails, trunking and cut-outs (format proposal FP3)

`Document.panel_items: BTreeMap<PanelItemId, PanelItem>`, with `CreatePanelItem`, `ModifyPanelItem`,
`DeletePanelItem`. A panel item is drawn computed (section 7); it has no items of its own on the page.

```
PanelItem { enclosure: EnclosureId, face: Face, kind: PanelItemKind }
PanelItemKind::Rail      { from: FacePt, length: Mm, axis: Axis, profile: RailProfile, part: PartFields }
PanelItemKind::Trunking  { from: FacePt, length: Mm, axis: Axis, width: Mm, depth: Mm,
                           style: TrunkingStyle, fill_limit: Option<Percent>, part: PartFields }
PanelItemKind::CutOut    { at: FacePt, shape: CutOutShape, note: Option<Text<80>> }
PanelItemKind::Dimension { a: Anchor, b: Anchor, axis: Axis, offset: Mm }
```

- `FacePt` is millimetres from the face's bottom-left corner. `Axis` is `Horizontal` or `Vertical`: rails and
  trunking are straight, axis-aligned runs (owner question 7). `from` is the run's left or bottom end, on its
  centre line.
- `RailProfile`: `Ts35x7_5`, `Ts35x15`, `Ts15` (words `ts35x7.5`, `ts35x15`, `ts15`). Its width (35 or 15 mm)
  comes from the profile.
- `TrunkingStyle`: `Slotted`, `Closed`, `Tray`. `fill_limit` `None` takes the standard's (`panel.trunking.fill_limit`).
- `CutOutShape`: `Rect { width, height }` or `Round { diameter }`.
- `PartFields` is the part number, maker and article number, all optional (as the enclosure's).

### 4.1 Drawing a rail or trunking run (interactive form)

1. Pick **Rail ▸ TS35 × 7.5**. Intent line: `Rail TS35 × 7.5: first end (on the plate or door).` A placement
   preview (`sheet.placement_preview`) shows a 35 mm wide band at scale under the cursor.
2. Click the first end. Snaps: the face's edges and the ends and sides of other rails and trunking (object snaps
   in CADCraft's aperture), the snap step `panel.snap` (5 mm on the face) when Snap is on. Ortho is always on for
   this form: the run follows the axis nearer the cursor.
3. Intent line: `Second end, or type a length: [Length] ` with the length so far in face millimetres beside the
   cursor (`412 mm`). Click, or type `500` and Enter.
4. One transaction `Add rail TS35 × 7.5, 500 mm on +CP1 plate` (`CreatePanelItem`). The form repeats until Enter
   or Esc.

Typed points in every panel form are face millimetres (`120,300`), on the face under the cursor; the keyword
**Door** or **Plate** switches the face for typed points. A point outside both faces is refused at the prompt:
`That point is off the plate and the door.` Trunking is the same with its width and depth: the flyout entry uses
the last size used, and the intent line offers `[Size]` (`60x80`).

### 4.2 A rail or trunking run selected

Right panel, **Layout** tab, section **Rail** (`ecad.panel.rail`):

| Row | Component |
| --- | --- |
| Profile | `control::Select` (TS35 × 7.5, TS35 × 15, TS15) |
| Length | `TextEntry` mm |
| Start X, Y; Axis | two `TextEntry` mm; `prim::Segmented` Horizontal / Vertical |
| Used | `prim::read_value` `412 of 500 mm · 9 devices` |
| Part | part number, maker, article `TextEntry` |

Section **Trunking** (`ecad.panel.trunking`), board 1.15:

| Row | Component |
| --- | --- |
| Size | `control::Select` of the standard's sizes (`60 × 80`), or typed W × D `TextEntry` |
| Type | `prim::Segmented` Slotted / Closed / Tray |
| Cut length | `prim::read_value` `640 mm` (the run as drawn) |
| Fill | `panel::status_pill` `58 % of 50 %` (warning tone over the limit, none under it); limit `TextEntry` `%` with hint `from the standard` |
| Wires | `prim::read_value` `34 wires` with `control::link` **Show** (opens the Wires table beside the page, filtered to them) |
| Suggested | `prim::Button` **Use 60 × 100** when over the limit and a size in the list fits (one `ModifyPanelItem`) |
| Part | part number, maker, article `TextEntry` |

### 4.3 Fill (owner questions 3 and 4)

There is no routing, so ECAD estimates which wires pass through a trunking run, live, from what is placed:

- A wire passes through a run when a connection point at **either end** belongs to a device whose footprint lies
  within the standard's reach (`panel.trunking.reach`) of the run's side, on the same face. A wire between two
  devices both beside the run counts once.
- Its area is the wire's outer diameter (from its cross-section, by the standard's table of outer diameters
  `panel.wire.outer_diameter`) squared times π/4. A wire with no cross-section takes the project's default wire
  type's.
- Fill = the sum of those areas ÷ (width × depth of the run), in per cent, to the whole per cent.
- The suggested size is the smallest size in the standard's list (`panel.trunking.sizes`, same depth first, then
  the next depth) whose fill is under the limit.

The estimate is what the right panel and Checks say it is: `Fill (estimated from the devices beside it)` is the
tooltip on the pill, so nobody reads it as routed.

### 4.4 Cut-outs

- **Drawn by hand:** **Cut-out ▸ Rectangle** asks for its size (`[Size] 120x120`) and then its centre; **Round**
  asks for its diameter and centre. One `CreatePanelItem` each. Right panel section **Cut-out**
  (`ecad.panel.cutout`): Shape (`Segmented`), size and centre (`TextEntry` mm), Note (`TextEntry`, `Fan`).
- **From a door device:** a device whose datasheet values have a cut-out (section 5) draws its cut-out under its
  footprint when the footprint is on the door. It is not a panel item: it follows the footprint and is shown in
  the right panel as a read value `22.5 mm round, from -S01`.
- On the plate, cut-outs are for gland plates, fans and through-holes; nothing checks what is behind them.

### 4.5 Dimensions (owner question 6)

A dimension measures between two **anchors** and follows them when they move:

```
Anchor::Face { face, corner }                       a face's corner
Anchor::Item { item: PanelItemId, point: ItemPoint } a run's end or centre line, a cut-out's centre or edge
Anchor::Footprint { rep: RepresentationId, point: ItemPoint } a footprint's corner, edge midpoint or centre
```

- **Dimension ▸ Horizontal** (or Vertical): click the first anchor (captured within the aperture, ringed in
  `ecad.attach-preview` before the click; outside every anchor nothing is captured), click the second, then the
  dimension line's position. One `CreatePanelItem`. The text is the real distance in mm, at the page's text
  style height on paper.
- When an anchor's object is removed, the dimension stays, drawn in `ecad.orphan` with `?`, and Checks lists
  `dimension-orphan` with **Delete** as the fix.
- The plate and door outer sizes are dimensioned automatically (computed, always on) and are not panel items.

---

## 5. Device sizes: datasheet values (format proposal FP5)

`Device.datasheet: Datasheet`, left out of the file while empty, changed by `ModifyDevice`:

| Field | Type | Meaning |
| --- | --- | --- |
| `size` | `Option<Size3 { width, height, depth: Mm }>` | Front width × height as mounted, and depth. For the whole assembled device (with its aux blocks), owner question 5. |
| `mounting` | `Option<Mounting>` | `Rail`, `Plate` (screwed), `Door`, `Elsewhere` (side wall, roof, field: never asked for on a face). |
| `cut_out` | `Option<CutOutShape>` | The door hole it needs. |
| (Power) | — | Power adds `dissipation` here, so one struct holds every typed datasheet value (coordinated with Power's design). |

- **A terminal strip** has no size of its own: its footprint is `positions × pitch` wide, with `pitch` and
  `height` typed on the strip's datasheet values (`Datasheet::pitch`, terminal strips only), owner question 5.
- **Where it is typed:** the inspector's **Device** tab, **Parts** section, gets a fold **Datasheet values**
  (`ecad.inspector.datasheet`): Size W × H × D (`TextEntry` mm), Mounting (`control::Select`), Cut-out (Shape and
  size), and for a strip Pitch and Height. Project ▸ Devices gets the columns **Size**, **Mounting**, editable
  inline (the table's usual inline edit, same transaction). Commands: `setprop` keys `size` (`45x90x75`),
  `mounting`, `cut_out` (`22.5` round, `92x92` rect) read through the model's one reader and stored as typed
  fields, refused with words when they do not read: `Size is width x height x depth in mm, e.g. 45x90x75.`
- **The parts catalogue (0.4.0)** later fills these from the part; then a typed value becomes an override, as
  [ratings-from-parts.md](ratings-from-parts.md) describes for ratings. Nothing of that is built now.

---

## 6. Placing devices

### 6.1 The footprint (format proposal FP4)

A footprint is a `Representation` of the device: `subject: Subject::Device`, `page`: the enclosure's panel
layout page, `role: Role::Footprint`, `form: Form::Footprint(Placement)`, no items, no connection points:

```
Placement { face: Face, at: FacePt, turn: QuarterTurn, rail: Option<PanelItemId> }
```

`at` is the footprint's centre; `turn` is 0, 90, 180 or 270 degrees (owner question 7); `rail` is the rail it sits
on, if any. Its outline is computed from the datasheet values at draw time, so typing a new size redraws it with
no further op. It is made, moved and removed by `LinkRepresentation`, `ModifyRepresentation` and
`UnlinkRepresentation`: **no new op**. Invariants: a footprint's page is a Panel layout page; a device has at most
one footprint (owner question 8 for connectors); `rail` names a rail of the same face.

### 6.2 What is still to place: the Devices panel (owner question 9)

There is no new list. On a panel layout page the **Devices** panel's first group is **Not in panel yet**
(`ecad.devices.group.not_in_panel`): devices whose location is this enclosure's location, with no footprint and
mounting not `Elsewhere`, in tag order. A second group **No location** lists devices with an unset location.
Each row shows the tag, the description and the size (`45 × 90`), or `size?` in `ecad.flagged` when it has none.
Unpinned, the panel floats beside the page, which is the board's floating list. The group header shows the count:
`Not in panel yet · 23`.

### 6.3 Placing one (interactive form `placefootprint`)

1. Click a row in the group, drag it onto the page, or pick **Device ▸ Place from list** (which takes the first
   row). Intent line: `Place -K01 (45 × 90 mm): click on the plate or door. [Rotate/Next/List]`.
2. The outline at real size follows the cursor in `sheet.placement_preview` with the tag in it.
   - **Rail snap:** over a rail, a `Rail` device's centre line snaps to the rail's, and along the rail it butts
     against its neighbours (no gap, no overlap); the rail is ringed in `ecad.attach-preview`.
   - **Door:** a `Door` device over the door shows its cut-out dashed under it.
   - **Would be a problem** (off the face, overlapping another footprint, past the rail's end): the outline
     turns `ecad.check-warning` and the intent line says why (`Past the end of the rail by 12 mm.`). It is not
     refused: checks never stop drawing.
3. Space or the keyword **Rotate** turns it 90°. **Next** skips to the next row; **List** opens the panel.
4. Click: one transaction, `Place -K01 on +CP1 plate`, with the `LinkRepresentation` and, when the location is
   proposed (6.4), the device's `ModifyDevice`. The form goes on with the next row of the group until Enter, Esc
   or the group is empty (`All devices of +CP1 are on the panel.`).
5. **No size:** the device is placed at the standard's placeholder size (`panel.placeholder`), drawn dashed with
   `size?`; Checks lists `no-size`. Typing the size later redraws it in place.

Refusals, in the intent line: `-K01 is already on the panel (plate, rail 2); use Move.`; `-K01 mounts elsewhere;
change its mounting to place it.`; on a schematic page `Panel footprints go on a panel layout page.`

JSON form: `placefootprint {device, page, face, at, turn?, rail?, location?: "propose" | "move" | "keep" | <code>}`;
`rail` absent snaps to a rail under `at` for a `Rail` device; programmatic calls never prompt.

### 6.4 A placed device proposes its location

Placing (or moving) a footprint onto an enclosure proposes the enclosure's location, by 052's rules unchanged:

| Device's location | What happens | Echo |
| --- | --- | --- |
| Unset | Set to `Proposed(+CP1)` in the same transaction | `Placed -K01 on +CP1 plate; -K01 is now in +CP1.` |
| Already `+CP1` | Nothing | `Placed -K01 on +CP1 plate.` |
| `+CP2` | The conflict prompt, default **Leave** | `Location: -K01 is +CP2. Move it to +CP1? [Move/Leave] <Leave>:` |

Leave keeps `+CP2`; Checks then lists `footprint-location` (`-K01 is +CP2 but sits in +CP1's enclosure`) with
**Move to +CP1** and **Remove from panel** as fixes. JSON takes 052's `location` parameter and returns its
`conflicts` list. A device's stored location is never changed without its answer.

### 6.5 Moving, rotating, removing (ECAD forms, A3)

Everything on a panel layout page is computed on the locked layer `ECAD-PANEL`, so CADCraft's own MOVE and grips do
not touch it. The wheel's **Move** runs ECAD's `panelmove` form: base point, second point,
CADCraft's prompt machine as in every form. One transaction holds every change:

- A footprint moved along its rail stays on it; moved off it, `rail` becomes `None` (or the rail under it).
- A rail or trunking run moved carries the footprints on it (their `ModifyRepresentation`s in the same
  transaction).
- Moving a footprint to the other face or onto the plate proposes as in 6.4 (no change of enclosure is possible
  on one page).

**Rotate** turns a footprint 90° about its centre, a run about its start. **Remove from panel** (footprint) and
**Delete** (panel item) are one transaction each; a removed rail leaves its footprints where they are, with
`rail: None`. Undo is one step for each.

---

## 7. How the page is drawn

All of it is computed from the records on the locked layer `ECAD-PANEL` at the page's scale; ink prints, overlay
never does. New tokens go into a **Panel layout** section of [tokens.md](../reference/tokens.md):

| Token | Value | Used for | Prints |
| --- | --- | --- | --- |
| `ecad.panel.face` | `sheet.ink`, line weight `ecad.wire-weight` | Plate and door outlines | yes |
| `ecad.panel.rail` | `sheet.ink_2`, thin, with a centre line `DASHDOT` | Rails | yes |
| `ecad.panel.trunking` | `sheet.ink_2`, thin, hatch 45° at 10 mm paper | Trunking; its size `60×80` along it | yes |
| `ecad.panel.footprint` | `sheet.ink`, medium | Footprint outline; tag centred in the tag text style, part number under it when it fits | yes |
| `ecad.panel.cutout` | `sheet.ink`, `DASHED` | Cut-outs, with a centre cross | yes |
| `ecad.panel.dimension` | `sheet.ink_2`, thin; text in the page's text style | Dimensions and the automatic overall sizes | yes |
| `ecad.panel.placeholder` | `sheet.missing_data`, `DASHED` | A footprint with no size, with `size?` | yes (missing data) |
| `ecad.panel.fill` | overlay, `sheet.warning` over the limit | The fill pill drawn on a trunking run on screen | no |

Problem markers (off the face, overlap, rail full) are the usual Checks markers (`sheet.warning`). A quiet page is
a finished page: nothing is drawn in colour while nothing is wrong.

---

## 8. Checks

Every row has a go-to (the footprint or run on the panel page) and a fix where one exists. Warnings, never
refusals; none blocks a release except as a release gap where noted.

| Kind | When | Row | Fix |
| --- | --- | --- | --- |
| `rail-full` | The footprints on a rail are wider in total than the rail, or one reaches past its end | `Rail 2 on +CP1: 532 of 500 mm used` | Go to |
| `rail-overlap` | Two footprints on one rail overlap | `-K01 and -K02 overlap on rail 2` | **Close up** (butt them, one transaction) |
| `trunking-fill` | Estimated fill over its limit | `Trunking 3 on +CP1: 58 % of 50 %` | **Use 60 × 100** |
| `off-face` | A footprint, run or cut-out not wholly inside its face | `-K07 is off the plate by 15 mm` | Go to |
| `footprint-overlap` | Two footprints overlap off any rail, or a footprint overlaps a run | `-K07 overlaps trunking 3` | Go to |
| `footprint-location` | A footprint's device has another location (6.4) | as 6.4 | **Move to +CP1**, **Remove from panel** |
| `no-size` | A placed device has no size | `-K07 has no size; drawn 50 × 50` | Go to the device's datasheet values |
| `not-in-panel` | Devices of a location with an enclosure still to place (one row per enclosure) | `+CP1: 23 devices not in panel yet` | **Show** (Devices panel group); a release gap |
| `panel-too-big` | The faces do not fit the sheet at the page's scale | `+CP1's panel does not fit A3 at 1:4` | **Use 1:5** |
| `dimension-orphan` | A dimension lost an anchor | `A dimension on 301 lost its end` | **Delete** |

---

## 9. What Power (item 5) reads

Power reads these through `ecad-electrical`'s `panel` module (no copies, no stored lists):

- `panel::enclosures(doc) -> impl Iterator<(EnclosureId, &Enclosure)>`: each enclosure, its location, outer size,
  plate and door sizes, and the heat fields Power adds to the record.
- `panel::placed(doc, enclosure) -> Vec<(DeviceId, Face)>`: the devices with a footprint in it, and on which face.
- `panel::unplaced(doc, enclosure) -> Vec<DeviceId>`: devices whose location is its location but with no
  footprint (Power decides whether they count for heat; this design recommends they count, with a note).
- `Device.datasheet`: the size and mounting from here, the dissipation Power adds.

A note for Power's designer is in the shared notes folder (`panel-layout-for-power.md`). The location box's
`panel_temperature` (wire ratings) and an enclosure's internal temperature limit are Power's to reconcile.

**BOM** (owner question 10): the enclosure (by its part), and rails and trunking by part in metres (cut length
summed, to the millimetre), are BOM rows derived from the records. Loose parts stay for what is not drawn; a loose
part with the same part number as a drawn run gives the Checks info `loose-and-drawn` so it is not counted twice.

---

## 10. Update maps

The panel page's drawing, its checks and the fill estimate rebuild from scratch after each commit that touches
them; no update map is kept. Cost per rebuild is one enclosure: its panel items, its footprints (a few hundred at
most) and, for fill, the wires of the devices beside each run, which is a pass over those devices' connection
points. That is well under 5 ms on the large bench project; the worker confirms it on the medium project while
building and once on the large tier at the end (the operations: place a footprint, move a rail with 20 devices,
change a wire's cross-section on a panel page that is open). Only the page on screen redraws; another open panel
page is marked stale. If the large tier shows over 5 ms, the map is: footprint, panel item, enclosure and
datasheet changes of that enclosure redraw it; wire cross-section changes and wire create/delete at its devices
recompute fill; every other effect does nothing.

The Devices panel's **Not in panel yet** group is part of the Devices list, which keeps its update map; the map
gains: a footprint linked or unlinked, a device's location or mounting changed. Every other effect leaves the
group alone.

---

## 11. Layers of the work, in order

Each layer lands as commits on `feature/0.2.5-panel`. **Layers 1 and 2 touch the `.ecad` model and wait for the
overseer's yes on section 12.**

1. **Model (FP1–FP5, overseer's yes needed).** `Enclosure`, `PanelItem`, `Face`, `FacePt`, `Scale`,
   `PageKind::PanelLayout`, `Role::Footprint`, `Form::Footprint(Placement)`, `Datasheet`; the new ops; invariants
   (one enclosure per location entry, one panel page per enclosure, a footprint only on its enclosure's panel
   page, a rail reference on the same face); strict words; the debugger and inspector Raw and Readable views show
   every new record, with a test. Contract tests for each op's inverse.
2. **Page type and standard values (overseer's yes for the page type field).** The `panel` page type's `scale`
   field; Standards registry entries `panel.enclosure.size`, `panel.plate.margin`, `panel.snap`,
   `panel.placeholder`, `panel.trunking.fill_limit`, `panel.trunking.reach`, `panel.trunking.sizes`,
   `panel.wire.outer_diameter` in `defaults/*.toml` (values per owner questions 1 and 4).
3. **Electrical (`ecad-electrical`, a `panel` feature folder).** Face geometry, footprint outlines from datasheet
   values, rail occupancy, the fill estimate and suggested size, the Checks kinds of section 8, the queries of
   section 9, BOM rows.
4. **Drawing.** The computed page on `ECAD-PANEL` at scale (section 7), picks from handle to footprint or item;
   tokens.
5. **Commands, JSON forms (`ecad-engine`).** `enclosure`, `deleteenclosure`, `newpage {type: "panel",
   enclosure|location}`, `rail`, `trunking`, `cutout`, `dimension`, `placefootprint`, `panelmove`, `panelrotate`,
   `removefootprint`, `deletepanelitem`, and `setprop` keys `size`, `mounting`, `cut_out`, `pitch`. Each edit
   command gets its row in `generic_commands_contracts.rs` (or, as a session command, an MCP contract test through
   `execute`: the transaction, its author, refused with writes off).
6. **Interactive forms.** Sections 4.1, 4.4, 4.5, 6.3, 6.5, on CADCraft's prompt machine.
7. **App.** Strip set for panel pages, + Page's Panel layout row and its location list, the Devices panel groups,
   the right panel sections (3.4, 4.2, 4.4, 5), the wheels (3.6), Checks rows.
8. **Docs in the same commits:** a new user guide `docs/user/panel-layout.md` and its line in
   `docs/README.md`; glossary words (section 1); tokens section; the Devices and Pages guides where they change;
   decisions.md section 13 and 15 lines for the page kind and the footprint.

Tester: yes, for layers 1 and 6 (a `.ecad` format change and new movement forms), per `ecad/CLAUDE.md`.

---

## 12. Format proposals for the overseer

| # | Proposal | Ops | Notes |
| --- | --- | --- | --- |
| FP1 | `Document.enclosures`: `Enclosure { location, size, plate, door, part }` | **new** `CreateEnclosure`, `ModifyEnclosure`, `DeleteEnclosure` | Power adds heat fields later (its own FP) |
| FP2 | `PageKind::PanelLayout { enclosure, scale }`; page type field `scale` | `AddPage`, `ModifyPage` (existing); `SetStyle` for the type | Rule 2 of 054 maps the kind to type `panel` |
| FP3 | `Document.panel_items`: `PanelItem { enclosure, face, kind }` with Rail, Trunking, CutOut, Dimension | **new** `CreatePanelItem`, `ModifyPanelItem`, `DeletePanelItem` | As loose parts and aids |
| FP4 | `Role::Footprint`; `Form::Footprint(Placement { face, at, turn, rail })` | `LinkRepresentation`, `ModifyRepresentation`, `UnlinkRepresentation` (existing) | I14 already allows other views |
| FP5 | `Device.datasheet: Datasheet { size, mounting, cut_out, pitch }` | `ModifyDevice` (existing) | Shared struct with Power's `dissipation` |
| — | Registry entries `panel.*` (layer 2) | — | Standard data, not records |

None changes an existing record's shape; all are additive. No compatibility code (pre-v1).

---

## 13. Acceptance checks the tester can run from outside

1. + Page ▸ Panel layout ▸ `+CP1` (no enclosure): one transaction adds the enclosure and page 1:4; the page shows
   plate and door with their captions and overall dimensions; a second time opens the same page.
2. Draw a TS35 rail 500 mm on the plate by two clicks and by typing `500`: one transaction each; the Layout tab
   shows Profile, Length 500 mm, Used `0 of 500 mm`.
3. With six devices of `+CP1` (sizes typed) and two with no location, the Devices panel shows **Not in panel yet ·
   6** and **No location · 2**. Placing one on the rail butts it to its neighbour and the count goes to 5.
4. Placing a no-location device sets its location `Proposed(+CP1)` in the same transaction; a `+CP2` device asks,
   Leave keeps `+CP2` and Checks lists `footprint-location`; Move sets it and the row goes.
5. Overfill a rail: `rail-full` appears with the used and rail lengths; moving the rail carries its devices in one
   transaction; one undo puts all back.
6. A trunking run beside four devices with 20 wires of known cross-sections shows the fill the standard's table
   gives (worked out by hand in the test); over the limit, **Use …** changes the size in one transaction and the
   row goes.
7. Move a footprint past the plate edge: `off-face`. Shrink the plate: the same check, nothing moves.
8. A push button with a `22.5` round cut-out placed on the door draws its cut-out dashed; a dimension from the
   door's left edge to it follows when it moves; removing it leaves the dimension `?` and `dimension-orphan`.
9. Type a device's size in the inspector: its footprint redraws at once with no other op recorded.
10. Change the page scale to 1:5: nothing stored but the page changes; everything redraws smaller.
11. The PDF of the page has no overlay (no fill pill, no markers) and every ink item.
12. MCP: `placefootprint` with writes off is refused in the gate's words and records nothing; with writes on it
    records one transaction by `Author::Agent(<client>)`, with the location set when it was unset. The same for
    `rail`, `trunking`, `cutout`, `dimension`, `enclosure`, `panelmove`.
13. The debugger's Raw and Readable views show an enclosure, a panel item and a footprint.
14. `panel::placed` and `panel::unplaced` return the devices of tests 3 and 4.

---

## 14. Owner questions

**1. What an enclosure is, and its default size.**
Background: Power needs "each enclosure and the devices in it", and the page needs plate and door sizes. Today a
location (`+CP1`) is only an entry in the project's list (code, descriptions); nothing has a size.
- **A. Its own record tied to one location entry** (FP1). Cost: one new collection and three ops; clean for Power
  to add heat fields to. A location that is a room or a field location simply has no enclosure.
- B. A device with a new `DeviceType::Enclosure` (`-U1`). Cost: it would get a tag, numbering, symbols and the
  device's whole machinery it does not need, and "the devices in it" would be a device inside a device.
- C. Fields on the location list entry. Cost: the entry type is shared with functions, so it would have to split;
  every enclosure edit becomes a whole-project `ModifyProject`.
Recommendation: **A**. Default size from the standard: built-in 600 × 800 × 250 mm (W × H × D) with a 35 mm plate
margin each side, as a placeholder you can change in your company standard. Is that a sensible built-in?

**2. One page per enclosure, plate and door side by side?**
Background: the board shows both on one page. A tall floor-standing enclosure at A3 needs 1:10, where 22 mm
push buttons become 2 mm.
- **A. One page per enclosure, both faces** (as the board). Cost: none extra; large enclosures need A2 or 1:10.
- B. Allow a plate page and a door page (`PageKind::PanelLayout` names the face). Cost: page well grouping, two
  scales, more refusals to word.
Recommendation: **A** for 0.2.5; B can follow without a format break by adding a face field.

**3. How ECAD knows which wires pass through a trunking run, with no routing.**
Background: the board shows "Fill 58 % of 50 %" with the wires that pass through. Without routing there is no
stored path.
- **A. Estimate live from the devices beside the run** (4.3): a wire counts when either end's device lies within a
  reach of the run. Cost: an estimate; a wire between two far devices crossing a run is missed, one between two
  devices both beside two runs counts in both.
- B. You assign wires to runs by hand (select wires, **Put in trunking 3**). Cost: a stored list per run, kept by
  hand as wires change; exact but laborious.
- C. You type a wire count or area per run. Cost: no link to the drawing; goes stale silently.
Recommendation: **A**, labelled as an estimate, with B possible later as an override.

**4. The basis of fill: outer diameters, the default limit, the size list.**
Background: fill needs each wire's outer diameter by cross-section, a limit and the trunking sizes to suggest.
These are electrical data, so I do not choose them.
- A. You name the source table (for example a single-core flexible PVC wire maker's data, or a standard's space
  factor) and the worker puts it in `defaults/*.toml`, changeable in Standards. Cost: you supply or approve the
  numbers.
- B. Leave fill out of 0.2.5 and show only the trunking and its cut length. Cost: the board's main panel check is
  missing.
Recommendation: **A**, with the default limit as the board shows (50 %) unless you prefer another, and a size list
of the common width × depth combinations from 25 to 120 mm. Which source table?

**5. Where a device's size lives, and terminal strips.**
Background: the brief says sizes are typed on a device's part set until the catalogue. Part lines (aux blocks,
memory cards) are still property bags, and the object model allows no new property bags.
- **A. One typed `Datasheet` on the device, the whole assembled size** (a contactor with its aux block typed as
  one size). Strips: `positions × pitch`, pitch and height typed on the strip. Cost: you add aux-block widths in
  your head until the catalogue.
- B. A size per part line. Cost: part lines must first become typed records (a format change of 047's lines), a
  larger piece of work.
- C. Strips sized by a typed total width. Cost: goes stale as blocks are added.
Recommendation: **A** with pitch for strips; per-part sizes arrive with the catalogue. Mounting `Elsewhere` takes
side-wall fans and field devices out of the to-place list.

**6. Dimensions: anchored or plain?**
Background: the mounting drawing is what the shop drills from.
- **A. Anchored to faces, runs, cut-outs and footprints** (4.5): they follow moves; an orphan shows `?`. Cost:
  the anchor set and a check; about a third of the cut-out-and-dimension work.
- B. Plain dimensions between two points. Cost: cheap; they go wrong silently when something moves.
Recommendation: **A**.

**7. Only right angles?**
Background: rails and trunking are almost always horizontal or vertical, and devices sit square.
- **A. Axis-aligned runs, footprints in quarter turns.** Cost: none; an angled run cannot be drawn.
- B. Any angle. Cost: fill, rail occupancy and overlap checks on rotated shapes; more prompts.
Recommendation: **A**.

**8. Connectors.**
Background: a connector is one device with two halves; on a panel its socket may sit in a door or gland cut-out
while the plug is on the field cable.
- **A. One footprint per device in 0.2.5**, connectors included (you place the half that is in the enclosure,
  sized as that half). Cost: no per-half footprints.
- B. One footprint per half now. Cost: the invariant and the to-place list become per half; more work.
Recommendation: **A**; per-half footprints can follow.

**9. The "not on the plate" list: the Devices panel or a list of its own?**
Background: the board draws a floating list on the page; ui.md says a feature may not add a panel.
- **A. The Devices panel's first group on a panel page** (6.2); unpinned, it floats over the page as on the board.
  Cost: none new; dragging from the panel to the canvas needs the shell to pass the drag (click-to-place always
  works).
- B. A floating list of its own over the canvas. Cost: a new panel against ui.md's rule.
Recommendation: **A**.

**10. Rails, trunking and the enclosure on the BOM.**
Background: today you add DIN rail and trunking as loose parts in metres by hand.
- **A. Derived BOM rows** by part, in metres from the drawn runs, and the enclosure's part; loose parts stay for
  what is not drawn, with an info check when both carry one part number. Cost: one BOM source more.
- B. Leave the BOM to loose parts. Cost: two places to keep in step, and the cut lengths on the page go unused.
Recommendation: **A**.

---

### Owner answers (2026-12-01)

All ten as recommended, with question 4 changed: **no built-in wire outer diameters.** They are table data from
a maker or a standard, which the repository does not ship. The Standards registry entry
`panel.wire.outer_diameter` is empty by default; the user types outer diameters per cross-section in Standards
(as rating tables are user-supplied). While a wire's cross-section has no diameter, the run's fill shows
`no data` with the tooltip `Type outer diameters in Standards ▸ Panel`, and the Checks row
`trunking-fill-no-data` (info) says which cross-sections are missing. The default fill limit is 50 %, and the
trunking size list is the common width × depth combinations from 25 to 120 mm (sizes, not table data).
No separate tester: the worker writes the model and movement-form tests.

## 15. Out of scope

Wire routing and wire lengths along trunking; 3D and SolidCraft export; side walls, roof and gland plates as faces;
angled runs; per-part-line sizes; the parts catalogue and its overrides; copy and array of footprints; a second
panel page per enclosure; heat (Power, item 5); title-block fields of the panel page beyond the type's.
