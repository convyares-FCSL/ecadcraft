Historical record (2026-12-26). Not current; see [user/checks.md](../../../user/checks.md), [user/circuits.md](../../../user/circuits.md).

# Volt drop from the supply to the load

Roadmap rows: DRW-37, PLC-41, DRW-36, CHK-29, CHK-25.

1. DRW-37, as its row says: the missing French and German words, one id for each word, and the four language tests green. French and German are drafts nobody has checked: keep them marked so.
3. DRW-36, as its row says: the swatches print in colour in a colour print, and stay readable in a black and white one. Read the PDF back in the test.
4. CHK-29, agreed by the owner: the volt drop from the supply to the load, every wire and cable on the way added up, against a limit of its own, 5 % unless changed, beside the limit for one cable in Defaults. The figure is the one shown today as **From the supply**: one
   calculation, not a second. One row for each load over the limit, naming the load, the total, and the part of the way that drops most; not a row for every wire on the way. Where a length or a load is missing the row says "at least". It can be turned off and ignored like any other. Its Help topic
   has a worked example of three lengths at 4 % that each pass while the load is 12 % down. It adds nothing to the time of an edit: checks run after, changed rows only.
5. CHK-25 part 4 of [a topic in Help for every check](a-help-topic-for-every-check.md): the last five groups, the same form as docs/user/checks/ratings.md, and the guard that every check kind has a topic (no list of exceptions).
