Historical record (2026-12-30). Not current; see [developer/testing.md](../../../developer/testing.md).

# Two tests that did not tell the truth

Roadmap rows: TOOL-58, TOOL-57.

1. **TOOL-58.** `a_tag_block_turned_a_quarter_reads_upwards_beside_its_symbol` fails in some runs on the same build. First find out whether the program is at fault: does the tag of a turned symbol ever get drawn wrong, or placed by an order that differs from run to run (a hash map, an id made at random)? If so, mend the program, with a test that shows it every time. Only if the drawing is always right is the test at fault: then make it pick its symbol by what it is. Never loosen it.
2. **TOOL-57.** `look_check_cards` passes with pictures asked for. Look for other tests that take pictures and fail only when pictures are asked for, and mend those that look for an old name or place.
- Rows in the same commits. Tests: only what you touch.
