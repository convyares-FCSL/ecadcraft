Historical record (2026-12-25). Not current; see [user/checks.md](../../../user/checks.md).

# A topic in Help for every check

Roadmap rows: CHK-25.

In parts, a fresh worker for each: (1) the way in and the ratings, supply and power checks; (2) wiring, nets, short circuits; (3) terminals, cables, connectors;
(4) PLC, devices, BOM, pages, panel, and the guard that every check kind has a topic.
 - Read the check's code and tests and write what it DOES, exceptions included. Where the code and good practice disagree, don't write round it.
 - Values from a standard: name the standard only where the code cites it. Never table values (the app ships none).
 - Way in: A **?** on a row in the Checks panel (named "Help on this check" for a screen reader and in its tip) and on the row's menu opens Help at that heading; Help's list shows the checks by group and its search finds a check by its name and by its kind's word.
 - checks.md is long already: one page for each group (docs/user/checks/<group>.md) if Help and the doc guards allow it, the table staying as the index with links.
 - Examples use the demo project's or a made-up device's tags. A figure in an example is checked by a test or by hand.
