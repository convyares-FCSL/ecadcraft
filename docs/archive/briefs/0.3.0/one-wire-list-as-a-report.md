Historical record (2026-12-26). Not current; see [user/reports.md](../../../user/reports.md), [design/lists.md](../../../design/lists.md).

# The report generator, step 1: one wire list

Roadmap rows: REP-10.

What to build, in commits that each build and pass:

1. The stored object **report**, with create, change and delete ops, its merge by field, its History words and the inspector's Raw and Readable views with a test. Built as output sets are (REP-6), in the same places. Ready-made reports are the same record, shipped filled in; the project stores one only once it is changed. Fields are typed: an enum for what it lists, for a column and for a test; never a free string read later.
2. The wire list reads from it everywhere: the screen's rows, its page, CSV, Excel and the file a release writes give the same columns, rows and order. Its old settings and its own page kind go; no reading of old files (nobody has any). Demo and starter project moved over.
3. Where, filter, sort and group work by command, for agents too (with their rows in generic_commands_contracts.rs). A page says under its title what it covers ("+CP1 and all in it. Size is 0.75. 64 of 212 wires").
4. The owner's answer to question 1: a cabinet's wire list holds the wires with BOTH ends in it. Wires between two cabinets that are in no cable are a ready-made report of their own, offered only when it has rows. Cable cores stay on the cable lists. The check for such wires (CHK-37) uses the same function for "the cabinet of this device", found where Heat and the roll-up find it: there is no second.
5. From REP-14, here for the wire list: sheet marks (each sheet says which it is of how many), a group kept together on one sheet where it fits.
Faults found while designing it: the wire list page exports other columns than the page shows; columns hidden on screen are still exported; reports.md says there is no XLSX export (there is); Fuses is missing from Add to project.
On screen only what must change in this step: the Report picker, Where, Filter and Group of the head row are step 2. No greyed button added.
Speed: time the wire list on the large project before and after, open and after one edit; O(n) for the list, only changed rows after an edit.
