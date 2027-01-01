Historical record (2026-12-29). Not current; see [design/checks.md](../../../design/checks.md).

# The rows of the Checks list, by source and enclosure

Roadmap rows: CHK-40.

- What is left of CHK-40, and nothing else: `circuits/power_checks.rs` `checks_of` makes the Power and Heat rows of every source and enclosure again after each change. Keep them by source and by enclosure; a change makes again only those of the sources and enclosures that the power update says changed. The rows of a load no source reaches the same way. The kept currents are not copied and compared whole: the update says which changed.
- Proof: count the rows made in `views/currents.rs` `read_by_each`, the same among 44 devices as among 440; the random test keeps comparing with the whole project from scratch.
- If one part cannot be made local without a large rewrite, say so with the reason, and stop there: the row's Today then says what still grows. No other rewrite of these files.
