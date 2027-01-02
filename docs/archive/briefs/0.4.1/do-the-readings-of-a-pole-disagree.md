Historical record (2026-12-31). Not current; see [design/electrical-modules.md](../../../design/electrical-modules.md).

# Do the readings of a pole or a contact ever disagree?

Roadmap rows: TOOL-70.

**The question:** which points of a device make a pole or a contact is worked out in five places in `crates/ecad-electrical/src`: `symbols/poles.rs` (`usual`), `circuits/trace.rs` (`across_pole`, `contact_points`), `checks/miswired.rs` (`poles`), `references/devices/classify.rs` (`contacts`). They read different evidence: marked sides, numbers, the drawn symbol. See also how `ecad-simulation` reads it (`read/devices`).

1. Say for each, in one line, what it reads, what it is for, and who asks it.
2. Write one test that puts the same devices to all of them and compares, where they answer the same question: every built-in symbol, the demo's devices, and made-up ones that are likely to part them (numbers that don't pair, points with the same label in two contact blocks, a line side and a load side marked against the numbers, change-over contacts, a breaker with an auxiliary contact, 1, 2, 3 and 4 poles, a device drawn on two pages, a symbol of the user's own with names in place of numbers).
3. For each difference: which device, what each says, what a person sees of it (a wrong check? a circuit traced wrongly? a wrong reference?), and which is right for an electrician. A difference that is meant is said to be so.
**Change no rule.** The tests that agree are committed. A difference stands in the test as a list of known ones, each with its reason, so that the test passes and shows them.

4. Propose: what the one answer should be and what each caller would then ask.
