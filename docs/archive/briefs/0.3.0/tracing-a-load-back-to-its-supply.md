Historical record (2026-12-25). Not current; see [user/circuits.md](../../../user/circuits.md).

# Tracing a load back to its supply

Roadmap rows: CHK-14, WIR-69.

CHK-14: tracing a load's supply back goes on by contact pairs, which is wrong for two things: from way 2 of a fuse bank it must go to the bank's own feed, not to way 1; and from a
fuse terminal to that terminal's own other side, not to terminal 1. What a symbol joins inside is data on the symbol: use it, never a guess from numbers or names.
WIR-69: a cable that goes out to a contact and comes back through the same cable may have its volt drop counted twice in the drop from the supply. First show it with a
test on a small project (one cable out and back to a push button, one load, worked by hand in the test's comment). If it is right already, keep the test and say so.
