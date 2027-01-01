Historical record (2026-12-29). Not current; see [user/history.md](../../../user/history.md).

# History grouped by date

Roadmap rows: FIL-50.

The owner found that changes are not grouped by date, and that on a long project the list grows too long to read.

1. **Changes** has a heading for each day: **Today**, **Yesterday**, then the date as the language writes it, with how many steps. A click folds and opens it. Today is open from the start (or the last day with steps); earlier days are folded, one row each.
2. **Older than the current month:** one heading a month with its count; opened, it shows its days, folded. So a project of years is a screen of rows.
3. **Lines go on through a folded day**: the branch lines pass straight through the heading's row, a branch that starts or comes back inside a folded day shows so on that row, and opening the day moves no line to another column. A merged branch stands in the day it was merged, as one row, as now; its own steps keep their own dates inside it. A branch not merged stands under the days of its steps, on the line of its own.
4. A row under a heading shows the time only, not the date again. A step that something points at (go to a step, "you are here", a search, Back to the start of this session) opens its day by itself. What is open is kept while the window is open, not stored in the project.
- The day is the person's own, by the computer's time zone, worked out from the stored time; the stored time does not change.
- **Cost:** groups are worked out once for a change of the history, O(n); only shown rows are drawn. Paging counts the shown rows. Counted test on a few hundred steps over many days.
- Tests with a fixed clock and a fixed zone: a day's border, a month's border, a branch over several days, one that starts in a folded day, two side by side.
