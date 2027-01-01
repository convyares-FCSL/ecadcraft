Historical record (2026-12-29). Not current; see [design/checks.md](../../../design/checks.md).

# Power after a wire is drawn, moved or deleted

Roadmap rows: CHK-40.

- A wire drawn, moved or deleted works out only the circuits at its two ends, joined or split; a wired device deleted with its wires, and one made another type, the same; a point's role too.
- The count test of the first part grows by these edits: the same number at 40 and at 400 devices. It fails on them now.
- The random test (kept equals a full working-out after every edit and undo) gets wires drawn, deleted, split by a symbol placed on them (DRW-41), and an enclosure with heat in it.
- The list of sources, the returns and the enclosure's temperatures: look what each costs for one edit. Local where that is plain; where a pass over the sources stays, say in Today how much it is by count, and why.
- Sources that feed each other, and a change of project settings, may work out the whole project: rare. Say so in Today.
- Correctness over speed: where you can't show that the kept answer is right, work it out whole.
- The work is done when drawing and wiring one device in a large project no longer grows with the project.
