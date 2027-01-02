Historical record (2026-12-27). Not current; see [reference/fields.md](../../../reference/fields.md), [design/history.md](../../../design/history.md).

# A terminal's number off its wire, and two things said as data

Roadmap rows: TOOL-13, TOOL-14.

1. **A terminal's number under its own wire.** In print the number "1" of the left terminals stands on the wire that leaves to the right; the right-hand ones are fine. DRW-21 made tags keep clear (docs/user on labels): a number of a terminal or a pin keeps off a wire of its own symbol too, on any side, on screen, in print, PDF and DXF, by the same one code. A text placed by hand stays. The pinned pictures may change: look at each one that does.
2. **TOOL-13**: docs/reference/fields.md lists every stored field and the settled words, and a test keeps the two together, so that a new field without a line fails. Fill the missing objects, right the wrong lines. The words in it are settled by the owner: never change a settled word.
3. **TOOL-14**: a Restore or a merge is known in the history by a kind of its own, not by the words of its label (`writes_a_difference`). Data, not inference. No support for older files: the record holds the kind; version stays 13. Undo, compare, merge, and the inspector's Raw and Readable views as before, with a test.
