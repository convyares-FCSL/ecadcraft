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

## What a row is on

- The lists' Checks column, the panels, the counts over the lists and the Checks screen ask one thing: which open rows are on
  this object. A list or a panel has no check of its own; a remark that is not a row is said as a state, never as a check.
- A row is on the object it points at, the objects its sentence names and the page it is on; a row of a net is on every wire
  and connection point of the net.
- A row that counts over the project is on each thing it counts. What it counts is held by id beside its words and is no part
  of the finding, so an ignore still holds for the count. A row at one object is on that object, whatever number it gives.
- What no list shows on its own (a loose part, a cable type, a built-in symbol) is counted and has no mark.
- A tick is the answer "looked at, nothing found". Where all of a row's wires and points are on pages with checks off, there is
  no answer.

## A stored value that cannot be used

- What a field can hold is settled by its type, so a file with anything else in it does not decode and opens as damaged.
  A choice or a switch holding an unknown word opens the project read-only.
- What is left is a row, never only a fallback: text ECAD does not read under a key it knows, a number past its limits, and an
  id of something a merge removed. The row names the object, the field and the value, and says what is used instead.
- A blank is no value, so it is never a row.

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

## Leaving a potential out

- A potential is checked unless its **Check** is cleared. The checks on supplies and joins (short circuits, voltage, volt
  drop, what feeds it) then read it as a potential nobody named.
- A row about two potentials needs both to be checked: one left out is enough to silence it. Two that are checked, joined
  through one that is not, are still a row.
- A short circuit or dead end at a device has no row when its net carries a potential left out, nor has a motor's voltage
  there, nor the volt drop of a wire or cable on it. The figure is still worked out and shown.

## A release

A release counts and lists the rows left, and its record (the revision, the manifest and `checks.csv`) says how many
rows were ignored, which checks were off and which potentials were left out, so nobody takes a short list for a clean one.
