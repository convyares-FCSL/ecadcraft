# Saving

ECAD keeps every change you make. This guide says how your work is kept and how to get back to an earlier state.
Closing without saving is never the way to undo something.

## How your work is kept

- **Save** (Ctrl+S) writes your changes into the project's `.ecad` file. The bottom bar shows
  **Unsaved changes (n)** until you do.
- While you work, every change also goes into a **recovery journal** beside the file, a few at a time. If ECAD
  stops without saving (a crash, a power cut), the next open offers the changes back
  ([Recovering unsaved work](recovery.md)).
- The file keeps the whole history of the project, not only its last state.

## Getting back to an earlier state

- **Undo** (Ctrl+Z) takes back the last change, and Redo (Ctrl+Y) brings it again. Undo still works after you
  close the project and open it again. It stops at the new project: its creation is never taken back.
- **Restore** in History makes the project as it was at a change or checkpoint you select. It is one new step, so
  Undo takes it back ([History](history.md)).
- **A branch** is a place to try something without touching the main work: make one in History, and merge it or
  leave it ([History](history.md), "Work on a branch").
- **Show** in History opens an earlier state read-only, to look without changing anything.

## A copy

**Save As…** writes a copy of the project under a new name, with its full history.
