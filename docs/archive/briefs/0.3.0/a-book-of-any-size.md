Historical record (2026-12-26). Not current; see [user/publish.md](../../../user/publish.md), [user/releases.md](../../../user/releases.md).

# A book of any size prints, names in a release, and DRAFT

Roadmap rows: REP-28, REP-3, REP-9.

REP-28, first: a book of any size prints. The large bench project (500 full pages) is refused today with "The pages hold more than one PDF can". Find the limit that refuses it and why it is there; a PDF can hold far more. Best: pages are
 written one after another to the file, so memory stays about that of a page and there is no limit to meet; volumes only where the project asks for them (256 sheets today: say what sets that, and keep its links working across a volume or say
 they don't). Give time, memory and size for 100 and 500 pages, before and after, with a normal program. Same input, same bytes.
REP-3 (owner's words): "when you release you fill in drawn, checked, approved and their dates, printed in the title block"; no list of people in the project, nothing blocked. In the release dialog: three rows, name and date, each
 may stay blank; the last release's names are offered. They belong to the revision, so an old revision prints its own. Title block fields for each: name and date (docs/reference/fields.md gets the words). A company standard's title block that
 has the text fields of today shows them.
REP-9: a DRAFT watermark on pages not released (a project setting, on or off, its text can be changed), a print date in the footer (off by default), on screen as in print, in the PDF as text. The watermark lies under the drawing, light, and
 never hides a line. With a print date the same input no longer gives the same bytes: the date goes in as a value, so tests fix it.
