Historical record (2026-12-26). Not current; see [user/history.md](../../../user/history.md), [user/publish.md](../../../user/publish.md), [design/history.md](../../../design/history.md).

# A merge never loses a field in silence

Roadmap rows: FIL-43, REP-6, REP-18.

FIL-43: a merge must never lose a field without saying so.
 - A failing test first, on the demo project: one branch sets a description, the other a supplier; then the same for a cable's length and part, accessories, and both sides changing the SAME field.
 - Go through EVERY `#[merge(skip)]` in the model, not these two only. For each: what is lost today, and what the merge should do. One side changed it: that value. Both changed it, differently: a conflict the person settles, as for other fields. A list (accessories)
   merges item by item. Something worked out from the rest may stay skipped, with the reason in its comment.
 - A guard so it can't come back: a test that makes a merge of every record with every field changed on one side, and finds no field back at its default or at the old value; or a derive that refuses `skip` without a reason.
 - No other format change.
Wire clouds: **Cloud what changed** draws a cloud along the whole route of a changed wire, which reads as a second drawing. A changed or removed wire is clouded at its ends only, joined with the device's cloud there where one is; a wire whose number
 or text changed, round that text. Never a cloud longer than the thing a person has to look at. Picture before and after (the demo's page 1).
REP-6: output sets as its row says: New set, Duplicate, rename, delete; each keeps its pages, format, paper, colour, watermark, layers and release choice. A set lives in the project. Publish starts with the last one used. The greyed Sets group on Publish's ribbon wakes
 up.
REP-18: as its row says. Read back in the test: every symbol's tag is an attribute; with explode on, no block is left.
