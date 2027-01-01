Historical record (2026-12-27). Not current; see [user/reports.md](../../../user/reports.md), [user/connectors.md](../../../user/connectors.md).

# The report generator, step 5: the connector plan

Roadmap rows: REP-10.

The shape of steps 1 to 4 is kept: one file for each list, and no second way.

- Step 5 and step 6 as the design lists them: the connector plan (one table, the pin in the middle), devices, terminals and the PLC lists as reports, for their page, CSV, Excel and a release, with Add to project and Update page. The old page kinds, their settings and commands go.
- The Properties card beside a list (`app/src/reports/detail.rs`) shows the fixed text of REPORTS[k].grouped, such as "Location or part". It says the list's real grouping and sorting for every list.
- WIR-89: a cable type's manufacturer, part number and supplier are the ones its cables agree on, and it says when they differ.
