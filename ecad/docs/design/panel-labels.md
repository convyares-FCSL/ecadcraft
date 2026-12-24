# Labels on a panel layout

**Status: proposed.** The page draws it from a prototype held in memory; nothing here is stored yet.

## What a label is

A label says one thing about one footprint on one panel page.

- **Shows:** `Tag`, or `BomRef`: the device's Item number on the BOM page.
- **Look:** `Inline` (in the device), `Leader` (outside, with a line), `Balloon` (outside, in a circle, with a line).

The page holds the rule for all its devices, and only the exceptions one by one:

```text
PanelLabels { tag: Option<Look>, bom_ref: Option<Look> }      on the page; a new page has tag: Inline
own: (footprint, Shows) -> Placed { look, at: Auto | Offset(x, y) }  or  Removed
```

- **Auto place** sets the page's rule. Where it puts a label is worked out at each draw and never stored, so a device added
  later is labelled too, and labels move over when a device moves.
- `Offset` is a label dragged by hand: paper millimetres from the device's centre, so it moves with the device. Auto place
  leaves it where it is and spreads the others round it.
- `Removed` is a label deleted by hand. Auto place does not bring it back; **Tag** or **BOM ref** on the device does.

It belongs to the page, not to the device's placement: the overview and a rail's detail page show the same footprint at
different scales, with different room. Deleting the page or the footprint deletes its labels.

## Where auto place puts them

- Inline: level in the device; upright if only that fits, read from the right; otherwise outside with a leader.
- Balloons: in one line above the row, else below it, else alternately above and below, each with a straight leader and none
  through trunking. They may stand just above the plate. Only when none of these has room do leaders slant.

## The BOM ref

- The number is the row's Item on the BOM page, as that page is grouped now. By location, a part used at two locations has a
  row at each, and the device names the row of its own location. Regrouping the BOM changes the panel's numbers with it.
- It names the device's main part. Accessories have rows of their own and are not on the label.
- A device with no part has no row: its label is `?`, in the colour of missing data, as `size?` is.
- A terminal strip is labelled as one device. Its BOM ref lists its terminals' rows: `7`, `7, 9`, `7–10`; the balloon widens.

## Undo

Auto place is one step for the whole page. Each label added, dragged, restyled or deleted by hand is one step.
