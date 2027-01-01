Historical record (2026-12-26). Not current; see [user/reports.md](../../../user/reports.md).

# The report generator, step 3: the cable and type lists

Roadmap rows: REP-10.

Steps 1 and 2 are built for the wire list and the wires between cabinets: `ecad-app/src/reports/to_page.rs`, `reports/report_choices.rs`, the commands `report`, `reportremove`, `newpage`. Read them first; build on them, copy nothing.

Build, one commit for each list, each building and passing:

1. **What names WireColumn becomes general.** `Pages::sync`, `params` and `ToPage` know only the wire list's columns. Make the smallest change that lets another list give its columns, its rows and its groups (a trait or a type parameter, compile-time; no match on a list's name at run time, no table of closures nobody needs). Nothing to see changes.
2. **Cables** (Wiring > Cables; the page Cable schedule). Its cores are a list of their own data in the record (cable cores): what the page shows of cores today it still shows.
3. **Cable types.**
4. **Wire types.**
5. **Fuses.**
For each: the page, CSV, Excel and the release file show the same columns, rows and order; the ready-made report shows what the page shows today, so an untouched book looks the same (hold a picture before and after against each other); **Add to project**, **Update page**, the note beside the list and Properties on the page, as for wires. The old page kind and the old column settings of that list go, with no reading of old files: there are no users before 0.5.0.
What a cable list needs for the site: grouped by location, and "to be ordered" by type with the lengths added up, as today. A sum in a group's heading stays where today's page has one; no new sums.
Location: a cabinet's cable list holds the cables with an end in it. A cable between two cabinets is on both lists.
Lengths: in the project's unit. A field is called as docs/reference/fields.md calls it.

NOT in this step: parts and the BOM (step 4), connectors, devices, terminals, PLC channels, keeping a report for other projects (0.4.0), the list of what a release writes (step 7).
Speed: an edit on the large project is not slower with a page of each list in the book. A report is worked out only when something reads it.
