Historical record (2026-12-25). Not current; see [user/checks.md](../../../user/checks.md), [user/power.md](../../../user/power.md), [user/circuits.md](../../../user/circuits.md).

# A conductor is sized for what is upstream

Roadmap rows: CHK-23, CHK-24, CHK-21.

These are the rules the owner agreed as the electrical engineer.
CHK-23. One rule: a conductor is sized for what is UPSTREAM. With no protective device upstream, the source on the page gives the current:
 - Transformer: its rated secondary current (from its rated power and secondary voltage and phases, or typed), in full, NO exception whatever follows: it can feed a short with many times its rating. The
   "no protective device upstream" note also stays, as the transformer limits nothing.
 - DC power supply: its output current. "24V-01 carries 3 A; -G01 is 20 A" as built.
 - The ONE exception, DC power supply only (a switched-mode supply limits its own current), and only when all hold: everything the conductor feeds, through terminals and branches, is a protective device
   (breaker, fuse, a channel of an electronic circuit protector) with a known In; it is a panel wire within the supply's own location, not a cable core, and no part of the way leaves it. Its length plays no part (owner): no setting, no limit. Then its limit is the sum of those In, never more than the output current. Never silent: one NOTE per supply, "Wires from -G01 are sized
   for the breakers they feed, 12 A together, not for its 40 A output; keep them short." Below that sum it is the usual error, naming them. Ordinary check: can be turned off and ignored.
 - Any of the conditions fails: the output current, as an error.
 - Find out how the library and the model hold an electronic circuit protector; if they have none, say so.
 - Conductors in parallel between the same two places share the limit: by resistance when size and length are known for all, equally when not, and the row says it was taken as equal.
 - The return (0V) side is not judged by this. Volt drop is not touched.
CHK-24: Incoming supply (Wiring > Potentials, Settings, the setdefault key, the standard) gets **Protected at**, a current, blank by default. Every wire and cable fed by the incoming supply, up to the first
 protective device drawn, is judged by it in full: nothing downstream reduces it. A drawn main breaker takes over from there on. Blank: what happens today, no new row. A potential with a supply of its
 own (typed in its row) can have its own Protected at. It is a new stored value: name the key.
Tests by hand-worked cases, one per line above. Speed: one walk per supply, not one per wire.
