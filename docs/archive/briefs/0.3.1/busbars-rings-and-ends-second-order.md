Historical record (2026-12-29). Not current; see [user/wires.md](../../../user/wires.md), [user/reports.md](../../../user/reports.md).

# Comb busbars, rings of cables and wire ends, taken over

Roadmap rows: REP-40, WIR-112, WIR-105.

- REP-40: a test first, on a project of its own with one comb busbar over several places, that shows the wrong count on the BOM. PAN-6's design is `docs/design/panel-items.md`. If you cannot make it count wrongly, write down what you tried and stop on that row.
- WIR-112: only the check in this release: a net where two cables' cores or screens run between the same two points, or cables in a ring, has a row saying which line the wire list lacks. The list itself waits for WIR-106. The row stays unmarked, and Today says what is built.
- WIR-105: From and To in the list, the detail, the reports and the commands' words, in the order it is drawn. No tag sorting decides an end. Old names go from code and guides.
- The checks lane works in `ecad-electrical/checks` at the same time: the check of WIR-112 goes in a file of its own, with one line in each shared list.
