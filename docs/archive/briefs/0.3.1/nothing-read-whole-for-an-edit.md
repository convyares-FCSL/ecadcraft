Historical record (2026-12-29). Not current; see [design/checks.md](../../../design/checks.md).

# Nothing read through whole for a wiring edit

Roadmap rows: CHK-40.

1. The returns are kept by the circuit or area they belong to, and an edit works out those it reaches. Only the potentials an edit touches are attached again. The list of sources is read by an index (by net, by device), not through whole 25 times. The nets, devices and wires are not walked whole for one edit.
2. The temperatures: only the enclosures an edit reaches, from devices kept by enclosure.
3. A small change of a plain kept total (a sum, a count) is made by the difference, not by adding all up again.
4. What may still go through the whole project: settings, a standard, a style, a changed symbol, sources that feed each other.
5. The proof is by count, not time: a test counts what is READ (sources, nets, devices, wires, returns, enclosures) for a wire drawn, moved, deleted and split, a device placed, changed and deleted, at 40 and at 400 devices, and asks for the same number, give or take a few. It fails on the code as it is now.
6. The random test stays the judge of right and wrong. A kept index gets the same check against a fresh one in verify mode as the others have.
7. `ecad-bench`'s made projects get sources (an incoming supply, breakers, a 24 V supply, loads), so that its power steps show this. Keep the figures of its other steps comparable: a project kind or a flag of its own, not a change of the existing ones.
8. Correct before fast: where you can't show that the kept answer is right, work it out whole and say so.
