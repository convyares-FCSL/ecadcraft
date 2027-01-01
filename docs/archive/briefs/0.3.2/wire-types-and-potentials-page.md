Historical record (2026-12-29). Not current; see [design/wires.md](../../../design/wires.md), [design/nets.md](../../../design/nets.md).

# The page on what a wire type and a potential each hold

Roadmap rows: WIR-106.

One page of words, no code. The owner, an electrical engineer, reads it and says yes or changes it. WIR-96 (0.3.2) and the wire rows of 0.3.3 are built on it.

It is made from the design pages on nets, cables, defaults and fields, and from what the code holds today for a wire type, a potential, a wire and a cable's core, and which calculation or check reads which figure.

The page, two sides of A4 at most, plain words, UK English:

1. In five lines: what each is, in the engineer's terms.
2. Two tables: the fields of a potential, the fields of a wire type (and of its sizes). Each: what it is, an example, today or new.
3. Which one wins: potential, wire type, wire, cable core. One worked example of 24 V DC control wiring and one of a three-phase motor feed, with real figures.
4. Which calculation and check reads which figure (from the code, with what changes).
5. What the person sees: what picking a potential in Multi-wire or Wire sets, and what a wire changed by hand shows.
6. What goes away from today, and what the stored record needs (one version move, in 0.3.2 or 0.3.3; no conversion of older files).
7. Decisions for the owner: only those the row and the picture leave open, numbered 1, 2, 3, at most five. Each: one line of background, the options with their cost, your recommendation.

What is already settled in the row or the picture is not asked again: size first, colours as options, every figure kept with its size, colour read by no calculation, no silent guess, a blank value gives no result and never a nag. Where the code and the row disagree, say so. Unknown is written as unknown.
