# Comb busbars, device shapes and types on a panel

The design of PAN-6, PAN-10 and PAN-24 on the [roadmap](../roadmap.md). All three are **built**, and the
[exchange file](../reference/panel-exchange.md) carries them. In SolidCraft a stand-in made by Make box is still a plain box.

![A comb busbar across three breakers; a box, a round, a stepped and a custom shape; terminals in their printed order](../images/panel-items.svg)

```text
PanelItemKind::Busbar  { device, rail, ends: Auto | Between { from, to }, edge }        device, ends and edge are new; part goes
PanelItemKind::Trunking{ …, type: slotted | closed | tray | custom:<name> }             in place of style
Datasheet            + shape: Round | Stepped { nose, shoulder } | Custom { blocks }     blank: a box
ConnectionPoint      + seat: { edge, row, place }                                        blank: as the symbol says
Enclosure            + ip_rating                                                         IP65, the type a motor's has
```

## A comb busbar is one device (PAN-6)

A comb busbar clips into the breakers it feeds and is not fixed to the rail. In the circuit it is a device of type busbar.

The device `-WB1` has the part, and the panel item only says where it lies, so there is one row to order.

**What a person does.** 2D Layout ▸ Mount ▸ **Comb busbar**. The prompt offers the comb busbars of this enclosure not in panel yet, and **New** (`-WB2`); the
person picks. They click the rail, then **Auto** or the first and the last device. From then on it is a device: its wheel has Edit tag, Go to drawing
and Show row.

| Field | Word | Kind |
| --- | --- | --- |
| `device` | Comb busbar | picked, or made new |
| `rail` | On | clicked |
| `ends` | From, To | **Auto**: the first to the last device on that rail that its runs join, shown by tag. Or two devices picked, which nothing changes |
| `edge` | Edge | top or bottom of the devices (left or right on an upright rail), top until changed, and shown |
| tag, poles, rated current, part, height and depth | as on any device | typed on the device, and there only |
| length, position, devices spanned | Length | worked out from the footprints; never stored, never typed |

- **A note** has a button too: 2D Layout ▸ Annotate ▸ **Note**, click the thing, type. It is the `note` a panel item has today; nothing new is stored.
- **BOM.** One row, the device's. Counted in pieces it is one; counted in metres it is the worked-out length, cut from its stock length. In metres and
  not on a panel it has no quantity.
- **3D.** It is written among the `devices`, by its `cmp-` id, with its worked-out place and size, and `across` with its rail, ends and edge. 3D shows
  it and never moves it: an update reads no place for it.
- **Drilling drawing:** nothing. **Depth view:** a box from the rail's front, dashed while its depth is blank.
- **Checks.** Laid on a panel it is no longer "not in panel yet". `Comb busbar not drawn: a device left its rail` stays, for picked ends. With Auto and no
  run on that rail it is not drawn, and the same check says so.
- **Delete** on the panel takes away the place; the device stays, and is to place again. Deleting the device takes both.

## Shape and terminals (PAN-10)

**What a person does.** On a device's Properties, under its size: **Shape** is Plain box, Round, Stepped or Custom. Stepped, for breakers and other modular
devices, asks for two figures of the datasheet's drawing. Custom takes blocks typed as `45x45 at 0,22.5 depth 68`. **Terminals** has a line for each
edge, which shows faint what the symbol says, or what the drawing suggests and no page prints. To set it, type the labels as printed on the device: `1/L1 3/L2 5/L3 13NO | A1 - - A2`, `|` for
the next row inwards and `-` for a gap. Several equal devices picked together take one typing.

| Field | Kind |
| --- | --- |
| `shape`: `Round` | chosen; its diameter is the size's width |
| `Stepped`: `nose`, `shoulder` | typed: the height of the raised middle, and the depth at the terminals |
| `Custom`: `blocks`, 1 to 8 of `at`, `size`, `depth` | typed, from the device's bottom-left corner, within its size |
| `seat`: `edge`, `row`, `place` | typed, as the line above; stored on the connection point, so a renamed or deleted point needs no second edit |
| outline, side view, screws, gaps | worked out |

- **The size stays the size.** Width, height and depth are stored once, in `size`; the room on the rail and butting go by it alone. No size, no shape.
- **Auto** is what the drawing suggests: shown faint in Properties and never printed. Once a point has a seat, one with none is listed under it as `not placed: 21 22` and is not drawn
  on the front. A label the device does not have is named under the line, left as a gap and not stored. A terminal strip keeps its own order.
- **3D writes, ECAD reads:** no shape and no seat. A picture from 3D that fits is drawn in place of the typed shape, whose terminals then print no
  labels, as now. **ECAD writes, 3D reads:** `shape` and `terminals` (label, edge, row, place) of each device, so a stand-in is stepped instead of a
  brick. It is still a stand-in.
- **BOM and drilling drawing:** nothing. **Depth view and its check:** go by the steps, so a door device over a breaker's shoulder is no false clash.
  While a shoulder or a block depth is blank, the device is judged as the box its size gives.

## Types (PAN-24)

**What a person does.** A trunking run's **Type**, already the word on screen, gains **Custom** with a name. An enclosure's Properties gain **IP
rating**, typed `IP65`.

- **Trunking `type`** replaces `style` in the record, the command and both exchange files. The BOM says `Trunking 60 × 80 slotted`, or the custom
  name. A type is only words: it changes no drawing or check. A run 3D gives no type keeps
  ECAD's, and a new one is taken as slotted.
- **`ip_rating`** is blank or a code. It joins the worked-out BOM words (`Enclosure 600 × 800 × 250 IP65`) and is a column of the Panels list. No
  check goes by it. 3D gets it, and it makes no drawing out of date.
- **Description**: nothing new is stored. The part's own description is there today, and what the cabinet is for is its location's.

## Order and size

| Item | Size | Touches |
| --- | --- | --- |
| PAN-24 | Small | The record, one command, Properties, words, both files |
| PAN-6 | One item | The record, the command and its form, BOM, labels, wheel, merge, export |
| PAN-10, terminals | One item | The point's record, the line in Properties, the device front, export |
| PAN-10, shapes | One item | The datasheet values, the footprint, the depth view and its check, export |

The exchange files change once, in the version that walls and fitted plates need too (PAN-33), so the records come first and the 3D side follows in
one go.

**Chosen here:** a bar names its rail, so Auto never jumps to another; one comb busbar lies in one place, so a second bar is a second tag; the seat is on the
point and not a list on the device, so two people's edits merge.

**Left out:** a note on a device (it has a description) or on an empty place (Text does that); a check that a bar lies across what it joins; NEMA
types, which would be a field beside the IP rating, as US enclosures carry both.

## Decided

1. **A shape and a terminal order are kept on each device**, as its size is. When the parts library comes (SYM-4), all three move to the part
   together.
2. **A trunking type is a word**, or a name of one's own. A list of types with size and part can follow without touching 3D.
3. **An enclosure's Description is its location's**, shown and edited in the enclosure's Properties too: stored once, and already sent to 3D.
