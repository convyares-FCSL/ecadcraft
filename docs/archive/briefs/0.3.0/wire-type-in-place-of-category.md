Historical record (2026-12-25). Not current; see [reference/glossary.md](../../../reference/glossary.md), [reference/fields.md](../../../reference/fields.md), [design/wires.md](../../../design/wires.md).

# "Wire type" everywhere, "category" nowhere

Roadmap rows: WIR-28.

What a person, an agent and the file call a wire's category is its **wire type**: screens, lists, checks, CSV columns, command names, keys, answers, the .ecad file's keys, Rust
names, guides, glossary, both translations' keys. How its line and its label look stays part of the wire type; there is no separate wire style (settled).
The words are in docs/reference/fields.md and glossary.md; bring those in line first, then the code.
Do it as one mechanical change: list every use, rename in one pass with a script you check on a sample, build once, mend, test. No aliases, no old keys read.
"Category" stays only where it means something else (a cable's Cat 6, an overvoltage category, a utilisation category).
