# The BOM: how a part is bought, and its order

What the Parts list and the Purchase list store, and what they work out. The guide is [Reports](../user/reports.md#the-bom).

## Each, by the metre or by the pack

A part is bought in one of three ways. The choice is on the row of either list, in the **Unit** cell, and for a pack the
**Pack size** beside it:

| Unit | Stored on each line of the part | Order qty |
| --- | --- | --- |
| each | no `unit`, no `pack_size` | as its Qty |
| m | `unit` m, no `pack_size` | as its Qty, or in [stock lengths](../user/reports.md#parts-cut-from-stock) |
| pack | `pack_size`; `unit` stays what it was | whole packs that cover the Qty |

- **Nothing new is stored.** "By the pack" is a part with a pack size, so there is no third unit to keep in step with it. A
  pack of metres (a reel) is a length with a pack size.
- **Qty keeps counting pieces or metres.** It is what the design needs, and a Qty in packs would be read as packs by one person
  and as pieces by the next. The page and the files therefore say `each` or `m` under Unit; the lists on screen say `pack`.
- **It is the part's, not the row's.** It is written on every line that names the part, as the other fields of the Purchase
  list are. A row with no part number writes the lines it lists.
- **The Order qty is the row's** (`bom_orders`), one row or several at once.
- What a thing is counted in by what it is (a rail in metres, a strip's terminals in pieces) does not change; it can still be
  bought by the pack. Wires and cables are bought as their types say.

## An order of your own

A person gives the parts an order and groups with names. Two things are stored, each once:

| Field of the project | What it holds |
| --- | --- |
| `bom_groups` | each group: its `name`, and where it stands among the groups (`at`) |
| `bom_places` | each part that was moved: its `group`, if it is in one, and where it stands there (`at`) |

- **A place is a short text that sorts** (`at`). Between any two there is room for another, so a move writes the place of the
  part moved and no other. Only when no text fits between two neighbours are those under that heading spaced out again.
- **A place is the part's**, not that of a row or a device: it is kept by what is bought (the `part` of a BOM row). A part used at
  two locations has one place, and an item that is no device has one as any other.
- **A part with no place waits.** It is under Consumables if it is one, else under Not grouped, at a place worked out from its first
  tag or its words. Nothing is stored for it, and a new part never moves the others out of order.
- **With no group and no place** the Item numbers are the parts list's own, in the order its page prints. With either, a part's Item
  number is where it stands in this order, on every list, page and file and on the BOM labels of the panel, however the list is
  grouped.
- **The place follows a part that is renamed** in one of the lists. A device given another part is a new part of the list, and waits.
- **A merge asks nothing.** Where both branches moved the same part, the branch merged into keeps its own. A part whose group is
  gone waits.
- **Grouping never moves a column.** What the rows are grouped by is said by the headings, not by a column in front. A file has
  no headings, so there it is the first column.
