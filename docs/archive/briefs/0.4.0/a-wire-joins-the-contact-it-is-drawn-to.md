Historical record (2026-12-31). Not current; see [user/wires.md](../../../user/wires.md), [design/wires.md](../../../design/wires.md).

# A wire joins the contact it is drawn to

Roadmap rows: WIR-116.

**1. WIR-116, a commit of its own.** On a button listing `21/22 NC, 11/12 NC` the second block's points also stand at the first block, so a wire drawn to 21 can land on 11 (by id, 3 of 5 tries). `shown_by` in `crates/ecad-model/src/connectivity/derive.rs`: a symbol that lists no points shows every point of its device whose key its definition has, also those another symbol shows.

- First a failing test through the commands a person uses: place, wire, read the nets; many ids, so that chance does not pass it. Also undo and redo, copy and paste, a device on two pages, drag of either block, delete of the first block, delete of the second.
- Then the cause. Which symbol shows which point is to be known from what is stored, never found out by the numbers. Weigh two ways and take the simpler that is right: (a) a symbol gets its points listed whenever its device has a second symbol, in the command that makes the second or changes the numbers; (b) `shown_by` leaves out a point that another symbol of the device lists. Look at every caller of `shown_by` and at every place that makes a symbol without points. A device of one symbol must not grow in the file for nothing.
- Projects that have it already: what does a drawing look like in which a wire landed wrongly, and does it come right when opened, or does a check tell it? No old-format code (nothing before 0.5.0 needs it), but say what a person with a 0.3.4 project sees.
**2. Two contact blocks marked alike** (`1/2 NC, 1/2 NC`, an emergency stop), a second commit. The trace (`circuits/trace.rs`, `contact_points`) joins both by number, so each breaker is told the load of both, and `contact-bypassed` can appear falsely. It is to read a contact by the points of its symbol, as the drawn reading does. Only this: safety relays, power supplies, copies and breakers wait, as they raise the loads of existing projects. If it can't be done small, stop and say so.
The known differences that go vanish from `apps/ecad-mcp/tests/all/references/poles.rs`.
Docs: guide, What's new ("A wire always joins the contact it is drawn to"), the roadmap's rows.
