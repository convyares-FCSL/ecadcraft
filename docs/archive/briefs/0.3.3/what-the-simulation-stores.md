Historical record (2026-12-30). Not current; see [user/simulation.md](../../../user/simulation.md), [user/power.md](../../../user/power.md), [reference/file-format.md](../../../reference/file-format.md).

# What the simulation needs, stored

Tests are an asset of the project; runs are never stored.

What is stored is written in `docs/design` first:

1. **Symbol, part and device.** Typed: a kind is an enum, never a text guessed at. "Nobody has said it" is kept apart from "passthrough". Looked up device, then part, then symbol. Points by their key. Each thing once: where the project has a value today (rated current, curve, pole kind, sensor signal, what a supply gives), it is used and not stored again. The built-in symbols' kinds move from the table in the program onto the symbols; the table goes.
2. **Give it a kind… stores.** The simulation's form writes to the symbol of the project, in one undoable step, instead of to the computer; what the computer kept is not carried over. Agents have the same by command.
3. **States of a symbol,** stored and checked (no two states of one function hold at once); drawn while a simulation runs if that is little work, else said in the roadmap as left for SIM-2. No builder now.
4. **Add to project (SIM-7).** A test and the shared setup are items of their own in the file, as images are; the ledger holds the name, the hash and what it is. Add, save a changed one, take out: one transaction each; undo and older revisions find the test they had; Clean up removes what nothing links to. The JSON is `ecad-tests/1`, checked before it is taken in, unknown fields refused; things by ID, an ID not found is said and never replaced in silence. Merge: which of two, or both under two names. The inspector's Raw and Readable views show it. A run, a click, a fault or a result is never stored.
5. **WIR-97** as its row says: **New potential** adds its row at once, name ready to type; its panel takes typing; kinds beyond line, return and earth. Write the list of kinds in `docs/design` first, from what the checks and the simulation tell apart, with Custom last; no kind is guessed from a name without saying so.
- An edit records only what changed. No edit and no frame costs more with the size of the project.
