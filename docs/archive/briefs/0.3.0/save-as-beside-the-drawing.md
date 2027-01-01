Historical record (2026-12-26). Not current; see [design/saving.md](../../../design/saving.md), [user/saving.md](../../../user/saving.md).

# Save As works beside the drawing

Roadmap rows: FIL-46, PLC-43.

One item.
Today the copy is made on the window's own thread and waits for the disk many times: 3 s for a 130 MB project, 45 s for a damaged one of 2 MB on a busy disk.
What a person gets: Save As, choose the name, and drawing goes on at once. The bottom bar says `Copying to <name>…`, then `Saved as <name>`.

1. Measure and say where the time goes first (many waits for the disk, or the copy itself), on a large project from ecad-bench and on a damaged one.
2. The copy runs on its own thread, to a temporary file beside the target; ONE wait for the disk when it is whole; then the rename. Another program never sees half a file.
3. What is drawn while it copies belongs to the NEW file; the old one stays as it was when Save As was pressed (docs/user/projects.md says so). Hold those changes the way unsaved ones are held today, put them in the new file when it is there, then autosave as usual. A crash in between loses nothing: they are in the journal, which must name the right file. Read how saving is designed (docs/design, "Saving") before choosing.
4. Fails (disk full, no right to write, folder gone): the window stays on the old file with every change, and says why in plain words. Nothing half made is left behind.
5. Closing the window, opening another project, or a second Save As while one copies: it finishes first, with what it waits for on the screen; no lost work, no second copy at once.
6. The agent's command answers when the copy is whole, as now.
Tests first, failing: the window answers during a slow copy (a copy held back by the test, not by the clock); a change made during the copy is in the new file and not in the old; a failed copy; a close during it. Then the file and shell modules once.
Docs: docs/user/projects.md in the same commit. Report: times before and after, what the window did meanwhile.
