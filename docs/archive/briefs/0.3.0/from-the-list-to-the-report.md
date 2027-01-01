Historical record (2026-12-26). Not current; see [user/reports.md](../../../user/reports.md), [design/lists.md](../../../design/lists.md).

# The report generator, step 2: the list pushes to the report

Roadmap rows: REP-10.

The owner's answer: the MANAGER is the list you work in, the REPORT is what a page shows. Built only for the wire list, in code the other lists take in steps 3 to 6.

Build, in commits that each build and pass:

1. One piece of code for the choices. Today the Wires tab's filter, group and columns run in the general table and share only the row order with reports. Make the function from the tab's view to `Choices<WireColumn>`, and let both read rows through the same filter, sort and group. Two differences to settle: blanks sort last in both; the tab's search becomes a filter of the report ("any column contains"), so that what is on screen can be pushed whole. Rating and Status are screen-only: say so in the box when one of them filters, sorts or groups, and leave it out.
2. **Add to project**, on the ribbon and in the tab, opens a small box: what is on now in plain words, one line each (Search, Filter, Sort, Group, Columns), each with a tick to keep it, all ticked; the place (whole project, a cabinet, between cabinets); Add. Nothing on = no box, it adds the page at once. No tick is a question asked twice.
3. **Update page** instead, once a page of this list exists (Add to project stays in its list, for a second page). With several pages it asks which, by page number and title. One undo step. The place is the page's own and stays.
4. The note beside the list: "Page 12 shows a different filter" (or sort, group, columns), a link that opens the page. Small, never a box, never blocks, gone when they agree. No prompt at a revision.
5. On the page itself (a report page picked): Properties shows its choices in words and can change them; the manager is untouched by that.
6. The manager's own choices are the person's: they are never in the project's file, and never touch the book.

NOT in this step: a Report picker, the other lists, keeping a report for other projects (0.4.0).
No users before 0.5.0: no old data is read. Every length follows the project's unit.
Speed: the box, the note and Update page do not make typing in the list slower: time an edit on the large project before and after. The report is rebuilt whole after an edit (581 ms at 25,000 wires, only when something reads it): do not make more of it be read. If the note needs the report's rows, compare the choices instead, never the rows.
