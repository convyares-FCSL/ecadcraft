Historical record (2026-12-26). Not current; see [user/reports.md](../../../user/reports.md).

# The report generator: a design on paper first

Roadmap rows: REP-10.

The owner is an electrical engineer who draws real panels. They want: choose data (devices, parts, wires, cables, terminals, connectors, PLC channels), columns, headings, filter, sort and group, for one location or rolled up a level, and make a page of it. A connector plan is one of its ready-made ones. Their rules: help, never hinder; keep it lean; each thing stored once; one definition of a report used by the screen list, the page in the book and the CSV or Excel; built-in reports are the same thing with settings already filled in, not a second kind.
Say, in this order, in plain words, 3 pages at most:

1. What someone building or drawing a panel gets, with three real examples (a wiring list for one cabinet sorted by device; a connector plan; a purchase list by supplier).
2. The screen: where it is, what each part is, what a click does. A rough drawing in text. It should be the lists people know with more to choose, not a new form to learn.
3. What is stored in the project, as fields. What of today's report code it uses as it is, what it replaces and what goes.
4. The steps to build it, each useful by itself, small enough for one worker each.
5. The questions only the owner can answer: five at most, each with the options, what each costs, and a recommendation.
