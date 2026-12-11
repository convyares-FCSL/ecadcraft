## Reports as pages

- PgUp and PgDn step through a report's sheets, then to the page before or after.
- Each sheet of a report is a page of the book in Print Book and DXF: its own number (`401`) prints or exports just that sheet, and a range runs over sheets (`400-402`).
- A report sheet holds as many rows as fit above its title block: a taller title block moves rows to the next sheet instead of cutting them off.
- Contents lists every sheet of a report on a line of its own, by its own number.
- When a report grows onto another page's number, Checks names both pages and offers Renumber pages; nothing is renumbered by itself.
