# Checks a person has decided on

Every check can be turned off, and every row can be ignored: checks draw attention, they never stop the drawing
([product.md](product.md)). What each row means is in [../user/checks.md](../user/checks.md).

## What makes a finding the same finding

A **finding** is a check, the objects it is about and the facts it reports.

- **Check**: its kind (`joins-potentials`).
- **Objects**: their internal IDs, never a tag, a page, a place or the row's words. Renaming a device or a location,
  renumbering a page and moving a symbol leave the finding the same. Where one object can have the same check twice,
  which one is part of it: the end of a line, the pole, the fuse.
- **Facts**: what the row says apart from the names of objects: a potential (by its ID), a wire number, a core label, a
  size, a count, a figure as it is shown. A third potential joined, a fourth wire on a point, or 320 W become 340 W is
  another finding.

A text a check does not declare as an object's name counts as a fact, so a slip in a check brings a row back and never
hides one.

## Ignoring

- The project holds each ignored finding with its reason. A row is ignored while its finding equals one held.
- When the facts change the row is back. The old ignore then matches nothing; should the facts return to exactly what was
  ignored, so does the ignore.
- Deleting an object the finding names removes the ignore in the same transaction, so one Undo brings both back.
- A count row (`12 nets have no number`) is about the project and its count: at another count it is back. Turning the
  check off is the way to be rid of it.

## Turning a check off

- The project's choice stands over the company standard's, and that over on.
- A check that is off makes no row at all, ignored or not. The ignores stay, for when it is on again.
- The switches are listed from the checks' own table (`CheckKind::ALL`), so a check cannot be added without one.

## A release

A release counts and lists the rows left, and its record (the revision, the manifest and `checks.csv`) says how many
rows were ignored and which checks were off, so nobody takes a short list for a clean one.
