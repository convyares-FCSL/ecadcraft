Historical record (2026-12-27). Not current; see [design/panel-items.md](../../../design/panel-items.md), [user/panel-layout.md](../../../user/panel-layout.md).

# Device shapes, and terminals in their printed order

Roadmap rows: PAN-10.

The design is docs/design/panel-items.md, "Shape and terminals (PAN-10)", agreed. Decided 1: a shape and a terminal order are kept on each device, as its size is.
Build in this order, each committed whole with guide, what's new, fields.md, roadmap row and tests:

1. **Terminals**: `seat` on the connection point; the line for each edge in Properties, Auto with what it chose shown; the device front.
2. **Shapes**: Box, Round, Stepped, Custom on the device; the front, the depth view and its check.
- Auto shows what it chose and never changes what was typed. Blank is no nag. No size, no shape.
- A length typed or read goes through the shared words for units, unless it is a panel size in mm: those stay mm.
