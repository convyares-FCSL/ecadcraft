Historical record (2026-12-29). Not current; see [user/wires.md](../../../user/wires.md), [design/wires.md](../../../design/wires.md).

# The question before a potential's wires change

Roadmap rows: WIR-106.

1. **The question.** Wherever a person changes a potential's wire type, colour, size or look on screen, and wires follow it, one question comes first: "24V: 40 wires on 6 pages change from 0.5 to 0.75 mm². 3 set by hand stay. Are you sure?" with **Yes** and **No**. No leaves everything as it was. No wire that would change: no question. Several parts changed at once are one question. It uses the app's existing question dialog, not a new one. The numbers come from the same rule that does the change (`wires/given.rs`, `Rewired`), so they can't differ from what happens; wires fed through a breaker, fuse or contact are counted too. A command, also an agent's, asks nothing and answers with the same numbers. One Undo takes the change back.
   Where a screen has no such control yet, don't build the control: parts of the screens are the next brief. Put the question where the change is made, so that the next screens get it without asking for it themselves.
2. **A control potential behind a contact.**  Answer 8 in brief wires-1 (24 V behind a safety relay: volts, no **Fed by**, something drawn leads to it, so no source) is built. Find out whether anything is left: if the load list, the checks, volt drop and "which wire wins" all treat it by the one rule, add the test that is missing and take the words out of the roadmap row; if not, mend what differs. Guess nothing: if the rule itself is unclear, say what and stop there.
3. **DRW-60:** Grab and Move take a reference arrow's wire along, as they do a symbol's. Use what they do for a symbol and what Scoot does for an arrow; no third way. The random test in `wires/kept_order.rs` then moves arrows with Grab and Move too.
4. **Tidy wires and Grab** no longer need to hold a junction to its half of the line (`grab::to_first`): the wires are kept while the lines meet the same. Take the limit and the untrue message out, and what only they used. A test that expected that wording now tests that the wires stay the same; keep it as strict as it was.

- **Cost:** counting for the question reaches the potential's own wires only. A counted test on a small project, no clock. A wire edit gets no slower.
