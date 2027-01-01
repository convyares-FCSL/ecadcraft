Historical record (2026-12-27). Not current; see [user/reports.md](../../../user/reports.md), [user/releases.md](../../../user/releases.md).

# The report generator, steps 6 and 7

Roadmap rows: REP-10, WIR-88.

The shape of steps 1 to 5 is kept.

1. Step 6: devices, terminals and PLC channels as reports, for their page, CSV, Excel and a release, with Add to project and Update page. The I/O list page becomes a ready-made report; `GenKind::IoList` and its settings go. The drawn terminal plan and the strip table stay as they are: they are drawings, not lists.
2. WIR-88: the Cables list sorts every cable by the column clicked, over all its pages, as its report page does, and has one pager.
3. Step 7, the part that is left: tick which reports a release writes, one tick for each report where the release's files are chosen; what is written today stays ticked. Keeping a report for other projects is 0.4.0.
4. The unused Properties card messages step 5 left behind go from the locale files.
A report page with many columns: its text stays readable on A3. If the columns ticked need more width than the page has, the page says so in the ribbon's or Properties' words (which columns to untick), and never prints text smaller than the project's smallest text size without saying so. Look at how it is done today first; where it is right already, leave it.
