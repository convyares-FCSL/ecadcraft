Historical record (2026-12-31). Not current; see [user/reports.md](../../../user/reports.md).

# Rows of a report that say the same, joined into one

Roadmap rows: REP-42.

The choice is stored already (`Report.join`, record version 19, which does not move); nothing sets it and no rows are joined.

1. In a report's setup, one tick: **Join rows that say the same**, off by default. On: rows whose shown columns all say the same print as one, and the report's quantity is their sum; the order stays that of the first.
2. **What may never be joined without a sign of it:** a technician works from these lists. A column of quantity (Qty, length) is summed with its unit; a list with none gets a **Qty** column at its end while rows are joined, saying how many each stands for. A missing value (`?`) joins only with a missing value. A row whose hidden columns differ still joins (the shown columns decide), and the setup says in one line how many rows were joined into how many. A parts list, which already adds its parts up, offers the tick only where it would change something.
3. A Tag column: different tags are different rows. No list of tags in one cell in this job.
4. The page, the preview, CSV and Excel say the same. A click on a joined row in the preview goes to the first of them; its right-click or tooltip names how many.
5. One place in the code does the joining, for every kind of report, after filter and sort, in one pass (O(n), by a map of the shown cells): not one for each list.
Tests: a cable type list and a wire list on the demo; the sums; a `?`; undo of the tick; CSV equals the page; the large sample's report no slower with the tick off. Guide (reports.md), What's new, roadmap W.
