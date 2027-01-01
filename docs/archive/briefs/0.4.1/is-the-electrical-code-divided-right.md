Historical record (2026-12-31). Not current; see [design/electrical-modules.md](../../../design/electrical-modules.md).

# Is the electrical code divided by the right subjects?

Roadmap rows: TOOL-68.

**The question, from the owner:** the trouble was not the count alone but the logical split; is that fixed? `crates/ecad-electrical` is 176,000 lines, the largest part of an electrical CAD. The owner is an electrical engineer first: judge the subjects as an engineer who draws and builds panels would name them, then as a software architect.

**Do it in this order, so that the plan does not lead you:**

1. WITHOUT opening `docs/design/electrical-modules.md`: read the crate (each folder's mod.rs, its public functions and types, its largest files; its tests for what it promises) and `crates/ecad-model`'s objects. Write down how you would divide it today: the subjects, for each one sentence of what it is responsible for, what it offers the others, what it may never know. Say which ties between subjects are real in electrical work (a wire's size and what feeds it) and which come from how the code grew.
2. Then read `docs/design/electrical-modules.md` (six layers; steps 1 to 4 built; 5 to 7 to come) and `tools/xtask/src/electrical_layers.rs`. Compare: where does the plan agree, where would it cement a wrong division, what does it not see? Most of all Drawing (47,000 lines, 88 files that would still all reach each other): should it be parts of its own, and which?
3. Look for the same thing done in several subjects in different ways, and one file holding two subjects. Name the file and lines.

**Known:** the drawings of the built-in symbols leave the crate for text files; the crate `ecad-library` is agreed; US and company libraries come later; simulation reads the circuits from here; no traits only to turn an arrow round; a crate for each feature was looked at and turned down, but you may disagree with reasons.
