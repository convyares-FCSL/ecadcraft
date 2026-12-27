# Labels on a panel layout

## What a label is

A label says one thing about one thing on one panel layout page.

- **About:** a device (by its footprint), a comb busbar, a rail, a trunking run, or the enclosure.
- **Shows:** the `Tag`, or the `BomRef`: its Item number on the BOM page. Only a device has a tag to show: a rail and a
  trunking run have their name and size on the page already.
- **Look:** `Inline` (in the device), `Leader` (outside, with a line), `Balloon` (outside, in a circle, with a line).

A part number is on the BOM, never on the panel.

## What is stored

The page (`ecad_model::Page::panel_labels`) holds one rule for everything on it, and only the exceptions one by one:

```text
PanelLabels { tag: Option<LabelLook>, bom_ref: Option<LabelLook>, own: map of LabelKey to OwnLabel }
LabelKey    { of: Footprint(id) | Item(id) | Enclosure, shows: Tag | BomRef }
OwnLabel    = Shown { look, place: Auto | ByHand { x, y } } | Removed
```

- A new page is `tag: Inline`, no BOM refs, no exceptions, and is left out of the record.
- `ByHand` is a label dragged there: paper millimetres from the middle of what it labels, so it moves with it.
- `Removed` is a label deleted by hand. Auto place does not bring it back; **Tag** or **BOM ref** on the device does.
- A place that was worked out is never stored: it is found at each draw, so a device added later is labelled too, and
  labels move over when a device moves.
- An exception that is like the rule again is not kept.

They belong to the page, not to the device's placement: the overview and a rail's detail page show the same footprint at
different scales, with different room. Deleting the page deletes them; deleting the footprint or the run takes its own off
every page, in the same step. In a merge the two rules and each exception are values of their own, so two people's labels
both stay; one label changed by both is a conflict that names its device.

The fills of trunking runs and cut-outs are kept beside them (`Page::panel_looks`), for the same reasons and by the same rules: only
what differs, gone with the thing, merged one by one.

## What the buttons do

| | With something picked | With nothing picked |
| --- | --- | --- |
| **Tag**, **BOM ref** ▸ a look | The labels of what is picked | The page's rule: every label not changed by itself |
| **Auto place** ▸ Tags, BOM refs, both | The page | The page |

With nothing picked they set the page, because "all of them in balloons" is the usual wish, and it leaves the other kind of
label as it is. Auto place says which kinds the page shows: BOM refs alone takes the tags off. A label changed by hand keeps
its change under both.

An inline label dragged out of its device gets a leader. Choosing Inline puts it back in its device; choosing Leader or
Balloon leaves it where it was dragged.

## Where automatic labels go

- Labels placed by hand first, where they were put; the rest keep clear of them.
- Inline: level in the middle of the device, else a line below or above it; upright if only that fits, read from the right;
  otherwise outside with a leader.
- Balloons: in one line above the row, else below it, else alternately above and below, each with a straight leader and none
  through trunking. They may stand just above the plate. Only when none of these has room do leaders slant.
- The enclosure's: inline in the first face's caption, else off a corner of that face. A view cropped to a rail does not
  show it.
- A comb busbar's, inline, follows its word (`BUSBAR · item 5`), a rail's its name, a trunking run's its size.

## The BOM ref

- The number is the row's Item on the BOM page, as that page is grouped now. By location, a part used at two locations has a
  row at each, and the device names the row of its own location. Regrouping the BOM changes the panel's numbers with it.
- **With no BOM page** it is the number that page would print, from the same rows and settings (the ready-made **Parts list** report); the BOM table and its CSV show it too. Adding the page changes no number.
- It names the device's main part. Accessories have rows of their own and are not on the label.
- A device or comb busbar with no part has no row: its label is `?`, in the colour of missing data, as `size?` is. A rail, a
  trunking run or an enclosure with no part has no BOM ref. Nor has anything taken off the BOM on purpose (**Include in BOM**):
  its number is not missing.
- A terminal strip is labelled as one device. Its BOM ref lists its terminals' rows: `7`, `7, 9`, `7–10`; the balloon widens.

## Undo

Auto place is one step for the whole page. Each label dragged, restyled, deleted or set back to automatic is one step.
