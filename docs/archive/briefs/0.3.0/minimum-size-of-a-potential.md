Historical record (2026-12-25). Not current; see [user/power.md](../../../user/power.md), [user/wires.md](../../../user/wires.md).

# A potential has a minimum wire size

Roadmap rows: WIR-77, CHK-23, CHK-24.

A potential has a **Minimum size** (mm2) for its panel wires. Potentials table column, the potential command's key, the company standard's potentials, CSV if the table has one. Blank: no minimum, nothing said.
 - A new wire's size is the wire type's or potential's default, raised to the minimum. A smaller size typed is kept, with a warning row "24V-01 is 0.5 mm²; 24V takes 0.75 mm² or more" and a fix that sets it.
 - A net without a potential of its own (past a contact, a coil's switched side) goes by the potential that feeds it, by the trace that finds a load's supply. More than one: the larger minimum.
 - Cable cores are left out (owner's yes). Both sizes on a wire with no size: nothing.
 - An ordinary check: off, ignored. Listed by what changed only.
This is one item, one commit, then stop.
