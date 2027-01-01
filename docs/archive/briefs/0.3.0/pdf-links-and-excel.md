Historical record (2026-12-26). Not current; see [user/publish.md](../../../user/publish.md), [user/reports.md](../../../user/reports.md).

# A PDF with bookmarks and links, and lists to Excel

Roadmap rows: REP-8, REP-12.

REP-8: the PDF has bookmarks and references you can click.
 - Bookmarks follow the page tree: folders, then pages by number and title. Page labels in the PDF are the project's page numbers.
 - Clickable: every reference that names a place: a continuation arrow, a contact's or coil's cross reference (2/B1), a report row's page, the index of pages. It goes to the page, and to the spot where the zone or symbol is known.
 - A device's Datasheet, where it has one, from its tag in the parts list. Only http and https, through WebAddress.
 - The PDF writer we have; no new dependency without the owner. Same input gives the same bytes. Text stays text.
 - Size and time before and after on the large bench project; a rise of more than a few per cent is reported.
REP-12: any list exports to Excel (.xlsx) beside CSV: the same columns and rows as the list or report shows, its header row frozen and with filters, numbers as numbers with their unit in the heading, text as text (so '-K01' needs no
 apostrophe and nothing can run as a formula), one sheet for each report when several are exported.
 - An .xlsx is a zip of small XML files; a new dependency for it is the owner's decision.
