Historical record (2026-12-30). Not current; see [design/electrical-modules.md](../../../design/electrical-modules.md).

# How the electrical crate is untangled: the plan

Roadmap rows: TOOL-51.

1. **As it is, measured:** the modules, their size, which uses which, the circle, and the few uses that close it.
2. **As it should be:** layers in one order, what each may use; what becomes a crate of its own and why (a gain in build time, in what a change can reach, or for the libraries of 0.5.0), and what stays together because parting it gains nothing. No crate for its own sake.
3. **The way there:** steps that each compile, pass the tests and can be joined alone, moves first, then the few real changes, with what each costs and gains. Mark those that clash with work in hand: the simulation, the PLC link, and the symbol library to come.
4. **The check that keeps it so:** a rule in `cargo xtask layers`, with a list of what is still allowed that can only get shorter.
5. What you would not do, and why. What needs the owner's word, if anything.
