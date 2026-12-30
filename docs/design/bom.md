# The BOM: how a part is bought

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
