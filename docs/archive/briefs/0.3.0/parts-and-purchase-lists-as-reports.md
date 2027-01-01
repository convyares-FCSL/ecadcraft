Historical record (2026-12-26). Not current; see [user/reports.md](../../../user/reports.md), [design/bom.md](../../../design/bom.md).

# The report generator, step 4: the parts list and the purchase list

Roadmap rows: REP-10.

Steps 1 to 3 are built (`reports/to_page.rs`, `reports/report_choices.rs`, the commands `report`, `reportremove`, `newpage`): build on them, copy nothing.

1. **BOM** (Devices > Parts list; the BOM page): its page, CSV, Excel and release file are one report, with **Add to project**, **Update page**, the note beside the list and Properties on the page. The ready-made one shows what today's page shows. The old page kind and `bomsetup`'s settings for it go, with no reading of old files.
2. **Purchase list**, ready made: one row per part, no device column unless ticked on, group None, Manufacturer, Supplier, Location or Function in one picker. A part in two groups has a row in each with the quantity that belongs there; with None one row with the total. Two values typed for one part: a row under each when grouped by it, `?` in the cell when not.
3. Typing a part's field on a purchase list row (any field, the supplier no different from the others) writes it on every device with that part, one undo step. Nothing moves off the device and no field has a rule of its own.
Field names from docs/reference/fields.md. A blank is a blank, never a nag.
NOT here: connectors, devices, terminals, PLC lists (steps 5 and 6), which reports a release writes (step 7), the catalogue (0.4.0), WIR-88 and WIR-89.
Speed: an edit on the large project no slower with both pages in the book; before and after in release, best of five; also typing a supplier on a row whose part 500 devices have.
