Historical record (2026-12-25). Not current; see [user/labels.md](../../../user/labels.md), [user/reports.md](../../../user/reports.md).

# Labels for the ferrule and label printer

Roadmap rows: REP-13.

REP-13: labels exported for wires, terminals and devices, for the ferrule and label printer. The label programs of the usual makers read a CSV with one label a row, so that is what we write; no maker's own format.
Who uses it: the person building the panel, who prints everything once and wants no spare and none missing.
 - Reports > **Labels**: tick what to export (Wires, Cable cores, Cables, Terminals, Terminal strips, Devices), for the whole project or one location; it shows how many labels each gives. One file for each kind.
 - Wires: one label for each END, so two for a wire, in the order a person wires (by location, then device, then connection point). Columns: Label (the wire number as it is printed on the page), This end, Other end, Size,
   Colour, Location. Whether a label shows the number alone or number and this end's target is a choice.
 - Cable cores: each end likewise. Cables: one label for each end (tag, type, from, to). Terminals: one for each terminal in strip order, levels as the terminal plan names them. Strips and devices: one each,
   the tag as the project shows it (with or without location and function, by the project's setting).
 - A quantity column (default 1). A wire with no number is not left out silently: the count says how many have none.
 - Every row stays plain text that a spreadsheet can't run (the existing CSV writer has the rule: use it). UTF-8 with the BOM the other exports use.
 - As one command as well, which gives the rows; an agent can read them (files stay the person's).
 - It uses the lists that exist (Wires, Cables, Terminals, Devices): no second way of working anything out.
 - Guide: docs/user/reports.md, or a page of its own if long.
